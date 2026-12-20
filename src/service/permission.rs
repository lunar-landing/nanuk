//! 交互挂起（审批卡 / 反问卡共用基建）：
//! 文件写/删除/命令等敏感操作在「每次询问」档触发审批卡，循环挂起等待前端应答
//! （POST /api/chat/interact），应答值回注循环恢复执行。
//! 挂起等待对 SSE 断开免疫（通道关闭 ≠ 取消），仅用户停止 / 600s 超时按拒绝结清。

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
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
    // 需要我台账：登记即落 pending（先落账再 move——PendingInteraction 含不可 Clone 的 sender）
    log_register(session_id, request_id, &req);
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
    let sent = match got {
        Some(pending) => pending.sender.send(answer.clone()).is_ok(),
        None => false,
    };
    // 需要我台账：应答落 completed（停止/超时臂由 remove 兜底改判）
    log_resolve(session_id, request_id, &answer);
    sent
}

/// 清除挂起残留（停止/超时臂收尾时调用；条目已被 resolve 移除则为静默 no-op）
pub fn remove(session_id: &str, request_id: &str, note: &str) {
    if let Some(m) = pending_map().lock().unwrap().get_mut(session_id) {
        m.remove(request_id);
    }
    // 需要我台账兜底：停止/超时臂未走 resolve，改判 completed 并记录结清口径
    mark_auto_closed(session_id, request_id, note);
}

// ===== 需要我台账（interaction ledger）=====
// 「需要我」视图数据源：register 落 pending、resolve/收尾落 completed；独立 json 落盘防丢

/// 台账上限（超出裁最旧）
const LEDGER_MAX: usize = 200;

/// 台账记录（camelCase 对齐前端消费字段）
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct InteractionRecord {
    pub id: String,
    #[serde(rename = "sessionId")]
    pub session_id: String,
    pub kind: String,   // ask | file | bash
    pub tool: String,   // ask_user | write | bash ...
    pub detail: String, // 反问正文 / 操作摘要
    #[serde(default)]
    pub answer: String,
    pub status: String, // pending | completed
    #[serde(rename = "createdAt")]
    pub created_at: i64,
    #[serde(rename = "resolvedAt", default)]
    pub resolved_at: i64,
}

fn ledger_path() -> PathBuf {
    crate::config::global_config_dir().join("interactions.json")
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn load_ledger() -> Vec<InteractionRecord> {
    fs::read_to_string(ledger_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_ledger(list: &[InteractionRecord]) {
    let mut trimmed: Vec<InteractionRecord> = list.to_vec();
    if trimmed.len() > LEDGER_MAX {
        trimmed = trimmed.split_off(trimmed.len() - LEDGER_MAX);
    }
    let path = ledger_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(s) = serde_json::to_string(&trimmed) {
        let _ = fs::write(path, s);
    }
}

/// 台账登记（register 钩子）：status = pending
fn log_register(session_id: &str, request_id: &str, req: &PendingInteraction) {
    let mut list = load_ledger();
    list.push(InteractionRecord {
        id: request_id.to_string(),
        session_id: session_id.to_string(),
        kind: req.kind.clone(),
        tool: req.tool.clone(),
        detail: req.detail.clone(),
        answer: String::new(),
        status: "pending".into(),
        created_at: now_millis(),
        resolved_at: 0,
    });
    save_ledger(&list);
}

/// 台账应答（resolve 钩子）：status = completed + 用户答复
fn log_resolve(session_id: &str, request_id: &str, answer: &str) {
    let mut list = load_ledger();
    if let Some(rec) = list
        .iter_mut()
        .rev()
        .find(|r| r.id == request_id && r.session_id == session_id && r.status == "pending")
    {
        rec.answer = answer.to_string();
        rec.status = "completed".into();
        rec.resolved_at = now_millis();
        save_ledger(&list);
    }
}

/// 台账兜底改判（停止/超时/重启臂）：仅仍为 pending 的记录生效
fn mark_auto_closed(session_id: &str, request_id: &str, note: &str) {
    let mut list = load_ledger();
    if let Some(rec) = list
        .iter_mut()
        .rev()
        .find(|r| r.id == request_id && r.session_id == session_id && r.status == "pending")
    {
        rec.answer = note.to_string();
        rec.status = "completed".into();
        rec.resolved_at = now_millis();
        save_ledger(&list);
    }
}

/// 枚举全部存活挂起（needs-me 聚合数据源）：(sid, rid, kind, tool, detail)
pub fn list_pending() -> Vec<(String, String, String, String, String)> {
    pending_map()
        .lock()
        .unwrap()
        .iter()
        .flat_map(|(sid, m)| {
            m.iter().map(move |(rid, p)| {
                (sid.clone(), rid.clone(), p.kind.clone(), p.tool.clone(), p.detail.clone())
            })
        })
        .collect()
}

/// 台账只读（needs-me 聚合的数据基底）
pub fn ledger() -> Vec<InteractionRecord> {
    load_ledger()
}

/// 台账写回（needs-me 聚合的自愈修复入口）
pub fn save_ledger_pub(list: &[InteractionRecord]) {
    save_ledger(list);
}
