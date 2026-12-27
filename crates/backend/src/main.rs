mod auth;
mod containers;
mod db;
mod state;
mod ws;

use crate::auth::{
    extract_bearer, hash_password, issue_user_token, require_admin, require_operator, sha256_hex,
    verify_password, verify_user_token,
};
use crate::containers::{
    fetch_local_container_logs, is_container_runtime_available, list_local_containers,
    run_local_container_action,
};
use crate::db::DbPool;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use chrono::Utc;
use pulsenode_shared::{AgentRpcRequest, AgentRpcResponse, TelemetryPayload, WsBroadcastEvent};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use tokio::process::Command;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct ContainerQuery {
    runtime: Option<String>,
    tail: Option<usize>,
    q: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LoginReq {
    email: String,
    password: String,
}

#[derive(Debug, Deserialize)]
struct RegisterReq {
    name: String,
    email: String,
    password: String,
}

#[derive(Debug, Deserialize)]
struct CreateServerReq {
    name: String,
    cpu_warning_threshold: Option<f64>,
    memory_warning_threshold: Option<f64>,
    disk_warning_threshold: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct CreateUserReq {
    name: String,
    email: String,
    password: String,
    role: String,
}

#[derive(Debug, Deserialize)]
struct UpdateUserReq {
    role: String,
    is_active: bool,
}

#[derive(Debug, Deserialize)]
struct CreateWebhookReq {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    url: String,
}

#[derive(Debug, Deserialize)]
struct CreateProxyReq {
    domain: String,
    upstream: String,
    tls: bool,
}

#[derive(Debug, Deserialize)]
struct CreateRegistryReq {
    name: String,
    url: String,
    username: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DeployTemplateReq {
    template_id: String,
}

#[derive(Debug, Deserialize)]
struct UpdateSettingsReq {
    cluster_name: String,
    stale_seconds: i64,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "pulsenode_backend=info".into()),
        )
        .init();

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://database/database.sqlite".to_string());
    let bind_addr: SocketAddr = std::env::var("AXUM_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8000".to_string())
        .parse()?;
    let jwt_secret = std::env::var("AXUM_JWT_SECRET")
        .unwrap_or_else(|_| "pulsenode-shared-secret-change-me".to_string());

    let db = DbPool::connect(&database_url).await?;
    db.seed_defaults().await?;
    let state = AppState::new(db, jwt_secret);

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let spa_service = ServeDir::new("frontend/dist")
        .not_found_service(ServeFile::new("frontend/dist/index.html"));

    let app = Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/auth/login", post(auth_login))
        .route("/api/v1/auth/register", post(auth_register))
        .route("/api/v1/auth/me", get(auth_me))
        .route("/api/v1/ingest", post(ingest_telemetry))
        .route("/api/v1/overview", get(overview))
        .route("/api/v1/resources", get(resources_view))
        .route("/api/v1/containers", get(list_all_containers))
        .route("/api/v1/stacks", get(list_stacks))
        .route("/api/v1/templates", get(list_templates))
        .route("/api/v1/templates/deploy", post(deploy_template))
        .route("/api/v1/topology", get(topology_view))
        .route("/api/v1/proxy", get(list_proxy).post(create_proxy))
        .route("/api/v1/proxy/{id}", delete(delete_proxy))
        .route("/api/v1/servers", post(create_server))
        .route("/api/v1/servers/{id}", get(server_detail).delete(delete_server))
        .route("/api/v1/servers/{id}/containers", get(list_server_containers))
        .route("/api/v1/servers/{id}/containers/{cid}/{action}", post(container_action))
        .route("/api/v1/servers/{id}/containers/{cid}/logs", get(container_logs))
        .route("/api/v1/servers/{id}/troubleshoot", post(run_troubleshooting))
        .route("/api/v1/diagnostics", get(list_diagnostics))
        .route("/api/v1/environment", get(environment_view))
        .route("/api/v1/alerts", get(list_alerts))
        .route("/api/v1/alerts/{id}/resolve", post(resolve_alert))
        .route("/api/v1/notifications", post(create_notification))
        .route("/api/v1/notifications/{id}/toggle", post(toggle_notification))
        .route("/api/v1/notifications/{id}/test", post(test_notification))
        .route("/api/v1/notifications/{id}", delete(delete_notification))
        .route("/api/v1/backups", get(list_backups).post(create_backup))
        .route("/api/v1/backups/{name}", delete(delete_backup))
        .route("/api/v1/users", get(list_users).post(create_user))
        .route("/api/v1/users/{id}", patch(update_user))
        .route("/api/v1/registries", get(list_registries).post(create_registry))
        .route("/api/v1/registries/{id}", delete(delete_registry))
        .route("/api/v1/audit-logs", get(list_audit_logs))
        .route("/api/v1/settings", get(get_settings).post(save_settings))
        .route("/ws/telemetry", get(ws::ws_telemetry))
        .route("/ws/agent", get(ws::ws_agent))
        .route("/ws/terminal/{id}", get(ws::ws_terminal))
        .route("/ws/containers/{id}/{cid}/logs", get(ws::ws_container_logs))
        .fallback_service(spa_service)
        .layer(cors)
        .with_state(state);

    tracing::info!("PulseNode Rust Axum server listening on http://{bind_addr}");
    let listener = tokio::net::TcpListener::bind(bind_addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "pulsenode-rust",
        "timestamp": Utc::now().to_rfc3339(),
    }))
}

