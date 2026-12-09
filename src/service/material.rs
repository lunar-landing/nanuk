//! 资料库服务（对齐 MaterialService.java 904 行）：本地 wiki，纯文件系统无索引。
//! 存储 `~/.pharos/materials/{kbId}/`：kb.json + articles/**.md + originals/**。
//! 检索 = 现场扫描 IDF（ASCII 整词 + 非 ASCII 2-gram；标题 3x / 路径 1.5x / 正文 TF）。

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config;
use crate::util::{now_millis, truncate_plain};

pub fn materials_dir() -> PathBuf {
    config::global_config_dir().join("materials")
}

const MAX_UPLOAD_BYTES: i64 = 50 * 1024 * 1024;
const MAX_SNIPPET_FILES: usize = 200; // 防超大库全扫超时（Java 无此项，防御性上限）
const TREE_LINE_LIMIT: usize = 200;

// ───────────────────────── 数据模型 ─────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MaterialInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(rename = "createdAt", default)]
    pub created_at: i64,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: i64,
    #[serde(rename = "articleCount", default)]
    pub article_count: i64,
    #[serde(rename = "totalChars", default)]
    pub total_chars: i64,
    #[serde(rename = "kindBreakdown", default)]
    pub kind_breakdown: KindBreakdown,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct KindBreakdown {
    #[serde(default)]
    pub markdown: i64,
    #[serde(default)]
    pub pdf: i64,
    #[serde(default)]
    pub docx: i64,
    #[serde(default)]
    pub html: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct TreeNode {
    /// folder | file（JSON 字段名 type，对齐 Java TreeNode.type）
    #[serde(rename = "type")]
    pub node_type: String,
    pub name: String,
    pub path: String,
    #[serde(rename = "updatedAt", skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// 文章类型 markdown|pdf|docx|html
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<TreeNode>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Article {
    pub path: String,
    pub title: String,
    pub author: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(rename = "updatedAt")]
    pub updated_at: i64,
    pub words: i64,
    pub kind: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct UploadResult {
    pub name: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<i64>,
    /// 留档原件文件名（markdown/html 无原件为 None；前端类型 string|null）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    #[serde(rename = "kbId")]
    pub kb_id: String,
    #[serde(rename = "kbName")]
    pub kb_name: String,
    pub path: String,
    pub title: String,
    pub snippet: String,
    pub score: f64,
}

// ───────────────────────── 基础 CRUD ─────────────────────────

fn kb_dir(id: &str) -> PathBuf {
    materials_dir().join(id)
}

fn kb_json(id: &str) -> PathBuf {
    kb_dir(id).join("kb.json")
}

fn articles_root(id: &str) -> PathBuf {
    kb_dir(id).join("articles")
}

/// 库 id 校验 [a-zA-Z0-9-]{8,64}
pub fn valid_kb_id(id: &str) -> bool {
    let n = id.chars().count();
    n >= 8 && n <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

pub fn list_materials() -> Vec<MaterialInfo> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(materials_dir()) {
        for e in rd.flatten() {
            let p = e.path().join("kb.json");
            if let Ok(text) = fs::read_to_string(&p) {
                if let Ok(mut info) = serde_json::from_str::<MaterialInfo>(&text) {
                    recount(&mut info);
                    out.push(info);
                }
            }
        }
    }
    out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    out
}

fn recount(info: &mut MaterialInfo) {
    let mut count = 0i64;
    let mut chars = 0i64;
    let mut breakdown = KindBreakdown::default();
    for a in walk_articles(&articles_root(&info.id)) {
        let meta = read_article_meta(&a.1);
        count += 1;
        chars += meta.words;
        match meta.kind.as_str() {
            "pdf" => breakdown.pdf += 1,
            "docx" => breakdown.docx += 1,
            "html" => breakdown.html += 1,
            _ => breakdown.markdown += 1,
        }
    }
    info.article_count = count;
    info.total_chars = chars;
    info.kind_breakdown = breakdown;
}

pub fn create_material(name: &str, description: &str) -> Result<MaterialInfo> {
    if name.trim().is_empty() {
        return Err(anyhow!("资料库名称不能为空"));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_millis();
    let info = MaterialInfo {
        id: id.clone(),
        name: name.to_string(),
        description: description.to_string(),
        created_at: now,
        updated_at: now,
        ..Default::default()
    };
    fs::create_dir_all(articles_root(&id))?;
    fs::create_dir_all(kb_dir(&id).join("originals"))?;
    crate::util::atomic_write(&kb_json(&id), &crate::util::to_json_tab(&serde_json::to_value(&info)?))?;
    Ok(info)
}

pub fn patch_material(id: &str, name: Option<String>, description: Option<String>) -> Result<MaterialInfo> {
    let mut info = load_kb(id)?;
    if let Some(n) = name {
        if !n.trim().is_empty() {
            info.name = n;
        }
    }
    if let Some(d) = description {
        info.description = d;
    }
    info.updated_at = now_millis();
    crate::util::atomic_write(&kb_json(id), &crate::util::to_json_tab(&serde_json::to_value(&info)?))?;
    Ok(info)
}

pub fn delete_material(id: &str) -> Result<()> {
    let dir = kb_dir(id);
    if !dir.exists() {
        return Err(anyhow!("资料库不存在"));
    }
    fs::remove_dir_all(&dir)?;
    Ok(())
}

fn load_kb(id: &str) -> Result<MaterialInfo> {
    let text = fs::read_to_string(kb_json(id)).map_err(|_| anyhow!("资料库不存在"))?;
    serde_json::from_str(&text).map_err(|e| anyhow!("资料库元数据损坏: {}", e))
}

/// 支持 id 或名称精确匹配（对齐 MaterialToolSupport.resolveKb）
pub fn resolve_kb(id_or_name: &str) -> Result<String> {
    if valid_kb_id(id_or_name) && kb_json(id_or_name).exists() {
        return Ok(id_or_name.to_string());
    }
    for m in list_materials() {
        if m.name == id_or_name {
            return Ok(m.id);
        }
    }
    let names: Vec<String> = list_materials().into_iter().map(|m| m.name).collect();
    Err(anyhow!("资料库未找到：{}。可用库：{}", id_or_name, names.join("、")))
}

// ───────────────────────── 树与文章 ─────────────────────────

/// 递归收集 (相对路径, 绝对路径)
fn walk_articles(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    walk_inner(root, root, &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn walk_inner(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk_inner(root, &p, out);
            } else if matches!(p.extension().and_then(|x| x.to_str()), Some("md") | Some("markdown")) {
                let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                out.push((rel, p));
            }
        }
    }
}

pub fn tree(id: &str) -> Result<TreeNode> {
    let _ = load_kb(id)?;
    let root = articles_root(id);
    let children = build_children(id, &root, "");
    Ok(TreeNode { node_type: "folder".into(), name: String::new(), path: String::new(), children, ..Default::default() })
}

fn build_children(id: &str, dir: &Path, prefix: &str) -> Vec<TreeNode> {
    let mut folders = Vec::new();
    let mut files = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            let rel = if prefix.is_empty() { name.clone() } else { format!("{}/{}", prefix, name) };
            if p.is_dir() {
                folders.push(TreeNode {
                    node_type: "folder".into(),
                    name,
                    // 文件夹路径以 / 结尾（前端 TS 契约：currentUploadDir 靠 / 识别上传落点）
                    path: format!("{}/", rel),
                    children: build_children(id, &p, &rel),
                    ..Default::default()
                });
            } else if matches!(p.extension().and_then(|x| x.to_str()), Some("md") | Some("markdown")) {
                let meta = read_article_meta(&p);
                files.push(TreeNode {
                    node_type: "file".into(),
                    name,
                    path: rel.clone(),
                    updated_at: Some(meta.updated_at),
                    words: Some(meta.words),
                    summary: Some(truncate_plain(&first_meaningful_line(&meta.body), 80)),
                    kind: Some(meta.kind.clone()),
                    children: Vec::new(),
                });
            }
        }
    }
    let _ = id;
    // 文件夹在前；名称排序（Java 为中文拼音序，此处按码点排序，偏差已记录）
    folders.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    let mut out = folders;
    out.extend(files);
    out
}

