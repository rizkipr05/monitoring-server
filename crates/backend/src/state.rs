use crate::db::DbPool;
use pulsenode_shared::{AgentRpcRequest, AgentRpcResponse, WsBroadcastEvent};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, oneshot, RwLock};

#[derive(Clone)]
pub struct AppState {
    pub db: DbPool,
    pub jwt_secret: String,
    pub http_client: reqwest::Client,
    pub events_tx: broadcast::Sender<WsBroadcastEvent>,
    pub agents: Arc<RwLock<HashMap<i64, mpsc::Sender<AgentRpcRequest>>>>,
    pub pending_rpc: Arc<RwLock<HashMap<String, oneshot::Sender<AgentRpcResponse>>>>,
    pub terminal_sessions: Arc<RwLock<HashMap<String, mpsc::Sender<AgentRpcResponse>>>>,
}

impl AppState {
    pub fn new(db: DbPool, jwt_secret: String) -> Self {
        let (events_tx, _) = broadcast::channel(256);
        Self {
            db,
            jwt_secret,
            http_client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()
                .expect("reqwest client"),
            events_tx,
            agents: Arc::new(RwLock::new(HashMap::new())),
            pending_rpc: Arc::new(RwLock::new(HashMap::new())),
            terminal_sessions: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn has_agent(&self, server_id: i64) -> bool {
        self.agents.read().await.contains_key(&server_id)
    }

    pub async fn send_agent_rpc(
        &self,
        server_id: i64,
        request: AgentRpcRequest,
        request_id: String,
    ) -> Result<AgentRpcResponse, String> {
        let agent_tx = self
            .agents
            .read()
            .await
            .get(&server_id)
            .cloned()
            .ok_or_else(|| "Agent WebSocket not connected".to_string())?;

        let (tx, rx) = oneshot::channel();
        self.pending_rpc.write().await.insert(request_id.clone(), tx);

        if agent_tx.send(request).await.is_err() {
            self.pending_rpc.write().await.remove(&request_id);
            return Err("Failed to send RPC to agent".to_string());
        }

        match tokio::time::timeout(std::time::Duration::from_secs(12), rx).await {
            Ok(Ok(resp)) => Ok(resp),
            Ok(Err(_)) => Err("Agent dropped RPC response".to_string()),
            Err(_) => {
                self.pending_rpc.write().await.remove(&request_id);
                Err("Agent RPC timed out".to_string())
            }
        }
    }
}
