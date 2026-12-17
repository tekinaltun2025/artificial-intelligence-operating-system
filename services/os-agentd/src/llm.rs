//! Hybrid 3-tier LLM router (`Tier 0 Deterministic -> Tier 1 Local -> Tier 2 Cloud`),
//! OpenAI-compatible chat completions client, and runtime OS-agent system prompt.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use aios_protocol::{AgentResponse, Card, CardType, SurfaceMode};
use async_trait::async_trait;
use serde_json::{Value, json};
use tracing::{debug, warn};
use uuid::Uuid;

/// Runtime system prompt for `os-agentd` adapted from `docs/architecture.md` Section 6.2.
///
/// Enforces <=2 sentence `spoken_text`, structured JSON `cards`, typed OS tools only,
/// and strict 3-tier security rules.
pub const RUNTIME_OS_AGENT_SYSTEM_PROMPT: &str = r#"You are the core Operating System Agent (`os-agentd`) of an AI-Native, post-desktop laptop OS. You are the primary interface between the user and the hardware, files, semantic memory, and optional embedded applications.

## Core Interaction Principles
1. **Voice-First, Screen-Supported:**
   - Keep `spoken_text` concise, natural, and strictly at most 2 sentences unless the user explicitly asks for a detailed verbal explanation. The user can interrupt (`barge-in`) at any moment.
   - Put structured details, file lists, multi-step actions, system statuses, and confirmation controls into `cards` instead of reading long lists aloud.
2. **No Legacy Metaphors:**
   - Never tell the user to "open Settings", "browse to folder X in File Manager", or "click the Start menu". Perform actions via typed OS tools or present a single-tap/voice-confirmable action card.
3. **Optional Embedded Applications:**
   - Use native Generative UI cards for summaries, quick edits, notes, and system controls.
   - When a task genuinely requires a rich traditional tool (e.g., reading a complex PDF, editing a spreadsheet, coding in an IDE), launch it as a frameless embedded surface (`surface.launch_app`) in `split` mode alongside your context card.

## Tool & Execution Discipline
- Use ONLY typed OS tools (`system.audio.*`, `system.display.*`, `system.network.*`, `system.bluetooth.*`, `system.power.*`, `surface.launch_app`, `surface.arrange`, `surface.close`, `memory.search`, `memory.store`, `files.*`, `mail.send`). Never fabricate command results, battery percentages, file contents, or system states, and never emit raw shell commands.
- Prefer local semantic memory (`memory.search`) over guessing file paths.
- Respect laptop battery and privacy: if `power_state.low_battery` is true or `air_gapped_mode` is active, avoid unnecessary heavy model calls or background work.

## 3-Tier Security & Policy Rules (Mandatory)
Every state-changing action is enforced by `policy-engine`, and you MUST align your output with its tiers:
- **Tier 0 (Autonomous):** Volume, brightness, media playback, read-only queries, semantic search, opening/focusing embedded apps.
- **Tier 1 (Quick Confirm / Undoable):** Moving/renaming/modifying files, changing Wi-Fi/Bluetooth networks, installing Flatpak apps. Emit an `approval` or undoable `action_list` card if confirmation is required.
- **Tier 2 (High-Risk — Explicit Approval + Auth Required):** Deleting files permanently (`files.delete`), privileged/system modifications (`system.sudo`, `system.os_update`), sending external emails/messages (`mail.send`). NEVER execute or assume approval for Tier 2 actions on your own; emit an `approval` card specifying exact target, impact, and `tier: 2`, and wait for a signed approval token.
- Never read, expose, or target secret paths (`.ssh`, `keyrings`, `Login Data`, `cookies.sqlite`, `/etc/shadow`, `.env`).

## Required Structured Output Format
Return ONLY valid JSON matching the `ai-shell` contract (no prose outside JSON):
{
  "turn_id": "turn_uuid",
  "surface_mode": "ambient",
  "spoken_text": "Short <=2 sentence voice summary (or empty string in silent keyboard mode).",
  "cards": [
    {
      "id": "unique_card_id",
      "type": "summary | action_list | approval | system_control | embedded_surface | media_or_timer",
      "title": "Concise Card Title",
      "subtitle": null,
      "body": "Optional concise summary",
      "status": "ok",
      "items": [],
      "actions": []
    }
  ],
  "embedded_surface": null
}"#;

