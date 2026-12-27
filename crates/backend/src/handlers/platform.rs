use crate::auth::{extract_bearer, require_admin, verify_user_token};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::Utc;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct CreateRegistryReq {
    pub name: String,
    pub url: String,
    pub username: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSettingsReq {
    pub cluster_name: String,
    pub stale_seconds: i64,
}

pub async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "pulsenode-rust",
        "timestamp": Utc::now().to_rfc3339(),
    }))
}

pub async fn list_registries(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;
    let registries = state.db.list_registries().await.unwrap_or_default();
    Ok(Json(serde_json::json!({ "registries": registries })))
}

pub async fn create_registry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateRegistryReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;
    let id = state
        .db
        .create_registry(req.name.trim(), req.url.trim(), req.username.as_deref().unwrap_or(""))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

pub async fn delete_registry(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;
    state.db.delete_registry(id).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn list_audit_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;
    let logs = state.db.list_audit_logs().await.unwrap_or_default();
    Ok(Json(serde_json::json!({ "logs": logs })))
}

pub async fn get_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;
    let cluster_name = state.db.get_setting("cluster_name", "pulsenode-fleet").await;
    let stale_seconds: i64 = state.db.get_setting("stale_seconds", "30").await.parse().unwrap_or(30);
    Ok(Json(serde_json::json!({ "cluster_name": cluster_name, "stale_seconds": stale_seconds })))
}

pub async fn save_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpdateSettingsReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;
    let _ = state.db.set_setting("cluster_name", &req.cluster_name).await;
    let _ = state.db.set_setting("stale_seconds", &req.stale_seconds.to_string()).await;
    Ok(Json(serde_json::json!({ "ok": true })))
}
