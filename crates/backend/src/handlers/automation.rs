use crate::auth::{extract_bearer, require_admin, require_operator, verify_user_token};
use crate::services::container_runtime::is_container_runtime_available;
use crate::services::fleet_logic::compute_effective_status;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::Utc;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct CreateWebhookReq {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub wa_preset: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub on_container_down: Option<bool>,
    #[serde(default)]
    pub on_resource_high: Option<bool>,
    #[serde(default)]
    pub on_recovery: Option<bool>,
}

pub async fn list_diagnostics(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let servers = state.db.list_servers().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let reports = state.db.list_diagnostic_reports().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mapped_servers: Vec<serde_json::Value> = servers.iter().map(|s| {
        serde_json::json!({
            "id": s.id,
            "name": s.name,
            "hostname": s.hostname,
            "status": compute_effective_status(s.last_seen_at.as_deref(), 0),
        })
    }).collect();

    Ok(Json(serde_json::json!({ "servers": mapped_servers, "reports": reports })))
}

pub async fn run_troubleshooting(
    State(state): State<AppState>,
    Path(server_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    let server = state.db.find_server_by_id(server_id).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?.ok_or(StatusCode::NOT_FOUND)?;
    let agent_ws = state.has_agent(server_id).await;
    let docker_ok = is_container_runtime_available().await;
    let checks = state
        .db
        .run_server_diagnostics(&server, agent_ws, docker_ok, Some(claims.sub))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    state.db.add_audit_log(&claims.email, "diagnostics.run", &format!("Ran diagnostics on {}", server.name)).await;
    Ok(Json(serde_json::json!({ "server_id": server_id, "checks": checks })))
}

pub async fn environment_view(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let bind = std::env::var("AXUM_BIND").unwrap_or_else(|_| "127.0.0.1:8000".to_string());
    let db_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://pulsenode:pulsenode@127.0.0.1:5433/pulsenode".to_string());
    let interval = std::env::var("MONITOR_INTERVAL_SECS").unwrap_or_else(|_| "1".to_string());

    let masked_db = if db_url.starts_with("postgres") {
        "postgres://pulsenode:***@127.0.0.1:5433/pulsenode".to_string()
    } else {
        db_url
    };

    Ok(Json(serde_json::json!({
        "vars": [
            { "key": "BACKEND_ENGINE", "value": "Rust (Axum + Tokio + SQLx)", "scope": "runtime" },
            { "key": "AXUM_BIND", "value": bind, "scope": "server" },
            { "key": "DATABASE_URL", "value": masked_db, "scope": "postgresql" },
            { "key": "MONITOR_INTERVAL_SECS", "value": interval, "scope": "agent (1s real-time)" },
            { "key": "AXUM_JWT_SECRET", "value": "•••••••••••• (HMAC-SHA256)", "scope": "security" }
        ]
    })))
}

pub async fn list_alerts(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let channels = state.db.list_all_webhooks().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let alerts = state.db.list_all_alerts().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "channels": channels, "alerts": alerts })))
}

pub async fn resolve_alert(
    State(state): State<AppState>,
    Path(alert_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    let ok = state.db.resolve_alert(alert_id).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    state.db.add_audit_log(&claims.email, "alert.resolve", &format!("Resolved alert #{alert_id}")).await;
    Ok(Json(serde_json::json!({ "ok": ok })))
}

pub async fn create_notification(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateWebhookReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;

    let cfg = crate::db::ChannelConfig {
        target: req.target.trim().to_string(),
        wa_preset: req.wa_preset.unwrap_or_else(|| "generic".to_string()),
        api_key: req.api_key.unwrap_or_default().trim().to_string(),
        on_container_down: req.on_container_down.unwrap_or(true),
        on_resource_high: req.on_resource_high.unwrap_or(true),
        on_recovery: req.on_recovery.unwrap_or(true),
    };
    let id = state
        .db
        .create_webhook(req.name.trim(), req.kind.trim(), req.url.trim(), &cfg)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    state.db.add_audit_log(&claims.email, "webhook.create", req.name.trim()).await;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

pub async fn clear_resolved_alerts(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    let deleted = state.db.clear_resolved_alerts().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true, "deleted": deleted })))
}

pub async fn toggle_notification(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;

    state.db.toggle_webhook(id).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn test_notification(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    let target = state.db.get_webhook(id).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?.ok_or(StatusCode::NOT_FOUND)?;
    let text = crate::services::notifier::format_alert_message(
        "Test Node",
        "container:test-service",
        "critical",
        &format!("Test notifikasi WA/Alert untuk channel {}", target.name),
        false,
    );
    match crate::services::notifier::dispatch_notification(&state.http_client, &target, &text).await {
        Ok((status, snippet)) => {
            state.db.touch_webhook_triggered(target.id).await;
            Ok(Json(serde_json::json!({
                "ok": true,
                "status": status,
                "detail": if snippet.is_empty() { format!("Terkirim (HTTP {status})") } else { snippet },
            })))
        }
        Err(err) => Ok(Json(serde_json::json!({
            "ok": false,
            "detail": err,
        }))),
    }
}

pub async fn delete_notification(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;

    state.db.delete_webhook(id).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn list_backups(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let dir = std::path::Path::new("database/backups");
    let mut backups = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    let modified: chrono::DateTime<Utc> = meta.modified().unwrap_or_else(|_| std::time::SystemTime::now()).into();
                    backups.push(serde_json::json!({
                        "name": name,
                        "size_bytes": meta.len(),
                        "created_at": modified.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
                    }));
                }
            }
        }
    }
    Ok(Json(serde_json::json!({ "backups": backups })))
}

pub async fn create_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    let dir = std::path::Path::new("database/backups");
    std::fs::create_dir_all(dir).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let db_url = std::env::var("DATABASE_URL").unwrap_or_default();
    let filename = if db_url.starts_with("postgres") {
        let name = format!("pulsenode-pg-{}.sql", Utc::now().format("%Y%m%d-%H%M%S"));
        let dest = dir.join(&name);
        let out = tokio::process::Command::new("pg_dump")
            .arg(&db_url)
            .output()
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        if !out.status.success() {
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
        std::fs::write(&dest, &out.stdout).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        name
    } else {
        let name = format!("pulsenode-{}.sqlite", Utc::now().format("%Y%m%d-%H%M%S"));
        let dest = dir.join(&name);
        std::fs::copy("database/database.sqlite", &dest).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        name
    };

    state.db.add_audit_log(&claims.email, "backup.create", &filename).await;
    Ok(Json(serde_json::json!({ "ok": true, "name": filename })))
}

pub async fn delete_backup(
    State(state): State<AppState>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;

    if name.contains('/') || name.contains("..") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let _ = std::fs::remove_file(std::path::Path::new("database/backups").join(&name));
    Ok(Json(serde_json::json!({ "ok": true })))
}
