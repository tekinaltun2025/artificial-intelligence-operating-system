//! WebSocket <-> Unix Domain Socket JSON-RPC 2.0 multiplexer bridge for `ai-shell`.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use aios_protocol::{
    read_ndjson, uds_rpc_call, write_ndjson, EmbeddedLayout, JsonRpcNotification, JsonRpcRequest,
    JsonRpcResponse, ProtocolError, SurfaceCommand, SurfaceMode,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::io::BufReader;
use tokio::net::{TcpListener, TcpStream, UnixStream};
use tokio::process::Command;
use tokio::sync::{broadcast, mpsc};
use tokio::task::JoinHandle;
use tokio_tungstenite::{accept_hdr_async, WebSocketStream};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::{HeaderValue, Response as HttpResponse, StatusCode};
use tracing::{debug, info, warn};

/// Configuration for [`AiosBridge`].
#[derive(Debug, Clone)]
pub struct BridgeConfig {
    pub bind_addr: String,
    pub agent_sock: PathBuf,
    pub voiced_sock: PathBuf,
    pub memory_sock: PathBuf,
    pub surface_ctl_script: Option<PathBuf>,
}

impl Default for BridgeConfig {
    fn default() -> Self {
        Self {
            bind_addr: "127.0.0.1:7420".to_string(),
            agent_sock: PathBuf::from("/tmp/aios-agent.sock"),
            voiced_sock: PathBuf::from("/tmp/aios-voiced.sock"),
            memory_sock: PathBuf::from("/tmp/aios-memory.sock"),
            surface_ctl_script: None,
        }
    }
}

const NOTIFICATION_CHANNEL_CAPACITY: usize = 128;

/// WebSocket JSON-RPC 2.0 bridge routing requests to `os-agentd`, `voiced`, `memoryd`,
/// and compositor `surface-ctl.sh`.
#[derive(Debug, Clone)]
pub struct AiosBridge {
    config: BridgeConfig,
    notifications_tx: broadcast::Sender<JsonRpcNotification>,
}

impl AiosBridge {
    pub fn new(config: BridgeConfig) -> Self {
        let (notifications_tx, _) = broadcast::channel(NOTIFICATION_CHANNEL_CAPACITY);
        Self {
            config,
            notifications_tx,
        }
    }

    pub fn config(&self) -> &BridgeConfig {
        &self.config
    }

    pub fn subscribe_notifications(&self) -> broadcast::Receiver<JsonRpcNotification> {
        self.notifications_tx.subscribe()
    }

    /// Route a single JSON-RPC 2.0 request to the owning UDS daemon or surface handler.
    pub async fn route_request(&self, req: &JsonRpcRequest) -> JsonRpcResponse {
        if req.jsonrpc != "2.0" {
            return JsonRpcResponse::err(
                &req.id,
                -32600,
                format!("Invalid JSON-RPC version: {}", req.jsonrpc),
                None,
            );
        }

        let method = req.method.as_str();
        if method.starts_with("voice.") {
            return forward_uds(&self.config.voiced_sock, "voiced", req).await;
        }
        if method.starts_with("agent.") {
            return forward_uds(&self.config.agent_sock, "os-agentd", req).await;
        }
        if method.starts_with("memory.") {
            return forward_uds(&self.config.memory_sock, "memoryd", req).await;
        }
        if method == "surface.command" {
            return self.handle_surface_command(req).await;
        }

        JsonRpcResponse::err(
            &req.id,
            -32601,
            format!("Method not found: {method}"),
            None,
        )
    }

