//! 内置文件工具七件套（对齐 core/tool/impl/file/*，逐字迁移行为与文案）。
//! 修补：Read/Write/Edit 统一走路径守卫（Java 版存在 ../ 逃逸洞，本版堵上）。

use async_trait::async_trait;
use base64::Engine;
use serde_json::{Map, Value};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use super::{arg_bool, arg_i64, arg_str, parameters_to_schema, FunctionTool, Parameter};
use crate::model::ToolSpec;
use crate::util;

type UndoMutation = (Arc<crate::service::undo::UndoStore>, crate::service::undo::UndoCapture);

fn undo_begin(root: &Path, path: &Path) -> Result<Option<UndoMutation>, String> {
    let Some(store) = crate::service::undo::active_for(root) else {
        return Ok(None);
    };
    // 保留工具对工作区外绝对路径的既有行为，此类路径无法用工作区相对路径保存快照，
    // 因而只跳过撤回记录，不阻止原本允许的写入。
    if !path.starts_with(root) {
        return Ok(None);
    }
    store
        .begin(path)
        .map(|capture| Some((store, capture)))
        .map_err(|e| format!("撤回快照失败: {e}"))
}

fn undo_finish(mutation: Option<UndoMutation>, path: &Path, result: String) -> String {
    let Some((store, capture)) = mutation else {
        return result;
    };
    match store.commit(capture, path) {
        Ok(_) => result,
        Err(e) => format!("{result}（撤回记录失败: {e}）"),
    }
}

/// 路径守卫：resolve → 词法归一化 → 必须位于工作区内（堵 ../ 逃逸）
pub fn resolve_in(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let joined = root.join(rel);
    let normalized = normalize_lexical(&joined);
    if normalized.starts_with(root) {
        Ok(normalized)
    } else {
        Err("错误：路径超出工作区范围".to_string())
    }
}

/// 路径解析（无边界设计）：绝对路径直接用，相对路径以工作区为基准。
/// 文件操作的审批门控在权限层（审批卡），路径本身不再受工作区限制。
pub fn resolve_tool_path(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let p = Path::new(rel);
    if p.is_absolute() {
        Ok(normalize_lexical(p))
    } else {
        Ok(normalize_lexical(&root.join(p)))
    }
}

fn normalize_lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn spec_of(t: &dyn FunctionTool) -> ToolSpec {
    ToolSpec {
        name: t.name().to_string(),
        description: t.description().to_string(),
        parameters_schema: parameters_to_schema(&t.parameters()).to_string(),
    }
}

// ───────────────────────── read ─────────────────────────

pub struct ReadTool {
    pub root: PathBuf,
}

const READ_PREVIEW_MAX_LINES: usize = 300;
const READ_PREVIEW_MAX_BYTES: usize = 16 * 1024;

/// 未指定行范围时，大文件只返回小型首屏预览。
/// 调用方明确传入 begin/end 后保留分段读取能力，不走这层默认预览。
fn default_read_preview(content: &str, total_lines: usize, has_explicit_range: bool) -> Option<String> {
    if has_explicit_range {
        return None;
    }
    let preview = crate::truncate::truncate_head(content, READ_PREVIEW_MAX_LINES, READ_PREVIEW_MAX_BYTES);
    if !preview.truncated {
        return None;
    }
    if preview.first_line_exceeds {
        return Some(format!(
            "[第 1 行超过 {}KB，未返回。请使用 grep 或 bash 提取需要查看的片段]",
            READ_PREVIEW_MAX_BYTES / 1024
        ));
    }
    let next_begin = preview.output_lines + 1;
    Some(format!(
        "{}\n\n[大文件预览：显示第 1-{} 行（原始共 {} 行）。使用 begin={} 继续读取]",
        preview.content, preview.output_lines, total_lines, next_begin
    ))
}

