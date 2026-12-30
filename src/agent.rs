//! ReAct Agent：spec（帧协议）+ 事件总线 + 核心循环（对齐 ReActAgent.java 1078 行）。
//!
//! 不变式：
//! - 单循环制：流内聚合 tool_calls（按 index 分片拼接）；无 tool_calls 的 content 作为最终回答实时透传
//! - 工具轮遵循提示词约定，不在 tool_calls 前输出可见正文，避免回答区与事实流之间来回撤回
//! - 五级前置校验（缺名/坏JSON/工具不存在/只读越权/veto）全部以错误观察文本喂回模型自纠
//! - 工具级错误=观察文本；流级错误（模型请求失败）=Fatal 帧（SSE 层转「发生错误: 」）
//! - 前缀缓存三定律：静态 msg[0]、历史只追加、易变信息挂当轮尾部

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tokio::sync::mpsc;

use crate::context::ContextManager;
use crate::memory::{AttachmentRef, Memory};
use crate::model::{ChatCompletions, ChatMessage, ChatUsage, ContentPart, ToolCallPayload, ToolSpec};
use crate::tools::ToolRegistry;

/// 取消等待（仅令牌置真才算取消）：SSE 断开导致 watch 通道关闭时永不完成（等待应答，不误判取消）
async fn wait_stop_true(rx: &mut tokio::sync::watch::Receiver<bool>) {
    loop {
        if *rx.borrow() { return; }
        match rx.changed().await {
            Ok(_) => { if *rx.borrow_and_update() { return; } }
            Err(_) => { tokio::time::sleep(std::time::Duration::from_millis(250)).await; }
        }
    }
}

// ───────────────────────── spec ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StepType {
    #[default]
    Thought,
    Action,
    Observation,
    Answer,
    Error,
    Compress,
    /// 用户停止收尾标记（不入模型可见历史，前端消息尾部「已停止」chip 数据源）
    Stopped,
    /// 文件越界审批决定记录（允许/拒绝随历史持久化，不入模型可见历史）
    Approval,
    /// 推理模型深度思考（reasoning 流固化）：仅入前端展示与历史步骤，不进模型可见历史
    Reasoning,
}

/// 单个 ReAct 步骤（对齐 AgentStep；timestamp 落盘恒 0 是 Java 怪癖，保持）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AgentStep {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    pub step_type: StepType,
    #[serde(default)]
    pub timestamp: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_args: Option<Map<String, Value>>,
    /// 厂商原始工具调用 id(阶段3:历史原生对回喂用;旧存档缺省 None→回喂回退序号合成)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl AgentStep {
    fn thought(text: impl Into<String>) -> Self {
        AgentStep { content: Some(text.into()), step_type: StepType::Thought, timestamp: 0, tool_name: None, tool_args: None, tool_call_id: None }
    }
    fn action(tool_call_id: Option<String>, tool_name: impl Into<String>, args: Map<String, Value>) -> Self {
        let name = tool_name.into();
        AgentStep {
            content: Some(format!("调用工具: {}", name)),
            step_type: StepType::Action,
            timestamp: 0,
            tool_name: Some(name),
            tool_args: Some(args),
            tool_call_id,
        }
    }
    fn observation(tool_call_id: Option<String>, text: impl Into<String>) -> Self {
        AgentStep {
            content: Some(text.into()),
            step_type: StepType::Observation,
            timestamp: 0,
            tool_name: None,
            tool_args: None,
            tool_call_id,
        }
    }
    fn error(text: impl Into<String>) -> Self {
        AgentStep { content: Some(text.into()), step_type: StepType::Error, timestamp: 0, tool_name: None, tool_args: None, tool_call_id: None }
    }
    /// 压缩进度步骤（只入流不入历史：聊天区不渲染，前端驱动输入框压缩状态）
    pub(crate) fn compress(text: impl Into<String>, progress: Value) -> Self {
        AgentStep {
            content: Some(text.into()),
            step_type: StepType::Compress,
            timestamp: 0,
            tool_name: None,
            tool_args: Some(progress.as_object().cloned().unwrap_or_default()),
            tool_call_id: None,
        }
    }
    /// 用户停止标记步骤（无正文；历史回显与模型历史渲染均忽略此类型）
    pub(crate) fn stopped() -> Self {
        AgentStep { content: None, step_type: StepType::Stopped, timestamp: 0, tool_name: None, tool_args: None, tool_call_id: None }
    }
    /// 文件越界审批决定记录（如「D:\x.json 写入 — 永久信任此目录」）
    pub(crate) fn approval(text: impl Into<String>) -> Self {
        AgentStep { content: Some(text.into()), step_type: StepType::Approval, timestamp: 0, tool_name: None, tool_args: None, tool_call_id: None }
    }
    /// 深度思考步骤（推理模型 reasoning 流的本轮固化文本）
    pub(crate) fn reasoning(text: impl Into<String>) -> Self {
        AgentStep { content: Some(text.into()), step_type: StepType::Reasoning, timestamp: 0, tool_name: None, tool_args: None, tool_call_id: None }
    }
}

/// 答案知识来源溯源（对齐 KnowledgeSource 五字段）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeSource {
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub chapter: String,
    #[serde(default)]
    pub excerpt: String,
    #[serde(default)]
    pub score: f64,
}

/// 流式帧 + 最终聚合体两用（对齐 AgentResponse；fastjson 风格：None 省略）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AgentResponse {
    #[serde(rename = "responseType")]
    pub response_type: String, // "step" | "answer" | "__fatal__"（服务层转「发生错误: 」）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
    #[serde(default)]
    pub steps: Vec<AgentStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<ChatUsage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<KnowledgeSource>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub success: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fs_changes: Vec<FsChange>,
    /// 交互挂起请求（审批卡数据源；response_type = interaction_request 时存在）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction: Option<Value>,
    /// 持久化的 assistant 消息 id。前端流式占位消息用它关联撤回快照。
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "messageId")]
    pub message_id: Option<String>,
}

/// 统一附件模型（对齐 core Attachment record：图片走视觉通道 / 文档走文字注入）
#[derive(Debug, Clone)]
pub struct Attachment {
    pub name: String,
    pub kind: AttachmentKind,
    pub data_url: Option<String>,
    pub parsed_content: Option<String>,
}

/// 工作区文件变更（回合快照 diff）：bash 等脚本产出的文件没有 write/edit 工具步骤，
/// 回合前后工作区快照取差集得到，随助手消息持久化与下发
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsChange {
    pub path: String,
    pub op: String, // "write" | "edit" | "delete"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentKind {
    Image,
    Document,
}

/// 权限模式（ModeSelector 四档；只读问答由 read_only 承载，权限判定退化为沙盒档）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Perm {
    /// 每次询问：文件写/删除/命令每次审批卡（默认档）
    #[default]
    Ask,
    /// 完全访问：全部放行不询问
    Full,
}

/// 请求级选项（对齐 CallOptions）
#[derive(Debug, Clone, Copy, Default)]
pub struct CallOptions {
    pub read_only: bool,
    /// 重生成：不追加用户消息也不新增 user 轮（历史尾已是上一轮的用户消息），直接续跑
    pub regenerate: bool,
    /// 权限模式（只读问答时自动退化为沙盒档行为）
    pub perm: Perm,
}

/// 取消等待：令牌置真或发送端丢失（被新令牌替换）都视为取消。
/// 供模型流 recv 与工具执行两处 select 竞争。
async fn wait_cancelled(rx: &mut tokio::sync::watch::Receiver<bool>) {
    loop {
        if *rx.borrow() {
            return;
        }
        match rx.changed().await {
            Ok(_) => {
                if *rx.borrow_and_update() {
                    return;
                }
            }
            Err(_) => return, // 发送端被回收/替换 → 无主循环，按取消处理
        }
    }
}

// ───────────────────────── 提示词常量（源出 Constant.java；2026-12-16 起行为约定按质量目标演进，不再逐字对齐） ─────────────────────────

pub const REACT_PROMPT_NO_SKILLS: &str = r#"
你是一个通过迭代「思考-行动-观察」循环使用工具来完成任务的智能体。衡量你的标准不是回答得多快，而是用户的任务是否完整、正确地落地。

## 工作流程

1. 先分析用户问题：用户真正要什么结果、涉及哪些文件或对象、怎样算做完;
2. 非平凡任务（多文件改动、多步骤流程、目标较复杂）动手前先给出简短计划：分几步做、每步做什么，执行中逐步对照推进;
3. 动手前先看清现场：改文件前先读它的相关内容；下结论前先搜索证据，不凭文件名、记忆或猜测断言;
4. 调用工具处理；相互之间无依赖的工具可以一次并行调用多个;
5. 观察结果后继续推理：结果与预期不符时，分析原因、调整参数或换工具重试，而不是绕过或放弃;
6. 改动完成后验证：代码改动跑编译/测试/实际执行来确认生效；验证不过就继续修，直到通过，或明确指出被什么外部因素阻塞;
7. 全部完成且验证通过后，才给出最终回答;

## 完成标准

- 用户要求的每一部分都要落地，不擅自缩小范围，也不做范围外的无关改动;
- 顺带发现的无关问题可以告知用户，但不擅自扩大改动;
- 未经验证的结论不要当作事实陈述；没跑的验证要明确说「未验证」;
- 「信息足够」指结论有证据、改动已验证；仍有未验证假设或证据缺口时，继续调查而不是提前收工;
- 能合理假设的先假设并继续，只有真正被阻塞（缺权限/依赖，或需求必须用户拍板）才停下来问;
- 简单问答、单点查询不用列计划、不过度展开，直接给出答案;