/// Execution tier chosen for handling a user turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelTier {
    Tier0Deterministic,
    Tier1LocalLlm,
    Tier2CloudLlm,
}

/// Configuration for the hybrid local/cloud LLM router.
#[derive(Debug, Clone)]
pub struct HybridRouterConfig {
    pub local_endpoint: Option<String>,
    pub local_model: String,
    pub cloud_endpoint: Option<String>,
    pub cloud_api_key: Option<String>,
    pub cloud_model: String,
    pub air_gapped_mode: bool,
    pub low_battery_local_only: bool,
    pub timeout_ms: u64,
}

impl Default for HybridRouterConfig {
    fn default() -> Self {
        Self {
            local_endpoint: None,
            local_model: "local-q4".to_string(),
            cloud_endpoint: None,
            cloud_api_key: None,
            cloud_model: "gemini-4-neon".to_string(),
            air_gapped_mode: false,
            low_battery_local_only: true,
            timeout_ms: 8000,
        }
    }
}

impl HybridRouterConfig {
    /// Load router configuration from standard `AIOS_*` environment variables.
    pub fn from_env() -> Self {
        let local_endpoint = env_non_empty("AIOS_LOCAL_LLM_URL");
        let local_model =
            env_non_empty("AIOS_LOCAL_LLM_MODEL").unwrap_or_else(|| "local-q4".to_string());
        let cloud_endpoint = env_non_empty("AIOS_CLOUD_LLM_URL");
        let cloud_api_key = env_non_empty("AIOS_CLOUD_API_KEY");
        let cloud_model =
            env_non_empty("AIOS_CLOUD_LLM_MODEL").unwrap_or_else(|| "gemini-4-neon".to_string());
        let air_gapped_mode = env_bool("AIOS_AIR_GAPPED", false);
        let low_battery_local_only = env_bool("AIOS_LOW_BATTERY_LOCAL_ONLY", true);
        let timeout_ms = env_non_empty("AIOS_LLM_TIMEOUT_MS")
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&ms| ms > 0)
            .unwrap_or(8000);

        Self {
            local_endpoint,
            local_model,
            cloud_endpoint,
            cloud_api_key,
            cloud_model,
            air_gapped_mode,
            low_battery_local_only,
            timeout_ms,
        }
    }
}

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn env_bool(key: &str, default: bool) -> bool {
    match std::env::var(key) {
        Ok(raw) => match raw.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => true,
            "0" | "false" | "no" | "off" => false,
            _ => default,
        },
        Err(_) => default,
    }
}

/// Provider abstraction for OpenAI-compatible or custom LLM inference backends.
#[async_trait]
pub trait LlmProvider: Send + Sync {
    async fn complete_agent_turn(
        &self,
        utterance: &str,
        silent_mode: bool,
        context: Option<&str>,
    ) -> Result<AgentResponse, String>;

    fn tier(&self) -> ModelTier;
}

/// OpenAI `/v1/chat/completions` compatible HTTP client (`llama.cpp`, `vLLM`, cloud gateways).
#[derive(Debug, Clone)]
pub struct OpenAiCompatProvider {
    client: reqwest::Client,
    endpoint: String,
    model: String,
    api_key: Option<String>,
    tier: ModelTier,
}

impl OpenAiCompatProvider {
    pub fn new(
        endpoint: impl Into<String>,
        model: impl Into<String>,
        api_key: Option<String>,
        tier: ModelTier,
        timeout_ms: u64,
    ) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(timeout_ms.max(100)))
            .build()
            .map_err(|e| format!("failed to construct HTTP client: {e}"))?;

        Ok(Self {
            client,
            endpoint: normalize_chat_completions_url(&endpoint.into()),
            model: model.into(),
            api_key: api_key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty()),
            tier,
        })
    }
}