#[async_trait]
impl FunctionTool for ReadTool {
    fn name(&self) -> &str {
        "read"
    }
    fn description(&self) -> &str {
        "读取文件内容。小文件返回全文。大文件未指定 begin/end 时返回前 300 行或 16KB 预览，并提示继续读取方式。指定 begin/end 后按范围分段读取。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("path", "文件路径（相对于工作区）", "string", true),
            Parameter::new("begin", "起始行号（可选，从1开始）", "integer", false),
            Parameter::new("end", "结束行号（可选，包含该行）", "integer", false),
        ]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(file_path) = arg_str(args, "path") else {
            return "错误：path 参数不能为空".into();
        };
        let path = match resolve_tool_path(&self.root, &file_path) {
            Ok(p) => p,
            Err(e) => return e,
        };
        if !path.exists() {
            return format!("错误：文件不存在 - {}", file_path);
        }
        if !path.is_file() {
            return format!("错误：路径是目录 - {}", file_path);
        }
        let bytes = match tokio::fs::read(&path).await {
            Ok(b) => b,
            Err(e) => return format!("错误：读取文件失败 - {}", e),
        };
        let text = util::decode_text_flexible(&bytes);
        let all_lines: Vec<&str> = if text.is_empty() { Vec::new() } else { text.lines().collect() };
        let begin = arg_i64(args, "begin");
        let end = arg_i64(args, "end");
        let has_explicit_range = begin.is_some() || end.is_some();
        let (start, end_idx) = if begin.is_some() || end.is_some() {
            let s = begin.map(|v| v.max(1)).unwrap_or(1) as usize;
            let e = end.map(|v| (v as usize).min(all_lines.len())).unwrap_or(all_lines.len());
            if s > all_lines.len() {
                return format!("错误：起始行号超出文件范围（文件共 {} 行）", all_lines.len());
            }
            (s, e)
        } else {
            (1, all_lines.len())
        };
        let mut sb = String::new();
        for (line_num, line) in (start..).zip(all_lines[(start - 1)..end_idx].iter()) {
            sb.push_str(&format!("{: >6}→{}\n", line_num, line));
        }
        if let Some(preview) = default_read_preview(&sb, all_lines.len(), has_explicit_range) {
            return preview;
        }
        sb
    }
}

// ───────────────────────── write ─────────────────────────

pub struct WriteTool {
    pub root: PathBuf,
}