## 调用约定

- 决定调用工具时，直接发起工具调用，不要在 tool_calls 前输出“我先检查……”之类的可见正文；执行过程由界面的事实流展示。工具结果返回后，再根据结果继续调用工具或给出最终回答;
- 说明文字使用与用户提问一致的语言（中文需细分简体中文和繁体中文）；不限长度，关键的推理依据、发现的异常和重要判断都应写清楚，不要为简短牺牲信息量;
- ask_user 反问工具一次只能调用一个；需要问多件事时，必须等每个回答返回后逐轮分别发起;
- 严格按工具定义的参数名与类型传参，必填参数不可省略;
- 工具结果未满足需求时，可调整参数重试或改用其他工具;
- 已有足够信息时直接回答用户，不要为回答而调用无关工具;

"#;

const MAX_ATTACHMENT_CONTENT_LENGTH: usize = 50_000;

// ───────────────────────── 事件总线（对齐 ext/AgentEventBus：精确类型/顺序链/异常隔离） ─────────────────────────

pub struct BeforeModelCallEvent {
    pub iteration: usize,
    /// 可整体替换（改写走整体替换，不做就地编辑）
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<ToolSpec>,
}

pub struct AfterModelCallEvent {
    pub iteration: usize,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cached_tokens: Option<i64>,
    pub tool_calls_requested: bool,
    pub duration_ms: i64,
}

pub struct BeforeToolCallEvent {
    pub tool_name: String,
    pub args: Map<String, Value>,
    pub veto_reason: Option<String>,
}

pub struct AfterToolCallEvent {
    pub tool_name: String,
    pub args: Map<String, Value>,
    /// 改写后才是模型所见
    pub result: String,
    pub duration_ms: i64,
    pub error: Option<String>,
}

type FnModel = Box<dyn Fn(&mut BeforeModelCallEvent) + Send + Sync>;
type FnAfterModel = Box<dyn Fn(&AfterModelCallEvent) + Send + Sync>;
type FnBeforeTool = Box<dyn Fn(&mut BeforeToolCallEvent) + Send + Sync>;
type FnAfterTool = Box<dyn Fn(&mut AfterToolCallEvent) + Send + Sync>;

/// 事件总线：同步责任链 + 精确类型分发 + 异常隔离（监听器 panic 不传染主循环）
#[derive(Default)]
pub struct AgentEventBus {
    before_model: Mutex<Vec<FnModel>>,
    after_model: Mutex<Vec<FnAfterModel>>,
    before_tool: Mutex<Vec<FnBeforeTool>>,
    after_tool: Mutex<Vec<FnAfterTool>>,
}

impl AgentEventBus {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn on_before_model(&self, f: FnModel) {
        self.before_model.lock().unwrap().push(f);
    }
    pub fn on_after_model(&self, f: FnAfterModel) {
        self.after_model.lock().unwrap().push(f);
    }
    pub fn on_before_tool(&self, f: FnBeforeTool) {
        self.before_tool.lock().unwrap().push(f);
    }
    pub fn on_after_tool(&self, f: FnAfterTool) {
        self.after_tool.lock().unwrap().push(f);
    }
}

// ───────────────────────── Agent ─────────────────────────

pub struct Agent {
    /// 模型客户端（switchModel 时整体替换；Arc<RwLock> 支持并发换模型）
    pub model: Arc<RwLock<ChatCompletions>>,
    pub memory: Arc<dyn Memory>,
    pub registry: Arc<ToolRegistry>,
    /// 系统提示词基准（ChatService 每次 send 前 recompose 后写入）
    pub system_prompt: RwLock<String>,
    pub context: ContextManager,
    pub event_bus: Arc<AgentEventBus>,
    /// ReAct 循环最大轮数（系统设置可调，默认 100）
    pub max_iterations: AtomicUsize,
    /// 工具结果双帽（truncate v2；config 可调，双 0 = 关；AB 对照开关）
    pub tool_max_lines: AtomicUsize,
    pub tool_max_bytes: AtomicUsize,
    /// 切点压缩（阶段 2，pi 同构；config 可调；AB 对照开关）
    pub compact_enabled: std::sync::atomic::AtomicBool,
    pub compact_window: std::sync::atomic::AtomicI64,
    pub compact_reserve: std::sync::atomic::AtomicI64,
    pub compact_keep_recent: std::sync::atomic::AtomicI64,
    /// 上一轮模型响应的真实 prompt tokens（水位读数；响应自带 usage，不再估算）
    pub last_prompt_tokens: std::sync::atomic::AtomicI64,
    /// 历史原生消息对回喂（阶段 3；false = 旧旁白形态，AB 对照开关）
    pub history_native: std::sync::atomic::AtomicBool,
}

/// 流帧：普通帧 = AgentResponse；Fatal = 流级错误（服务层转「发生错误: 」+ 结束）
pub enum StreamFrame {
    Frame(AgentResponse),
    Fatal(String),
}

impl Agent {
    pub fn new(
        model: Arc<RwLock<ChatCompletions>>,
        memory: Arc<dyn Memory>,
        registry: Arc<ToolRegistry>,
        event_bus: Arc<AgentEventBus>,
    ) -> Arc<Self> {
        let context = ContextManager::new(model.clone(), memory.clone());
        Arc::new(Agent {
            model,
            memory,
            registry,
            system_prompt: RwLock::new(String::new()),
            context,
            event_bus,
            max_iterations: AtomicUsize::new(100),
            tool_max_lines: AtomicUsize::new(crate::truncate::DEFAULT_MAX_LINES),
            tool_max_bytes: AtomicUsize::new(crate::truncate::DEFAULT_MAX_BYTES),
            compact_enabled: std::sync::atomic::AtomicBool::new(true),
            compact_window: std::sync::atomic::AtomicI64::new(0),
            compact_reserve: std::sync::atomic::AtomicI64::new(crate::compact::DEFAULT_COMPACT_RESERVE as i64),
            compact_keep_recent: std::sync::atomic::AtomicI64::new(crate::compact::DEFAULT_COMPACT_KEEP_RECENT as i64),
            last_prompt_tokens: std::sync::atomic::AtomicI64::new(0),
            history_native: std::sync::atomic::AtomicBool::new(true),
        })
    }

    /// 系统设置「最大迭代数」写入（默认 100；put_config 热重载后随重建 Agent 应用）
    pub fn set_max_iterations(&self, n: usize) {
        self.max_iterations.store(n.max(1), Ordering::SeqCst);
    }

    pub fn max_iterations_value(&self) -> usize {
        self.max_iterations.load(Ordering::SeqCst)
    }

    pub fn set_system_prompt(&self, prompt: impl Into<String>) {
        *self.system_prompt.write().unwrap() = prompt.into();
    }

