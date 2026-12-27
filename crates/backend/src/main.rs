mod auth;
mod containers;
mod db;
mod state;
mod ws;

use crate::auth::{extract_bearer, require_operator, sha256_hex, verify_user_token};
use crate::containers::{
    fetch_local_container_logs, is_container_runtime_available, list_local_containers,
    run_local_container_action,
};
use crate::db::DbPool;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use pulsenode_shared::{AgentRpcRequest, AgentRpcResponse, TelemetryPayload, WsBroadcastEvent};
use serde::Deserialize;
use std::net::SocketAddr;
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct ContainerQuery {
    runtime: Option<String>,
    tail: Option<usize>,
    q: Option<String>,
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
        .unwrap_or_else(|_| "127.0.0.1:8081".to_string())
        .parse()?;
    let jwt_secret = std::env::var("AXUM_JWT_SECRET")
        .unwrap_or_else(|_| "pulsenode-shared-secret-change-me".to_string());

    let db = DbPool::connect(&database_url).await?;
    let state = AppState::new(db, jwt_secret);

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/ingest", post(ingest_telemetry))
        .route("/api/v1/overview", get(overview))
        .route("/api/v1/servers/{id}/containers", get(list_server_containers))
        .route(
            "/api/v1/servers/{id}/containers/{cid}/{action}",
            post(container_action),
        )
        .route(
            "/api/v1/servers/{id}/containers/{cid}/logs",
            get(container_logs),
        )
        .route(
            "/api/v1/servers/{id}/troubleshoot",
            post(run_troubleshooting),
        )
        .route("/ws/telemetry", get(ws::ws_telemetry))
        .route("/ws/agent", get(ws::ws_agent))
        .route("/ws/terminal/{id}", get(ws::ws_terminal))
        .route("/ws/containers/{id}/{cid}/logs", get(ws::ws_container_logs))
        .layer(cors)
        .with_state(state);

    tracing::info!("PulseNode Rust Axum backend listening on http://{bind_addr}");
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
        "service": "pulsenode-axum",
        "timestamp": Utc::now().to_rfc3339(),
    }))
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

    let disk_percent = payload
        .disks
        .iter()
        .map(|d| d.usage_percent)
        .fold(0.0_f64, f64::max);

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

async fn overview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;

    let servers = state
        .db
        .list_servers()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(serde_json::json!({
        "generated_at": Utc::now().to_rfc3339(),
        "servers": servers,
    })))
}

async fn list_server_containers(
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

    let reported = server
        .latest_metrics
        .get("containers")
        .cloned()
        .unwrap_or_else(|| serde_json::json!([]));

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
        match state
            .send_agent_rpc(
                server_id,
                AgentRpcRequest::ContainerAction {
                    request_id: req_id.clone(),
                    runtime: runtime.clone(),
                    container_id: container_id.clone(),
                    action: action.clone(),
                },
                req_id,
            )
            .await
        {
            Ok(AgentRpcResponse::ContainerActionResult { ok, message, .. }) => {
                if ok { Ok(message) } else { Err(message) }
            }
            Ok(_) => Err("Unexpected RPC response".into()),
            Err(e) => Err(e),
        }
    } else {
        run_local_container_action(&runtime, &container_id, &action).await
    };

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
        match state
            .send_agent_rpc(
                server_id,
                AgentRpcRequest::ContainerLogs {
                    request_id: req_id.clone(),
                    runtime,
                    container_id,
                    tail,
                },
                req_id,
            )
            .await
        {
            Ok(AgentRpcResponse::ContainerLogsResult { ok: true, lines, .. }) => lines,
            Ok(AgentRpcResponse::ContainerLogsResult { error, .. }) => {
                return Ok(Json(serde_json::json!({ "ok": false, "lines": [], "error": error })));
            }
            Err(e) => return Ok(Json(serde_json::json!({ "ok": false, "lines": [], "error": e }))),
            _ => Vec::new(),
        }
    } else {
        match fetch_local_container_logs(&runtime, &container_id, tail).await {
            Ok(l) => l,
            Err(e) => return Ok(Json(serde_json::json!({ "ok": false, "lines": [], "error": e }))),
        }
    };

    let filtered: Vec<String> = if filter.is_empty() {
        lines
    } else {
        lines
            .into_iter()
            .filter(|l| l.to_lowercase().contains(&filter))
            .collect()
    };

    Ok(Json(serde_json::json!({ "ok": true, "lines": filtered })))
}

async fn run_troubleshooting(
    State(state): State<AppState>,
    Path(server_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = extract_bearer(&headers, None).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    let server = state
        .db
        .find_server_by_id(server_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    let agent_ws = state.has_agent(server_id).await;
    let docker_ok = is_container_runtime_available().await;
    let checks = state
        .db
        .run_server_diagnostics(&server, agent_ws, docker_ok)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(serde_json::json!({
        "server_id": server_id,
        "checks": checks,
    })))
}

#[cfg(test)]
mod tests {
    use super::auth::{sha256_hex, verify_user_token};
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use chrono::Utc;
    use hmac::{Hmac, Mac};
    use sha2::Sha256;

    #[test]
    fn verifies_laravel_signed_token() {
        let secret = "test-secret";
        let payload = serde_json::json!({
            "sub": 1,
            "email": "admin@monitoring.local",
            "name": "Admin",
            "role": "admin",
            "exp": Utc::now().timestamp() + 300
        })
        .to_string();

        let payload_b64 = URL_SAFE_NO_PAD.encode(payload.as_bytes());
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(payload_b64.as_bytes());
        let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        let token = format!("{payload_b64}.{sig_b64}");

        let claims = verify_user_token(&token, secret).unwrap();
        assert_eq!(claims.role, "admin");
        assert_eq!(sha256_hex("abc").len(), 64);
    }
}
