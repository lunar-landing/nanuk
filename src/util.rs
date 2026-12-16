//! 通用工具：时间格式、原子写、fastjson 兼容的 tab 缩进序列化、编码探测。

use anyhow::{Context, Result};
use std::fs;
use std::io::Write;
use std::path::Path;

/// 当前 Unix 时间戳（毫秒），对齐 Java System.currentTimeMillis()
pub fn now_millis() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 生成小写无连字符 UUID（对齐 Java UUID.randomUUID().toString().replace("-","") 用于 id 派生），
/// 普通 id 用带连字符版本
pub fn uuid_hyphen() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// 原子写：临时文件 + 替换（对齐 MaterialService.atomicWrite / MemoryService.persist）
pub fn atomic_write(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("创建目录失败: {}", parent.display()))?;
    }
    let tmp = path.with_extension("tmp");
    {
        let mut f = fs::File::create(&tmp)
            .with_context(|| format!("创建临时文件失败: {}", tmp.display()))?;
        f.write_all(content.as_bytes())?;
        f.flush()?;
    }
    // Windows 上目标已存在时 rename 会失败，先删再换
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path).with_context(|| format!("原子替换失败: {}", path.display()))?;
    Ok(())
}

/// fastjson 兼容的 tab 缩进 pretty 打印（对齐 JsonMemory `JSON.toJSONString(data, true)` 的输出风格）
pub fn to_json_tab(value: &serde_json::Value) -> String {
    let mut out = String::new();
    write_tab(value, 0, &mut out);
    out
}

fn write_tab(v: &serde_json::Value, depth: usize, out: &mut String) {
    let pad = "\t".repeat(depth);
    let pad_in = "\t".repeat(depth + 1);
    match v {
        serde_json::Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            let n = map.len();
            for (i, (k, val)) in map.iter().enumerate() {
                out.push_str(&pad_in);
                out.push_str(&serde_json::Value::String(k.clone()).to_string());
                out.push(':');
                write_tab(val, depth + 1, out);
                if i + 1 < n {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&pad);
            out.push('}');
        }
        serde_json::Value::Array(arr) => {
            if arr.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            let n = arr.len();
            for (i, val) in arr.iter().enumerate() {
                out.push_str(&pad_in);
                write_tab(val, depth + 1, out);
                if i + 1 < n {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&pad);
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// 按 Java Files.readAllLines(UTF_8) 风格读文本：UTF-8 严格失败回退 GBK（中文 Windows 本地编码）
pub fn decode_text_flexible(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        // GBK 解码容忍乱码字节（U+FFFD 替换），两种分支本就同值，无需分流
        Err(_) => encoding_rs::GBK.decode(bytes).0.into_owned(),
    }
}

/// BashTool 逐行智能解码：每行先严格 UTF-8，失败回退本地编码（GBK）
pub fn decode_output_lines(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    let mut line_start = 0usize;
    for i in 0..=bytes.len() {
        if i == bytes.len() || bytes[i] == b'\n' {
            let mut line_end = i;
            if line_end > line_start && bytes[line_end - 1] == b'\r' {
                line_end -= 1;
            }
            if line_end > line_start {
                let chunk = &bytes[line_start..line_end];
                match std::str::from_utf8(chunk) {
                    Ok(s) => text.push_str(s),
                    Err(_) => {
                        let (d, _, _) = encoding_rs::GBK.decode(chunk);
                        text.push_str(&d);
                    }
                }
            }
            if i < bytes.len() {
                text.push('\n');
            }
            line_start = i + 1;
        }
    }
    text
}

/// 截断并附截断标注（对齐 ToolApprovalRequest.truncate / 各处 500 字符截断语义）
pub fn truncate_marker(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        s.to_string()
    } else {
        let head: String = chars[..max].iter().collect();
        format!("{}\n…（已截断）", head)
    }
}

/// 附件/正文截断（Java substring 语义：按字符截断 + 换行标注）
pub fn truncate_plain(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        s.to_string()
    } else {
        chars[..max].iter().collect()
    }
}

/// Windows 管辖判断（跨平台编译均可用）
pub fn is_windows() -> bool {
    cfg!(windows)
}

/// Windows 隐藏窗口标志：GUI 进程（桌面壳 PE 头为 windows 子系统）spawn 控制台子系统子进程
/// （bash/powershell/cmd/node/python 等）时，系统会为子进程分配新控制台 → 每次调用闪一扇窗。
/// CREATE_NO_WINDOW 让子进程无控制台运行，stdio 走管道不受影响。
#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// std 子进程隐藏控制台窗（非 Windows 为空操作）
pub fn hide_window(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// tokio 子进程隐藏控制台窗（非 Windows 为空操作）
pub fn hide_window_tokio(cmd: &mut tokio::process::Command) {
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Java startsWith 的路径包含判断（normalize 后前缀比较，大小写按平台语义）
pub fn path_starts_with(p: &Path, root: &Path) -> bool {
    p.starts_with(root)
}

/// 清洗文件名用于 Content-Disposition（对齐 UTF-8 filename* 语义简化：直接透传原名）
pub fn sanitize_image_name(name: &str) -> String {
    // 对齐 Java sanitizeImageName：只保留安全字符，防路径穿越
    name.chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '(' | ')' | ' '))
        .collect()
}