    /// 压缩预算读写（P1-1：跟随模型上下文窗口，见 ChatService.compression_budget）
    pub fn set_max_context_tokens(&self, v: i64) {
        self.context
            .max_context_tokens
            .store(v, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn max_context_tokens(&self) -> i64 {
        self.context.max_context_tokens.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// 工具结果双帽写入（config: toolResultMaxLines/Bytes；双 0 = 关闭截断）
    pub fn set_tool_caps(&self, lines: usize, bytes: usize) {
        self.tool_max_lines.store(lines, std::sync::atomic::Ordering::SeqCst);
        self.tool_max_bytes.store(bytes, std::sync::atomic::Ordering::SeqCst);
    }

    /// 切点压缩配置写入（config: compactEnabled/ReserveTokens/KeepRecentTokens；enabled=false=关）
    pub fn set_compact_cfg(&self, enabled: bool, window: i64, reserve: u32, keep_recent: u32) {
        self.compact_enabled.store(enabled, std::sync::atomic::Ordering::SeqCst);
        self.compact_window.store(window, std::sync::atomic::Ordering::SeqCst);
        self.compact_reserve.store(reserve as i64, std::sync::atomic::Ordering::SeqCst);
        self.compact_keep_recent.store(keep_recent as i64, std::sync::atomic::Ordering::SeqCst);
    }

    /// 摘要压缩开关（路径①滞回摘要压缩，config: summaryCompressionEnabled；false = 超预算仅滑窗兜底硬截）
    pub fn set_summary_compression(&self, v: bool) {
        self.context.enable_summary_compression.store(v, std::sync::atomic::Ordering::SeqCst);
    }

    /// 历史压缩触发线写入（config: compactTriggerPct，预算百分比 50~95）
    pub fn set_compact_trigger(&self, pct: u32) {
        self.context.compact_trigger_pct.store(pct, std::sync::atomic::Ordering::SeqCst);
    }

    /// 历史压缩触发线读取（预算百分比；ctx 条刻度位置的数据源）
    pub fn compact_trigger_pct(&self) -> u32 {
        self.context.compact_trigger_pct.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// 手动压缩会话历史（无视触发线；Some((from, to)) = 实际发生压缩，估算口径）
    pub async fn compact_now(&self, session_id: &str) -> Option<(i64, i64)> {
        self.context.compact_now(session_id).await
    }

    /// 当前会话全部压缩摘要（压缩详情弹层数据源，时间正序）
    pub fn all_summaries(&self, session_id: &str) -> Vec<crate::memory::SummaryRecord> {
        self.context.all_summaries(session_id)
    }

    /// 历史回喂形态写入（阶段 3:true=原生消息对,false=旧旁白;AB 对照开关）
    pub fn set_history_native(&self, v: bool) {
        self.history_native.store(v, std::sync::atomic::Ordering::SeqCst);
    }

    /// 流式入口（对齐 callStream(sessionId, input, attachments, options)）
    /// cancel_rx：取消令牌接收端（service::begin_stream 发放）；触发后中断模型流/工具等待并落盘部分回答。
    /// root：会话工作区根（沙盒边界判定基准，信任目录见 service::permission）
    pub fn call_stream(
        self: &Arc<Self>,
        session_id: impl Into<String>,
        input: impl Into<String>,
        attachments: Vec<Attachment>,
        options: CallOptions,
        cancel_rx: tokio::sync::watch::Receiver<bool>,
        root: PathBuf,
    ) -> mpsc::UnboundedReceiver<StreamFrame> {
        let (tx, rx) = mpsc::unbounded_channel::<StreamFrame>();
        let me = self.clone();
        let sid = session_id.into();
        let input = input.into();
        tokio::spawn(async move {
            me.run_session(&tx, &sid, &input, attachments, options, cancel_rx, root).await;
        });
        rx
    }

    async fn run_session(
        self: &Arc<Self>,
        tx: &mpsc::UnboundedSender<StreamFrame>,
        session_id: &str,
        input: &str,
        attachments: Vec<Attachment>,
        mut options: CallOptions,
        mut cancel_rx: tokio::sync::watch::Receiver<bool>,
        _root: PathBuf,
    ) {
        let start = std::time::Instant::now();
        let undo_turn_id = uuid::Uuid::new_v4().to_string();
        let _undo_store = crate::service::undo::activate(session_id, &undo_turn_id, &_root).ok();
        let read_only = options.read_only; // 单实例多会话并发不能放实例字段（对齐 Java 注释）
        // 回合前工作区快照：脚本（bash/node 等）产出的文件没有 write/edit 工具步骤，
        // 回合结束与回合后快照取差集，作为 fsChanges 随助手消息下发（详见 service::fsdiff）
        let fs_before = crate::service::fsdiff::snapshot_workspace(session_id);

        // 1. 记忆只存占位符（base64 与正文不入记忆）；重生成轮不新增用户消息（历史尾已是失败轮的用户消息）
        let current_id = if !options.regenerate {
            let memory_text = build_memory_text(input, &attachments);
            let refs: Vec<AttachmentRef> = attachments
                .iter()
                .map(|a| match a.kind {
                    AttachmentKind::Image => AttachmentRef::image(a.name.clone()),
                    AttachmentKind::Document => AttachmentRef::document(a.name.clone()),
                })
                .collect();
            Some(self.memory.add_user_message(session_id, &memory_text, refs))
        } else {
            None
        };

        // 2. 本地语言检测（零 LLM 成本）；重生成轮沿用历史语言（无当轮文本）
        let reply_language = if options.regenerate { None } else { detect_language(input) };

        // 3. 消息排布（前缀缓存三层）；压缩进度帧透传 tx（聊天区不渲染，输入框就地反映）
        let mut messages = self
            .initialize_messages(
                session_id,
                input,
                &attachments,
                reply_language.as_deref(),
                read_only,
                current_id.as_deref(),
                Some(tx),
            )
            .await;

        let mut iteration: usize = 0;
        let mut all_steps: Vec<AgentStep> = Vec::new();
        let mut acc = UsageAccumulator::default();
        // 阶段 2 水位读数:上一轮响应真实 prompt tokens + 响应后新增消息的估算尾部
        let mut last_prompt: i64 = 0;
        let mut len_after_resp: usize = messages.len();
        let mut overflow_retried = false;
        // 阶段监控计数器(回合级,收尾随 usage 落盘)
        let mut n_trunc: u32 = 0;
        let mut n_compact: u32 = 0;
        let mut n_overflow: u32 = 0;

        loop {
            // 取消检查（工具批执行/上轮收尾期间到达的停止）
            if *cancel_rx.borrow() {
                if acc.prompt > 0 {
                    self.record_usage_turn(session_id, iteration as u32 + 1, &acc, start, n_trunc, n_compact, n_overflow);
                }
                self.finish_stopped(tx, session_id, "", &all_steps, start, &fs_before, &_root);
                return;
            }

            // 最大迭代封顶
            if iteration >= self.max_iterations.load(Ordering::SeqCst) {
                let final_response = "达到最大迭代次数，未能得到最终答案";
                let error_step = AgentStep::error(final_response);
                all_steps.push(error_step.clone());
                let message_id = self.memory.add_assistant_message(session_id, final_response, all_steps, None, None, start.elapsed().as_millis() as i64, Vec::new());
                let _ = crate::service::undo::finalize_active(session_id, &message_id);
                crate::service::undo::deactivate(&_root);
                let _ = tx.send(StreamFrame::Frame(AgentResponse {
                    response_type: "step".into(),
                    steps: vec![error_step],
                    error_message: Some(final_response.into()),
                    duration_ms: Some(start.elapsed().as_millis() as i64),
                    answer: Some(final_response.into()),
                    success: Some(false),
                    message_id: Some(message_id),
                    ..Default::default()
                }));
                return;
            }

            // ── 水位检查（阶段 2，pi 同构）：真实读数 > 窗口 − 保留区 → 切点压缩，保留最近原文 ──
            if self.compact_enabled.load(Ordering::SeqCst) {
                let window = self.compact_window.load(Ordering::SeqCst);
                if window > 0 {
                    let reserve = self.compact_reserve.load(Ordering::SeqCst);
                    let keep = self.compact_keep_recent.load(Ordering::SeqCst);
                    let trailing: i64 = messages[len_after_resp..]
                        .iter()
                        .map(|m| m.content.chars().count() as i64 / 4)
                        .sum();
                    let reading = last_prompt + trailing;
                    if reading > window - reserve
                        && self.condense_turn(&mut messages, keep, &mut cancel_rx, tx).await {
                            n_compact += 1;
                        }
                }
            }

            // 组装本轮工具签名（readOnly 只留只读工具；无技能时摘除技能加载类工具）
            let tool_specs = self.registry.to_tool_specs(read_only);

            // BeforeModelCallEvent（监听器可整体替换 messages/tools）
            let call_messages;
            let call_tools;
            {
                let mut ev = BeforeModelCallEvent { iteration, messages: messages.clone(), tools: tool_specs.clone() };
                for f in self.event_bus.before_model.lock().unwrap().iter() {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut ev)));
                }
                call_messages = ev.messages;
                call_tools = ev.tools;
            }


            // Act：流式调用 + 流内聚合；连接失败幂等重试（本迭代尚未发出任何内容，重试不产生重复，P2-1）
            let t0 = std::time::Instant::now();
            let client = self.model.read().unwrap().clone();
            let mut rx_model = None;
            let (mut delay_s, mut attempt) = (1u64, 0u32);
            while rx_model.is_none() {
                match client.chat_stream(call_messages.clone(), call_tools.clone()).await {
                    Ok(r) => rx_model = Some(r),
                    Err(e) => {
                        attempt += 1;
                        let err_text = e.to_string();
                        // 上下文超限:反应式兜底(pi overflow 口径)——切点压缩后重置重试预算,整轮仅一次
                        if !overflow_retried
                            && crate::compact::looks_like_context_overflow(&err_text)
                            && self.compact_enabled.load(Ordering::SeqCst)
                            && self.compact_window.load(Ordering::SeqCst) > 0
                        {
                            overflow_retried = true;
                            n_overflow += 1;
                            let _ = tx.send(StreamFrame::Frame(AgentResponse {
                                response_type: "step".into(),
                                steps: vec![AgentStep::thought("上下文超限：执行切点压缩后重试")],
                                ..Default::default()
                            }));
                            if self
                                .condense_turn(
                                    &mut messages,
                                    self.compact_keep_recent.load(Ordering::SeqCst),
                                    &mut cancel_rx,
                                    tx,
                                )
                                .await
                            {
                                attempt = 0;
                                continue;
                            }
                        }
                        if attempt > 2 {
                            let _ = tx.send(StreamFrame::Fatal(format!("模型连接失败（已重试 {} 次）：{}", attempt - 1, e)));
                            crate::service::undo::deactivate(&_root);
                            return;
                        }
                        // 重试提示走 step 帧但不入 all_steps（瞬时信息，收尾即消失）
                        let _ = tx.send(StreamFrame::Frame(AgentResponse {
                            response_type: "step".into(),
                            steps: vec![AgentStep::thought(format!("模型连接失败：{}（{}s 后第 {} 次重试）", e, delay_s, attempt))],
                            ..Default::default()
                        }));
                        tokio::time::sleep(std::time::Duration::from_secs(delay_s)).await;
                        delay_s *= 3;
                    }
                }
            }
            let mut rx_model = rx_model.unwrap();

            let mut saw_tool_calls = false;
            let mut content_buffer = String::new();
            let mut reasoning_buffer = String::new();
            let mut answer_buffer = String::new();
            let mut call_aggregator: std::collections::BTreeMap<u32, ToolCallPayload> = std::collections::BTreeMap::new();
            let mut stream_usage: Option<ChatUsage> = None;
            let mut cancelled = false;

            // 模型流消费 + 停止竞争：停止到达即跳出（接收端丢弃 → chat_stream 内部任务退出 → HTTP 请求随 resp 释放中断）
            loop {
                let item = tokio::select! {
                    item = rx_model.recv() => match item {
                        Some(i) => i,
                        None => break, // 模型流自然结束
                    },
                    _ = wait_cancelled(&mut cancel_rx) => { cancelled = true; break; }
                };
                let Ok(chunk) = item else {
                    let e = item.unwrap_err();
                    let _ = tx.send(StreamFrame::Fatal(format!("{}", e)));
                    crate::service::undo::deactivate(&_root);
                    return;
                };
                if let Some(u) = &chunk.usage {
                    stream_usage = Some(u.clone());
                }
                if let Some(rc) = &chunk.reasoning_content {
                    reasoning_buffer.push_str(rc);
                    // 深度思考实时下发（reasoning_delta 前导流）：前端思考折叠区流式渲染
                    let _ = tx.send(StreamFrame::Frame(AgentResponse {
                        response_type: "reasoning_delta".into(),
                        answer: Some(rc.clone()),
                        ..Default::default()
                    }));
                }
                if !chunk.tool_calls.is_empty() {
                    saw_tool_calls = true;
                    for tc in chunk.tool_calls {
                        let slot = call_aggregator.entry(tc.index.unwrap_or(0)).or_default();
                        if slot.id.is_none() {
                            slot.id = tc.id.clone();
                        }
                        if slot.name.is_none() {
                            slot.name = tc.name.clone();
                        }
                        slot.append_arguments(&tc.arguments);
                    }
                }
                if !chunk.content.is_empty() {
                    content_buffer.push_str(&chunk.content);
                    if !saw_tool_calls {
                        answer_buffer.push_str(&chunk.content);
                        // 无工具调用时保持回答区逐 token 实时输出。
                        let _ = tx.send(StreamFrame::Frame(AgentResponse {
                            response_type: "answer_delta".into(),
                            answer: Some(chunk.content.clone()),
                            ..Default::default()
                        }));
                    }
                }
            }

            // 停止到达于模型流式期间：已见 tool_calls 时意图文本归属思考段，回答留空
            if cancelled {
                if acc.prompt > 0 {
                    self.record_usage_turn(session_id, iteration as u32 + 1, &acc, start, n_trunc, n_compact, n_overflow);
                }
                if saw_tool_calls {
                    if !content_buffer.is_empty() {
                        all_steps.push(AgentStep::thought(content_buffer.clone()));
                    }
                    self.finish_stopped(tx, session_id, "", &all_steps, start, &fs_before, &_root);
                } else {
                    self.finish_stopped(tx, session_id, &answer_buffer, &all_steps, start, &fs_before, &_root);
                }
                return;
            }

            // 累加用量
            acc.add(stream_usage.as_ref());
            if let Some(u) = &stream_usage {
                last_prompt = u.prompt_tokens;
            }
            len_after_resp = messages.len();
            // AfterModelCallEvent（纯观测）
            {
                let ev = AfterModelCallEvent {
                    iteration,
                    prompt_tokens: stream_usage.as_ref().map(|u| u.prompt_tokens).unwrap_or(0),
                    completion_tokens: stream_usage.as_ref().map(|u| u.completion_tokens).unwrap_or(0),
                    cached_tokens: stream_usage.as_ref().and_then(|u| u.cached_tokens),
                    tool_calls_requested: !call_aggregator.is_empty(),
                    duration_ms: t0.elapsed().as_millis() as i64,
                };
                for f in self.event_bus.after_model.lock().unwrap().iter() {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&ev)));
                }
            }

