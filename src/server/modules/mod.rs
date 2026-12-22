//! 模块与插件装配（plugin-spec-v0）：核心只留坑位，功能皆插件。
//! 契约三句话：Q1 我需要什么（requires，缺失不装配）/ Q2 我提供什么（四坑位：导航、整栏视图、
//! 后台接口、模型工具）/ Q3 我怎么收拾（路由随 Router 撤销即回收，不残留）。
//! v0 = 内置模块整形：合并即装配（merge_into），模型工具坑位预留（登记名字，暂无真实工具接入）。

pub mod external;
pub mod materials;
pub mod needsme;
pub mod schedules;

use axum::extract::Request;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

use crate::server::api::{not_found, ok_json};

/// 单个模块的装配定义（四坑位声明 + 自持路由）
pub struct ModuleDef {
    /// 模块标识（= 存储命名空间；路由沿用既有线上路径）
    pub id: &'static str,
    /// Q1 需要：依赖的核心服务名；缺失即不装配（v0 核心服务随 serve 常驻，均为满足态）
    pub requires: &'static [&'static str],
    /// Q2 提供 · 后台接口（自持路由，绝对路径）
    pub routes: Router,
    /// Q2 提供 · 后台接口清单（自省用；Router 自身不可枚举）
    pub routes_list: &'static [&'static str],
    /// Q2 提供 · 模型工具（坑位预留：登记名字；真实工具接入待拍板，v0 全空）
    pub tools: &'static [&'static str],
    /// Q2 提供 · 导航坑位（前端注册表渲染，此处供 /api/modules 自省）
    pub nav: bool,
}

/// 全部内置模块登记表（唯一装配点：新增模块在此加一行）
pub fn builtin_modules() -> Vec<ModuleDef> {
    vec![
        ModuleDef {
            id: "materials",
            requires: &[],
            routes: materials::routes(),
            routes_list: &[
                "/api/materials",
                "/api/materials/{id}",
                "/api/materials/{id}/tree",
                "/api/materials/{id}/folders",
                "/api/materials/{id}/files",
                "/api/materials/{id}/article",
                "/api/materials/{id}/node",
                "/api/materials/{id}/original",
            ],
            tools: &[],
            nav: true,
        },
        ModuleDef {
            id: "schedules",
            requires: &["scheduler-heartbeat"],
            routes: schedules::routes(),
            routes_list: &[
                "/api/schedules",
                "/api/schedules/{id}",
                "/api/schedules/{id}/run",
            ],
            tools: &[],
            nav: true,
        },
        ModuleDef {
            id: "needsme",
            requires: &["interaction-ledger"],
            routes: needsme::routes(),
            routes_list: &["/api/chat/needs-me"],
            tools: &[],
            nav: true,
        },
    ]
}

/// id 是否为内置模块（外部插件安装时防撞、门禁归属分派用）
pub fn is_builtin(id: &str) -> bool {
    builtin_modules().iter().any(|m| m.id == id)
}

// ───────────────────────── 运行时装卸（不停机） ─────────────────────────
// 停用集持久化在 ~/.nanuk/plugins.json（{"disabled":["id"...]}）；启动懒加载，
// 启停接口即时改写。装配不重建路由——每条模块路由挂一层门禁：停用即 404，
// 接口、导航、视图三层同时消失，语义等同卸载；重新启用即恢复，全程无重启。

static DISABLED: OnceLock<RwLock<HashSet<String>>> = OnceLock::new();

fn disabled() -> &'static RwLock<HashSet<String>> {
    DISABLED.get_or_init(|| RwLock::new(load_disabled_shared()))
}

fn plugins_file() -> PathBuf {
    crate::config::nanuk_home().join("plugins.json")
}

/// 停用集读取（plugins.json {"disabled":[id...]}；内置模块与外部插件共用）
pub fn load_disabled_shared() -> HashSet<String> {
    std::fs::read_to_string(plugins_file())
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| {
            v.get("disabled")
                .and_then(|d| d.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        })
        .unwrap_or_default()
}

/// 停用集写盘
pub fn save_disabled_shared(set: &HashSet<String>) {
    let arr: Vec<&String> = set.iter().collect();
    let body = json!({ "disabled": arr });
    if let Ok(s) = serde_json::to_string_pretty(&body) {
        let _ = std::fs::write(plugins_file(), s);
    }
}

/// 模块当前是否启用（路由门禁与自省共用）
pub fn is_enabled(id: &str) -> bool {
    !disabled().read().map(|s| s.contains(id)).unwrap_or(false)
}

/// 启停一个模块并持久化；未知 id 返回 false
pub fn set_enabled(id: &str, on: bool) -> bool {
    if !builtin_modules().iter().any(|m| m.id == id) {
        return false;
    }
    {
        let mut set = disabled().write().expect("modules lock");
        if on {
            set.remove(id);
        } else {
            set.insert(id.to_string());
        }
        crate::server::modules::save_disabled_shared(&set);
    }
    true
}

/// 坑位门禁：停用的模块，其全部路由按「接口不存在」应答（卸载语义）
async fn gate(id: &'static str, req: Request, next: Next) -> Response {
    if !is_enabled(id) {
        return crate::server::error_response(StatusCode::NOT_FOUND, "模块已停用", "MODULE_DISABLED");
    }
    next.run(req).await
}

/// 装配：把全部模块路由合并进主路由（合并即挂载；从登记表移除即卸载 = Q3 收拾）
pub fn merge_into(router: Router) -> Router {
    builtin_modules().into_iter().fold(router, |acc, m| {
        let id = m.id;
        acc.merge(m.routes.layer(axum::middleware::from_fn(move |req, next| gate(id, req, next))))
    })
}

/// Q1 校验（v0：核心服务随 serve 启动常驻，无条件失败场景；动态插件阶段才需要真检）
fn requires_ok(_requires: &[&str]) -> bool {
    true
}

/// /api/modules 自省：装了什么、各坑位生效情况（排障入口：装了没生效 ≠ 生效）
pub fn inventory() -> Value {
    let modules: Vec<Value> = builtin_modules()
        .into_iter()
        .map(|m| {
            json!({
                "id": m.id,
                "requires": m.requires,
                "requiresOk": requires_ok(m.requires),
                "enabled": is_enabled(m.id),
                "nav": m.nav,
                "routes": m.routes_list,
                "tools": m.tools,
            })
        })
        .collect();
    json!({"success": true, "modules": modules})
}

/// GET /api/modules（自省端点）
pub async fn list_modules() -> Response {
    (StatusCode::OK, Json(inventory())).into_response()
}

/// POST /api/modules/{id}/enable（运行时装载，即时生效，持久化到 plugins.json）
pub async fn enable_module(axum::extract::Path(id): axum::extract::Path<String>) -> Response {
    match set_enabled(&id, true) {
        true => ok_json(json!({"success": true, "id": id, "enabled": true})),
        false => not_found("模块不存在"),
    }
}

/// POST /api/modules/{id}/disable（运行时卸载，即时生效，持久化到 plugins.json）
pub async fn disable_module(axum::extract::Path(id): axum::extract::Path<String>) -> Response {
    match set_enabled(&id, false) {
        true => ok_json(json!({"success": true, "id": id, "enabled": false})),
        false => not_found("模块不存在"),
    }
}