async fn auth_login(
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

    state.db.add_audit_log(&user.email, "auth.login", "Signed in via Rust backend").await;

    Ok(Json(serde_json::json!({
        "token": token,
        "user": {
            "id": user.id,
            "name": user.name,
            "email": user.email,
            "role": user.role,
        }
    })))
}

async fn auth_register(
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

async fn auth_me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    Ok(Json(serde_json::json!({
        "user": {
            "id": claims.sub,
            "name": claims.name,
            "email": claims.email,
            "role": claims.role,
        }
    })))
}

async fn ingest_telemetry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<TelemetryPayload>,
) -> Result<(StatusCode, Json<serde_json::Value>), StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let hash = sha256_hex(&token);

    let server = state
        .db
        .find_server_by_token_hash(&hash)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let (status, new_alerts) = state
        .db
        .record_telemetry(&server, &payload, None)
        .await
        .map_err(|e| {
            tracing::error!("Failed to store telemetry: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    let disk_percent = payload.disks.iter().map(|d| d.usage_percent).fold(0.0_f64, f64::max);

    let _ = state.events_tx.send(WsBroadcastEvent::Telemetry {
        server_id: server.id,
        server_name: server.name.clone(),
        status: status.clone(),
        cpu_percent: payload.cpu.usage_percent as f64,
        memory_percent: payload.memory.usage_percent,
        disk_percent,
        net_rx_bps: payload.network.rx_bytes_per_sec,
        net_tx_bps: payload.network.tx_bytes_per_sec,
        uptime_seconds: payload.uptime_seconds,
        containers_count: payload.containers.len(),
        recorded_at: payload.collected_at.clone(),
    });

    if !new_alerts.is_empty() {
        let webhooks = state.db.list_enabled_webhooks().await.unwrap_or_default();
        for alert in new_alerts {
            let _ = state.events_tx.send(WsBroadcastEvent::Alert {
                server_id: server.id,
                server_name: server.name.clone(),
                metric_type: alert.metric_type.clone(),
                severity: alert.severity.clone(),
                message: alert.message.clone(),
                created_at: Utc::now().to_rfc3339(),
            });

            for target in &webhooks {
                let client = state.http_client.clone();
                let url = target.url.clone();
                let kind = target.kind.clone();
                let text = format!("[PulseNode][{}][{}] {}: {}", alert.severity.to_uppercase(), server.name, alert.metric_type, alert.message);
                tokio::spawn(async move {
                    let body = match kind.as_str() {
                        "slack" => serde_json::json!({ "text": text }),
                        "discord" => serde_json::json!({ "content": text }),
                        _ => serde_json::json!({ "source": "PulseNode", "message": text }),
                    };
                    let _ = client.post(url).json(&body).send().await;
                });
            }
        }
    }

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "ok": true,
            "server_id": server.id,
            "status": status,
            "recorded_at": payload.collected_at,
        })),
    ))
}

