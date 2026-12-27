use crate::containers::collect_containers;
use chrono::Utc;
use pulsenode_shared::{
    CpuMetrics, DiskMetrics, LoadAverageMetrics, MemoryMetrics, NetworkMetrics, ProcessMetrics,
    ServiceStatus, TelemetryPayload,
};
use std::collections::HashSet;
use std::time::Instant;
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};
use tokio::process::Command;

pub struct SystemCollector {
    system: System,
    disks: Disks,
    networks: Networks,
    last_net_totals: Option<(u64, u64, Instant)>,
}

impl SystemCollector {
    pub fn new() -> Self {
        let mut system = System::new_all();
        system.refresh_all();
        let disks = Disks::new_with_refreshed_list();
        let networks = Networks::new_with_refreshed_list();

        Self {
            system,
            disks,
            networks,
            last_net_totals: None,
        }
    }

    pub async fn collect(&mut self) -> TelemetryPayload {
        self.system.refresh_cpu_all();
        self.system.refresh_memory();
        self.system.refresh_processes(ProcessesToUpdate::All, true);
        self.disks.refresh(true);
        self.networks.refresh(true);

        let load = System::load_average();
        let per_core: Vec<f32> = self
            .system
            .cpus()
            .iter()
            .map(|c| (c.cpu_usage() * 100.0).round() / 100.0)
            .collect();

        let total_mem = self.system.total_memory();
        let used_mem = self.system.used_memory();
        let avail_mem = self.system.available_memory();
        let mem_pct = if total_mem > 0 {
            ((used_mem as f64 / total_mem as f64) * 10000.0).round() / 100.0
        } else {
            0.0
        };

        let disks = self.collect_disks();
        let network = self.collect_network();
        let top_processes = self.collect_top_processes(10);
        let (services, containers) = tokio::join!(collect_services(10), collect_containers());

        TelemetryPayload {
            hostname: System::host_name(),
            os_name: System::name(),
            os_version: System::os_version(),
            kernel_version: System::kernel_version(),
            arch: System::cpu_arch(),
            uptime_seconds: System::uptime(),
            collected_at: Utc::now().to_rfc3339(),
            cpu: CpuMetrics {
                usage_percent: (self.system.global_cpu_usage() * 100.0).round() / 100.0,
                cores_count: self.system.cpus().len().max(1),
                per_core,
                load_avg: LoadAverageMetrics {
                    one: load.one,
                    five: load.five,
                    fifteen: load.fifteen,
                },
            },
            memory: MemoryMetrics {
                total_bytes: total_mem,
                used_bytes: used_mem,
                available_bytes: avail_mem,
                usage_percent: mem_pct,
                swap_total_bytes: self.system.total_swap(),
                swap_used_bytes: self.system.used_swap(),
            },
            disks,
            network,
            top_processes,
            services,
            containers,
        }
    }

    fn collect_disks(&self) -> Vec<DiskMetrics> {
        let mut seen_mounts = HashSet::new();
        let mut result = Vec::new();

        for disk in self.disks.list() {
            let total = disk.total_space();
            if total == 0 {
                continue;
            }
            let mount = disk.mount_point().to_string_lossy().to_string();
            if !seen_mounts.insert(mount.clone()) {
                continue;
            }
            let available = disk.available_space();
            let used = total.saturating_sub(available);
            let usage_percent = ((used as f64 / total as f64) * 10000.0).round() / 100.0;

            result.push(DiskMetrics {
                name: disk.name().to_string_lossy().to_string(),
                mount_point: mount,
                file_system: disk.file_system().to_string_lossy().to_string(),
                total_bytes: total,
                available_bytes: available,
                used_bytes: used,
                usage_percent,
            });
        }

        result
    }

    fn collect_network(&mut self) -> NetworkMetrics {
        let mut rx_total: u64 = 0;
        let mut tx_total: u64 = 0;

        for (_iface, data) in self.networks.list() {
            rx_total = rx_total.saturating_add(data.total_received());
            tx_total = tx_total.saturating_add(data.total_transmitted());
        }

        let now = Instant::now();
        let (rx_bps, tx_bps) = match self.last_net_totals {
            Some((prev_rx, prev_tx, prev_time)) => {
                let elapsed = now.duration_since(prev_time).as_secs_f64().max(0.1);
                let drx = rx_total.saturating_sub(prev_rx) as f64 / elapsed;
                let dtx = tx_total.saturating_sub(prev_tx) as f64 / elapsed;
                (drx.round() as u64, dtx.round() as u64)
            }
            None => (0, 0),
        };

        self.last_net_totals = Some((rx_total, tx_total, now));

        NetworkMetrics {
            rx_bytes_total: rx_total,
            tx_bytes_total: tx_total,
            rx_bytes_per_sec: rx_bps,
            tx_bytes_per_sec: tx_bps,
        }
    }

    fn collect_top_processes(&self, limit: usize) -> Vec<ProcessMetrics> {
        let mut procs: Vec<ProcessMetrics> = self
            .system
            .processes()
            .iter()
            .map(|(pid, proc_info)| ProcessMetrics {
                pid: pid.as_u32(),
                name: proc_info.name().to_string_lossy().to_string(),
                cpu_percent: (proc_info.cpu_usage() * 100.0).round() / 100.0,
                memory_bytes: proc_info.memory(),
            })
            .collect();

        procs.sort_by(|a, b| {
            b.cpu_percent
                .partial_cmp(&a.cpu_percent)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.memory_bytes.cmp(&a.memory_bytes))
        });
        procs.truncate(limit);
        procs
    }
}

async fn collect_services(limit: usize) -> Vec<ServiceStatus> {
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(out) = Command::new("systemctl")
            .args(["list-units", "--type=service", "--no-pager", "--no-legend"])
            .output()
            .await
        {
            if out.status.success() {
                return String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .take(limit)
                    .filter_map(|line| {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        if parts.len() >= 4 {
                            Some(ServiceStatus {
                                name: parts[0].to_string(),
                                status: parts[3].to_string(),
                                description: parts[4..].join(" "),
                            })
                        } else {
                            None
                        }
                    })
                    .collect();
            }
        }
        Vec::new()
    }

    #[cfg(target_os = "windows")]
    {
        let Ok(out) = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Get-Service | Select-Object -First 10 Name, Status, DisplayName | ConvertTo-Json -Compress",
            ])
            .output()
            .await
        else {
            return Vec::new();
        };
        if !out.status.success() {
            return Vec::new();
        }
        let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
            return Vec::new();
        };
        let items = match val {
            serde_json::Value::Array(arr) => arr,
            obj @ serde_json::Value::Object(_) => vec![obj],
            _ => Vec::new(),
        };
        items
            .into_iter()
            .take(limit)
            .map(|item| {
                let status_code = item.get("Status").and_then(|s| s.as_i64()).unwrap_or(0);
                let status = if status_code == 4 { "running" } else { "stopped" }.to_string();
                ServiceStatus {
                    name: item.get("Name").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                    status,
                    description: item.get("DisplayName").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn collects_valid_host_snapshot() {
        let mut collector = SystemCollector::new();
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let payload = collector.collect().await;

        assert!(payload.cpu.cores_count >= 1);
        assert!(payload.memory.total_bytes > 0);
        assert!(payload.memory.usage_percent >= 0.0 && payload.memory.usage_percent <= 100.0);
    }
}