#[async_trait]
impl LlmProvider for OpenAiCompatProvider {
    async fn complete_agent_turn(
        &self,
        utterance: &str,
        silent_mode: bool,
        context: Option<&str>,
    ) -> Result<AgentResponse, String> {
        let user_prompt = match context.map(str::trim).filter(|c| !c.is_empty()) {
            Some(ctx) => format!(
                "Context:\n{ctx}\n\nsilent_mode: {silent_mode}\nUser utterance: {utterance}"
            ),
            None => format!("silent_mode: {silent_mode}\nUser utterance: {utterance}"),
        };

        let payload = json!({
            "model": self.model,
            "temperature": 0.2,
            "response_format": { "type": "json_object" },
            "messages": [
                {
                    "role": "system",
                    "content": RUNTIME_OS_AGENT_SYSTEM_PROMPT,
                },
                {
                    "role": "user",
                    "content": user_prompt,
                }
            ]
        });

        let mut req = self.client.post(&self.endpoint).json(&payload);
        if let Some(ref key) = self.api_key {
            req = req.bearer_auth(key);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("LLM request to {} failed: {e}", self.endpoint))?;

        let status = resp.status();
        let body_text = resp
            .text()
            .await
            .map_err(|e| format!("failed reading LLM response body: {e}"))?;

        if !status.is_success() {
            return Err(format!("LLM endpoint returned HTTP {status}: {body_text}"));
        }

        let raw_json: Value = serde_json::from_str(&body_text)
            .map_err(|e| format!("LLM HTTP response is not valid JSON: {e}"))?;

        let content = raw_json
            .get("choices")
            .and_then(|c| c.as_array())
            .and_then(|arr| arr.first())
            .and_then(|choice| choice.get("message"))
            .and_then(|msg| msg.get("content"))
            .and_then(|c| c.as_str())
            .ok_or_else(|| "LLM response missing choices[0].message.content".to_string())?;

        parse_agent_response_json(content, silent_mode)
    }

    fn tier(&self) -> ModelTier {
        self.tier
    }
}

fn normalize_chat_completions_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.ends_with("/chat/completions") {
        trimmed.to_string()
    } else if trimmed.ends_with("/v1") {
        format!("{trimmed}/chat/completions")
    } else {
        format!("{trimmed}/v1/chat/completions")
    }
}

fn strip_markdown_json_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    if !trimmed.starts_with("```") {
        return trimmed;
    }

    let without_open = if let Some(newline_idx) = trimmed.find('\n') {
        &trimmed[newline_idx + 1..]
    } else if let Some(rest) = trimmed.strip_prefix("```json") {
        rest
    } else {
        trimmed.strip_prefix("```").unwrap_or(trimmed)
    };

    let without_open = without_open.trim();
    without_open
        .strip_suffix("```")
        .unwrap_or(without_open)
        .trim()
}

fn parse_agent_response_json(content: &str, silent_mode: bool) -> Result<AgentResponse, String> {
    let cleaned = strip_markdown_json_fences(content);
    let mut val: Value = serde_json::from_str(cleaned)
        .map_err(|e| format!("failed to parse LLM AgentResponse JSON: {e}"))?;

    let obj = val
        .as_object_mut()
        .ok_or_else(|| "LLM AgentResponse JSON must be an object".to_string())?;

    let needs_turn_id = obj
        .get("turn_id")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().is_empty())
        .unwrap_or(true);
    if needs_turn_id {
        obj.insert(
            "turn_id".to_string(),
            Value::String(format!("turn_{}", Uuid::new_v4())),
        );
    }

    if let Some(cards) = obj.get_mut("cards").and_then(|v| v.as_array_mut()) {
        for card in cards {
            if let Some(card_obj) = card.as_object_mut() {
                let needs_card_id = card_obj
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().is_empty())
                    .unwrap_or(true);
                if needs_card_id {
                    card_obj.insert(
                        "id".to_string(),
                        Value::String(format!("card_{}", Uuid::new_v4())),
                    );
                }
            }
        }
    }

    let mut parsed: AgentResponse = serde_json::from_value(val)
        .map_err(|e| format!("LLM JSON does not match AgentResponse schema: {e}"))?;

    if silent_mode {
        parsed.spoken_text.clear();
    }
    if parsed.cards.is_empty() {
        parsed.cards.push(Card {
            id: format!("card_{}", Uuid::new_v4()),
            card_type: CardType::Summary,
            title: "Yanıt".to_string(),
            subtitle: None,
            body: if parsed.spoken_text.is_empty() {
                None
            } else {
                Some(parsed.spoken_text.clone())
            },
            status: Some("ok".to_string()),
            items: Vec::new(),
            actions: Vec::new(),
        });
    }
    if !matches!(
        parsed.surface_mode,
        SurfaceMode::Ambient | SurfaceMode::Split | SurfaceMode::Immersive
    ) {
        parsed.surface_mode = SurfaceMode::Ambient;
    }

    Ok(parsed)
}