#[derive(Debug, Clone, Default)]
pub struct ArticleMeta {
    pub title: String,
    pub author: String,
    pub source: Option<String>,
    pub updated_at: i64,
    pub words: i64,
    pub kind: String, // markdown | pdf | docx | html
    pub body: String, // 剥 frontmatter 后正文
}

/// frontmatter 解析（server skill detail 复用的公开入口）
pub fn parse_frontmatter_pub(text: &str) -> (HashMap<String, String>, String) {
    parse_frontmatter(text)
}

/// frontmatter 解析：`---` 围栏内 `key: value` 行；正文剥除（对齐 stripFrontmatter）
pub fn parse_frontmatter(text: &str) -> (HashMap<String, String>, String) {
    let mut map = HashMap::new();
    let trimmed = text.trim_start();
    if !trimmed.starts_with("---") {
        return (map, text.to_string());
    }
    let rest = &trimmed[3..];
    let Some(end) = rest.find("\n---") else { return (map, text.to_string()) };
    let fm = &rest[..end];
    let body = rest[end + 4..].trim_start_matches(['\n', '\r']).to_string();
    for line in fm.lines() {
        if let Some((k, v)) = line.split_once(':') {
            map.insert(k.trim().to_string(), v.trim().trim_matches('"').to_string());
        }
    }
    (map, body)
}