    async fn handle_surface_command(&self, req: &JsonRpcRequest) -> JsonRpcResponse {
        let cmd: SurfaceCommand = match serde_json::from_value(req.params.clone()) {
            Ok(cmd) => cmd,
            Err(err) => {
                return JsonRpcResponse::err(
                    &req.id,
                    -32602,
                    format!("Invalid SurfaceCommand params: {err}"),
                    None,
                );
            }
        };

        let cmd_json = serde_json::to_value(&cmd).unwrap_or(Value::Null);
        let niri_socket = std::env::var("NIRI_SOCKET")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let wayland_display = std::env::var("WAYLAND_DISPLAY")
            .ok()
            .filter(|s| !s.trim().is_empty());

        if let Some(script) = self.config.surface_ctl_script.as_ref()
            && (niri_socket.is_some() || wayland_display.is_some())
            && script.exists()
        {
            let backend_mode = if niri_socket.is_some() { "niri" } else { "wayland" };
            match invoke_surface_ctl(script, &cmd).await {
                Ok(output) => {
                    return JsonRpcResponse::ok(
                        &req.id,
                        json!({
                            "ok": true,
                            "applied": true,
                            "mode": backend_mode,
                            "command": cmd_json,
                            "output": output,
                        }),
                    );
                }
                Err(err) => {
                    return JsonRpcResponse::err(
                        &req.id,
                        -32000,
                        format!("Failed to execute surface-ctl: {err}"),
                        None,
                    );
                }
            }
        }

        JsonRpcResponse::ok(
            &req.id,
            json!({
                "ok": true,
                "applied": true,
                "mode": "dry_run",
                "command": cmd_json,
            }),
        )
    }

    /// Bind and serve WebSocket JSON-RPC 2.0 connections on `config.bind_addr`.
    pub async fn serve_ws(self: Arc<Self>) -> std::io::Result<(SocketAddr, JoinHandle<()>)> {
        let listener = TcpListener::bind(&self.config.bind_addr).await?;
        let local_addr = listener.local_addr()?;
        info!(addr = %local_addr, "aios-bridge WebSocket server listening");

        let subscriber_bridge = Arc::clone(&self);
        let subscriber_guard = AbortOnDrop(tokio::spawn(async move {
            subscriber_bridge.run_voiced_subscriber().await;
        }));

        let handle = tokio::spawn(async move {
            let _subscriber_guard = subscriber_guard;
            loop {
                match listener.accept().await {
                    Ok((stream, peer)) => {
                        let bridge = Arc::clone(&self);
                        tokio::spawn(async move {
                            bridge.serve_ws_connection(stream, peer).await;
                        });
                    }
                    Err(err) => {
                        warn!(error = %err, "aios-bridge TCP accept error");
                        break;
                    }
                }
            }
        });

        Ok((local_addr, handle))
    }

