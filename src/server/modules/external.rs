//! 外部插件端点（plugin-spec-v1）：安装（zip / git）、清单、启停、卸载。
//! 管理面不受门禁约束（门禁只罩被管理的能力路由）。

use axum::extract::{Multipart, Path as AxPath};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::server::api::{bad, internal, not_found, ok_json};
use crate::service::ext_plugins;
use crate::server::market;

/// Q2 · 后台接口：自持路由
pub fn routes() -> Router {
    Router::new()
        .route("/api/plugins/market", get(plugin_market))
        .route("/api/plugins/market/install", post(install_market))
        .route("/api/plugins/install/zip", post(install_zip))
        .route("/api/plugins/install/git", post(install_git))
        .route("/api/plugins/external", get(list_external))
        .route("/api/plugins/external/{id}/enable", post(enable_external))
        .route("/api/plugins/external/{id}/disable", post(disable_external))
        .route("/api/plugins/external/{id}", delete(uninstall_external))
        // 界面型插件静态资源：/plugin-ui/{id}/{*path}（停用即 404；防穿越）
        .route("/plugin-ui/{id}", get(serve_plugin_entry))
        .route("/plugin-ui/{id}/{*path}", get(serve_plugin_file_routed))
}

/// 界面型插件静态资源（plugin-spec-v1.1 ui 坑位）：/plugin-ui/{id}/{*path}
/// 停用的插件按「接口不存在」应答（卸载语义与能力坑位一致）；防穿越 + no-store。
async fn serve_plugin_file(id: String, rel: String, default_entry: bool) -> Response {
    if !ext_plugins::is_enabled(&id) {
        return crate::server::error_response(StatusCode::NOT_FOUND, "模块已停用", "MODULE_DISABLED");
    }
    let rel = rel.replace('\\', "/");
    if rel.is_empty() || rel.split('/').any(|seg| seg == ".." || seg.is_empty()) {
        return (StatusCode::BAD_REQUEST, "bad path").into_response();
    }
    let dir = ext_plugins::plugins_root().join(&id);
    let target = if default_entry {
        // 入口页：读 manifest 的 ui.entry
        match ext_plugins::manifest_of(&id) {
            Some(m) => match &m.ui {
                Some(ui) => dir.join(ui.entry.replace('\\', "/")),
                None => return not_found("该插件未声明界面"),
            },
            None => return not_found("外部插件不存在"),
        }
    } else {
        dir.join(&rel)
    };
    match tokio::fs::read(&target).await {
        Ok(bytes) => {
            let mime = mime_guess::from_path(&target).first_or_octet_stream().to_string();
            (
                [
                    (axum::http::header::CONTENT_TYPE, mime),
                    (axum::http::header::CACHE_CONTROL, "no-store".to_string()),
                ],
                bytes,
            )
                .into_response()
        }
        Err(_) => not_found("文件不存在"),
    }
}

/// GET /plugin-ui/{id}（入口页 = manifest.ui.entry）
async fn serve_plugin_entry(axum::extract::Path(id): axum::extract::Path<String>) -> Response {
    serve_plugin_file(id, "__entry__".into(), true).await
}

/// GET /plugin-ui/{id}/{*path}（静态资源）
async fn serve_plugin_file_routed(axum::extract::Path((id, path)): axum::extract::Path<(String, String)>) -> Response {
    serve_plugin_file(id, path, false).await
}

fn manifest_json(m: &ext_plugins::PluginManifest, dir: &std::path::Path) -> serde_json::Value {
    json!({
        "id": m.id,
        "name": m.name,
        "version": m.version,
        "description": m.description,
        "author": m.author,
        "type": m.kind,
        "mcp": m.mcp,
        "ui": m.ui,
        "dir": dir.to_string_lossy(),
    })
}