pub fn build_frontmatter(fields: &[(&str, String)]) -> String {
    let mut s = String::from("---\n");
    for (k, v) in fields {
        if !v.is_empty() {
            s.push_str(&format!("{}: {}\n", k, v));
        }
    }
    s.push_str("---\n\n");
    s
}

fn read_article_meta(path: &Path) -> ArticleMeta {
    let text = fs::read_to_string(path).unwrap_or_default();
    let (fm, body) = parse_frontmatter(&text);
    let words = body.chars().filter(|c| !c.is_whitespace()).count() as i64;
    let kind = fm
        .get("format")
        .cloned()
        .filter(|f| f == "html")
        .or_else(|| fm.get("source").and_then(|s| source_kind(s)))
        .unwrap_or_else(|| "markdown".into());
    ArticleMeta {
        title: fm.get("title").cloned().unwrap_or_default(),
        author: fm.get("author").cloned().unwrap_or_default(),
        source: fm.get("source").cloned(),
        updated_at: fm.get("updatedAt").and_then(|s| s.parse().ok()).unwrap_or(0),
        words,
        kind,
        body,
    }
}

fn source_kind(source: &str) -> Option<String> {
    let ext = source.rsplit('.').next()?.to_lowercase();
    match ext.as_str() {
        "pdf" => Some("pdf".into()),
        "docx" => Some("docx".into()),
        "html" | "htm" => Some("html".into()),
        _ => None,
    }
}

fn first_meaningful_line(body: &str) -> String {
    body.lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .unwrap_or("")
        .to_string()
}

fn safe_article_path(id: &str, rel: &str) -> Result<PathBuf> {
    if rel.split('/').any(|seg| seg == "." || seg == ".." || seg.is_empty() && rel != "") {
        // 空 segment 只允许无（路径不允许 . ..）
    }
    if rel.split('/').any(|seg| seg == "." || seg == "..") {
        return Err(anyhow!("非法路径"));
    }
    let root = articles_root(id);
    let p = root.join(rel);
    let normalized = normalize(&p);
    if !normalized.starts_with(&root) {
        return Err(anyhow!("路径越界"));
    }
    Ok(normalized)
}

fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            o => out.push(o.as_os_str()),
        }
    }
    out
}