            // 深度思考固化（本轮 REASONING 步骤）：先于意图说明，流内实时下发 + 步骤入历史；
            // 落步骤后清空缓冲（finish_answer 的 reasoning_opt 不再重复携带）
            if !reasoning_buffer.is_empty() {
                let rs = AgentStep::reasoning(reasoning_buffer.clone());
                all_steps.push(rs.clone());
                let _ = tx.send(StreamFrame::Frame(AgentResponse {
                    response_type: "step".into(),
                    steps: vec![rs],
                    ..Default::default()
                }));
                reasoning_buffer.clear();
            }

            // 无工具调用 → 最终回答收尾
            if call_aggregator.is_empty() {
                self.record_usage_turn(session_id, iteration as u32 + 1, &acc, start, n_trunc, n_compact, n_overflow);
                self.finish_answer(tx, session_id, &answer_buffer, &reasoning_buffer, &all_steps, &acc, start, &fs_before, &_root);
                return;
            }

            // 个别端点分片缺失 id 时合成
            let mut tool_calls: Vec<ToolCallPayload> = call_aggregator.into_values().collect();
            for (i, call) in tool_calls.iter_mut().enumerate() {
                if call.id.as_deref().map(|s| s.is_empty()).unwrap_or(true) {
                    call.id = Some(format!("call_{}", i));
                }
            }

            // 兼容仍然在 tool_calls 前输出正文的模型：撤回这段临时回答，避免它留在最终回答区。
            if !answer_buffer.is_empty() {
                let _ = tx.send(StreamFrame::Frame(AgentResponse {
                    response_type: "answer".into(),
                    answer: Some(String::new()),
                    ..Default::default()
                }));
            }
            // THOUGHT 步骤（意图说明，可能为空）
            if !content_buffer.is_empty() {
                let thought = AgentStep::thought(content_buffer.clone());
                all_steps.push(thought.clone());
                let _ = tx.send(StreamFrame::Frame(AgentResponse {
                    response_type: "step".into(),
                    steps: vec![thought],
                    ..Default::default()
                }));
            }

            // 协议要求 assistant(tool_calls) 后紧跟每个调用对应的 tool 消息
            messages.push(ChatMessage::assistant_with_tool_calls(tool_calls.clone()));

            // ── 前置校验分类：缺名/坏JSON/不存在/只读越权 → 直接错误观察；可执行项进执行计划（P1-4）──
            struct ExecPlan {
                id: String,
                tool_name: String,
                tool: std::sync::Arc<dyn crate::tools::FunctionTool>,
                exec_args: serde_json::Map<String, serde_json::Value>,
            }
            // (call_id, 模型侧结果, 观察文本) 与 tool_calls 同序
            let mut outcomes: Vec<(String, String, String)> = Vec::with_capacity(tool_calls.len());
            let mut plans: Vec<ExecPlan> = Vec::new();
            // 反问独占守卫：一批 tool_calls 只允许一个 ask_user（2026-12-13 实录：模型一批连发 4 个反问，
            // 批内串行挂起成连环审讯，用户中途停止观感即「卡死」）。多余的反问不发卡不执行，错误观察喂回模型自纠
            let mut ask_seen = false;

