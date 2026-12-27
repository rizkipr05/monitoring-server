use chrono::Utc;
use pulsenode_shared::{TelemetryPayload, TroubleshootingCheck};
use serde::Serialize;
use sqlx::{mysql::MySqlPoolOptions, sqlite::SqlitePoolOptions, MySqlPool, Row, SqlitePool};

#[derive(Clone)]
pub enum DbPool {
    Sqlite(SqlitePool),
    MySql(MySqlPool),
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerRecord {
    pub id: i64,
    pub name: String,
    pub hostname: Option<String>,
    pub ip_address: Option<String>,
    pub os_name: Option<String>,
    pub os_version: Option<String>,
    pub arch: Option<String>,
    pub status: String,
    pub cpu_warning_threshold: f64,
    pub memory_warning_threshold: f64,
    pub disk_warning_threshold: f64,
    pub uptime_seconds: Option<i64>,
    pub last_seen_at: Option<String>,
    pub latest_metrics: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct NotificationTarget {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct TriggeredAlert {
    pub metric_type: String,
    pub severity: String,
    pub message: String,
}

impl DbPool {
    pub async fn connect(database_url: &str) -> Result<Self, sqlx::Error> {
        if database_url.starts_with("mysql://") || database_url.starts_with("mariadb://") {
            let pool = MySqlPoolOptions::new()
                .max_connections(10)
                .connect(database_url)
                .await?;
            Ok(Self::MySql(pool))
        } else {
            let pool = SqlitePoolOptions::new()
                .max_connections(10)
                .connect(database_url)
                .await?;
            Ok(Self::Sqlite(pool))
        }
    }

    pub async fn find_server_by_token_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<ServerRecord>, sqlx::Error> {
        let sql = "SELECT id, name, hostname, ip_address, os_name, os_version, arch, status, \
                   cpu_warning_threshold, memory_warning_threshold, disk_warning_threshold, \
                   uptime_seconds, CAST(last_seen_at AS TEXT) AS last_seen_str, latest_metrics \
                   FROM servers WHERE api_token_hash = ? LIMIT 1";

        let row_opt = match self {
            Self::Sqlite(p) => sqlx::query(sql).bind(token_hash).fetch_optional(p).await?,
            Self::MySql(p) => sqlx::query(sql).bind(token_hash).fetch_optional(p).await?,
        };

        let Some(row) = row_opt else {
            return Ok(None);
        };

        let latest_raw: Option<String> = row.try_get("latest_metrics").ok();
        let latest_metrics = latest_raw
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| serde_json::json!({}));

        Ok(Some(ServerRecord {
            id: row.get("id"),
            name: row.get("name"),
            hostname: row.try_get("hostname").ok(),
            ip_address: row.try_get("ip_address").ok(),
            os_name: row.try_get("os_name").ok(),
            os_version: row.try_get("os_version").ok(),
            arch: row.try_get("arch").ok(),
            status: row.get("status"),
            cpu_warning_threshold: row.get("cpu_warning_threshold"),
            memory_warning_threshold: row.get("memory_warning_threshold"),
            disk_warning_threshold: row.get("disk_warning_threshold"),
            uptime_seconds: row.try_get("uptime_seconds").ok(),
            last_seen_at: row.try_get("last_seen_str").ok(),
            latest_metrics,
        }))
    }

    pub async fn find_server_by_id(&self, server_id: i64) -> Result<Option<ServerRecord>, sqlx::Error> {
        let sql = "SELECT id, name, hostname, ip_address, os_name, os_version, arch, status, \
                   cpu_warning_threshold, memory_warning_threshold, disk_warning_threshold, \
                   uptime_seconds, CAST(last_seen_at AS TEXT) AS last_seen_str, latest_metrics \
                   FROM servers WHERE id = ? LIMIT 1";

        let row_opt = match self {
            Self::Sqlite(p) => sqlx::query(sql).bind(server_id).fetch_optional(p).await?,
            Self::MySql(p) => sqlx::query(sql).bind(server_id).fetch_optional(p).await?,
        };

        let Some(row) = row_opt else {
            return Ok(None);
        };

        let latest_raw: Option<String> = row.try_get("latest_metrics").ok();
        let latest_metrics = latest_raw
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| serde_json::json!({}));

        Ok(Some(ServerRecord {
            id: row.get("id"),
            name: row.get("name"),
            hostname: row.try_get("hostname").ok(),
            ip_address: row.try_get("ip_address").ok(),
            os_name: row.try_get("os_name").ok(),
            os_version: row.try_get("os_version").ok(),
            arch: row.try_get("arch").ok(),
            status: row.get("status"),
            cpu_warning_threshold: row.get("cpu_warning_threshold"),
            memory_warning_threshold: row.get("memory_warning_threshold"),
            disk_warning_threshold: row.get("disk_warning_threshold"),
            uptime_seconds: row.try_get("uptime_seconds").ok(),
            last_seen_at: row.try_get("last_seen_str").ok(),
            latest_metrics,
        }))
    }

    pub async fn list_servers(&self) -> Result<Vec<ServerRecord>, sqlx::Error> {
        let sql = "SELECT id, name, hostname, ip_address, os_name, os_version, arch, status, \
                   cpu_warning_threshold, memory_warning_threshold, disk_warning_threshold, \
                   uptime_seconds, CAST(last_seen_at AS TEXT) AS last_seen_str, latest_metrics \
                   FROM servers ORDER BY id ASC";

        let rows = match self {
            Self::Sqlite(p) => sqlx::query(sql).fetch_all(p).await?,
            Self::MySql(p) => sqlx::query(sql).fetch_all(p).await?,
        };

        Ok(rows
            .into_iter()
            .map(|row| {
                let latest_raw: Option<String> = row.try_get("latest_metrics").ok();
                let latest_metrics = latest_raw
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_else(|| serde_json::json!({}));
                ServerRecord {
                    id: row.get("id"),
                    name: row.get("name"),
                    hostname: row.try_get("hostname").ok(),
                    ip_address: row.try_get("ip_address").ok(),
                    os_name: row.try_get("os_name").ok(),
                    os_version: row.try_get("os_version").ok(),
                    arch: row.try_get("arch").ok(),
                    status: row.get("status"),
                    cpu_warning_threshold: row.get("cpu_warning_threshold"),
                    memory_warning_threshold: row.get("memory_warning_threshold"),
                    disk_warning_threshold: row.get("disk_warning_threshold"),
                    uptime_seconds: row.try_get("uptime_seconds").ok(),
                    last_seen_at: row.try_get("last_seen_str").ok(),
                    latest_metrics,
                }
            })
            .collect())
    }

    pub async fn record_telemetry(
        &self,
        server: &ServerRecord,
        payload: &TelemetryPayload,
        source_ip: Option<&str>,
    ) -> Result<(String, Vec<TriggeredAlert>), sqlx::Error> {
        let now_str = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let disk_percent = payload
            .disks
            .iter()
            .map(|d| d.usage_percent)
            .fold(0.0_f64, f64::max);

        let disks_json = serde_json::to_string(&payload.disks).unwrap_or_else(|_| "[]".into());
        let procs_json = serde_json::to_string(&payload.top_processes).unwrap_or_else(|_| "[]".into());

        let latest_json = serde_json::json!({
            "cpu_percent": payload.cpu.usage_percent,
            "memory_percent": payload.memory.usage_percent,
            "memory_used_bytes": payload.memory.used_bytes,
            "memory_total_bytes": payload.memory.total_bytes,
            "swap_used_bytes": payload.memory.swap_used_bytes,
            "swap_total_bytes": payload.memory.swap_total_bytes,
            "disk_percent": disk_percent,
            "net_rx_bps": payload.network.rx_bytes_per_sec,
            "net_tx_bps": payload.network.tx_bytes_per_sec,
            "load_avg": payload.cpu.load_avg,
            "per_core": payload.cpu.per_core,
            "disks": payload.disks,
            "top_processes": payload.top_processes,
            "services": payload.services,
            "containers": payload.containers,
            "recorded_at": payload.collected_at,
        })
        .to_string();

        let insert_snap = "INSERT INTO metric_snapshots \
            (server_id, cpu_percent, memory_percent, memory_used_bytes, memory_total_bytes, disk_percent, \
             net_rx_bps, net_tx_bps, load_one, uptime_seconds, disks, top_processes, recorded_at, created_at, updated_at) \
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";

        match self {
            Self::Sqlite(p) => {
                sqlx::query(insert_snap)
                    .bind(server.id)
                    .bind(payload.cpu.usage_percent as f64)
                    .bind(payload.memory.usage_percent)
                    .bind(payload.memory.used_bytes as i64)
                    .bind(payload.memory.total_bytes as i64)
                    .bind(disk_percent)
                    .bind(payload.network.rx_bytes_per_sec as i64)
                    .bind(payload.network.tx_bytes_per_sec as i64)
                    .bind(payload.cpu.load_avg.one)
                    .bind(payload.uptime_seconds as i64)
                    .bind(&disks_json)
                    .bind(&procs_json)
                    .bind(&now_str)
                    .bind(&now_str)
                    .bind(&now_str)
                    .execute(p)
                    .await?;
            }
            Self::MySql(p) => {
                sqlx::query(insert_snap)
                    .bind(server.id)
                    .bind(payload.cpu.usage_percent as f64)
                    .bind(payload.memory.usage_percent)
                    .bind(payload.memory.used_bytes as i64)
                    .bind(payload.memory.total_bytes as i64)
                    .bind(disk_percent)
                    .bind(payload.network.rx_bytes_per_sec as i64)
                    .bind(payload.network.tx_bytes_per_sec as i64)
                    .bind(payload.cpu.load_avg.one)
                    .bind(payload.uptime_seconds as i64)
                    .bind(&disks_json)
                    .bind(&procs_json)
                    .bind(&now_str)
                    .bind(&now_str)
                    .bind(&now_str)
                    .execute(p)
                    .await?;
            }
        }

        let checks = [
            ("cpu", "CPU usage", payload.cpu.usage_percent as f64, server.cpu_warning_threshold),
            ("memory", "Memory usage", payload.memory.usage_percent, server.memory_warning_threshold),
            ("disk", "Disk usage", disk_percent, server.disk_warning_threshold),
        ];

        let mut new_alerts = Vec::new();
        let mut any_active = false;

        for (metric_type, label, value, threshold) in checks {
            let active_sql = "SELECT id FROM alerts WHERE server_id = ? AND metric_type = ? AND resolved_at IS NULL LIMIT 1";
            let existing_id: Option<i64> = match self {
                Self::Sqlite(p) => sqlx::query_scalar(active_sql).bind(server.id).bind(metric_type).fetch_optional(p).await?,
                Self::MySql(p) => sqlx::query_scalar(active_sql).bind(server.id).bind(metric_type).fetch_optional(p).await?,
            };

            if value >= threshold {
                any_active = true;
                let critical_at = (threshold + 10.0).min(98.0);
                let severity = if value >= critical_at { "critical" } else { "warning" };
                let msg = format!("{label} reached {value:.1}% (threshold {threshold:.1}%)");

                if let Some(alert_id) = existing_id {
                    let upd = "UPDATE alerts SET severity = ?, value = ?, threshold = ?, message = ?, updated_at = ? WHERE id = ?";
                    match self {
                        Self::Sqlite(p) => { sqlx::query(upd).bind(severity).bind(value).bind(threshold).bind(&msg).bind(&now_str).bind(alert_id).execute(p).await?; }
                        Self::MySql(p) => { sqlx::query(upd).bind(severity).bind(value).bind(threshold).bind(&msg).bind(&now_str).bind(alert_id).execute(p).await?; }
                    }
                } else {
                    let ins = "INSERT INTO alerts (server_id, metric_type, severity, message, value, threshold, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)";
                    match self {
                        Self::Sqlite(p) => { sqlx::query(ins).bind(server.id).bind(metric_type).bind(severity).bind(&msg).bind(value).bind(threshold).bind(&now_str).bind(&now_str).execute(p).await?; }
                        Self::MySql(p) => { sqlx::query(ins).bind(server.id).bind(metric_type).bind(severity).bind(&msg).bind(value).bind(threshold).bind(&now_str).bind(&now_str).execute(p).await?; }
                    }
                    new_alerts.push(TriggeredAlert {
                        metric_type: metric_type.to_string(),
                        severity: severity.to_string(),
                        message: msg,
                    });
                }
            } else if let Some(alert_id) = existing_id {
                let res = "UPDATE alerts SET resolved_at = ?, updated_at = ? WHERE id = ?";
                match self {
                    Self::Sqlite(p) => { sqlx::query(res).bind(&now_str).bind(&now_str).bind(alert_id).execute(p).await?; }
                    Self::MySql(p) => { sqlx::query(res).bind(&now_str).bind(&now_str).bind(alert_id).execute(p).await?; }
                }
            }
        }

        let status = if any_active { "warning" } else { "online" };
        let upd_srv = "UPDATE servers SET hostname = COALESCE(?, hostname), ip_address = COALESCE(?, ip_address), \
            os_name = COALESCE(?, os_name), os_version = COALESCE(?, os_version), kernel_version = COALESCE(?, kernel_version), \
            arch = COALESCE(?, arch), cpu_cores = ?, total_memory_bytes = ?, uptime_seconds = ?, \
            last_seen_at = ?, status = ?, latest_metrics = ?, updated_at = ? WHERE id = ?";

        match self {
            Self::Sqlite(p) => {
                sqlx::query(upd_srv)
                    .bind(payload.hostname.as_deref())
                    .bind(source_ip)
                    .bind(payload.os_name.as_deref())
                    .bind(payload.os_version.as_deref())
                    .bind(payload.kernel_version.as_deref())
                    .bind(payload.arch.as_str())
                    .bind(payload.cpu.cores_count as i64)
                    .bind(payload.memory.total_bytes as i64)
                    .bind(payload.uptime_seconds as i64)
                    .bind(&now_str)
                    .bind(status)
                    .bind(&latest_json)
                    .bind(&now_str)
                    .bind(server.id)
                    .execute(p)
                    .await?;
            }
            Self::MySql(p) => {
                sqlx::query(upd_srv)
                    .bind(payload.hostname.as_deref())
                    .bind(source_ip)
                    .bind(payload.os_name.as_deref())
                    .bind(payload.os_version.as_deref())
                    .bind(payload.kernel_version.as_deref())
                    .bind(payload.arch.as_str())
                    .bind(payload.cpu.cores_count as i64)
                    .bind(payload.memory.total_bytes as i64)
                    .bind(payload.uptime_seconds as i64)
                    .bind(&now_str)
                    .bind(status)
                    .bind(&latest_json)
                    .bind(&now_str)
                    .bind(server.id)
                    .execute(p)
                    .await?;
            }
        }

        Ok((status.to_string(), new_alerts))
    }

    pub async fn list_enabled_webhooks(&self) -> Result<Vec<NotificationTarget>, sqlx::Error> {
        let sql = "SELECT id, name, type, url FROM notification_channels WHERE is_enabled = 1";
        let rows = match self {
            Self::Sqlite(p) => sqlx::query(sql).fetch_all(p).await?,
            Self::MySql(p) => sqlx::query(sql).fetch_all(p).await?,
        };
        Ok(rows
            .into_iter()
            .map(|r| NotificationTarget {
                id: r.get("id"),
                name: r.get("name"),
                kind: r.get("type"),
                url: r.get("url"),
            })
            .collect())
    }

    pub async fn run_server_diagnostics(
        &self,
        server: &ServerRecord,
        agent_ws_connected: bool,
        docker_available: bool,
    ) -> Result<Vec<TroubleshootingCheck>, sqlx::Error> {
        let alert_count_sql = "SELECT COUNT(*) FROM alerts WHERE server_id = ? AND resolved_at IS NULL";
        let active_alerts: i64 = match self {
            Self::Sqlite(p) => sqlx::query_scalar(alert_count_sql).bind(server.id).fetch_one(p).await?,
            Self::MySql(p) => sqlx::query_scalar(alert_count_sql).bind(server.id).fetch_one(p).await?,
        };

        let cpu = server.latest_metrics.get("cpu_percent").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let mem = server.latest_metrics.get("memory_percent").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let disk = server.latest_metrics.get("disk_percent").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let containers = server
            .latest_metrics
            .get("containers")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let stopped = containers
            .iter()
            .filter(|c| c.get("state").and_then(|s| s.as_str()) != Some("running"))
            .count();

        Ok(vec![
            TroubleshootingCheck {
                category: "network".into(),
                name: "Rust Agent Bidirectional Channel".into(),
                status: if agent_ws_connected || server.status != "offline" { "pass".into() } else { "fail".into() },
                detail: if agent_ws_connected {
                    "Live WebSocket RPC channel connected (terminal & container control active).".into()
                } else if server.status != "offline" {
                    "HTTP telemetry active; WebSocket RPC channel not attached.".into()
                } else {
                    "Agent is offline or unreachable.".into()
                },
            },
            TroubleshootingCheck {
                category: "server".into(),
                name: "Compute & Memory Headroom".into(),
                status: if cpu >= server.cpu_warning_threshold || mem >= server.memory_warning_threshold {
                    "warn".into()
                } else {
                    "pass".into()
                },
                detail: format!(
                    "CPU {cpu:.1}% (warn {:.1}%), Memory {mem:.1}% (warn {:.1}%)",
                    server.cpu_warning_threshold, server.memory_warning_threshold
                ),
            },
            TroubleshootingCheck {
                category: "server".into(),
                name: "Filesystem Storage Saturation".into(),
                status: if disk >= server.disk_warning_threshold { "warn".into() } else { "pass".into() },
                detail: format!("Peak partition usage {disk:.1}% (warn {:.1}%)", server.disk_warning_threshold),
            },
            TroubleshootingCheck {
                category: "container".into(),
                name: "Docker & Podman Runtime".into(),
                status: if stopped > 0 { "warn".into() } else { "pass".into() },
                detail: format!(
                    "Local daemon reachable: {docker_available}. Reported containers: {}, non-running: {stopped}.",
                    containers.len()
                ),
            },
            TroubleshootingCheck {
                category: "logs".into(),
                name: "Error & Threshold Alerts".into(),
                status: if active_alerts > 0 { "warn".into() } else { "pass".into() },
                detail: format!("{active_alerts} unresolved alerts currently open."),
            },
        ])
    }
}