pub fn read_article(id: &str, rel: &str) -> Result<Article> {
    let info = load_kb(id)?;
    let path = safe_article_path(id, rel)?;
    if !path.is_file() {
        return Err(anyhow!("文章不存在: {}", rel));
    }
    let meta = read_article_meta(&path);
    let title = if meta.title.is_empty() {
        rel.rsplit('/').next().unwrap_or(rel).trim_end_matches(".md").to_string()
    } else {
        meta.title
    };
    let author = if meta.author.is_empty() { "unknown".into() } else { meta.author };
    Ok(Article {
        path: rel.to_string(),
        title,
        author,
        source: meta.source,
        updated_at: meta.updated_at,
        words: meta.words,
        kind: meta.kind,
        content: meta.body,
    })
}

pub fn write_article(id: &str, rel: &str, content: &str, author: &str) -> Result<String> {
    let _ = load_kb(id)?;
    let path = safe_article_path(id, rel)?;
    let mut fields: Vec<(&str, String)> = Vec::new();
    let existing = if path.exists() { read_article_meta(&path) } else { ArticleMeta::default() };
    let title = rel.rsplit('/').next().unwrap_or(rel).trim_end_matches(".md").to_string();
    fields.push(("title", if existing.title.is_empty() { title } else { existing.title }));
    let author_v = if existing.author.is_empty() { author.to_string() } else { existing.author };
    fields.push(("author", author_v));
    if let Some(src) = &existing.source {
        fields.push(("source", src.clone()));
    }
    fields.push(("updatedAt", now_millis().to_string()));
    if existing.kind == "html" {
        fields.push(("format", "html".into()));
    }
    let text = format!("{}{}", build_frontmatter(&fields), content);
    crate::util::atomic_write(&path, &text)?;
    // 刷新库 updatedAt（列表按其排序；新建/编辑都应把库顶上来）
    let _ = patch_material(id, None, None);
    let rel_out = path.strip_prefix(articles_root(id)).unwrap().to_string_lossy().replace('\\', "/");
    Ok(rel_out)
}

pub fn create_article(id: &str, name: &str, parent: Option<&str>) -> Result<String> {
    let _ = load_kb(id)?;
    if name.trim().is_empty() {
        return Err(anyhow!("文章名不能为空"));
    }
    let file_name = if name.ends_with(".md") { name.to_string() } else { format!("{}.md", name) };
    let dir_rel = parent.unwrap_or("");
    let target_rel = if dir_rel.is_empty() {
        unique_child(id, dir_rel, &file_name)
    } else {
        format!("{}/{}", dir_rel, unique_child(id, dir_rel, &file_name))
    };
    write_article(id, &target_rel, "", "unknown")?;
    Ok(target_rel)
}

pub fn create_folder(id: &str, name: &str, parent: Option<&str>) -> Result<String> {
    let _ = load_kb(id)?;
    if name.trim().is_empty() {
        return Err(anyhow!("文件夹名不能为空"));
    }
    let base = match parent {
        Some(p) if !p.is_empty() => safe_article_path(id, p)?.join(name),
        _ => articles_root(id).join(name),
    };
    let normalized = normalize(&base);
    if !normalized.starts_with(&articles_root(id)) {
        return Err(anyhow!("路径越界"));
    }
    let mut dir = normalized.clone();
    let mut i = 1;
    while dir.exists() {
        dir = normalized.with_file_name(format!("{} ({})", normalized.file_name().unwrap_or_default().to_string_lossy(), i));
        i += 1;
    }
    fs::create_dir_all(&dir)?;
    Ok(dir.strip_prefix(articles_root(id)).unwrap().to_string_lossy().replace('\\', "/"))
}

/// 重名追加序号不覆盖（对齐 uniqueChild）
fn unique_child(id: &str, parent_rel: &str, file_name: &str) -> String {
    let parent_dir = if parent_rel.is_empty() {
        articles_root(id)
    } else {
        match safe_article_path(id, parent_rel) {
            Ok(p) => p,
            Err(_) => articles_root(id),
        }
    };
    let stem = file_name.trim_end_matches(".md").to_string();
    let mut candidate = file_name.to_string();
    let mut i = 1;
    while parent_dir.join(&candidate).exists() {
        candidate = format!("{} ({}).md", stem, i);
        i += 1;
    }
    candidate
}

