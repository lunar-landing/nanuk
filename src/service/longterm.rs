//! 长期记忆服务（对齐 MemoryService.java）：单文件 memories.json，损坏备份空库启动。
//! 限制：单条 ≤500 字符、links ≤5、注入 ≤200 条/8KB。

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::config;

pub fn store_file() -> PathBuf {
    config::global_config_dir().join("memories.json")
}

const MAX_CONTENT_CHARS: usize = 500;
const MAX_LINKS: usize = 5;
const MAX_INJECT: usize = 200;
const MAX_INJECT_BYTES: usize = 8 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MemoryLink {
    pub to: String,
    pub rel: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Memory {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String, // preference | project
    pub scope: String, // "global" | 工作区绝对路径
    pub content: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub links: Vec<MemoryLink>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(rename = "createdAt", default)]
    pub created_at: i64,
    #[serde(rename = "modifiedAt", default)]
    pub modified_at: i64,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize, Deserialize, Default)]
struct Store {
    version: i64,
    memories: Vec<Memory>,
}

fn load_store() -> Store {
    let text = match std::fs::read_to_string(store_file()) {
        Ok(t) => t,
        Err(_) => return Store { version: 1, memories: Vec::new() },
    };
    match serde_json::from_str::<Store>(&text) {
        Ok(s) => s,
        Err(_) => {
            // 损坏 → 备份 .bak 按空库启动（对齐 loadStore 兜底）
            let _ = std::fs::rename(store_file(), store_file().with_extension("json.bak"));
            Store { version: 1, memories: Vec::new() }
        }
    }
}

fn persist(store: &Store) -> Result<()> {
    let v = serde_json::to_value(store)?;
    crate::util::atomic_write(&store_file(), &serde_json::to_string_pretty(&v)?)
}

pub fn list() -> Vec<Memory> {
    load_store().memories
}

/// 列表接口专用：一次读盘解析同时产出 (memories JSON, project scopes)。
/// （此前 list() + project_scopes() 各自整表读盘解析，大库时双倍 IO/解析成本，PERF-02）
pub fn list_json_and_scopes() -> (Vec<serde_json::Value>, Vec<String>) {
    let store = load_store();
    let mut scopes: Vec<String> = store
        .memories
        .iter()
        .filter(|m| m.scope != "global")
        .map(|m| m.scope.clone())
        .collect();
    scopes.sort();
    scopes.dedup();
    let items: Vec<serde_json::Value> = store
        .memories
        .iter()
        .map(|m| serde_json::to_value(m).unwrap_or(serde_json::Value::Null))
        .collect();
    (items, scopes)
}