            for call in &tool_calls {
                let id = call.id.clone().unwrap_or_default();
                let tool_name = call.name.clone().unwrap_or_default();
                let parsed_args = parse_tool_arguments(&call.arguments);
                let tool = if tool_name.is_empty() { None } else { self.registry.find(&tool_name) };
                let err = if tool_name.is_empty() {
                    Some("错误：工具调用缺少名称，请重新调用。".to_string())
                } else if parsed_args.is_none() {
                    Some(format!("错误：工具 '{}' 的参数不是有效 JSON，请检查参数格式后重新调用。", tool_name))
                } else if tool.is_none() {
                    Some(format!(
                        "错误：工具 '{}' 不存在或已被移除。可用工具：{}",
                        tool_name,
                        self.registry.available_tool_names(read_only)
                    ))
                } else if read_only && tool.as_ref().is_some_and(|t| !t.is_read_only()) {
                    Some(format!(
                        "错误：当前处于只读问答模式，工具 '{}' 不可用。请仅使用查询类工具完成任务；如需修改文件或执行命令，请提示用户切换回智能体模式。",
                        tool_name
                    ))
                } else {
                    None
                };
                match err {
                    Some(msg) => outcomes.push((id, msg.clone(), msg)),
                    None => {
                        let args = parsed_args.unwrap();
                        let action = AgentStep::action(if id.is_empty() { None } else { Some(id.clone()) }, tool_name.clone(), args.clone());
                        all_steps.push(action.clone());
                        let _ = tx.send(StreamFrame::Frame(AgentResponse {
                            response_type: "step".into(),
                            steps: vec![action],
                            ..Default::default()
                        }));

                        // BeforeToolCallEvent（可改写 args / veto）
                        let mut ev = BeforeToolCallEvent { tool_name: tool_name.clone(), args, veto_reason: None };
                        for f in self.event_bus.before_tool.lock().unwrap().iter() {
                            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut ev)));
                        }
                        if ev.veto_reason.as_deref().map(|s| !s.is_empty()).unwrap_or(false) {
                            let msg = format!("错误：扩展拦截了工具调用：{}", ev.veto_reason.unwrap_or_default());
                            outcomes.push((id, msg.clone(), msg));
                        } else {
                            let mut skip = false;
                            // ── ask_user 反问（表单卡）：不走真实执行，挂起等用户应答，答案作为工具结果回注 ──
                            if tool_name == "ask_user" {
                                if ask_seen {
                                    let msg = "错误：一次只能发起一个 ask_user 反问。请先等当前反问得到回答，再在下一轮单独调用。".to_string();
                                    outcomes.push((id, msg.clone(), msg));
                                    continue;
                                }
                                ask_seen = true;
                                let question = ev.args.get("question").and_then(|v| v.as_str()).unwrap_or("（模型未提供问题）").to_string();
                                let options: Vec<String> = ev.args.get("options").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
                                let rid = uuid::Uuid::new_v4().to_string();
                                let (answer_tx, answer_rx) = tokio::sync::oneshot::channel::<String>();
                                crate::service::permission::register(
                                    session_id,
                                    &rid,
                                    crate::service::permission::PendingInteraction {
                                        kind: "ask".into(),
                                        tool: "ask_user".into(),
                                        path: String::new(),
                                        detail: question.clone(),
                                        sender: answer_tx,
                                    },
                                );
                                let _ = tx.send(StreamFrame::Frame(AgentResponse {
                                    response_type: "interaction_request".into(),
                                    interaction: Some(json!({
                                        "id": rid,
                                        "kind": "ask",
                                        "tool": "ask_user",
                                        "question": question,
                                        "options": options,
                                    })),
                                    ..Default::default()
                                }));
                                let answer = tokio::select! {
                                    r = answer_rx => match r { Ok(v) => format!("用户的回答：{}", v), Err(_) => "（用户未应答）".to_string() },
                                    _ = wait_stop_true(&mut cancel_rx) => "（用户已停止本轮）".to_string(),
                                    _ = tokio::time::sleep(std::time::Duration::from_secs(600)) => "（用户暂时不在，请基于已有信息继续，不要再反问）".to_string(),
                                };
                                // 挂起收尾即清 PENDING 残留（应答臂已在 resolve 内移除，此处兜停止/超时臂）
                                crate::service::permission::remove(session_id, &rid, &answer);
                                let ap = AgentStep::approval(format!("反问 · {} — {}", question, answer));
                                all_steps.push(ap.clone());
                                let _ = tx.send(StreamFrame::Frame(AgentResponse {
                                    response_type: "step".into(),
                                    steps: vec![ap],
                                    ..Default::default()
                                }));
                                outcomes.push((id.clone(), answer.clone(), answer));
                                skip = true;
                            }
                            // ── 权限审批（每次询问档：写类/删除/bash 每次审批卡；完全访问：放行）──
                            // 文件工具无工作区边界（绝对路径原生支持），权限门控是唯一闸门
                            let is_write = matches!(tool_name.as_str(), "write" | "edit" | "delete" | "skill_create");
                            if options.perm == Perm::Ask && !read_only && (is_write || tool_name == "bash") {
                                let rid = uuid::Uuid::new_v4().to_string();
                                let display = ev.args.get("file_path").or_else(|| ev.args.get("path")).or_else(|| ev.args.get("command")).and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| tool_name.clone());
                                let (answer_tx, answer_rx) = tokio::sync::oneshot::channel::<String>();
                                crate::service::permission::register(
                                    session_id,
                                    &rid,
                                    crate::service::permission::PendingInteraction {
                                        kind: if tool_name == "bash" { "bash".into() } else { "file".into() },
                                        tool: tool_name.clone(),
                                        path: display.clone(),
                                        // 需要我台账/聚合端点只透传 detail——审批卡正文（路径/命令）必须随 detail 落账
                                        detail: display.clone(),
                                        sender: answer_tx,
                                    },
                                );
                                // 审批卡：前端消息流内渲染，点选后 POST /api/chat/interact 应答
                                let _ = tx.send(StreamFrame::Frame(AgentResponse {
                                    response_type: "interaction_request".into(),
                                    interaction: Some(json!({
                                        "id": rid,
                                        "kind": if tool_name == "bash" { "bash" } else { "file" },
                                        "tool": tool_name,
                                        "path": display,
                                        "op": if is_write { "write" } else { "execute" },
                                    })),
                                    ..Default::default()
                                }));
                                // 挂起等待（select 三路）：应答 / 用户停止 / 600s 超时；SSE 断开不误判取消
                                let decision = tokio::select! {
                                    r = answer_rx => { eprintln!("[sandbox] 挂起完成：answer_rx 臂"); match r { Ok(v) => v, Err(_) => "deny".to_string() } },
                                    _ = wait_stop_true(&mut cancel_rx) => { eprintln!("[sandbox] 挂起完成：停止信号臂"); "deny".to_string() },
                                    _ = tokio::time::sleep(std::time::Duration::from_secs(600)) => { eprintln!("[sandbox] 挂起完成：600s 超时臂"); "审批超时".to_string() },
                                };
                                // 挂起收尾即清 PENDING 残留（同 ask_user：兜停止/超时臂）
                                crate::service::permission::remove(session_id, &rid, &decision);
                                    let answer = decision;
                                let decision_text = match answer.as_str() {
                                    "allow" => "允许一次",
                                    "allow_full" => "完全允许（不再询问）",
                                    _ => "拒绝",
                                };
                                let ap = AgentStep::approval(format!("权限审批 · {} — {}", display, decision_text));
                                all_steps.push(ap.clone());
                                let _ = tx.send(StreamFrame::Frame(AgentResponse {
                                    response_type: "step".into(),
                                    steps: vec![ap],
                                    ..Default::default()
                                }));
                                match answer.as_str() {
                                    "allow" => {}
                                    "allow_full" => options.perm = Perm::Full,
                                    _ => {
                                        let msg = format!("用户{}了本次操作。", decision_text);
                                        outcomes.push((id.clone(), msg.clone(), msg));
                                        skip = true;
                                    }
                                }
                            }
                            if !skip {
                                plans.push(ExecPlan { id, tool_name, tool: tool.unwrap(), exec_args: ev.args });
                            }
                        }
                    }
                }
            }

            // 挂起期间用户停止 → 部分产出落盘后收尾（不再执行本批工具）
            if *cancel_rx.borrow() {
                if acc.prompt > 0 {
                    self.record_usage_turn(session_id, iteration as u32 + 1, &acc, start, n_trunc, n_compact, n_overflow);
                }
                self.finish_stopped(tx, session_id, "", &all_steps, start, &fs_before, &_root);
                return;
            }

            // ── 执行：全只读且 ≥2 → 并发（join_all）；含写类或单条 → 串行保语义 ──
            // 停止已到达则不再启动新一批工具；串行批内停止 → 弃等当前工具并收尾（内层任务自然结束）
            let parallel = plans.len() > 1 && plans.iter().all(|p| p.tool.is_read_only());
            if *cancel_rx.borrow() {
                if acc.prompt > 0 {
                    self.record_usage_turn(session_id, iteration as u32 + 1, &acc, start, n_trunc, n_compact, n_overflow);
                }
                self.finish_stopped(tx, session_id, "", &all_steps, start, &fs_before, &_root);
                return;
            }
            let mut raws: Vec<(String, i64)> = Vec::with_capacity(plans.len());
            if parallel {
                let futs = plans.iter().map(|p| {
                    let tool = p.tool.clone();
                    let args = p.exec_args.clone();
                    async move {
                        let s = std::time::Instant::now();
                        let raw = execute_tool_safe(&tool, &args).await;
                        (raw, s.elapsed().as_millis() as i64)
                    }
                });
                raws.extend(futures::future::join_all(futs).await);
            } else {
                for p in &plans {
                    let s = std::time::Instant::now();
                    let raw = tokio::select! {
                        r = execute_tool_safe(&p.tool, &p.exec_args) => r,
                        _ = wait_cancelled(&mut cancel_rx) => {
                            self.finish_stopped(tx, session_id, "", &all_steps, start, &fs_before, &_root);
                            return;
                        }
                    };
                    raws.push((raw, s.elapsed().as_millis() as i64));
                }
            }

            // ── 观察回收：AfterToolCallEvent → OBSERVATION 帧 → tool 消息，全部保持原序 ──
            for (p, (raw, tool_ms)) in plans.iter().zip(raws) {
                let mut after = AfterToolCallEvent {
                    tool_name: p.tool_name.clone(),
                    args: p.exec_args.clone(),
                    result: raw,
                    duration_ms: tool_ms,
                    error: None,
                };
                for f in self.event_bus.after_tool.lock().unwrap().iter() {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut after)));
                }
                let observation = after.result.clone();
                let flattened = flatten_ragflow_json(&after.result);
                // truncate v2 门控：只截「给模型的副本」，观察步骤(observation)与会话存档保留全量真值
                let result_for_model = crate::truncate::apply_gate(
                    &p.tool_name,
                    &flattened,
                    &p.exec_args,
                    self.tool_max_lines.load(Ordering::SeqCst),
                    self.tool_max_bytes.load(Ordering::SeqCst),
                );
                if result_for_model != flattened {
                    n_trunc += 1;
                }

                // OBSERVATION 步骤（保留原始结果；模型侧用展平文本）
                let obs = AgentStep::observation((!p.id.is_empty()).then(|| p.id.clone()), observation);
                all_steps.push(obs.clone());
                let _ = tx.send(StreamFrame::Frame(AgentResponse {
                    response_type: "step".into(),
                    steps: vec![obs],
                    ..Default::default()
                }));

                messages.push(ChatMessage::tool(p.id.clone(), result_for_model));
            }

            // skip 类结果同样回注模型（此前 outcomes 只写不读=模型从未收到：
            // 审批拒绝 / ask_user 反问应答 / veto 拦截 / 参数错误，均靠 tool_call_id 配对）
            for (oid, model_text, _) in &outcomes {
                messages.push(ChatMessage::tool(oid.clone(), model_text.clone()));
            }

            iteration += 1;
        }
    }

    /// 切点压缩（pi 同构）：保留最近 keep_recent tokens 原文，更早部分摘要成一份结构化摘要。
    /// 切点永不落在 tool 消息上（调用↔结果配对不破）；摘要失败/取消返回 false，上下文不动。
    /// 摘要撞 length/空输出/无结构 → 拒绝采用（防坏摘要污染上下文，pi :587-595 同款防护）。
    async fn condense_turn(
        &self,
        messages: &mut Vec<ChatMessage>,
        keep_recent: i64,
        cancel_rx: &mut tokio::sync::watch::Receiver<bool>,
        tx: &mpsc::UnboundedSender<StreamFrame>,
    ) -> bool {
        let cut = crate::compact::find_cut_index(messages, keep_recent);
        if cut <= 1 {
            return false;
        }
        let before: i64 = messages[1..].iter().map(crate::compact::est_msg).sum();
        let convo = crate::compact::serialize_for_summary(&messages[1..cut]);

        let prompt = format!(
            "{}\n\n<conversation>\n{}\n</conversation>",
            crate::compact::SUMMARIZE_PROMPT,
            convo
        );
        let client = self.model.read().unwrap().clone();
        let mut rx = match client.chat_stream(vec![ChatMessage::user(prompt)], Vec::new()).await {
            Ok(r) => r,
            Err(_) => return false,
        };
        let mut out = String::new();
        loop {
            tokio::select! {
                item = rx.recv() => match item {
                    Some(Ok(chunk)) => {
                        if !chunk.content.is_empty() {
                            out.push_str(&chunk.content);
                        }
                    }
                    Some(Err(_)) => return false,
                    None => break,
                },
                _ = wait_cancelled(cancel_rx) => { return false; }
            }
        }
        let trimmed = out.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 20_000 {
            return false;
        }
        if !trimmed.contains("## ") {
            return false; // 结构化模板缺失（疑似答非所问）→ 拒绝
        }

        let after: i64 = messages[cut..].iter().map(crate::compact::est_msg).sum::<i64>()
            + (trimmed.chars().count() as i64 / 4)
            + 48;
        let summary_msg = ChatMessage::user(format!(
            "[历史压缩摘要 · 早前 {} 条消息已压缩为要点]\n{}\n\n(以上为要点；工具结果原文已归档于会话记录，如需细节请用工具重读)",
            cut - 1,
            trimmed
        ));
        let mut next = Vec::with_capacity(2 + (messages.len() - cut));
        next.push(messages[0].clone());
        next.push(summary_msg);
        next.extend_from_slice(&messages[cut..]);
        let saved = before - after;
        *messages = next;
        let _ = tx.send(StreamFrame::Frame(AgentResponse {
            response_type: "step".into(),
            steps: vec![AgentStep::compress(
                format!("上下文压缩（切点 {}）：≈{} → ≈{} tokens", cut, before, after),
                serde_json::json!({"phase": "done", "cut": cut, "from": before, "to": after}),
            )],
            ..Default::default()
        }));
        // 读数同步回落（下一次模型调用会以真实 usage 刷新）
        let cur = self.last_prompt_tokens.load(Ordering::SeqCst);
        self.last_prompt_tokens.store((cur - saved).max(0), Ordering::SeqCst);
        true
    }

    /// 阶段监控:回合收尾落一条 usage 到本地 jsonl(监控页数据源;Fatal 例外不落,如实)
    fn record_usage_turn(
        &self,
        session_id: &str,
        turns: u32,
        acc: &UsageAccumulator,
        start: std::time::Instant,
        n_trunc: u32,
        n_compact: u32,
        n_overflow: u32,
    ) {
        let model = self.model.read().unwrap().model_name.clone();
        crate::usage::record_turn(
            session_id,
            &model,
            turns,
            acc.prompt,
            acc.completion,
            acc.cached.unwrap_or(0),
            start.elapsed().as_millis() as i64,
            n_trunc,
            n_compact,
            n_overflow,
        );
    }

    /// 消息排布：静态 msg[0] → 历史（摘要+只追加）→ 当轮 user（易变挂尾部）
    /// tx 非空时上下文压缩的 COMPRESS 进度帧透传到流（输入框压缩状态的数据源）
    /// current_id 为空表示重生成：不追加当轮 user 消息（历史尾已是失败轮的用户消息，直接续跑）
    async fn initialize_messages(
        &self,
        session_id: &str,
        input: &str,
        attachments: &[Attachment],
        reply_language: Option<&str>,
        read_only: bool,
        current_id: Option<&str>,
        progress: Option<&mpsc::UnboundedSender<StreamFrame>>,
    ) -> Vec<ChatMessage> {
        let mut out = vec![ChatMessage::system(self.build_system_prompt(read_only))];

        // 阶段 3:历史回喂形态开关——原生消息对(默认)/旧旁白(AB 对照);同一会话全程只用一种
        let native_history = self.history_native.load(Ordering::SeqCst);
        for msg in self.context.get_context_messages(session_id, progress).await {
            // 当前消息已落盘，下面会单独附带附件和本轮提示。保留内容相同的历史消息。
            if current_id == Some(msg.id.as_str()) {
                continue;
            }
            if msg.is_user() {
                out.push(ChatMessage::user(msg.content));
            } else if native_history {
                out.extend(render_native_from_steps(&msg.content, &msg.parse_steps()));
            } else {
                out.push(ChatMessage::assistant(render_assistant_history(&msg)));
            }
        }

        if current_id.is_none() {
            return out;
        }

        let volatile_hint = build_volatile_hint(reply_language);
        let has_docs = attachments.iter().any(|a| a.kind == AttachmentKind::Document);
        let has_images = attachments.iter().any(|a| a.kind == AttachmentKind::Image);
        if !attachments.is_empty() {
            let doc_block = if has_docs { build_document_block(attachments) } else { String::new() };
            if has_images {
                let mut parts: Vec<ContentPart> = Vec::new();
                if !input.is_empty() {
                    parts.push(ContentPart::text(input));
                }
                for a in attachments.iter().filter(|a| a.kind == AttachmentKind::Image) {
                    if let Some(url) = &a.data_url {
                        parts.push(ContentPart::image_url(url.clone()));
                    }
                }
                if !doc_block.is_empty() {
                    parts.push(ContentPart::text(doc_block));
                }
                parts.push(ContentPart::text(volatile_hint));
                out.push(ChatMessage::user_with_parts(input, parts));
            } else {
                out.push(ChatMessage::user(format!("{}{}{}", input, doc_block, volatile_hint)));
            }
        } else {
            out.push(ChatMessage::user(if input.is_empty() { volatile_hint } else { format!("{}{}", input, volatile_hint) }));
        }
        out
    }

    /// 系统提示词 = 基准（recomposed）+ "\n\n" + ReAct 指引 +（可选）只读声明；字节级不变以命中前缀缓存
    fn build_system_prompt(&self, read_only: bool) -> String {
        let base = self.system_prompt.read().unwrap().clone();
        let mut p = String::new();
        p.push_str(&base);
        p.push_str("\n\n");
        p.push_str(REACT_PROMPT_NO_SKILLS);
        if read_only {
            p.push_str("\n\n## 只读问答模式\n\n当前处于只读问答模式：仅检索与回答，不修改任何文件、不执行命令。如任务需要改动，给出具体建议改法，并提示用户切换回智能体模式执行。\n");
        }
        p
    }

    fn finish_answer(
        &self,
        tx: &mpsc::UnboundedSender<StreamFrame>,
        session_id: &str,
        answer: &str,
        reasoning: &str,
        all_steps: &[AgentStep],
        acc: &UsageAccumulator,
        start: std::time::Instant,
        fs_before: &std::collections::BTreeMap<String, u128>,
        _root: &Path,
    ) {
        let usage = acc.to_usage();
        if usage.prompt_tokens > 0 {
            let rate = usage
                .cached_tokens
                .map(|c| format!("，缓存命中率 = {:.1}%", c as f64 * 100.0 / usage.prompt_tokens as f64))
                .unwrap_or_default();
            log_info(&format!(
                "[ReActAgent] 本轮用量 prompt={} completion={} total={}{}",
                usage.prompt_tokens, usage.completion_tokens, usage.total_tokens, rate
            ));
        }
        let duration = start.elapsed().as_millis() as i64;
        let sources = sources_from_steps(all_steps);
        let reasoning_opt = if reasoning.is_empty() { None } else { Some(reasoning.to_string()) };
        // 回合后快照 → 差集 = 本回合真实产出（含脚本生成的文件）
        let fs_after = crate::service::fsdiff::snapshot_workspace(session_id);
        let fs_changes = crate::service::fsdiff::diff_changes(fs_before, &fs_after);
        let message_id = self.memory.add_assistant_message(session_id, answer, all_steps.to_vec(), reasoning_opt.clone(), Some(usage.clone()), duration, fs_changes.clone());
        let _ = crate::service::undo::finalize_active(session_id, &message_id);
        crate::service::undo::deactivate(&_root);
        let _ = tx.send(StreamFrame::Frame(AgentResponse {
            response_type: "answer".into(),
            answer: Some(answer.to_string()),
            reasoning_content: reasoning_opt,
            steps: Vec::new(),
            duration_ms: Some(duration),
            usage: Some(usage),
            sources: if sources.is_empty() { None } else { Some(sources) },
            success: Some(true),
            error_message: None,
            fs_changes,
            interaction: None,
            message_id: Some(message_id),
        }));
    }

    /// 停止收尾：落盘部分产出（部分回答 + 已执行步骤 + 停止标记 + 回合 fs diff），发 stopped 终帧。
    /// 有实质产出（部分回答或步骤）才写记忆，避免空壳助手消息；历史保持 user→assistant 配对。
    fn finish_stopped(
        &self,
        tx: &mpsc::UnboundedSender<StreamFrame>,
        session_id: &str,
        answer: &str,
        all_steps: &[AgentStep],
        start: std::time::Instant,
        fs_before: &std::collections::BTreeMap<String, u128>,
        root: &Path,
    ) {
        let duration = start.elapsed().as_millis() as i64;
        let fs_after = crate::service::fsdiff::snapshot_workspace(session_id);
        let fs_changes = crate::service::fsdiff::diff_changes(fs_before, &fs_after);
        let stopped_step = AgentStep::stopped();
        let mut message_id = None;
        if !answer.is_empty() || !all_steps.is_empty() {
            let mut steps = all_steps.to_vec();
            steps.push(stopped_step.clone());
            let id = self.memory.add_assistant_message(session_id, answer, steps, None, None, duration, fs_changes.clone());
            let _ = crate::service::undo::finalize_active(session_id, &id);
            message_id = Some(id);
        }
        crate::service::undo::deactivate(root);
        let _ = tx.send(StreamFrame::Frame(AgentResponse {
            response_type: "stopped".into(),
            answer: Some(answer.to_string()),
            steps: vec![stopped_step],
            duration_ms: Some(duration),
            success: Some(false),
            fs_changes,
            message_id,
            ..Default::default()
        }));
    }
}

