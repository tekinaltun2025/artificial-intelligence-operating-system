//! Native CLI companion (`aetherctl`) and UDS RPC client for Aether AI OS daemons.

use std::fmt;
use std::path::{Path, PathBuf};

use aios_protocol::{
    AgentResponse, AgentTurnRequest, AuditEntry, JsonRpcRequest, MemorySearchHit,
    MemorySearchQuery, ProtocolError, uds_rpc_call,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const DEFAULT_AGENT_SOCK: &str = "/tmp/aios-agent.sock";
const DEFAULT_VOICED_SOCK: &str = "/tmp/aios-voiced.sock";
const DEFAULT_MEMORY_SOCK: &str = "/tmp/aios-memory.sock";
const DEFAULT_AUDIT_LOG: &str = "/tmp/aios-audit.jsonl";

/// Resolved Unix Domain Socket paths and audit log path for Aether AI OS daemons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AetherSockets {
    pub agent_sock: PathBuf,
    pub voiced_sock: PathBuf,
    pub memory_sock: PathBuf,
    pub audit_log_path: PathBuf,
}

impl AetherSockets {
    /// Builds socket and audit log paths anchored inside an explicit runtime directory.
    pub fn from_run_dir(run_dir: impl AsRef<Path>) -> Self {
        let dir = run_dir.as_ref();
        Self {
            agent_sock: dir.join("agent.sock"),
            voiced_sock: dir.join("voiced.sock"),
            memory_sock: dir.join("memory.sock"),
            audit_log_path: dir.join("audit.jsonl"),
        }
    }

    /// Resolves socket and audit paths from environment variables with smart runtime defaults.
    pub fn from_env() -> Self {
        Self::resolve(None)
    }

    /// Resolves paths using `--run-dir` if supplied, otherwise environment overrides,
    /// `$XDG_RUNTIME_DIR/aios/` when `$XDG_RUNTIME_DIR/aios/agent.sock` exists, or `/tmp/aios-*`.
    pub fn resolve(run_dir: Option<&Path>) -> Self {
        if let Some(dir) = run_dir {
            return Self::from_run_dir(dir);
        }

        Self::resolve_from(
            env_non_empty("XDG_RUNTIME_DIR").as_deref(),
            env_non_empty("AIOS_AGENT_SOCK").as_deref(),
            env_non_empty("AIOS_VOICED_SOCK").as_deref(),
            env_non_empty("AIOS_MEMORY_SOCK").as_deref(),
            env_non_empty("AIOS_AUDIT_LOG").as_deref(),
        )
    }

    fn resolve_from(
        xdg_runtime_dir: Option<&Path>,
        env_agent: Option<&Path>,
        env_voiced: Option<&Path>,
        env_memory: Option<&Path>,
        env_audit: Option<&Path>,
    ) -> Self {
        let xdg_aios = xdg_runtime_dir.map(|d| d.join("aios"));
        let prefer_xdg = xdg_aios
            .as_ref()
            .is_some_and(|dir| dir.join("agent.sock").exists());

        let pick_sock = |override_path: Option<&Path>, xdg_name: &str, tmp_fallback: &str| {
            if let Some(path) = override_path {
                return path.to_path_buf();
            }
            if let Some(ref dir) = xdg_aios {
                let candidate = dir.join(xdg_name);
                if prefer_xdg || candidate.exists() {
                    return candidate;
                }
            }
            PathBuf::from(tmp_fallback)
        };

        let audit_log_path = if let Some(path) = env_audit {
            path.to_path_buf()
        } else if let Some(ref dir) = xdg_aios {
            let candidate = dir.join("audit.jsonl");
            if prefer_xdg && candidate.exists() {
                candidate
            } else {
                PathBuf::from(DEFAULT_AUDIT_LOG)
            }
        } else {
            PathBuf::from(DEFAULT_AUDIT_LOG)
        };

        Self {
            agent_sock: pick_sock(env_agent, "agent.sock", DEFAULT_AGENT_SOCK),
            voiced_sock: pick_sock(env_voiced, "voiced.sock", DEFAULT_VOICED_SOCK),
            memory_sock: pick_sock(env_memory, "memory.sock", DEFAULT_MEMORY_SOCK),
            audit_log_path,
        }
    }
}