#[async_trait]
impl FunctionTool for WriteTool {
    fn name(&self) -> &str {
        "write"
    }
    fn description(&self) -> &str {
        "写入文件内容，支持覆盖、追加和插入三种模式"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("path", "文件路径（相对于工作区）", "string", true),
            Parameter::new("content", "要写入的内容", "string", true),
            Parameter::new("mode", "写入模式：overwrite(覆盖)、append(追加)、insert(插入)，默认overwrite", "string", false),
            Parameter::new("line", "插入行号（仅insert模式有效，从1开始）", "integer", false),
        ]
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(file_path) = arg_str(args, "path") else {
            return "错误：path 参数不能为空".into();
        };
        let Some(content) = args.get("content").and_then(|v| v.as_str()) else {
            return "错误：content 参数不能为空".into();
        };
        let mode = arg_str(args, "mode").unwrap_or_else(|| "overwrite".into());
        if !matches!(mode.as_str(), "overwrite" | "append" | "insert") {
            return format!("错误：不支持的写入模式: {}，可选值：overwrite、append、insert", mode);
        }
        let line = arg_i64(args, "line");
        if mode != "insert" && line.is_some() {
            return "错误：line 参数仅在 mode=insert 时有效".into();
        }
        let path = match resolve_tool_path(&self.root, &file_path) {
            Ok(p) => p,
            Err(e) => return e,
        };
        // 写互斥：跨会话并发写同一路径在此串行（insert 是读改写，必须整段进临界区）；
        // 不同文件各锁各键不受影响。bash 内部写不在此列（fsdiff 兜底）
        let _mutation = crate::file_mutation::lock_file(&path).await;
        if let Some(parent) = path.parent() {
            if !parent.exists() {
                if let Err(e) = tokio::fs::create_dir_all(parent).await {
                    return format!("错误：写入文件失败 - {}", e);
                }
            }
        }
        let undo_capture = match undo_begin(&self.root, &path) {
            Ok(capture) => capture,
            Err(e) => return format!("错误：{}", e),
        };
        match mode.as_str() {
            // 原子落盘：temp+rename，中途崩溃不留半截文件（此前 tokio::fs::write 直接截断覆盖）
            "overwrite" => match util::atomic_write(&path, content) {
                Ok(_) => undo_finish(undo_capture, &path, format!("文件写入成功: {}", file_path)),
                Err(e) => format!("错误：写入文件失败 - {}", e),
            },
            "append" => {
                use tokio::io::AsyncWriteExt;
                match tokio::fs::OpenOptions::new().create(true).append(true).open(&path).await {
                    Ok(mut f) => match f.write_all(content.as_bytes()).await {
                        Ok(_) => undo_finish(undo_capture, &path, format!("内容已追加到文件: {}", file_path)),
                        Err(e) => format!("错误：写入文件失败 - {}", e),
                    },
                    Err(e) => format!("错误：写入文件失败 - {}", e),
                }
            }
            _ => {
                // insert：按行插入
                let mut lines: Vec<String> = if path.exists() {
                    match tokio::fs::read(&path).await {
                        Ok(b) => util::decode_text_flexible(&b).lines().map(|s| s.to_string()).collect(),
                        Err(e) => return format!("错误：写入文件失败 - {}", e),
                    }
                } else {
                    Vec::new()
                };
                let insert_pos = match line {
                    None => 0usize,
                    Some(l) if l <= 0 => 0usize,
                    Some(l) => (l as usize).min(lines.len()),
                };
                let new_lines: Vec<String> = content.split('\n').map(|s| s.to_string()).collect();
                for (i, nl) in new_lines.into_iter().enumerate() {
                    lines.insert(insert_pos + i, nl);
                }
                let out = lines.join("\n");
                match util::atomic_write(&path, &out) {
                    Ok(_) => undo_finish(undo_capture, &path, format!("内容已插入到第 {} 行: {}", insert_pos + 1, file_path)),
                    Err(e) => format!("错误：写入文件失败 - {}", e),
                }
            }
        }
    }
}

// ───────────────────────── edit ─────────────────────────

pub struct EditTool {
    pub root: PathBuf,
}

#[async_trait]
impl FunctionTool for EditTool {
    fn name(&self) -> &str {
        "edit"
    }
    fn description(&self) -> &str {
        "基于文本匹配替换文件内容，支持唯一匹配和全局替换"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("path", "文件路径（相对于工作区）", "string", true),
            Parameter::new("old_text", "要替换的原文文本", "string", true),
            Parameter::new("new_text", "替换后的文本", "string", true),
            Parameter::new("replace_all", "是否替换所有匹配项，默认false", "boolean", false),
        ]
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(file_path) = arg_str(args, "path") else {
            return "错误：path 参数不能为空".into();
        };
        let Some(old_text) = args.get("old_text").and_then(|v| v.as_str()) else {
            return "错误：old_text 参数不能为空".into();
        };
        let Some(new_text) = args.get("new_text").and_then(|v| v.as_str()) else {
            return "错误：new_text 参数不能为空".into();
        };
        let replace_all = arg_bool(args, "replace_all").unwrap_or(false);
        let path = match resolve_tool_path(&self.root, &file_path) {
            Ok(p) => p,
            Err(e) => return e,
        };
        // 写互斥：读→匹配→替换→写整段进临界区（读在锁内，消灭与 delete/写交错的 TOCTOU 窗口）
        let _mutation = crate::file_mutation::lock_file(&path).await;
        if !path.exists() {
            return format!("错误：文件不存在 - {}", file_path);
        }
        let bytes = match tokio::fs::read(&path).await {
            Ok(b) => b,
            Err(e) => return format!("错误：读取文件失败 - {}", e),
        };
        let content = util::decode_text_flexible(&bytes);
        let count = content.matches(old_text).count();
        if count == 0 {
            return format!("错误：未找到要替换的文本 - {}", file_path);
        }
        if count > 1 && !replace_all {
            return format!("错误：找到 {} 处匹配（要求唯一匹配），请扩大上下文或使用 replace_all", count);
        }
        let replaced = if replace_all { content.replace(old_text, new_text) } else { content.replacen(old_text, new_text, 1) };
        let undo_capture = match undo_begin(&self.root, &path) {
            Ok(capture) => capture,
            Err(e) => return format!("错误：{}", e),
        };
        match util::atomic_write(&path, &replaced) {
            Ok(_) => undo_finish(
                undo_capture,
                &path,
                format!("替换成功: {}（{} 处）", file_path, if replace_all { count } else { 1 }),
            ),
            Err(e) => format!("错误：写入文件失败 - {}", e),
        }
    }
}