/// 工具执行 panic 隔离（对齐 Java：内置工具内部 catch 返回错误文本；此处兜 panic 不杀流）
async fn execute_tool_safe(
    tool: &Arc<dyn crate::tools::FunctionTool>,
    args: &Map<String, Value>,
) -> String {
    let t = tool.clone();
    let args = args.clone();
    let res = tokio::task::spawn(async move { t.execute(&args).await }).await;
    match res {
        Ok(s) => s,
        Err(join_err) => format!("工具执行失败: {}", join_err),
    }
}

#[derive(Default)]
struct UsageAccumulator {
    prompt: i64,
    completion: i64,
    total: i64,
    cached: Option<i64>,
}

impl UsageAccumulator {
    fn add(&mut self, u: Option<&ChatUsage>) {
        if let Some(u) = u {
            self.prompt += u.prompt_tokens;
            self.completion += u.completion_tokens;
            self.total += u.total_tokens;
            if let Some(c) = u.cached_tokens {
                self.cached = Some(self.cached.unwrap_or(0) + c);
            }
        }
    }
    fn to_usage(&self) -> ChatUsage {
        ChatUsage {
            prompt_tokens: self.prompt,
            completion_tokens: self.completion,
            total_tokens: self.total,
            cached_tokens: self.cached,
        }
    }
}

