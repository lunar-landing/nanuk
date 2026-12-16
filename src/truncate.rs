//! 工具结果双帽截断（truncate v2，对齐 pi coding-agent truncate.ts）。
//!
//! 双帽独立生效，谁先到算谁：行数帽（默认 2000 行）+ 字节帽（默认 50KB）。
//! 按工具分流：read 纯头（结构在前，提示带续读 begin 值）/ bash 纯尾（报错在后，
//! 全文落临时文件）/ 其余工具（含 MCP）纯头 + 全文临时文件出口。
//! 门控只作用于「给模型的副本」——观察步骤与会话存档保留全量真值（agent.rs 咽喉处调用）。
//! 帽值来自 config（camelCase: toolResultMaxLines / toolResultMaxBytes）；双 0 = 关闭（AB 对照开关）。

use serde_json::Map;
use std::path::PathBuf;

pub const DEFAULT_MAX_LINES: usize = 2000;
pub const DEFAULT_MAX_BYTES: usize = 50 * 1024;

/// bash / 通用工具输出的头部标记：截断保尾时这两行必须原样保留（退出码在第一行）
const BASH_OK_HEADER: &str = "命令执行成功:";
const BASH_ERR_PREFIX: &str = "命令执行失败，退出码:";

#[derive(Debug, Clone)]
pub struct TruncationResult {
    /// 截断后的内容（整行，绝不切半行；首行超帽时为空串）
    pub content: String,
    pub truncated: bool,
    /// "lines" | "bytes" | ""（未截断）
    pub truncated_by: &'static str,
    pub total_lines: usize,
    pub total_bytes: usize,
    pub output_lines: usize,
    /// 第一行自己就超过字节帽（head 路径特例；不硬掐不爆内存）
    pub first_line_exceeds: bool,
}

fn split_lines(content: &str) -> Vec<&str> {
    if content.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<&str> = content.split('\n').collect();
    if content.ends_with('\n') {
        lines.pop();
    }
    lines
}

/// 从头保留（read 及通用工具）：完整行累计到双帽任一触顶为止
pub fn truncate_head(content: &str, max_lines: usize, max_bytes: usize) -> TruncationResult {
    let ml = if max_lines == 0 { usize::MAX } else { max_lines };
    let mb = if max_bytes == 0 { usize::MAX } else { max_bytes };
    let total_bytes = content.len();
    let lines = split_lines(content);
    let total_lines = lines.len();
    let none = TruncationResult {
        content: content.to_string(),
        truncated: false,
        truncated_by: "",
        total_lines,
        total_bytes,
        output_lines: total_lines,
        first_line_exceeds: false,
    };
    if total_lines <= ml && total_bytes <= mb {
        return none;
    }
    // 首行自己就超字节帽：一行式巨物（压缩 JS 等），不存储不硬掐
    if !lines.is_empty() && lines[0].len() > mb {
        return TruncationResult {
            content: String::new(),
            truncated: true,
            truncated_by: "bytes",
            total_lines,
            total_bytes,
            output_lines: 0,
            first_line_exceeds: true,
        };
    }
    let mut out: Vec<&str> = Vec::new();
    let mut bytes = 0usize;
    let mut truncated_by = "lines";
    for (i, line) in lines.iter().enumerate() {
        if i >= ml {
            break;
        }
        let lb = line.len() + if out.is_empty() { 0 } else { 1 };
        if bytes + lb > mb {
            truncated_by = "bytes";
            break;
        }
        out.push(line);
        bytes += lb;
    }
    TruncationResult {
        content: out.join("\n"),
        truncated: true,
        truncated_by,
        total_lines,
        total_bytes,
        output_lines: out.len(),
        first_line_exceeds: false,
    }
}

/// 从尾保留（bash）：报错与最终结果在末尾；从末尾整行回累，首行可按字节边界截半
pub fn truncate_tail(content: &str, max_lines: usize, max_bytes: usize) -> TruncationResult {
    let ml = if max_lines == 0 { usize::MAX } else { max_lines };
    let mb = if max_bytes == 0 { usize::MAX } else { max_bytes };
    let total_bytes = content.len();
    let lines = split_lines(content);
    let total_lines = lines.len();
    if total_lines <= ml && total_bytes <= mb {
        return TruncationResult {
            content: content.to_string(),
            truncated: false,
            truncated_by: "",
            total_lines,
            total_bytes,
            output_lines: total_lines,
            first_line_exceeds: false,
        };
    }
    let mut out: Vec<&str> = Vec::new();
    let mut bytes = 0usize;
    let mut truncated_by = "lines";
    for line in lines.iter().rev() {
        if out.len() >= ml {
            break;
        }
        let lb = line.len() + if out.is_empty() { 0 } else { 1 };
        if bytes + lb > mb {
            truncated_by = "bytes";
            // 一条巨行独占（后面全是空行/无内容）时按字节边界取其尾部，避免输出只剩空行
            if out.is_empty() {
                let remain = mb.saturating_sub(bytes);
                if remain > 0 {
                    out.insert(0, tail_bytes(line, remain));
                }
            }
            break;
        }
        out.insert(0, line);
        bytes += lb;
    }
    TruncationResult {
        content: out.join("\n"),
        truncated: true,
        truncated_by,
        total_lines,
        total_bytes,
        output_lines: out.len(),
        first_line_exceeds: false,
    }
}

