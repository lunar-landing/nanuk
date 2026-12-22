//! 需要我模块（plugin-spec-v0）：id=needsme。契约：Q1 需要核心会话事件台账（permission 服务，
//! 核心产生、模块只读）；Q2 提供导航项/整栏视图/聚合接口；Q3 收拾——接口随 Router 回收，
//! 台账本身留在核心（事件属于 harness，不随模块走）。

use axum::response::Response;
use axum::routing::get;
use axum::Router;
use serde_json::json;

use crate::server::api::ok_json;

/// Q2 · 后台接口：沿用既有线上一致路径（挂在 chat 事件通道下，读侧聚合）
pub fn routes() -> Router {
    Router::new().route("/api/chat/needs-me", get(needs_me_list))
}

/// 「需要我」聚合：全部会话的挂起/已完成交互事件（挂起表实时权威，台账做完成史 + 自愈）
pub async fn needs_me_list() -> Response {
    let live = crate::service::permission::list_pending();
    let mut recs = crate::service::permission::ledger();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    // 自愈：台账 pending 但已不在存活挂起表（应用重启/轮次收尾漏记）→ 改判 completed
    let mut changed = false;
    for r in recs.iter_mut() {
        if r.status == "pending"
            && !live
                .iter()
                .any(|(s, rid, _, _, _)| *s == r.session_id && *rid == r.id)
        {
            r.status = "completed".into();
            r.answer = "（自动结清：应用重启或轮次收尾）".into();
            r.resolved_at = now;
            changed = true;
        }
    }
    // 存活挂起缺台账（防御）→ 补 pending 记录
    for (sid, rid, kind, tool, detail) in &live {
        if !recs.iter().any(|r| r.id == *rid && r.session_id == *sid) {
            recs.push(crate::service::permission::InteractionRecord {
                id: rid.clone(),
                session_id: sid.clone(),
                kind: kind.clone(),
                tool: tool.clone(),
                detail: detail.clone(),
                answer: String::new(),
                status: "pending".into(),
                created_at: now,
                resolved_at: 0,
            });
            changed = true;
        }
    }
    if changed {
        crate::service::permission::save_ledger_pub(&recs);
    }
    // 时间倒序 + 存活挂起强制 pending 态
    let items: Vec<serde_json::Value> = recs
        .iter()
        .rev()
        .map(|r| {
            let live_now =
                live.iter().any(|(s, rid, _, _, _)| *s == r.session_id && *rid == r.id);
            json!({
                "id": r.id,
                "sessionId": r.session_id,
                "kind": r.kind,
                "tool": r.tool,
                "detail": r.detail,
                "answer": r.answer,
                "status": if live_now { "pending" } else { r.status.as_str() },
                "createdAt": r.created_at,
                "resolvedAt": r.resolved_at,
            })
        })
        .collect();
    ok_json(json!({ "success": true, "items": items }))
}
