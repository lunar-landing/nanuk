//! 服务层聚合：mod 声明 + 全局单例注册表（对齐 ChatService 单例 + 全局流互斥）。

pub mod attachment;
pub mod chat;
pub mod data_store;
pub mod ext_plugins;
pub mod fsdiff;
pub mod longterm;
pub mod material;
pub mod permission;
pub mod product_tools;
pub mod schedule;
pub mod skill_market;
pub mod skills;
pub mod undo;

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::OnceLock;
use tokio::sync::watch;

/// 活跃流注册表（按会话粒度互斥）：同会话串行、跨会话并行。
/// 全局 any 查询（is_streaming）保留给工作区切换等「任何流都不该撞」的操作。
pub static ACTIVE_STREAMS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

/// 每会话取消令牌：begin_stream 发放新令牌（随流接收端交给生成循环），cancel_stream 触发，end_stream 回收。
/// 与 ACTIVE_STREAMS 分表存放：取消只动令牌，互斥只动会话集，互不持锁。
static CANCEL_TOKENS: OnceLock<Mutex<HashMap<String, watch::Sender<bool>>>> = OnceLock::new();

fn streams() -> std::sync::MutexGuard<'static, HashSet<String>> {
    ACTIVE_STREAMS.get_or_init(|| Mutex::new(HashSet::new())).lock().unwrap()
}

fn tokens() -> std::sync::MutexGuard<'static, HashMap<String, watch::Sender<bool>>> {
    CANCEL_TOKENS.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap()
}

/// 任意会话在流式中（工作区切换等全局操作的守卫用）
pub fn is_streaming() -> bool {
    !streams().is_empty()
}

/// 指定会话是否在流式中（流入口的互斥用：同会话拒绝，跨会话放行）
pub fn is_session_streaming(session_id: &str) -> bool {
    streams().contains(session_id)
}

/// 当前流式中的会话 id 快照（宠物窗 busy 气泡用；通常 0~2 个）
pub fn streaming_ids() -> Vec<String> {
    streams().iter().cloned().collect()
}

/// 宠物气泡实时缓冲（每流式会话一份）：最新输入 + 思考尾部 + 回答尾部（按字符截尾防膨胀）
#[derive(Clone, Debug, Default)]
pub struct LiveBuf {
    pub user_input: String,
    pub reasoning_tail: String,
    pub answer_tail: String,
}

pub static LIVE_BUFS: OnceLock<Mutex<HashMap<String, LiveBuf>>> = OnceLock::new();

fn live() -> std::sync::MutexGuard<'static, HashMap<String, LiveBuf>> {
    LIVE_BUFS.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap()
}

/// 流开始：登记最新输入（截 120 字），并顺手清掉已结束流的残留缓冲
pub fn live_begin(sid: &str, user_input: &str) {
    let input: String = user_input.chars().take(120).collect();
    let mut map = live();
    map.retain(|k, _| streams().contains(k));
    let prev = map.get(sid).map(|b| b.user_input.clone()).unwrap_or_default();
    let input = if input.is_empty() { prev } else { input };
    map.insert(sid.to_string(), LiveBuf { user_input: input, ..Default::default() });
}

/// 流中：追加思考/回答 delta（各保尾部 320 字）
pub fn live_push(sid: &str, kind: &str, delta: &str) {
    if let Some(b) = live().get_mut(sid) {
        let tgt = if kind == "answer" { &mut b.answer_tail } else { &mut b.reasoning_tail };
        tgt.push_str(delta);
        let total = tgt.chars().count();
        if total > 320 {
            let skip = total - 320;
            *tgt = tgt.chars().skip(skip).collect();
        }
    }
}

pub fn live_snap(sid: &str) -> Option<LiveBuf> {
    live().get(sid).cloned()
}

/// 流结束：清缓冲
pub fn live_end(sid: &str) {
    live().remove(sid);
}

/// 流级致命错误：清缓冲
pub fn live_clear(sid: &str) {
    live().remove(sid);
}

/// 开流：登记互斥并发放取消令牌（返回接收端交给生成循环 select）。
/// 旧令牌若残留（异常收尾未回收）会被替换——旧循环的 changed() 将 Err，按取消处理（残尸自毁）。
pub fn begin_stream(session_id: &str) -> watch::Receiver<bool> {
    let (tx, rx) = watch::channel(false);
    eprintln!("[sandbox] begin_stream sid={}", session_id);
    streams().insert(session_id.to_string());
    tokens().insert(session_id.to_string(), tx);
    rx
}

/// 请求停止指定会话的生成：触发取消令牌。返回 false = 该会话当前没有可取消的流。
pub fn cancel_stream(session_id: &str) -> bool {
    eprintln!("[sandbox] cancel_stream sid={}", session_id);
    let tx = tokens().remove(session_id);
    match tx {
        Some(tx) => tx.send(true).is_ok(),
        None => false,
    }
}

pub fn end_stream(session_id: &str) {
    eprintln!("[sandbox] end_stream sid={}", session_id);
    tokens().remove(session_id);
    streams().remove(session_id);
}

/// 镜像语义：当前焦点工作区（活跃会话根优先，回落启动参数）。
/// 对齐 WebApplication.getCurrentWorkspace()；由 chat 服务在会话激活时写入。
static CURRENT_WORKSPACE: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

pub fn set_current_workspace(p: Option<std::path::PathBuf>) {
    *CURRENT_WORKSPACE.lock().unwrap() = p;
}

pub fn current_workspace() -> Option<std::path::PathBuf> {
    CURRENT_WORKSPACE.lock().unwrap().clone()
}
