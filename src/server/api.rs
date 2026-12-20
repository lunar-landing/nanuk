//! 全部 REST/SSE 处理器（7 Controller 的 1:1 移植；DTO 字段名与 golden 对齐）。

use axum::extract::{Multipart, Path as AxPath, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Json};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;

use crate::config;
use crate::service::{self, chat, data_store};

// ───────────────────────── 通用 ─────────────────────────

fn ok_json(v: Value) -> Response {
    (StatusCode::OK, Json(v)).into_response()
}

fn err(status: StatusCode, message: &str, code: &str) -> Response {
    (status, Json(json!({"success": false, "message": message, "code": code}))).into_response()
}

fn bad(message: &str) -> Response {
    err(StatusCode::BAD_REQUEST, message, "BAD_REQUEST")
}

fn not_found(message: &str) -> Response {
    err(StatusCode::NOT_FOUND, message, "NOT_FOUND")
}

fn busy(message: &str) -> Response {
    err(StatusCode::CONFLICT, message, "BUSY")
}

/// 服务器内部错误统一形态
fn internal(e: anyhow::Error) -> Response {
    let msg = format!("{}", e);
    if msg == "BUSY" {
        return busy("已有任务在运行");
    }
    if msg == "LOCKED" {
        return busy("会话已有对话，锁定绑定");
    }
    if msg.contains("不存在") {
        return not_found(&msg);
    }
    (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"success": false, "message": msg}))).into_response()
}

/// 无实例时按启动镜像建实例（GET /api/chat/tools 等）
async fn require_default() -> anyhow::Result<std::sync::Arc<chat::ChatService>> {
    match chat::active().await {
        Some(s) => Ok(s),
        None => {
            let root = service::current_workspace()
                .or_else(config::latest_valid)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
            // 直接走 require 的实例缓存：伪造临时会话不合适，这里复用 create 逻辑
            // （ChatService.create 私有，这里通过临时 sid 的 require 语义等价物实现）
            let root2 = root.clone();
            chat::require_for_root(root2).await
        }
    }
}

// ───────────────────────── chat ─────────────────────────

#[derive(Deserialize)]
pub struct CreateSessionBody {
    #[serde(default)]
    pub title: Option<String>,
}

pub async fn create_session(Json(body): Json<CreateSessionBody>) -> Response {
    ok_json(serde_json::to_value(chat::ChatService::create_session(body.title.as_deref())).unwrap_or(json!({})))
}

pub async fn list_sessions() -> Response {
    // 默认视图隐藏两类：已归档会话；绑定到已归档项目的会话（随项目整体隐藏，恢复项目即回）
    let archived_ws: std::collections::HashSet<String> = config::archived_workspace_paths()
        .into_iter()
        .map(|p| if cfg!(windows) { p.to_lowercase() } else { p })
        .collect();
    let list: Vec<chat::SessionInfo> = chat::scan_sessions()
        .into_iter()
        .filter(|s| {
            if s.archived {
                return false;
            }
            match &s.workspace {
                Some(w) => !archived_ws.contains(&if cfg!(windows) { w.to_lowercase() } else { w.clone() }),
                None => true,
            }
        })
        .collect();
    ok_json(serde_json::to_value(list).unwrap_or(json!([])))
}

/// 归档/恢复会话（POST /archive | /unarchive）：只动标记，数据保留
pub async fn archive_session(AxPath(id): AxPath<String>) -> Response {
    match chat::archive_free(&id, true) {
        Ok(_) => ok_json(json!({"success": true})),
        Err(e) => internal(e),
    }
}

/// 批量归档未绑定会话（workspace 为 None 且未归档）：设置 → 归档页一键收纳散会话
pub async fn archive_unbound_sessions() -> Response {
    let mut archived = 0usize;
    for s in chat::scan_sessions() {
        if s.workspace.is_none() && !s.archived {
            if chat::archive_free(&s.id, true).is_ok() {
                archived += 1;
            }
        }
    }
    ok_json(json!({ "success": true, "archived": archived }))
}

pub async fn unarchive_session(AxPath(id): AxPath<String>) -> Response {
    match chat::archive_free(&id, false) {
        Ok(_) => ok_json(json!({"success": true})),
        Err(e) => internal(e),
    }
}

/// 归档总览（设置 → 归档页）：已归档项目（含随藏会话计数）+ 已归档会话
pub async fn archived_list() -> Response {
    let all = chat::scan_sessions();
    let norm = |p: &str| if cfg!(windows) { p.to_lowercase() } else { p.to_string() };
    let workspaces: Vec<Value> = config::archived_workspaces()
        .into_iter()
        .map(|r| {
            let name = std::path::Path::new(&r.path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| r.path.clone());
            let session_count = all
                .iter()
                .filter(|s| s.workspace.as_deref().map(|w| norm(w) == norm(&r.path)).unwrap_or(false))
                .count();
            json!({
                "path": r.path,
                "name": name,
                "exists": std::path::Path::new(&r.path).is_dir(),
                "lastOpened": r.last_opened,
                "archivedAt": r.archived_at,
                "sessionCount": session_count,
            })
        })
        .collect();
    let sessions: Vec<&chat::SessionInfo> = all.iter().filter(|s| s.archived).collect();
    ok_json(json!({
        "workspaces": workspaces,
        "sessions": serde_json::to_value(sessions).unwrap_or(json!([])),
    }))
}

#[derive(Deserialize)]
pub struct WorkspacePathBody {
    pub path: String,
}

/// 归档/恢复项目（只改 workspaces.json 标记；项目目录与绑定会话数据不动）
pub async fn archive_workspace(Json(body): Json<WorkspacePathBody>) -> Response {
    if body.path.trim().is_empty() {
        return bad("缺少项目路径");
    }
    match config::set_workspace_archived(&body.path, true) {
        Ok(_) => ok_json(json!({"success": true})),
        Err(e) => internal(e),
    }
}