fn env_non_empty(name: &str) -> Option<PathBuf> {
    std::env::var(name)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

/// Errors produced by `aetherctl` RPC calls or local audit log inspection.
#[derive(Debug)]
pub enum AetherError {
    Protocol {
        service: String,
        socket: PathBuf,
        source: ProtocolError,
    },
    Io(std::io::Error),
    Json(serde_json::Error),
    Rpc {
        method: String,
        code: i32,
        message: String,
    },
    MissingResult {
        method: String,
    },
}

impl fmt::Display for AetherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Protocol {
                service,
                socket,
                source,
            } => write!(
                f,
                "{service} UDS call failed on {}: {source}",
                socket.display()
            ),
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::Json(err) => write!(f, "JSON error: {err}"),
            Self::Rpc {
                method,
                code,
                message,
            } => write!(f, "RPC {method} failed ({code}): {message}"),
            Self::MissingResult { method } => {
                write!(f, "RPC {method} returned neither result nor error")
            }
        }
    }
}

impl std::error::Error for AetherError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Protocol { source, .. } => Some(source),
            Self::Io(err) => Some(err),
            Self::Json(err) => Some(err),
            Self::Rpc { .. } | Self::MissingResult { .. } => None,
        }
    }
}

impl From<std::io::Error> for AetherError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<serde_json::Error> for AetherError {
    fn from(err: serde_json::Error) -> Self {
        Self::Json(err)
    }
}

/// Combined status payload returned by `aetherctl status`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StatusReport {
    pub telemetry: Value,
    pub voice_models: Value,
}

/// Search payload wrapper matching `memory.search` JSON-RPC result schema.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MemorySearchReport {
    pub hits: Vec<MemorySearchHit>,
}

async fn rpc_value(
    service: &str,
    socket: &Path,
    method: &str,
    params: Value,
) -> Result<Value, AetherError> {
    let req = JsonRpcRequest::new(method, params);
    let resp = uds_rpc_call(socket, &req)
        .await
        .map_err(|source| AetherError::Protocol {
            service: service.to_string(),
            socket: socket.to_path_buf(),
            source,
        })?;

    if let Some(err) = resp.error {
        return Err(AetherError::Rpc {
            method: method.to_string(),
            code: err.code,
            message: err.message,
        });
    }

    resp.result.ok_or_else(|| AetherError::MissingResult {
        method: method.to_string(),
    })
}

/// Queries `agent.get_telemetry` and `voice.get_models` concurrently over UDS.
pub async fn status(sockets: &AetherSockets) -> Result<StatusReport, AetherError> {
    let (telemetry, voice_models) = tokio::try_join!(
        rpc_value("os-agentd", &sockets.agent_sock, "agent.get_telemetry", json!({})),
        rpc_value("voiced", &sockets.voiced_sock, "voice.get_models", json!({})),
    )?;
    Ok(StatusReport {
        telemetry,
        voice_models,
    })
}

/// Sends an `agent.turn` request over UDS to `os-agentd`.
pub async fn ask(
    sockets: &AetherSockets,
    utterance: &str,
    silent_mode: bool,
) -> Result<AgentResponse, AetherError> {
    let payload = serde_json::to_value(AgentTurnRequest {
        utterance: utterance.to_string(),
        silent_mode,
        approval_token: None,
    })?;
    let val = rpc_value("os-agentd", &sockets.agent_sock, "agent.turn", payload).await?;
    Ok(serde_json::from_value(val)?)
}

/// Queries `memory.search` over UDS on `memoryd` and returns ranked hits.
pub async fn search(
    sockets: &AetherSockets,
    query: &str,
    limit: usize,
) -> Result<Vec<MemorySearchHit>, AetherError> {
    let payload = serde_json::to_value(MemorySearchQuery {
        query: query.to_string(),
        limit,
    })?;
    let val = rpc_value("memoryd", &sockets.memory_sock, "memory.search", payload).await?;
    let report: MemorySearchReport = serde_json::from_value(val)?;
    Ok(report.hits)
}

/// Reads the last `limit` structured entries from the JSONL audit log.
pub async fn audit(sockets: &AetherSockets, limit: usize) -> Result<Vec<AuditEntry>, AetherError> {
    let raw = match tokio::fs::read_to_string(&sockets.audit_log_path).await {
        Ok(contents) => contents,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(AetherError::Io(err)),
    };

    if limit == 0 {
        return Ok(Vec::new());
    }

    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let start = lines.len().saturating_sub(limit);
    let mut entries = Vec::with_capacity(lines.len() - start);
    for line in &lines[start..] {
        entries.push(serde_json::from_str::<AuditEntry>(line)?);
    }
    Ok(entries)
}

