//! 会话服务（对齐 ChatService.java 859 行）：
//! 单实例 + 会话激活模型（binding.json 唯一权威）+ 单流互斥 + 模型动态切换 + 提示词三段重组。
//! 全局唯一实例；require(sessionId) 解析根目录 → 与当前实例 root 不同则整体重建（switchWorkspace 语义）。

use anyhow::{anyhow, Result};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use tokio::sync::Mutex as AsyncMutex;

use crate::agent::{Agent, AgentEventBus, AgentStep, CallOptions};
use crate::config::{self, Config};
use crate::memory::{JsonMemory, Memory};
use crate::mcp::{McpClient, McpTransport};
use crate::model::ChatCompletions;
use crate::service::data_store;
use crate::service::product_tools;
use crate::service::schedule;
use crate::tools::ToolRegistry;
use crate::util::{now_millis, truncate_plain};

/// 资料库工具使用指引（逐字对齐 ChatService.MATERIAL_GUIDE）
pub const MATERIAL_GUIDE: &str = "\n\n## 资料库\n可使用 material_* 工具查阅本机资料库（wiki 式目录 + 整篇文章，不切块）：\nmaterial_list 发现库 → material_tree 浏览目录 → material_search 全文检索（目录被截断、或关键词只在正文中时用）→ material_read 整篇阅读。\n当用户提及「资料 / 文档 / wiki」、询问既有约定，或任务需要背景知识时，优先检索资料库再回答；引用内容时注明来源文章路径；search 片段仅用于定位，引用必须先 read 原文。\n沉淀文档：material_create_kb 建库、material_edit 修改库名称/描述、material_write 写入文章（path 为库内相对路径，支持子目录）；用户要求保存或整理内容进资料库时主动使用。";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub title: String,
    #[serde(rename = "createdAt")]
    pub created_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
    pub locked: bool,
    /// 归档标记（数据本体保留，列表默认隐藏，设置 → 归档可恢复）
    pub archived: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<i64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<Value>,
}

/// 归档状态读取（标记文件唯一真值源）
fn archive_state(session_id: &str) -> (bool, Option<i64>) {
    let at = data_store::session_archived_at(session_id);
    (at.is_some(), at)
}

pub struct ChatService {
    pub root: PathBuf,
    config: RwLock<Option<Arc<Config>>>,
    agent: RwLock<Option<Arc<Agent>>>,
    model_cache: Mutex<HashMap<String, Arc<ChatCompletions>>>,
    pub memory: Arc<JsonMemory>,
    prompt_base: RwLock<String>,
    mcp_clients: tokio::sync::Mutex<Vec<(String, Arc<McpClient>)>>,
    pub event_bus: Arc<AgentEventBus>,
}

static SERVICE: AsyncMutex<Option<Arc<ChatService>>> = AsyncMutex::const_new(None);

/// 全局桶记忆单例（所有读写共享一份缓存，避免双实例缓存漂移）
static BUCKET: std::sync::OnceLock<Arc<JsonMemory>> = std::sync::OnceLock::new();

pub fn bucket() -> Arc<JsonMemory> {
    let _ = std::fs::create_dir_all(data_store::sessions_dir());
    BUCKET.get_or_init(|| Arc::new(JsonMemory::new(data_store::sessions_dir()))).clone()
}

/// 统一入口（对齐 require）：校验 id 格式 → 解析根 → 实例重建或复用
pub async fn require(session_id: &str) -> Result<Arc<ChatService>> {
    if session_id.is_empty() || !session_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(anyhow!("会话标识非法"));
    }
    // 项目内旧会话惰性迁移（binding 指向的项目打开即迁）
    if let Some(ws) = data_store::read_binding(session_id) {
        data_store::migrate_project_sessions(&ws);
    }
    let root = data_store::read_binding(session_id)
        .unwrap_or_else(|| data_store::resolve_derived_with_migration(session_id));
    require_for_root(root).await
}

/// 按显式根目录获取实例（镜像工作区场景）
pub async fn require_for_root(root: PathBuf) -> Result<Arc<ChatService>> {
    let mut guard = SERVICE.lock().await;
    match guard.as_ref() {
        Some(s) if s.root == root => Ok(s.clone()),
        _ => {
            let s = ChatService::create(root.clone())?;
            crate::service::set_current_workspace(Some(root));
            *guard = Some(s.clone());
            Ok(s)
        }
    }
}

/// 镜像：无会话时的启动工作区（serve -w 参数）
pub async fn set_startup_workspace(ws: Option<PathBuf>) {
    if let Some(w) = ws {
        crate::service::set_current_workspace(Some(w));
    }
}

impl ChatService {
    fn create(root: PathBuf) -> Result<Arc<ChatService>> {
        let _ = std::fs::create_dir_all(data_store::sessions_dir());
        Ok(Arc::new(ChatService {
            root,
            config: RwLock::new(None),
            agent: RwLock::new(None),
            model_cache: Mutex::new(HashMap::new()),
            memory: bucket(),
            prompt_base: RwLock::new(String::new()),
            mcp_clients: tokio::sync::Mutex::new(Vec::new()),
            event_bus: Arc::new(AgentEventBus::new()),
        }))
    }

    fn config(&self) -> Result<Arc<Config>> {
        if let Some(c) = self.config.read().unwrap().clone() {
            return Ok(c);
        }
        let cfg = Arc::new(Config::load()?);
        *self.config.write().unwrap() = Some(cfg.clone());
        Ok(cfg)
    }

