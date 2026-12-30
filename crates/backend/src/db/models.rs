use serde::{Deserialize, Serialize};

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
    pub provider: String,
    pub connection_mode: String,
    pub ssh_host: Option<String>,
    pub ssh_port: i64,
    pub ssh_user: Option<String>,
    #[serde(skip_serializing)]
    pub ssh_password: Option<String>,
}

fn default_wa_preset() -> String {
    "generic".to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelConfig {
    #[serde(default)]
    pub target: String,
    #[serde(default = "default_wa_preset")]
    pub wa_preset: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_true")]
    pub on_container_down: bool,
    #[serde(default = "default_true")]
    pub on_resource_high: bool,
    #[serde(default = "default_true")]
    pub on_recovery: bool,
}

impl Default for ChannelConfig {
    fn default() -> Self {
        Self {
            target: String::new(),
            wa_preset: default_wa_preset(),
            api_key: String::new(),
            on_container_down: true,
            on_resource_high: true,
            on_recovery: true,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct NotificationTarget {
    pub id: i64,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub is_enabled: bool,
    pub config: ChannelConfig,
    pub last_triggered_at: Option<String>,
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
    pub resolved: bool,
}
