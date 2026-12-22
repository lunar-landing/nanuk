//! 工具系统：FunctionTool trait + ToolRegistry（对齐 core/tool；注册表独立成抽象，
//! 修掉 Java 版「注册表=ArrayList 字段」的实现债）。

pub mod ask;
pub mod file;
pub mod net;

use async_trait::async_trait;
use std::path::Path;

/// 文件工具七件套装配（root 为工作区边界）
pub fn build_file_tools(root: &Path) -> Vec<Arc<dyn FunctionTool>> {
    vec![
        Arc::new(file::ReadTool { root: root.to_path_buf() }),
        Arc::new(file::WriteTool { root: root.to_path_buf() }),
        Arc::new(file::EditTool { root: root.to_path_buf() }),
        Arc::new(file::DeleteTool { root: Some(root.to_path_buf()) }),
        Arc::new(file::GlobTool { root: root.to_path_buf() }),
        Arc::new(file::GrepTool { root: root.to_path_buf() }),
        Arc::new(file::BashTool { root: root.to_path_buf() }),
    ]
}

/// 网络工具装配（web_search 的 tavily 引擎依赖环境变量 TAVILY_API_KEY）
pub fn build_net_tools() -> Vec<Arc<dyn FunctionTool>> {
    let tavily_key = std::env::var("TAVILY_API_KEY").unwrap_or_default();
    vec![
        Arc::new(net::WebFetchTool),
        Arc::new(net::HttpTool),
        Arc::new(net::WebSearchTool { api_key: tavily_key }),
    ]
}
use serde_json::{Map, Value};
use std::sync::{Arc, RwLock};

use crate::model::ToolSpec;

#[derive(Debug, Clone)]
pub struct Parameter {
    pub name: String,
    pub description: String,
    pub r#type: String,
    pub required: bool,
}

impl Parameter {
    pub fn new(name: impl Into<String>, description: impl Into<String>, r#type: impl Into<String>, required: bool) -> Self {
        Parameter { name: name.into(), description: description.into(), r#type: r#type.into(), required }
    }
}

/// 工具执行上下文（预留：审批闸门 / 会话信息等注入点）
#[derive(Default, Clone)]
pub struct ToolContext {
    pub session_id: Option<String>,
}

/// 工具签名快速生成（供 registry 用）
/// 本地函数工具抽象（对齐 FunctionTool：name/description/parameters/isReadOnly）
#[async_trait]
pub trait FunctionTool: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn parameters(&self) -> Vec<Parameter>;
    /// 只读标记：只读问答模式只放行 isReadOnly 工具
    fn is_read_only(&self) -> bool {
        false
    }
    /// 审批闸门声明（v1 未启用闸门；字段随 trait 预留）
    fn requires_approval(&self) -> bool {
        false
    }
    async fn execute(&self, args: &Map<String, Value>) -> String;
}

impl dyn FunctionTool {
    // trait object 辅助（预留）
}

/// 无技能时从签名中摘除的三个加载类工具（选择器保留，对齐 getAvailableTools）
pub const SKILL_LOADER_TOOLS: &[&str] = &["skill_loader", "skill_script_runner", "skill_reference_reader"];