/// 按字节上限取尾部，不撕裂 UTF-8 多字节字符（对齐 pi truncateStringToBytesFromEnd）
fn tail_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut start = s.len() - max_bytes;
    let b = s.as_bytes();
    while start < b.len() && (b[start] & 0xC0) == 0x80 {
        start += 1;
    }
    &s[start..]
}

/// 进程内单调计数：毫秒时间戳并发同帧时靠它区分文件名（否则两个线程同毫秒
/// 各自落盘会互相覆盖，「完整输出已保存」指向错误内容——gate_bash 双测 20 轮挂 4 的实录根因）
static FULL_OUTPUT_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn save_full_output(content: &str, tag: &str) -> Option<PathBuf> {
    let seq = FULL_OUTPUT_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("nanuk-{tag}-{}-{seq}.txt", crate::util::now_millis()));
    if std::fs::write(&path, content).is_ok() {
        Some(path)
    } else {
        None
    }
}

/// bash 头部标记拆分：「命令执行成功:/失败退出码」第一行在保尾截断时必须保留
fn split_bash_header(content: &str) -> (Option<&str>, &str) {
    if let Some(rest) = content.strip_prefix(BASH_OK_HEADER) {
        return (Some(BASH_OK_HEADER), rest);
    }
    if content.starts_with(BASH_ERR_PREFIX) {
        if let Some(pos) = content.find('\n') {
            return (Some(&content[..pos]), &content[pos + 1..]);
        }
        return (Some(content), "");
    }
    (None, content)
}

/// 门控入口：按工具名分流，返回「给模型的那份」。双 0 = 关闭，原样返回。
pub fn apply_gate(
    tool_name: &str,
    content: &str,
    args: &Map<String, serde_json::Value>,
    max_lines: usize,
    max_bytes: usize,
) -> String {
    if (max_lines == 0 && max_bytes == 0) || content.is_empty() {
        return content.to_string();
    }
    match tool_name {
        "read" => gate_read(content, args, max_lines, max_bytes),
        "bash" => gate_bash(content, max_lines, max_bytes),
        "grep" => gate_grep(content, max_lines, max_bytes),
        _ => gate_generic(content, max_lines, max_bytes),
    }
}

/// grep 单行帽：超长匹配行截到 500 字符加省略后缀（对齐 pi truncateLine），
/// 再走通用 head 闸——防单条超长行吃满整个字节预算
fn gate_grep(content: &str, max_lines: usize, max_bytes: usize) -> String {
    const GREP_MAX_LINE_CHARS: usize = 500;
    let any_long = content.lines().any(|l| l.chars().count() > GREP_MAX_LINE_CHARS);
    if !any_long {
        return gate_generic(content, max_lines, max_bytes);
    }
    let capped: Vec<String> = content
        .lines()
        .map(|l| {
            if l.chars().count() > GREP_MAX_LINE_CHARS {
                let head: String = l.chars().take(GREP_MAX_LINE_CHARS).collect();
                format!("{head}... [truncated]")
            } else {
                l.to_string()
            }
        })
        .collect();
    gate_generic(&capped.join("\n"), max_lines, max_bytes)
}

/// read：纯头 + 续读 begin 值（read 工具自带 begin/end 行范围参数，file.rs）
fn gate_read(
    content: &str,
    args: &Map<String, serde_json::Value>,
    max_lines: usize,
    max_bytes: usize,
) -> String {
    let begin = args.get("begin").and_then(|v| v.as_i64()).unwrap_or(1).max(1) as usize;
    let t = truncate_head(content, max_lines, max_bytes);
    if !t.truncated {
        return content.to_string();
    }
    if t.first_line_exceeds {
        return format!(
            "[第 {begin} 行即超过字节上限 {}KB，该行未读取。可用 bash 截取该行的局部内容查看]",
            max_bytes / 1024
        );
    }
    let end_line = begin + t.output_lines - 1;
    let next_begin = end_line + 1;
    format!(
        "{}\n\n[已截断：显示第 {begin}-{end_line} 行（原始共 {} 行 / {}KB）。用 begin={next_begin} 继续读取]",
        t.content,
        t.total_lines,
        t.total_bytes / 1024
    )
}

