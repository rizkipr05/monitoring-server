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

pub async fn list_db_containers(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;
    let containers = crate::services::db_inspector::list_database_containers(&state).await;
    Ok(Json(serde_json::json!({ "containers": containers })))
}

pub async fn inspect_db_container_schema(
    State(state): State<AppState>,
    Path((server_id, container)): Path<(i64, String)>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    match crate::services::db_inspector::inspect_container_schema(&state, server_id, &container).await {
        Ok(data) => Ok(Json(data)),
        Err(err) => Ok(Json(serde_json::json!({ "ok": false, "error": err }))),
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct CreateBackupReq {
    pub server_id: Option<i64>,
    pub container_name: Option<String>,
    pub db_name: Option<String>,
}

pub async fn create_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Option<Json<CreateBackupReq>>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let token = extract_bearer(&headers, None).ok_or((StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": "Unauthorized"}))))?;
    let claims = verify_user_token(&token, &state.jwt_secret).map_err(|s| (s, Json(serde_json::json!({"error": "Invalid token"}))))?;
    require_operator(&claims).map_err(|s| (s, Json(serde_json::json!({"error": "Operator role required"}))))?;

    let dir = std::path::Path::new("database/backups");
    std::fs::create_dir_all(dir).map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Failed to create backup dir"}))))?;

    let req = body.map(|b| b.0).unwrap_or_default();
    if let Some(cname) = req.container_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let sid = req.server_id.unwrap_or(1);
        let (filename, bytes) = crate::services::db_inspector::dump_container_database(
            &state,
            sid,
            cname,
            req.db_name.as_deref(),
        )
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": e}))))?;

        let dest = dir.join(&filename);
        let size_bytes = bytes.len();
        std::fs::write(&dest, &bytes).map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Failed to write backup file"}))))?;
        state.db.add_audit_log(&claims.email, "backup.create", &filename).await;
        return Ok(Json(serde_json::json!({ "ok": true, "name": filename, "size_bytes": size_bytes })));
    }

    let db_url = std::env::var("DATABASE_URL").unwrap_or_default();
    let filename = if db_url.starts_with("postgres") {
        let (fname, bytes) = if let Ok(pair) = crate::services::db_inspector::dump_container_database(&state, 1, "pulsenode-postgres", Some("pulsenode")).await {
            pair
        } else {
            let name = format!("pulsenode-pg-{}.sql", Utc::now().format("%Y%m%d-%H%M%S"));
            let out = tokio::process::Command::new("pg_dump")
                .arg(&db_url)
                .output()
                .await
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": format!("pg_dump gagal: {e}")}))))?;
            if !out.status.success() {
                return Err((StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": String::from_utf8_lossy(&out.stderr).to_string()}))));
            }
            (name, out.stdout)
        };
        let dest = dir.join(&fname);
        std::fs::write(&dest, &bytes).map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Write failed"}))))?;
        fname
    } else {
        let name = format!("pulsenode-{}.sqlite", Utc::now().format("%Y%m%d-%H%M%S"));
        let dest = dir.join(&name);
        std::fs::copy("database/database.sqlite", &dest).map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Copy failed"}))))?;
        name
    };

    state.db.add_audit_log(&claims.email, "backup.create", &filename).await;
    Ok(Json(serde_json::json!({ "ok": true, "name": filename })))
}

pub async fn view_backup(
    State(state): State<AppState>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;
    if name.contains('/') || name.contains("..") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let path = std::path::Path::new("database/backups").join(&name);
    let raw = std::fs::read_to_string(&path).map_err(|_| StatusCode::NOT_FOUND)?;
    let total_lines = raw.lines().count();
    let preview: String = raw.lines().take(350).collect::<Vec<_>>().join("\n");
    let truncated = total_lines > 350 || preview.len() < raw.len();
    Ok(Json(serde_json::json!({
        "ok": true,
        "name": name,
        "size_bytes": raw.len(),
        "total_lines": total_lines,
        "truncated": truncated,
        "content": preview,
    })))
}

pub async fn download_backup(
    State(state): State<AppState>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Result<(HeaderMap, Vec<u8>), StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;
    if name.contains('/') || name.contains("..") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let path = std::path::Path::new("database/backups").join(&name);
    let bytes = std::fs::read(&path).map_err(|_| StatusCode::NOT_FOUND)?;
    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static("application/sql; charset=utf-8"),
    );
    if let Ok(val) = axum::http::HeaderValue::from_str(&format!("attachment; filename=\"{name}\"")) {
        resp_headers.insert(axum::http::header::CONTENT_DISPOSITION, val);
    }
    Ok((resp_headers, bytes))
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
