//! 产品工具族（对齐 Java 版 tool/*）：material_* ×7 + memory_* ×4。
//! 名称与描述逐字对齐 Java；输出为模型可读文本/JSON。

use async_trait::async_trait;
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::Arc;

use super::longterm::{self, MemoryLink};
use super::material;
use super::super::tools::{arg_bool, arg_str, FunctionTool, Parameter};

// ───────────────────────── 资料库工具 ─────────────────────────

fn kb_error(name: &str) -> String {
    let libs: Vec<String> = material::list_materials().into_iter().map(|m| format!("{}（{}）", m.name, m.id)).collect();
    format!("错误：资料库 '{}' 未找到。可用库：{}", name, libs.join("、"))
}

pub struct MaterialListTool;

#[async_trait]
impl FunctionTool for MaterialListTool {
    fn name(&self) -> &str {
        "material_list"
    }
    fn description(&self) -> &str {
        "列出本机全部资料库。用户提及「资料/文档/wiki」或需要背景知识时，先用本工具发现库。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, _args: &Map<String, Value>) -> String {
        let libs = material::list_materials();
        if libs.is_empty() {
            return "本机尚无资料库。可用 material_create_kb 创建。".into();
        }
        let items: Vec<Value> = libs
            .iter()
            .map(|m| serde_json::json!({"id": m.id, "name": m.name, "description": m.description, "articleCount": m.article_count, "totalChars": m.total_chars}))
            .collect();
        serde_json::json!({"libraries": items}).to_string()
    }
}

pub struct MaterialTreeTool;

#[async_trait]
impl FunctionTool for MaterialTreeTool {
    fn name(&self) -> &str {
        "material_tree"
    }
    fn description(&self) -> &str {
        "浏览资料库目录树，返回文章标题/字数/摘要。目录过大被截断时改用 material_search 定位。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![Parameter::new("kb", "资料库 id 或名称", "string", true)]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(kb) = arg_str(args, "kb") else {
            return "错误：kb 参数不能为空".into();
        };
        let id = match material::resolve_kb(&kb) {
            Ok(i) => i,
            Err(_) => return kb_error(&kb),
        };
        let Ok(tree) = material::tree(&id) else {
            return kb_error(&kb);
        };
        let mut lines = Vec::new();
        flatten_tree(&tree, 0, &mut lines);
        if lines.len() > 200 {
            lines.truncate(200);
            lines.push("…（目录过大已截断，可用 material_search 全文检索定位）".into());
        }
        if lines.is_empty() {
            return "该资料库暂无文章".into();
        }
        lines.join("\n")
    }
}

fn flatten_tree(node: &material::TreeNode, depth: usize, lines: &mut Vec<String>) {
    let indent = "  ".repeat(depth);
    match node.node_type.as_str() {
        "folder" => {
            if !node.name.is_empty() {
                lines.push(format!("{}📁 {}/", indent, node.name));
            }
            for c in &node.children {
                flatten_tree(c, depth + 1, lines);
            }
        }
        _ => {
            lines.push(format!(
                "{}📄 {}（{}字）[{}] — {}",
                indent,
                node.name,
                node.words.unwrap_or(0),
                node.path,
                node.summary.clone().unwrap_or_default()
            ));
        }
    }
}

pub struct MaterialSearchTool;

#[async_trait]
impl FunctionTool for MaterialSearchTool {
    fn name(&self) -> &str {
        "material_search"
    }
    fn description(&self) -> &str {
        "在资料库内全文检索，返回相关文章片段与路径。关键词只在正文中（标题定位不到）时用；引用前必须先 material_read 读原文。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("kb", "资料库 id 或名称", "string", true),
            Parameter::new("query", "检索关键词", "string", true),
        ]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let (Some(kb), Some(query)) = (arg_str(args, "kb"), arg_str(args, "query")) else {
            return "错误：kb 与 query 参数不能为空".into();
        };
        let id = match material::resolve_kb(&kb) {
            Ok(i) => i,
            Err(_) => return kb_error(&kb),
        };
        match material::search(&id, &query, 8) {
            Ok(hits) => {
                if hits.is_empty() {
                    return format!("资料库「{}」中未检索到与「{}」相关的内容", kb, query);
                }
                let items: Vec<Value> = hits
                    .iter()
                    .map(|h| serde_json::json!({"path": h.path, "title": h.title, "snippet": h.snippet, "score": h.score}))
                    .collect();
                serde_json::json!({"source": "knowledge", "kb": kb, "count": items.len(), "items": items}).to_string()
            }
            Err(e) => format!("错误：检索失败 - {}", e),
        }
    }
}

pub struct MaterialReadTool;