/// bash：纯尾 + 全文临时文件；退出码头行原样保留
fn gate_bash(content: &str, max_lines: usize, max_bytes: usize) -> String {
    let (header, body) = split_bash_header(content);
    let t = truncate_tail(body, max_lines, max_bytes);
    if !t.truncated {
        return content.to_string();
    }
    let saved = save_full_output(content, "bash");
    let exit_hint = match &saved {
        Some(p) => format!("完整输出已保存: {}", p.display()),
        None => "完整输出保存失败".to_string(),
    };
    let mut out = String::new();
    if let Some(h) = header {
        out.push_str(h);
        out.push('\n');
    }
    out.push_str(&t.content);
    out.push_str(&format!(
        "\n\n[已截断：显示最后 {} 行（原始共 {} 行）。{}]",
        t.output_lines, t.total_lines, exit_hint
    ));
    out
}

/// 其余工具（grep / glob / ls / web_search / MCP…）：纯头 + 全文临时文件出口
fn gate_generic(content: &str, max_lines: usize, max_bytes: usize) -> String {
    let t = truncate_head(content, max_lines, max_bytes);
    if !t.truncated {
        return content.to_string();
    }
    if t.first_line_exceeds {
        return format!(
            "[首行即超过字节上限 {}KB，未读取。可用 bash 截取查看局部内容]",
            max_bytes / 1024
        );
    }
    let saved = save_full_output(content, "tool");
    let exit_hint = match &saved {
        Some(p) => format!("完整输出已保存: {}", p.display()),
        None => String::new(),
    };
    format!(
        "{}\n\n[已截断：显示前 {} 行（原始共 {} 行）。{}]",
        t.content, t.output_lines, t.total_lines, exit_hint
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn line(i: usize, width: usize) -> String {
        format!("line-{i:0width$}", width = width)
    }

    #[test]
    fn head_no_truncation_under_caps() {
        let c = "a\nb\nc";
        let t = truncate_head(c, 2000, 50 * 1024);
        assert!(!t.truncated);
        assert_eq!(t.content, "a\nb\nc");
    }

    #[test]
    fn head_line_cap_complete_lines() {
        let c = (1..=10).map(|i| line(i, 2)).collect::<Vec<_>>().join("\n");
        let t = truncate_head(&c, 5, usize::MAX);
        assert!(t.truncated);
        assert_eq!(t.truncated_by, "lines");
        assert_eq!(t.output_lines, 5);
        assert_eq!(t.total_lines, 10);
        assert!(!t.content.contains("line-06"));
    }

    #[test]
    fn head_byte_cap_complete_lines_never_partial() {
        let c = "aaaa\nbbbb\ncccc\ndddd";
        let t = truncate_head(c, usize::MAX, 10);
        // "aaaa"=4B，+1\n+4=9 → 第三行 9+1+4=14 > 10 停；只留前两行
        assert!(t.truncated);
        assert_eq!(t.truncated_by, "bytes");
        assert_eq!(t.content, "aaaa\nbbbb");
    }

    #[test]
    fn head_first_line_exceeds_bytes() {
        let big = "x".repeat(100);
        let c = format!("{big}\nsmall");
        let t = truncate_head(&c, usize::MAX, 50);
        assert!(t.truncated && t.first_line_exceeds);
        assert!(t.content.is_empty());
    }

    #[test]
    fn tail_keeps_last_lines() {
        let c = (1..=10).map(|i| line(i, 2)).collect::<Vec<_>>().join("\n");
        let t = truncate_tail(&c, 4, usize::MAX);
        assert!(t.truncated);
        assert!(t.content.starts_with("line-07"));
        assert!(t.content.ends_with("line-10"));
    }

    #[test]
    fn tail_multibyte_cut_is_utf8_safe() {
        let long = "中".repeat(100); // 300B
        let c = format!("head\n{long}");
        let t = truncate_tail(&c, usize::MAX, 60);
        assert!(t.truncated);
        assert!(t.content.chars().all(|ch| ch == '中'), "切出的必须是完整字符");
    }

    #[test]
    fn gate_off_when_both_zero() {
        let args = Map::new();
        let out = apply_gate("read", "a\nb\nc", &args, 0, 0);
        assert_eq!(out, "a\nb\nc");
    }

    #[test]
    fn gate_read_notice_carries_next_begin() {
        let c = (1..=100).map(|i| line(i, 3)).collect::<Vec<_>>().join("\n");
        let mut args = Map::new();
        args.insert("path".into(), json!("big.txt"));
        let out = apply_gate("read", &c, &args, 20, usize::MAX);
        assert!(out.contains("已截断：显示第 1-20 行"), "{out}");
        assert!(out.contains("原始共 100 行"));
        assert!(out.contains("用 begin=21 继续读取"));
    }

    #[test]
    fn gate_read_respects_begin_in_notice() {
        let c = (1..=100).map(|i| line(i, 3)).collect::<Vec<_>>().join("\n");
        let mut args = Map::new();
        args.insert("begin".into(), json!(50));
        let out = apply_gate("read", &c, &args, 10, usize::MAX);
        assert!(out.contains("显示第 50-59 行"));
        assert!(out.contains("用 begin=60 继续读取"));
    }

    #[test]
    fn gate_bash_writes_full_output_temp_file() {
        let c = (1..=100).map(|i| line(i, 3)).collect::<Vec<_>>().join("\n");
        let args = Map::new();
        let out = apply_gate("bash", &c, &args, 10, usize::MAX);
        assert!(out.contains("已截断：显示最后 10 行"));
        assert!(out.contains("完整输出已保存: "));
        let path = out.split("完整输出已保存: ").nth(1).unwrap().trim_end_matches(']');
        // 新建临时文件可能被杀软短暂锁住（首跑实录抖动）：读重试 5×50ms
        let mut full = String::new();
        for _ in 0..5 {
            match std::fs::read_to_string(path) {
                Ok(s) => {
                    full = s;
                    break;
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        assert_eq!(full.lines().count(), 100);
        let _ = std::fs::remove_file(path);
    }

    /// 竞态回归锁：同毫秒并发落盘必须各得各的文件（曾因纯毫秒命名互覆，20 轮挂 4）
    #[test]
    fn save_full_output_paths_never_collide_concurrently() {
        let _c = "x".repeat(64);
        let mut handles = Vec::new();
        for _ in 0..8 {
            handles.push(std::thread::spawn(|| {
                let mut local = Vec::new();
                for _ in 0..25 {
                    local.push(save_full_output("payload", "race").unwrap());
                }
                local
            }));
        }
        let mut all = Vec::new();
        for h in handles {
            all.extend(h.join().unwrap());
        }
        // 200 次落盘路径两两不同（HashSet 判重，照妖镜）
        let uniq: std::collections::HashSet<_> = all.iter().collect();
        assert_eq!(uniq.len(), all.len(), "落盘路径出现重名: {} uniq vs {} total", uniq.len(), all.len());
        for p in &all {
            assert_eq!(std::fs::read_to_string(p).unwrap(), "payload");
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn gate_bash_preserves_exit_code_header_on_tail_cut() {
        let body = (1..=100).map(|i| line(i, 3)).collect::<Vec<_>>().join("\n");
        let c = format!("命令执行失败，退出码: 5\n{body}");
        let args = Map::new();
        let out = apply_gate("bash", &c, &args, 10, usize::MAX);
        assert!(out.starts_with("命令执行失败，退出码: 5\n"), "{out}");
        assert!(out.contains("显示最后 10 行"));
    }

    #[test]
    fn gate_generic_notice_with_temp_file() {
        let c = (1..=50).map(|i| line(i, 3)).collect::<Vec<_>>().join("\n");
        let args = Map::new();
        let out = apply_gate("some_mcp_tool", &c, &args, 10, usize::MAX);
        assert!(out.contains("已截断：显示前 10 行"));
        assert!(out.contains("原始共 50 行"));
        assert!(out.contains("完整输出已保存: "));
    }

    /// 方案 B 回归：grep 超长匹配行截到 500 字符 + 后缀，短行原样
    #[test]
    fn gate_grep_caps_long_lines() {
        let long = "x".repeat(800);
        let c = format!("short line\n{long}\nanother short");
        let args = Map::new();
        let out = apply_gate("grep", &c, &args, usize::MAX, usize::MAX);
        assert!(out.contains("short line"));
        assert!(out.contains("another short"));
        assert!(out.contains("... [truncated]"), "超长行应有截断后缀");
        // 截后行恰为 500 字符标记位 + 后缀长度，且不应再有 800 连 x
        assert!(!out.contains(&"x".repeat(600)), "超长行未被截断");
        let capped_line = out.lines().find(|l| l.contains("[truncated]")).unwrap();
        assert_eq!(capped_line.chars().count(), 500 + "... [truncated]".chars().count());
        // 中文（多字节）行同样按字符数截，不劈字
        let zh = "中".repeat(600);
        let out2 = apply_gate("grep", &zh, &args, usize::MAX, usize::MAX);
        assert!(out2.contains("... [truncated]"));
        assert!(out2.starts_with(&"中".repeat(500)));
    }

    /// grep 短行内容零变化（无超长行时走通用闸，不引入额外改写）
    #[test]
    fn gate_grep_short_lines_untouched() {
        let c = "a\nb\nc";
        let args = Map::new();
        let out = apply_gate("grep", c, &args, usize::MAX, usize::MAX);
        assert_eq!(out, c);
    }
}
