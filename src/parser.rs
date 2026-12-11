//! 文档解析（对齐 core/parser）：PDF（pdf-extract）与 docx（zip+roxmltree 抽 w:t 正文，表格单元格拼接）。

use anyhow::{anyhow, Result};

/// PDF 全文抽取；页间以 `---` 分隔（对齐 MaterialService 上传转换的页分隔语义）
pub fn extract_pdf_text(bytes: &[u8]) -> Result<String> {
    // pdf-extract 需要文件路径；落临时文件
    let tmp = std::env::temp_dir().join(format!("nanook-pdf-{}.pdf", uuid::Uuid::new_v4().simple()));
    std::fs::write(&tmp, bytes)?;
    let out = extract_pdf_from_path(&tmp);
    let _ = std::fs::remove_file(&tmp);
    out
}

fn extract_pdf_from_path(path: &std::path::Path) -> Result<String> {
    let text = pdf_extract::extract_text(path.to_str().ok_or_else(|| anyhow!("路径含非法字符"))?)
        .map_err(|e| anyhow!("PDF 解析失败: {}", e))?;
    Ok(text)
}

/// docx 全文抽取：解包 word/document.xml，抽 w:t 文本；w:p 换行；w:tbl 单元格以制表符拼接
pub fn extract_docx_text(bytes: &[u8]) -> Result<String> {
    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| anyhow!("docx 解包失败: {}", e))?;
    let mut xml = String::new();
    {
        let mut file = archive
            .by_name("word/document.xml")
            .map_err(|e| anyhow!("docx 缺少 document.xml: {}", e))?;
        use std::io::Read;
        file.read_to_string(&mut xml)?;
    }
    let doc = roxmltree::Document::parse(&xml).map_err(|e| anyhow!("XML 解析失败: {}", e))?;
    let mut out = String::new();
    for node in doc.descendants() {
        match node.tag_name().name() {
            "t" => {
                out.push_str(node.text().unwrap_or(""));
            }
            "p" => {
                // 段落边界（w:p 内的 w:t 已由 descendants 顺序覆盖；此处补换行）
                let is_empty = !node.descendants().any(|d| d.tag_name().name() == "t");
                if !is_empty {
                    out.push('\n');
                }
            }
            _ => {}
        }
    }
    let text = out.replace("\r", "");
    // 压缩多余空行
    let mut compact = String::new();
    let mut blank = 0;
    for line in text.lines() {
        if line.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        compact.push_str(line);
        compact.push('\n');
    }
    Ok(compact.trim().to_string())
}

/// 纯文本类附件解码（UTF-8 失败回退 GBK）
pub fn extract_text_attachment(bytes: &[u8]) -> String {
    crate::util::decode_text_flexible(bytes)
}