/// Formats `StatusReport` into concise human-readable terminal output.
pub fn format_status_human(sockets: &AetherSockets, report: &StatusReport) -> String {
    let t = &report.telemetry;
    let v = &report.voice_models;
    let batt_pct = t["battery_percent"].as_u64().unwrap_or(0);
    let batt_state = t["battery_state"].as_str().unwrap_or("Unknown");
    let power_profile = t["power_profile"].as_str().unwrap_or("unknown");
    let wifi = t["wifi_enabled"].as_bool().unwrap_or(false);
    let bt = t["bluetooth_connected"].as_bool().unwrap_or(false);
    let llm_ready = t["llm_ready"].as_bool().unwrap_or(false);
    let mcp_count = t["mcp_tools"].as_array().map_or(0, Vec::len);

    let voice_ready = v["voice_ready"].as_bool().unwrap_or(false);
    let whisper_ready = v["whisper_ready"].as_bool().unwrap_or(false);
    let piper_ready = v["piper_ready"].as_bool().unwrap_or(false);
    let vad_ready = v["vad_ready"].as_bool().unwrap_or(false);
    let model_dir = v["model_dir"].as_str().unwrap_or("-");

    [
        "Aether AI OS Status".to_string(),
        format!("  Agent Socket  : {}", sockets.agent_sock.display()),
        format!("  Voice Socket  : {}", sockets.voiced_sock.display()),
        format!("  Memory Socket : {}", sockets.memory_sock.display()),
        format!(
            "  Battery       : {batt_pct}% ({batt_state}) | Profile: {power_profile}"
        ),
        format!(
            "  Connectivity  : Wi-Fi {} | Bluetooth {}",
            if wifi { "on" } else { "off" },
            if bt { "connected" } else { "disconnected" }
        ),
        format!("  Agent         : llm_ready={llm_ready} | mcp_tools={mcp_count}"),
        format!(
            "  Voice Models  : voice_ready={voice_ready} (whisper={whisper_ready}, piper={piper_ready}, vad={vad_ready})"
        ),
        format!("  Model Dir     : {model_dir}"),
    ]
    .join("\n")
}

/// Formats `AgentResponse` into concise human-readable terminal output.
pub fn format_ask_human(resp: &AgentResponse) -> String {
    let mut lines = vec![
        format!("surface_mode: {:?}", resp.surface_mode).to_lowercase_mode(resp),
        format!(
            "spoken_text : {}",
            if resp.spoken_text.is_empty() {
                "<silent>"
            } else {
                &resp.spoken_text
            }
        ),
    ];

    if let Some(ref embedded) = resp.embedded_surface {
        lines.push(format!(
            "embedded    : {} ({:?})",
            embedded.app_id, embedded.layout
        ));
    }

    if resp.cards.is_empty() {
        lines.push("cards       : none".to_string());
    } else {
        lines.push(format!("cards       : {}", resp.cards.len()));
        for (idx, card) in resp.cards.iter().enumerate() {
            let card_type = serde_json::to_value(card.card_type)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_else(|| format!("{:?}", card.card_type));
            let detail = card
                .body
                .as_deref()
                .or(card.subtitle.as_deref())
                .unwrap_or("");
            if detail.is_empty() {
                lines.push(format!("  [{}] ({card_type}) {}", idx + 1, card.title));
            } else {
                lines.push(format!(
                    "  [{}] ({card_type}) {} — {detail}",
                    idx + 1,
                    card.title
                ));
            }
        }
    }

    lines.join("\n")
}

trait SurfaceModeFormatExt {
    fn to_lowercase_mode(self, resp: &AgentResponse) -> String;
}

impl SurfaceModeFormatExt for String {
    fn to_lowercase_mode(self, resp: &AgentResponse) -> String {
        let _ = self;
        let mode = serde_json::to_value(resp.surface_mode)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| format!("{:?}", resp.surface_mode));
        format!("surface_mode: {mode}")
    }
}