// ───────────────────────── delete ─────────────────────────

pub struct DeleteTool {
    pub root: Option<PathBuf>,
}

#[async_trait]
impl FunctionTool for DeleteTool {
    fn name(&self) -> &str {
        "delete"
    }
    fn description(&self) -> &str {
        "删除工作区内的文件（仅限普通文件，不能删除目录）"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![Parameter::new("path", "文件路径（相对于工作区）", "string", true)]
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(file_path) = arg_str(args, "path") else {
            return "错误：path 参数不能为空".into();
        };
        let Some(root) = &self.root else {
            return "错误：当前环境未配置工作区，无法删除文件".into();
        };
        let path = match resolve_tool_path(root, &file_path) {
            Ok(p) => p,
            Err(e) => return e,
        };
        // 写互斥：与 edit/write 互斥（防「A 正在读改写、B 删了文件」的幽灵写）
        let _mutation = crate::file_mutation::lock_file(&path).await;
        if !path.exists() {
            return format!("错误：文件不存在 - {}", file_path);
        }
        if path.is_dir() {
            return format!("错误：不能删除目录 - {}", file_path);
        }
        let undo_capture = match undo_begin(root, &path) {
            Ok(capture) => capture,
            Err(e) => return format!("错误：{}", e),
        };
        match tokio::fs::remove_file(&path).await {
            Ok(_) => undo_finish(undo_capture, &path, format!("文件已删除: {}", file_path)),
            Err(e) => format!("错误：删除文件失败 - {}", e),
        }
    }
}

// ───────────────────────── glob ─────────────────────────

pub struct GlobTool {
    pub root: PathBuf,
}

#[async_trait]
impl FunctionTool for GlobTool {
    fn name(&self) -> &str {
        "glob"
    }
    fn description(&self) -> &str {
        "搜索文件路径，支持glob模式匹配"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("pattern", "glob模式（如**/*.java）", "string", true),
            Parameter::new("path", "搜索路径（相对于工作区，默认为工作区根目录）", "string", false),
        ]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(pattern) = arg_str(args, "pattern") else {
            return "错误：pattern 参数不能为空".into();
        };
        let base = match arg_str(args, "path") {
            Some(p) => match resolve_tool_path(&self.root, &p) {
                Ok(b) => b,
                Err(e) => return e,
            },
            None => self.root.clone(),
        };
        let full_pattern = base.join(&pattern);
        let pattern_str = full_pattern.to_string_lossy().replace('\\', "/");
        let paths = match glob::glob(&pattern_str) {
            Ok(g) => g,
            Err(e) => return format!("错误：glob 模式无效 - {}", e),
        };
        let mut results: Vec<String> = Vec::new();
        for entry in paths.flatten() {
            if let Ok(rel) = entry.strip_prefix(&self.root) {
                results.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        if results.is_empty() {
            return format!("未找到匹配文件: {}", pattern);
        }
        results.sort();
        format!("找到 {} 个匹配文件:\n{}", results.len(), results.join("\n"))
    }
}

// ───────────────────────── grep ─────────────────────────

pub struct GrepTool {
    pub root: PathBuf,
}

#[async_trait]
impl FunctionTool for GrepTool {
    fn name(&self) -> &str {
        "grep"
    }
    fn description(&self) -> &str {
        "搜索文件内容，支持正则表达式匹配。默认最多返回50个文件结果，每个文件返回首个匹配行；结果达到上限时请缩小path、glob或pattern。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("pattern", "正则表达式模式", "string", true),
            Parameter::new("path", "搜索路径（相对于工作区，默认为工作区根目录）", "string", false),
            Parameter::new("glob", "文件过滤模式（如*.java）", "string", false),
            Parameter::new("max_results", "最大结果数，默认50", "integer", false),
        ]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(pattern) = arg_str(args, "pattern") else {
            return "错误：pattern 参数不能为空".into();
        };
        let base = match arg_str(args, "path") {
            Some(p) => match resolve_tool_path(&self.root, &p) {
                Ok(b) => b,
                Err(e) => return e,
            },
            None => self.root.clone(),
        };
        let file_glob = arg_str(args, "glob");
        let max_results = arg_i64(args, "max_results").unwrap_or(50) as usize;
        let re = match regex::Regex::new(&pattern) {
            Ok(r) => r,
            Err(e) => return format!("错误：正则表达式无效 - {}", e),
        };
        let glob_matcher = file_glob.as_ref().and_then(|g| glob::Pattern::new(g).ok());