fn compute_effective_status(last_seen: Option<&str>, active_alert_count: usize) -> String {
    let is_online = last_seen
        .and_then(|s| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").ok())
        .map(|dt| (Utc::now().naive_utc() - dt).num_seconds() <= 30)
        .unwrap_or(false);

    if !is_online {
        "offline".to_string()
    } else if active_alert_count > 0 {
        "warning".to_string()
    } else {
        "online".to_string()
    }
}

async fn overview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let servers = state.db.list_servers().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let alerts = state.db.list_active_alerts().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mapped_servers: Vec<serde_json::Value> = servers
        .iter()
        .map(|s| {
            let srv_alerts = alerts.iter().filter(|a| a.server_id == s.id).count();
            let eff_status = compute_effective_status(s.last_seen_at.as_deref(), srv_alerts);
            let m = &s.latest_metrics;
            let cpu = m.get("cpu_percent").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let mem = m.get("memory_percent").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let disk = m.get("disk_percent").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let rx = m.get("net_rx_bps").and_then(|v| v.as_i64()).unwrap_or(0);
            let tx = m.get("net_tx_bps").and_then(|v| v.as_i64()).unwrap_or(0);
            let os = format!("{} {}", s.os_name.as_deref().unwrap_or(""), s.os_version.as_deref().unwrap_or("")).trim().to_string();

            serde_json::json!({
                "id": s.id,
                "name": s.name,
                "hostname": s.hostname,
                "ip_address": s.ip_address,
                "os": if os.is_empty() { "Pending agent".to_string() } else { os },
                "arch": s.arch,
                "cpu_cores": s.cpu_cores,
                "total_memory_bytes": s.total_memory_bytes,
                "status": eff_status,
                "uptime_seconds": s.uptime_seconds,
                "last_seen_at": s.last_seen_at,
                "last_seen_human": s.last_seen_at.as_deref().unwrap_or("Never"),
                "cpu_percent": cpu,
                "memory_percent": mem,
                "disk_percent": disk,
                "net_rx_bps": rx,
                "net_tx_bps": tx,
                "active_alerts_count": srv_alerts,
            })
        })
        .collect();

    let total = mapped_servers.len();
    let online_list: Vec<&serde_json::Value> = mapped_servers
        .iter()
        .filter(|s| s.get("status").and_then(|v| v.as_str()) != Some("offline"))
        .collect();
    let online = online_list.len();
    let offline = total.saturating_sub(online);
    let warning = mapped_servers.iter().filter(|s| s.get("status").and_then(|v| v.as_str()) == Some("warning")).count();
    let avg_cpu = if online > 0 {
        (online_list.iter().filter_map(|s| s.get("cpu_percent").and_then(|v| v.as_f64())).sum::<f64>() / online as f64 * 10.0).round() / 10.0
    } else { 0.0 };
    let avg_mem = if online > 0 {
        (online_list.iter().filter_map(|s| s.get("memory_percent").and_then(|v| v.as_f64())).sum::<f64>() / online as f64 * 10.0).round() / 10.0
    } else { 0.0 };

    let mapped_alerts: Vec<serde_json::Value> = alerts
        .iter()
        .map(|a| serde_json::json!({
            "id": a.id,
            "server_id": a.server_id,
            "server_name": a.server_name,
            "metric_type": a.metric_type,
            "severity": a.severity,
            "message": a.message,
            "created_human": a.created_at,
        }))
        .collect();

    Ok(Json(serde_json::json!({
        "generated_at": Utc::now().to_rfc3339(),
        "backend": "rust-axum",
        "summary": {
            "total_servers": total,
            "online_servers": online,
            "offline_servers": offline,
            "warning_servers": warning,
            "active_alerts": mapped_alerts.len(),
            "avg_cpu_percent": avg_cpu,
            "avg_memory_percent": avg_mem,
        },
        "servers": mapped_servers,
        "alerts": mapped_alerts,
    })))
}