/// Formats ranked memory hits into concise human-readable terminal output.
pub fn format_search_human(query: &str, hits: &[MemorySearchHit]) -> String {
    if hits.is_empty() {
        return format!("No memory hits found for \"{query}\".");
    }

    let mut lines = vec![format!("Memory hits for \"{query}\" ({}):", hits.len())];
    for (idx, hit) in hits.iter().enumerate() {
        lines.push(format!(
            "  [{}] {} (score: {:.3}) — {}",
            idx + 1,
            hit.title,
            hit.score,
            hit.path
        ));
        if !hit.snippet.trim().is_empty() {
            lines.push(format!("      {}", hit.snippet.trim()));
        }
    }
    lines.join("\n")
}

/// Formats audit log entries into concise human-readable terminal output.
pub fn format_audit_human(path: &Path, entries: &[AuditEntry]) -> String {
    if entries.is_empty() {
        return format!("No audit entries found at {}.", path.display());
    }

    let mut lines = vec![format!(
        "Audit log ({} entries from {}):",
        entries.len(),
        path.display()
    )];
    for entry in entries {
        let verdict = if entry.allowed { "ALLOW" } else { "DENY" };
        lines.push(format!(
            "  {} [tier={} {verdict}] {} target={} ({})",
            entry.timestamp.to_rfc3339(),
            entry.tier,
            entry.action,
            entry.target,
            entry.reason
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use aios_policy::PolicyEngine;
    use aios_protocol::{CardType, MemoryDocument, SurfaceMode};
    use memoryd::MemoryDaemon;
    use os_agentd::{AgentDaemon, MockOsToolBridge};
    use tempfile::tempdir;
    use voiced::VoiceDaemon;

    #[test]
    fn socket_resolution_prefers_existing_xdg_agent_sock_and_supports_run_dir() {
        let tmp = tempdir().unwrap();
        let xdg_dir = tmp.path().join("xdg-run");
        let aios_dir = xdg_dir.join("aios");
        std::fs::create_dir_all(&aios_dir).unwrap();

        // Without $XDG_RUNTIME_DIR/aios/agent.sock, falls back to /tmp/aios-*.sock.
        let fallback = AetherSockets::resolve_from(Some(&xdg_dir), None, None, None, None);
        assert_eq!(fallback.agent_sock, PathBuf::from(DEFAULT_AGENT_SOCK));
        assert_eq!(fallback.voiced_sock, PathBuf::from(DEFAULT_VOICED_SOCK));
        assert_eq!(fallback.memory_sock, PathBuf::from(DEFAULT_MEMORY_SOCK));
        assert_eq!(fallback.audit_log_path, PathBuf::from(DEFAULT_AUDIT_LOG));

        // Once $XDG_RUNTIME_DIR/aios/agent.sock exists, prefers XDG runtime dir.
        std::fs::write(aios_dir.join("agent.sock"), b"").unwrap();
        let preferred = AetherSockets::resolve_from(Some(&xdg_dir), None, None, None, None);
        assert_eq!(preferred.agent_sock, aios_dir.join("agent.sock"));
        assert_eq!(preferred.voiced_sock, aios_dir.join("voiced.sock"));
        assert_eq!(preferred.memory_sock, aios_dir.join("memory.sock"));

        // Explicit env overrides win over smart defaults.
        let custom_agent = tmp.path().join("custom-agent.sock");
        let custom_audit = tmp.path().join("custom-audit.jsonl");
        let overridden = AetherSockets::resolve_from(
            Some(&xdg_dir),
            Some(&custom_agent),
            None,
            None,
            Some(&custom_audit),
        );
        assert_eq!(overridden.agent_sock, custom_agent);
        assert_eq!(overridden.audit_log_path, custom_audit);

        // --run-dir anchors all sockets and audit log directly inside that directory.
        let run_dir = tmp.path().join("run-override");
        let resolved = AetherSockets::resolve(Some(&run_dir));
        assert_eq!(resolved.agent_sock, run_dir.join("agent.sock"));
        assert_eq!(resolved.voiced_sock, run_dir.join("voiced.sock"));
        assert_eq!(resolved.memory_sock, run_dir.join("memory.sock"));
        assert_eq!(resolved.audit_log_path, run_dir.join("audit.jsonl"));
    }

    #[tokio::test]
    async fn live_daemons_status_ask_search_and_audit_end_to_end() {
        let dir = tempdir().unwrap();
        let sockets = AetherSockets::from_run_dir(dir.path());

        // 1. Spin up MemoryDaemon and seed a Turkish contract document.
        let memory = Arc::new(MemoryDaemon::new());
        let sample_doc: MemoryDocument = serde_json::from_value(json!({
            "id": "doc_contract_1",
            "path": "/home/aios/Documents/sozlesme.md",
            "title": "Sözleşme Risk Analizi",
            "content": "Tek taraflı fesih cezası ve gizlilik yükümlülükleri özeti.",
            "tags": ["hukuk", "sözleşme"],
            "updated_at": "2026-12-17T00:00:00Z"
        }))
        .unwrap();
        memory.index_document(sample_doc).await.unwrap();
        let memory_handle = Arc::clone(&memory)
            .serve_uds(sockets.memory_sock.clone())
            .await
            .unwrap();

        // 2. Spin up VoiceDaemon with isolated model directory.
        let model_dir = dir.path().join("models");
        std::fs::create_dir_all(&model_dir).unwrap();
        let voiced = Arc::new(VoiceDaemon::with_mocks().with_model_dir(&model_dir));
        let voiced_handle = Arc::clone(&voiced)
            .serve_uds(sockets.voiced_sock.clone())
            .await
            .unwrap();

        // 3. Spin up AgentDaemon wired to PolicyEngine audit log + MemoryDaemon.
        let policy = Arc::new(PolicyEngine::new(
            "aetherctl-test-secret",
            Some(sockets.audit_log_path.clone()),
        ));
        let tools = Arc::new(MockOsToolBridge::new());
        let agent = Arc::new(
            AgentDaemon::new(policy, tools, Some(sockets.memory_sock.clone()))
                .with_config_path(dir.path().join("agent-config.json")),
        );
        let agent_handle = Arc::clone(&agent)
            .serve_uds(sockets.agent_sock.clone())
            .await
            .unwrap();

        // Verify `status`
        let report = status(&sockets).await.expect("status rpc");
        assert_eq!(report.telemetry["battery_percent"], 84);
        assert!(
            report.telemetry["mcp_tools"]
                .as_array()
                .is_some_and(|arr| !arr.is_empty())
        );
        assert_eq!(report.voice_models["vad_ready"], true);
        let status_text = format_status_human(&sockets, &report);
        assert!(status_text.contains("Aether AI OS Status"));

        // Verify `ask` Tier 0 immersive transition
        let immersive = ask(&sockets, "tam ekran yap", false)
            .await
            .expect("ask immersive");
        assert_eq!(immersive.surface_mode, SurfaceMode::Immersive);
        assert!(!immersive.spoken_text.is_empty());
        assert_eq!(immersive.cards[0].card_type, CardType::EmbeddedSurface);
        let immersive_text = format_ask_human(&immersive);
        assert!(immersive_text.contains("surface_mode: immersive"));

        // Verify `ask` Tier 0 silent mode
        let silent = ask(&sockets, "sesi %40 yap", true)
            .await
            .expect("ask silent");
        assert_eq!(silent.surface_mode, SurfaceMode::Ambient);
        assert_eq!(silent.spoken_text, "");
        assert_eq!(silent.cards[0].card_type, CardType::SystemControl);

        // Verify `ask` Tier 2 explicit approval gate
        let gate = ask(&sockets, "dosya sil /home/aios/test.txt", false)
            .await
            .expect("ask tier 2 gate");
        assert_eq!(gate.surface_mode, SurfaceMode::Ambient);
        assert_eq!(gate.cards[0].card_type, CardType::Approval);
        assert_eq!(gate.cards[0].actions[0].tier, 2);

        // Verify `search`
        let hits = search(&sockets, "sözleşme", 5)
            .await
            .expect("memory search");
        assert!(!hits.is_empty());
        assert!(hits[0].title.contains("Sözleşme"));
        let search_text = format_search_human("sözleşme", &hits);
        assert!(search_text.contains("Sözleşme Risk Analizi"));

        // Verify `audit`
        let entries = audit(&sockets, 10).await.expect("audit log");
        assert!(entries.iter().any(|entry| {
            entry.action == "files.delete"
                && entry.target == "/home/aios/test.txt"
                && entry.tier == 2
                && !entry.allowed
        }));
        let limited = audit(&sockets, 1).await.expect("limited audit log");
        assert_eq!(limited.len(), 1);
        let audit_text = format_audit_human(&sockets.audit_log_path, &entries);
        assert!(audit_text.contains("files.delete"));

        agent_handle.abort();
        voiced_handle.abort();
        memory_handle.abort();
    }
}