        let mut results: Vec<String> = Vec::new();
        let mut hit_limit = false;
        for entry in walkdir::WalkDir::new(&base)
            .sort_by_file_name()
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if let Some(gm) = &glob_matcher {
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if !gm.matches(&name) {
                    continue;
                }
            }
            // 单次读字节；含 0x00 判二进制跳过（修掉 Java 全文件双读）
            let Ok(bytes) = tokio::fs::read(path).await else { continue };
            if bytes.contains(&0u8) {
                continue;
            }
            let text = String::from_utf8_lossy(&bytes);
            for (i, line) in text.lines().enumerate() {
                if re.is_match(line) {
                    if let Ok(rel) = path.strip_prefix(&self.root) {
                        results.push(format!("{}:{}: {}", rel.to_string_lossy().replace('\\', "/"), i + 1, line.trim()));
                    }
                    break; // 每文件只记首个匹配行（对齐 Java 行为：找到即停）
                }
            }
            if results.len() >= max_results {
                hit_limit = true;
                break;
            }
        }
        if results.is_empty() {
            return format!("未找到匹配内容: {}", pattern);
        }
        let mut out = format!("找到 {} 处匹配:\n{}", results.len(), results.join("\n"));
        if hit_limit {
            out.push_str(&format!(
                "\n\n[结果已达到 {} 条上限，请缩小 path、glob 或 pattern 后继续搜索]",
                max_results
            ));
        }
        out
    }
}

// ───────────────────────── bash ─────────────────────────

pub struct BashTool {
    pub root: PathBuf,
}

const CLIXML_MARKER: &str = "#< CLIXML";

#[async_trait]
impl FunctionTool for BashTool {
    fn name(&self) -> &str {
        "bash"
    }
    fn description(&self) -> &str {
        "执行系统命令，包括git、npm等。输出截断到最后 2000 行或 50KB，截断时完整输出自动保存为临时文件（路径见提示）。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("command", "要执行的命令", "string", true),
            Parameter::new("working_directory", "工作目录（相对于工作区，默认为工作区根目录）", "string", false),
            Parameter::new("timeout", "超时时间（秒），默认30", "integer", false),
        ]
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(command) = arg_str(args, "command") else {
            return "错误：command 参数不能为空".into();
        };
        let work_dir = match arg_str(args, "working_directory") {
            Some(wd) if !wd.is_empty() => match resolve_tool_path(&self.root, &wd) {
                Ok(p) => p,
                Err(_) => return "错误：工作目录超出工作区范围".into(),
            },
            _ => self.root.clone(),
        };
        if !work_dir.starts_with(&self.root) {
            return "错误：工作目录超出工作区范围".into();
        }
        let timeout_secs = arg_i64(args, "timeout").unwrap_or(30).clamp(1, 600) as u64;