async fn resources_view(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let servers = state.db.list_servers().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let alerts = state.db.list_active_alerts().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut total_cores: i64 = 0;
    let mut total_memory_bytes: i64 = 0;
    let mut peak_disk: f64 = 0.0;
    let mut online_count: usize = 0;
    let mut cpu_sum: f64 = 0.0;
    let mut mem_sum: f64 = 0.0;

    let nodes: Vec<serde_json::Value> = servers.iter().map(|s| {
        let srv_alerts = alerts.iter().filter(|a| a.server_id == s.id).count();
        let eff_status = compute_effective_status(s.last_seen_at.as_deref(), srv_alerts);
        let m = &s.latest_metrics;
        let cpu = m.get("cpu_percent").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let mem = m.get("memory_percent").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let disk = m.get("disk_percent").and_then(|v| v.as_f64()).unwrap_or(0.0);
        if disk > peak_disk { peak_disk = disk; }
        total_cores += s.cpu_cores.unwrap_or(0);
        total_memory_bytes += s.total_memory_bytes.unwrap_or(0);
        if eff_status != "offline" {
            online_count += 1;
            cpu_sum += cpu;
            mem_sum += mem;
        }
        let load_avg = m.get("load_avg").map(|l| format!(
            "{:.2} · {:.2} · {:.2}",
            l.get("one").and_then(|v| v.as_f64()).unwrap_or(0.0),
            l.get("five").and_then(|v| v.as_f64()).unwrap_or(0.0),
            l.get("fifteen").and_then(|v| v.as_f64()).unwrap_or(0.0),
        ));
        let top_process = m.get("top_processes").and_then(|v| v.as_array()).and_then(|arr| arr.first()).map(|p| {
            format!("{} ({:.1}%)", p.get("name").and_then(|v| v.as_str()).unwrap_or("-"), p.get("cpu_percent").and_then(|v| v.as_f64()).unwrap_or(0.0))
        });
        serde_json::json!({
            "id": s.id,
            "name": s.name,
            "hostname": s.hostname,
            "load_avg": load_avg,
            "cpu_percent": cpu,
            "memory_percent": mem,
            "disk_percent": disk,
            "top_process": top_process,
        })
    }).collect();

    Ok(Json(serde_json::json!({
        "summary": {
            "total_cores": total_cores,
            "total_memory_bytes": total_memory_bytes,
            "peak_disk_percent": (peak_disk * 10.0).round() / 10.0,
            "online_servers": online_count,
            "avg_cpu_percent": if online_count > 0 { (cpu_sum / online_count as f64 * 10.0).round() / 10.0 } else { 0.0 },
            "avg_memory_percent": if online_count > 0 { (mem_sum / online_count as f64 * 10.0).round() / 10.0 } else { 0.0 },
        },
        "nodes": nodes,
    })))
}

async fn create_server(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateServerReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;

    let plain = format!("ms_{}", Uuid::new_v4().simple());
    let hash = sha256_hex(&plain);
    let prefix: String = plain.chars().take(11).collect();

    let id = state
        .db
        .create_server(
            req.name.trim(),
            &hash,
            &prefix,
            req.cpu_warning_threshold.unwrap_or(80.0),
            req.memory_warning_threshold.unwrap_or(85.0),
            req.disk_warning_threshold.unwrap_or(90.0),
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    state.db.add_audit_log(&claims.email, "server.create", &format!("Created node {}", req.name.trim())).await;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "plain_token": plain,
            "server": { "id": id, "name": req.name.trim(), "token_prefix": prefix }
        })),
    ))
}

