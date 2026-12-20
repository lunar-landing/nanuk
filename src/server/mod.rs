//! axum 服务（serve 形态本体；桌面/TUI/CLI 进程内嵌或经 ServeClient 共用）。
//! 60 REST 端点 + SSE 双通道 + 静态资源（ui/dist）；默认仅绑定本机回环，`--lan` 显式开放局域网。

use anyhow::Result;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use futures::StreamExt;
use serde_json::{json, Value};
use std::convert::Infallible;

use crate::service;

pub mod api;

/// 前端资源内嵌（ui/dist 编进二进制）：release 构建自包含，别人机器上单 exe 即可出界面；
/// debug 构建按 rust-embed 默认行为运行时读盘，前端迭代无需重编。
#[derive(rust_embed::RustEmbed)]
#[folder = "ui/dist"]
struct EmbeddedUi;

/// 静态资源根（ui/dist）：从 exe 目录与 cwd 逐级向上查找（桌面壳工作目录层级不同也能命中）
pub fn static_root() -> std::path::PathBuf {
    let mut bases: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            bases.push(d.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        bases.push(cwd);
    }
    for base in bases {
        let mut dir = Some(base.as_path());
        while let Some(d) = dir {
            let cand = d.join("ui").join("dist");
            if cand.is_dir() {
                return cand;
            }
            dir = d.parent();
        }
    }
    std::env::current_dir().unwrap_or_default().join("ui/dist")
}

async fn serve_index() -> Response {
    let index = static_root().join("index.html");
    // 磁盘优先：仓库内开发流不变（npm build + 刷新即生效）
    if let Ok(bytes) = tokio::fs::read(&index).await {
        // no-store：index.html 引用带哈希的 bundle，被缓存会钉死旧版前端（刷新拿不到新构建）
        return (
            [(axum::http::header::CACHE_CONTROL, "no-store")],
            Html(String::from_utf8_lossy(&bytes).to_string()),
        )
            .into_response();
    }
    // 磁盘未命中 → 内嵌资源（发行版 exe 自包含，新机器无仓库也能出界面）
    if let Some(file) = EmbeddedUi::get("index.html") {
        return (
            [(axum::http::header::CACHE_CONTROL, "no-store")],
            Html(String::from_utf8_lossy(&file.data).to_string()),
        )
            .into_response();
    }
    (
        StatusCode::OK,
        Html("<h1>Nanuk</h1><p>前端未构建：请先在 ui/ 下执行 npm run build。</p>".to_string()),
    )
        .into_response()
}

async fn serve_static(axum::extract::Path(path): axum::extract::Path<String>) -> Response {
    // 防穿越
    let rel = path.replace('\\', "/");
    // API 前缀不回退 index：未知接口路径保持 404 语义（前端拿 HTML 当 JSON 解析会吞掉真实错误）
    if rel == "api" || rel.starts_with("api/") {
        return error_response(StatusCode::NOT_FOUND, "接口不存在", "NOT_FOUND");
    }
    if rel.split('/').any(|s| s == "..") {
        return (StatusCode::BAD_REQUEST, "bad path").into_response();
    }
    let root = static_root();
    let full = root.join(&rel);
    match tokio::fs::read(&full).await {
        Ok(bytes) => {
            let mime = mime_guess::from_path(&full).first_or_octet_stream();
            // 本地工具服务端，缓存零收益：一律 no-store，保证每次加载都拿最新构建
            (
                [
                    (axum::http::header::CONTENT_TYPE, mime.as_ref().to_string()),
                    (axum::http::header::CACHE_CONTROL, "no-store".to_string()),
                ],
                bytes,
            )
                .into_response()
        }
        Err(_) => {
            // 磁盘未命中 → 内嵌资源精确命中（发行版自包含）；仍未命中 → SPA 回退 index
            match EmbeddedUi::get(&rel) {
                Some(file) => {
                    let mime = mime_guess::from_path(&rel).first_or_octet_stream();
                    (
                        [
                            (axum::http::header::CONTENT_TYPE, mime.as_ref().to_string()),
                            (axum::http::header::CACHE_CONTROL, "no-store".to_string()),
                        ],
                        file.data,
                    )
                        .into_response()
                }
                None => serve_index().await,
            }
        }
    }
}

