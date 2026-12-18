use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Connection closed unexpectedly")]
    ConnectionClosed,
    #[error("Invalid JSON-RPC version: {0}")]
    InvalidVersion(String),
}

/// JSON-RPC 2.0 Request frame (serialized as single-line NDJSON over UDS).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: String,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

impl JsonRpcRequest {
    pub fn new(method: impl Into<String>, params: Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id: Uuid::new_v4().to_string(),
            method: method.into(),
            params,
        }
    }
}

/// JSON-RPC 2.0 Error payload.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// JSON-RPC 2.0 Response frame.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

impl JsonRpcResponse {
    pub fn ok(id: impl Into<String>, result: Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id: id.into(),
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: impl Into<String>, code: i32, message: impl Into<String>, data: Option<Value>) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id: id.into(),
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
                data,
            }),
        }
    }
}

/// JSON-RPC 2.0 Notification (no id, one-way streaming event).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JsonRpcNotification {
    pub jsonrpc: String,
    pub method: String,
    pub params: Value,
}

impl JsonRpcNotification {
    pub fn new(method: impl Into<String>, params: Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            method: method.into(),
            params,
        }
    }
}

/// 3-tier capability risk classification enforced by `aios-policy`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum RiskTier {
    /// Autonomous low-risk operations (volume, brightness, read-only search, launch app).
    #[serde(rename = "0")]
    Tier0Auto = 0,
    /// Quick confirm or undoable operations (move/edit file, switch Wi-Fi/BT, install Flatpak).
    #[serde(rename = "1")]
    Tier1Confirm = 1,
    /// High-risk operations requiring explicit user confirmation + auth token (delete, sudo, outbound send, OS update).
    #[serde(rename = "2")]
    Tier2ExplicitAuth = 2,
}

impl RiskTier {
    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Wayland compositor surface arrangement modes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceMode {
    Ambient,
    Split,
    Immersive,
}

/// Layout position for an embedded traditional application surface.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum EmbeddedLayout {
    #[serde(rename = "left_70")]
    Left70,
    #[serde(rename = "right_70")]
    Right70,
    #[serde(rename = "fullscreen")]
    Fullscreen,
}

/// Generative UI card types rendered by `ai-shell`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CardType {
    Summary,
    ActionList,
    Approval,
    SystemControl,
    EmbeddedSurface,
    MediaOrTimer,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CardSeverity {
    Info,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CardAction {
    pub id: String,
    pub label: String,
    pub tier: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CardItem {
    pub title: String,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<CardSeverity>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    #[serde(rename = "type")]
    pub card_type: CardType,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<CardItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<CardAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EmbeddedSurface {
    pub app_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub layout: EmbeddedLayout,
}

/// Structured output returned by `os-agentd` to `ai-shell` and `voiced`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentResponse {
    pub turn_id: String,
    pub surface_mode: SurfaceMode,
    pub spoken_text: String,
    pub cards: Vec<Card>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embedded_surface: Option<EmbeddedSurface>,
}

/// Signed/verified approval token bound to a specific high-risk action and target.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApprovalToken {
    pub token_id: String,
    pub action: String,
    pub target: String,
    pub tier: u8,
    pub issued_at: DateTime<Utc>,
    pub signature: String,
}

/// Input turn submitted to `os-agentd`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentTurnRequest {
    pub utterance: String,
    #[serde(default)]
    pub silent_mode: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval_token: Option<ApprovalToken>,
}

/// Voice daemon state machine states.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VoiceState {
    Idle,
    Listening,
    Processing,
    Speaking,
}

/// Streaming events emitted by `voiced`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum VoiceEvent {
    StateChanged {
        state: VoiceState,
        wake_word_enabled: bool,
        battery_percent: u8,
    },
    TranscriptPartial {
        text: String,
    },
    TranscriptFinal {
        text: String,
    },
    TtsInterrupted {
        reason: String,
        elapsed_ms: u64,
    },
}

/// Compositor surface IPC command.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum SurfaceCommand {
    SetMode {
        mode: SurfaceMode,
    },
    LaunchEmbedded {
        app_id: String,
        target: Option<String>,
        layout: EmbeddedLayout,
    },
    FocusEmbedded {
        app_id: String,
    },
    CloseEmbedded {
        app_id: String,
    },
    LockScreen,
}

/// Document indexed by `memoryd`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemoryDocument {
    pub id: String,
    pub path: String,
    pub title: String,
    pub content: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemorySearchQuery {
    pub query: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    5
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MemorySearchHit {
    pub id: String,
    pub path: String,
    pub title: String,
    pub snippet: String,
    pub score: f64,
}

/// Append-only structured audit record emitted by `aios-policy`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuditEntry {
    pub timestamp: DateTime<Utc>,
    pub action: String,
    pub target: String,
    pub tier: u8,
    pub allowed: bool,
    pub reason: String,
}