    async fn run_voiced_subscriber(self: Arc<Self>) {
        loop {
            match self.subscribe_voiced_once().await {
                Ok(()) => {
                    debug!(
                        sock = %self.config.voiced_sock.display(),
                        "voiced notification stream ended; reconnecting in 250ms"
                    );
                }
                Err(err) => {
                    debug!(
                        sock = %self.config.voiced_sock.display(),
                        error = %err,
                        "voiced notification subscriber error; reconnecting in 250ms"
                    );
                }
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    async fn subscribe_voiced_once(&self) -> Result<(), String> {
        let mut stream = UnixStream::connect(&self.config.voiced_sock)
            .await
            .map_err(|e| format!("connect failed: {e}"))?;
        let req = JsonRpcRequest::new("voice.subscribe", json!({}));
        write_ndjson(&mut stream, &req)
            .await
            .map_err(|e| format!("write voice.subscribe failed: {e}"))?;

        let mut reader = BufReader::new(stream);
        let resp = read_ndjson::<JsonRpcResponse, _>(&mut reader)
            .await
            .map_err(|e| format!("read voice.subscribe ack failed: {e}"))?
            .ok_or_else(|| ProtocolError::ConnectionClosed.to_string())?;

        if let Some(err) = resp.error {
            return Err(format!("voice.subscribe RPC error {}: {}", err.code, err.message));
        }

        while let Some(notification) = read_ndjson::<JsonRpcNotification, _>(&mut reader)
            .await
            .map_err(|e| format!("read notification failed: {e}"))?
        {
            let _ = self.notifications_tx.send(notification);
        }

        Ok(())
    }

    async fn serve_ws_connection(self: Arc<Self>, stream: TcpStream, peer: SocketAddr) {
        let ws_stream = match accept_hdr_async(stream, |req: &Request, mut resp: Response| {
            let path = req.uri().path();
            if path != "/rpc" && path != "/" {
                let err_resp = HttpResponse::builder()
                    .status(StatusCode::NOT_FOUND)
                    .body(Some("WebSocket endpoint is /rpc or /".to_string()))
                    .unwrap_or_else(|_| HttpResponse::new(None));
                return Err(ErrorResponse::from(err_resp));
            }
            resp.headers_mut()
                .insert("Access-Control-Allow-Origin", HeaderValue::from_static("*"));
            Ok(resp)
        })
        .await
        {
            Ok(ws) => ws,
            Err(err) => {
                debug!(peer = %peer, error = %err, "WebSocket handshake rejected or failed");
                return;
            }
        };

        self.handle_ws_connection(ws_stream, peer).await;
    }

    async fn handle_ws_connection(
        self: Arc<Self>,
        ws_stream: WebSocketStream<TcpStream>,
        peer: SocketAddr,
    ) {
        debug!(peer = %peer, "WebSocket client connected");
        let (mut write, mut read) = ws_stream.split();
        let mut notif_rx = self.subscribe_notifications();
        let (out_tx, mut out_rx) = mpsc::channel::<Message>(128);

        let writer_handle = tokio::spawn(async move {
            let mut notif_open = true;
            loop {
                tokio::select! {
                    maybe_msg = out_rx.recv() => {
                        let Some(msg) = maybe_msg else {
                            break;
                        };
                        if let Err(err) = write.send(msg).await {
                            debug!(peer = %peer, error = %err, "WebSocket write error");
                            break;
                        }
                    }
                    notif_res = notif_rx.recv(), if notif_open => {
                        match notif_res {
                            Ok(notification) => {
                                match serde_json::to_string(&notification) {
                                    Ok(payload) => {
                                        if let Err(err) = write.send(Message::text(payload)).await {
                                            debug!(peer = %peer, error = %err, "WebSocket notification write error");
                                            break;
                                        }
                                    }
                                    Err(err) => {
                                        warn!(error = %err, "failed to serialize JsonRpcNotification");
                                    }
                                }
                            }
                            Err(broadcast::error::RecvError::Lagged(skipped)) => {
                                warn!(peer = %peer, skipped, "WebSocket client lagged behind notifications");
                            }
                            Err(broadcast::error::RecvError::Closed) => {
                                notif_open = false;
                            }
                        }
                    }
                }
            }
        });

        while let Some(frame) = read.next().await {
            let msg = match frame {
                Ok(msg) => msg,
                Err(err) => {
                    debug!(peer = %peer, error = %err, "WebSocket read error");
                    break;
                }
            };

            match msg {
                Message::Text(text) => {
                    let bridge = Arc::clone(&self);
                    let tx = out_tx.clone();
                    tokio::spawn(async move {
                        let resp = match serde_json::from_str::<JsonRpcRequest>(text.trim()) {
                            Ok(req) => bridge.route_request(&req).await,
                            Err(err) => JsonRpcResponse::err(
                                "",
                                -32700,
                                format!("Parse error: {err}"),
                                None,
                            ),
                        };

                        match serde_json::to_string(&resp) {
                            Ok(payload) => {
                                let _ = tx.send(Message::text(payload)).await;
                            }
                            Err(err) => {
                                warn!(error = %err, "failed to serialize JsonRpcResponse");
                            }
                        }
                    });
                }
                Message::Ping(payload) => {
                    if out_tx.send(Message::Pong(payload)).await.is_err() {
                        break;
                    }
                }
                Message::Close(_) => break,
                Message::Binary(_) | Message::Pong(_) | Message::Frame(_) => {}
            }
        }

        drop(out_tx);
        let _ = writer_handle.await;
        debug!(peer = %peer, "WebSocket client disconnected");
    }
}

struct AbortOnDrop(JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn forward_uds(
    socket_path: &Path,
    service_name: &str,
    req: &JsonRpcRequest,
) -> JsonRpcResponse {
    match uds_rpc_call(socket_path, req).await {
        Ok(resp) => resp,
        Err(err) => JsonRpcResponse::err(
            &req.id,
            -32000,
            format!(
                "Upstream daemon `{service_name}` unreachable at {}: {err}",
                socket_path.display()
            ),
            None,
        ),
    }
}

fn surface_mode_str(mode: SurfaceMode) -> &'static str {
    match mode {
        SurfaceMode::Ambient => "ambient",
        SurfaceMode::Split => "split",
        SurfaceMode::Immersive => "immersive",
    }
}

fn embedded_layout_str(layout: EmbeddedLayout) -> &'static str {
    match layout {
        EmbeddedLayout::Left70 => "left_70",
        EmbeddedLayout::Right70 => "right_70",
        EmbeddedLayout::Fullscreen => "fullscreen",
    }
}

async fn invoke_surface_ctl(script: &Path, cmd: &SurfaceCommand) -> Result<String, String> {
    let mut command = Command::new(script);
    match cmd {
        SurfaceCommand::SetMode { mode } => {
            command.arg("mode").arg(surface_mode_str(*mode));
        }
        SurfaceCommand::LaunchEmbedded {
            app_id,
            target,
            layout,
        } => {
            command
                .arg("launch")
                .arg(app_id)
                .arg(target.as_deref().unwrap_or(""))
                .arg(embedded_layout_str(*layout));
        }
        SurfaceCommand::FocusEmbedded { .. } => {
            command.arg("mode").arg("split");
        }
        SurfaceCommand::CloseEmbedded { app_id } => {
            command.arg("close").arg(app_id);
        }
        SurfaceCommand::LockScreen => {
            command.arg("lock");
        }
    }

    let output = command
        .output()
        .await
        .map_err(|e| format!("spawn error: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!("exit {}: {stderr}", output.status))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aios_policy::PolicyEngine;
    use futures_util::{SinkExt, StreamExt};
    use memoryd::MemoryDaemon;
    use os_agentd::{AgentDaemon, MockOsToolBridge};
    use tempfile::tempdir;
    use tokio_tungstenite::connect_async;
    use voiced::{MockAudioCapture, MockStreamingTtsEngine, MockSttEngine, VoiceDaemon};

    async fn read_next_ws_response(
        ws_read: &mut futures_util::stream::SplitStream<
            tokio_tungstenite::WebSocketStream<
                tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
            >,
        >,
        notifications: &mut Vec<JsonRpcNotification>,
    ) -> JsonRpcResponse {
        loop {
            let frame = ws_read
                .next()
                .await
                .expect("ws stream should stay open")
                .expect("valid ws frame");
            let text = frame.into_text().expect("response frame should be text");
            let val: Value = serde_json::from_str(&text).expect("valid JSON-RPC frame");
            if val.get("id").is_some() {
                return serde_json::from_value::<JsonRpcResponse>(val)
                    .expect("parse JsonRpcResponse");
            }
            let notif = serde_json::from_value::<JsonRpcNotification>(val)
                .expect("parse JsonRpcNotification");
            notifications.push(notif);
        }
    }

    async fn ws_rpc_call_collecting(
        ws_write: &mut futures_util::stream::SplitSink<
            tokio_tungstenite::WebSocketStream<
                tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
            >,
            Message,
        >,
        ws_read: &mut futures_util::stream::SplitStream<
            tokio_tungstenite::WebSocketStream<
                tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
            >,
        >,
        req: &JsonRpcRequest,
        notifications: &mut Vec<JsonRpcNotification>,
    ) -> JsonRpcResponse {
        let raw = serde_json::to_string(req).expect("serialize request");
        ws_write
            .send(Message::text(raw))
            .await
            .expect("send ws text frame");
        read_next_ws_response(ws_read, notifications).await
    }

    async fn ws_rpc_call(
        ws_write: &mut futures_util::stream::SplitSink<
            tokio_tungstenite::WebSocketStream<
                tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
            >,
            Message,
        >,
        ws_read: &mut futures_util::stream::SplitStream<
            tokio_tungstenite::WebSocketStream<
                tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
            >,
        >,
        req: &JsonRpcRequest,
    ) -> JsonRpcResponse {
        let mut ignored_notifications = Vec::new();
        ws_rpc_call_collecting(ws_write, ws_read, req, &mut ignored_notifications).await
    }

    #[tokio::test]
    async fn live_websocket_to_uds_multiplexing_across_all_daemons() {
        let dir = tempdir().expect("tempdir");
        let memory_sock = dir.path().join("memory.sock");
        let voiced_sock = dir.path().join("voiced.sock");
        let agent_sock = dir.path().join("agent.sock");

        // Boot real MemoryDaemon, VoiceDaemon, and AgentDaemon on temp UDS sockets.
        let memory_daemon = Arc::new(MemoryDaemon::new());
        let memory_srv = Arc::clone(&memory_daemon)
            .serve_uds(memory_sock.clone())
            .await
            .expect("start memoryd");

        let voice_daemon = Arc::new(VoiceDaemon::with_mocks());
        let voice_srv = Arc::clone(&voice_daemon)
            .serve_uds(voiced_sock.clone())
            .await
            .expect("start voiced");

        let policy = Arc::new(PolicyEngine::new("test-bridge-secret", None));
        let mock_tools = Arc::new(MockOsToolBridge::new());
        let agent_daemon = Arc::new(AgentDaemon::new(
            policy,
            mock_tools.clone(),
            Some(memory_sock.clone()),
        ));
        let agent_srv = Arc::clone(&agent_daemon)
            .serve_uds(agent_sock.clone())
            .await
            .expect("start os-agentd");

        // Boot AiosBridge on 127.0.0.1:0.
        let bridge = Arc::new(AiosBridge::new(BridgeConfig {
            bind_addr: "127.0.0.1:0".to_string(),
            agent_sock: agent_sock.clone(),
            voiced_sock: voiced_sock.clone(),
            memory_sock: memory_sock.clone(),
            surface_ctl_script: None,
        }));
        let (addr, bridge_srv) = Arc::clone(&bridge).serve_ws().await.expect("start bridge");

        let ws_url = format!("ws://127.0.0.1:{}/rpc", addr.port());
        let (ws_stream, _) = connect_async(&ws_url)
            .await
            .expect("connect WebSocket client to /rpc");
        let (mut ws_write, mut ws_read) = ws_stream.split();

        // 1. memory.index -> memoryd
        let index_req = JsonRpcRequest::new(
            "memory.index",
            json!({
                "id": "doc_contract_1",
                "path": "/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf",
                "title": "2026 Tedarik Sözleşmesi",
                "content": "Madde 7.2: Tek taraflı fesih cezası %20 olarak belirlenmiştir.",
                "tags": ["sözleşme", "pdf"],
                "updated_at": "2026-12-17T10:00:00Z"
            }),
        );
        let index_resp = ws_rpc_call(&mut ws_write, &mut ws_read, &index_req).await;
        assert!(index_resp.error.is_none(), "unexpected error: {:?}", index_resp.error);
        assert_eq!(index_resp.id, index_req.id);
        assert_eq!(index_resp.result.as_ref().unwrap()["indexed"], true);

        // 2a. agent.turn (Tier 0 volume) -> os-agentd
        let vol_req = JsonRpcRequest::new(
            "agent.turn",
            json!({
                "utterance": "sesi %35 yap",
                "silent_mode": false
            }),
        );
        let vol_resp = ws_rpc_call(&mut ws_write, &mut ws_read, &vol_req).await;
        assert!(vol_resp.error.is_none(), "unexpected error: {:?}", vol_resp.error);
        let vol_result = vol_resp.result.unwrap();
        assert_eq!(vol_result["surface_mode"], "ambient");
        assert_eq!(mock_tools.snapshot().volume, 35);

        // 2b. agent.turn (document split mode querying memoryd over UDS) -> os-agentd -> memoryd
        let doc_req = JsonRpcRequest::new(
            "agent.turn",
            json!({
                "utterance": "Geçen haftaki sözleşme PDF'ini özetle",
                "silent_mode": false
            }),
        );
        let doc_resp = ws_rpc_call(&mut ws_write, &mut ws_read, &doc_req).await;
        assert!(doc_resp.error.is_none(), "unexpected error: {:?}", doc_resp.error);
        let doc_result = doc_resp.result.unwrap();
        assert_eq!(doc_result["surface_mode"], "split");
        assert_eq!(
            doc_result["embedded_surface"]["target"],
            "/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf"
        );
        assert_eq!(doc_result["embedded_surface"]["layout"], "left_70");

        // 3. voice.ptt_start & voice.set_battery -> voiced
        let ptt_req = JsonRpcRequest::new("voice.ptt_start", json!({}));
        let ptt_resp = ws_rpc_call(&mut ws_write, &mut ws_read, &ptt_req).await;
        assert!(ptt_resp.error.is_none(), "unexpected error: {:?}", ptt_resp.error);
        assert_eq!(ptt_resp.result.unwrap()["state"], "listening");

        let bat_req = JsonRpcRequest::new("voice.set_battery", json!({ "percent": 15 }));
        let bat_resp = ws_rpc_call(&mut ws_write, &mut ws_read, &bat_req).await;
        assert!(bat_resp.error.is_none(), "unexpected error: {:?}", bat_resp.error);
        let bat_result = bat_resp.result.unwrap();
        assert_eq!(bat_result["battery_percent"], 15);
        assert_eq!(bat_result["wake_word_enabled"], false);

        // 4. surface.command (headless dry_run)
        let surf_req = JsonRpcRequest::new(
            "surface.command",
            json!({
                "action": "set_mode",
                "mode": "split"
            }),
        );
        let surf_resp = ws_rpc_call(&mut ws_write, &mut ws_read, &surf_req).await;
        assert!(surf_resp.error.is_none(), "unexpected error: {:?}", surf_resp.error);
        let surf_result = surf_resp.result.unwrap();
        assert_eq!(surf_result["applied"], true);
        assert_eq!(surf_result["mode"], "dry_run");
        assert_eq!(surf_result["command"]["action"], "set_mode");
        assert_eq!(surf_result["command"]["mode"], "split");

        // 5. Malformed JSON returns -32700 without dropping the socket
        ws_write
            .send(Message::text("{not valid json"))
            .await
            .expect("send malformed frame");
        let mut ignored_notifications = Vec::new();
        let parse_err_resp =
            read_next_ws_response(&mut ws_read, &mut ignored_notifications).await;
        assert_eq!(parse_err_resp.error.as_ref().unwrap().code, -32700);

        // Confirm socket still works after malformed JSON error
        let post_err_req = JsonRpcRequest::new("voice.get_state", json!({}));
        let post_err_resp = ws_rpc_call(&mut ws_write, &mut ws_read, &post_err_req).await;
        assert!(post_err_resp.error.is_none());
        assert_eq!(post_err_resp.result.unwrap()["battery_percent"], 15);

        // 6. Unknown method returns -32601
        let unknown_req = JsonRpcRequest::new("unknown.method", json!({}));
        let unknown_resp = ws_rpc_call(&mut ws_write, &mut ws_read, &unknown_req).await;
        assert_eq!(unknown_resp.error.as_ref().unwrap().code, -32601);

        let _ = ws_write.close().await;
        bridge_srv.abort();
        agent_srv.abort();
        voice_srv.abort();
        memory_srv.abort();
    }

    #[tokio::test]
    async fn unreachable_uds_daemon_returns_minus_32000() {
        let dir = tempdir().expect("tempdir");
        let bridge = AiosBridge::new(BridgeConfig {
            bind_addr: "127.0.0.1:0".to_string(),
            agent_sock: dir.path().join("missing-agent.sock"),
            voiced_sock: dir.path().join("missing-voiced.sock"),
            memory_sock: dir.path().join("missing-memory.sock"),
            surface_ctl_script: None,
        });

        let req = JsonRpcRequest::new("agent.turn", json!({"utterance": "pil durumu"}));
        let resp = bridge.route_request(&req).await;
        let err = resp.error.expect("expected -32000 error");
        assert_eq!(err.code, -32000);
        assert!(err.message.contains("os-agentd"));
    }

    #[tokio::test]
    async fn live_websocket_receives_pushed_voice_notifications_on_barge_in() {
        let dir = tempdir().expect("tempdir");
        let voiced_sock = dir.path().join("voiced.sock");

        let voice_daemon = Arc::new(VoiceDaemon::new(
            Arc::new(MockAudioCapture::default()),
            Arc::new(MockSttEngine::default()),
            Arc::new(MockStreamingTtsEngine::new(Duration::from_millis(80))),
        ));
        let voice_srv = Arc::clone(&voice_daemon)
            .serve_uds(voiced_sock.clone())
            .await
            .expect("start voiced");

        let bridge = Arc::new(AiosBridge::new(BridgeConfig {
            bind_addr: "127.0.0.1:0".to_string(),
            agent_sock: dir.path().join("unused-agent.sock"),
            voiced_sock: voiced_sock.clone(),
            memory_sock: dir.path().join("unused-memory.sock"),
            surface_ctl_script: None,
        }));
        let (addr, bridge_srv) = Arc::clone(&bridge).serve_ws().await.expect("start bridge");

        let ws_url = format!("ws://127.0.0.1:{}/rpc", addr.port());
        let (ws_stream, _) = connect_async(&ws_url)
            .await
            .expect("connect WebSocket client to /rpc");
        let (mut ws_write, mut ws_read) = ws_stream.split();

        // Wait deterministically until the bridge's background `voice.subscribe` stream is active.
        let mut warmup_notifications = Vec::new();
        let mut subscribed = false;
        for _ in 0..40 {
            let probe_req = JsonRpcRequest::new("voice.set_wake_word", json!({ "enabled": true }));
            let probe_resp = ws_rpc_call_collecting(
                &mut ws_write,
                &mut ws_read,
                &probe_req,
                &mut warmup_notifications,
            )
            .await;
            assert!(probe_resp.error.is_none());
            if let Ok(Some(Ok(frame))) =
                tokio::time::timeout(Duration::from_millis(25), ws_read.next()).await
            {
                let notif: JsonRpcNotification =
                    serde_json::from_str(&frame.into_text().unwrap()).expect("notification JSON");
                warmup_notifications.push(notif);
            }
            if !warmup_notifications.is_empty() {
                subscribed = true;
                break;
            }
        }
        assert!(subscribed, "bridge failed to establish voice.subscribe stream in time");

        let mut notifications = Vec::new();

        let speak_req = JsonRpcRequest::new(
            "voice.speak",
            json!({ "text": "bir iki üç dört beş altı yedi sekiz dokuz on" }),
        );
        let speak_resp =
            ws_rpc_call_collecting(&mut ws_write, &mut ws_read, &speak_req, &mut notifications)
                .await;
        assert!(speak_resp.error.is_none(), "speak error: {:?}", speak_resp.error);
        assert_eq!(speak_resp.result.unwrap()["speaking"], true);

        let barge_req =
            JsonRpcRequest::new("voice.barge_in", json!({ "reason": "user_speech_vad" }));
        let barge_resp =
            ws_rpc_call_collecting(&mut ws_write, &mut ws_read, &barge_req, &mut notifications)
                .await;
        assert!(barge_resp.error.is_none(), "barge_in error: {:?}", barge_resp.error);
        assert_eq!(barge_resp.result.unwrap()["interrupted"], true);

        let has_required_notifications = |items: &[JsonRpcNotification]| {
            let saw_speaking = items.iter().any(|n| {
                n.method == "voice.state_changed" && n.params["state"] == "speaking"
            });
            let saw_interrupted = items.iter().any(|n| {
                n.method == "voice.tts_interrupted"
                    && n.params["reason"] == "user_speech_vad"
                    && n.params["elapsed_ms"].is_u64()
            });
            let saw_listening = items.iter().any(|n| {
                n.method == "voice.state_changed" && n.params["state"] == "listening"
            });
            saw_speaking && saw_interrupted && saw_listening
        };

        tokio::time::timeout(Duration::from_secs(3), async {
            while !has_required_notifications(&notifications) {
                let frame = ws_read
                    .next()
                    .await
                    .expect("ws stream should stay open")
                    .expect("valid ws frame");
                let text = frame.into_text().expect("notification frame should be text");
                let notif: JsonRpcNotification =
                    serde_json::from_str(&text).expect("parse JsonRpcNotification");
                assert_eq!(notif.jsonrpc, "2.0");
                notifications.push(notif);
            }
        })
        .await
        .expect("timed out waiting for pushed voice notifications on WebSocket");

        assert!(has_required_notifications(&notifications));

        let _ = ws_write.close().await;
        bridge_srv.abort();
        voice_srv.abort();
    }
}