/// 活体探活端点（ServeManager.alive 语义）
async fn ping() -> Json<Value> {
    Json(json!({"ok": true}))
}

pub fn build_router() -> Router {
    Router::new()
        // chat
        .route("/api/chat/sessions", post(api::create_session).get(api::list_sessions))
        .route("/api/chat/sessions/{id}", get(api::get_session).delete(api::delete_session))
        .route("/api/chat/sessions/{id}/messages", get(api::get_messages))
        .route("/api/chat/sessions/{id}/bind", post(api::bind_session))
        .route("/api/chat/sessions/{id}/title", put(api::rename_session))
        .route("/api/chat/sessions/{id}/archive", post(api::archive_session))
        .route("/api/chat/sessions/archive-unbound", post(api::archive_unbound_sessions))
        .route("/api/chat/sessions/{id}/unarchive", post(api::unarchive_session))
        .route("/api/chat/archived", get(api::archived_list))
        .route("/api/chat/context", get(api::chat_context))
        .route("/api/chat/stats/tokens", get(api::chat_token_stats))
        .route("/api/usage", get(api::get_usage))
        .route("/api/chat/tools", get(api::chat_tools))
        .route("/api/chat/stream", get(api::stream_get).post(api::stream_post))
        .route("/api/chat/stop", post(api::chat_stop))
        .route("/api/chat/busy", get(api::chat_busy))
        .route("/api/chat/sessions/{id}/truncate", post(api::truncate_messages))
        .route("/api/chat/sessions/{id}/compact", post(api::compact_session))
        .route("/api/chat/sessions/{id}/summaries", get(api::list_summaries))
        .route("/api/chat/needs-me", get(api::needs_me_list))
        .route("/api/config/files/exists", post(api::files_exist))
        .route("/api/chat/interact", post(api::chat_interact))
        // config
        .route("/api/config", get(api::get_config).put(api::put_config))
        .route("/api/providers/test", post(api::test_provider))
        .route("/api/config/agent-md", get(api::get_agent_md).put(api::put_agent_md))
        .route("/api/config/model", get(api::get_model))
        .route("/api/config/mcp", get(api::get_mcp))
        .route("/api/config/tools", get(api::config_tools))
        .route("/api/config/workspace", get(api::config_workspace))
        .route("/api/config/files", get(api::config_files))
        .route("/api/config/file", get(api::config_file))
        .route("/api/config/file/raw", get(api::config_file_raw))
        .route("/api/config/file/reveal", post(api::config_file_reveal))
        .route("/api/config/file/open", post(api::config_file_open))
        .route("/api/config/skills", get(api::list_skills))
        .route("/api/config/skills/market/search", get(api::skills_market_search))
        .route("/api/config/skills/market/install", post(api::skills_market_install))
        .route("/api/config/skills/{name}/reveal", post(api::skill_reveal))
        .route("/api/config/skills/{name}", delete(api::delete_skill))
        .route("/api/config/skills/{dir}/detail", get(api::skill_detail))
        // workspace
        .route("/api/workspace", get(api::workspace_info))
        .route("/api/workspace/browse", get(api::workspace_browse))
        .route("/api/workspace/switch", post(api::workspace_switch))
        .route("/api/workspace/archive", post(api::archive_workspace))
        .route("/api/workspace/unarchive", post(api::unarchive_workspace))
        .route("/api/workspace/pin", post(api::pin_workspace))
        .route("/api/workspace/pins", get(api::pinned_workspaces))
        // attachments
        .route("/api/attachments", post(api::upload_attachment))
        .route("/api/attachments/{sid}/file/{filename}", get(api::attachment_file))
        .route("/api/attachments/{id}", get(api::attachment_info))
        // materials
        .route("/api/materials", get(api::list_materials).post(api::create_material))
        .route("/api/materials/{id}", patch(api::patch_material).delete(api::delete_material))
        .route("/api/materials/{id}/tree", get(api::material_tree))
        .route("/api/materials/{id}/folders", post(api::material_create_folder))
        .route("/api/materials/{id}/files", post(api::material_upload))
        .route("/api/materials/{id}/article", get(api::material_read).post(api::material_create_article).put(api::material_write))
        .route("/api/materials/{id}/node", patch(api::material_rename).delete(api::material_delete_node))
        .route("/api/materials/{id}/original", get(api::material_original))
        // memories
        .route("/api/memories", get(api::list_memories).post(api::create_memory))
        .route("/api/memories/{id}", put(api::update_memory).delete(api::delete_memory))
        .route("/api/memories/{id}/enabled", patch(api::memory_enabled))
        // schedules
        .route("/api/schedules", get(api::list_schedules).post(api::create_schedule))
        .route("/api/schedules/{id}", put(api::update_schedule).delete(api::delete_schedule))
        .route("/api/schedules/{id}/run", post(api::run_schedule))
        // 静态
        .route("/", get(serve_index))
        .route("/ping", get(ping))
        .route("/{*path}", get(serve_static))
        .layer(DefaultBodyLimit::max(26 * 1024 * 1024))
}