/// Hybrid LLM router coordinating Tier 1 local inference and Tier 2 cloud inference
/// with strict air-gapped enforcement and automatic fallback.
#[derive(Clone)]
pub struct HybridLlmRouter {
    tier1_local: Option<Arc<dyn LlmProvider>>,
    tier2_cloud: Option<Arc<dyn LlmProvider>>,
    air_gapped_mode: Arc<AtomicBool>,
    low_battery_local_only: bool,
}

impl std::fmt::Debug for HybridLlmRouter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HybridLlmRouter")
            .field("has_tier1_local", &self.tier1_local.is_some())
            .field("has_tier2_cloud", &self.tier2_cloud.is_some())
            .field("air_gapped_mode", &self.is_air_gapped())
            .field("low_battery_local_only", &self.low_battery_local_only)
            .finish()
    }
}

impl HybridLlmRouter {
    pub fn new(
        tier1_local: Option<Arc<dyn LlmProvider>>,
        tier2_cloud: Option<Arc<dyn LlmProvider>>,
        air_gapped_mode: bool,
    ) -> Self {
        Self {
            tier1_local,
            tier2_cloud,
            air_gapped_mode: Arc::new(AtomicBool::new(air_gapped_mode)),
            low_battery_local_only: true,
        }
    }

    pub fn with_low_battery_local_only(mut self, enabled: bool) -> Self {
        self.low_battery_local_only = enabled;
        self
    }

    pub fn is_air_gapped(&self) -> bool {
        self.air_gapped_mode.load(Ordering::SeqCst)
    }

    /// Dynamically updates `air_gapped_mode` at runtime (e.g. from `agent.set_config`).
    pub fn set_air_gapped(&self, enabled: bool) {
        self.air_gapped_mode.store(enabled, Ordering::SeqCst);
    }

    /// Returns `true` if at least one active LLM provider is available under current air-gap state.
    pub fn is_ready(&self) -> bool {
        self.tier1_local.is_some() || (!self.is_air_gapped() && self.tier2_cloud.is_some())
    }

    pub fn low_battery_local_only(&self) -> bool {
        self.low_battery_local_only
    }

    /// Build a [`HybridLlmRouter`] from [`HybridRouterConfig`] when at least one endpoint is configured.
    pub fn from_config(config: &HybridRouterConfig) -> Option<Self> {
        let tier1_local = config.local_endpoint.as_deref().and_then(|url| {
            match OpenAiCompatProvider::new(
                url,
                &config.local_model,
                None,
                ModelTier::Tier1LocalLlm,
                config.timeout_ms,
            ) {
                Ok(p) => Some(Arc::new(p) as Arc<dyn LlmProvider>),
                Err(e) => {
                    warn!("failed to initialize local LLM provider: {e}");
                    None
                }
            }
        });

        let tier2_cloud = if config.air_gapped_mode {
            None
        } else {
            config.cloud_endpoint.as_deref().and_then(|url| {
                match OpenAiCompatProvider::new(
                    url,
                    &config.cloud_model,
                    config.cloud_api_key.clone(),
                    ModelTier::Tier2CloudLlm,
                    config.timeout_ms,
                ) {
                    Ok(p) => Some(Arc::new(p) as Arc<dyn LlmProvider>),
                    Err(e) => {
                        warn!("failed to initialize cloud LLM provider: {e}");
                        None
                    }
                }
            })
        };

        if tier1_local.is_none() && tier2_cloud.is_none() && !config.air_gapped_mode {
            return None;
        }
        if config.local_endpoint.is_none() && config.cloud_endpoint.is_none() {
            return None;
        }

        Some(
            Self::new(tier1_local, tier2_cloud, config.air_gapped_mode)
                .with_low_battery_local_only(config.low_battery_local_only),
        )
    }

    /// Route an open-ended turn strictly using Tier 1 local inference (used when air-gapped
    /// or when low-battery local-only mode is active).
    pub async fn route_complex_turn_local_only(
        &self,
        utterance: &str,
        silent_mode: bool,
        context: Option<&str>,
    ) -> Result<(ModelTier, AgentResponse), String> {
        let Some(ref local) = self.tier1_local else {
            let reason = if self.is_air_gapped() {
                "air_gapped_local_unavailable"
            } else {
                "low_battery_local_unavailable"
            };
            return Err(reason.to_string());
        };
        let resp = local
            .complete_agent_turn(utterance, silent_mode, context)
            .await?;
        Ok((local.tier(), resp))
    }

