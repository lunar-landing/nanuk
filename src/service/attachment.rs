//! 附件服务（对齐 AttachmentService.java）：上传换回执 id，发消息携带 id。
//! 仓库 `~/.nanook/sessions/{sid}/files/{id}/`：meta.json + payload.bin(图片) | payload.md(文档解析文本)。
//! 限制：单消息 ≤4 个；图片 ≤5MB（png/jpg/jpeg/gif/webp）；文档 ≤20MB；注入 ≤50000 字符。

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

use base64::Engine as _;
use crate::agent::{Attachment, AttachmentKind};
use crate::service::data_store;
use crate::util::now_millis;

pub const MAX_ATTACHMENTS_PER_MESSAGE: usize = 4;
pub const MAX_IMAGE_BYTES: i64 = 5 * 1024 * 1024;
pub const MAX_DOCUMENT_BYTES: i64 = 20 * 1024 * 1024;
const MAX_INJECT_CHARS: usize = 50_000;

const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif"];
const TEXT_EXTS: &[&str] = &[
    "txt", "md", "markdown", "csv", "json", "xml", "yml", "yaml", "log", "java", "kt", "scala", "groovy", "py", "rb",
    "go", "rs", "js", "ts", "tsx", "jsx", "c", "cpp", "h", "hpp", "cs", "php", "swift", "sql", "sh", "bat", "ps1",
    "toml", "ini", "properties", "html", "htm", "css",
];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AttachmentMeta {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String, // image | document
    #[serde(rename = "contentType", default)]
    pub content_type: String,
    #[serde(default)]
    pub size: i64,
    #[serde(rename = "parsedChars", default)]
    pub parsed_chars: i64,
    #[serde(rename = "createdAt", default)]
    pub created_at: i64,
}