#[async_trait]
impl FunctionTool for MaterialReadTool {
    fn name(&self) -> &str {
        "material_read"
    }
    fn description(&self) -> &str {
        "整篇阅读资料库文章，返回元信息与全文 Markdown。path 为 material_tree 输出的相对路径。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("kb", "资料库 id 或名称", "string", true),
            Parameter::new("path", "文章相对路径（来自 material_tree，如 guide/deployment.md）", "string", true),
        ]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let (Some(kb), Some(path)) = (arg_str(args, "kb"), arg_str(args, "path")) else {
            return "错误：kb 与 path 参数不能为空".into();
        };
        let id = match material::resolve_kb(&kb) {
            Ok(i) => i,
            Err(_) => return kb_error(&kb),
        };
        match material::read_article(&id, &path) {
            Ok(a) => {
                let content = crate::util::truncate_plain(&a.content, 50_000);
                format!("标题: {}\n作者: {}\n路径: {}\n字数: {}\n\n{}", a.title, a.author, a.path, a.words, content)
            }
            Err(e) => format!("错误：{}", e),
        }
    }
}

pub struct MaterialCreateKbTool;

#[async_trait]
impl FunctionTool for MaterialCreateKbTool {
    fn name(&self) -> &str {
        "material_create_kb"
    }
    fn description(&self) -> &str {
        "创建新资料库；用户要求建立知识库/沉淀文档时用。创建后用 material_write 写入文章。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("name", "资料库名称（如「产品文档」「团队规范」）", "string", true),
            Parameter::new("description", "资料库描述（可选，一句话说明用途）", "string", false),
        ]
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(name) = arg_str(args, "name") else {
            return "错误：name 参数不能为空".into();
        };
        match material::create_material(&name, &arg_str(args, "description").unwrap_or_default()) {
            Ok(info) => format!("资料库已创建：{}（id: {}），可用 material_write 写入文章", info.name, info.id),
            Err(e) => format!("错误：{}", e),
        }
    }
}

pub struct MaterialEditTool;

#[async_trait]
impl FunctionTool for MaterialEditTool {
    fn name(&self) -> &str {
        "material_edit"
    }
    fn description(&self) -> &str {
        "更新资料库名称/描述（至少提供一个字段），不影响库内文章。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("kb", "目标资料库的 id 或名称（先用 material_list 发现）", "string", true),
            Parameter::new("name", "新名称（可选）", "string", false),
            Parameter::new("description", "新描述（可选）", "string", false),
        ]
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(kb) = arg_str(args, "kb") else {
            return "错误：kb 参数不能为空".into();
        };
        let id = match material::resolve_kb(&kb) {
            Ok(i) => i,
            Err(_) => return kb_error(&kb),
        };
        let name = arg_str(args, "name");
        let desc = arg_str(args, "description");
        if name.is_none() && desc.is_none() {
            return "错误：name 与 description 至少提供一个".into();
        }
        match material::patch_material(&id, name, desc) {
            Ok(info) => format!("资料库已更新：{}（id: {}）", info.name, info.id),
            Err(e) => format!("错误：{}", e),
        }
    }
}

pub struct MaterialWriteTool;

#[async_trait]
impl FunctionTool for MaterialWriteTool {
    fn name(&self) -> &str {
        "material_write"
    }
    fn description(&self) -> &str {
        "向资料库写入 Markdown 文章。path 为库内相对路径（支持子目录，父目录自动创建）；content 不含 frontmatter；已存在则覆盖。用户要求沉淀/整理文档进资料库时用。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("kb", "目标资料库的 id 或名称（先用 material_list 发现）", "string", true),
            Parameter::new("path", "文章相对路径（支持子目录）", "string", true),
            Parameter::new("content", "Markdown 正文（不含 frontmatter）", "string", true),
        ]
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let (Some(kb), Some(path)) = (arg_str(args, "kb"), arg_str(args, "path")) else {
            return "错误：kb 与 path 参数不能为空".into();
        };
        let Some(content) = args.get("content").and_then(|v| v.as_str()) else {
            return "错误：content 参数不能为空".into();
        };
        let id = match material::resolve_kb(&kb) {
            Ok(i) => i,
            Err(_) => return kb_error(&kb),
        };
        match material::write_article(&id, &path, content, "agent") {
            Ok(rel) => format!("文章已写入: {}（库 {}）", rel, kb),
            Err(e) => format!("错误：{}", e),
        }
    }
}

// ───────────────────────── 长期记忆工具 ─────────────────────────

fn parse_links(raw: &str) -> Vec<MemoryLink> {
    raw.split(';')
        .filter_map(|pair| {
            let (to, rel) = pair.split_once(':')?;
            let to = to.trim().to_string();
            if to.is_empty() {
                None
            } else {
                Some(MemoryLink { to, rel: rel.trim().to_string() })
            }
        })
        .collect()
}

fn workspace_of(ws: &Option<PathBuf>) -> Option<&std::path::Path> {
    ws.as_deref()
}

pub struct MemorySaveTool {
    pub workspace: Option<PathBuf>,
}