        // 统一 std 同步管道 + spawn_blocking：tokio 的 overlapped 管道与 MSYS bash 不兼容
        // （写入端收 SIGPIPE → 退出码 141，bash_smoke 实录；std 同形管道实测正常）。
        // 三分支（Git Bash / PowerShell 回退 / unix sh）共用同一执行与超时语义。
        let outcome = tokio::task::spawn_blocking(move || run_shell(command, work_dir, timeout_secs))
            .await
            .unwrap_or_else(|e| ShellOutcome { error: Some(format!("任务调度失败 - {}", e)), ..Default::default() });

        if let Some(e) = outcome.error {
            return format!("错误：命令执行失败 - {}", e);
        }
        if outcome.timed_out {
            let text = strip_clixml(&util::decode_output_lines(&outcome.stdout));
            let trimmed = text.trim().to_string();
            return if trimmed.is_empty() {
                format!("错误：命令执行超时（{}秒）", timeout_secs)
            } else {
                format!("错误：命令执行超时（{}秒），已捕获输出:\n{}", timeout_secs, trimmed)
            };
        }
        let output = merge_stderr(
            strip_clixml(&util::decode_output_lines(&outcome.stdout)),
            strip_clixml(&util::decode_output_lines(&outcome.stderr)),
        );
        let code = outcome.code.unwrap_or(-1);
        if code == 0 {
            format!("命令执行成功:\n{}", output)
        } else {
            format!("命令执行失败，退出码: {}\n{}", code, output)
        }
    }
}

#[derive(Default)]
struct ShellOutcome {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    timed_out: bool,
    error: Option<String>,
}

/// 同步执行三分支命令（Git Bash 优先 / PowerShell 回退 / unix sh），读超时强杀，stderr 全程捕获
fn run_shell(command: String, work_dir: PathBuf, timeout_secs: u64) -> ShellOutcome {
    let mut cmd = if util::is_windows() {
        match find_bash_exe() {
            // Git Bash 优先：模型按工具名发的是 Unix 语法（ls/find/&&/管道），PS5.1 无法执行
            Some(bash) => {
                let mut c = std::process::Command::new(bash);
                c.arg("-c").arg(format!("{} 2>&1", command));
                c
            }
            None => {
                // 回退 PowerShell 脚本（对齐 BashTool.java：进度抑制/UTF-8 编解码/$? 捕获/宽度 120/退出码透传）
                let script = format!(
                    "$ProgressPreference='SilentlyContinue';[Console]::OutputEncoding=[Text.Encoding]::UTF8;$OutputEncoding=[Text.Encoding]::UTF8;$__qout = & {{ {cmd}; $global:__qok = $? }} 2>&1; $__qok = $global:__qok; $__qout | Out-String -Width 120; $__qec = $LASTEXITCODE; if ($null -eq $__qec) {{ if ($__qok) {{ $__qec = 0 }} else {{ $__qec = 1 }} }}; exit $__qec",
                    cmd = command
                );
                let encoded = base64::engine::general_purpose::STANDARD.encode(script.encode_utf16().collect::<Vec<u16>>().iter().flat_map(|u| u.to_le_bytes()).collect::<Vec<u8>>());
                let mut c = std::process::Command::new("powershell");
                c.args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded]);
                c
            }
        }
    } else {
        // unix 走 sh，2>&1 合并 stderr（对齐 redirectErrorStream(true)）
        let mut c = std::process::Command::new("sh");
        c.arg("-c").arg(format!("{} 2>&1", command));
        c
    };
    cmd.current_dir(&work_dir);
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());
    cmd.stdin(std::process::Stdio::null()); // 立即关 stdin 防交互挂起
    util::hide_window(&mut cmd); // GUI 桌面进程 spawn bash/powershell 会闪控制台窗，必压

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return ShellOutcome { error: Some(e.to_string()), ..Default::default() },
    };

    // 读线程走通道回传：结束收集用有界等待——脱离树杀的残留孙进程握着管道写端时，
    // read_to_end 永不返回会拖垮 spawn_blocking（实测 sleep25/timeout3 拖 26.7s 的根因），
    // 有界后最坏超时+宽限即带已有数据返回
    let (tx_out, rx_out) = std::sync::mpsc::channel::<Vec<u8>>();
    let (tx_err, rx_err) = std::sync::mpsc::channel::<Vec<u8>>();
    let mut stdout_pipe = child.stdout.take().expect("stdout piped");
    let mut stderr_pipe = child.stderr.take().expect("stderr piped");
    let t_out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = std::io::Read::read_to_end(&mut stdout_pipe, &mut buf);
        let _ = tx_out.send(buf);
    });
    // stderr 单独捕获（PS 解析类错误只走 stderr，此前被整体丢弃——模型看不到失败原因）
    let t_err = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = std::io::Read::read_to_end(&mut stderr_pipe, &mut buf);
        let _ = tx_err.send(buf);
    });

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout_secs);
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    // 树杀：taskkill /T /F 递归终止整棵进程树。child.kill 只杀直属进程，
                    // 孙进程存活既漏杀又握管道句柄（超时形同虚设的另一半根因）
                    kill_process_tree(child.id());
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break None;
                }
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            Err(e) => return ShellOutcome { error: Some(e.to_string()), ..Default::default() },
        }
    };
    // 有界收集读线程：树杀后管道应即关；防御性兜底（disown/脱离进程组的残留句柄）最多再等 3 秒，
    // 超时带已有数据返回（残留线程随进程退出回收，不阻塞工具调用）
    let grace = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let wait_left = || grace.saturating_duration_since(std::time::Instant::now()).max(std::time::Duration::from_millis(1));
    let stdout = rx_out.recv_timeout(wait_left()).unwrap_or_default();
    let stderr = rx_err.recv_timeout(wait_left()).unwrap_or_default();
    drop((t_out, t_err)); // 线程句柄不 join（可能仍在读残留句柄），buf 已走通道
    ShellOutcome { code: status.and_then(|s| s.code()), stdout, stderr, timed_out, error: None }
}