    /// 惰性初始化（只一次）：配置 → 模型 → Agent 装配 → 工具注册 → 技能 → MCP → 提示词重组
    async fn ensure_agent(&self) -> Result<Arc<Agent>> {
        if let Some(a) = self.agent.read().unwrap().clone() {
            return Ok(a);
        }
        let cfg = self.config()?;
        let model = cfg
            .create_default_model()?
            .ok_or_else(|| anyhow!("未配置模型，请先运行 'nanuk init' 初始化配置"))?;
        let model_arc = Arc::new(model);

        let registry = Arc::new(ToolRegistry::new());
        // 反问工具（表单卡；agent 循环拦截挂起，execute 不真实执行）
        registry.add(Arc::new(crate::tools::ask::AskUserTool));
        // 文件工具（root 为边界）
        registry.add_all(crate::tools::build_file_tools(&self.root));
        // 网络工具
        registry.add_all(crate::tools::build_net_tools());
        // 产品工具（资料库 / 长期记忆）。资料库工具按归属登记（plugin-spec-v0 坑位 4）
        registry.add_owned(product_tools::build_material_tools(), "materials".into());
        let ws = Some(self.root.clone());
        registry.add_all(vec![
            Arc::new(product_tools::MemorySaveTool { workspace: ws.clone() }),
            Arc::new(product_tools::MemoryUpdateTool { workspace: ws.clone() }),
            Arc::new(product_tools::MemoryForgetTool),
            Arc::new(product_tools::MemoryListTool { workspace: ws }),
        ]);
        // 插件门禁（plugin-spec-v0/v1 坑位 4）：归属模块停用即其工具整体退出清单、签名与执行面（内置与外部插件统一口径）
        registry.set_gate(Arc::new(|owner| {
            if crate::server::modules::is_builtin(owner) {
                crate::server::modules::is_enabled(owner)
            } else {
                crate::service::ext_plugins::is_enabled(owner)
            }
        }));
        // 技能（全局目录；项目级技能同名优先，disabledSkills 跳过）
        let skills = crate::service::skills::load_all();
        let cfg_ref = cfg.clone();
        let skills: Vec<_> = skills
            .into_iter()
            .filter(|s| !cfg_ref.disabled_skills.contains(&s.name))
            .collect();
        registry.set_has_skills(!skills.is_empty());
        registry.add_all(crate::service::skills::build_skill_tools(&skills));
        // 创建技能工具（脚手架）：常驻注册——零技能时也能引导模型走规范创建
        registry.add(Arc::new(crate::service::skills::SkillCreateTool));
        // MCP
        {
            let mut clients = self.mcp_clients.lock().await;
            for server in &cfg.mcp_servers {
                if !server.enabled {
                    continue;
                }
                let headers: HashMap<String, String> = server.headers.clone();
                let transport = match server.transport.as_str() {
                    "stdio" => {
                        // 当前产品配置不支持 stdio（对齐 ChatService.toMcpParameters）
                        continue;
                    }
                    "http-sse" => McpTransport::HttpSse { url: server.url.clone(), headers },
                    _ => McpTransport::StreamableHttp { url: server.url.clone(), headers },
                };
                if let Ok(client) = McpClient::connect(transport).await {
                    registry.add_all(client.adapt());
                    clients.push((String::new(), client));
                } else {
                    eprintln!("[ChatService] MCP 服务器连接失败: {}", server.name);
                }
            }
        }
        // 外部插件（plugin-spec-v1）：启用的 mcp 型插件并入通道；stdio 以插件目录为工作区
        {
            let mut clients = self.mcp_clients.lock().await;
            for (id, mcp, dir) in crate::service::ext_plugins::enabled_mcp_entries() {
                let headers = mcp.headers.clone();
                let transport = match mcp.transport.as_str() {
                    "http-sse" => McpTransport::HttpSse { url: mcp.url.clone(), headers },
                    "stdio" => McpTransport::Stdio { command: mcp.command.clone(), args: mcp.args.clone(), cwd: Some(dir) },
                    _ => McpTransport::StreamableHttp { url: mcp.url.clone(), headers },
                };
                if let Ok(client) = McpClient::connect(transport).await {
                    registry.add_owned(client.adapt(), id.clone());
                    clients.push((id, client));
                } else {
                    eprintln!("[ChatService] 外部插件 MCP 连接失败: {}", id);
                }
            }
        }
        // disabledTools 逐个移除
        for t in &cfg.disabled_tools {
            registry.remove(t);
        }

        // Agent
        let agent = Agent::new(Arc::new(std::sync::RwLock::new((*model_arc).clone())), self.memory.clone(), registry, self.event_bus.clone());
        // 系统提示词分层（CC 同款拼接叠加）：全局 AGENT.md 打底在前，
        // 项目级 .nanuk/AGENT.md 追加在后（旧项目回退 .qualia/AGENT.md）；空白文件按不存在处理
        let global_md = config::read_global_agent_md();
        let project_md = config::read_project_agent_md(&self.root);
        let base = config::compose_agent_md(global_md.as_deref(), project_md.as_deref());
        *self.prompt_base.write().unwrap() = base;
        self.recompose_system_prompt(&agent);
        self.configure_agent(&agent, &cfg, &cfg.default_model);
        *self.agent.write().unwrap() = Some(agent.clone());
        Ok(agent)
    }

    fn configure_agent(&self, agent: &Agent, cfg: &Config, name: &str) {
        if let Some(mi) = cfg.max_iterations {
            agent.set_max_iterations(mi as usize);
        }
        // 压缩预算 = 实填值（无自动派生；config 缺字段落钳制默认 500k）
        agent.set_max_context_tokens(self.compression_budget_value());
        // 工具结果双帽（truncate v2）：config 可调，双 0 = 关（AB 对照开关）
        agent.set_tool_caps(cfg.tool_result_max_lines, cfg.tool_result_max_bytes);
        // 切点压缩配置（阶段 2）：触发线 = 窗口 − 保留区（pi 同构），保留最近原文
        agent.set_compact_cfg(
            cfg.compact_enabled,
            self.context_window_for(name),
            cfg.compact_reserve_tokens,
            cfg.compact_keep_recent_tokens,
        );
        // 摘要压缩开关（路径①，summaryCompressionEnabled；false = 超预算仅滑窗兜底硬截）
        agent.set_summary_compression(cfg.summary_compression_enabled);
        // 历史压缩触发线（预算百分比 50~95）
        agent.set_compact_trigger(cfg.compact_trigger_pct);
        // 历史原生消息对回喂（阶段 3）：false = 旧旁白形态（AB 对照开关）
        agent.set_history_native(cfg.history_native_pairs);
    }

    /// 提示词重组：promptBase + 工作区锚点 +（按需）资料库指引 + 长期记忆块
    fn recompose_system_prompt(&self, agent: &Arc<Agent>) {
        let base = self.prompt_base.read().unwrap().clone();
        // 资料库指引按需注入（A1）：无任何资料库时不注入（省 ~250 token/轮）；
        // material_* 工具保持注册——建库/写入流程不受影响，建库后下一轮自动带上指引
        let material_guide = if crate::service::material::list_materials().is_empty() {
            ""
        } else {
            MATERIAL_GUIDE
        };
        // 工作区锚点：路径 + 顶层条目预览（2026-12-10「空工作区」误判实录：
        // 模型首轮对工作区零上下文，探查命令又失败 → 凭空断言「工作区是空的」）
        let composed = format!(
            "{}{}{}{}",
            base,
            workspace_block(&self.root),
            material_guide,
            crate::service::longterm::render_block(Some(&self.root))
        );
        agent.set_system_prompt(composed);
    }