#[async_trait]
impl FunctionTool for MemorySaveTool {
    fn name(&self) -> &str {
        "memory_save"
    }
    fn description(&self) -> &str {
        "保存跨会话长期记忆。仅用户明确提出「记住…/以后都…」或纠正行为时调用，不要主动沉淀。三纪律：代码可推导的不存、与 AGENT.md 重复的不存、先 memory_list 查重（同主题走 memory_update）。一条一件事（≤500 字）。type：preference=跨项目偏好，project=本项目决策约定。scope：global 或省略（当前项目）。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("content", "记忆内容，一条只说一件事（≤500 字符）", "string", true),
            Parameter::new("type", "preference=用户偏好，project=项目约定", "string", true),
            Parameter::new("scope", "global（全局）或省略（当前项目）", "string", false),
            Parameter::new("links", "关联记忆，格式 mem_xxx:关系;mem_yyy:关系", "string", false),
        ]
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(content) = arg_str(args, "content") else {
            return "错误：content 参数不能为空".into();
        };
        let Some(kind) = arg_str(args, "type") else {
            return "错误：type 参数不能为空".into();
        };
        let scope = arg_str(args, "scope").filter(|s| !s.is_empty());
        let links = arg_str(args, "links").map(|l| parse_links(&l)).unwrap_or_default();
        match longterm::save(&content, &kind, scope.as_deref(), Some("Agent · 会话"), links, workspace_of(&self.workspace)) {
            Ok(m) => format!("已保存记忆 {}（{}）", m.id, m.kind),
            Err(e) => format!("错误：{}", e),
        }
    }
}

pub struct MemoryUpdateTool {
    pub workspace: Option<PathBuf>,
}

#[async_trait]
impl FunctionTool for MemoryUpdateTool {
    fn name(&self) -> &str {
        "memory_update"
    }
    fn description(&self) -> &str {
        "按 id 修改记忆内容/类型/作用域/关联（只改传入字段）。用户纠正已有记忆时用本工具而非新存一条。id 从 memory_list 获取；links 传入则整体替换。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("id", "目标记忆 id（如 mem_9f3ka2）", "string", true),
            Parameter::new("content", "新内容（可选）", "string", false),
            Parameter::new("type", "preference / project（可选）", "string", false),
            Parameter::new("scope", "global 或项目路径（可选）", "string", false),
            Parameter::new("links", "关联（整体替换，可选）", "string", false),
        ]
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(id) = arg_str(args, "id") else {
            return "错误：id 参数不能为空".into();
        };
        let links = arg_str(args, "links").map(|l| parse_links(&l));
        match longterm::update(&id, arg_str(args, "content"), arg_str(args, "type"), arg_str(args, "scope"), links) {
            Ok(_) => format!("记忆 {} 已更新", id),
            Err(e) => format!("错误：{}", e),
        }
    }
}

pub struct MemoryForgetTool;

#[async_trait]
impl FunctionTool for MemoryForgetTool {
    fn name(&self) -> &str {
        "memory_forget"
    }
    fn description(&self) -> &str {
        "按 id 删除长期记忆。仅用户明确说「删掉/忘掉」时调用；只想暂停生成建议走记忆中心停用（可逆，删除不可恢复）。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![Parameter::new("id", "目标记忆 id", "string", true)]
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(id) = arg_str(args, "id") else {
            return "错误：id 参数不能为空".into();
        };
        match longterm::delete(&id) {
            Ok(_) => format!("记忆 {} 已删除", id),
            Err(e) => format!("错误：{}", e),
        }
    }
}

pub struct MemoryListTool {
    pub workspace: Option<PathBuf>,
}

#[async_trait]
impl FunctionTool for MemoryListTool {
    fn name(&self) -> &str {
        "memory_list"
    }
    fn description(&self) -> &str {
        "列出可见长期记忆（全局+本项目，含 id）。memory_save 前必查重；memory_update/forget 的 id 来源。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, _args: &Map<String, Value>) -> String {
        // 对齐 MemoryListTool：列可见（含停用条目）
        let mut items: Vec<Value> = Vec::new();
        for m in longterm::list() {
            let visible = m.enabled
                && (m.scope == "global"
                    || self
                        .workspace
                        .as_deref()
                        .map(|w| m.scope == longterm::normalize_scope(&w.to_string_lossy()))
                        .unwrap_or(false));
            if !visible {
                continue;
            }
            items.push(serde_json::json!({
                "id": m.id, "type": m.kind,
                "scope": if m.scope == "global" { "global" } else { "project" },
                "enabled": m.enabled, "content": m.content
            }));
        }
        serde_json::json!({"memories": items}).to_string()
    }
}

/// 装配辅助
pub fn build_material_tools() -> Vec<Arc<dyn FunctionTool>> {
    vec![
        Arc::new(MaterialListTool),
        Arc::new(MaterialTreeTool),
        Arc::new(MaterialSearchTool),
        Arc::new(MaterialReadTool),
        Arc::new(MaterialCreateKbTool),
        Arc::new(MaterialEditTool),
        Arc::new(MaterialWriteTool),
    ]
}

#[allow(dead_code)]
fn _unused_bool(b: bool) -> bool {
    arg_bool(&Map::new(), "x").unwrap_or(b)
}