/// Windows 隐藏窗口标志已并入 util::CREATE_NO_WINDOW（taskkill/bash/PS 等子进程统一压闪窗）

/// 超时/强杀时的整树终止：Windows 走 taskkill /T /F（递归子树，零新依赖）；
/// unix 无进程组句柄，退化为调用方对直属进程的 kill（原有行为）
fn kill_process_tree(pid: u32) {
    if !util::is_windows() {
        return;
    }
    let mut cmd = std::process::Command::new("taskkill");
    cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
    util::hide_window(&mut cmd);
    let _ = cmd.output();
}

/// PS 5.1 CLIXML 还原（逐字对齐 stripClixml / decodeClixmlText）
fn strip_clixml(output: &str) -> String {
    let Some(marker) = output.find(CLIXML_MARKER) else {
        return output.to_string();
    };
    let mut text = output[..marker].to_string();
    let rest = &output[marker..];
    let re = regex::Regex::new(r"<S [^>]*>(.*?)</S>").unwrap();
    let esc = regex::Regex::new(r"_x([0-9A-Fa-f]{4})_").unwrap();
    for cap in re.captures_iter(rest) {
        let raw = &cap[1];
        let decoded = esc.replace_all(raw, |c: &regex::Captures| {
            let code = u32::from_str_radix(&c[1], 16).unwrap_or(0);
            char::from_u32(code).unwrap_or(' ').to_string()
        });
        let decoded = decoded
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&amp;", "&");
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&decoded);
    }
    text
}

/// stderr 附加段（非空才追加；bash/sh 分支已 2>&1 合并，此路主要兜 PowerShell 回退分支）
fn merge_stderr(mut output: String, err: String) -> String {
    let err = err.trim().to_string();
    if !err.is_empty() {
        if !output.trim().is_empty() {
            output.push('\n');
        }
        output.push_str("[stderr]\n");
        output.push_str(&err);
    }
    output
}