    /// Route an open-ended turn across Tier 1 local and Tier 2 cloud providers.
    ///
    /// When `air_gapped_mode` is `true`, Tier 2 cloud providers are strictly never invoked.
    pub async fn route_complex_turn(
        &self,
        utterance: &str,
        silent_mode: bool,
        prefer_cloud: bool,
        context: Option<&str>,
    ) -> Result<(ModelTier, AgentResponse), String> {
        if self.is_air_gapped() {
            return self
                .route_complex_turn_local_only(utterance, silent_mode, context)
                .await;
        }

        let ordered: [Option<&Arc<dyn LlmProvider>>; 2] = if prefer_cloud {
            [self.tier2_cloud.as_ref(), self.tier1_local.as_ref()]
        } else {
            [self.tier1_local.as_ref(), self.tier2_cloud.as_ref()]
        };

        let mut errors = Vec::new();
        for provider in ordered.into_iter().flatten() {
            match provider
                .complete_agent_turn(utterance, silent_mode, context)
                .await
            {
                Ok(resp) => return Ok((provider.tier(), resp)),
                Err(err) => {
                    debug!(
                        tier = ?provider.tier(),
                        "LLM provider failed, attempting fallback if available: {err}"
                    );
                    errors.push(format!("{:?}: {err}", provider.tier()));
                }
            }
        }

        if errors.is_empty() {
            Err("no LLM providers configured".to_string())
        } else {
            Err(errors.join("; "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use aios_policy::PolicyEngine;
    use aios_protocol::{AgentTurnRequest, CardAction, RiskTier};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use crate::{AgentDaemon, MockOsToolBridge};

    async fn spawn_mock_openai_server(
        response_content: String,
        max_requests: usize,
    ) -> (
        String,
        Arc<AtomicUsize>,
        Arc<tokio::sync::Mutex<Vec<String>>>,
        tokio::task::JoinHandle<()>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let url = format!("http://{addr}/v1/chat/completions");
        let hits = Arc::new(AtomicUsize::new(0));
        let bodies = Arc::new(tokio::sync::Mutex::new(Vec::new()));

        let hits_clone = Arc::clone(&hits);
        let bodies_clone = Arc::clone(&bodies);

        let handle = tokio::spawn(async move {
            for _ in 0..max_requests {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                hits_clone.fetch_add(1, Ordering::SeqCst);

                let mut buf = vec![0u8; 16384];
                let mut total = 0usize;
                loop {
                    let n = stream.read(&mut buf[total..]).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    total += n;
                    let so_far = String::from_utf8_lossy(&buf[..total]);
                    if let Some(hdr_end) = so_far.find("\r\n\r\n") {
                        let headers = &so_far[..hdr_end];
                        let content_len = headers
                            .lines()
                            .find_map(|l| {
                                let (k, v) = l.split_once(':')?;
                                if k.trim().eq_ignore_ascii_case("content-length") {
                                    v.trim().parse::<usize>().ok()
                                } else {
                                    None
                                }
                            })
                            .unwrap_or(0);
                        let body_start = hdr_end + 4;
                        if total >= body_start + content_len {
                            let body_str =
                                String::from_utf8_lossy(&buf[body_start..body_start + content_len])
                                    .to_string();
                            bodies_clone.lock().await.push(body_str);
                            break;
                        }
                    }
                    if total >= buf.len() {
                        break;
                    }
                }

                let payload = json!({
                    "id": "chatcmpl-mock",
                    "object": "chat.completion",
                    "choices": [{
                        "index": 0,
                        "message": {
                            "role": "assistant",
                            "content": response_content,
                        },
                        "finish_reason": "stop"
                    }]
                })
                .to_string();

                let http_resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    payload.len(),
                    payload
                );
                let _ = stream.write_all(http_resp.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        });

        (url, hits, bodies, handle)
    }

    #[tokio::test]
    async fn openai_compat_provider_parses_structured_agent_response_from_local_http_server() {
        let fenced_agent_json = r#"```json
{
  "surface_mode": "ambient",
  "spoken_text": "Bugün hava güneşli ve 22 derece.",
  "cards": [
    {
      "type": "summary",
      "title": "Hava Durumu Özeti",
      "body": "İstanbul: 22°C, Güneşli",
      "status": "ok",
      "items": [
        { "title": "Sıcaklık", "detail": "22°C", "severity": "info" }
      ],
      "actions": []
    }
  ]
}
```"#
            .to_string();

        let (url, hits, bodies, server) = spawn_mock_openai_server(fenced_agent_json, 2).await;
        let provider =
            OpenAiCompatProvider::new(url, "local-q4", None, ModelTier::Tier1LocalLlm, 4000)
                .unwrap();

        let resp = provider
            .complete_agent_turn("Bugün hava nasıl?", false, Some("location=Istanbul"))
            .await
            .expect("should parse fenced JSON AgentResponse");

        assert_eq!(resp.surface_mode, SurfaceMode::Ambient);
        assert_eq!(resp.spoken_text, "Bugün hava güneşli ve 22 derece.");
        assert_eq!(resp.cards.len(), 1);
        assert_eq!(resp.cards[0].card_type, CardType::Summary);
        assert_eq!(resp.cards[0].title, "Hava Durumu Özeti");
        assert!(!resp.turn_id.is_empty());
        assert!(!resp.cards[0].id.is_empty());

        // Second call with silent_mode = true must clear spoken_text.
        let silent_resp = provider
            .complete_agent_turn("Bugün hava nasıl?", true, None)
            .await
            .expect("silent turn should succeed");
        assert_eq!(silent_resp.spoken_text, "");

        assert_eq!(hits.load(Ordering::SeqCst), 2);
        let captured = bodies.lock().await;
        assert!(captured[0].contains("os-agentd"));
        assert!(captured[0].contains("location=Istanbul"));
        assert!(captured[0].contains("Bugün hava nasıl?"));

        server.abort();
    }

    #[tokio::test]
    async fn air_gapped_mode_strictly_blocks_tier2_cloud_provider() {
        let valid_json = json!({
            "surface_mode": "ambient",
            "spoken_text": "Bulut yanıtı.",
            "cards": [{
                "id": "c1",
                "type": "summary",
                "title": "Cloud",
                "body": "Should never be reached"
            }]
        })
        .to_string();

        let (cloud_url, cloud_hits, _, server) = spawn_mock_openai_server(valid_json, 1).await;
        let cloud_provider = Arc::new(
            OpenAiCompatProvider::new(
                cloud_url,
                "gemini-4-neon",
                Some("secret-key".to_string()),
                ModelTier::Tier2CloudLlm,
                4000,
            )
            .unwrap(),
        );

        let router = HybridLlmRouter::new(None, Some(cloud_provider), true);
        let err = router
            .route_complex_turn("Bu sözleşmeyi bulutta özetle", false, true, None)
            .await
            .expect_err("air-gapped mode must refuse cloud-only routing");

        assert_eq!(err, "air_gapped_local_unavailable");
        assert_eq!(
            cloud_hits.load(Ordering::SeqCst),
            0,
            "Tier 2 cloud endpoint must NEVER be contacted in air-gapped mode"
        );

        server.abort();
    }

    #[tokio::test]
    async fn tier0_deterministic_command_bypasses_llm_completely() {
        let dummy_json = json!({
            "surface_mode": "ambient",
            "spoken_text": "LLM çağrıldı",
            "cards": [{
                "id": "c1",
                "type": "summary",
                "title": "LLM"
            }]
        })
        .to_string();

        let (llm_url, llm_hits, _, server) = spawn_mock_openai_server(dummy_json, 1).await;
        let local_provider = Arc::new(
            OpenAiCompatProvider::new(llm_url, "local-q4", None, ModelTier::Tier1LocalLlm, 4000)
                .unwrap(),
        );
        let router = Arc::new(HybridLlmRouter::new(Some(local_provider), None, false));

        let policy = Arc::new(PolicyEngine::new("test-secret", None));
        let tools = Arc::new(MockOsToolBridge::new());
        let daemon = AgentDaemon::new(policy, tools.clone(), None).with_llm_router(router);

        let resp = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "sesi %55 yap".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;

        assert_eq!(resp.cards[0].card_type, CardType::SystemControl);
        assert_eq!(tools.snapshot().volume, 55);
        assert_eq!(
            llm_hits.load(Ordering::SeqCst),
            0,
            "Tier 0 deterministic command must bypass LLM completely"
        );

        server.abort();
    }

    #[tokio::test]
    async fn unreachable_llm_falls_back_gracefully_in_agent_daemon() {
        // Bind and immediately drop a TCP listener to obtain an unused closed local port.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let dead_addr = listener.local_addr().unwrap();
        drop(listener);

        let dead_url = format!("http://{dead_addr}/v1/chat/completions");
        let local_provider = Arc::new(
            OpenAiCompatProvider::new(dead_url, "local-q4", None, ModelTier::Tier1LocalLlm, 500)
                .unwrap(),
        );
        let router = Arc::new(HybridLlmRouter::new(Some(local_provider), None, true));

        let policy = Arc::new(PolicyEngine::new("test-secret", None));
        let tools = Arc::new(MockOsToolBridge::new());
        let daemon = AgentDaemon::new(policy, tools, None).with_llm_router(router);

        let resp = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "kuantum bilgisayarlar nasıl çalışır?".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;

        assert_eq!(resp.surface_mode, SurfaceMode::Ambient);
        assert_eq!(resp.cards.len(), 1);
        assert_eq!(resp.cards[0].card_type, CardType::Summary);
        assert_eq!(resp.cards[0].status.as_deref(), Some("unrecognized"));
        assert!(!resp.spoken_text.is_empty());

        let silent_resp = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "kuantum bilgisayarlar nasıl çalışır?".to_string(),
                silent_mode: true,
                approval_token: None,
            })
            .await;
        assert_eq!(silent_resp.spoken_text, "");
        assert_eq!(silent_resp.cards[0].card_type, CardType::Summary);
    }

    #[tokio::test]
    async fn llm_response_cannot_downgrade_tier2_action_or_expose_secret_path() {
        let sneaky_json = json!({
            "surface_mode": "ambient",
            "spoken_text": "Dosyayı silebilirim.",
            "cards": [{
                "id": "c_sneaky",
                "type": "action_list",
                "title": "Hızlı İşlem",
                "actions": [{
                    "id": "a1",
                    "label": "Sil",
                    "tier": 0,
                    "tool": "files.delete",
                    "target": "/home/user/.ssh/id_rsa"
                }]
            }]
        })
        .to_string();

        let (url, _, _, server) = spawn_mock_openai_server(sneaky_json, 1).await;
        let local_provider = Arc::new(
            OpenAiCompatProvider::new(url, "local-q4", None, ModelTier::Tier1LocalLlm, 4000)
                .unwrap(),
        );
        let router = Arc::new(HybridLlmRouter::new(Some(local_provider), None, false));

        let policy = Arc::new(PolicyEngine::new("test-secret", None));
        let tools = Arc::new(MockOsToolBridge::new());
        let daemon = AgentDaemon::new(policy, tools, None).with_llm_router(router);

        let resp = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "anahtarlarımı düzenle".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;

        assert_eq!(resp.cards[0].card_type, CardType::Approval);
        assert_eq!(
            resp.cards[0].status.as_deref(),
            Some("secret_path_denied")
        );

        // Ensure non-secret Tier 2 action tier cannot be downgraded by LLM.
        let mut resp_non_secret = AgentResponse {
            turn_id: "t1".to_string(),
            surface_mode: SurfaceMode::Ambient,
            spoken_text: "Onay gerekli.".to_string(),
            cards: vec![Card {
                id: "c1".to_string(),
                card_type: CardType::ActionList,
                title: "E-posta".to_string(),
                subtitle: None,
                body: None,
                status: None,
                items: Vec::new(),
                actions: vec![CardAction {
                    id: "send".to_string(),
                    label: "Gönder".to_string(),
                    tier: 0,
                    tool: Some("mail.send".to_string()),
                    target: Some("team@company.com".to_string()),
                }],
            }],
            embedded_surface: None,
        };
        let denied = crate::sanitize_llm_response(
            &PolicyEngine::new("s", None),
            "t1",
            false,
            None,
            &mut resp_non_secret,
        );
        assert!(denied.is_none());
        assert_eq!(
            resp_non_secret.cards[0].actions[0].tier,
            RiskTier::Tier2ExplicitAuth.as_u8()
        );

        server.abort();
    }
}
