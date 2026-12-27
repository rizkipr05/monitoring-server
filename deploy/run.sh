#!/usr/bin/env bash
set -euo pipefail

npm run build
cargo build --release -p pulsenode-backend -p monitoring-agent

echo "Starting PulseNode Rust Web Service on http://127.0.0.1:8000 ..."
./target/release/pulsenode-backend &
BACKEND_PID=$!

sleep 1
./target/release/monitoring-agent --server-url http://127.0.0.1:8000 --token ms_dev_local_agent_token_0123456789abcdef --interval 5 &
AGENT_PID=$!

trap "kill $BACKEND_PID $AGENT_PID 2>/dev/null || true" EXIT
wait
