use crate::auth::{extract_bearer, require_admin, sha256_hex, verify_user_token};
use crate::services::fleet_logic::compute_effective_status;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::Utc;
use pulsenode_shared::{TelemetryPayload, WsBroadcastEvent};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateServerReq {
    pub name: String,
    pub cpu_warning_threshold: Option<f64>,
    pub memory_warning_threshold: Option<f64>,
    pub disk_warning_threshold: Option<f64>,
}

pub async fn ingest_telemetry(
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

pub async fn overview(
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

pub async fn resources_view(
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

pub async fn create_server(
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

pub async fn delete_server(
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

pub async fn server_detail(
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