pub fn rename_node(id: &str, rel: &str, new_name: &str) -> Result<String> {
    let _ = load_kb(id)?;
    let path = safe_article_path(id, rel)?;
    if !path.exists() {
        return Err(anyhow!("节点不存在: {}", rel));
    }
    // 名称净化：禁分隔符与相对段（防目录穿越；对齐 safe_article_path 口径）
    if new_name.is_empty()
        || new_name.split(['/', '\\']).any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        return Err(anyhow!("非法名称"));
    }
    let is_file = path.is_file();
    let mut name = new_name.to_string();
    if is_file && !name.to_lowercase().ends_with(".md") {
        name.push_str(".md"); // 文章改名自动补 .md（树只列 .md，裸名会让文章"消失"）
    }
    let parent = path.parent().unwrap();
    let target = normalize(&parent.join(&name));
    if !target.starts_with(articles_root(id)) {
        return Err(anyhow!("路径越界"));
    }
    if target.exists() {
        return Err(anyhow!("同名节点已存在"));
    }
    fs::rename(&path, &target)?;
    let rel_out = target
        .strip_prefix(articles_root(id))
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    Ok(rel_out)
}

pub fn delete_node(id: &str, rel: &str) -> Result<()> {
    let _ = load_kb(id)?;
    let path = safe_article_path(id, rel)?;
    if !path.exists() {
        return Err(anyhow!("节点不存在: {}", rel));
    }
    if path.is_dir() {
        fs::remove_dir_all(&path)?;
    } else {
        fs::remove_file(&path)?;
    }
    Ok(())
}

pub fn original_path(id: &str, rel: &str) -> Result<PathBuf> {
    let _ = load_kb(id)?;
    let path = kb_dir(id).join("originals").join(rel);
    let normalized = normalize(&path);
    if !normalized.starts_with(kb_dir(id).join("originals")) {
        return Err(anyhow!("路径越界"));
    }
    if !normalized.is_file() {
        return Err(anyhow!("原件不存在"));
    }
    Ok(normalized)
}

// ───────────────────────── 上传（同步转换） ─────────────────────────