async fn delete_server(
    State(state): State<AppState>,
    Path(server_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;

    state.db.delete_server(server_id).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    state.db.add_audit_log(&claims.email, "server.delete", &format!("Deleted server #{server_id}")).await;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn server_detail(
    State(state): State<AppState>,
    Path(server_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let server = state
        .db
        .find_server_by_id(server_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    let history = state.db.list_server_snapshots(server_id, 40).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let alerts = state.db.list_server_alerts(server_id, 15).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let active_count = alerts.iter().filter(|a| a.resolved_at.is_none()).count();
    let eff_status = compute_effective_status(server.last_seen_at.as_deref(), active_count);

    Ok(Json(serde_json::json!({
        "backend": "rust-axum",
        "server": {
            "id": server.id,
            "name": server.name,
            "hostname": server.hostname,
            "ip_address": server.ip_address,
            "os_name": server.os_name,
            "os_version": server.os_version,
            "arch": server.arch,
            "status": eff_status,
            "uptime_seconds": server.uptime_seconds,
            "last_seen_human": server.last_seen_at.as_deref().unwrap_or("Never"),
            "cpu_warning_threshold": server.cpu_warning_threshold,
            "memory_warning_threshold": server.memory_warning_threshold,
            "disk_warning_threshold": server.disk_warning_threshold,
            "latest_metrics": server.latest_metrics,
        },
        "history": history,
        "alerts": alerts,
    })))
}

async fn gather_fleet_containers(state: &AppState) -> (String, usize, Vec<serde_json::Value>) {
    let servers = state.db.list_servers().await.unwrap_or_default();
    let mut all_containers: Vec<serde_json::Value> = Vec::new();
    let mut source = "rust_snapshot";

    for s in &servers {
        if let Some(arr) = s.latest_metrics.get("containers").and_then(|v| v.as_array()) {
            for c in arr {
                let mut item = c.clone();
                if let Some(obj) = item.as_object_mut() {
                    obj.insert("server_id".into(), serde_json::json!(s.id));
                    obj.insert("server_name".into(), serde_json::json!(s.name));
                }
                all_containers.push(item);
            }
        }
    }

    if all_containers.is_empty() {
        let local = list_local_containers().await;
        if !local.is_empty() {
            source = "rust_local_docker";
            let first = servers.first();
            for c in local {
                let mut item = serde_json::to_value(c).unwrap_or_default();
                if let Some(obj) = item.as_object_mut() {
                    obj.insert("server_id".into(), serde_json::json!(first.map(|s| s.id).unwrap_or(1)));
                    obj.insert("server_name".into(), serde_json::json!(first.map(|s| s.name.as_str()).unwrap_or("Local Host")));
                }
                all_containers.push(item);
            }
        }
    }

    (source.to_string(), servers.len(), all_containers)
}

async fn list_all_containers(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let (source, hosts_count, all_containers) = gather_fleet_containers(&state).await;
    let total = all_containers.len();
    let running = all_containers
        .iter()
        .filter(|c| c.get("state").and_then(|v| v.as_str()).map(|s| s.eq_ignore_ascii_case("running")).unwrap_or(false))
        .count();
    let unhealthy = all_containers
        .iter()
        .filter(|c| c.get("status").and_then(|v| v.as_str()).map(|s| s.to_lowercase().contains("unhealthy")).unwrap_or(false))
        .count();

    Ok(Json(serde_json::json!({
        "generated_at": Utc::now().to_rfc3339(),
        "source": source,
        "hosts_count": hosts_count,
        "summary": {
            "total": total,
            "running": running,
            "unhealthy": unhealthy,
            "stopped": total.saturating_sub(running),
        },
        "containers": all_containers,
    })))
}

async fn list_stacks(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let (_, _, containers) = gather_fleet_containers(&state).await;
    let mut grouped: BTreeMap<String, Vec<serde_json::Value>> = BTreeMap::new();
    for c in containers {
        let name = c.get("name").and_then(|v| v.as_str()).unwrap_or("standalone");
        let stack = name.split('-').next().unwrap_or("standalone").to_string();
        grouped.entry(stack).or_default().push(c);
    }

    let stacks: Vec<serde_json::Value> = grouped.into_iter().map(|(name, items)| {
        let running = items.iter().filter(|c| c.get("state").and_then(|v| v.as_str()) == Some("running")).count();
        let host_name = items.first().and_then(|c| c.get("server_name").and_then(|v| v.as_str())).unwrap_or("fleet");
        serde_json::json!({
            "name": name,
            "host_name": host_name,
            "total": items.len(),
            "running": running,
            "containers": items,
        })
    }).collect();

    Ok(Json(serde_json::json!({ "stacks": stacks })))
}

async fn list_templates(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    Ok(Json(serde_json::json!({
        "templates": [
            { "id": "nginx", "name": "Nginx Edge", "category": "proxy", "image": "nginx:alpine", "ports": "8088:80", "runtime": "docker", "description": "Lightweight static/reverse-proxy web server container." },
            { "id": "redis", "name": "Redis Cache", "category": "database", "image": "redis:7-alpine", "ports": "6379:6379", "runtime": "docker", "description": "In-memory key-value data store for caching and queues." },
            { "id": "postgres", "name": "PostgreSQL 16", "category": "database", "image": "postgres:16-alpine", "ports": "5432:5432", "runtime": "docker", "description": "Production relational database instance." },
            { "id": "prometheus", "name": "Prometheus", "category": "monitoring", "image": "prom/prometheus:latest", "ports": "9090:9090", "runtime": "docker", "description": "Time-series metrics scraper and alerting engine." },
            { "id": "grafana", "name": "Grafana", "category": "monitoring", "image": "grafana/grafana:latest", "ports": "3000:3000", "runtime": "docker", "description": "Observability dashboards and telemetry visualization." },
            { "id": "whoami", "name": "Traefik Whoami", "category": "utility", "image": "traefik/whoami:latest", "ports": "8099:80", "runtime": "docker", "description": "Tiny HTTP diagnostic server showing request & OS info." }
        ]
    })))
}

async fn deploy_template(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<DeployTemplateReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    let (name, image, port) = match req.template_id.as_str() {
        "nginx" => ("pulsenode-nginx", "nginx:alpine", "8088:80"),
        "redis" => ("pulsenode-redis", "redis:7-alpine", "6379:6379"),
        "whoami" => ("pulsenode-whoami", "traefik/whoami:latest", "8099:80"),
        other => return Ok(Json(serde_json::json!({ "ok": false, "message": format!("Template '{other}' requires custom env; deploy via terminal or compose.") }))),
    };

    let out = Command::new("docker")
        .args(["run", "-d", "--name", name, "-p", port, image])
        .output()
        .await;

    state.db.add_audit_log(&claims.email, "template.deploy", &format!("Deployed {image} as {name}")).await;

    match out {
        Ok(o) if o.status.success() => Ok(Json(serde_json::json!({ "ok": true, "message": format!("Deployed {name} ({image}) on port {port}") }))),
        Ok(o) => Ok(Json(serde_json::json!({ "ok": false, "message": String::from_utf8_lossy(&o.stderr).trim().to_string() }))),
        Err(e) => Ok(Json(serde_json::json!({ "ok": false, "message": format!("Docker unavailable: {e}") }))),
    }
}

async fn topology_view(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let servers = state.db.list_servers().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let (_, _, fleet_containers) = gather_fleet_containers(&state).await;

    let mut total_ports = 0usize;
    let nodes: Vec<serde_json::Value> = servers.iter().map(|s| {
        let mine: Vec<&serde_json::Value> = fleet_containers
            .iter()
            .filter(|c| c.get("server_id").and_then(|v| v.as_i64()) == Some(s.id))
            .collect();
        for c in &mine {
            total_ports += c.get("ports").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
        }
        let eff = compute_effective_status(s.last_seen_at.as_deref(), 0);
        serde_json::json!({
            "id": s.id,
            "name": s.name,
            "hostname": s.hostname,
            "ip_address": s.ip_address,
            "status": eff,
            "containers": mine,
        })
    }).collect();

    Ok(Json(serde_json::json!({
        "nodes": nodes,
        "total_containers": fleet_containers.len(),
        "total_ports": total_ports,
    })))
}

async fn list_proxy(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let custom = state.db.list_proxy_routes().await.unwrap_or_default();
    let mut routes: Vec<serde_json::Value> = custom.into_iter().map(|r| serde_json::json!(r)).collect();

    let (_, _, containers) = gather_fleet_containers(&state).await;
    for c in containers {
        let cname = c.get("name").and_then(|v| v.as_str()).unwrap_or("container");
        if let Some(ports) = c.get("ports").and_then(|v| v.as_array()) {
            for p in ports {
                if let Some(ps) = p.as_str() {
                    routes.push(serde_json::json!({
                        "id": serde_json::Value::Null,
                        "domain": format!("{cname}.local"),
                        "upstream": ps,
                        "tls": false,
                    }));
                }
            }
        }
    }

    Ok(Json(serde_json::json!({ "routes": routes })))
}

async fn create_proxy(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateProxyReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    let id = state.db.create_proxy_route(&req.domain, &req.upstream, req.tls).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    state.db.add_audit_log(&claims.email, "proxy.create", &format!("{} -> {}", req.domain, req.upstream)).await;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

async fn delete_proxy(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    state.db.delete_proxy_route(id).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn list_server_containers(
    State(state): State<AppState>,
    Path(server_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let server = state.db.find_server_by_id(server_id).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?.ok_or(StatusCode::NOT_FOUND)?;
    let reported = server.latest_metrics.get("containers").cloned().unwrap_or_else(|| serde_json::json!([]));
    let local = if reported.as_array().map(|a| a.is_empty()).unwrap_or(true) {
        serde_json::to_value(list_local_containers().await).unwrap_or_else(|_| serde_json::json!([]))
    } else {
        reported
    };

    Ok(Json(serde_json::json!({
        "server_id": server_id,
        "agent_ws_connected": state.has_agent(server_id).await,
        "containers": local,
    })))
}

async fn container_action(
    State(state): State<AppState>,
    Path((server_id, container_id, action)): Path<(i64, String, String)>,
    headers: HeaderMap,
    Query(query): Query<ContainerQuery>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    let runtime = query.runtime.unwrap_or_else(|| "docker".to_string());
    let result = if state.has_agent(server_id).await {
        let req_id = Uuid::new_v4().to_string();
        match state.send_agent_rpc(
            server_id,
            AgentRpcRequest::ContainerAction {
                request_id: req_id.clone(),
                runtime: runtime.clone(),
                container_id: container_id.clone(),
                action: action.clone(),
            },
            req_id,
        ).await {
            Ok(AgentRpcResponse::ContainerActionResult { ok, message, .. }) => if ok { Ok(message) } else { Err(message) },
            Ok(_) => Err("Unexpected RPC response".into()),
            Err(e) => Err(e),
        }
    } else {
        run_local_container_action(&runtime, &container_id, &action).await
    };

    state.db.add_audit_log(&claims.email, &format!("container.{action}"), &format!("{runtime}:{container_id} on host #{server_id}")).await;

    match result {
        Ok(message) => {
            let _ = state.events_tx.send(WsBroadcastEvent::ContainerEvent {
                server_id,
                container_id: container_id.clone(),
                action: action.clone(),
                status: "ok".into(),
            });
            Ok(Json(serde_json::json!({ "ok": true, "message": message })))
        }
        Err(err) => Ok(Json(serde_json::json!({ "ok": false, "message": err }))),
    }
}

async fn container_logs(
    State(state): State<AppState>,
    Path((server_id, container_id)): Path<(i64, String)>,
    headers: HeaderMap,
    Query(query): Query<ContainerQuery>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let runtime = query.runtime.unwrap_or_else(|| "docker".to_string());
    let tail = query.tail.unwrap_or(100);
    let filter = query.q.unwrap_or_default().to_lowercase();

    let lines = if state.has_agent(server_id).await {
        let req_id = Uuid::new_v4().to_string();
        match state.send_agent_rpc(
            server_id,
            AgentRpcRequest::ContainerLogs { request_id: req_id.clone(), runtime, container_id, tail },
            req_id,
        ).await {
            Ok(AgentRpcResponse::ContainerLogsResult { ok: true, lines, .. }) => lines,
            Ok(AgentRpcResponse::ContainerLogsResult { error, .. }) => return Ok(Json(serde_json::json!({ "ok": false, "lines": [], "error": error }))),
            Err(e) => return Ok(Json(serde_json::json!({ "ok": false, "lines": [], "error": e }))),
            _ => Vec::new(),
        }
    } else {
        match fetch_local_container_logs(&runtime, &container_id, tail).await {
            Ok(l) => l,
            Err(e) => return Ok(Json(serde_json::json!({ "ok": false, "lines": [], "error": e }))),
        }
    };

    let filtered: Vec<String> = if filter.is_empty() { lines } else { lines.into_iter().filter(|l| l.to_lowercase().contains(&filter)).collect() };
    Ok(Json(serde_json::json!({ "ok": true, "lines": filtered })))
}

async fn list_diagnostics(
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

async fn run_troubleshooting(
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

async fn environment_view(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let bind = std::env::var("AXUM_BIND").unwrap_or_else(|_| "127.0.0.1:8000".to_string());
    let db_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://database/database.sqlite".to_string());
    let interval = std::env::var("MONITOR_INTERVAL_SECS").unwrap_or_else(|_| "5".to_string());

    Ok(Json(serde_json::json!({
        "vars": [
            { "key": "BACKEND_ENGINE", "value": "Rust (Axum + Tokio + SQLx)", "scope": "runtime" },
            { "key": "AXUM_BIND", "value": bind, "scope": "server" },
            { "key": "DATABASE_URL", "value": db_url, "scope": "storage" },
            { "key": "MONITOR_INTERVAL_SECS", "value": interval, "scope": "agent" },
            { "key": "AXUM_JWT_SECRET", "value": "•••••••••••• (HMAC-SHA256)", "scope": "security" }
        ]
    })))
}

async fn list_alerts(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let channels = state.db.list_all_webhooks().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let alerts = state.db.list_all_alerts().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "channels": channels, "alerts": alerts })))
}

async fn resolve_alert(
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

async fn create_notification(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateWebhookReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;

    let id = state.db.create_webhook(req.name.trim(), req.kind.trim(), req.url.trim()).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    state.db.add_audit_log(&claims.email, "webhook.create", req.name.trim()).await;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

async fn toggle_notification(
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

async fn test_notification(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    let target = state.db.get_webhook(id).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?.ok_or(StatusCode::NOT_FOUND)?;
    let text = format!("[PulseNode] Test notification for {}", target.name);
    let body = match target.kind.as_str() {
        "slack" => serde_json::json!({ "text": text }),
        "discord" => serde_json::json!({ "content": text }),
        _ => serde_json::json!({ "source": "PulseNode", "event": "test", "channel": target.name }),
    };
    let _ = state.http_client.post(&target.url).json(&body).send().await;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn delete_notification(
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

async fn list_backups(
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

async fn create_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    let dir = std::path::Path::new("database/backups");
    std::fs::create_dir_all(dir).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let filename = format!("pulsenode-{}.sqlite", Utc::now().format("%Y%m%d-%H%M%S"));
    let dest = dir.join(&filename);
    std::fs::copy("database/database.sqlite", &dest).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    state.db.add_audit_log(&claims.email, "backup.create", &filename).await;
    Ok(Json(serde_json::json!({ "ok": true, "name": filename })))
}

async fn delete_backup(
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

async fn list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;

    let users = state.db.list_users().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "users": users })))
}

async fn create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateUserReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;

    let hash = hash_password(&req.password)?;
    let id = state.db.create_user(req.name.trim(), req.email.trim(), &hash, req.role.trim()).await.map_err(|_| StatusCode::CONFLICT)?;
    state.db.add_audit_log(&claims.email, "user.create", req.email.trim()).await;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

async fn update_user(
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

async fn list_registries(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;
    let registries = state.db.list_registries().await.unwrap_or_default();
    Ok(Json(serde_json::json!({ "registries": registries })))
}

async fn create_registry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateRegistryReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_admin(&claims)?;
    let id = state.db.create_registry(req.name.trim(), req.url.trim(), req.username.as_deref().unwrap_or("")).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

async fn delete_registry(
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

async fn list_audit_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;
    let logs = state.db.list_audit_logs().await.unwrap_or_default();
    Ok(Json(serde_json::json!({ "logs": logs })))
}

async fn get_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;
    let cluster_name = state.db.get_setting("cluster_name", "pulsenode-fleet").await;
    let stale_seconds: i64 = state.db.get_setting("stale_seconds", "30").await.parse().unwrap_or(30);
    Ok(Json(serde_json::json!({ "cluster_name": cluster_name, "stale_seconds": stale_seconds })))
}

async fn save_settings(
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

#[cfg(test)]
mod tests {
    use super::auth::{issue_user_token, sha256_hex, verify_password, verify_user_token};

    #[test]
    fn issues_and_verifies_user_token() {
        let secret = "test-secret";
        let token = issue_user_token(1, "admin@monitoring.local", "Admin", "admin", secret).unwrap();
        let claims = verify_user_token(&token, secret).unwrap();
        assert_eq!(claims.role, "admin");
        assert_eq!(sha256_hex("abc").len(), 64);
    }

    #[test]
    fn verifies_php_2y_bcrypt_hash() {
        let hash = "$2y$10$92IXUNpkjO0rOQ5byMi.Ye4oKoEa3Ro9llC/.og/at2.uheWG/igi";
        assert!(verify_password("password", hash));
        assert!(!verify_password("wrong", hash));
    }
}