/// 工具注册表（对齐 ReActAgent.tools 字段的行为面；并发安全）
pub struct ToolRegistry {
    tools: RwLock<Vec<Arc<dyn FunctionTool>>>,
    /// 工具归属表（plugin-spec-v0 坑位 4）：工具名 → 登记时声明的模块 id。无归属 = 核心自带工具，不受插件门禁。
    owners: RwLock<std::collections::HashMap<String, String>>,
    /// 归属门禁：模块 id → 是否启用。由装配方安装（查插件启停状态），None = 全放行。
    gate: RwLock<Option<Arc<dyn Fn(&str) -> bool + Send + Sync>>>,
    /// 是否加载了技能（决定 skill-loader 族是否进入签名）
    has_skills: RwLock<bool>,
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ToolRegistry {
    pub fn new() -> Self {
        ToolRegistry {
            tools: RwLock::new(Vec::new()),
            owners: RwLock::new(std::collections::HashMap::new()),
            gate: RwLock::new(None),
            has_skills: RwLock::new(false),
        }
    }

    /// 安装归属门禁（参数 = 登记时声明的模块 id，返回是否启用）
    pub fn set_gate(&self, gate: Arc<dyn Fn(&str) -> bool + Send + Sync>) {
        *self.gate.write().unwrap() = Some(gate);
    }

    fn gate_allows(&self, name: &str) -> bool {
        let owner = self.owners.read().unwrap().get(name).cloned();
        match owner {
            Some(o) => match self.gate.read().unwrap().as_ref() {
                Some(g) => g(&o),
                None => true,
            },
            None => true,
        }
    }

    pub fn set_has_skills(&self, v: bool) {
        *self.has_skills.write().unwrap() = v;
    }

    pub fn add(&self, tool: Arc<dyn FunctionTool>) {
        self.tools.write().unwrap().push(tool);
    }

    pub fn add_all(&self, tools: Vec<Arc<dyn FunctionTool>>) {
        let mut t = self.tools.write().unwrap();
        t.extend(tools);
    }

    /// 按归属登记插件工具（Q2 坑位 4：归属在注册时声明，不靠命名约定）
    pub fn add_owned(&self, tools: Vec<Arc<dyn FunctionTool>>, owner: String) {
        {
            let mut o = self.owners.write().unwrap();
            for t in &tools {
                o.insert(t.name().to_string(), owner.clone());
            }
        }
        self.add_all(tools);
    }

    /// 某归属模块是否已有工具在注册表中（启用补装配判断用）
    pub fn has_owner(&self, owner: &str) -> bool {
        self.owners.read().unwrap().values().any(|o| o == owner)
    }

    pub fn remove(&self, name: &str) -> bool {
        self.owners.write().unwrap().remove(name);
        let mut t = self.tools.write().unwrap();
        let before = t.len();
        t.retain(|x| x.name() != name);
        before != t.len()
    }

    pub fn find(&self, name: &str) -> Option<Arc<dyn FunctionTool>> {
        if !self.gate_allows(name) {
            return None;
        }
        self.tools.read().unwrap().iter().find(|x| x.name() == name).cloned()
    }

    pub fn list(&self) -> Vec<Arc<dyn FunctionTool>> {
        self.tools
            .read()
            .unwrap()
            .iter()
            .filter(|t| self.gate_allows(t.name()))
            .cloned()
            .collect()
    }

    pub fn available_tool_names(&self, read_only: bool) -> String {
        let names: Vec<String> = self
            .tools
            .read()
            .unwrap()
            .iter()
            .filter(|t| !read_only || t.is_read_only())
            .filter(|t| self.gate_allows(t.name()))
            .map(|t| t.name().to_string())
            .collect();
        format!("[{}]", names.join(", "))
    }

    /// 本轮可用工具签名（对齐 getAvailableTools：readOnly 过滤 + 无技能摘除加载类）
    pub fn to_tool_specs(&self, read_only: bool) -> Vec<ToolSpec> {
        let has_skills = *self.has_skills.read().unwrap();
        self.tools
            .read()
            .unwrap()
            .iter()
            .filter(|t| !read_only || t.is_read_only())
            .filter(|t| has_skills || !SKILL_LOADER_TOOLS.contains(&t.name()))
            .filter(|t| self.gate_allows(t.name()))
            .map(|t| ToolSpec {
                name: t.name().to_string(),
                description: t.description().to_string(),
                parameters_schema: parameters_to_schema(&t.parameters()).to_string(),
            })
            .collect()
    }
}

/// 参数表 → JSON Schema（对齐 FunctionTool.toToolSpec）
pub fn parameters_to_schema(params: &[Parameter]) -> Value {
    let mut props = Map::new();
    let mut required = Vec::new();
    for p in params {
        props.insert(
            p.name.clone(),
            serde_json::json!({ "type": p.r#type, "description": p.description }),
        );
        if p.required {
            required.push(Value::String(p.name.clone()));
        }
    }
    serde_json::json!({ "type": "object", "properties": props, "required": required })
}

/// 参数辅助读取（模型可能传数值/字符串混合；对齐 Java 的宽松取值）
pub fn arg_str(args: &Map<String, Value>, key: &str) -> Option<String> {
    match args.get(key) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

pub fn arg_i64(args: &Map<String, Value>, key: &str) -> Option<i64> {
    match args.get(key) {
        Some(Value::Number(n)) => n.as_i64(),
        Some(Value::String(s)) => s.parse().ok(),
        _ => None,
    }
}

pub fn arg_bool(args: &Map<String, Value>, key: &str) -> Option<bool> {
    match args.get(key) {
        Some(Value::Bool(b)) => Some(*b),
        Some(Value::String(s)) => match s.as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}
