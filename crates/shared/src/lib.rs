use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryPayload {
    pub hostname: Option<String>,
    pub os_name: Option<String>,
    pub os_version: Option<String>,
    pub kernel_version: Option<String>,
    pub arch: String,
    pub uptime_seconds: u64,
    pub collected_at: String,
    pub cpu: CpuMetrics,
    pub memory: MemoryMetrics,
    pub disks: Vec<DiskMetrics>,
    pub network: NetworkMetrics,
    #[serde(default)]
    pub top_processes: Vec<ProcessMetrics>,
    #[serde(default)]
    pub services: Vec<ServiceStatus>,
    #[serde(default)]
    pub containers: Vec<ContainerSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuMetrics {
    pub usage_percent: f32,
    pub cores_count: usize,
    #[serde(default)]
    pub per_core: Vec<f32>,
    pub load_avg: LoadAverageMetrics,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadAverageMetrics {
    pub one: f64,
    pub five: f64,
    pub fifteen: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryMetrics {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub usage_percent: f64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskMetrics {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub usage_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkMetrics {
    pub rx_bytes_total: u64,
    pub tx_bytes_total: u64,
    pub rx_bytes_per_sec: u64,
    pub tx_bytes_per_sec: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessMetrics {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub name: String,
    pub status: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerSummary {
    pub id: String,
    pub name: String,
    pub image: String,
    pub runtime: String,
    pub state: String,
    pub status: String,
    #[serde(default)]
    pub ports: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthClaims {
    pub sub: i64,
    pub email: String,
    pub name: String,
    pub role: String,
    pub exp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TroubleshootingCheck {
    pub category: String,
    pub name: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsBroadcastEvent {
    Telemetry {
        server_id: i64,
        server_name: String,
        status: String,
        cpu_percent: f64,
        memory_percent: f64,
        disk_percent: f64,
        net_rx_bps: u64,
        net_tx_bps: u64,
        uptime_seconds: u64,
        containers_count: usize,
        recorded_at: String,
    },
    Alert {
        server_id: i64,
        server_name: String,
        metric_type: String,
        severity: String,
        message: String,
        created_at: String,
    },
    ContainerEvent {
        server_id: i64,
        container_id: String,
        action: String,
        status: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentRpcRequest {
    TerminalInput { session_id: String, command: String },
    ContainerAction { request_id: String, runtime: String, container_id: String, action: String },
    ContainerLogs { request_id: String, runtime: String, container_id: String, tail: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentRpcResponse {
    TerminalOutput { session_id: String, output: String, exit_code: Option<i32> },
    ContainerActionResult { request_id: String, ok: bool, message: String },
    ContainerLogsResult { request_id: String, ok: bool, lines: Vec<String>, error: Option<String> },
}