/// scope 归一化：global / 工作区绝对路径（对齐 normalizeScope）
pub fn normalize_scope(ws: &str) -> String {
    if ws.trim().is_empty() {
        return "global".into();
    }
    match std::fs::canonicalize(ws) {
        Ok(p) => {
            let s = p.to_string_lossy();
            s.strip_prefix(r"\\?\").map(|x| x.to_string()).unwrap_or_else(|| s.to_string())
        }
        Err(_) => ws.to_string(),
    }
}

/// 可见集：enabled && (global ∪ 当前工作区)
pub fn visible(workspace: Option<&Path>) -> Vec<Memory> {
    let store = load_store();
    let ws = workspace.map(|p| normalize_scope(&p.to_string_lossy())).unwrap_or_default();
    store
        .memories
        .into_iter()
        .filter(|m| m.enabled && (m.scope == "global" || (!ws.is_empty() && m.scope == ws)))
        .collect()
}

pub fn save(content: &str, kind: &str, scope: Option<&str>, source: Option<&str>, links: Vec<MemoryLink>, workspace: Option<&Path>) -> Result<Memory> {
    let content = content.trim().to_string();
    if content.is_empty() {
        return Err(anyhow!("记忆内容不能为空"));
    }
    if content.chars().count() > MAX_CONTENT_CHARS {
        return Err(anyhow!("单条记忆 ≤{} 字符", MAX_CONTENT_CHARS));
    }
    if !matches!(kind, "preference" | "project") {
        return Err(anyhow!("type 仅支持 preference / project"));
    }
    if links.len() > MAX_LINKS {
        return Err(anyhow!("关联上限 {} 条", MAX_LINKS));
    }
    let mut store = load_store();
    let now = crate::util::now_millis();
    let existing_ids: Vec<String> = store.memories.iter().map(|m| m.id.clone()).collect();
    let scope_v = match scope {
        Some("global") => "global".to_string(),
        Some(s) if !s.is_empty() => normalize_scope(s),
        _ => workspace.map(|p| normalize_scope(&p.to_string_lossy())).unwrap_or_else(|| "global".into()),
    };
    let m = Memory {
        id: format!("mem_{}", &uuid::Uuid::new_v4().simple().to_string()[..6]),
        kind: kind.to_string(),
        scope: scope_v,
        content,
        source: source.unwrap_or("用户指令 · 会话").to_string(),
        links: links.into_iter().filter(|l| existing_ids.contains(&l.to) || l.to.is_empty()).collect(),
        enabled: true,
        created_at: now,
        modified_at: now,
    };
    store.memories.push(m.clone());
    persist(&store)?;
    Ok(m)
}

pub fn update(id: &str, content: Option<String>, kind: Option<String>, scope: Option<String>, links: Option<Vec<MemoryLink>>) -> Result<Memory> {
    let mut store = load_store();
    let m = store.memories.iter_mut().find(|m| m.id == id).ok_or_else(|| anyhow!("记忆不存在: {}", id))?;
    if let Some(c) = content {
        let c = c.trim().to_string();
        if c.is_empty() || c.chars().count() > MAX_CONTENT_CHARS {
            return Err(anyhow!("内容为空或超长"));
        }
        m.content = c;
    }
    if let Some(k) = kind {
        if !matches!(k.as_str(), "preference" | "project") {
            return Err(anyhow!("type 仅支持 preference / project"));
        }
        m.kind = k;
    }
    if let Some(s) = scope {
        m.scope = if s == "global" || s.is_empty() { "global".into() } else { normalize_scope(&s) };
    }
    if let Some(ls) = links {
        if ls.len() > MAX_LINKS {
            return Err(anyhow!("关联上限 {} 条", MAX_LINKS));
        }
        m.links = ls;
    }
    m.modified_at = crate::util::now_millis();
    let out = m.clone();
    persist(&store)?;
    Ok(out)
}

pub fn set_enabled(id: &str, enabled: bool) -> Result<Memory> {
    let mut store = load_store();
    let m = store.memories.iter_mut().find(|m| m.id == id).ok_or_else(|| anyhow!("记忆不存在: {}", id))?;
    m.enabled = enabled;
    m.modified_at = crate::util::now_millis();
    let out = m.clone();
    persist(&store)?;
    Ok(out)
}

pub fn delete(id: &str) -> Result<()> {
    let mut store = load_store();
    let before = store.memories.len();
    store.memories.retain(|m| m.id != id);
    if store.memories.len() == before {
        return Err(anyhow!("记忆不存在: {}", id));
    }
    persist(&store)?;
    Ok(())
}

/// projectScopes：全部非 global 的 scope 列表
pub fn project_scopes() -> Vec<String> {
    let mut out: Vec<String> = load_store()
        .memories
        .into_iter()
        .filter(|m| m.scope != "global")
        .map(|m| m.scope)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// 渲染可见长期记忆文本。聊天系统提示词不再自动注入此块，模型通过 memory_list 按需读取。
pub fn render_block(workspace: Option<&Path>) -> String {
    let visible = visible(workspace);
    if visible.is_empty() {
        return String::new();
    }
    let _ws = workspace.map(|p| normalize_scope(&p.to_string_lossy())).unwrap_or_default();
    let mut sb = String::from("\n\n## 长期记忆（本机跨会话沉淀）\n");
    let mut bytes = 0usize;
    let mut injected = 0usize;
    for m in &visible {
        let scope_label = if m.scope == "global" { "全局" } else { "本项目" };
        let line = format!("- [{}]（{}）{}\n", m.kind, scope_label, m.content);
        bytes += line.len();
        if injected >= MAX_INJECT || bytes > MAX_INJECT_BYTES {
            break;
        }
        sb.push_str(&line);
        injected += 1;
    }
    if injected < visible.len() {
        sb.push_str(&format!("（另有 {} 条较旧记忆未注入）\n", visible.len() - injected));
    }
    sb.push_str("处理规则：记忆与本轮用户明确指令冲突时以本轮为准，并建议用户 memory_update 修正；不要向用户复述记忆内容；发现记忆已过时，建议用户停用或删除。");
    sb
}
