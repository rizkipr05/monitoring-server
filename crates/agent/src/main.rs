mod collector;
mod containers;

use clap::Parser;
use collector::SystemCollector;
use containers::{fetch_container_logs, run_container_action};
use futures_util::{SinkExt, StreamExt};
use pulsenode_shared::{AgentRpcRequest, AgentRpcResponse};
use reqwest::Client;
use std::time::Duration;
use tokio::process::Command;
use tokio_tungstenite::{connect_async, tungstenite::Message};

#[derive(Debug, Parser)]
#[command(name = "monitoring-agent", version, about = "PulseNode Rust host & container agent")]
struct Cli {
    /// Base URL of the PulseNode Rust Web Service (e.g. http://127.0.0.1:8000)
    #[arg(long, env = "MONITOR_SERVER_URL", default_value = "http://127.0.0.1:8000")]
    server_url: String,

    /// Agent bearer token generated in the PulseNode dashboard
    #[arg(long, env = "MONITOR_AGENT_TOKEN", default_value = "")]
    token: String,

    /// Polling interval in seconds
    #[arg(long, env = "MONITOR_INTERVAL_SECS", default_value_t = 1)]
    interval: u64,

    /// Collect one snapshot and exit
    #[arg(long, default_value_t = false)]
    once: bool,

    /// Print collected telemetry JSON to stdout without sending HTTP/WS requests
    #[arg(long, default_value_t = false)]
    dry_run: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    if !cli.dry_run && cli.token.trim().is_empty() {
        eprintln!("Error: --token (or MONITOR_AGENT_TOKEN) is required unless --dry-run is enabled.");
        std::process::exit(2);
    }

    let base_url = cli.server_url.trim_end_matches('/').to_string();
    let endpoint = format!("{base_url}/api/v1/ingest");
    let client = Client::builder().timeout(Duration::from_secs(10)).build()?;

    let mut collector = SystemCollector::new();
    tokio::time::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL.max(Duration::from_millis(250))).await;

    if !cli.dry_run && !cli.once {
        let ws_base = base_url
            .replacen("https://", "wss://", 1)
            .replacen("http://", "ws://", 1);
        let ws_url = format!("{ws_base}/ws/agent?token={}", cli.token.trim());
        tokio::spawn(async move {
            run_agent_ws_loop(ws_url).await;
        });
    }

    let interval = Duration::from_secs(cli.interval.max(1));

    loop {
        let payload = collector.collect().await;

        if cli.dry_run {
            println!("{}", serde_json::to_string_pretty(&payload)?);
        } else {
            match client
                .post(&endpoint)
                .bearer_auth(cli.token.trim())
                .json(&payload)
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => {
                    println!(
                        "[{}] Sent metrics: cpu={:.1}% mem={:.1}% containers={} services={}",
                        payload.collected_at,
                        payload.cpu.usage_percent,
                        payload.memory.usage_percent,
                        payload.containers.len(),
                        payload.services.len()
                    );
                }
                Ok(resp) => {
                    let status = resp.status();
                    let body = resp.text().await.unwrap_or_default();
                    eprintln!("[{}] Server rejected metrics ({}): {}", payload.collected_at, status, body);
                }
                Err(err) => {
                    eprintln!("[{}] Failed to reach {}: {}", payload.collected_at, endpoint, err);
                }
            }
        }

        if cli.once {
            break;
        }

        tokio::select! {
            _ = tokio::time::sleep(interval) => {}
            _ = tokio::signal::ctrl_c() => {
                println!("Received Ctrl+C, shutting down agent.");
                break;
            }
        }
    }

    Ok(())
}

async fn run_agent_ws_loop(ws_url: String) {
    loop {
        match connect_async(&ws_url).await {
            Ok((ws_stream, _)) => {
                println!("Connected bidirectional WebSocket RPC channel");
                let (mut write, mut read) = ws_stream.split();

                while let Some(msg) = read.next().await {
                    let Ok(Message::Text(text)) = msg else {
                        continue;
                    };
                    let Ok(req) = serde_json::from_str::<AgentRpcRequest>(&text) else {
                        continue;
                    };
                    let resp = handle_rpc(req).await;
                    if let Ok(json) = serde_json::to_string(&resp) {
                        if write.send(Message::Text(json.into())).await.is_err() {
                            break;
                        }
                    }
                }
            }
            Err(err) => {
                eprintln!("Agent WS reconnect in 5s ({err})");
            }
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

async fn handle_rpc(req: AgentRpcRequest) -> AgentRpcResponse {
    match req {
        AgentRpcRequest::TerminalInput { session_id, command } => {
            #[cfg(target_os = "windows")]
            let out = Command::new("powershell")
                .args(["-NoProfile", "-Command", &command])
                .output()
                .await;

            #[cfg(not(target_os = "windows"))]
            let out = Command::new("sh").args(["-lc", &command]).output().await;

            match out {
                Ok(res) => {
                    let combined = format!(
                        "{}{}",
                        String::from_utf8_lossy(&res.stdout),
                        String::from_utf8_lossy(&res.stderr)
                    );
                    AgentRpcResponse::TerminalOutput {
                        session_id,
                        output: combined.trim_end().to_string(),
                        exit_code: res.status.code(),
                    }
                }
                Err(e) => AgentRpcResponse::TerminalOutput {
                    session_id,
                    output: format!("Execution failed: {e}"),
                    exit_code: Some(1),
                },
            }
        }
        AgentRpcRequest::ContainerAction {
            request_id,
            runtime,
            container_id,
            action,
        } => match run_container_action(&runtime, &container_id, &action).await {
            Ok(message) => AgentRpcResponse::ContainerActionResult {
                request_id,
                ok: true,
                message,
            },
            Err(message) => AgentRpcResponse::ContainerActionResult {
                request_id,
                ok: false,
                message,
            },
        },
        AgentRpcRequest::ContainerLogs {
            request_id,
            runtime,
            container_id,
            tail,
        } => match fetch_container_logs(&runtime, &container_id, tail).await {
            Ok(lines) => AgentRpcResponse::ContainerLogsResult {
                request_id,
                ok: true,
                lines,
                error: None,
            },
            Err(err) => AgentRpcResponse::ContainerLogsResult {
                request_id,
                ok: false,
                lines: Vec::new(),
                error: Some(err),
            },
        },
    }
}
