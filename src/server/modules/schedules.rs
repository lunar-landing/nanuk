//! 自动化模块（plugin-spec-v0）：id=schedules。契约：Q1 需要调度器心跳（核心 serve 进程常驻）；
//! Q2 提供导航项/整栏视图/API/任务执行器注册；Q3 收拾——管理接口随 Router 回收，
//! 调度器本体是核心件（边界划在「任务类型」，不划在「调度器」）。

use axum::extract::Path as AxPath;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::server::api::{bad, busy, internal, ok_json};

/// Q2 · 后台接口：自持路由（绝对路径，与既有线上一致）
pub fn routes() -> Router {
    Router::new()
        .route("/api/schedules", get(list_schedules).post(create_schedule))
        .route("/api/schedules/{id}", put(update_schedule).delete(delete_schedule))
        .route("/api/schedules/{id}/run", post(run_schedule))
}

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