/// 上传回执（对齐 AttachmentController：ready/failed）
#[derive(Debug, Clone, Serialize)]
pub struct AttachmentInfo {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String, // ready | failed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

fn repo_dir(session_id: &str, attachment_id: &str) -> PathBuf {
    data_store::ensure_attachments_dir(session_id).join(attachment_id)
}

fn meta_file(session_id: &str, attachment_id: &str) -> PathBuf {
    repo_dir(session_id, attachment_id).join("meta.json")
}

pub fn store(session_id: &str, name: &str, bytes: &[u8]) -> Result<AttachmentInfo> {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    let id = uuid::Uuid::new_v4().to_string();
    let dir = repo_dir(session_id, &id);
    std::fs::create_dir_all(&dir)?;

    let (kind, content_type, parsed, payload_name): (String, String, Option<String>, &str) = if IMAGE_EXTS.contains(&ext.as_str()) {
        if bytes.len() as i64 > MAX_IMAGE_BYTES {
            return Err(anyhow!("图片超过 5MB 上限"));
        }
        let ct = format!("image/{}", if ext == "jpg" { "jpeg" } else { ext.as_str() });
        ("image".into(), ct, None, "payload.bin")
    } else if ext == "pdf" {
        if bytes.len() as i64 > MAX_DOCUMENT_BYTES {
            return Err(anyhow!("文档超过 20MB 上限"));
        }
        let text = crate::parser::extract_pdf_text(bytes)?;
        ("document".into(), "application/pdf".into(), Some(text), "payload.md")
    } else if ext == "docx" {
        if bytes.len() as i64 > MAX_DOCUMENT_BYTES {
            return Err(anyhow!("文档超过 20MB 上限"));
        }
        let text = crate::parser::extract_docx_text(bytes)?;
        ("document".into(), "application/vnd.openxmlformats-officedocument.wordprocessingml.document".into(), Some(text), "payload.md")
    } else if TEXT_EXTS.contains(&ext.as_str()) {
        if bytes.len() as i64 > MAX_DOCUMENT_BYTES {
            return Err(anyhow!("文档超过 20MB 上限"));
        }
        let text = crate::parser::extract_text_attachment(bytes);
        ("document".into(), "text/plain".into(), Some(text), "payload.md")
    } else {
        return Err(anyhow!("不支持的附件类型: .{}", ext));
    };

    let parsed_chars = parsed.as_ref().map(|t| t.chars().count() as i64).unwrap_or(0);
    let meta = AttachmentMeta {
        id: id.clone(),
        name: name.to_string(),
        kind: kind.clone(),
        content_type,
        size: bytes.len() as i64,
        parsed_chars,
        created_at: now_millis(),
    };
    std::fs::write(dir.join(payload_name), match &parsed {
        Some(t) => t.as_bytes().to_vec(),
        None => bytes.to_vec(),
    })?;
    crate::util::atomic_write(&meta_file(session_id, &id), &serde_json::to_string_pretty(&meta)?)?;
    Ok(AttachmentInfo { id, name: name.to_string(), kind, status: "ready".into(), error: None })
}

pub fn info(session_id: &str, attachment_id: &str) -> Result<AttachmentInfo> {
    let text = std::fs::read_to_string(meta_file(session_id, attachment_id)).map_err(|_| anyhow!("附件不存在"))?;
    let m: AttachmentMeta = serde_json::from_str(&text)?;
    Ok(AttachmentInfo { id: m.id, name: m.name, kind: m.kind, status: "ready".into(), error: None })
}

/// 按 ID 还原 core Attachment（图片现场 base64 编 data URI；文档读解析文本）
pub fn load(session_id: &str, attachment_id: &str) -> Result<Attachment> {
    let text = std::fs::read_to_string(meta_file(session_id, attachment_id)).map_err(|_| anyhow!("附件不存在"))?;
    let m: AttachmentMeta = serde_json::from_str(&text)?;
    let dir = repo_dir(session_id, attachment_id);
    match m.kind.as_str() {
        "image" => {
            let bytes = std::fs::read(dir.join("payload.bin"))?;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
            Ok(Attachment {
                name: m.name,
                kind: AttachmentKind::Image,
                data_url: Some(format!("data:{};base64,{}", m.content_type, b64)),
                parsed_content: None,
            })
        }
        _ => {
            let content = std::fs::read_to_string(dir.join("payload.md")).unwrap_or_default();
            let truncated = if content.chars().count() > MAX_INJECT_CHARS {
                format!("{}\n[附件内容过长，已截断]", crate::util::truncate_plain(&content, MAX_INJECT_CHARS))
            } else {
                content
            };
            Ok(Attachment {
                name: m.name,
                kind: AttachmentKind::Document,
                data_url: None,
                parsed_content: Some(truncated),
            })
        }
    }
}

/// 历史消息图片回显：按文件名扫 meta.json（对齐 findImageByName；旧版直传目录回退略）
pub fn find_image_by_name(session_id: &str, name: &str) -> Option<(Vec<u8>, String)> {
    let dir = data_store::attachments_dir(session_id);
    let entries = std::fs::read_dir(&dir).ok()?;
    for e in entries.flatten() {
        let mf = e.path().join("meta.json");
        let Ok(text) = std::fs::read_to_string(&mf) else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
        if v["name"].as_str() == Some(name) && v["type"].as_str() == Some("image") {
            let id = v["id"].as_str().unwrap_or_default().to_string();
            if let Ok(bytes) = std::fs::read(dir.join(&id).join("payload.bin")) {
                let ct = v["contentType"].as_str().unwrap_or("image/png").to_string();
                return Some((bytes, ct));
            }
        }
    }
    None
}

/// 会话删除联动清空
pub fn clear_session(session_id: &str) {
    let _ = std::fs::remove_dir_all(data_store::attachments_dir(session_id));
}

/// 校验单消息附件数上限
pub fn check_count(n: usize) -> Result<()> {
    if n > MAX_ATTACHMENTS_PER_MESSAGE {
        return Err(anyhow!("单条消息最多 {} 个附件", MAX_ATTACHMENTS_PER_MESSAGE));
    }
    Ok(())
}
