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
pub struct UserRecord {
    pub id: i64,
    pub name: String,
    pub email: String,
    #[serde(skip_serializing)]
    pub password: String,
    pub role: String,
    pub is_active: bool,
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
    pub cpu_cores: Option<i64>,
    pub total_memory_bytes: Option<i64>,
    pub token_prefix: String,
    pub status: String,
    pub cpu_warning_threshold: f64,
    pub memory_warning_threshold: f64,
    pub disk_warning_threshold: f64,
    pub uptime_seconds: Option<i64>,
    pub last_seen_at: Option<String>,
    pub latest_metrics: serde_json::Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct NotificationTarget {
    pub id: i64,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AlertRecord {
    pub id: i64,
    pub server_id: i64,
    pub server_name: String,
    pub metric_type: String,
    pub severity: String,
    pub message: String,
    pub resolved_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SnapshotRecord {
    pub time: String,
    pub cpu_percent: f64,
    pub memory_percent: f64,
    pub disk_percent: f64,
    pub net_rx_bps: i64,
    pub net_tx_bps: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticReportRecord {
    pub id: i64,
    pub server_id: i64,
    pub overall_status: String,
    pub summary: String,
    pub checks: serde_json::Value,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProxyRouteRecord {
    pub id: i64,
    pub domain: String,
    pub upstream: String,
    pub tls: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RegistryRecord {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub username: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuditLogRecord {
    pub id: i64,
    pub actor: String,
    pub action: String,
    pub detail: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct TriggeredAlert {
    pub metric_type: String,
    pub severity: String,
    pub message: String,
}

macro_rules! exec_sql {
    ($pool:expr, $sql:expr $(, $arg:expr)*) => {
        match $pool {
            DbPool::Sqlite(p) => {
                sqlx::query($sql)$(.bind($arg))*.execute(p).await?
                    .rows_affected()
            }
            DbPool::MySql(p) => {
                sqlx::query($sql)$(.bind($arg))*.execute(p).await?
                    .rows_affected()
            }
        }
    };
}

macro_rules! insert_id_sql {
    ($pool:expr, $sql:expr $(, $arg:expr)*) => {
        match $pool {
            DbPool::Sqlite(p) => {
                sqlx::query($sql)$(.bind($arg))*.execute(p).await?
                    .last_insert_rowid()
            }
            DbPool::MySql(p) => {
                sqlx::query($sql)$(.bind($arg))*.execute(p).await?
                    .last_insert_id() as i64
            }
        }
    };
}

macro_rules! map_rows {
    ($pool:expr, $sql:expr, [$($arg:expr),*], |$row:ident| $body:expr) => {
        match $pool {
            DbPool::Sqlite(p) => {
                let rows = sqlx::query($sql)$(.bind($arg))*.fetch_all(p).await?;
                rows.into_iter().map(|$row| $body).collect::<Vec<_>>()
            }
            DbPool::MySql(p) => {
                let rows = sqlx::query($sql)$(.bind($arg))*.fetch_all(p).await?;
                rows.into_iter().map(|$row| $body).collect::<Vec<_>>()
            }
        }
    };
}

macro_rules! map_opt {
    ($pool:expr, $sql:expr, [$($arg:expr),*], |$row:ident| $body:expr) => {
        match $pool {
            DbPool::Sqlite(p) => {
                let opt = sqlx::query($sql)$(.bind($arg))*.fetch_optional(p).await?;
                opt.map(|$row| $body)
            }
            DbPool::MySql(p) => {
                let opt = sqlx::query($sql)$(.bind($arg))*.fetch_optional(p).await?;
                opt.map(|$row| $body)
            }
        }
    };
}

impl DbPool {
    pub async fn connect(database_url: &str) -> Result<Self, sqlx::Error> {
        let pool = if database_url.starts_with("mysql://") || database_url.starts_with("mariadb://") {
            let p = MySqlPoolOptions::new()
                .max_connections(10)
                .connect(database_url)
                .await?;
            Self::MySql(p)
        } else {
            let p = SqlitePoolOptions::new()
                .max_connections(10)
                .connect(database_url)
                .await?;
            Self::Sqlite(p)
        };
        pool.ensure_schema().await?;
        Ok(pool)
    }

    pub async fn ensure_schema(&self) -> Result<(), sqlx::Error> {
        let stmts = [
            "CREATE TABLE IF NOT EXISTS users (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                email TEXT NOT NULL UNIQUE,
                password TEXT NOT NULL,
                role TEXT NOT NULL DEFAULT 'viewer',
                is_active INTEGER NOT NULL DEFAULT 1,
                created_at TEXT,
                updated_at TEXT
            )",
            "CREATE TABLE IF NOT EXISTS servers (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                hostname TEXT,
                ip_address TEXT,
                os_name TEXT,
                os_version TEXT,
                kernel_version TEXT,
                arch TEXT,
                cpu_cores INTEGER,
                total_memory_bytes INTEGER,
                api_token_hash TEXT NOT NULL,
                token_prefix TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'offline',
                cpu_warning_threshold REAL NOT NULL DEFAULT 80,
                memory_warning_threshold REAL NOT NULL DEFAULT 85,
                disk_warning_threshold REAL NOT NULL DEFAULT 90,
                uptime_seconds INTEGER,
                last_seen_at TEXT,
                latest_metrics TEXT,
                created_at TEXT,
                updated_at TEXT
            )",
            "CREATE TABLE IF NOT EXISTS metric_snapshots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                server_id INTEGER NOT NULL,
                cpu_percent REAL NOT NULL,
                memory_percent REAL NOT NULL,
                memory_used_bytes INTEGER NOT NULL,
                memory_total_bytes INTEGER NOT NULL,
                disk_percent REAL NOT NULL DEFAULT 0,
                net_rx_bps INTEGER NOT NULL DEFAULT 0,
                net_tx_bps INTEGER NOT NULL DEFAULT 0,
                load_one REAL,
                uptime_seconds INTEGER NOT NULL DEFAULT 0,
                disks TEXT,
                top_processes TEXT,
                recorded_at TEXT NOT NULL,
                created_at TEXT,
                updated_at TEXT
            )",
            "CREATE TABLE IF NOT EXISTS alerts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                server_id INTEGER NOT NULL,
                metric_type TEXT NOT NULL,
                severity TEXT NOT NULL DEFAULT 'warning',
                message TEXT NOT NULL,
                value REAL,
                threshold REAL,
                resolved_at TEXT,
                created_at TEXT,
                updated_at TEXT
            )",
            "CREATE TABLE IF NOT EXISTS notification_channels (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                type TEXT NOT NULL DEFAULT 'webhook',
                url TEXT NOT NULL,
                is_enabled INTEGER NOT NULL DEFAULT 1,
                events TEXT,
                last_triggered_at TEXT,
                created_at TEXT,
                updated_at TEXT
            )",
            "CREATE TABLE IF NOT EXISTS troubleshooting_reports (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                server_id INTEGER NOT NULL,
                triggered_by INTEGER,
                overall_status TEXT NOT NULL DEFAULT 'pass',
                summary TEXT NOT NULL,
                checks TEXT NOT NULL,
                created_at TEXT,
                updated_at TEXT
            )",
            "CREATE TABLE IF NOT EXISTS proxy_routes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                domain TEXT NOT NULL,
                upstream TEXT NOT NULL,
                tls INTEGER NOT NULL DEFAULT 1,
                created_at TEXT
            )",
            "CREATE TABLE IF NOT EXISTS registries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                url TEXT NOT NULL,
                username TEXT NOT NULL DEFAULT '',
                created_at TEXT
            )",
            "CREATE TABLE IF NOT EXISTS audit_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                actor TEXT NOT NULL,
                action TEXT NOT NULL,
                detail TEXT NOT NULL,
                created_at TEXT NOT NULL
            )",
            "CREATE TABLE IF NOT EXISTS app_settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            )",
        ];

