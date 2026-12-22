//! 资料库模块（plugin-spec-v0 试点）：id=materials，全套自持（存储 ~/.nanuk/materials/ + 转换管线）。
//! 契约：Q1 需要无外部依赖；Q2 提供导航项/整栏视图//api/materials/模型工具坑位（预留）；
//! Q3 收拾——路由随 Router 撤销即回收，不残留。

use axum::extract::{Multipart, Path as AxPath, Query};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::server::api::{bad, internal, ok_json};
use crate::service::material;

/// Q2 · 后台接口：自持路由（绝对路径，与既有线上一致）
pub fn routes() -> Router {
    Router::new()
        .route("/api/materials", get(list_materials).post(create_material))
        .route("/api/materials/{id}", patch(patch_material).delete(delete_material))
        .route("/api/materials/{id}/tree", get(material_tree))
        .route("/api/materials/{id}/folders", post(material_create_folder))
        .route("/api/materials/{id}/files", post(material_upload))
        .route("/api/materials/{id}/article", get(material_read).post(material_create_article).put(material_write))
        .route("/api/materials/{id}/node", patch(material_rename).delete(material_delete_node))
        .route("/api/materials/{id}/original", get(material_original))
}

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
