use crate::auth::{extract_bearer, require_operator, verify_user_token};
use crate::services::fleet_logic::{compute_effective_status, gather_fleet_containers};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct CreateProxyReq {
    pub domain: String,
    pub upstream: String,
    pub tls: bool,
}

pub async fn topology_view(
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

pub async fn list_proxy(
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

pub async fn create_proxy(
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

pub async fn delete_proxy(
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