        if let Self::Sqlite(p) = self {
            for s in stmts {
                sqlx::query(s).execute(p).await?;
            }
        }
        Ok(())
    }

    pub async fn seed_defaults(&self) -> Result<(), sqlx::Error> {
        let user_count: i64 = match self {
            Self::Sqlite(p) => sqlx::query_scalar("SELECT COUNT(*) FROM users").fetch_one(p).await?,
            Self::MySql(p) => sqlx::query_scalar("SELECT COUNT(*) FROM users").fetch_one(p).await?,
        };
        if user_count == 0 {
            let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
            let hash = bcrypt::hash("password", bcrypt::DEFAULT_COST).unwrap_or_default();
            exec_sql!(
                self,
                "INSERT INTO users (name, email, password, role, is_active, created_at, updated_at) VALUES (?, ?, ?, ?, 1, ?, ?)",
                "Admin NOC",
                "admin@monitoring.local",
                &hash,
                "admin",
                &now,
                &now
            );
            exec_sql!(
                self,
                "INSERT INTO users (name, email, password, role, is_active, created_at, updated_at) VALUES (?, ?, ?, ?, 1, ?, ?)",
                "Site Operator",
                "operator@monitoring.local",
                &hash,
                "operator",
                &now,
                &now
            );
        }

        let srv_count: i64 = match self {
            Self::Sqlite(p) => sqlx::query_scalar("SELECT COUNT(*) FROM servers").fetch_one(p).await?,
            Self::MySql(p) => sqlx::query_scalar("SELECT COUNT(*) FROM servers").fetch_one(p).await?,
        };
        if srv_count == 0 {
            let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
            let tok_hash = crate::auth::sha256_hex("ms_dev_local_agent_token_0123456789abcdef");
            exec_sql!(
                self,
                "INSERT INTO servers (name, api_token_hash, token_prefix, status, cpu_warning_threshold, memory_warning_threshold, disk_warning_threshold, created_at, updated_at) VALUES (?, ?, ?, 'offline', 80.0, 85.0, 90.0, ?, ?)",
                "Local Workstation",
                &tok_hash,
                "ms_dev_loca",
                &now,
                &now
            );
        }
        Ok(())
    }

    pub async fn find_user_by_email(&self, email: &str) -> Result<Option<UserRecord>, sqlx::Error> {
        let sql = "SELECT id, name, email, password, role, is_active FROM users WHERE email = ? LIMIT 1";
        let out = map_opt!(self, sql, [email], |r| {
            let active_num: i64 = r.try_get("is_active").unwrap_or(1);
            UserRecord {
                id: r.get("id"),
                name: r.get("name"),
                email: r.get("email"),
                password: r.get("password"),
                role: r.get("role"),
                is_active: active_num != 0,
            }
        });
        Ok(out)
    }

    pub async fn list_users(&self) -> Result<Vec<UserRecord>, sqlx::Error> {
        let sql = "SELECT id, name, email, password, role, is_active FROM users ORDER BY id ASC";
        let out = map_rows!(self, sql, [], |r| {
            let active_num: i64 = r.try_get("is_active").unwrap_or(1);
            UserRecord {
                id: r.get("id"),
                name: r.get("name"),
                email: r.get("email"),
                password: r.get("password"),
                role: r.get("role"),
                is_active: active_num != 0,
            }
        });
        Ok(out)
    }

    pub async fn create_user(
        &self,
        name: &str,
        email: &str,
        password_hash: &str,
        role: &str,
    ) -> Result<i64, sqlx::Error> {
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let id = insert_id_sql!(
            self,
            "INSERT INTO users (name, email, password, role, is_active, created_at, updated_at) VALUES (?, ?, ?, ?, 1, ?, ?)",
            name,
            email,
            password_hash,
            role,
            &now,
            &now
        );
        Ok(id)
    }

    pub async fn update_user_role(&self, user_id: i64, role: &str, is_active: bool) -> Result<(), sqlx::Error> {
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let active_i: i64 = if is_active { 1 } else { 0 };
        exec_sql!(
            self,
            "UPDATE users SET role = ?, is_active = ?, updated_at = ? WHERE id = ?",
            role,
            active_i,
            &now,
            user_id
        );
        Ok(())
    }

    pub async fn find_server_by_token_hash(&self, token_hash: &str) -> Result<Option<ServerRecord>, sqlx::Error> {
        let sql = "SELECT id, name, hostname, ip_address, os_name, os_version, arch, cpu_cores, total_memory_bytes, \
                   token_prefix, status, cpu_warning_threshold, memory_warning_threshold, disk_warning_threshold, \
                   uptime_seconds, CAST(last_seen_at AS TEXT) AS last_seen_str, latest_metrics \
                   FROM servers WHERE api_token_hash = ? LIMIT 1";
        let out = map_opt!(self, sql, [token_hash], |row| {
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
                cpu_cores: row.try_get("cpu_cores").ok(),
                total_memory_bytes: row.try_get("total_memory_bytes").ok(),
                token_prefix: row.try_get("token_prefix").unwrap_or_default(),
                status: row.get("status"),
                cpu_warning_threshold: row.get("cpu_warning_threshold"),
                memory_warning_threshold: row.get("memory_warning_threshold"),
                disk_warning_threshold: row.get("disk_warning_threshold"),
                uptime_seconds: row.try_get("uptime_seconds").ok(),
                last_seen_at: row.try_get("last_seen_str").ok(),
                latest_metrics,
            }
        });
        Ok(out)
    }

    pub async fn find_server_by_id(&self, server_id: i64) -> Result<Option<ServerRecord>, sqlx::Error> {
        let sql = "SELECT id, name, hostname, ip_address, os_name, os_version, arch, cpu_cores, total_memory_bytes, \
                   token_prefix, status, cpu_warning_threshold, memory_warning_threshold, disk_warning_threshold, \
                   uptime_seconds, CAST(last_seen_at AS TEXT) AS last_seen_str, latest_metrics \
                   FROM servers WHERE id = ? LIMIT 1";
        let out = map_opt!(self, sql, [server_id], |row| {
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
                cpu_cores: row.try_get("cpu_cores").ok(),
                total_memory_bytes: row.try_get("total_memory_bytes").ok(),
                token_prefix: row.try_get("token_prefix").unwrap_or_default(),
                status: row.get("status"),
                cpu_warning_threshold: row.get("cpu_warning_threshold"),
                memory_warning_threshold: row.get("memory_warning_threshold"),
                disk_warning_threshold: row.get("disk_warning_threshold"),
                uptime_seconds: row.try_get("uptime_seconds").ok(),
                last_seen_at: row.try_get("last_seen_str").ok(),
                latest_metrics,
            }
        });
        Ok(out)
    }

    pub async fn list_servers(&self) -> Result<Vec<ServerRecord>, sqlx::Error> {
        let sql = "SELECT id, name, hostname, ip_address, os_name, os_version, arch, cpu_cores, total_memory_bytes, \
                   token_prefix, status, cpu_warning_threshold, memory_warning_threshold, disk_warning_threshold, \
                   uptime_seconds, CAST(last_seen_at AS TEXT) AS last_seen_str, latest_metrics \
                   FROM servers ORDER BY id ASC";
        let out = map_rows!(self, sql, [], |row| {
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
                cpu_cores: row.try_get("cpu_cores").ok(),
                total_memory_bytes: row.try_get("total_memory_bytes").ok(),
                token_prefix: row.try_get("token_prefix").unwrap_or_default(),
                status: row.get("status"),
                cpu_warning_threshold: row.get("cpu_warning_threshold"),
                memory_warning_threshold: row.get("memory_warning_threshold"),
                disk_warning_threshold: row.get("disk_warning_threshold"),
                uptime_seconds: row.try_get("uptime_seconds").ok(),
                last_seen_at: row.try_get("last_seen_str").ok(),
                latest_metrics,
            }
        });
        Ok(out)
    }

    pub async fn create_server(
        &self,
        name: &str,
        token_hash: &str,
        token_prefix: &str,
        cpu_t: f64,
        mem_t: f64,
        disk_t: f64,
    ) -> Result<i64, sqlx::Error> {
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let id = insert_id_sql!(
            self,
            "INSERT INTO servers (name, api_token_hash, token_prefix, status, cpu_warning_threshold, memory_warning_threshold, disk_warning_threshold, created_at, updated_at) VALUES (?, ?, ?, 'offline', ?, ?, ?, ?, ?)",
            name,
            token_hash,
            token_prefix,
            cpu_t,
            mem_t,
            disk_t,
            &now,
            &now
        );
        Ok(id)
    }

    pub async fn delete_server(&self, server_id: i64) -> Result<(), sqlx::Error> {
        exec_sql!(self, "DELETE FROM alerts WHERE server_id = ?", server_id);
        exec_sql!(self, "DELETE FROM metric_snapshots WHERE server_id = ?", server_id);
        exec_sql!(self, "DELETE FROM troubleshooting_reports WHERE server_id = ?", server_id);
        exec_sql!(self, "DELETE FROM servers WHERE id = ?", server_id);
        Ok(())
    }

    pub async fn record_telemetry(
        &self,
        server: &ServerRecord,
        payload: &TelemetryPayload,
        source_ip: Option<&str>,
    ) -> Result<(String, Vec<TriggeredAlert>), sqlx::Error> {
        let now_str = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let disk_percent = payload.disks.iter().map(|d| d.usage_percent).fold(0.0_f64, f64::max);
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
        exec_sql!(
            self,
            insert_snap,
            server.id,
            payload.cpu.usage_percent as f64,
            payload.memory.usage_percent,
            payload.memory.used_bytes as i64,
            payload.memory.total_bytes as i64,
            disk_percent,
            payload.network.rx_bytes_per_sec as i64,
            payload.network.tx_bytes_per_sec as i64,
            payload.cpu.load_avg.one,
            payload.uptime_seconds as i64,
            &disks_json,
            &procs_json,
            &now_str,
            &now_str,
            &now_str
        );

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
                    exec_sql!(
                        self,
                        "UPDATE alerts SET severity = ?, value = ?, threshold = ?, message = ?, updated_at = ? WHERE id = ?",
                        severity, value, threshold, &msg, &now_str, alert_id
                    );
                } else {
                    exec_sql!(
                        self,
                        "INSERT INTO alerts (server_id, metric_type, severity, message, value, threshold, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                        server.id, metric_type, severity, &msg, value, threshold, &now_str, &now_str
                    );
                    new_alerts.push(TriggeredAlert {
                        metric_type: metric_type.to_string(),
                        severity: severity.to_string(),
                        message: msg,
                    });
                }
            } else if let Some(alert_id) = existing_id {
                exec_sql!(
                    self,
                    "UPDATE alerts SET resolved_at = ?, updated_at = ? WHERE id = ?",
                    &now_str, &now_str, alert_id
                );
            }
        }

        let status = if any_active { "warning" } else { "online" };
        let upd_srv = "UPDATE servers SET hostname = COALESCE(?, hostname), ip_address = COALESCE(?, ip_address), \
            os_name = COALESCE(?, os_name), os_version = COALESCE(?, os_version), kernel_version = COALESCE(?, kernel_version), \
            arch = COALESCE(?, arch), cpu_cores = ?, total_memory_bytes = ?, uptime_seconds = ?, \
            last_seen_at = ?, status = ?, latest_metrics = ?, updated_at = ? WHERE id = ?";
        exec_sql!(
            self,
            upd_srv,
            payload.hostname.as_deref(),
            source_ip,
            payload.os_name.as_deref(),
            payload.os_version.as_deref(),
            payload.kernel_version.as_deref(),
            payload.arch.as_str(),
            payload.cpu.cores_count as i64,
            payload.memory.total_bytes as i64,
            payload.uptime_seconds as i64,
            &now_str,
            status,
            &latest_json,
            &now_str,
            server.id
        );

        Ok((status.to_string(), new_alerts))
    }

    pub async fn list_enabled_webhooks(&self) -> Result<Vec<NotificationTarget>, sqlx::Error> {
        let sql = "SELECT id, name, type, url, is_enabled FROM notification_channels WHERE is_enabled = 1";
        let out = map_rows!(self, sql, [], |r| {
            let en: i64 = r.try_get("is_enabled").unwrap_or(1);
            NotificationTarget {
                id: r.get("id"),
                name: r.get("name"),
                kind: r.get("type"),
                url: r.get("url"),
                is_enabled: en != 0,
            }
        });
        Ok(out)
    }

    pub async fn list_all_webhooks(&self) -> Result<Vec<NotificationTarget>, sqlx::Error> {
        let sql = "SELECT id, name, type, url, is_enabled FROM notification_channels ORDER BY id DESC";
        let out = map_rows!(self, sql, [], |r| {
            let en: i64 = r.try_get("is_enabled").unwrap_or(1);
            NotificationTarget {
                id: r.get("id"),
                name: r.get("name"),
                kind: r.get("type"),
                url: r.get("url"),
                is_enabled: en != 0,
            }
        });
        Ok(out)
    }

    pub async fn create_webhook(&self, name: &str, kind: &str, url: &str) -> Result<i64, sqlx::Error> {
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let id = insert_id_sql!(
            self,
            "INSERT INTO notification_channels (name, type, url, is_enabled, events, created_at, updated_at) VALUES (?, ?, ?, 1, '[]', ?, ?)",
            name, kind, url, &now, &now
        );
        Ok(id)
    }

    pub async fn toggle_webhook(&self, id: i64) -> Result<(), sqlx::Error> {
        exec_sql!(self, "UPDATE notification_channels SET is_enabled = CASE WHEN is_enabled = 1 THEN 0 ELSE 1 END WHERE id = ?", id);
        Ok(())
    }

    pub async fn delete_webhook(&self, id: i64) -> Result<(), sqlx::Error> {
        exec_sql!(self, "DELETE FROM notification_channels WHERE id = ?", id);
        Ok(())
    }

    pub async fn get_webhook(&self, id: i64) -> Result<Option<NotificationTarget>, sqlx::Error> {
        let sql = "SELECT id, name, type, url, is_enabled FROM notification_channels WHERE id = ? LIMIT 1";
        let out = map_opt!(self, sql, [id], |r| {
            let en: i64 = r.try_get("is_enabled").unwrap_or(1);
            NotificationTarget {
                id: r.get("id"),
                name: r.get("name"),
                kind: r.get("type"),
                url: r.get("url"),
                is_enabled: en != 0,
            }
        });
        Ok(out)
    }

    pub async fn run_server_diagnostics(
        &self,
        server: &ServerRecord,
        agent_ws_connected: bool,
        docker_available: bool,
        triggered_by: Option<i64>,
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

        let checks = vec![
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
                status: if cpu >= server.cpu_warning_threshold || mem >= server.memory_warning_threshold { "warn".into() } else { "pass".into() },
                detail: format!("CPU {cpu:.1}% (warn {:.1}%), Memory {mem:.1}% (warn {:.1}%)", server.cpu_warning_threshold, server.memory_warning_threshold),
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
                detail: format!("Local daemon reachable: {docker_available}. Reported containers: {}, non-running: {stopped}.", containers.len()),
            },
            TroubleshootingCheck {
                category: "logs".into(),
                name: "Error & Threshold Alerts".into(),
                status: if active_alerts > 0 { "warn".into() } else { "pass".into() },
                detail: format!("{active_alerts} unresolved alerts currently open."),
            },
        ];

        let has_fail = checks.iter().any(|c| c.status == "fail");
        let has_warn = checks.iter().any(|c| c.status == "warn");
        let overall = if has_fail { "fail" } else if has_warn { "warn" } else { "pass" };
        let passed = checks.iter().filter(|c| c.status == "pass").count();
        let summary = format!("{passed}/{} checks passed on {}", checks.len(), server.name);
        let checks_json = serde_json::to_string(&checks).unwrap_or_else(|_| "[]".into());
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();

        exec_sql!(
            self,
            "INSERT INTO troubleshooting_reports (server_id, triggered_by, overall_status, summary, checks, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
            server.id, triggered_by, overall, &summary, &checks_json, &now, &now
        );

        Ok(checks)
    }

    pub async fn list_diagnostic_reports(&self) -> Result<Vec<DiagnosticReportRecord>, sqlx::Error> {
        let sql = "SELECT id, server_id, overall_status, summary, checks, CAST(created_at AS TEXT) AS created_str \
                   FROM troubleshooting_reports ORDER BY id DESC LIMIT 20";
        let out = map_rows!(self, sql, [], |r| {
            let raw: String = r.try_get("checks").unwrap_or_else(|_| "[]".into());
            DiagnosticReportRecord {
                id: r.get("id"),
                server_id: r.get("server_id"),
                overall_status: r.get("overall_status"),
                summary: r.get("summary"),
                checks: serde_json::from_str(&raw).unwrap_or_else(|_| serde_json::json!([])),
                created_at: r.try_get("created_str").unwrap_or_default(),
            }
        });
        Ok(out)
    }

    pub async fn list_active_alerts(&self) -> Result<Vec<AlertRecord>, sqlx::Error> {
        let sql = "SELECT a.id, a.server_id, COALESCE(s.name, 'Unknown') AS server_name, \
                   a.metric_type, a.severity, a.message, CAST(a.resolved_at AS TEXT) AS resolved_str, \
                   CAST(a.created_at AS TEXT) AS created_str \
                   FROM alerts a LEFT JOIN servers s ON s.id = a.server_id \
                   WHERE a.resolved_at IS NULL ORDER BY a.id DESC LIMIT 25";
        let out = map_rows!(self, sql, [], |r| AlertRecord {
            id: r.get("id"),
            server_id: r.get("server_id"),
            server_name: r.get("server_name"),
            metric_type: r.get("metric_type"),
            severity: r.get("severity"),
            message: r.get("message"),
            resolved_at: r.try_get("resolved_str").ok(),
            created_at: r.try_get("created_str").unwrap_or_default(),
        });
        Ok(out)
    }

    pub async fn list_all_alerts(&self) -> Result<Vec<AlertRecord>, sqlx::Error> {
        let sql = "SELECT a.id, a.server_id, COALESCE(s.name, 'Unknown') AS server_name, \
                   a.metric_type, a.severity, a.message, CAST(a.resolved_at AS TEXT) AS resolved_str, \
                   CAST(a.created_at AS TEXT) AS created_str \
                   FROM alerts a LEFT JOIN servers s ON s.id = a.server_id \
                   ORDER BY a.id DESC LIMIT 30";
        let out = map_rows!(self, sql, [], |r| AlertRecord {
            id: r.get("id"),
            server_id: r.get("server_id"),
            server_name: r.get("server_name"),
            metric_type: r.get("metric_type"),
            severity: r.get("severity"),
            message: r.get("message"),
            resolved_at: r.try_get("resolved_str").ok(),
            created_at: r.try_get("created_str").unwrap_or_default(),
        });
        Ok(out)
    }

    pub async fn resolve_alert(&self, alert_id: i64) -> Result<bool, sqlx::Error> {
        let now_str = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let affected = exec_sql!(
            self,
            "UPDATE alerts SET resolved_at = ?, updated_at = ? WHERE id = ?",
            &now_str, &now_str, alert_id
        );
        Ok(affected > 0)
    }

    pub async fn list_server_snapshots(&self, server_id: i64, limit: i64) -> Result<Vec<SnapshotRecord>, sqlx::Error> {
        let sql = "SELECT CAST(recorded_at AS TEXT) AS rec_str, cpu_percent, memory_percent, disk_percent, net_rx_bps, net_tx_bps \
                   FROM metric_snapshots WHERE server_id = ? ORDER BY recorded_at DESC LIMIT ?";
        let mut items = map_rows!(self, sql, [server_id, limit], |r| {
            let raw_time: String = r.try_get("rec_str").unwrap_or_default();
            let short_time = raw_time.split_whitespace().nth(1).unwrap_or(&raw_time).to_string();
            SnapshotRecord {
                time: short_time,
                cpu_percent: r.get("cpu_percent"),
                memory_percent: r.get("memory_percent"),
                disk_percent: r.get("disk_percent"),
                net_rx_bps: r.get("net_rx_bps"),
                net_tx_bps: r.get("net_tx_bps"),
            }
        });
        items.reverse();
        Ok(items)
    }

    pub async fn list_server_alerts(&self, server_id: i64, limit: i64) -> Result<Vec<AlertRecord>, sqlx::Error> {
        let sql = "SELECT a.id, a.server_id, COALESCE(s.name, 'Unknown') AS server_name, \
                   a.metric_type, a.severity, a.message, CAST(a.resolved_at AS TEXT) AS resolved_str, \
                   CAST(a.created_at AS TEXT) AS created_str \
                   FROM alerts a LEFT JOIN servers s ON s.id = a.server_id \
                   WHERE a.server_id = ? ORDER BY a.id DESC LIMIT ?";
        let out = map_rows!(self, sql, [server_id, limit], |r| AlertRecord {
            id: r.get("id"),
            server_id: r.get("server_id"),
            server_name: r.get("server_name"),
            metric_type: r.get("metric_type"),
            severity: r.get("severity"),
            message: r.get("message"),
            resolved_at: r.try_get("resolved_str").ok(),
            created_at: r.try_get("created_str").unwrap_or_default(),
        });
        Ok(out)
    }

    pub async fn list_proxy_routes(&self) -> Result<Vec<ProxyRouteRecord>, sqlx::Error> {
        let sql = "SELECT id, domain, upstream, tls FROM proxy_routes ORDER BY id DESC";
        let out = map_rows!(self, sql, [], |r| {
            let tls_i: i64 = r.try_get("tls").unwrap_or(1);
            ProxyRouteRecord {
                id: r.get("id"),
                domain: r.get("domain"),
                upstream: r.get("upstream"),
                tls: tls_i != 0,
            }
        });
        Ok(out)
    }

    pub async fn create_proxy_route(&self, domain: &str, upstream: &str, tls: bool) -> Result<i64, sqlx::Error> {
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let tls_i: i64 = if tls { 1 } else { 0 };
        let id = insert_id_sql!(
            self,
            "INSERT INTO proxy_routes (domain, upstream, tls, created_at) VALUES (?, ?, ?, ?)",
            domain, upstream, tls_i, &now
        );
        Ok(id)
    }

    pub async fn delete_proxy_route(&self, id: i64) -> Result<(), sqlx::Error> {
        exec_sql!(self, "DELETE FROM proxy_routes WHERE id = ?", id);
        Ok(())
    }

    pub async fn list_registries(&self) -> Result<Vec<RegistryRecord>, sqlx::Error> {
        let sql = "SELECT id, name, url, username FROM registries ORDER BY id DESC";
        let out = map_rows!(self, sql, [], |r| RegistryRecord {
            id: r.get("id"),
            name: r.get("name"),
            url: r.get("url"),
            username: r.try_get("username").unwrap_or_default(),
        });
        Ok(out)
    }

    pub async fn create_registry(&self, name: &str, url: &str, username: &str) -> Result<i64, sqlx::Error> {
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let id = insert_id_sql!(
            self,
            "INSERT INTO registries (name, url, username, created_at) VALUES (?, ?, ?, ?)",
            name, url, username, &now
        );
        Ok(id)
    }

    pub async fn delete_registry(&self, id: i64) -> Result<(), sqlx::Error> {
        exec_sql!(self, "DELETE FROM registries WHERE id = ?", id);
        Ok(())
    }

    pub async fn add_audit_log(&self, actor: &str, action: &str, detail: &str) {
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        match self {
            Self::Sqlite(p) => {
                let _ = sqlx::query("INSERT INTO audit_logs (actor, action, detail, created_at) VALUES (?, ?, ?, ?)")
                    .bind(actor).bind(action).bind(detail).bind(&now).execute(p).await;
            }
            Self::MySql(p) => {
                let _ = sqlx::query("INSERT INTO audit_logs (actor, action, detail, created_at) VALUES (?, ?, ?, ?)")
                    .bind(actor).bind(action).bind(detail).bind(&now).execute(p).await;
            }
        }
    }

    pub async fn list_audit_logs(&self) -> Result<Vec<AuditLogRecord>, sqlx::Error> {
        let sql = "SELECT id, actor, action, detail, created_at FROM audit_logs ORDER BY id DESC LIMIT 50";
        let out = map_rows!(self, sql, [], |r| AuditLogRecord {
            id: r.get("id"),
            actor: r.get("actor"),
            action: r.get("action"),
            detail: r.get("detail"),
            created_at: r.get("created_at"),
        });
        Ok(out)
    }

    pub async fn get_setting(&self, key: &str, default: &str) -> String {
        let sql = "SELECT value FROM app_settings WHERE key = ? LIMIT 1";
        let res = match self {
            Self::Sqlite(p) => sqlx::query_scalar::<_, String>(sql).bind(key).fetch_optional(p).await.ok().flatten(),
            Self::MySql(p) => sqlx::query_scalar::<_, String>(sql).bind(key).fetch_optional(p).await.ok().flatten(),
        };
        res.unwrap_or_else(|| default.to_string())
    }

    pub async fn set_setting(&self, key: &str, value: &str) -> Result<(), sqlx::Error> {
        exec_sql!(
            self,
            "INSERT INTO app_settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            key, value
        );
        Ok(())
    }
}