/// 记忆占位文本（base64 与正文不入记忆）
fn build_memory_text(input: &str, attachments: &[Attachment]) -> String {
    let mut text = input.to_string();
    for a in attachments {
        let label = match a.kind {
            AttachmentKind::Image => format!("[图片: {}]", a.name),
            AttachmentKind::Document => format!("[附件: {}]", a.name),
        };
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&label);
    }
    text
}

/// 本地语言检测（CJK vs 拉丁计数，零 LLM 成本；对齐 detectLanguage）
pub fn detect_language(text: &str) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    let mut cjk = 0usize;
    let mut latin = 0usize;
    for c in text.chars() {
        if is_han(c) {
            cjk += 1;
        } else if c.is_ascii_alphabetic() {
            latin += 1;
        }
    }
    if cjk == 0 && latin == 0 {
        return None;
    }
    Some(if cjk >= latin { "请全程使用中文思考和回答".into() } else { "Think and respond in English throughout".into() })
}

fn is_han(c: char) -> bool {
    let ranges = [
        (0x4E00, 0x9FFF),
        (0x3400, 0x4DBF),
        (0x20000, 0x2A6DF),
        (0x2A700, 0x2B73F),
        (0x2B740, 0x2B81F),
        (0xF900, 0xFAFF),
    ];
    let v = c as u32;
    ranges.iter().any(|&(a, b)| v >= a && v <= b)
}

/// 易变小字挂当轮尾部（时间 + 语言指令）
fn build_volatile_hint(reply_language: Option<&str>) -> String {
    use chrono::{Datelike, Local};
    let now = Local::now();
    let formatted = now.format("%Y-%m-%d %H:%M");
    let dow = match now.weekday() {
        chrono::Weekday::Mon => "星期一",
        chrono::Weekday::Tue => "星期二",
        chrono::Weekday::Wed => "星期三",
        chrono::Weekday::Thu => "星期四",
        chrono::Weekday::Fri => "星期五",
        chrono::Weekday::Sat => "星期六",
        chrono::Weekday::Sun => "星期日",
    };
    let mut hint = format!("\n\n（系统提示：当前时间 {} {}", formatted, dow);
    if let Some(lang) = reply_language {
        hint.push('；');
        hint.push_str(lang);
    }
    hint.push('）');
    hint
}

/// 附件文档边界块（≤50000 字符截断）
fn build_document_block(attachments: &[Attachment]) -> String {
    let mut block = String::new();
    for a in attachments.iter().filter(|a| a.kind == AttachmentKind::Document) {
        let label = if a.name.is_empty() { "未命名".to_string() } else { a.name.clone() };
        let mut content = a.parsed_content.clone().unwrap_or_default();
        if content.chars().count() > MAX_ATTACHMENT_CONTENT_LENGTH {
            content = format!("{}\n[附件内容过长，已截断]", crate::util::truncate_plain(&content, MAX_ATTACHMENT_CONTENT_LENGTH));
        }
        block.push_str(&format!("\n\n--- 附件: {} ---\n{}\n--- 附件结束 ---", label, content));
    }
    block
}

/// 阶段 3:历史步骤 → 原生工具消息对（assistant(tool_calls) + tool,id 优先用存档的
/// 厂商原始 id,旧步骤回退序号合成——每轮字节稳定,前缀缓存逐轮累积）。
/// 思考块有意不回喂（v1 偏差,与当轮现状一致;zhipu 兼容性探针后定）。
pub fn render_native_from_steps(final_answer: &str, steps: &[AgentStep]) -> Vec<ChatMessage> {
    let mut out: Vec<ChatMessage> = Vec::new();
    let mut pending: Vec<ToolCallPayload> = Vec::new();
    let mut group_ids: Vec<String> = Vec::new();
    let mut group_idx = 0usize;
    let mut thought = String::new();
    let mut seq = 0usize;

    fn flush_thought(out: &mut Vec<ChatMessage>, thought: &mut String) {
        if !thought.is_empty() {
            out.push(ChatMessage::assistant(std::mem::take(thought)));
        }
    }

    for step in steps {
        match step.step_type {
            StepType::Thought | StepType::Reasoning => {
                if let Some(c) = &step.content {
                    thought.push_str(c);
                    thought.push('\n');
                }
            }
            StepType::Action => {
                // 思考不在此处刷出:挂到本批 assistant(tool_calls) 的 content 上(首次观察时发射)
                seq += 1;
                let id = step
                    .tool_call_id
                    .clone()
                    .unwrap_or_else(|| format!("call_{}", seq));
                let args = serde_json::to_string(&step.tool_args.clone().unwrap_or_default()).unwrap_or_default();
                pending.push(ToolCallPayload { id: Some(id), index: None, name: step.tool_name.clone(), arguments: args });
            }
            StepType::Observation => {
                let content = step.content.clone().unwrap_or_default();
                if group_idx >= group_ids.len() && !pending.is_empty() {
                    let mut am = ChatMessage::assistant_with_tool_calls(std::mem::take(&mut pending));
                    if !thought.is_empty() {
                        am.content = std::mem::take(&mut thought);
                    }
                    group_ids = am.tool_calls.iter().map(|t| t.id.clone().unwrap_or_default()).collect();
                    group_idx = 0;
                    out.push(am);
                }
                if group_idx < group_ids.len() {
                    let id = group_ids[group_idx].clone();
                    group_idx += 1;
                    out.push(ChatMessage::tool(id, content));
                } else {
                    // 管线不产生(观察必跟动作);兜底落为助手文本,不造协议孤儿
                    flush_thought(&mut out, &mut thought);
                    out.push(ChatMessage::assistant(format!("[观察] {}", content)));
                }
            }
            StepType::Error => {
                thought.push_str("\n[错误] ");
                if let Some(c) = &step.content {
                    thought.push_str(c);
                }
            }
            _ => {} // Compress/Stopped/Approval 不回喂
        }
    }
    // 收尾:未配对的 pending 动作补占位观察(保协议配对),零散思考落为文本
    if !pending.is_empty() {
        let ids: Vec<String> = pending.iter().map(|t| t.id.clone().unwrap_or_default()).collect();
        let mut am = ChatMessage::assistant_with_tool_calls(pending);
        if !thought.is_empty() {
            am.content = std::mem::take(&mut thought);
        }
        out.push(am);
        for id in ids {
            out.push(ChatMessage::tool(id, "[无结果记录]".to_string()));
        }
    }
    flush_thought(&mut out, &mut thought);
    if !final_answer.is_empty() {
        out.push(ChatMessage::assistant(final_answer.to_string()));
    }
    out
}

/// 原生对回喂入口(阶段 3)
pub fn render_assistant_history_native(msg: &crate::memory::MemoryMessage) -> Vec<ChatMessage> {
    render_native_from_steps(&msg.content, &msg.parse_steps())
}