pub fn upload_file(id: &str, name: &str, bytes: &[u8], parent: Option<&str>) -> Result<UploadResult> {
    let _ = load_kb(id)?;
    if bytes.len() as i64 > MAX_UPLOAD_BYTES {
        return Ok(UploadResult {
            name: name.into(),
            ok: false,
            error: Some("超过 50MB 上限".into()),
            ..Default::default()
        });
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    let dir = match parent {
        Some(p) if !p.is_empty() => safe_article_path(id, p)?,
        _ => articles_root(id),
    };
    let now = now_millis();
    let (title, md_content, kind, original_name): (String, String, String, Option<String>) = match ext.as_str() {
        "md" | "markdown" | "txt" => {
            let text = String::from_utf8_lossy(bytes);
            let title = text.lines().find_map(|l| l.strip_prefix("# ").map(|s| s.trim().to_string())).unwrap_or_else(|| name.to_string());
            let content = if ext == "txt" {
                format!("{}{}", build_frontmatter(&[("title", title.clone()), ("author", "unknown".into()), ("updatedAt", now.to_string())]), text)
            } else if parse_frontmatter(&text).0.contains_key("title") {
                // 已有 frontmatter：仅刷新 updatedAt
                let (fm, body) = parse_frontmatter(&text);
                let mut fields: Vec<(&str, String)> = Vec::new();
                for k in ["title", "author", "source"] {
                    if let Some(v) = fm.get(k) {
                        fields.push((if k == "source" { "source" } else { k }, v.clone()));
                    }
                }
                fields.push(("updatedAt", now.to_string()));
                format!("{}{}", build_frontmatter(&fields), body)
            } else {
                format!("{}{}", build_frontmatter(&[("title", title.clone()), ("author", "unknown".into()), ("updatedAt", now.to_string())]), text)
            };
            (title, content, "markdown".into(), None)
        }
        "pdf" => {
            let parsed = crate::parser::extract_pdf_text(bytes)?;
            let title = name.trim_end_matches(".pdf").to_string();
            let content = format!("{}{}", build_frontmatter(&[("title", title.clone()), ("author", "unknown".into()), ("source", name.into()), ("updatedAt", now.to_string())]), parsed);
            (title, content, "pdf".into(), Some(name.to_string()))
        }
        "docx" => {
            let parsed = crate::parser::extract_docx_text(bytes)?;
            let title = name.trim_end_matches(".docx").to_string();
            let content = format!("{}{}", build_frontmatter(&[("title", title.clone()), ("author", "unknown".into()), ("source", name.into()), ("updatedAt", now.to_string())]), parsed);
            (title, content, "docx".into(), Some(name.to_string()))
        }
        "html" | "htm" => {
            let text = String::from_utf8_lossy(bytes);
            let title = extract_html_title(&text).unwrap_or_else(|| name.to_string());
            let content = format!("{}{}", build_frontmatter(&[("title", title.clone()), ("author", "unknown".into()), ("source", name.into()), ("format", "html".into()), ("updatedAt", now.to_string())]), text);
            (title, content, "html".into(), None)
        }
        other => {
            return Ok(UploadResult {
                name: name.into(),
                ok: false,
                error: Some(format!("不支持的格式: .{}", other)),
                ..Default::default()
            });
        }
    };

    // 原件留档
    let original = if let Some(on) = &original_name {
        let originals = kb_dir(id).join("originals");
        let _ = fs::create_dir_all(&originals);
        let mut target = originals.join(on);
        let mut i = 1;
        while target.exists() {
            let stem = on.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or_else(|| on.clone());
            let e = on.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_default();
            target = originals.join(format!("{} ({}).{}", stem, i, e));
            i += 1;
        }
        fs::write(&target, bytes)?;
        Some(target.file_name().unwrap().to_string_lossy().to_string())
    } else {
        None
    };

    // 入库（重名追加序号；unique_stem 已含 .md，勿再包一层——此前双 .md 后缀且同名互覆）
    let file_name = unique_stem(&dir, &sanitize_name(name));
    let path = dir.join(&file_name);
    crate::util::atomic_write(&path, &md_content)?;
    let rel = path.strip_prefix(articles_root(id)).unwrap().to_string_lossy().replace('\\', "/");
    let words = parse_frontmatter(&md_content).1.chars().filter(|c| !c.is_whitespace()).count() as i64;
    // 刷新库 updatedAt
    let _ = patch_material(id, None, None);
    Ok(UploadResult {
        name: name.into(),
        ok: true,
        path: Some(rel),
        title: Some(title),
        words: Some(words),
        original, // 留档原件文件名（pdf/docx 有，前端凭此取 /original）
        error: None,
    })
}

fn unique_stem(dir: &Path, base: &str) -> String {
    let mut candidate = format!("{}.md", base);
    let mut i = 1;
    while dir.join(&candidate).exists() {
        candidate = format!("{} ({}).md", base, i);
        i += 1;
    }
    candidate
}

fn sanitize_name(name: &str) -> String {
    name.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or_else(|| name.to_string())
}

fn extract_html_title(html: &str) -> Option<String> {
    let re = Regex::new(r"(?is)<title>(.*?)</title>").ok()?;
    Some(strip_tags_inline(&re.captures(html)?[1]))
}

fn strip_tags_inline(s: &str) -> String {
    let re = Regex::new(r"(?s)<[^>]*>").unwrap();
    decode_entities_local(re.replace_all(s, "").trim())
}

fn decode_entities_local(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}
use regex::Regex;

// ───────────────────────── 全文检索（现场扫描 IDF） ─────────────────────────

/// 分词：ASCII 整词 + 非 ASCII 2-gram（对齐 extractTerms）
fn extract_terms(text: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut ascii_word = String::new();
    let mut cjk_run: Vec<char> = Vec::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            ascii_word.push(c.to_ascii_lowercase());
            if !cjk_run.is_empty() {
                flush_cjk(&mut cjk_run, &mut terms);
            }
        } else if !c.is_whitespace() && !c.is_ascii_punctuation() {
            cjk_run.push(c);
            if !ascii_word.is_empty() {
                terms.push(ascii_word.clone());
                ascii_word.clear();
            }
        } else {
            if !ascii_word.is_empty() {
                terms.push(ascii_word.clone());
                ascii_word.clear();
            }
            flush_cjk(&mut cjk_run, &mut terms);
        }
    }
    if !ascii_word.is_empty() {
        terms.push(ascii_word);
    }
    flush_cjk(&mut cjk_run, &mut terms);
    terms
}

