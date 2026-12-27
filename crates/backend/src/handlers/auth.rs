use crate::auth::{
    extract_bearer, hash_password, issue_user_token, require_admin, verify_password,
    verify_user_token,
};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct LoginReq {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct RegisterReq {
    pub name: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateUserReq {
    pub name: String,
    pub email: String,
    pub password: String,
    pub role: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateUserReq {
    pub role: String,
    pub is_active: bool,
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let user = state
        .db
        .find_user_by_email(req.email.trim())
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Database error"}))))?
        .ok_or_else(|| (StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": "Invalid credentials"}))))?;

    if !user.is_active || !verify_password(&req.password, &user.password) {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": "Invalid credentials or inactive account"})),
        ));
    }

    let token = issue_user_token(user.id, &user.email, &user.name, &user.role, &state.jwt_secret)
        .map_err(|s| (s, Json(serde_json::json!({"error": "Token error"}))))?;

    state.db.add_audit_log(&user.email, "auth.login", "Signed in via Rust web service").await;

    Ok(Json(serde_json::json!({
        "token": token,
        "user": { "id": user.id, "name": user.name, "email": user.email, "role": user.role }
    })))
}

pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    if state
        .db
        .find_user_by_email(req.email.trim())
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "DB error"}))))?
        .is_some()
    {
        return Err((StatusCode::CONFLICT, Json(serde_json::json!({"error": "Email already registered"}))));
    }

    let hash = hash_password(&req.password)
        .map_err(|s| (s, Json(serde_json::json!({"error": "Hash error"}))))?;

    let existing = state.db.list_users().await.unwrap_or_default();
    let role = if existing.is_empty() { "admin" } else { "viewer" };

    let uid = state
        .db
        .create_user(req.name.trim(), req.email.trim(), &hash, role)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Create failed"}))))?;

    let token = issue_user_token(uid, req.email.trim(), req.name.trim(), role, &state.jwt_secret)
        .map_err(|s| (s, Json(serde_json::json!({"error": "Token error"}))))?;

    state.db.add_audit_log(req.email.trim(), "auth.register", &format!("Registered as {role}")).await;

    Ok(Json(serde_json::json!({
        "token": token,
        "user": { "id": uid, "name": req.name.trim(), "email": req.email.trim(), "role": role }
    })))
}

pub async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    Ok(Json(serde_json::json!({
        "user": { "id": claims.sub, "name": claims.name, "email": claims.email, "role": claims.role }
    })))
}

pub async fn list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;
    let users = state.db.list_users().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "users": users })))
}

pub async fn create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateUserReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;

    let hash = hash_password(&req.password)?;
    let id = state
        .db
        .create_user(req.name.trim(), req.email.trim(), &hash, req.role.trim())
        .await
        .map_err(|_| StatusCode::CONFLICT)?;
    state.db.add_audit_log(&claims.email, "user.create", req.email.trim()).await;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

pub async fn update_user(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Json(req): Json<UpdateUserReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;

    state.db.update_user_role(id, &req.role, req.is_active).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    state.db.add_audit_log(&claims.email, "user.update", &format!("Updated user #{id} -> {}", req.role)).await;
    Ok(Json(serde_json::json!({ "ok": true })))
}
