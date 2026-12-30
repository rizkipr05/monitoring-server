use crate::auth::{extract_bearer, require_operator, sha256_hex, verify_user_token};
use crate::services::container_runtime::fetch_local_container_logs;
use crate::state::AppState;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Path, Query, State, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use pulsenode_shared::{AgentRpcRequest, AgentRpcResponse};
use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::sync::mpsc;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct WsAuthQuery {
    pub token: Option<String>,
    pub runtime: Option<String>,
    pub q: Option<String>,
    pub cols: Option<u16>,
    pub rows: Option<u16>,
}

pub async fn ws_telemetry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<WsAuthQuery>,
    ws: WebSocketUpgrade,
) -> Result<impl IntoResponse, StatusCode> {
    let token = extract_bearer(&headers, query.token.as_deref()).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;
    Ok(ws.on_upgrade(move |socket| handle_telemetry_ws(socket, state)))
}

async fn handle_telemetry_ws(mut socket: WebSocket, state: AppState) {
    let mut rx = state.events_tx.subscribe();
    let _ = socket
        .send(Message::Text(
            serde_json::json!({ "type": "connected", "message": "PulseNode live telemetry stream ready" })
                .to_string()
                .into(),
        ))
        .await;

    loop {
        tokio::select! {
            evt = rx.recv() => {
                match evt {
                    Ok(event) => {
                        if let Ok(json) = serde_json::to_string(&event) {
                            if socket.send(Message::Text(json.into())).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
            msg = socket.recv() => {
                if msg.is_none() || matches!(msg, Some(Ok(Message::Close(_)) | Err(_))) {
                    break;
                }
            }
        }
    }
}

pub async fn ws_agent(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<WsAuthQuery>,
    ws: WebSocketUpgrade,
) -> Result<impl IntoResponse, StatusCode> {
    let token = extract_bearer(&headers, query.token.as_deref()).ok_or(StatusCode::UNAUTHORIZED)?;
    let hash = sha256_hex(&token);
    let server = state
        .db
        .find_server_by_token_hash(&hash)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::UNAUTHORIZED)?;

    Ok(ws.on_upgrade(move |socket| handle_agent_ws(socket, state, server.id)))
}

async fn handle_agent_ws(mut socket: WebSocket, state: AppState, server_id: i64) {
    let (tx, mut rx) = mpsc::channel::<AgentRpcRequest>(64);
    state.agents.write().await.insert(server_id, tx);
    tracing::info!(server_id, "Agent WebSocket connected");

    loop {
        tokio::select! {
            Some(req) = rx.recv() => {
                if let Ok(json) = serde_json::to_string(&req) {
                    if socket.send(Message::Text(json.into())).await.is_err() {
                        break;
                    }
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(resp) = serde_json::from_str::<AgentRpcResponse>(&text) {
                            match &resp {
                                AgentRpcResponse::TerminalOutput { session_id, .. } => {
                                    if let Some(term_tx) = state.terminal_sessions.read().await.get(session_id).cloned() {
                                        let _ = term_tx.send(resp).await;
                                    }
                                }
                                AgentRpcResponse::ContainerActionResult { request_id, .. }
                                | AgentRpcResponse::ContainerLogsResult { request_id, .. } => {
                                    if let Some(waiter) = state.pending_rpc.write().await.remove(request_id) {
                                        let _ = waiter.send(resp);
                                    }
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }

    state.agents.write().await.remove(&server_id);
    tracing::info!(server_id, "Agent WebSocket disconnected");
}

pub async fn ws_terminal(
    State(state): State<AppState>,
    Path(server_id): Path<i64>,
    headers: HeaderMap,
    Query(query): Query<WsAuthQuery>,
    ws: WebSocketUpgrade,
) -> Result<impl IntoResponse, StatusCode> {
    let token = extract_bearer(&headers, query.token.as_deref()).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims = verify_user_token(&token, &state.jwt_secret)?;
    require_operator(&claims)?;

    let cols = query.cols.unwrap_or(120);
    let rows = query.rows.unwrap_or(32);
    Ok(ws.on_upgrade(move |socket| handle_terminal_ws(socket, state, server_id, claims.email, cols, rows)))
}

async fn handle_ssh_pty_ws(
    mut socket: WebSocket,
    mut child: tokio::process::Child,
) {
    let Some(mut stdin) = child.stdin.take() else { return; };
    let Some(mut stdout) = child.stdout.take() else { return; };
    let mut stderr = child.stderr.take();

    let mut out_buf = [0u8; 4096];
    let mut err_buf = [0u8; 2048];

    loop {
        tokio::select! {
            res = stdout.read(&mut out_buf) => {
                match res {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let txt = String::from_utf8_lossy(&out_buf[..n]).into_owned();
                        if socket.send(Message::Text(txt.into())).await.is_err() {
                            break;
                        }
                    }
                }
            }
            res = async {
                match stderr.as_mut() {
                    Some(e) => e.read(&mut err_buf).await,
                    None => std::future::pending().await,
                }
            } => {
                if let Ok(n) = res {
                    if n > 0 {
                        let txt = String::from_utf8_lossy(&err_buf[..n]).into_owned();
                        let _ = socket.send(Message::Text(txt.into())).await;
                    }
                }
            }
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        if stdin.write_all(text.as_bytes()).await.is_err() {
                            break;
                        }
                        let _ = stdin.flush().await;
                    }
                    Some(Ok(Message::Binary(bytes))) => {
                        if stdin.write_all(&bytes).await.is_err() {
                            break;
                        }
                        let _ = stdin.flush().await;
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }

    let _ = child.kill().await;
}

async fn handle_terminal_ws(
    mut socket: WebSocket,
    state: AppState,
    server_id: i64,
    user_email: String,
    cols: u16,
    rows: u16,
) {
    let server_rec = state.db.find_server_by_id(server_id).await.ok().flatten();
    if let Some(ref srv) = server_rec {
        let has_ssh_creds = srv.ssh_host.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false)
            && srv.ssh_user.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
        if srv.connection_mode == "ssh" || has_ssh_creds {
            match crate::services::ssh_manager::spawn_ssh_pty_child(srv, &state.jwt_secret, cols, rows) {
                Ok(child) => {
                    handle_ssh_pty_ws(socket, child).await;
                    return;
                }
                Err(e) => {
                    let _ = socket.send(Message::Text(format!("\r\n\x1b[31mSSH error: {e}\x1b[0m\r\n").into())).await;
                    return;
                }
            }
        }
    }

    let session_id = Uuid::new_v4().to_string();
    let (term_tx, mut term_rx) = mpsc::channel::<AgentRpcResponse>(64);
    state.terminal_sessions.write().await.insert(session_id.clone(), term_tx);

    let mode = if state.has_agent(server_id).await { "remote-agent" } else { "local-host" };
    let label = server_rec.as_ref().map(|s| s.name.as_str()).unwrap_or("node");
    let banner = format!(
        "\r\n\x1b[36mPulseNode Web Terminal\x1b[0m | server=#{server_id} ({label}) | mode={mode} | user={user_email}\r\n$ "
    );
    let _ = socket.send(Message::Text(banner.into())).await;

    let mut line_buf = String::new();

    loop {
        tokio::select! {
            Some(AgentRpcResponse::TerminalOutput { output, .. }) = term_rx.recv() => {
                let normalized = output.replace('\n', "\r\n");
                if socket.send(Message::Text(format!("{normalized}\r\n$ ").into())).await.is_err() {
                    break;
                }
            }
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        for ch in text.chars() {
                            match ch {
                                '\r' | '\n' => {
                                    let cmd = line_buf.trim().to_string();
                                    line_buf.clear();
                                    let _ = socket.send(Message::Text("\r\n".into())).await;
                                    if cmd.is_empty() {
                                        let _ = socket.send(Message::Text("$ ".into())).await;
                                        continue;
                                    }

                                    if let Some(agent_tx) = state.agents.read().await.get(&server_id).cloned() {
                                        let _ = agent_tx.send(AgentRpcRequest::TerminalInput {
                                            session_id: session_id.clone(),
                                            command: cmd,
                                        }).await;
                                    } else if let Some(srv) = state.db.find_server_by_id(server_id).await.ok().flatten().filter(|s| s.connection_mode == "ssh") {
                                        let output = match crate::services::ssh_manager::run_ssh_on_server(&srv, &state.jwt_secret, &cmd).await {
                                            Ok(out) => if out.trim().is_empty() { "(ok)".into() } else { out.trim_end().to_string() },
                                            Err(e) => format!("SSH error: {e}"),
                                        };
                                        let normalized = output.replace('\n', "\r\n");
                                        if socket.send(Message::Text(format!("{normalized}\r\n$ ").into())).await.is_err() {
                                            break;
                                        }
                                    } else {
                                        let output = execute_local_shell(&cmd).await;
                                        let normalized = output.replace('\n', "\r\n");
                                        if socket.send(Message::Text(format!("{normalized}\r\n$ ").into())).await.is_err() {
                                            break;
                                        }
                                    }
                                }
                                '\x7f' | '\x08' => {
                                    if line_buf.pop().is_some() {
                                        let _ = socket.send(Message::Text("\x08 \x08".into())).await;
                                    }
                                }
                                c if !c.is_control() => {
                                    line_buf.push(c);
                                    let _ = socket.send(Message::Text(c.to_string().into())).await;
                                }
                                _ => {}
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }

    state.terminal_sessions.write().await.remove(&session_id);
}

pub async fn ws_container_logs(
    State(state): State<AppState>,
    Path((server_id, container_id)): Path<(i64, String)>,
    headers: HeaderMap,
    Query(query): Query<WsAuthQuery>,
    ws: WebSocketUpgrade,
) -> Result<impl IntoResponse, StatusCode> {
    let token = extract_bearer(&headers, query.token.as_deref()).ok_or(StatusCode::UNAUTHORIZED)?;
    verify_user_token(&token, &state.jwt_secret)?;
    let runtime = query.runtime.unwrap_or_else(|| "docker".to_string());
    let filter = query.q.unwrap_or_default().to_lowercase();

    Ok(ws.on_upgrade(move |socket| handle_logs_ws(socket, state, server_id, runtime, container_id, filter)))
}

async fn handle_logs_ws(
    mut socket: WebSocket,
    state: AppState,
    server_id: i64,
    runtime: String,
    container_id: String,
    filter: String,
) {
    let mut ticker = tokio::time::interval(std::time::Duration::from_secs(2));
    let mut last_sent = String::new();

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                let lines = if state.has_agent(server_id).await {
                    let req_id = Uuid::new_v4().to_string();
                    match state.send_agent_rpc(
                        server_id,
                        AgentRpcRequest::ContainerLogs {
                            request_id: req_id.clone(),
                            runtime: runtime.clone(),
                            container_id: container_id.clone(),
                            tail: 100,
                        },
                        req_id,
                    ).await {
                        Ok(AgentRpcResponse::ContainerLogsResult { ok: true, lines, .. }) => lines,
                        Ok(AgentRpcResponse::ContainerLogsResult { error, .. }) => {
                            vec![format!("[error] {}", error.unwrap_or_else(|| "Unable to fetch logs".into()))]
                        }
                        _ => vec!["[error] Agent RPC failed".into()],
                    }
                } else if let Some(srv) = state.db.find_server_by_id(server_id).await.ok().flatten().filter(|s| s.connection_mode == "ssh") {
                    match crate::services::ssh_manager::fetch_ssh_container_logs(&srv, &state.jwt_secret, &runtime, &container_id, 100).await {
                        Ok(l) => l,
                        Err(e) => vec![format!("[ssh-error] {e}")],
                    }
                } else {
                    match fetch_local_container_logs(&runtime, &container_id, 100).await {
                        Ok(l) => l,
                        Err(e) => vec![format!("[error] {e}")],
                    }
                };

                let filtered: Vec<String> = if filter.is_empty() {
                    lines
                } else {
                    lines.into_iter().filter(|l| l.to_lowercase().contains(&filter)).collect()
                };

                let joined = filtered.join("\n");
                if joined != last_sent {
                    last_sent = joined;
                    let payload = serde_json::json!({ "lines": filtered }).to_string();
                    if socket.send(Message::Text(payload.into())).await.is_err() {
                        break;
                    }
                }
            }
            msg = socket.recv() => {
                if msg.is_none() || matches!(msg, Some(Ok(Message::Close(_)) | Err(_))) {
                    break;
                }
            }
        }
    }
}

pub async fn execute_local_shell(cmd: &str) -> String {
    #[cfg(target_os = "windows")]
    let output = Command::new("powershell").args(["-NoProfile", "-Command", cmd]).output().await;
    #[cfg(not(target_os = "windows"))]
    let output = Command::new("sh").args(["-lc", cmd]).output().await;

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            let combined = format!("{stdout}{stderr}");
            if combined.trim().is_empty() {
                format!("(exit {})", out.status.code().unwrap_or(0))
            } else {
                combined.trim_end().to_string()
            }
        }
        Err(e) => format!("Failed to run command: {e}"),
    }
}