    /// 压缩预算：显式 maxContextTokens 优先（FEAT-01，4k~2M 钳制）；
    /// 未配置按模型窗口的一半（16k~120k 钳制），未配置窗口的模型按 128k 估（P1-1）
    /// 压缩预算（实填值，无按模型派生）：config 缺字段时落到钳制默认（500k）
    fn compression_budget_value(&self) -> i64 {
        match self.config().ok().and_then(|c| c.max_context_tokens) {
            Some(v) => v.clamp(4_000, 2_000_000),
            None => self
                .config()
                .ok()
                .and_then(|c| Some(c.compact_budget_clamp as i64))
                .unwrap_or(500_000)
                .max(16_000),
        }
    }

    /// 模型上下文窗口（未配置按 128k 估）——切点压缩触发线的基数（阶段 2）
    fn context_window_for(&self, model_name: &str) -> i64 {
        self.config()
            .ok()
            .and_then(|cfg| cfg.models.iter().find(|m| m.name == model_name).and_then(|m| m.context_window))
            .unwrap_or(128_000)
    }

    /// 上下文构成占比（压缩详情弹层）：系统提示词 / 工具 / skills / 消息 四类估算。
    /// 口径与 usedTokens 一致（chars×2）；工具类按「name+description+参数清单」拼接近似模型收到的 tools JSON。
    pub async fn context_breakdown(&self, session_id: &str) -> Vec<serde_json::Value> {
        let est = |s: &str| s.chars().count() as i64 * 2;
        // 系统提示词与工具签名来自当前 agent（未初始化时即时构建；无模型配置则只算消息类）
        // 先绑定 Arc clone 再 match：RwLock 临时守卫若留在 match 作用域会跨 ensure_agent().await（非 Send）
        let existing = self.agent.read().unwrap().clone();
        let agent = match existing {
            Some(a) => Some(a),
            None => match self.ensure_agent().await {
                Ok(a) => {
                    self.recompose_system_prompt(&a);
                    Some(a)
                }
                Err(_) => None,
            },
        };
        let (sys_text, tools): (Option<String>, Vec<std::sync::Arc<dyn crate::tools::FunctionTool>>) =
            match &agent {
                Some(a) => {
                    let sys = a.system_prompt.read().unwrap().clone();
                    (Some(sys), a.registry.list())
                }
                None => (None, Vec::new()),
            };
        let sys_tokens = sys_text.as_deref().map(&est).unwrap_or(0);
        let mut skill_tokens = 0i64;
        let mut tool_tokens = 0i64;
        for t in &tools {
            let mut sig = format!("{}{}", t.name(), t.description());
            for p in t.parameters() {
                sig.push_str(&p.name);
                sig.push_str(&p.description);
                sig.push_str(&p.r#type);
            }
            let n = est(&sig);
            if crate::tools::SKILL_LOADER_TOOLS.contains(&t.name()) {
                skill_tokens += n;
            } else {
                tool_tokens += n;
            }
        }
        // 消息类：未压缩历史（与 usedTokens 同源）
        let msg_tokens: i64 = bucket()
            .uncompressed_messages(session_id)
            .iter()
            .map(|m| m.content.chars().count() as i64 * 2)
            .sum();
        let rows = [
            ("system", sys_tokens),
            ("tools", tool_tokens),
            ("skills", skill_tokens),
            ("messages", msg_tokens),
        ];
        let total: i64 = rows.iter().map(|(_, n)| n).sum();
        rows.iter()
            .filter(|(_, n)| *n > 0)
            .map(|(key, n)| {
                serde_json::json!({
                    "key": key,
                    "tokens": n,
                    "pct": if total > 0 { (n * 100 / total).max(1) } else { 0 },
                })
            })
            .collect()
    }

    /// 当前生效压缩预算（ctx 条 contextWindow 的数据源；触发线刻度 = 真实触发点）
    pub fn compression_budget(&self) -> i64 {
        match self.agent.read().unwrap().as_ref().map(|a| a.max_context_tokens()) {
            Some(v) => v,
            None => self.compression_budget_value().max(16_000),
        }
    }

    /// 当前生效压缩触发线（预算百分比；ctx 条刻度位置的数据源）
    pub fn compact_trigger_pct(&self) -> u32 {
        self.agent
            .read()
            .unwrap()
            .as_ref()
            .map(|a| a.compact_trigger_pct())
            .unwrap_or(80)
    }

    /// 手动压缩会话历史（无视触发线；生成中拒绝；Some((from, to)) = 实际发生压缩）
    pub async fn compact_manual(&self, session_id: &str) -> Result<Option<(i64, i64)>> {
        if crate::service::is_session_streaming(session_id) {
            anyhow::bail!("该会话已有对话进行中");
        }
        self.ensure_agent().await?;
        let agent = self.agent.read().unwrap().clone().ok_or_else(|| anyhow!("Agent 未初始化"))?;
        Ok(agent.compact_now(session_id).await)
    }

    /// 当前会话全部压缩摘要（压缩详情弹层数据源，时间正序）
    pub async fn list_summaries(&self, session_id: &str) -> Result<Vec<crate::memory::SummaryRecord>> {
        self.ensure_agent().await?;
        let agent = self.agent.read().unwrap().clone().ok_or_else(|| anyhow!("Agent 未初始化"))?;
        Ok(agent.all_summaries(session_id))
    }

    /// 每轮独立模型和上下文。仅复用连接、工具、记忆和事件总线。
    fn turn_agent(&self, base: &Agent, model: Option<&str>, thinking: Option<&str>) -> Result<Arc<Agent>> {
        let cfg = self.config()?;
        let selected = model.filter(|name| !name.is_empty());
        let mut client = if let Some(name) = selected {
            let m = cfg.models.iter().find(|m| m.name == name)
                .ok_or_else(|| anyhow!("未找到模型: {}", name))?;
            let mut cache = self.model_cache.lock().unwrap();
            cache.entry(name.to_string())
                .or_insert_with(|| Arc::new(config::create_model_for(m)))
                .as_ref().clone()
        } else {
            base.model.read().unwrap().clone()
        };
        client.thinking_mode = crate::model::ThinkingMode::parse(thinking.unwrap_or("auto"));
        let agent = Agent::new(
            Arc::new(RwLock::new(client)), self.memory.clone(), base.registry.clone(), self.event_bus.clone(),
        );
        self.configure_agent(&agent, &cfg, selected.unwrap_or(&cfg.default_model));
        Ok(agent)
    }

    /// 配置热重载（对齐 reloadConfig：关 MCP、agent/config/缓存全清）
    pub async fn reload(&self) {
        self.mcp_clients.lock().await.clear();
        *self.agent.write().unwrap() = None;
        *self.config.write().unwrap() = None;
        self.model_cache.lock().unwrap().clear();
    }

    /// 发送消息（返回流帧通道；调用方负责全局流互斥记账）
    /// cancel_rx：service::begin_stream 发放的取消令牌接收端（停止生成用）
    /// regenerate=true：不新增用户消息，从历史尾（失败轮的用户消息）直接续跑
    /// mode：权限模式（"readonly" | "ask_every"缺省 | "full"；旧值 sandbox 兜底为 ask_every），见 docs/design-sandbox-permission-v1.md
    pub async fn send_message(
        &self,
        session_id: &str,
        message: &str,
        model: Option<&str>,
        thinking: Option<&str>,
        attachments: Vec<crate::agent::Attachment>,
        read_only: bool,
        cancel_rx: tokio::sync::watch::Receiver<bool>,
        regenerate: bool,
        mode: &str,
    ) -> Result<tokio::sync::mpsc::UnboundedReceiver<crate::agent::StreamFrame>> {
        let base = self.ensure_agent().await?;
        let agent = self.turn_agent(&base, model, thinking)?;
        self.recompose_system_prompt(&agent);
        // 技能热刷新（每轮）：skill_create/补写脚本/市场安装后，下一轮对话立即可用——
        // 注册表按 load_all 重建（add_all 同名覆盖 selector/loader；残留的已删脚本工具无消费方，无害）
        {
            let cfg = config::Config::load().unwrap_or_default();
            let skills: Vec<_> = crate::service::skills::load_all()
                .into_iter()
                .filter(|s| !cfg.disabled_skills.contains(&s.name))
                .collect();
            agent.registry.set_has_skills(!skills.is_empty());
            agent.registry.add_all(crate::service::skills::build_skill_tools(&skills));
        }
        let perm = match mode {
            "ask_every" => crate::agent::Perm::Ask,
            "full" => crate::agent::Perm::Full,
            _ => crate::agent::Perm::Ask,
        };
        Ok(agent.call_stream(
            session_id,
            message,
            attachments,
            CallOptions { read_only, regenerate, perm },
            cancel_rx,
            self.root.clone(),
        ))
    }

    // ───────────────────────── 会话 CRUD ─────────────────────────

    pub fn create_session(title: Option<&str>) -> SessionInfo {
        let id = uuid::Uuid::new_v4().to_string();
        let created = now_millis();
        // 创建即落盘元数据：created 时刻 + 非占位自定义标题。此前零落盘，bind 建目录后
        // 无消息会话在列表里恒 createdAt=0、标题退化「会话」（审计实录：1 个 0 时戳 + 4 个默认标题）。
        // 占位标题「新会话」不落 title.txt——否则挡住首条消息的自动标题派生（title_file 优先级更高）。
        if let Err(e) = data_store::write_created(&id, created) {
            eprintln!("[nanuk] 会话 created 落盘失败: {e}");
        }
        if let Some(t) = title.map(str::trim).filter(|t| !t.is_empty() && *t != "新会话") {
            let _ = crate::util::atomic_write(&data_store::title_file(&id), t);
        }
        SessionInfo {
            id,
            title: title.unwrap_or("新会话").to_string(),
            created_at: created,
            workspace: None,
            locked: false,
            archived: false,
            archived_at: None,
            messages: Vec::new(),
        }
    }

    pub fn get_sessions(&self) -> Vec<SessionInfo> {
        // 与 API 列表同源（self.memory 即全局 bucket，chat.rs 构造处实证）；
        // 此前是 scan_sessions 的手工副本，两份实现必然漂移
        scan_sessions()
    }

    pub fn get_session(&self, session_id: &str) -> Result<SessionInfo> {
        let msgs = self.memory.get_session_history(session_id);
        if msgs.is_empty() && !data_store::session_dir(session_id).exists() {
            return Err(anyhow!("会话不存在"));
        }
        let title = read_custom_title(session_id).unwrap_or_else(|| {
            msgs.iter()
                .find(|m| m.is_user())
                .map(|m| truncate_plain(&m.content, 20))
                .unwrap_or_else(|| "新会话".to_string())
        });
        let (archived, archived_at) = archive_state(session_id);
        Ok(SessionInfo {
            id: session_id.to_string(),
            title,
            created_at: msgs.first().map(|m| m.created_at).unwrap_or(0),
            workspace: data_store::read_binding(session_id).map(|p| p.to_string_lossy().to_string()),
            locked: !msgs.is_empty(),
            archived,
            archived_at,
            messages: msgs.iter().map(message_to_value).collect(),
        })
    }

    pub fn get_messages(&self, session_id: &str) -> Result<Vec<Value>> {
        let msgs = self.memory.get_session_history(session_id);
        if msgs.is_empty() && !data_store::session_dir(session_id).exists() {
            return Err(anyhow!("会话不存在"));
        }
        Ok(msgs.iter().map(message_to_value).collect())
    }

    pub fn rename_session(&self, session_id: &str, title: &str) -> Result<()> {
        let t = title.trim();
        if t.chars().count() > 50 {
            return Err(anyhow!("标题 ≤50 字符"));
        }
        let dir = data_store::session_dir(session_id);
        std::fs::create_dir_all(&dir)?;
        if t.is_empty() {
            let _ = std::fs::remove_file(data_store::title_file(session_id)); // 空 = 恢复自动标题
        } else {
            crate::util::atomic_write(&data_store::title_file(session_id), t)?;
        }
        Ok(())
    }

    pub fn delete_session(&self, session_id: &str) -> Result<()> {
        data_store::delete_session_artifacts(session_id);
        self.memory.clear_session(session_id);
        crate::service::attachment::clear_session(session_id);
        data_store::remove_session_dir_if_empty(session_id);
        Ok(())
    }

    /// 绑定工作区（须在首条消息前；空 = 解绑；409 由 server 层映射）
    pub fn bind_session(&self, session_id: &str, workspace: Option<&str>, create: bool) -> Result<SessionInfo> {
        let msgs = self.memory.get_session_history(session_id);
        if !msgs.is_empty() {
            return Err(anyhow!("LOCKED"));
        }
        match workspace {
            Some(w) if !w.trim().is_empty() => {
                let path = PathBuf::from(w.trim());
                if !path.is_dir() {
                    if create {
                        std::fs::create_dir_all(&path).map_err(|e| anyhow!("目录创建失败: {}", e))?;
                    } else {
                        return Err(anyhow!("目录不存在"));
                    }
                }
                data_store::write_binding(session_id, Some(&path))?;
            }
            _ => {
                data_store::write_binding(session_id, None)?;
            }
        }
        self.get_session(session_id)
    }

    /// 上下文信息（usedTokens 口径 = 字符×2；对齐 getContextInfo）。
    /// 附带全会话压缩统计（批次/原始→摘要 token 合计），供输入框信号条提示窗展示压缩率。
    pub fn context_info(&self, session_id: &str) -> Result<Value> {
        let history = self.memory.get_session_history(session_id);
        if history.is_empty() && !data_store::session_dir(session_id).exists() {
            return Err(anyhow!("会话不存在"));
        }
        let uncompressed = self.memory.uncompressed_messages(session_id);
        let used_tokens: i64 = uncompressed.iter().map(|m| m.content.chars().count() as i64 * 2).sum();
        let turn_count = history.iter().filter(|m| !m.is_user()).count() as i64;
        let session_total: i64 = history.iter().filter(|m| !m.is_user()).filter_map(|m| m.total_tokens).sum();
        let summaries = self.memory.get_all_summaries(session_id);
        let comp_from: i64 = summaries.iter().map(|s| s.original_tokens).sum();
        let comp_to: i64 = summaries.iter().map(|s| s.summary_tokens).sum();
        Ok(serde_json::json!({
            "usedTokens": used_tokens,
            "turnCount": turn_count,
            "sessionTotalTokens": session_total,
            "compressedBatches": summaries.len(),
            "compressedFrom": comp_from,
            "compressedTo": comp_to,
            "contextWindow": self.compression_budget(),
        }))
    }

    /// 每日 token 统计（缺日补 0；对齐 getDailyTokenStats）
    pub fn daily_token_stats(&self, days: u32) -> Result<Vec<Value>> {
        use chrono::{Datelike, Duration, Local, TimeZone};
        let days = days.clamp(1, 90) as i64;
        let mut by_date: HashMap<String, i64> = HashMap::new();
        for sid in self.memory.list_session_dirs() {
            for m in self.memory.get_session_history(&sid) {
                if m.is_user() {
                    continue;
                }
                if let Some(total) = m.total_tokens {
                    let ms = m.created_at;
                    if ms <= 0 {
                        continue;
                    }
                    if let Some(t) = Local.timestamp_millis_opt(ms).single() {
                        let key = format!("{:04}-{:02}-{:02}", t.year(), t.month(), t.day());
                        *by_date.entry(key).or_insert(0) += total;
                    }
                }
            }
        }
        let mut out = Vec::new();
        let today = Local::now();
        for i in (0..days).rev() {
            let d = today - Duration::days(i);
            let key = format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day());
            out.push(serde_json::json!({"date": key, "tokens": by_date.get(&key).copied().unwrap_or(0)}));
        }
        Ok(out)
    }