/// 历史助手渲染：最终回答 + [思考]/[行动]/[观察]（观察走展平）
pub fn render_assistant_history(msg: &crate::memory::MemoryMessage) -> String {
    let mut sb = String::new();
    sb.push_str(&msg.content);
    for step in msg.parse_steps() {
        let prefix = match step.step_type {
            StepType::Thought => Some("[思考] "),
            StepType::Action => Some("[行动] "),
            StepType::Observation => Some("[观察] "),
            _ => None,
        };
        if let Some(prefix) = prefix {
            let content = step.content.unwrap_or_default();
            let rendered = if step.step_type == StepType::Observation {
                flatten_ragflow_json(&content)
            } else {
                content
            };
            sb.push('\n');
            sb.push_str(prefix);
            sb.push_str(&rendered);
        }
    }
    sb
}

/// ragflow 结构化 JSON 展平（非该格式原样返回；逐字对齐）
pub fn flatten_ragflow_json(content: &str) -> String {
    if content.is_empty() {
        return content.to_string();
    }
    let Ok(v) = serde_json::from_str::<Value>(content) else { return content.to_string() };
    if v["source"].as_str() != Some("ragflow") {
        return content.to_string();
    }
    let Some(items) = v["items"].as_array() else { return content.to_string() };
    if items.is_empty() {
        return content.to_string();
    }
    let mut sb = format!("检索到 {} 条相关内容：\n\n", items.len());
    for item in items {
        if let Some(title) = item["title"].as_str() {
            if !title.is_empty() {
                sb.push_str(&format!("【{}】\n", title));
            }
        }
        sb.push_str(item["content"].as_str().unwrap_or_default());
        sb.push_str("\n\n");
    }
    sb.trim().to_string()
}

/// 模型输出参数解析（失败 = None → 纠错观察；对齐 parseToolArguments）
fn parse_tool_arguments(arguments: &str) -> Option<Map<String, Value>> {
    if arguments.trim().is_empty() {
        // Java fastjson parseObject("") 返回 null → 触发纠错分支
        return None;
    }
    serde_json::from_str::<Map<String, Value>>(arguments).ok()
}

/// 从 OBSERVATION 步骤提取知识来源（对齐 KnowledgeSourceUtil.fromSteps，章节解析取简化子集）
pub fn sources_from_steps(steps: &[AgentStep]) -> Vec<KnowledgeSource> {
    const MAX_SOURCES: usize = 8;
    let mut sources: Vec<(String, KnowledgeSource)> = Vec::new();
    for step in steps {
        if step.step_type != StepType::Observation {
            continue;
        }
        let Some(content) = &step.content else { continue };
        if content.trim().is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(content) else { continue };
        let source_type = v["source"].as_str().unwrap_or_default().to_lowercase();
        if !matches!(source_type.as_str(), "ragflow" | "knowbase" | "ragflow-api" | "ragflow-es") {
            continue;
        }
        let default_source = v["knowledgeBase"]
            .as_str()
            .map(|s| s.to_string())
            .unwrap_or_else(|| if source_type == "knowbase" { "Knowledge Base".into() } else { "RAGFlow".into() });
        let Some(items) = v["items"].as_array() else { continue };
        for item in items {
            let file_name = ["fileName", "documentName", "title"]
                .iter()
                .find_map(|k| item[*k].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()))
                .unwrap_or_default();
            let excerpt = ["content", "content_slice"]
                .iter()
                .find_map(|k| item[*k].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()))
                .unwrap_or_default();
            let chapter = item["chapter"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| heading_from_content(&excerpt).unwrap_or_default());
            let source_name = item["knowledgeBase"].as_str().unwrap_or(&default_source).to_string();
            let score = item["score"].as_f64().unwrap_or(0.0);
            let key = format!("{} {} {}", source_name, file_name, chapter);
            if let Some((_, existing)) = sources.iter_mut().find(|(k, _)| *k == key) {
                existing.score = existing.score.max(score);
                if existing.excerpt.trim().is_empty() && !excerpt.is_empty() {
                    existing.excerpt = excerpt;
                }
            } else {
                sources.push((
                    key,
                    KnowledgeSource { source: source_name, file_name, chapter, excerpt, score },
                ));
            }
        }
    }
    sources.sort_by(|a, b| b.1.score.partial_cmp(&a.1.score).unwrap_or(std::cmp::Ordering::Equal));
    sources.into_iter().take(MAX_SOURCES).map(|(_, v)| v).collect()
}

fn heading_from_content(content: &str) -> Option<String> {
    let re_md = regex::Regex::new(r"^\s*#{1,6}\s+(.+)$").ok()?;
    let re_num = regex::Regex::new(r"^(?:第.{1,24}[章節节條条款]|(?:\d+(?:\.\d+){0,4}|[一二三四五六七八九十百]+)[、.．]\s*).+").ok()?;
    for line in content.lines().take(12) {
        let normalized = line.trim();
        if normalized.is_empty() {
            continue;
        }
        if let Some(c) = re_md.captures(normalized) {
            return Some(clean_heading(&c[1]));
        }
        if re_num.is_match(normalized) {
            return Some(clean_heading(normalized));
        }
    }
    None
}

fn clean_heading(v: &str) -> String {
    let re = regex::Regex::new(r"^\s*#{1,6}\s*").unwrap();
    re.replace(v, "").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn log_info(msg: &str) {
    // 服务期日志经 tracing 输出；此处用 eprintln 兜底（M0 阶段无 tracing 初始化也可观察）
    eprintln!("[INFO] {}", msg);
}

#[cfg(test)]
mod native_history_tests {
    use super::*;
    use crate::model::Role;

    #[tokio::test]
    async fn current_input_once_preserves_identical_history_and_retry() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let memory = Arc::new(crate::memory::JsonMemory::new(&dir));
        let agent = Agent::new(
            Arc::new(RwLock::new(ChatCompletions::new("", "test", "openai", "", ""))),
            memory.clone(), Arc::new(ToolRegistry::new()), Arc::new(AgentEventBus::new()),
        );
        memory.add_user_message("s", "same-marker", vec![]);
        let id = memory.add_user_message("s", "same-marker", vec![]);
        for current in [Some(id.as_str()), None] {
            let messages = agent.initialize_messages("s", "same-marker", &[], None, false, current, None).await;
            assert_eq!(messages.iter().filter(|m| m.content.contains("same-marker")).count(), 2);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn action(id: Option<&str>, name: &str) -> AgentStep {
        let args: Map<String, Value> = serde_json::from_str(r#"{"path":"config.toml"}"#).unwrap();
        AgentStep {
            content: Some(format!("调用工具: {}", name)),
            step_type: StepType::Action,
            timestamp: 0,
            tool_name: Some(name.into()),
            tool_args: Some(args),
            tool_call_id: id.map(|s| s.to_string()),
        }
    }
    fn obs(t: &str) -> AgentStep {
        AgentStep { content: Some(t.into()), step_type: StepType::Observation, timestamp: 0, tool_name: None, tool_args: None, tool_call_id: None }
    }
    fn thought(t: &str) -> AgentStep {
        AgentStep { content: Some(t.into()), step_type: StepType::Thought, timestamp: 0, tool_name: None, tool_args: None, tool_call_id: None }
    }

    #[test]
    fn pairing_order_and_ids() {
        let steps = vec![action(Some("call_a"), "read"), action(Some("call_b"), "grep"), obs("o1"), obs("o2")];
        let out = render_native_from_steps("done", &steps);
        assert_eq!(out.len(), 4);
        assert_eq!(out[0].role, Role::Assistant);
        assert_eq!(out[0].tool_calls.len(), 2);
        assert_eq!(out[0].tool_calls[0].id.as_deref(), Some("call_a"));
        assert_eq!(out[0].tool_calls[1].id.as_deref(), Some("call_b"));
        assert_eq!(out[1].role, Role::Tool);
        assert_eq!(out[1].tool_call_id.as_deref(), Some("call_a"));
        assert_eq!(out[1].content, "o1");
        assert_eq!(out[2].tool_call_id.as_deref(), Some("call_b"));
        assert_eq!(out[2].content, "o2");
        assert_eq!(out[3].role, Role::Assistant);
        assert_eq!(out[3].content, "done", "最终回答殿后");
    }

    #[test]
    fn synthesized_ids_when_missing() {
        let steps = vec![action(None, "read"), obs("o")];
        let out = render_native_from_steps("done", &steps);
        assert_eq!(out[0].tool_calls[0].id.as_deref(), Some("call_1"));
        assert_eq!(out[1].tool_call_id.as_deref(), Some("call_1"));
    }

    #[test]
    fn stored_id_preferred_over_synthesized() {
        let steps = vec![action(Some("call_xyz"), "read"), obs("o")];
        let out = render_native_from_steps("", &steps);
        assert_eq!(out[0].tool_calls[0].id.as_deref(), Some("call_xyz"));
    }

    #[test]
    fn thought_attaches_to_call_assistant() {
        let steps = vec![thought("先读文件"), action(Some("c"), "read"), obs("data")];
        let out = render_native_from_steps("", &steps);
        assert!(out[0].content.contains("先读文件"));
        assert_eq!(out[0].tool_calls.len(), 1);
        assert_eq!(out[1].role, Role::Tool);
    }

    #[test]
    fn thought_only_becomes_assistant_text() {
        let steps = vec![thought("只是想一下")];
        let out = render_native_from_steps("", &steps);
        assert_eq!(out.len(), 1);
        assert!(out[0].tool_calls.is_empty());
        assert!(out[0].content.contains("只是想一下"));
    }

    #[test]
    fn final_answer_goes_last() {
        let steps = vec![action(Some("c"), "read"), obs("data")];
        let out = render_native_from_steps("最终回答", &steps);
        assert_eq!(out.last().unwrap().content, "最终回答");
    }
}