/// 启动 serve（阻塞；对齐 WebApplication.start：打印横幅 + 常驻）
/// bind_lan=false 默认仅绑定 127.0.0.1（安全三件套：不再全网卡暴露）；--lan 显式开放局域网
pub async fn start(workspace: Option<std::path::PathBuf>, port: u16, bind_lan: bool) -> Result<()> {
    // 存量会话用量回补（后台线程，不阻塞启动；stamp 单工人 + (session,ts) 去重防重复记账）
    std::thread::spawn(|| match crate::service::chat::backfill_usage_ledger() {
        Ok(0) => {}
        Ok(n) => println!("[usage] 已回补存量会话用量 {n} 条"),
        Err(e) => eprintln!("[usage] 回补失败: {e}"),
    });
    // 最近工作区静默复用；无则空启动由页面选择
    let ws = workspace.or_else(crate::config::latest_valid);
    service::chat::set_startup_workspace(ws).await;
    service::schedule::start_scheduler();

    let addr = std::net::SocketAddr::from((if bind_lan { [0, 0, 0, 0] } else { [127, 0, 0, 1] }, port));
    println!("正在启动 serve 服务...");
    println!("Workspace: {}", service::current_workspace().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "未指定（请在页面中选择）".into()));
    println!("端口: {}", port);
    println!("绑定: {} {}", addr.ip(), if bind_lan { "(局域网可达)" } else { "(仅本机;--lan 开放局域网)" });
    println!();
    println!("Nanuk 已启动：http://localhost:{}", port);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, build_router()).await?;
    Ok(())
}

// ───────────────────────── SSE 组装 ─────────────────────────

/// 将 agent 流帧转为 SSE 事件流（契约核心：data:<JSON>\n\n、[DONE]、发生错误:）
/// side effect：每帧喂宠物气泡实时缓冲（思考/回答尾部，按会话隔离）
pub fn frames_to_sse(
    rx: tokio::sync::mpsc::UnboundedReceiver<crate::agent::StreamFrame>,
    sid: String,
) -> Sse<impl futures::Stream<Item = Result<Event, Infallible>>> {
    Sse::new(frame_data_stream(rx, sid).map(|d| Ok(Event::default().data(d))))
        .keep_alive(KeepAlive::default())
}