/// Send one JSON value as a newline-delimited JSON (NDJSON) frame over a Unix stream.
pub async fn write_ndjson<T: Serialize>(stream: &mut UnixStream, msg: &T) -> Result<(), ProtocolError> {
    let mut bytes = serde_json::to_vec(msg)?;
    bytes.push(b'\n');
    stream.write_all(&bytes).await?;
    stream.flush().await?;
    Ok(())
}

/// Read one NDJSON line from a buffered Unix stream reader.
pub async fn read_ndjson<T: for<'de> Deserialize<'de>, R: AsyncBufReadExt + Unpin>(
    reader: &mut R,
) -> Result<Option<T>, ProtocolError> {
    let mut line = String::new();
    let n = reader.read_line(&mut line).await?;
    if n == 0 {
        return Ok(None);
    }
    let parsed = serde_json::from_str::<T>(line.trim_end())?;
    Ok(Some(parsed))
}

/// Helper to perform a single request-response JSON-RPC call over a Unix Domain Socket.
pub async fn uds_rpc_call(
    socket_path: &std::path::Path,
    request: &JsonRpcRequest,
) -> Result<JsonRpcResponse, ProtocolError> {
    let stream = UnixStream::connect(socket_path).await?;
    let (read_half, mut write_half) = stream.into_split();
    let mut bytes = serde_json::to_vec(request)?;
    bytes.push(b'\n');
    write_half.write_all(&bytes).await?;
    write_half.flush().await?;

    let mut reader = BufReader::new(read_half);
    match read_ndjson::<JsonRpcResponse, _>(&mut reader).await? {
        Some(resp) => Ok(resp),
        None => Err(ProtocolError::ConnectionClosed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn jsonrpc_request_and_response_roundtrip() {
        let req = JsonRpcRequest::new("agent.turn", json!({"utterance": "sesi %40 yap"}));
        let raw = serde_json::to_string(&req).expect("serialize request");
        let parsed: JsonRpcRequest = serde_json::from_str(&raw).expect("deserialize request");
        assert_eq!(req, parsed);
        assert_eq!(parsed.jsonrpc, "2.0");

        let resp = JsonRpcResponse::ok(&req.id, json!({"ok": true}));
        let raw_resp = serde_json::to_string(&resp).expect("serialize response");
        let parsed_resp: JsonRpcResponse = serde_json::from_str(&raw_resp).expect("deserialize response");
        assert_eq!(resp, parsed_resp);
    }

    #[test]
    fn agent_response_contract_matches_schema() {
        let resp = AgentResponse {
            turn_id: "turn_001".to_string(),
            surface_mode: SurfaceMode::Split,
            spoken_text: "Sözleşmeyi yan tarafa açtım ve 2 riskli madde buldum.".to_string(),
            cards: vec![Card {
                id: "card_1".to_string(),
                card_type: CardType::ActionList,
                title: "Riskli Maddeler".to_string(),
                subtitle: None,
                body: None,
                status: Some("ready".to_string()),
                items: vec![CardItem {
                    title: "Madde 7.2".to_string(),
                    detail: "Tek taraflı fesih cezası %20.".to_string(),
                    severity: Some(CardSeverity::High),
                }],
                actions: vec![CardAction {
                    id: "send_legal".to_string(),
                    label: "Hukuk Ekibine Gönder".to_string(),
                    tier: 2,
                    tool: Some("mail.send".to_string()),
                    target: Some("legal@company.com".to_string()),
                }],
            }],
            embedded_surface: Some(EmbeddedSurface {
                app_id: "org.gnome.Evince".to_string(),
                target: Some("/home/user/Documents/contract.pdf".to_string()),
                layout: EmbeddedLayout::Left70,
            }),
        };

        let val = serde_json::to_value(&resp).expect("to_value");
        assert_eq!(val["surface_mode"], "split");
        assert_eq!(val["cards"][0]["type"], "action_list");
        assert_eq!(val["embedded_surface"]["layout"], "left_70");
    }

    #[tokio::test]
    async fn ndjson_framing_over_unix_socket_works() {
        let dir = std::env::temp_dir().join(format!("aios_proto_test_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("echo.sock");
        let listener = tokio::net::UnixListener::bind(&sock).unwrap();

        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (read_half, mut write_half) = stream.into_split();
            let mut reader = BufReader::new(read_half);
            let req: JsonRpcRequest = read_ndjson(&mut reader).await.unwrap().unwrap();
            let resp = JsonRpcResponse::ok(req.id, json!({"echo": req.method}));
            let mut bytes = serde_json::to_vec(&resp).unwrap();
            bytes.push(b'\n');
            write_half.write_all(&bytes).await.unwrap();
        });

        let req = JsonRpcRequest::new("voice.get_state", json!({}));
        let resp = uds_rpc_call(&sock, &req).await.unwrap();
        assert_eq!(resp.result.unwrap()["echo"], "voice.get_state");

        server.await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
