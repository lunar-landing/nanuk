//! 交互挂起（审批卡 / 反问卡共用基建）：
//! 文件写/删除/命令等敏感操作在「每次询问」档触发审批卡，循环挂起等待前端应答
//! （POST /api/chat/interact），应答值回注循环恢复执行。
//! 挂起等待对 SSE 断开免疫（通道关闭 ≠ 取消），仅用户停止 / 600s 超时按拒绝结清。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use tokio::sync::oneshot;

/// 待应答交互（循环挂起的恢复句柄）
pub struct PendingInteraction {
    pub kind: String, // file | bash | ask
    pub tool: String,
    pub path: String,
    pub detail: String,
    pub sender: oneshot::Sender<String>,
}

static PENDING: OnceLock<Mutex<PendingMap>> = OnceLock::new();
type PendingMap = HashMap<String, HashMap<String, PendingInteraction>>;

fn pending_map() -> &'static Mutex<PendingMap> {
    PENDING.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 注册挂起交互（应答值 = allow / allow_full / deny / ask:<自定义答复>）。
/// 通道归属调用方：req.sender 的配对 receiver 由 agent 循环挂起 select 等待，
/// 应答经 resolve → sender.send → 恢复循环。（此前内部自建 channel 致两侧配错对、挂起瞬间自判拒）
pub fn register(session_id: &str, request_id: &str, req: PendingInteraction) {
    eprintln!("[sandbox] register sid={} rid={}", session_id, request_id);
    pending_map()
        .lock()
        .unwrap()
        .entry(session_id.to_string())
        .or_default()
        .insert(request_id.to_string(), req);
}

/// 应答指定交互（返回 false = 未找到对应挂起，如挂起方已随轮次结束）
pub fn resolve(session_id: &str, request_id: &str, answer: String) -> bool {
    eprintln!("[sandbox] resolve sid={} rid={} answer={}", session_id, request_id, answer);
    let got = pending_map()
        .lock()
        .unwrap()
        .get_mut(session_id)
        .and_then(|m| m.remove(request_id));
    match got {
        Some(pending) => pending.sender.send(answer).is_ok(),
        None => false,
    }
}

/// 清除挂起残留（停止/超时臂收尾时调用；条目已被 resolve 移除则为静默 no-op）
pub fn remove(session_id: &str, request_id: &str) {
    if let Some(m) = pending_map().lock().unwrap().get_mut(session_id) {
        m.remove(request_id);
    }
}