    /// 运行时工具名（GET /api/chat/tools）
    pub async fn runtime_tools(&self) -> Vec<String> {
        match self.agent.read().unwrap().clone() {
            Some(a) => a.registry.list().iter().map(|t| t.name().to_string()).collect(),
            None => Vec::new(),
        }
    }

    /// 运行时 Agent 实际注册工具数
    pub async fn tool_names_for_welcome(&self) -> Vec<String> {
        // CLI/TUI 欢迎信息用：确保 agent 初始化后取工具
        match self.ensure_agent().await {
            Ok(a) => a.registry.list().iter().map(|t| t.name().to_string()).collect(),
            Err(_) => Vec::new(),
        }
    }

    /// 外部插件停用/卸载：终止其 MCP 客户端（含 stdio 子进程）并移出连接表。
    /// 工具本体保留在注册表中（受归属门禁过滤），重启用无需重新装配。
    pub async fn close_plugin_clients(&self, plugin_id: &str) {
        let mut clients = self.mcp_clients.lock().await;
        let mut i = 0;
        while i < clients.len() {
            if clients[i].0 == plugin_id {
                let (_, client) = clients.remove(i);
                client.terminate().await;
            } else {
                i += 1;
            }
        }
    }

    /// 外部插件启用：幂等连接其 MCP 客户端（工具已随注册表装配，此处只补通道）
    pub async fn ensure_plugin_client(&self, plugin_id: &str) -> Result<()> {
        {
            let clients = self.mcp_clients.lock().await;
            if clients.iter().any(|(o, _)| o == plugin_id) {
                return Ok(());
            }
        }
        let Some((_, mcp, dir)) = crate::service::ext_plugins::enabled_mcp_entries()
            .into_iter()
            .find(|(pid, _, _)| pid == plugin_id)
        else {
            return Err(anyhow!("外部插件「{}」不存在或已停用", plugin_id));
        };
        let headers = mcp.headers.clone();
        let transport = match mcp.transport.as_str() {
            "http-sse" => McpTransport::HttpSse { url: mcp.url.clone(), headers },
            "stdio" => McpTransport::Stdio { command: mcp.command.clone(), args: mcp.args.clone(), cwd: Some(dir) },
            _ => McpTransport::StreamableHttp { url: mcp.url.clone(), headers },
        };
        let client = McpClient::connect(transport).await?;
        let adapted = client.adapt();
        // 工具补装配：安装晚于会话初始化时，注册表里还没有归属工具（has_owner 判定保证幂等）
        let agent = self.ensure_agent().await?;
        let mut clients = self.mcp_clients.lock().await;
        if clients.iter().any(|(o, _)| o == plugin_id) {
            return Ok(()); // 并发双检
        }
        if !agent.registry.has_owner(plugin_id) {
            agent.registry.add_owned(adapted, plugin_id.to_string());
        }
        clients.push((plugin_id.to_string(), client));
        Ok(())
    }

