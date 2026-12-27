use crate::auth::{extract_bearer, require_operator, verify_user_token};
use crate::services::container_runtime::{
    fetch_local_container_logs, list_local_containers, run_local_container_action,
};
use crate::services::fleet_logic::gather_fleet_containers;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::Utc;
use pulsenode_shared::{AgentRpcRequest, AgentRpcResponse, WsBroadcastEvent};
use serde::Deserialize;
use std::collections::BTreeMap;
use tokio::process::Command;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct ContainerQuery {
    pub runtime: Option<String>,
    pub tail: Option<usize>,
    pub q: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DeployTemplateReq {
    pub template_id: String,
}

pub async fn list_all_containers(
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

pub async fn list_stacks(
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

pub async fn list_templates(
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

pub async fn deploy_template(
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

pub async fn list_server_containers(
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

pub async fn container_action(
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

pub async fn container_logs(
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