/// POST /api/plugins/install/zip（multipart 字段 file）
pub async fn install_zip(mut multipart: Multipart) -> Response {
    let mut bytes: Option<axum::body::Bytes> = None;
    while let Ok(Some(field)) = multipart.next_field().await {
        if field.name() == Some("file") {
            if let Ok(b) = field.bytes().await {
                bytes = Some(b);
            }
            break;
        }
    }
    let Some(bytes) = bytes else {
        return bad("缺少 zip 文件（multipart 字段 file）");
    };
    match ext_plugins::install_zip(&bytes) {
        Ok(m) => ok_json(json!({"success": true, "plugin": manifest_json(&m, &ext_plugins::plugins_root().join(&m.id))})),
        Err(e) => bad(&format!("{}", e)),
    }
}

async fn plugin_market() -> Response {
    match market::catalog("plugin").await {
        Ok(items) => ok_json(json!(items)),
        Err(e) => bad(&e.to_string()),
    }
}

async fn install_market(Json(sel): Json<market::Selection>) -> Response {
    let bytes = match market::package("plugin", 64 * 1024 * 1024, &sel).await {
        Ok(data) => data,
        Err(e) => return bad(&format!("下载插件失败：{e}")),
    };
    match tokio::task::spawn_blocking(move || {
        ext_plugins::install_market_zip(&bytes, &sel.id, &sel.version)
    }).await {
        Ok(Ok(m)) => ok_json(json!({"success":true,"id":m.id,"version":m.version})),
        Ok(Err(e)) => bad(&e.to_string()),
        Err(e) => internal(e.into()),
    }
}

#[derive(Deserialize)]
pub struct GitInstallBody {
    #[serde(default)]
    pub url: String,
}

/// POST /api/plugins/install/git（{url}）
pub async fn install_git(Json(body): Json<GitInstallBody>) -> Response {
    match ext_plugins::install_git(&body.url) {
        Ok(m) => ok_json(json!({"success": true, "plugin": manifest_json(&m, &ext_plugins::plugins_root().join(&m.id))})),
        Err(e) => bad(&format!("{}", e)),
    }
}

/// GET /api/plugins/external
pub async fn list_external() -> Response {
    let items: Vec<serde_json::Value> = ext_plugins::list()
        .into_iter()
        .map(|p| {
            let mut v = manifest_json(&p.manifest, &p.dir);
            v["enabled"] = json!(p.enabled);
            v
        })
        .collect();
    ok_json(json!({"success": true, "plugins": items}))
}

/// POST /api/plugins/external/{id}/enable | /disable（启停联动：按 faces 分派——
/// 工具面即时连接/终止 MCP 通道；界面面由前端注册表过滤（停用即入口与视图消失）。）
pub async fn enable_external(AxPath(id): AxPath<String>) -> Response {
    match ext_plugins::set_enabled(&id, true) {
        false => not_found("外部插件不存在"),
        true => match ext_plugins::manifest_of(&id) {
            // 工具面存在才需要连接 MCP 通道；纯界面型无通道可连，直接成功
            Some(m) if m.mcp.is_some() => match crate::service::chat::active().await {
                Some(s) => match s.ensure_plugin_client(&id).await {
                    Ok(_) => ok_json(json!({"success": true, "id": id, "enabled": true})),
                    Err(e) => bad(&format!("启用成功，但会话通道连接失败（新会话将自动生效）：{}", e)),
                },
                None => ok_json(json!({"success": true, "id": id, "enabled": true})),
            },
            _ => ok_json(json!({"success": true, "id": id, "enabled": true})),
        },
    }
}

pub async fn disable_external(AxPath(id): AxPath<String>) -> Response {
    match ext_plugins::set_enabled(&id, false) {
        false => not_found("外部插件不存在"),
        true => {
            if let Some(s) = crate::service::chat::active().await {
                s.close_plugin_clients(&id).await;
            }
            ok_json(json!({"success": true, "id": id, "enabled": false}))
        }
    }
}

/// DELETE /api/plugins/external/{id}（卸载：终止客户端 + 删目录 + 清状态）
pub async fn uninstall_external(AxPath(id): AxPath<String>) -> Response {
    if let Some(s) = crate::service::chat::active().await {
        s.close_plugin_clients(&id).await;
    }
    match ext_plugins::uninstall(&id) {
        Ok(_) => ok_json(json!({"success": true, "id": id})),
        Err(e) => internal(e),
    }
}