    pub fn is_initialized(&self) -> bool {
        self.agent.read().unwrap().is_some()
    }

    pub async fn models_list(&self) -> Vec<Value> {
        let cfg = self.config().unwrap_or_default();
        cfg.models.iter().map(|m| serde_json::json!({"name": m.name, "provider": m.provider, "model": m.model})).collect()
    }
}

fn read_custom_title(session_id: &str) -> Option<String> {
    std::fs::read_to_string(data_store::title_file(session_id)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// MemoryMessage → 历史回显 JSON（对齐 GET messages 响应：id/createdAt/role/content/attachments/steps）
fn message_to_value(m: &crate::memory::MemoryMessage) -> Value {
    let mut v = serde_json::json!({
        "id": m.id,
        "createdAt": m.created_at,
        "role": if m.is_user() { "user" } else { "assistant" },
        "content": m.content,
    });
    if !m.attachments.is_empty() {
        let atts: Vec<Value> = m
            .attachments
            .iter()
            .map(|a| {
                serde_json::json!({
                    "name": a.name,
                    "type": if a.kind == "IMAGE" { "image" } else { "document" },
                })
            })
            .collect();
        v["attachments"] = Value::Array(atts);
    }
    let steps = m.parse_steps();
    if !steps.is_empty() {
        v["steps"] = serde_json::to_value(&steps).unwrap_or(Value::Null);
    }
    if !m.fs_changes.is_empty() {
        v["fsChanges"] = serde_json::to_value(&m.fs_changes).unwrap_or(Value::Null);
    }
    v
}

/// 定时任务专用：只读模式跑一轮，返回 (最终回答, userMsgId, assistantMsgId)
pub async fn run_schedule_turn(session_id: &str, prompt: &str) -> Result<(String, String, String)> {
    let service = require(session_id).await?;
    // 定时轮无停止入口：发放哑令牌（保持跟随生命周期即可）；定时任务固定沙盒模式
    let (_cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
    let mut rx = service
        .send_message(session_id, prompt, None, None, Vec::new(), true, cancel_rx, false, "sandbox")
        .await?;
    let mut answer = String::new();
    while let Some(frame) = rx.recv().await {
        match frame {
            crate::agent::StreamFrame::Frame(r) => {
                if r.response_type == "answer" {
                    if let Some(a) = r.answer {
                        answer = a;
                    }
                }
            }
            crate::agent::StreamFrame::Fatal(e) => return Err(anyhow!("{}", e)),
        }
    }
    // 回读末条 user/assistant 消息 id（对齐 fillMessageRefs）
    let history = service.memory.get_session_history(session_id);
    let user_id = history.iter().rev().find(|m| m.is_user()).map(|m| m.id.clone()).unwrap_or_default();
    let assistant_id = history.iter().rev().find(|m| !m.is_user()).map(|m| m.id.clone()).unwrap_or_default();
    Ok((answer, user_id, assistant_id))
}

/// 供 CLI/TUI 欢迎信息：工具数与模型数
pub async fn welcome_stats(port: u16) -> (usize, usize) {
    let _ = port;
    (0, 0)
}

/// AgentStep 导出（供 server 层 SSE 帧序列化复用）
pub fn steps_value(steps: &[AgentStep]) -> Value {
    serde_json::to_value(steps).unwrap_or(Value::Null)
}

// ───────────────────────── 无实例读取（全局桶直读，server 大多数端点用） ─────────────────────────

/// 扫描全部会话（标题/归属/locked）
pub fn scan_sessions() -> Vec<SessionInfo> {
    let mem = bucket();
    let mut out = Vec::new();
    for sid in mem.list_session_dirs() {
        let mut title = read_custom_title(&sid);
        let mut created_at = data_store::read_created(&sid);
        // 快路径：created/title 两个工件齐全 → 全程零消息解析（审计实测：旧实现对每会话
        // get_session_history 全量加载，127 会话列表 250ms，6.2MB 大会话是主要成本）。
        // 不变量「有消息必有 title.txt / created.txt」由 create_session、ensure_auto_title、
        // rename_free、以及这里的慢路径回填共同维护。
        if title.is_none() || created_at.is_none() {
            // 慢路径（旧会话一次性迁移）：全量加载取值后回填工件，下次走快路径
            let msgs = mem.get_session_history(&sid);
            if created_at.is_none() {
                created_at = msgs.first().map(|m| m.created_at);
                if let Some(ts) = created_at {
                    let _ = data_store::write_created(&sid, ts);
                }
            }
            if title.is_none() {
                if let Some(m) = msgs.iter().find(|m| m.is_user()) {
                    let t = truncate_plain(&m.content, 20);
                    let _ = crate::util::atomic_write(&data_store::title_file(&sid), &t);
                    title = Some(t);
                }
            }
            let archived_at = data_store::session_archived_at(&sid);
            out.push(SessionInfo {
                id: sid.clone(),
                title: title.unwrap_or_else(|| "新会话".to_string()),
                created_at: created_at.unwrap_or(0),
                workspace: data_store::read_binding(&sid).map(|p| p.to_string_lossy().to_string()),
                locked: !msgs.is_empty(),
                archived: archived_at.is_some(),
                archived_at,
                // 列表不携消息预览（PERF-01：此前每会话全量 messages 序列化，单次响应白扛 ~92KB，
                // 前端零消费方；skip_serializing_if 让字段从列表 JSON 整体消失。单会话 GET 不受影响）
                messages: Vec::new(),
            });
            continue;
        }
        // 廉价 locked 探针：WAL 非空或有检查点即有消息（无消息会话永远不会 compact 出
        // session.json；截断到零消息后 compact 的极端残余会误报 locked，仅影响绑定开关展示）
        let dir = data_store::session_dir(&sid);
        let locked = std::fs::metadata(dir.join("session.wal.jsonl")).map(|m| m.len() > 0).unwrap_or(false)
            || dir.join("session.json").exists();
        let archived_at = data_store::session_archived_at(&sid);
        out.push(SessionInfo {
            id: sid.clone(),
            title: title.unwrap_or_else(|| "新会话".to_string()),
            created_at: created_at.unwrap_or(0),
            workspace: data_store::read_binding(&sid).map(|p| p.to_string_lossy().to_string()),
            locked,
            archived: archived_at.is_some(),
            archived_at,
            messages: Vec::new(),
        });
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.created_at));
    out
}

/// 单会话信息
pub fn session_info(session_id: &str) -> Result<SessionInfo> {
    let mem = bucket();
    let msgs = mem.get_session_history(session_id);
    if msgs.is_empty() && !data_store::session_dir(session_id).exists() {
        return Err(anyhow!("会话不存在"));
    }
    let title = std::fs::read_to_string(data_store::title_file(session_id))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            msgs.iter()
                .find(|m| m.is_user())
                .map(|m| truncate_plain(&m.content, 20))
                .unwrap_or_else(|| "新会话".to_string())
        });
    let (archived, archived_at) = archive_state(session_id);
    Ok(SessionInfo {
        id: session_id.to_string(),
        title,
        // createdAt 来源链：首条消息（老权威）→ created 工件（无消息会话）→ 0
        created_at: msgs
            .first()
            .map(|m| m.created_at)
            .or_else(|| data_store::read_created(session_id))
            .unwrap_or(0),
        workspace: data_store::read_binding(session_id).map(|p| p.to_string_lossy().to_string()),
        locked: !msgs.is_empty(),
        archived,
        archived_at,
        messages: msgs.iter().map(message_to_value).collect(),
    })
}