/// 帧流 → 事件 data 字符串流。不变量：全局恰一个 [DONE]——
/// 正常收尾由 chain 统一补，Fatal 只发「发生错误:」不再自带 [DONE]
/// （旧实现 Fatal 分支自带 + chain 再补 = 客户端收到双 [DONE]，BUG-01）
fn frame_data_stream(
    rx: tokio::sync::mpsc::UnboundedReceiver<crate::agent::StreamFrame>,
    sid: String,
) -> impl futures::Stream<Item = String> {
    let stream = tokio_stream::wrappers::UnboundedReceiverStream::new(rx);
    let mapped = stream.flat_map(move |frame| {
        let events: Vec<String> = match frame {
            crate::agent::StreamFrame::Frame(r) => {
                if r.response_type == "answer_delta" {
                    if let Some(a) = &r.answer {
                        crate::service::live_push(&sid, "answer", a);
                    }
                } else if r.response_type == "reasoning_delta" {
                    if let Some(rc) = &r.reasoning_content {
                        crate::service::live_push(&sid, "reasoning", rc);
                    }
                }
                vec![serde_json::to_string(&r).unwrap_or_default()]
            }
            crate::agent::StreamFrame::Fatal(msg) => {
                crate::service::live_clear(&sid);
                vec![format!("发生错误: {}", msg)]
            }
        };
        futures::stream::iter(events)
    });
    mapped.chain(futures::stream::iter(vec!["[DONE]".to_string()]))
}

/// 统一错误响应：{message, code}（前端 ApiError 依赖 BUSY/NOT_FOUND 语义）
pub fn error_response(status: StatusCode, message: &str, code: &str) -> Response {
    (status, Json(json!({"success": false, "message": message, "code": code}))).into_response()
}

/// 400 快捷
pub fn bad_request(message: &str) -> Response {
    error_response(StatusCode::BAD_REQUEST, message, "BAD_REQUEST")
}

/// Range 请求解析（bytes=start-end）
pub fn parse_range(headers: &HeaderMap, total: u64) -> Option<(u64, u64)> {
    let range = headers.get(axum::http::header::RANGE)?.to_str().ok()?;
    let spec = range.strip_prefix("bytes=")?;
    let (start_s, end_s) = spec.split_once('-')?;
    let start: u64 = if start_s.is_empty() {
        // bytes=-N 后缀
        let n: u64 = end_s.parse().ok()?;
        total.saturating_sub(n)
    } else {
        start_s.parse().ok()?
    };
    let end: u64 = if end_s.is_empty() {
        total.saturating_sub(1)
    } else {
        end_s.parse().unwrap_or(total.saturating_sub(1)).min(total.saturating_sub(1))
    };
    if start >= total {
        return None;
    }
    Some((start, end))
}

#[cfg(test)]
mod sse_tests {
    use super::frame_data_stream;
    use crate::agent::StreamFrame;

    fn run(frames: Vec<StreamFrame>) -> Vec<String> {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        for f in frames {
            tx.send(f).unwrap();
        }
        drop(tx);
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async move {
                use futures::StreamExt;
                frame_data_stream(rx, "test-sid".into())
                    .collect::<Vec<_>>()
                    .await
            })
    }

    /// BUG-01 回归锁：Fatal 路径全局恰一个 [DONE]（旧实现 Fatal 自带 + chain 补 = 两个）
    #[test]
    fn fatal_emits_exactly_one_done() {
        let out = run(vec![StreamFrame::Fatal("模型连接失败".into())]);
        assert_eq!(
            out,
            vec!["发生错误: 模型连接失败".to_string(), "[DONE]".to_string()]
        );
    }

    /// 空流也必须以恰一个 [DONE] 收尾（chain 兜底语义）
    #[test]
    fn empty_stream_still_ends_with_single_done() {
        let out = run(vec![]);
        assert_eq!(out, vec!["[DONE]".to_string()]);
    }
}