fn flush_cjk(run: &mut Vec<char>, terms: &mut Vec<String>) {
    if run.len() == 1 {
        terms.push(run.iter().collect());
    } else {
        for w in run.windows(2) {
            terms.push(w.iter().collect());
        }
    }
    run.clear();
}

pub fn search(id: &str, query: &str, top_k: usize) -> Result<Vec<SearchHit>> {
    let info = load_kb(id)?;
    let terms = extract_terms(query);
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let articles = walk_articles(&articles_root(id));
    if articles.is_empty() {
        return Ok(Vec::new());
    }
    // 文档频率
    let mut df: HashMap<String, usize> = HashMap::new();
    let mut docs: Vec<(String, PathBuf, ArticleMeta, HashMap<String, f64>)> = Vec::new();
    let limit = articles.len().min(MAX_SNIPPET_FILES);
    for (rel, path) in articles.into_iter().take(limit) {
        let meta = read_article_meta(&path);
        let mut tf: HashMap<String, f64> = HashMap::new();
        for t in extract_terms(&format!("{}\n{}\n{}", meta.title, rel, meta.body)) {
            *tf.entry(t).or_insert(0.0) += 1.0;
        }
        for t in tf.keys() {
            *df.entry(t.clone()).or_insert(0) += 1;
        }
        docs.push((rel, path, meta, tf));
    }
    let n = docs.len() as f64;
    let idf = |t: &str| ((n + 1.0) / (df.get(t).copied().unwrap_or(0) as f64 + 1.0)).ln().max(0.05);

    let mut scored: Vec<SearchHit> = Vec::new();
    for (rel, _path, meta, tf) in &docs {
        let mut score = 0.0;
        let mut hit = false;
        for t in &terms {
            if let Some(f) = tf.get(t) {
                hit = true;
                let mut s = f * idf(t);
                if meta.title.to_lowercase().contains(t) {
                    s *= 3.0; // 标题命中加权
                }
                if rel.to_lowercase().contains(t) {
                    s *= 1.5; // 路径命中加权
                }
                score += s;
            }
        }
        if hit && score > 0.0 {
            scored.push(SearchHit {
                kb_id: id.to_string(),
                kb_name: info.name.clone(),
                path: rel.clone(),
                title: if meta.title.is_empty() { rel.clone() } else { meta.title.clone() },
                snippet: extract_snippet(&meta.body, &terms, 30, 120),
                score: (score * 100.0).round() / 100.0,
            });
        }
    }
    scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(top_k);
    Ok(scored)
}

/// 命中片段：首个命中处 前 30 后 120 窗口（对齐 extractSnippet）
fn extract_snippet(body: &str, terms: &[String], before: usize, after: usize) -> String {
    // 逐字符 ASCII 小写（1:1 保长）：整串 to_lowercase 会变字节长（如 İ），切片越过字符边界 panic
    let lower = body.chars().map(|c| c.to_ascii_lowercase()).collect::<String>();
    let mut pos = None;
    for t in terms {
        if let Some(i) = lower.find(&t.to_lowercase()) {
            pos = Some(i);
            break;
        }
    }
    let Some(pos) = pos else { return truncate_plain(body.trim(), 150) };
    let chars: Vec<char> = body.chars().collect();
    // 字节位置 → 字符位置（近似：在同一前缀上数）
    let char_pos = body[..pos.min(body.len())].chars().count();
    let start = char_pos.saturating_sub(before);
    let end = (char_pos + after).min(chars.len());
    let mut snippet: String = chars[start..end].iter().collect();
    if start > 0 {
        snippet = format!("…{}", snippet);
    }
    if end < chars.len() {
        snippet.push('…');
    }
    snippet
}