/// 历史消息
pub fn read_messages(session_id: &str) -> Result<Vec<Value>> {
    let mem = bucket();
    let msgs = mem.get_session_history(session_id);
    if msgs.is_empty() && !data_store::session_dir(session_id).exists() {
        return Err(anyhow!("会话不存在"));
    }
    Ok(msgs.iter().map(message_to_value).collect())
}

/// 上下文信息（usedTokens = 字符×2）
pub fn read_context_info(session_id: &str, context_window: i64) -> Result<Value> {
    let mem = bucket();
    let history = mem.get_session_history(session_id);
    if history.is_empty() && !data_store::session_dir(session_id).exists() {
        return Err(anyhow!("会话不存在"));
    }
    let uncompressed = mem.uncompressed_messages(session_id);
    let used_tokens: i64 = uncompressed.iter().map(|m| m.content.chars().count() as i64 * 2).sum();
    let turn_count = history.iter().filter(|m| !m.is_user()).count() as i64;
    let session_total: i64 = history.iter().filter(|m| !m.is_user()).filter_map(|m| m.total_tokens).sum();
    // 压缩统计与 ChatService.context_info 同口径（提示窗压缩率展示）
    let summaries = mem.get_all_summaries(session_id);
    let comp_from: i64 = summaries.iter().map(|s| s.original_tokens).sum();
    let comp_to: i64 = summaries.iter().map(|s| s.summary_tokens).sum();
    Ok(serde_json::json!({
        "usedTokens": used_tokens,
        "turnCount": turn_count,
        "sessionTotalTokens": session_total,
        "compressedBatches": summaries.len(),
        "compressedFrom": comp_from,
        "compressedTo": comp_to,
        "contextWindow": context_window,
    }))
}