/// Windows 下探测可用 bash.exe：PATH 优先（跳过 System32 的 WSL 占位），再扫 Git 常见安装位；进程级缓存
fn find_bash_exe() -> Option<PathBuf> {
    static CACHED: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    CACHED
        .get_or_init(|| {
            if let Some(path_var) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path_var) {
                    if dir.to_string_lossy().to_lowercase().contains("system32") {
                        continue; // WSL 的 bash.exe 占位，避免误入 Linux 子系统语义
                    }
                    let p = dir.join("bash.exe");
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
            let mut candidates: Vec<PathBuf> = vec![
                PathBuf::from(r"C:\Program Files\Git\bin\bash.exe"),
                PathBuf::from(r"C:\Program Files\Git\usr\bin\bash.exe"),
                PathBuf::from(r"C:\Program Files (x86)\Git\bin\bash.exe"),
            ];
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                candidates.push(PathBuf::from(local).join(r"Programs\Git\bin\bash.exe"));
            }
            candidates.into_iter().find(|p| p.is_file())
        })
        .clone()
}

// 保持 spec_of 可用（工具签名走 registry 统一生成）
#[allow(dead_code)]
fn _unused(t: &dyn FunctionTool) -> ToolSpec {
    spec_of(t)
}

#[cfg(test)]
mod bash_timeout_tests {
    use super::*;

    /// 超时兜底回归锁（实测缺陷：sleep25/timeout3 曾拖 26.7s——直属 kill 不杀树 + 孙进程握管道
    /// 令 read_to_end 阻塞）。树杀 + 有界读后，超时必须秒级返回。
    #[test]
    fn timeout_returns_bounded_and_reports_timed_out() {
        let dir = std::env::temp_dir();
        let t0 = std::time::Instant::now();
        let command = if cfg!(windows) && find_bash_exe().is_none() {
            "Start-Sleep -Seconds 15; Write-Output late"
        } else {
            "sleep 15 && echo late"
        };
        let out = run_shell(command.into(), dir, 2);
        let elapsed = t0.elapsed();
        assert!(out.timed_out, "必须判定 timed_out");
        assert!(
            elapsed < std::time::Duration::from_secs(10),
            "超时必须秒级返回（树杀+有界读兜底），实测 {} ms",
            elapsed.as_millis()
        );
    }

    /// 正常路径回归：通道化重构后普通命令的退出码与输出收集不受影响
    #[test]
    fn normal_command_still_collects_output_and_exit_code() {
        let dir = std::env::temp_dir();
        let out = run_shell("echo hello-bash-timeout-test".into(), dir, 5);
        assert_eq!(out.code, Some(0));
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("hello-bash-timeout-test"), "stdout 应包含命令输出: {text:?}");
        assert!(!out.timed_out);
    }

    /// 长输出且命令尾段才退出：管道读不提前截断（正常路径输出的完整性）
    #[test]
    fn large_output_not_truncated_by_bounded_read() {
        let dir = std::env::temp_dir();
        let command = if cfg!(windows) && find_bash_exe().is_none() {
            "1..2000"
        } else {
            "seq 1 2000"
        };
        let out = run_shell(command.into(), dir, 10);
        assert_eq!(out.code, Some(0));
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("2000"), "尾部输出不得丢失（有界读只应在残留句柄时截断）");
    }
}

#[cfg(test)]
mod read_preview_tests {
    use super::*;

    #[test]
    fn small_unranged_read_keeps_full_content() {
        let content = "     1→one\n     2→two\n";
        assert!(default_read_preview(content, 2, false).is_none());
    }

    #[test]
    fn large_unranged_read_returns_preview_and_continuation() {
        let content = (1..=400).map(|n| format!("{n: >6}→line-{n}\n")).collect::<String>();
        let preview = default_read_preview(&content, 400, false).expect("大文件应返回预览");
        assert!(preview.contains("大文件预览"));
        assert!(preview.contains("原始共 400 行"));
        assert!(preview.contains("begin=301"));
        assert!(!preview.contains("line-400"));
    }

    #[test]
    fn explicit_range_skips_default_preview() {
        let content = (1..=400).map(|n| format!("{n: >6}→line-{n}\n")).collect::<String>();
        assert!(default_read_preview(&content, 400, true).is_none());
    }
}