pub async fn unarchive_workspace(Json(body): Json<WorkspacePathBody>) -> Response {
    if body.path.trim().is_empty() {
        return bad("缺少项目路径");
    }
    match config::set_workspace_archived(&body.path, false) {
        Ok(_) => ok_json(json!({"success": true})),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
pub struct PinBody {
    pub path: String,
    pub pinned: bool,
}

/// 置/清项目置顶（会话列表编码模式下该项目组浮顶）
pub async fn pin_workspace(Json(body): Json<PinBody>) -> Response {
    if body.path.trim().is_empty() {
        return bad("缺少项目路径");
    }
    match config::set_workspace_pinned(&body.path, body.pinned) {
        Ok(_) => ok_json(json!({"success": true})),
        Err(e) => internal(e),
    }
}

/// 已置顶项目清单（路径 + 置顶时刻；会话列表浮顶排序消费）
pub async fn pinned_workspaces() -> Response {
    let pins: Vec<Value> = config::pinned_workspaces()
        .into_iter()
        .map(|r| json!({ "path": r.path, "pinnedAt": r.pinned_at }))
        .collect();
    ok_json(Value::Array(pins))
}

pub async fn get_session(AxPath(id): AxPath<String>) -> Response {
    match chat::session_info(&id) {
        Ok(s) => ok_json(serde_json::to_value(s).unwrap_or(json!({}))),
        Err(e) => internal(e),
    }
}

pub async fn get_messages(AxPath(id): AxPath<String>) -> Response {
    match chat::read_messages(&id) {
        Ok(v) => ok_json(Value::Array(v)),
        Err(e) => internal(e),
    }
}

pub async fn delete_session(AxPath(id): AxPath<String>) -> Response {
    match chat::delete_free(&id) {
        Ok(_) => ok_json(json!({"success": true})),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
pub struct RenameBody {
    #[serde(default)]
    pub title: Option<String>,
}

pub async fn rename_session(AxPath(id): AxPath<String>, Json(body): Json<RenameBody>) -> Response {
    match chat::rename_free(&id, body.title.as_deref().unwrap_or("")) {
        Ok(_) => ok_json(json!({"success": true})),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
pub struct BindBody {
    #[serde(default)]
    pub workspace: Option<String>,
    #[serde(default)]
    pub create: bool,
}

pub async fn bind_session(AxPath(id): AxPath<String>, Json(body): Json<BindBody>) -> Response {
    if service::is_session_streaming(&id) {
        return busy("该会话流式进行中，禁止切换绑定");
    }
    match chat::bind_free(&id, body.workspace.as_deref(), body.create) {
        Ok(s) => {
            // 绑定即打开：记入最近列表（已归档项目被重新绑定时隐式恢复，避免会话随项目隐藏却正在使用）
            if let Some(w) = &s.workspace {
                config::record_workspace(std::path::Path::new(w));
            }
            ok_json(json!({"success": true, "session": serde_json::to_value(s).unwrap_or(json!({}))}))
        }
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextQuery {
    #[serde(default)]
    pub session_id: Option<String>,
}

pub async fn chat_context(Query(q): Query<ContextQuery>) -> Response {
    let Some(sid) = q.session_id else { return bad("缺少 sessionId") };
    // 压缩预算跟随模型窗口（P1-1）：ctx 条 contextWindow 与触发线刻度共同的数据源。
    // 无活跃会话服务（应用刚启动）时回落磁盘配置，避免刻度/窗口显示兜底值造成错位
    let active = chat::active().await;
    let (budget, trigger_pct) = match active.as_ref() {
        Some(s) => (s.compression_budget(), s.compact_trigger_pct()),
        None => {
            let cfg = config::Config::load().unwrap_or_default();
            let budget = match cfg.max_context_tokens {
                Some(v) => v.clamp(4_000, 2_000_000),
                None => (cfg.compact_budget_clamp as i64).max(16_000),
            };
            (budget, cfg.compact_trigger_pct)
        }
    };
    match chat::read_context_info(&sid, budget) {
        Ok(mut v) => {
            // 构成占比（压缩详情弹层）：系统提示词/工具/skills/消息 四类估算
            if let Ok(svc) = chat::require(&sid).await {
                v["breakdown"] = serde_json::Value::Array(svc.context_breakdown(&sid).await);
            }
            v["triggerPct"] = serde_json::json!(trigger_pct);
            ok_json(v)
        }
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
pub struct StatsQuery {
    #[serde(default = "default_days")]
    pub days: u32,
}

fn default_days() -> u32 {
    30
}

/// 用量条目(监控页数据源:本地 jsonl 全量回传,前端聚合)
pub async fn get_usage() -> Response {
    ok_json(serde_json::json!({ "entries": crate::usage::read_entries() }))
}

pub async fn chat_token_stats(Query(q): Query<StatsQuery>) -> Response {
    match chat::scan_token_stats(q.days) {
        Ok(v) => ok_json(Value::Array(v)),
        Err(e) => internal(e),
    }
}

pub async fn chat_tools() -> Response {
    match require_default().await {
        Ok(s) => {
            let tools = if s.is_initialized() { s.runtime_tools().await } else { s.tool_names_for_welcome().await };
            ok_json(json!(tools))
        }
        Err(_) => ok_json(json!([])),
    }
}

// ───────────────────────── chat stream（SSE 双通道） ─────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamQuery {
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub read_only: Option<String>,
    #[serde(default)]
    pub perm: Option<String>,
}

pub async fn stream_get(Query(q): Query<StreamQuery>) -> Response {
    start_stream(q.session_id, q.message, q.model, None, q.read_only.as_deref() == Some("true"), false, q.perm.clone()).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamBody {
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub attachment_ids: Option<Vec<String>>,
    #[serde(default)]
    pub read_only: bool,
    /// 重生成：不新增用户消息，从历史尾（失败轮的用户消息）直接续跑（无附件通道）
    #[serde(default)]
    pub regenerate: bool,
    /// 读写权限两档：ask_every（缺省，每次询问）/ full 完全访问（仅操作模式生效；旧值 sandbox 兼容映射 ask_every）
    #[serde(default)]
    pub perm: Option<String>,
}

pub async fn stream_post(Json(body): Json<StreamBody>) -> Response {
    start_stream(body.session_id, body.message, body.model, body.attachment_ids, body.read_only, body.regenerate, body.perm.clone()).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StopBody {
    #[serde(default)]
    pub session_id: Option<String>,
}

/// 停止指定会话的生成：触发取消令牌（中断模型流/工具等待，落盘部分回答后发 stopped 终帧）
pub async fn chat_stop(Json(body): Json<StopBody>) -> Response {
    eprintln!("[sandbox] chat_stop endpoint hit");
    let Some(sid) = body.session_id.filter(|s| !s.is_empty()) else { return bad("缺少 sessionId") };
    let stopped = service::cancel_stream(&sid);
    ok_json(json!({ "stopped": stopped }))
}

/// 宠物窗轮询（GET /api/chat/busy）：流式会话任务数组（桌面宠物多气泡数据源）。
/// tasks = [{sessionId, title}]；title 兜底「正在生成…」（幽灵会话在首条消息落盘前无标题）。
pub async fn chat_busy() -> Response {
    let ids = service::streaming_ids();
    if ids.is_empty() {
        return ok_json(json!({ "busy": false, "title": null, "tasks": [] }));
    }
    let tasks: Vec<Value> = ids
        .iter()
        .map(|id| {
            let title = chat::session_info(id)
                .ok()
                .map(|s| s.title)
                .unwrap_or_else(|| "正在生成…".to_string());
            let cut = |s: &str, n: usize| -> String {
                let c: Vec<char> = s.chars().collect();
                if c.len() > n { c[c.len() - n..].iter().collect() } else { s.to_string() }
            };
            let live = service::live_snap(id);
            json!({
                "sessionId": id,
                "title": title,
                "userInput": live.as_ref().map(|b| cut(&b.user_input, 100)).unwrap_or_default(),
                "reasoningTail": live.as_ref().map(|b| cut(&b.reasoning_tail, 200)).unwrap_or_default(),
                "answerTail": live.as_ref().map(|b| cut(&b.answer_tail, 200)).unwrap_or_default(),
            })
        })
        .collect();
    ok_json(json!({ "busy": true, "title": tasks[0]["title"], "tasks": tasks }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TruncateBody {
    /// 保留第 user_index（0 基）条用户消息之前的全部消息，该条及其后全删
    pub user_index: usize,
}

/// 编辑重发前置截断：删第 user_index 条用户消息及其后全部（前端回填输入框后重新发送即干净追加）
/// 手动压缩：无视触发线立即一次性压缩当前会话历史
pub async fn compact_session(AxPath(id): AxPath<String>) -> Response {
    if crate::service::is_session_streaming(&id) {
        return busy("该会话已有对话进行中");
    }
    let service = match chat::require(&id).await {
        Ok(s) => s,
        Err(e) => return internal(e),
    };
    match service.compact_manual(&id).await {
        Ok(Some((from, to))) => {
            ok_json(json!({"success": true, "compressed": true, "from": from, "to": to}))
        }
        Ok(None) => ok_json(json!({"success": true, "compressed": false})),
        Err(e) => internal(e),
    }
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

/// 当前会话全部压缩摘要（时间倒序返回，压缩详情弹层数据源）
pub async fn list_summaries(AxPath(id): AxPath<String>) -> Response {
    let service = match chat::require(&id).await {
        Ok(s) => s,
        Err(e) => return internal(e),
    };
    match service.list_summaries(&id).await {
        Ok(recs) => {
            let list: Vec<serde_json::Value> = recs
                .iter()
                .rev()
                .map(|s| {
                    json!({
                        "createdAt": s.created_at,
                        "coverage": s.message_ids.len(),
                        "originalTokens": s.original_tokens,
                        "summaryTokens": s.summary_tokens,
                        "summary": s.summary,
                    })
                })
                .collect();
            ok_json(json!({"success": true, "summaries": list}))
        }
        Err(e) => internal(e),
    }
}

pub async fn truncate_messages(AxPath(id): AxPath<String>, Json(body): Json<TruncateBody>) -> Response {
    if service::is_session_streaming(&id) {
        return busy("该会话已有对话进行中");
    }
    match chat::bucket().truncate_before_user(&id, body.user_index) {
        Ok(removed) => ok_json(json!({ "removed": removed })),
        Err(e) => {
            // 序号越界属客户端参数错误（400）；其余（会话 IO 等）保持 500
            let msg = e.to_string();
            if msg.starts_with("用户消息序号越界") {
                bad(&msg)
            } else {
                internal(e)
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExistsBody {
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub paths: Vec<String>,
}
/// 批量存在性探测（变更清单「已删除」过时标记的数据源）：逐路径返回是否为工作区内现存文件
pub async fn files_exist(Json(body): Json<ExistsBody>) -> Response {
    let Some(root) = resolve_ws_root(body.session_id.as_deref()) else {
        return bad("请先选择工作区");
    };
    if body.paths.len() > 100 {
        return bad("路径过多");
    }
    let mut out = serde_json::Map::new();
    for p in &body.paths {
        if p.is_empty() {
            continue;
        }
        let n = normalize_path(&root.join(p));
        let ok = n.starts_with(&root) && n.is_file();
        out.insert(p.clone(), Value::Bool(ok));
    }
    ok_json(Value::Object(out))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractBody {
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub request_id: Option<String>,
    /// allow | allow_session | trust | deny
    #[serde(default)]
    pub action: Option<String>,
}

/// 审批卡/反问卡应答：恢复挂起的 ReAct 循环（应答值作为工具结果回注）
pub async fn chat_interact(Json(body): Json<InteractBody>) -> Response {
    let Some(sid) = body.session_id.filter(|s| !s.is_empty()) else { return bad("缺少 sessionId") };
    let Some(rid) = body.request_id.filter(|s| !s.is_empty()) else { return bad("缺少 requestId") };
    let action = body.action.unwrap_or_else(|| "deny".into());
    let resolved = service::permission::resolve(&sid, &rid, action);
    ok_json(json!({ "resolved": resolved }))
}



async fn start_stream(
    session_id: Option<String>,
    message: Option<String>,
    model: Option<String>,
    attachment_ids: Option<Vec<String>>,
    read_only: bool,
    regenerate: bool,
    perm_mode: Option<String>,
) -> Response {
    let Some(sid) = session_id.filter(|s| !s.is_empty()) else { return bad("缺少 sessionId") };
    let msg = message.unwrap_or_default();
    let ids = if regenerate { Vec::new() } else { attachment_ids.unwrap_or_default() };
    if !regenerate && msg.trim().is_empty() && ids.is_empty() {
        return bad("消息与附件不能同时为空");
    }
    // 流互斥按会话粒度：同会话拒绝重复流，跨会话并行（P0-2）
    if service::is_session_streaming(&sid) {
        return busy("该会话已有对话进行中");
    }
    let service = match chat::require(&sid).await {
        Ok(s) => s,
        Err(e) => return internal(e),
    };
    // 附件回执 → Attachment（≤4）
    let mut attachments = Vec::new();
    if !ids.is_empty() {
        if ids.len() > crate::service::attachment::MAX_ATTACHMENTS_PER_MESSAGE {
            return bad("单条消息最多 4 个附件");
        }
        for aid in &ids {
            match crate::service::attachment::load(&sid, aid) {
                Ok(a) => attachments.push(a),
                Err(e) => return bad(&format!("附件无效: {}", e)),
            }
        }
    }

    // 重生成前置：历史尾必须是用户消息（失败轮遗留）。后端缺该消息（如模型名校验失败的早期失败路径）
    // 且请求带原文时 → 降级为普通发送（补落用户消息再跑），避免重试永远卡死
    let mut regenerate = regenerate;
    if regenerate {
        let tail_is_user = chat::read_messages(&sid)
            .map(|m| m.last().and_then(|x| x["role"].as_str()) == Some("user"))
            .unwrap_or(false);
        if !tail_is_user {
            if msg.trim().is_empty() {
                return bad("没有可重试的用户消息");
            }
            regenerate = false;
        }
    }
    let _ids = if regenerate { Vec::new() } else { ids };

    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let cancel_rx = service::begin_stream(&sid);
    service::live_begin(&sid, &msg);
    let sid_live = sid.clone();
    tokio::spawn(async move {
        let result = service
            .send_message(&sid, &msg, model.as_deref(), attachments, read_only, cancel_rx, regenerate, perm_mode.as_deref().unwrap_or("sandbox"))
            .await;
        match result {
            Ok(mut agent_rx) => {
                while let Some(frame) = agent_rx.recv().await {
                    if tx.send(frame).is_err() {
                        break;
                    }
                }
            }
            Err(e) => {
                let _ = tx.send(crate::agent::StreamFrame::Fatal(format!("{}", e)));
            }
        }
        service::end_stream(&sid);
        service::live_end(&sid);
    });

    super::frames_to_sse(rx, sid_live).into_response()
}

// ───────────────────────── config ─────────────────────────

pub async fn get_config() -> Response {
    let cfg = match config::Config::load() {
        Ok(c) => c,
        Err(e) => return internal(e),
    };
    let models: Vec<Value> = cfg
        .models
        .iter()
        .map(|m| {
            json!({
                "name": m.name, "provider": m.provider, "type": m.r#type,
                "model": m.model,
                "baseUrl": m.base_url.clone().unwrap_or_default(),
                "apiKey": config::mask_key(&m.api_key),
                "pricePerMtok": m.price_per_mtok,
            })
        })
        .collect();
    let mcp: Vec<Value> = cfg
        .mcp_servers
        .iter()
        .map(|s| {
            // headers 打码回显（对齐 apiKey 掩码策略，config::mask_mcp_headers 统一实现）
            let headers = config::mask_mcp_headers(&s.headers);
            json!({"name": s.name, "transport": s.transport, "url": s.url, "headers": headers, "enabled": s.enabled})
        })
        .collect();
    ok_json(json!({
        "workspace": service::current_workspace().map(|p| p.to_string_lossy().to_string()),
        "defaultModel": cfg.default_model,
        "models": models,
        "mcpServers": mcp,
        "disabledSkills": cfg.disabled_skills,
        "disabledTools": cfg.disabled_tools,
        "derivedWorkspaceDir": cfg.derived_workspace_dir.clone(),
        "defaultDerivedDir": config::default_workspaces_dir().to_string_lossy(),
        "configFile": config::global_config_file().to_string_lossy(),
        "maxIterations": cfg.max_iterations.unwrap_or(100),
        "summaryCompressionEnabled": cfg.summary_compression_enabled,
        "maxContextTokens": cfg.max_context_tokens,
        "compactTriggerPct": cfg.compact_trigger_pct,
        "compactBudgetClamp": cfg.compact_budget_clamp,
        "pet": cfg.pet,
    }))
}

#[derive(Deserialize)]
pub struct PutConfigBody {
    #[serde(default)]
    pub default_model: Option<String>,
    #[serde(default, rename = "defaultModel")]
    pub default_model2: Option<String>,
    #[serde(default)]
    pub models: Option<Vec<Value>>,
    #[serde(default, rename = "mcpServers")]
    pub mcp_servers: Option<Vec<Value>>,
    #[serde(default, rename = "disabledSkills")]
    pub disabled_skills: Option<Vec<String>>,
    #[serde(default, rename = "disabledTools")]
    pub disabled_tools: Option<Vec<String>>,
    #[serde(default, rename = "derivedWorkspaceDir")]
    pub derived_workspace_dir: Option<String>,
    #[serde(default, rename = "maxIterations")]
    pub max_iterations: Option<u32>,
    /// 压缩预算覆盖（路径①）：Some(0) = 清空走自动派生(窗口/2)；Some(n) = 显式钳 4k~2M；None = 不动
    /// （JSON 无 Some(None) 表达，null 与缺席等价于不动，故用 0 作清空哨兵）
    #[serde(default, rename = "maxContextTokens")]
    pub max_context_tokens: Option<i64>,
    /// 摘要压缩开关（路径①滞回摘要压缩；false = 超预算仅滑窗兜底硬截）
    #[serde(default, rename = "summaryCompressionEnabled")]
    pub summary_compression_enabled: Option<bool>,
    /// 历史压缩触发线（预算百分比 50~95）
    #[serde(default, rename = "compactTriggerPct")]
    pub compact_trigger_pct: Option<u32>,
    /// 历史压缩预算钳制上限 tokens（16k~2M）
    #[serde(default, rename = "compactBudgetClamp")]
    pub compact_budget_clamp: Option<u64>,
    #[serde(default)]
    pub pet: Option<config::PetConfig>,
}

pub async fn put_config(Json(body): Json<PutConfigBody>) -> Response {
    let mut cfg = match config::Config::load() {
        Ok(c) => c,
        Err(e) => return internal(e),
    };
    // models 合并：apiKey 为空或含 **** 保留原值（对齐 mergeModelApiKeys）
    if let Some(models) = &body.models {
        let mut parsed = Vec::new();
        for m in models {
            let name = m["name"].as_str().unwrap_or_default().to_string();
            let mut api_key = m["apiKey"].as_str().unwrap_or_default().to_string();
            if api_key.is_empty() || api_key.contains("****") {
                api_key = cfg
                    .models
                    .iter()
                    .find(|old| old.name == name)
                    .map(|old| old.api_key.clone())
                    .unwrap_or_default();
            }
            parsed.push(config::ModelConfig {
                name,
                provider: m["provider"].as_str().unwrap_or_default().to_string(),
                r#type: m["type"].as_str().unwrap_or("pay-as-you-go").to_string(),
                api_key,
                model: m["model"].as_str().unwrap_or_default().to_string(),
                base_url: Some(m["baseUrl"].as_str().unwrap_or_default().to_string()).filter(|s| !s.is_empty()),
                context_window: m["contextWindow"].as_i64(),
                price_per_mtok: m["pricePerMtok"].as_f64(),
            });
        }
        cfg.models = parsed;
    }
    if let Some(dm) = body.default_model.clone().or(body.default_model2.clone()) {
        cfg.default_model = dm;
    }
    if let Some(mcps) = &body.mcp_servers {
        let old_servers = cfg.mcp_servers.clone();
        cfg.mcp_servers = mcps
            .iter()
            .map(|s| {
                let name = s["name"].as_str().unwrap_or_default().to_string();
                let incoming: std::collections::HashMap<String, String> = s["headers"]
                    .as_object()
                    .map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect())
                    .unwrap_or_default();
                // headers 合并：含 **** 的打码回显保留原值（config::merge_masked_mcp_headers 统一实现，
                // 防「GET 打码 → UI 原样回传 → 明文令牌被掩码串覆盖」）
                let headers = match old_servers.iter().find(|old| old.name == name) {
                    Some(old) => config::merge_masked_mcp_headers(incoming, &old.headers),
                    None => incoming,
                };
                config::McpServerConfig {
                    name,
                    transport: s["transport"].as_str().unwrap_or("streamable-http").to_string(),
                    url: s["url"].as_str().unwrap_or_default().to_string(),
                    headers,
                    enabled: s["enabled"].as_bool().unwrap_or(true),
                }
            })
            .collect();
    }
    if let Some(ds) = body.disabled_skills.clone() {
        cfg.disabled_skills = ds;
    }
    if let Some(dt) = body.disabled_tools.clone() {
        cfg.disabled_tools = dt;
    }
    let old_derived = cfg.derived_workspace_dir.clone();
    if let Some(dw) = &body.derived_workspace_dir {
        cfg.derived_workspace_dir = Some(dw.clone());
    }
    // 最大迭代数：1~1000 兜底钳制；None = 不动已有设置
    if let Some(mi) = body.max_iterations {
        cfg.max_iterations = Some(mi.clamp(1, 1000));
    }
    // 桌面宠物：opacity 兜底钳制 0.4~1.0，size 非法值回退 medium，character 白名单外回退 niumou；None = 不动已有设置
    if let Some(mut pet) = body.pet {
        pet.opacity = pet.opacity.clamp(0.4, 1.0);
        if !matches!(pet.size.as_str(), "small" | "medium" | "large") {
            pet.size = "medium".into();
        }
        if let Some(ch) = &pet.character {
            if ch != "bear" {
                pet.character = Some("niumou".into());
            }
        }
        cfg.pet = Some(pet);
    }
    // 压缩预算覆盖（路径①触发基数）：Some(0)=清空走自动派生(窗口/2)；Some(n)=钳 4k~2M；None=不动
    if let Some(mt) = body.max_context_tokens {
        cfg.max_context_tokens = if mt == 0 { None } else { Some(mt.clamp(4_000, 2_000_000)) };
    }
    // 摘要压缩开关（路径①）
    if let Some(sc) = body.summary_compression_enabled {
        cfg.summary_compression_enabled = sc;
    }
    // 历史压缩触发线（预算百分比 50~95）
    if let Some(p) = body.compact_trigger_pct {
        cfg.compact_trigger_pct = p.clamp(50, 95);
    }
    // 历史压缩预算钳制上限 tokens（16k~2M）
    if let Some(c) = body.compact_budget_clamp {
        cfg.compact_budget_clamp = c.clamp(16_000, 2_000_000);
    }
    if let Err(e) = cfg.save() {
        return internal(e);
    }
    // 派生工作区迁移（位置变更时全量搬移）
    if let Some(new_dir) = &body.derived_workspace_dir {
        if old_derived.as_deref() != Some(new_dir.as_str()) {
            migrate_all_derived(&config::default_workspaces_dir(), &PathBuf::from(new_dir), old_derived.as_deref());
        }
    }
    // 热重载
    if let Some(s) = chat::active().await {
        s.reload().await;
    }
    ok_json(json!({"success": true, "message": "配置已保存"}))
}

fn migrate_all_derived(default_root: &std::path::Path, new_root: &std::path::Path, old_custom: Option<&str>) {
    let sources = [default_root.to_path_buf(), old_custom.map(PathBuf::from).unwrap_or_default()];
    let _ = std::fs::create_dir_all(new_root);
    for src in sources {
        if !src.is_dir() || src == new_root {
            continue;
        }
        if let Ok(rd) = std::fs::read_dir(&src) {
            for e in rd.flatten() {
                let target = new_root.join(e.file_name());
                if !target.exists() {
                    let _ = std::fs::rename(e.path(), target);
                }
            }
        }
    }
}

#[derive(Deserialize)]
pub struct AgentMdQuery {
    /// global = 全局 ~/.nanuk/AGENT.md（缺省）；project = 项目级 <工作区>/.nanuk/AGENT.md
    #[serde(default)]
    pub scope: Option<String>,
}

pub async fn get_agent_md(Query(q): Query<AgentMdQuery>) -> Response {
    if q.scope.as_deref() == Some("project") {
        let s = match require_default().await {
            Ok(s) => s,
            Err(e) => return internal(e),
        };
        let content = config::read_project_agent_md(&s.root).unwrap_or_default();
        return ok_json(json!({
            "scope": "project",
            "exists": !content.is_empty(),
            "root": s.root.display().to_string(),
            "defaultPrompt": "",
            "content": content,
        }));
    }
    let content = config::read_global_agent_md().unwrap_or_default();
    ok_json(json!({
        "scope": "global",
        "exists": !content.is_empty(),
        "defaultPrompt": "你是一个智能助手。",
        "content": content,
    }))
}

#[derive(Deserialize)]
pub struct AgentMdBody {
    #[serde(default)]
    pub content: Option<String>,
    /// global = 全局（缺省）；project = 项目级（空内容 = 删除文件回退仅全局）
    #[serde(default)]
    pub scope: Option<String>,
}

pub async fn put_agent_md(Json(body): Json<AgentMdBody>) -> Response {
    let content = body.content.unwrap_or_default();
    let path = if body.scope.as_deref() == Some("project") {
        match require_default().await {
            Ok(s) => config::project_agent_md(&s.root),
            Err(e) => return internal(e),
        }
    } else {
        config::global_agent_md()
    };
    if content.trim().is_empty() {
        let _ = std::fs::remove_file(&path);
    } else {
        if let Err(e) = crate::util::atomic_write(&path, &content) {
            return internal(e);
        }
    }
    // 热生效：更新 promptBase 并重组
    if let Some(s) = chat::active().await {
        s.reload().await;
    }
    ok_json(json!({"success": true, "message": "系统提示词已保存"}))
}

/// POST /api/providers/test 请求体：首启向导预配置测连（不读不写全局配置）
#[derive(Deserialize)]
pub struct TestProviderBody {
    #[serde(default)]
    pub provider: String,
    #[serde(default, rename = "baseUrl")]
    pub base_url: String,
    #[serde(default, rename = "apiKey")]
    pub api_key: String,
    #[serde(default)]
    pub model: String,
}

/// 首启向导测连：GET {baseUrl}/models 验证密钥与接入点连通性（OpenAI 兼容端点统一行为，
/// 本地 Ollama 同样适用；浏览器直连厂商有 CORS，必须走引擎代理）。10s 超时，结果带延迟毫秒。
pub async fn test_provider(Json(body): Json<TestProviderBody>) -> Response {
    let start = std::time::Instant::now();
    let base = body.base_url.trim().trim_end_matches('/').to_string();
    if base.is_empty() {
        return bad("接入点 Base URL 不能为空");
    }
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
    {
        Ok(c) => c,
        Err(e) => return bad(&format!("HTTP 客户端初始化失败：{e}")),
    };
    let mut req = client.get(format!("{base}/models"));
    if !body.api_key.trim().is_empty() {
        req = req.bearer_auth(body.api_key.trim());
    }
    match req.send().await {
        Ok(resp) => {
            let status = resp.status();
            let code = status.as_u16();
            // 耗时一律在响应落地后取值（预取会把失败路径算成 0）
            let latency = start.elapsed().as_millis() as u64;
            if status.is_success() {
                ok_json(json!({"success": true, "ok": true, "latencyMs": latency}))
            } else if code == 401 || code == 403 {
                ok_json(json!({"success": true, "ok": false, "error": "密钥无效或无权限（401/403）", "latencyMs": latency}))
            } else {
                ok_json(json!({"success": true, "ok": false, "error": format!("接入点返回 HTTP {code}"), "latencyMs": latency}))
            }
        }
        Err(e) => {
            let mut msg = format!("{}", e);
            if msg.len() > 160 {
                msg.truncate(160);
            }
            ok_json(json!({"success": true, "ok": false, "error": format!("无法连接接入点：{msg}"), "latencyMs": start.elapsed().as_millis() as u64}))
        }
    }
}

pub async fn get_model() -> Response {
    let cfg = match config::Config::load() {
        Ok(c) => c,
        Err(e) => return internal(e),
    };
    match cfg.current_model() {
        Some(m) if !m.api_key.is_empty() => ok_json(json!({
            "configured": true,
            "name": m.name,
            "provider": m.provider,
            "model": m.model,
            "baseUrl": m.base_url.clone().unwrap_or_default(),
            "apiKey": config::mask_key(&m.api_key),
        })),
        _ => ok_json(json!({"configured": false, "message": "未配置模型"})),
    }
}

pub async fn get_mcp() -> Response {
    let cfg = config::Config::load().unwrap_or_default();
    let mcp: Vec<Value> = cfg
        .mcp_servers
        .iter()
        .map(|s| {
            // headers 打码回显（对齐 apiKey 掩码策略，config::mask_mcp_headers 统一实现）
            let headers = config::mask_mcp_headers(&s.headers);
            json!({"name": s.name, "transport": s.transport, "url": s.url, "headers": headers, "enabled": s.enabled})
        })
        .collect();
    ok_json(Value::Array(mcp))
}

/// 内置工具清单（对齐 ToolRegistry 实际装配面；禁用开关按 name 精确生效）
pub async fn config_tools() -> Response {
    let tools = vec![
        // file 七件套
        ("read", "读取文件内容，支持指定行范围", "file"),
        ("grep", "搜索文件内容，支持正则表达式匹配", "file"),
        ("glob", "搜索文件路径，支持glob模式匹配", "file"),
        ("edit", "基于文本匹配替换文件内容", "file"),
        ("write", "写入文件内容，支持覆盖、追加和插入", "file"),
        ("delete", "删除工作区内的文件", "file"),
        ("bash", "执行系统命令，包括git、npm等", "file"),
        // network 三件
        ("web_fetch", "抓取网页内容并转为纯文本", "network"),
        ("web_search", "网络搜索（多引擎，auto 链式回退）", "network"),
        ("http_request", "发送HTTP请求", "network"),
        // 资料库
        ("material_list", "列出资料库文章清单", "material"),
        ("material_read", "读取资料库文章内容", "material"),
        ("material_tree", "读取资料库目录树", "material"),
        ("material_search", "全文检索资料库", "material"),
        ("material_create_kb", "创建资料库知识库", "material"),
        ("material_edit", "编辑资料库文章", "material"),
        ("material_write", "写入资料库文章", "material"),
        // 长期记忆
        ("memory_save", "保存长期记忆", "memory"),
        ("memory_update", "更新长期记忆", "memory"),
        ("memory_forget", "删除长期记忆", "memory"),
        ("memory_list", "列出长期记忆", "memory"),
        // 反问
        ("ask_user", "向用户发起反问", "ask"),
        // 技能
        ("skill_selector", "选择合适的技能", "skill"),
        ("skill_loader", "加载技能详情", "skill"),
        ("skill_script_runner", "运行技能脚本", "skill"),
        ("skill_reference_reader", "读取技能参考文件", "skill"),
    ];
    let items: Vec<Value> = tools
        .into_iter()
        .map(|(name, description, category)| json!({"name": name, "description": description, "category": category}))
        .collect();
    ok_json(Value::Array(items))
}

pub async fn config_workspace() -> Response {
    match service::current_workspace() {
        Some(p) => {
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            ok_json(json!({"path": p.to_string_lossy(), "name": name}))
        }
        None => (StatusCode::OK, Json(json!({"path": null, "name": null}))).into_response(),
    }
}

/// 工作区根解析：sessionId 绑定优先，回落镜像
fn resolve_ws_root(session_id: Option<&str>) -> Option<PathBuf> {
    if let Some(sid) = session_id.filter(|s| !s.is_empty()) {
        if let Some(p) = data_store::read_binding(sid) {
            return Some(p);
        }
        // 未绑定会话 = 自己的派生沙箱（与 agent 写入侧 resolve_derived_with_migration 同根）。
        // 不回落全局 current_workspace：全局根随焦点会话漂移，未绑定会话的文件读取/文件树会
        // 解析到别的工作区（附件「文件不存在」/ 文件树串台实锤 2026-12-11）
        return Some(data_store::resolve_derived_with_migration(sid));
    }
    service::current_workspace()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathQuery {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
}

pub async fn config_files(Query(q): Query<PathQuery>) -> Response {
    let Some(root) = resolve_ws_root(q.session_id.as_deref()) else {
        return bad("请先选择工作区");
    };
    let target = match &q.path {
        Some(p) if !p.is_empty() => {
            let joined = root.join(p);
            let normalized = normalize_path(&joined);
            if !normalized.starts_with(&root) {
                return bad("路径超出工作区范围");
            }
            normalized
        }
        _ => root.clone(),
    };
    if !target.is_dir() {
        return bad("目录不存在");
    }
    let rd = match std::fs::read_dir(&target) {
        Ok(r) => r,
        Err(e) => return bad(&format!("读取目录失败: {}", e)),
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in rd.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let is_dir = p.is_dir();
        let rel = p
            .strip_prefix(&root)
            .unwrap_or(&p)
            .to_string_lossy()
            .replace('\\', "/");
        let size = if is_dir { None } else { p.metadata().ok().map(|m| m.len()) };
        let item = json!({"name": name, "path": rel, "isDirectory": is_dir, "size": size});
        if is_dir {
            dirs.push(item);
        } else {
            files.push(item);
        }
    }
    dirs.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    files.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    dirs.extend(files);
    ok_json(Value::Array(dirs))
}

fn normalize_path(p: &std::path::Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            o => out.push(o.as_os_str()),
        }
    }
    out
}

const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "svg", "ico", "bmp"];
const TEXT_MAX_BYTES: usize = 512 * 1024;

pub async fn config_file(Query(q): Query<PathQuery>) -> Response {
    let Some(root) = resolve_ws_root(q.session_id.as_deref()) else {
        return bad("请先选择工作区");
    };
    let Some(rel) = q.path.filter(|p| !p.is_empty()) else {
        return bad("缺少 path");
    };
    let full = {
        let joined = root.join(&rel);
        let n = normalize_path(&joined);
        if !n.starts_with(&root) {
            return bad("路径超出工作区范围");
        }
        n
    };
    if !full.is_file() {
        return not_found("文件不存在");
    }
    let meta = match std::fs::metadata(&full) {
        Ok(m) => m,
        Err(e) => return bad(&format!("读取元信息失败: {}", e)),
    };
    let name = full.file_name().unwrap_or_default().to_string_lossy().to_string();
    let ext = full.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let bytes = match std::fs::read(&full) {
        Ok(b) => b,
        Err(e) => return bad(&format!("读取失败: {}", e)),
    };
    let r#type = if IMAGE_EXTS.contains(&ext.as_str()) {
        "image"
    } else if bytes[..bytes.len().min(8192)].contains(&0u8) {
        "binary"
    } else {
        "text"
    };
    let mut v = json!({
        "name": name,
        "path": rel,
        "size": meta.len(),
        "type": r#type,
    });
    if r#type == "text" {
        let truncated = bytes.len() > TEXT_MAX_BYTES;
        let slice = &bytes[..bytes.len().min(TEXT_MAX_BYTES)];
        v["content"] = Value::String(crate::util::decode_text_flexible(slice));
        if truncated {
            v["truncated"] = Value::Bool(true);
        }
    }
    ok_json(v)
}

pub async fn config_file_raw(State(_): State<()>, Query(q): Query<PathQuery>, headers: HeaderMap) -> Response {
    let Some(root) = resolve_ws_root(q.session_id.as_deref()) else {
        return bad("请先选择工作区");
    };
    let Some(rel) = q.path.filter(|p| !p.is_empty()) else {
        return bad("缺少 path");
    };
    let full = {
        let joined = root.join(&rel);
        let n = normalize_path(&joined);
        if !n.starts_with(&root) {
            return bad("路径超出工作区范围");
        }
        n
    };
    if !full.is_file() {
        return not_found("文件不存在");
    }
    let bytes = match std::fs::read(&full) {
        Ok(b) => b,
        Err(e) => return bad(&format!("读取失败: {}", e)),
    };
    if bytes.len() > 20 * 1024 * 1024 {
        return bad("超过 20MB 上限");
    }
    let total = bytes.len() as u64;
    let mime = mime_guess::from_path(&full).first_or_octet_stream().to_string();
    match super::parse_range(&headers, total) {
        Some((start, end)) => {
            let slice = &bytes[start as usize..=(end as usize)];
            (
                StatusCode::PARTIAL_CONTENT,
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CONTENT_RANGE, format!("bytes {}-{}/{}", start, end, total)),
                ],
                slice.to_vec(),
            )
                .into_response()
        }
        None => ([(header::CONTENT_TYPE, mime)], bytes).into_response(),
    }
}

pub async fn config_file_reveal(Query(q): Query<PathQuery>) -> Response {
    let Some(root) = resolve_ws_root(q.session_id.as_deref()) else {
        return bad("请先选择工作区");
    };
    let Some(rel) = q.path.filter(|p| !p.is_empty()) else {
        return bad("缺少 path");
    };
    let full = normalize_path(&root.join(&rel));
    reveal_in_file_manager(&full);
    ok_json(json!({"success": true}))
}

/// 用系统默认程序打开文件（工作区文件「从本地打开」）
pub async fn config_file_open(Query(q): Query<PathQuery>) -> Response {
    let Some(root) = resolve_ws_root(q.session_id.as_deref()) else {
        return bad("请先选择工作区");
    };
    let Some(rel) = q.path.filter(|p| !p.is_empty()) else {
        return bad("缺少 path");
    };
    let full = normalize_path(&root.join(&rel));
    if !full.exists() {
        return bad("文件不存在");
    }
    open_with_default_app(&full);
    ok_json(json!({"success": true}))
}

fn open_with_default_app(p: &std::path::Path) {
    #[cfg(target_os = "windows")]
    {
        // cmd /c start 也须压控制台闪窗（12-14 只收口了桌面壳 lib.rs 的拉浏览器，这份漏网）
        let mut c = std::process::Command::new("cmd");
        c.args(["/c", "start", ""]).arg(p);
        crate::util::hide_window(&mut c);
        let _ = c.spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(p).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(p).spawn();
    }
}

fn reveal_in_file_manager(p: &std::path::Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg("/select,").arg(p).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg("-R").arg(p).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let dir = if p.is_dir() { p.to_path_buf() } else { p.parent().unwrap_or(p).to_path_buf() };
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}

// ───────────────────────── skills ─────────────────────────

fn skills_list() -> Vec<Value> {
    let cfg = config::Config::load().unwrap_or_default();
    crate::service::skills::load_all()
        .into_iter()
        .map(|s| {
            json!({
                "name": s.name,
                "dir": s.dir,
                "description": s.description,
                "source": "global",
                "enabled": !cfg.disabled_skills.contains(&s.name),
                "scripts": s.scripts.iter().map(|x| x.description.clone()).collect::<Vec<_>>(),
                "references": s.references.keys().cloned().collect::<Vec<_>>(),
            })
        })
        .collect()
}

pub async fn list_skills() -> Response {
    ok_json(Value::Array(skills_list()))
}

pub async fn skill_detail(AxPath(dir): AxPath<String>) -> Response {
    let skill_dir = config::global_skills_dir().join(&dir);
    let skill_md = skill_dir.join("skill.md");
    if !skill_md.is_file() {
        return not_found("技能不存在");
    }
    let raw = std::fs::read_to_string(&skill_md).unwrap_or_default();
    let (meta_map, content) = crate::service::material::parse_frontmatter_pub(&raw);
    let name = raw
        .lines()
        .find_map(|l| l.strip_prefix("# ").map(|s| s.trim().to_string()))
        .unwrap_or_else(|| dir.clone());
    let description = meta_map.get("description").cloned().unwrap_or_default();
    let mut scripts = Vec::new();
    // 兼容双目录：scripts/（skill_create 脚手架 + 行业惯例）+ script/（旧约定）
    for script_dir in [skill_dir.join("scripts"), skill_dir.join("script")] {
        if !script_dir.is_dir() {
            continue;
        }
        if let Ok(rd) = std::fs::read_dir(&script_dir) {
            for e in rd.flatten() {
                let p = e.path();
                let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
                if matches!(ext.as_str(), "py" | "js") {
                    let content_s = std::fs::read_to_string(&p).unwrap_or_default();
                    scripts.push(json!({
                        "name": p.file_stem().unwrap_or_default().to_string_lossy(),
                        "description": crate::service::skills::first_comment(&content_s),
                        "file": p.file_name().unwrap_or_default().to_string_lossy(),
                        "content": content_s,
                    }));
                }
            }
        }
    }
    let mut references = Vec::new();
    let refs_dir = skill_dir.join("references");
    if refs_dir.is_dir() {
        if let Ok(rd) = std::fs::read_dir(&refs_dir) {
            for e in rd.flatten() {
                if e.path().is_file() {
                    references.push(json!({
                        "name": e.file_name().to_string_lossy(),
                        "content": std::fs::read_to_string(e.path()).unwrap_or_default(),
                    }));
                }
            }
        }
    }
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    collect_skill_tree(&skill_dir, &skill_dir, &mut files, &mut dirs);
    ok_json(json!({
        "name": name,
        "dir": dir,
        "description": description,
        "meta": meta_map,
        "content": content,
        "scripts": scripts,
        "references": references,
        // 技能目录全量清单（文件相对路径 + 含空目录），详情「文件」结构视图数据源
        "files": files,
        "dirs": dirs,
    }))
}

/// 递归收集技能目录全量相对路径（文件 + 目录含空目录；正斜杠分隔）
fn collect_skill_tree(dir: &std::path::Path, base: &std::path::Path, files: &mut Vec<String>, dirs: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let rel = match e.path().strip_prefix(base) {
            Ok(p) => p.to_string_lossy().replace('\\', "/"),
            Err(_) => continue,
        };
        if e.path().is_dir() {
            dirs.push(format!("{}/", rel));
            collect_skill_tree(&e.path(), base, files, dirs);
        } else {
            files.push(rel);
        }
    }
}

#[derive(Deserialize)]
pub struct MarketQuery {
    #[serde(default)]
    pub q: Option<String>,
}

pub async fn skills_market_search(Query(q): Query<MarketQuery>) -> Response {
    match crate::service::skill_market::search(q.q.as_deref().unwrap_or("")).await {
        Ok(v) => ok_json(Value::Array(v)),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
pub struct InstallBody {
    #[serde(default)]
    pub id: Option<String>,
}

pub async fn skills_market_install(Json(body): Json<InstallBody>) -> Response {
    let Some(id) = body.id else { return bad("缺少 id") };
    match crate::service::skill_market::install(&id).await {
        Ok(name) => {
            if let Some(s) = chat::active().await {
                s.reload().await;
            }
            ok_json(json!({"success": true, "name": name, "message": "安装成功"}))
        }
        Err(e) => bad(&format!("{}", e)),
    }
}

pub async fn skill_reveal(AxPath(name): AxPath<String>) -> Response {
    let dir = config::global_skills_dir().join(&name);
    if !dir.is_dir() {
        return not_found("技能不存在");
    }
    reveal_in_file_manager(&dir);
    ok_json(json!({"success": true}))
}

pub async fn delete_skill(AxPath(name): AxPath<String>) -> Response {
    match crate::service::skill_market::uninstall(&name) {
        Ok(_) => ok_json(json!({"success": true, "message": format!("已删除 {}", name)})),
        Err(e) => internal(e),
    }
}

// ───────────────────────── workspace ─────────────────────────

pub async fn workspace_info() -> Response {
    let current = service::current_workspace().map(|p| {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        json!({"path": p.to_string_lossy(), "name": name})
    });
    let recent: Vec<Value> = config::list_recent()
        .into_iter()
        .map(|(path, name, exists, last_opened)| json!({"path": path, "name": name, "exists": exists, "lastOpened": last_opened}))
        .collect();
    ok_json(json!({
        "current": current,
        "recent": recent,
        "streaming": service::is_streaming(),
    }))
}

#[derive(Deserialize)]
pub struct BrowseQuery {
    #[serde(default)]
    pub path: Option<String>,
}

pub async fn workspace_browse(Query(q): Query<BrowseQuery>) -> Response {
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    match q.path.filter(|p| !p.is_empty()) {
        None => {
            // 盘符列表 + home（Windows 探测 A-Z）
            let mut dirs = Vec::new();
            if cfg!(windows) {
                for letter in b'A'..=b'Z' {
                    let drive = format!("{}:\\", letter as char);
                    if std::path::Path::new(&drive).exists() {
                        dirs.push(json!({"name": drive, "path": drive}));
                    }
                }
            } else {
                dirs.push(json!({"name": "/", "path": "/"}));
            }
            ok_json(json!({"path": "", "parent": Value::Null, "dirs": dirs, "home": home}))
        }
        Some(p) => {
            let dir = PathBuf::from(&p);
            if !dir.is_dir() {
                return bad("目录不存在");
            }
            let parent = dir.parent().map(|x| x.to_string_lossy().to_string());
            let mut dirs = Vec::new();
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for e in rd.flatten() {
                    let path = e.path();
                    if !path.is_dir() {
                        continue;
                    }
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') || name.starts_with('$') {
                        continue;
                    }
                    dirs.push(json!({"name": name, "path": path.to_string_lossy()}));
                }
            }
            dirs.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
            ok_json(json!({"path": p, "parent": parent, "dirs": dirs}))
        }
    }
}

#[derive(Deserialize)]
pub struct SwitchBody {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub create: bool,
}

pub async fn workspace_switch(Json(body): Json<SwitchBody>) -> Response {
    if service::is_streaming() {
        return busy("流式进行中，禁止切换工作区");
    }
    let Some(p) = body.path.filter(|s| !s.trim().is_empty()) else {
        return bad("缺少 path");
    };
    let dir = PathBuf::from(p.trim());
    if !dir.is_dir() {
        if body.create {
            if std::fs::create_dir_all(&dir).is_err() {
                return ok_json(json!({"success": false, "code": "NOT_FOUND"}));
            }
        } else {
            return ok_json(json!({"success": false, "code": "NOT_FOUND"}));
        }
    }
    let abs = std::fs::canonicalize(&dir).unwrap_or(dir);
    config::record_workspace(&abs);
    service::set_current_workspace(Some(abs.clone()));
    let name = abs.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    ok_json(json!({
        "success": true,
        "changed": true,
        "workspace": {"path": abs.to_string_lossy(), "name": name},
    }))
}

// ───────────────────────── attachments ─────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachQuery {
    #[serde(default)]
    pub session_id: Option<String>,
}

pub async fn upload_attachment(Query(q): Query<AttachQuery>, mut multipart: Multipart) -> Response {
    // sessionId 双通道：query 优先，兼容 multipart 字段（前端 form.append 初始导入契约）。
    // 必须把 multipart 全字段读完再校验——带着未消费的请求体 early-return 会让连接在
    // 客户端仍在上传时被复位，浏览器端表现为「Failed to fetch」（大文件必现）
    let mut sid = q.session_id.filter(|s| !s.is_empty());
    let mut name = String::new();
    let mut bytes: Option<Vec<u8>> = None;
    while let Ok(Some(field)) = multipart.next_field().await {
        match field.name() {
            Some("sessionId") => {
                if sid.is_none() {
                    if let Ok(s) = field.text().await {
                        let s = s.trim().to_string();
                        if !s.is_empty() {
                            sid = Some(s);
                        }
                    }
                }
            }
            Some("file") => {
                name = field.file_name().unwrap_or("file").to_string();
                bytes = field.bytes().await.ok().map(|b| b.to_vec());
            }
            _ => {
                let _ = field.bytes().await;
            }
        }
    }
    let Some(sid) = sid.filter(|s| !s.is_empty()) else {
        return bad("缺少 sessionId");
    };
    let Some(bytes) = bytes else { return bad("缺少 file 字段") };
    match crate::service::attachment::store(&sid, &name, &bytes) {
        Ok(info) => ok_json(serde_json::to_value(info).unwrap_or(json!({}))),
        Err(e) => ok_json(json!({"id": "", "name": name, "status": "failed", "error": format!("{}", e)})),
    }
}

pub async fn attachment_file(AxPath((sid, filename)): AxPath<(String, String)>) -> Response {
    let safe = crate::util::sanitize_image_name(&filename);
    match crate::service::attachment::find_image_by_name(&sid, &safe) {
        Some((bytes, ct)) => (
            [
                (header::CONTENT_TYPE, ct),
                (header::CACHE_CONTROL, "public, max-age=3600".to_string()),
            ],
            bytes,
        )
            .into_response(),
        None => not_found("图片不存在"),
    }
}

pub async fn attachment_info(AxPath(id): AxPath<String>, Query(q): Query<AttachQuery>) -> Response {
    let Some(sid) = q.session_id.filter(|s| !s.is_empty()) else {
        return bad("缺少 sessionId");
    };
    match crate::service::attachment::info(&sid, &id) {
        Ok(info) => ok_json(serde_json::to_value(info).unwrap_or(json!({}))),
        Err(e) => internal(e),
    }
}

// ───────────────────────── materials ─────────────────────────

use crate::service::material;

pub async fn list_materials() -> Response {
    ok_json(serde_json::to_value(material::list_materials()).unwrap_or(json!([])))
}

#[derive(Deserialize)]
pub struct CreateMaterialBody {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

pub async fn create_material(Json(body): Json<CreateMaterialBody>) -> Response {
    match material::create_material(body.name.as_deref().unwrap_or(""), body.description.as_deref().unwrap_or("")) {
        Ok(info) => ok_json(serde_json::to_value(info).unwrap_or(json!({}))),
        Err(e) => bad(&format!("{}", e)),
    }
}

pub async fn patch_material(AxPath(id): AxPath<String>, Json(body): Json<CreateMaterialBody>) -> Response {
    match material::patch_material(&id, body.name.clone(), body.description.clone()) {
        Ok(info) => ok_json(serde_json::to_value(info).unwrap_or(json!({}))),
        Err(e) => internal(e),
    }
}

pub async fn delete_material(AxPath(id): AxPath<String>) -> Response {
    match material::delete_material(&id) {
        Ok(_) => ok_json(json!({"success": true})),
        Err(e) => internal(e),
    }
}

pub async fn material_tree(AxPath(id): AxPath<String>) -> Response {
    match material::tree(&id) {
        Ok(t) => ok_json(serde_json::to_value(t).unwrap_or(json!({}))),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderBody {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, rename = "parentPath")]
    pub parent_path: Option<String>,
}

pub async fn material_create_folder(AxPath(id): AxPath<String>, Json(body): Json<FolderBody>) -> Response {
    match material::create_folder(&id, body.name.as_deref().unwrap_or(""), body.parent_path.as_deref()) {
        Ok(path) => ok_json(json!({"path": path})),
        Err(e) => bad(&format!("{}", e)),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadQuery {
    #[serde(default, rename = "parentPath")]
    pub parent_path: Option<String>,
}

pub async fn material_upload(AxPath(id): AxPath<String>, Query(q): Query<UploadQuery>, mut multipart: Multipart) -> Response {
    let mut results = Vec::new();
    // 上传落点：query 优先，FormData 的 parentPath 字段兜底（前端走表单字段，此前被当文件处理且目录丢失）
    let mut parent = q.parent_path.clone();
    while let Ok(Some(field)) = multipart.next_field().await {
        match field.file_name() {
            Some(fname) => {
                let name = fname.to_string();
                let Ok(bytes) = field.bytes().await else { continue };
                match material::upload_file(&id, &name, &bytes, parent.as_deref()) {
                    Ok(info) => results.push(serde_json::to_value(info).unwrap_or(json!({"name": name, "ok": false}))),
                    Err(e) => results.push(json!({"name": name, "ok": false, "error": format!("{}", e)})),
                }
            }
            None => {
                if field.name() == Some("parentPath") {
                    if let Ok(text) = field.text().await {
                        if !text.trim().is_empty() {
                            parent = Some(text);
                        }
                    }
                }
            }
        }
    }
    ok_json(json!({"results": results}))
}

#[derive(Deserialize)]
pub struct MaterialPathQuery {
    #[serde(default)]
    pub path: Option<String>,
}

pub async fn material_read(AxPath(id): AxPath<String>, Query(q): Query<MaterialPathQuery>) -> Response {
    let Some(path) = q.path else { return bad("缺少 path") };
    match material::read_article(&id, &path) {
        Ok(a) => ok_json(serde_json::to_value(a).unwrap_or(json!({}))),
        Err(e) => internal(e),
    }
}

pub async fn material_create_article(AxPath(id): AxPath<String>, Json(body): Json<FolderBody>) -> Response {
    match material::create_article(&id, body.name.as_deref().unwrap_or(""), body.parent_path.as_deref()) {
        Ok(path) => ok_json(json!({"path": path})),
        Err(e) => bad(&format!("{}", e)),
    }
}

#[derive(Deserialize)]
pub struct WriteArticleBody {
    #[serde(default)]
    pub content: Option<String>,
}

pub async fn material_write(AxPath(id): AxPath<String>, Query(q): Query<MaterialPathQuery>, Json(body): Json<WriteArticleBody>) -> Response {
    let Some(path) = q.path else { return bad("缺少 path") };
    let Some(content) = body.content else { return bad("缺少 content") };
    match material::write_article(&id, &path, &content, "unknown") {
        Ok(_) => ok_json(json!({"success": true})),
        Err(e) => bad(&format!("{}", e)),
    }
}

#[derive(Deserialize)]
pub struct RenameNodeBody {
    #[serde(default)]
    pub name: Option<String>,
}

pub async fn material_rename(AxPath(id): AxPath<String>, Query(q): Query<MaterialPathQuery>, Json(body): Json<RenameNodeBody>) -> Response {
    let Some(path) = q.path else { return bad("缺少 path") };
    let Some(name) = body.name else { return bad("缺少 name") };
    match material::rename_node(&id, &path, &name) {
        Ok(new_path) => ok_json(json!({"success": true, "path": new_path})),
        Err(e) => bad(&format!("{}", e)),
    }
}

pub async fn material_delete_node(AxPath(id): AxPath<String>, Query(q): Query<MaterialPathQuery>) -> Response {
    let Some(path) = q.path else { return bad("缺少 path") };
    match material::delete_node(&id, &path) {
        Ok(_) => ok_json(json!({"success": true})),
        Err(e) => bad(&format!("{}", e)),
    }
}

pub async fn material_original(AxPath(id): AxPath<String>, Query(q): Query<MaterialPathQuery>) -> Response {
    let Some(path) = q.path else { return bad("缺少 path") };
    match material::original_path(&id, &path) {
        Ok(p) => {
            let bytes = match std::fs::read(&p) {
                Ok(b) => b,
                Err(e) => return bad(&format!("读取失败: {}", e)),
            };
            let mime = mime_guess::from_path(&p).first_or_octet_stream().to_string();
            let inline = p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("pdf")).unwrap_or(false);
            let disposition = if inline { "inline" } else { "attachment" };
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            (
                [
                    (header::CONTENT_TYPE, mime),
                    (
                        header::CONTENT_DISPOSITION,
                        format!("{}; filename=\"{}\"", disposition, name.replace('"', "")),
                    ),
                ],
                bytes,
            )
                .into_response()
        }
        Err(e) => internal(e),
    }
}

// ───────────────────────── memories ─────────────────────────

pub async fn list_memories() -> Response {
    // 单次读盘解析同时取 memories + scopes（PERF-02：此前两次整表加载）
    let (memories, project_scopes) = crate::service::longterm::list_json_and_scopes();
    ok_json(json!({
        "memories": memories,
        "projectScopes": project_scopes,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMemoryBody {
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub links: Option<Vec<Value>>,
}

pub async fn create_memory(Json(body): Json<CreateMemoryBody>) -> Response {
    let links = body
        .links
        .unwrap_or_default()
        .into_iter()
        .map(|l| crate::service::longterm::MemoryLink {
            to: l["to"].as_str().unwrap_or_default().to_string(),
            rel: l["rel"].as_str().unwrap_or_default().to_string(),
        })
        .collect();
    match crate::service::longterm::save(
        body.content.as_deref().unwrap_or(""),
        body.kind.as_deref().unwrap_or("project"),
        body.scope.as_deref(),
        body.source.as_deref(),
        links,
        service::current_workspace().as_deref(),
    ) {
        Ok(m) => ok_json(serde_json::to_value(m).unwrap_or(json!({}))),
        Err(e) => bad(&format!("{}", e)),
    }
}

pub async fn update_memory(AxPath(id): AxPath<String>, Json(body): Json<CreateMemoryBody>) -> Response {
    let links = body.links.map(|ls| {
        ls.into_iter()
            .map(|l| crate::service::longterm::MemoryLink {
                to: l["to"].as_str().unwrap_or_default().to_string(),
                rel: l["rel"].as_str().unwrap_or_default().to_string(),
            })
            .collect()
    });
    match crate::service::longterm::update(&id, body.content, body.kind, body.scope, links) {
        Ok(m) => ok_json(serde_json::to_value(m).unwrap_or(json!({}))),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
pub struct EnabledBody {
    #[serde(default)]
    pub enabled: bool,
}

pub async fn memory_enabled(AxPath(id): AxPath<String>, Json(body): Json<EnabledBody>) -> Response {
    match crate::service::longterm::set_enabled(&id, body.enabled) {
        Ok(m) => ok_json(serde_json::to_value(m).unwrap_or(json!({}))),
        Err(e) => internal(e),
    }
}

pub async fn delete_memory(AxPath(id): AxPath<String>) -> Response {
    match crate::service::longterm::delete(&id) {
        Ok(_) => ok_json(json!({"success": true})),
        Err(e) => internal(e),
    }
}

// ───────────────────────── schedules ─────────────────────────

pub async fn list_schedules() -> Response {
    ok_json(serde_json::to_value(crate::service::schedule::list()).unwrap_or(json!([])))
}

#[derive(Deserialize)]
pub struct CreateScheduleBody {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub cron: Option<String>,
    #[serde(default, rename = "cronText")]
    pub cron_text: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

pub async fn create_schedule(Json(body): Json<CreateScheduleBody>) -> Response {
    match crate::service::schedule::create(
        body.title,
        body.prompt.unwrap_or_default(),
        body.cron.unwrap_or_default(),
        body.cron_text,
    ) {
        Ok(def) => ok_json(serde_json::to_value(def).unwrap_or(json!({}))),
        Err(e) => bad(&format!("{}", e)),
    }
}

pub async fn update_schedule(AxPath(id): AxPath<String>, Json(body): Json<CreateScheduleBody>) -> Response {
    match crate::service::schedule::update(
        &id,
        body.enabled,
        body.cron.clone(),
        body.cron_text.clone(),
        body.title.clone(),
    ) {
        Ok(def) => ok_json(serde_json::to_value(def).unwrap_or(json!({}))),
        Err(e) => internal(e),
    }
}

pub async fn delete_schedule(AxPath(id): AxPath<String>) -> Response {
    match crate::service::schedule::delete(&id) {
        Ok(_) => ok_json(json!({"success": true})),
        Err(e) => internal(e),
    }
}

pub async fn run_schedule(AxPath(id): AxPath<String>) -> Response {
    match crate::service::schedule::trigger_now(&id) {
        Ok(_) => (StatusCode::ACCEPTED, Json(json!({"success": true}))).into_response(),
        Err(e) => {
            let msg = format!("{}", e);
            if msg == "BUSY" {
                busy("对话进行中，稍后再试")
            } else {
                bad(&msg)
            }
        }
    }
}