/// 每日 token 统计（缺日补 0）
pub fn scan_token_stats(days: u32) -> Result<Vec<Value>> {
    use chrono::{Datelike, Duration, Local, TimeZone};
    let mem = bucket();
    let days = days.clamp(1, 90) as i64;
    let mut by_date: HashMap<String, i64> = HashMap::new();
    for sid in mem.list_session_dirs() {
        for m in mem.get_session_history(&sid) {
            if m.is_user() {
                continue;
            }
            if let Some(total) = m.total_tokens {
                if m.created_at <= 0 {
                    continue;
                }
                if let Some(t) = Local.timestamp_millis_opt(m.created_at).single() {
                    let key = format!("{:04}-{:02}-{:02}", t.year(), t.month(), t.day());
                    *by_date.entry(key).or_insert(0) += total;
                }
            }
        }
    }
    let mut out = Vec::new();
    let today = Local::now();
    for i in (0..days).rev() {
        let d = today - Duration::days(i);
        let key = format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day());
        out.push(serde_json::json!({"date": key, "tokens": by_date.get(&key).copied().unwrap_or(0)}));
    }
    Ok(out)
}

/// 存量会话账本回补：历史消息里存有每条回答的 token 数（prompt/completion/totalTokens），
/// 但用量记账上线之前没有 usage 落账——启动时把上线前的回答按其时间戳合成 usage 条目。
/// 口径：每条 assistant 回答 = 1 轮；模型未随消息落盘记 "history"；缓存/截断/压缩无历史口径记 0。
/// 防重：切线 = 现账本最早 ts（上线后的回合已由实时记账覆盖）+ (session, ts) 去重 + stamp 单工人。
pub fn backfill_usage_ledger() -> Result<usize> {
    if !crate::usage::claim_backfill() {
        return Ok(0); // 另一进程已认领/已完成
    }
    let cut = crate::usage::earliest_ts().unwrap_or_else(crate::util::now_millis);
    let mut seen: std::collections::HashSet<(String, i64)> = crate::usage::read_entries()
        .iter()
        .filter_map(|v| {
            let s = v.get("session")?.as_str()?.to_string();
            let t = v.get("ts")?.as_i64()?;
            Some((s, t))
        })
        .collect();
    let mem = bucket();
    let mut n = 0usize;
    for sid in mem.list_session_dirs() {
        for m in mem.get_session_history(&sid) {
            if m.is_user() {
                continue;
            }
            let Some(total) = m.total_tokens else { continue };
            if m.created_at <= 0 || m.created_at >= cut {
                continue;
            }
            let key = (m.session_id.clone(), m.created_at);
            if seen.contains(&key) {
                continue;
            }
            seen.insert(key);
            let (prompt, completion) = match (m.prompt_tokens, m.completion_tokens) {
                (Some(p), Some(c)) => (p, c),
                _ => (total, 0), // 旧格式只落了总数
            };
            crate::usage::record_turn_at(
                m.created_at,
                &m.session_id,
                "history",
                1,
                prompt,
                completion,
                0,
                m.duration_ms.unwrap_or(0),
                0,
                0,
                0,
            );
            n += 1;
        }
    }
    Ok(n)
}

