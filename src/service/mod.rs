//! 服务层聚合：mod 声明 + 全局单例注册表（对齐 ChatService 单例 + 全局流互斥）。

pub mod attachment;
pub mod chat;
pub mod data_store;
pub mod longterm;
pub mod material;
pub mod product_tools;
pub mod schedule;
pub mod skill_market;
pub mod skills;

use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::OnceLock;

/// 活跃流注册表（按会话粒度互斥）：同会话串行、跨会话并行。
/// 全局 any 查询（is_streaming）保留给工作区切换等「任何流都不该撞」的操作。
pub static ACTIVE_STREAMS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

fn streams() -> std::sync::MutexGuard<'static, HashSet<String>> {
    ACTIVE_STREAMS.get_or_init(|| Mutex::new(HashSet::new())).lock().unwrap()
}

/// 任意会话在流式中（工作区切换等全局操作的守卫用）
pub fn is_streaming() -> bool {
    !streams().is_empty()
}

/// 指定会话是否在流式中（流入口的互斥用：同会话拒绝，跨会话放行）
pub fn is_session_streaming(session_id: &str) -> bool {
    streams().contains(session_id)
}

pub fn begin_stream(session_id: &str) {
    streams().insert(session_id.to_string());
}

pub fn end_stream(session_id: &str) {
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