/// 绑定（无实例版；LOCKED = 已有对话；解绑回沙箱不受锁定限制=单向退出口）
pub fn bind_free(session_id: &str, workspace: Option<&str>, create: bool) -> Result<SessionInfo> {
    let mem = bucket();
    let msgs = mem.get_session_history(session_id);
    let locked = !msgs.is_empty();
    match workspace {
        Some(w) if !w.trim().is_empty() => {
            // 锁定只冻结「绑定/换项目」——对话中途换根会让历史里的相对路径指错地方
            if locked {
                return Err(anyhow!("LOCKED"));
            }
            let path = PathBuf::from(w.trim());
            if !path.is_dir() {
                if create {
                    std::fs::create_dir_all(&path).map_err(|e| anyhow!("目录创建失败: {}", e))?;
                } else {
                    return Err(anyhow!("目录不存在"));
                }
            }
            data_store::write_binding(session_id, Some(&path))?;
        }
        // 解绑回沙箱：锁定态放行（已产出文件留在原项目，仅后续产出回沙箱）
        _ => data_store::write_binding(session_id, None)?,
    }
    session_info(session_id)
}

/// 重命名（空 = 恢复自动标题）
pub fn rename_free(session_id: &str, title: &str) -> Result<()> {
    let t = title.trim();
    if t.chars().count() > 50 {
        return Err(anyhow!("标题 ≤50 字符"));
    }
    let dir = data_store::session_dir(session_id);
    std::fs::create_dir_all(&dir)?;
    if t.is_empty() {
        let _ = std::fs::remove_file(data_store::title_file(session_id));
        // 「恢复自动标题」立即重派生落盘：保住「有消息必有 title.txt」不变量
        //（scan_sessions 快路径零消息解析的前提），下次列表不必为此全量加载
        if let Some(m) = bucket().get_session_history(session_id).iter().find(|m| m.is_user()) {
            let _ = crate::util::atomic_write(&data_store::title_file(session_id), &truncate_plain(&m.content, 20));
        }
    } else {
        crate::util::atomic_write(&data_store::title_file(session_id), t)?;
    }
    Ok(())
}

/// 删除会话全部痕迹
pub fn delete_free(session_id: &str) -> Result<()> {
    bucket().clear_session(session_id);
    crate::service::attachment::clear_session(session_id);
    data_store::delete_session_artifacts(session_id);
    Ok(())
}

/// 归档/恢复会话：只写/清归档标记，历史、绑定、附件、派生沙箱全保留
pub fn archive_free(session_id: &str, archived: bool) -> Result<()> {
    if bucket().get_session_history(session_id).is_empty() && !data_store::session_dir(session_id).exists() {
        return Err(anyhow!("会话不存在"));
    }
    data_store::set_session_archived(session_id, archived)
}

/// 当前激活实例（无则 None）
pub async fn active() -> Option<Arc<ChatService>> {
    SERVICE.lock().await.clone()
}

#[allow(dead_code)]
fn _keep_schedule_import() {
    let _ = schedule::list();
}

/// 工作区锚点块：根目录 + 顶层条目预览（目录带 /，目录优先按名排序；超 40 项收敛为计数）
fn workspace_block(root: &Path) -> String {
    let mut s = format!("\n\n## 工作区\n当前会话工作区根目录：{}", root.display());
    let mut dirs: Vec<String> = Vec::new();
    let mut files: Vec<String> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(root) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if e.path().is_dir() {
                dirs.push(format!("{}/", name));
            } else {
                files.push(name);
            }
        }
    }
    dirs.sort();
    files.sort();
    dirs.extend(files);
    if dirs.is_empty() {
        s.push_str("\n顶层内容：（空目录或暂不可读）");
        return s;
    }
    const CAP: usize = 40;
    let joined = dirs
        .iter()
        .take(CAP)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("、");
    s.push_str(&format!("\n顶层内容：{}", joined));
    if dirs.len() > CAP {
        s.push_str(&format!("…（共 {} 项）", dirs.len()));
    }
    s
}

#[cfg(test)]
mod ws_block_tests {
    use super::*;

    #[test]
    fn concurrent_turns_keep_model_thinking_and_window() {
        use crate::model::ThinkingMode;
        use std::sync::atomic::Ordering;
        let service = ChatService::create(std::env::temp_dir()).unwrap();
        let mut cfg = Config::default();
        cfg.models = [("A", 32000), ("B", 64000)].into_iter().map(|(name, window)| config::ModelConfig {
            name: name.into(), model: name.into(), context_window: Some(window), ..Default::default()
        }).collect();
        let base = Agent::new(
            Arc::new(RwLock::new(config::create_model_for(&cfg.models[0]))),
            service.memory.clone(), Arc::new(ToolRegistry::new()), service.event_bus.clone(),
        );
        *service.config.write().unwrap() = Some(Arc::new(cfg));
        std::thread::scope(|scope| {
            let barrier = Arc::new(std::sync::Barrier::new(2));
            for (name, mode, expected, window) in [
                ("A", "on", ThinkingMode::On, 32000), ("B", "off", ThinkingMode::Off, 64000),
            ] {
                let (service, base, barrier) = (service.clone(), base.clone(), barrier.clone());
                scope.spawn(move || {
                    barrier.wait();
                    for _ in 0..20 {
                        let run = service.turn_agent(&base, Some(name), Some(mode));
                        let run = run.unwrap();
                        let client = run.model.read().unwrap();
                        assert_eq!(client.model_name, name);
                        assert_eq!(client.thinking_mode, expected);
                        assert_eq!(run.compact_window.load(Ordering::Relaxed), window);
                    }
                });
            }
        });
        assert_eq!(base.model.read().unwrap().thinking_mode, ThinkingMode::Auto);
    }

    #[test]
    fn workspace_block_lists_root_and_entries() {
        let dir = std::env::temp_dir().join(format!("nanuk_ws_block_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("README.md"), "x").unwrap();
        let block = workspace_block(&dir);
        assert!(block.contains("## 工作区"));
        assert!(block.contains(&dir.display().to_string()));
        assert!(block.contains("sub/"));
        assert!(block.contains("README.md"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
