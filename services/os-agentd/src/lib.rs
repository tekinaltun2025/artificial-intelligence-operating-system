//! Core OS Agent daemon library: deterministic intent routing, policy enforcement,
//! system tool bridge, and JSON-RPC 2.0 UDS server.

pub mod dbus_bridge;
pub mod llm;
pub mod surface;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use aios_policy::PolicyEngine;
use aios_protocol::{
    AgentResponse, AgentTurnRequest, ApprovalToken, Card, CardAction, CardItem, CardSeverity,
    CardType, EmbeddedLayout, EmbeddedSurface, JsonRpcRequest, JsonRpcResponse, MemorySearchHit,
    MemorySearchQuery, RiskTier, SurfaceCommand, SurfaceMode, read_ndjson, uds_rpc_call,
    write_ndjson,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::io::BufReader;
use tokio::net::{UnixListener, UnixStream};
use tokio::process::Command;
use tokio::task::JoinHandle;
use tracing::{error, info, warn};
use uuid::Uuid;

/// Abstraction over OS-level capabilities executed by `os-agentd`.
#[async_trait]
pub trait OsToolBridge: Send + Sync {
    async fn set_volume(&self, percent: u8) -> Result<String, String>;
    async fn set_brightness(&self, percent: u8) -> Result<String, String>;
    async fn set_wifi(&self, enabled: bool) -> Result<String, String>;
    async fn connect_bluetooth(&self, device: &str) -> Result<String, String>;
    async fn get_battery(&self) -> Result<(u8, String), String>;
    async fn launch_embedded_app(
        &self,
        app_id: &str,
        target: Option<&str>,
        layout: EmbeddedLayout,
    ) -> Result<String, String>;
    async fn delete_file(&self, path: &str) -> Result<String, String>;
    async fn send_email(&self, recipient: &str, subject: &str) -> Result<String, String>;
}

/// Recorded state and action log for [`MockOsToolBridge`].
#[derive(Debug, Clone)]
pub struct MockToolState {
    pub volume: u8,
    pub brightness: u8,
    pub wifi_enabled: bool,
    pub connected_bluetooth: Option<String>,
    pub battery: (u8, String),
    pub launched_apps: Vec<(String, Option<String>, EmbeddedLayout)>,
    pub deleted_files: Vec<String>,
    pub sent_emails: Vec<(String, String)>,
    pub executed_actions: Vec<String>,
}

impl Default for MockToolState {
    fn default() -> Self {
        Self {
            volume: 50,
            brightness: 70,
            wifi_enabled: true,
            connected_bluetooth: None,
            battery: (84, "Discharging".to_string()),
            launched_apps: Vec::new(),
            deleted_files: Vec::new(),
            sent_emails: Vec::new(),
            executed_actions: Vec::new(),
        }
    }
}

/// In-memory mock implementation of [`OsToolBridge`] for deterministic testing.
#[derive(Debug, Default)]
pub struct MockOsToolBridge {
    state: Mutex<MockToolState>,
}

impl MockOsToolBridge {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> MockToolState {
        self.state.lock().expect("mock bridge mutex poisoned").clone()
    }

    pub fn set_mock_battery(&self, percent: u8, status: impl Into<String>) {
        let mut guard = self.state.lock().expect("mock bridge mutex poisoned");
        guard.battery = (percent.min(100), status.into());
    }
}

#[async_trait]
impl OsToolBridge for MockOsToolBridge {
    async fn set_volume(&self, percent: u8) -> Result<String, String> {
        let clamped = percent.min(100);
        let mut guard = self.state.lock().expect("mock bridge mutex poisoned");
        guard.volume = clamped;
        guard
            .executed_actions
            .push(format!("set_volume:{clamped}"));
        Ok(format!("Volume set to {clamped}%"))
    }

    async fn set_brightness(&self, percent: u8) -> Result<String, String> {
        let clamped = percent.min(100);
        let mut guard = self.state.lock().expect("mock bridge mutex poisoned");
        guard.brightness = clamped;
        guard
            .executed_actions
            .push(format!("set_brightness:{clamped}"));
        Ok(format!("Brightness set to {clamped}%"))
    }

    async fn set_wifi(&self, enabled: bool) -> Result<String, String> {
        let mut guard = self.state.lock().expect("mock bridge mutex poisoned");
        guard.wifi_enabled = enabled;
        guard.executed_actions.push(format!("set_wifi:{enabled}"));
        Ok(if enabled {
            "Wi-Fi enabled".to_string()
        } else {
            "Wi-Fi disabled".to_string()
        })
    }

    async fn connect_bluetooth(&self, device: &str) -> Result<String, String> {
        let mut guard = self.state.lock().expect("mock bridge mutex poisoned");
        guard.connected_bluetooth = Some(device.to_string());
        guard
            .executed_actions
            .push(format!("connect_bluetooth:{device}"));
        Ok(format!("Connected to {device}"))
    }

    async fn get_battery(&self) -> Result<(u8, String), String> {
        let mut guard = self.state.lock().expect("mock bridge mutex poisoned");
        guard.executed_actions.push("get_battery".to_string());
        Ok(guard.battery.clone())
    }

    async fn launch_embedded_app(
        &self,
        app_id: &str,
        target: Option<&str>,
        layout: EmbeddedLayout,
    ) -> Result<String, String> {
        let mut guard = self.state.lock().expect("mock bridge mutex poisoned");
        guard
            .launched_apps
            .push((app_id.to_string(), target.map(str::to_string), layout));
        guard
            .executed_actions
            .push(format!("launch_embedded_app:{app_id}"));
        Ok(format!("Launched {app_id}"))
    }

    async fn delete_file(&self, path: &str) -> Result<String, String> {
        let mut guard = self.state.lock().expect("mock bridge mutex poisoned");
        guard.deleted_files.push(path.to_string());
        guard.executed_actions.push(format!("delete_file:{path}"));
        Ok(format!("Deleted {path}"))
    }

    async fn send_email(&self, recipient: &str, subject: &str) -> Result<String, String> {
        let mut guard = self.state.lock().expect("mock bridge mutex poisoned");
        guard
            .sent_emails
            .push((recipient.to_string(), subject.to_string()));
        guard
            .executed_actions
            .push(format!("send_email:{recipient}"));
        Ok(format!("Email sent to {recipient}"))
    }
}

/// Safe Linux desktop bridge invoking standard system utilities (`pactl`, `brightnessctl`,
/// `nmcli`, `bluetoothctl`, sysfs power supply, and `gio`/`flatpak`).
#[derive(Debug, Default)]
pub struct LinuxSystemToolBridge;

impl LinuxSystemToolBridge {
    pub fn new() -> Self {
        Self
    }

    async fn run_cmd(program: &str, args: &[&str]) -> Result<String, String> {
        let output = Command::new(program)
            .args(args)
            .output()
            .await
            .map_err(|e| format!("failed to execute {program}: {e}"))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(format!("{program} exited with {}: {stderr}", output.status))
        }
    }
}

#[async_trait]
impl OsToolBridge for LinuxSystemToolBridge {
    async fn set_volume(&self, percent: u8) -> Result<String, String> {
        let pct = format!("{}%", percent.min(100));
        Self::run_cmd("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &pct]).await?;
        Ok(format!("Volume set to {pct}"))
    }

    async fn set_brightness(&self, percent: u8) -> Result<String, String> {
        let pct = format!("{}%", percent.min(100));
        Self::run_cmd("brightnessctl", &["set", &pct]).await?;
        Ok(format!("Brightness set to {pct}"))
    }

    async fn set_wifi(&self, enabled: bool) -> Result<String, String> {
        let state = if enabled { "on" } else { "off" };
        Self::run_cmd("nmcli", &["radio", "wifi", state]).await?;
        Ok(format!("Wi-Fi turned {state}"))
    }

    async fn connect_bluetooth(&self, device: &str) -> Result<String, String> {
        Self::run_cmd("bluetoothctl", &["connect", device]).await?;
        Ok(format!("Connected to {device}"))
    }

    async fn get_battery(&self) -> Result<(u8, String), String> {
        for bat in ["BAT0", "BAT1"] {
            let cap_path = format!("/sys/class/power_supply/{bat}/capacity");
            let status_path = format!("/sys/class/power_supply/{bat}/status");
            if let Ok(cap_raw) = tokio::fs::read_to_string(&cap_path).await {
                let pct = cap_raw.trim().parse::<u8>().unwrap_or(0).min(100);
                let status = tokio::fs::read_to_string(&status_path)
                    .await
                    .unwrap_or_else(|_| "Unknown".to_string())
                    .trim()
                    .to_string();
                return Ok((pct, status));
            }
        }
        Err("No battery device found under /sys/class/power_supply".to_string())
    }

    async fn launch_embedded_app(
        &self,
        app_id: &str,
        target: Option<&str>,
        _layout: EmbeddedLayout,
    ) -> Result<String, String> {
        let mut cmd = Command::new("flatpak");
        cmd.arg("run").arg(app_id);
        if let Some(t) = target {
            cmd.arg(t);
        }
        cmd.spawn()
            .map_err(|e| format!("failed to launch {app_id}: {e}"))?;
        Ok(format!("Launched {app_id}"))
    }

    async fn delete_file(&self, path: &str) -> Result<String, String> {
        tokio::fs::remove_file(path)
            .await
            .map_err(|e| format!("failed to delete {path}: {e}"))?;
        Ok(format!("Deleted {path}"))
    }

    async fn send_email(&self, recipient: &str, subject: &str) -> Result<String, String> {
        let mut child = Command::new("sendmail")
            .arg(recipient)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("failed to invoke sendmail: {e}"))?;

        if let Some(mut stdin) = child.stdin.take() {
            use tokio::io::AsyncWriteExt;
            let body = format!("To: {recipient}\nSubject: {subject}\n\nSent by AIOS agent.\n");
            stdin
                .write_all(body.as_bytes())
                .await
                .map_err(|e| format!("failed to write email payload: {e}"))?;
        }
        let status = child
            .wait()
            .await
            .map_err(|e| format!("sendmail wait failed: {e}"))?;
        if status.success() {
            Ok(format!("Email sent to {recipient}"))
        } else {
            Err(format!("sendmail exited with {status}"))
        }
    }
}

/// Request parameters for JSON-RPC method `agent.approve`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentApproveRequest {
    pub action: String,
    pub target: String,
    #[serde(default)]
    pub tier: Option<u8>,
}

/// Core OS Agent daemon combining `PolicyEngine`, `OsToolBridge`, optional `memoryd` UDS IPC,
/// and an optional [`llm::HybridLlmRouter`] for open-ended reasoning.
pub struct AgentDaemon {
    policy: Arc<PolicyEngine>,
    tools: Arc<dyn OsToolBridge>,
    memory_socket: Option<PathBuf>,
    llm_router: Option<Arc<llm::HybridLlmRouter>>,
    surface_controller: Option<surface::NiriSurfaceController>,
}

impl AgentDaemon {
    pub fn new(
        policy: Arc<PolicyEngine>,
        tools: Arc<dyn OsToolBridge>,
        memory_socket: Option<PathBuf>,
    ) -> Self {
        Self {
            policy,
            tools,
            memory_socket,
            llm_router: None,
            surface_controller: None,
        }
    }

    /// Attach a [`llm::HybridLlmRouter`] for general/unmatched open-ended turns.
    pub fn with_llm_router(mut self, router: Arc<llm::HybridLlmRouter>) -> Self {
        self.llm_router = Some(router);
        self
    }

    /// Attach a [`surface::NiriSurfaceController`] for live Wayland compositor IPC.
    pub fn with_surface_controller(
        mut self,
        controller: surface::NiriSurfaceController,
    ) -> Self {
        self.surface_controller = Some(controller);
        self
    }

    /// Process a single user turn with fast deterministic Tier 0/1 routing
    /// and strict Tier 2 policy enforcement.
    pub async fn handle_turn(&self, req: AgentTurnRequest) -> AgentResponse {
        let turn_id = format!("turn_{}", Uuid::new_v4());
        let norm = normalize_turkish_lower(&req.utterance);

        if is_delete_intent(&norm) {
            return self.handle_delete_turn(turn_id, &req, &norm).await;
        }
        if is_email_intent(&norm) {
            return self.handle_email_turn(turn_id, &req).await;
        }
        if is_document_intent(&norm) {
            return self.handle_document_turn(turn_id, &req).await;
        }
        if let Some(intent) = detect_surface_intent(&norm) {
            return self.handle_surface_turn(turn_id, &req, intent).await;
        }
        if is_volume_intent(&norm) {
            return self.handle_volume_turn(turn_id, &req, &norm).await;
        }
        if is_brightness_intent(&norm) {
            return self.handle_brightness_turn(turn_id, &req, &norm).await;
        }
        if is_wifi_intent(&norm) {
            return self.handle_wifi_turn(turn_id, &req, &norm).await;
        }
        if is_bluetooth_intent(&norm) {
            return self.handle_bluetooth_turn(turn_id, &req).await;
        }
        if is_battery_intent(&norm) {
            return self.handle_battery_turn(turn_id, &req).await;
        }

        if let Some(ref router) = self.llm_router {
            let low_battery = if router.low_battery_local_only() {
                matches!(self.tools.get_battery().await, Ok((pct, _)) if pct < 20)
            } else {
                false
            };

            let context = if low_battery {
                Some("power_state.low_battery=true")
            } else {
                None
            };

            let llm_result = if low_battery && router.low_battery_local_only() {
                router
                    .route_complex_turn_local_only(&req.utterance, req.silent_mode, context)
                    .await
            } else {
                router
                    .route_complex_turn(&req.utterance, req.silent_mode, false, context)
                    .await
            };

            match llm_result {
                Ok((tier, mut resp)) => {
                    info!(?tier, "os-agentd handled open-ended turn via hybrid LLM router");
                    if let Some(denied) = sanitize_llm_response(
                        &self.policy,
                        &turn_id,
                        req.silent_mode,
                        req.approval_token.as_ref(),
                        &mut resp,
                    ) {
                        return denied;
                    }
                    return resp;
                }
                Err(err) => {
                    warn!("hybrid LLM router unavailable, falling back to offline summary: {err}");
                }
            }
        }

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Ambient,
            spoken_text: spoken(req.silent_mode, "Bu komutu anlayamadım."),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::Summary,
                title: "Komut Anlaşılamadı".to_string(),
                subtitle: None,
                body: Some(format!("İstek: {}", req.utterance)),
                status: Some("unrecognized".to_string()),
                items: Vec::new(),
                actions: Vec::new(),
            }],
            embedded_surface: None,
        }
    }

    async fn handle_volume_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
        norm: &str,
    ) -> AgentResponse {
        let percent = parse_percentage(norm, 50);
        let target = format!("{percent}%");
        let decision = self
            .policy
            .evaluate("system.audio.set", &target, req.approval_token.as_ref());

        if !decision.allowed {
            return denied_card_response(
                turn_id,
                req.silent_mode,
                "system.audio.set",
                &target,
                decision.reason,
            );
        }

        let (status, detail, text) = match self.tools.set_volume(percent).await {
            Ok(msg) => (
                "ok",
                msg,
                format!("Ses seviyesi %{percent} olarak ayarlandı."),
            ),
            Err(err) => ("error", err, "Ses seviyesi ayarlanamadı.".to_string()),
        };

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Ambient,
            spoken_text: spoken(req.silent_mode, &text),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::SystemControl,
                title: "Ses Kontrolü".to_string(),
                subtitle: Some(format!("%{percent}")),
                body: Some(detail),
                status: Some(status.to_string()),
                items: Vec::new(),
                actions: Vec::new(),
            }],
            embedded_surface: None,
        }
    }

    async fn handle_brightness_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
        norm: &str,
    ) -> AgentResponse {
        let percent = parse_percentage(norm, 50);
        let target = format!("{percent}%");
        let decision =
            self.policy
                .evaluate("system.display.set", &target, req.approval_token.as_ref());

        if !decision.allowed {
            return denied_card_response(
                turn_id,
                req.silent_mode,
                "system.display.set",
                &target,
                decision.reason,
            );
        }

        let (status, detail, text) = match self.tools.set_brightness(percent).await {
            Ok(msg) => (
                "ok",
                msg,
                format!("Ekran parlaklığı %{percent} olarak ayarlandı."),
            ),
            Err(err) => ("error", err, "Ekran parlaklığı ayarlanamadı.".to_string()),
        };

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Ambient,
            spoken_text: spoken(req.silent_mode, &text),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::SystemControl,
                title: "Ekran Parlaklığı".to_string(),
                subtitle: Some(format!("%{percent}")),
                body: Some(detail),
                status: Some(status.to_string()),
                items: Vec::new(),
                actions: Vec::new(),
            }],
            embedded_surface: None,
        }
    }

    async fn handle_wifi_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
        norm: &str,
    ) -> AgentResponse {
        let enabled = !(contains_word(norm, "off")
            || norm.contains("kapat")
            || norm.contains("kapa")
            || norm.contains("disable"));
        let target = if enabled { "on" } else { "off" };
        let decision =
            self.policy
                .evaluate("system.network.wifi", target, req.approval_token.as_ref());

        if !decision.allowed {
            return denied_card_response(
                turn_id,
                req.silent_mode,
                "system.network.wifi",
                target,
                decision.reason,
            );
        }

        let (status, detail, text) = match self.tools.set_wifi(enabled).await {
            Ok(msg) => (
                "ok",
                msg,
                if enabled {
                    "Wi-Fi açıldı.".to_string()
                } else {
                    "Wi-Fi kapatıldı.".to_string()
                },
            ),
            Err(err) => ("error", err, "Wi-Fi durumu değiştirilemedi.".to_string()),
        };

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Ambient,
            spoken_text: spoken(req.silent_mode, &text),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::SystemControl,
                title: "Wi-Fi".to_string(),
                subtitle: Some(if enabled { "Açık" } else { "Kapalı" }.to_string()),
                body: Some(detail),
                status: Some(status.to_string()),
                items: Vec::new(),
                actions: Vec::new(),
            }],
            embedded_surface: None,
        }
    }

    async fn handle_bluetooth_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
    ) -> AgentResponse {
        let device = extract_bluetooth_device(&req.utterance);
        let decision = self.policy.evaluate(
            "system.bluetooth.connect",
            &device,
            req.approval_token.as_ref(),
        );

        if !decision.allowed {
            return denied_card_response(
                turn_id,
                req.silent_mode,
                "system.bluetooth.connect",
                &device,
                decision.reason,
            );
        }

        let (status, detail, text) = match self.tools.connect_bluetooth(&device).await {
            Ok(msg) => ("ok", msg, format!("{device} cihazına bağlanıldı.")),
            Err(err) => ("error", err, "Bluetooth bağlantısı kurulamadı.".to_string()),
        };

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Ambient,
            spoken_text: spoken(req.silent_mode, &text),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::SystemControl,
                title: "Bluetooth".to_string(),
                subtitle: Some(device),
                body: Some(detail),
                status: Some(status.to_string()),
                items: Vec::new(),
                actions: Vec::new(),
            }],
            embedded_surface: None,
        }
    }

    async fn handle_battery_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
    ) -> AgentResponse {
        let decision = self.policy.evaluate(
            "system.power.status",
            "battery",
            req.approval_token.as_ref(),
        );
        if !decision.allowed {
            return denied_card_response(
                turn_id,
                req.silent_mode,
                "system.power.status",
                "battery",
                decision.reason,
            );
        }

        let (status, subtitle, detail, text) = match self.tools.get_battery().await {
            Ok((pct, state)) => (
                "ok",
                Some(format!("%{pct} ({state})")),
                format!("Battery at {pct}%, status: {state}"),
                format!("Pil seviyesi %{pct}, durum: {state}."),
            ),
            Err(err) => (
                "error",
                None,
                err,
                "Pil durumu okunamadı.".to_string(),
            ),
        };

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Ambient,
            spoken_text: spoken(req.silent_mode, &text),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::SystemControl,
                title: "Pil Durumu".to_string(),
                subtitle,
                body: Some(detail),
                status: Some(status.to_string()),
                items: Vec::new(),
                actions: Vec::new(),
            }],
            embedded_surface: None,
        }
    }

    async fn handle_surface_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
        intent: SurfaceIntent,
    ) -> AgentResponse {
        let (action, target) = match intent {
            SurfaceIntent::Immersive => ("surface.arrange", "immersive"),
            SurfaceIntent::Ambient => ("surface.arrange", "ambient"),
            SurfaceIntent::CloseApp => ("surface.close", "active"),
        };

        let decision = self
            .policy
            .evaluate(action, target, req.approval_token.as_ref());
        if !decision.allowed {
            return denied_card_response(
                turn_id,
                req.silent_mode,
                action,
                target,
                decision.reason,
            );
        }

        if let Some(ref controller) = self.surface_controller {
            let cmd = match intent {
                SurfaceIntent::Immersive => SurfaceCommand::SetMode {
                    mode: SurfaceMode::Immersive,
                },
                SurfaceIntent::Ambient => SurfaceCommand::SetMode {
                    mode: SurfaceMode::Ambient,
                },
                SurfaceIntent::CloseApp => SurfaceCommand::CloseEmbedded {
                    app_id: "active".to_string(),
                },
            };
            if let Err(err) = controller.send_surface_command(&cmd).await {
                warn!(error = %err, "Niri surface IPC command failed");
            }
            if matches!(intent, SurfaceIntent::CloseApp)
                && let Err(err) = controller
                    .send_surface_command(&SurfaceCommand::SetMode {
                        mode: SurfaceMode::Ambient,
                    })
                    .await
            {
                warn!(error = %err, "Niri surface ambient reset command failed");
            }
        }

        match intent {
            SurfaceIntent::Immersive => AgentResponse {
                turn_id,
                surface_mode: SurfaceMode::Immersive,
                spoken_text: spoken(req.silent_mode, "Tam ekran moduna geçildi."),
                cards: vec![Card {
                    id: format!("card_{}", Uuid::new_v4()),
                    card_type: CardType::EmbeddedSurface,
                    title: "Tam Ekran Modu".to_string(),
                    subtitle: Some("Immersive".to_string()),
                    body: Some("Etkin yüzey tam ekran moduna geçirildi.".to_string()),
                    status: Some("ok".to_string()),
                    items: Vec::new(),
                    actions: Vec::new(),
                }],
                embedded_surface: None,
            },
            SurfaceIntent::Ambient => AgentResponse {
                turn_id,
                surface_mode: SurfaceMode::Ambient,
                spoken_text: spoken(req.silent_mode, "Normal ekran moduna dönüldü."),
                cards: vec![Card {
                    id: format!("card_{}", Uuid::new_v4()),
                    card_type: CardType::Summary,
                    title: "Normal Ekran".to_string(),
                    subtitle: Some("Ambient".to_string()),
                    body: Some("Ortam görünümüne geri dönüldü.".to_string()),
                    status: Some("ok".to_string()),
                    items: Vec::new(),
                    actions: Vec::new(),
                }],
                embedded_surface: None,
            },
            SurfaceIntent::CloseApp => AgentResponse {
                turn_id,
                surface_mode: SurfaceMode::Ambient,
                spoken_text: spoken(req.silent_mode, "Uygulama kapatıldı."),
                cards: vec![Card {
                    id: format!("card_{}", Uuid::new_v4()),
                    card_type: CardType::Summary,
                    title: "Uygulama Kapatıldı".to_string(),
                    subtitle: Some("Ambient".to_string()),
                    body: Some("Gömülü uygulama kapatıldı ve normal ekrana dönüldü.".to_string()),
                    status: Some("ok".to_string()),
                    items: Vec::new(),
                    actions: Vec::new(),
                }],
                embedded_surface: None,
            },
        }
    }

    async fn handle_document_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
    ) -> AgentResponse {
        let _ = self.policy.evaluate(
            "memory.search",
            &req.utterance,
            req.approval_token.as_ref(),
        );

        let hits = self.search_memory(&req.utterance).await;
        let target_doc = hits
            .first()
            .map(|h| h.path.clone())
            .or_else(|| extract_document_path(&req.utterance));

        let launch_target = target_doc.as_deref().unwrap_or("org.gnome.Evince");
        let launch_decision = self.policy.evaluate(
            "surface.launch_app",
            launch_target,
            req.approval_token.as_ref(),
        );
        if !launch_decision.allowed {
            return denied_card_response(
                turn_id,
                req.silent_mode,
                "surface.launch_app",
                launch_target,
                launch_decision.reason,
            );
        }

        let launch_res = self
            .tools
            .launch_embedded_app(
                "org.gnome.Evince",
                target_doc.as_deref(),
                EmbeddedLayout::Left70,
            )
            .await;

        let mut items: Vec<CardItem> = hits
            .iter()
            .map(|h| CardItem {
                title: h.title.clone(),
                detail: h.snippet.clone(),
                severity: Some(CardSeverity::Info),
            })
            .collect();

        if items.is_empty() {
            items.push(CardItem {
                title: target_doc
                    .clone()
                    .unwrap_or_else(|| "Belge Görüntüleyici".to_string()),
                detail: match &launch_res {
                    Ok(msg) => msg.clone(),
                    Err(e) => e.clone(),
                },
                severity: Some(CardSeverity::Info),
            });
        }

        let spoken_msg = if hits.is_empty() {
            "Belgeyi yan tarafa açtım.".to_string()
        } else {
            format!(
                "Belgeyi yan tarafa açtım ve {} eşleşme buldum.",
                hits.len()
            )
        };

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Split,
            spoken_text: spoken(req.silent_mode, &spoken_msg),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::ActionList,
                title: "Belge Analizi".to_string(),
                subtitle: target_doc.clone(),
                body: None,
                status: Some(if launch_res.is_ok() { "ready" } else { "error" }.to_string()),
                items,
                actions: vec![CardAction {
                    id: "send_summary_email".to_string(),
                    label: "Özeti E-posta ile Gönder".to_string(),
                    tier: 2,
                    tool: Some("mail.send".to_string()),
                    target: Some("legal@company.com".to_string()),
                }],
            }],
            embedded_surface: Some(EmbeddedSurface {
                app_id: "org.gnome.Evince".to_string(),
                target: target_doc,
                layout: EmbeddedLayout::Left70,
            }),
        }
    }

    async fn handle_delete_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
        _norm: &str,
    ) -> AgentResponse {
        let target = extract_file_target(&req.utterance);
        let decision =
            self.policy
                .evaluate("files.delete", &target, req.approval_token.as_ref());

        if !decision.allowed {
            let is_secret = decision.reason == "secret_path_denied";
            let body = if is_secret {
                format!("Güvenlik politikası gereği gizli dosya yolu engellendi: {target}")
            } else {
                format!("'{target}' dosyasını silmek için açık onay gerekiyor.")
            };
            let text = if is_secret {
                "Bu dosya güvenlik politikası tarafından korunuyor, silinemez."
            } else {
                "Dosya silme işlemi için onayınız gerekiyor."
            };

            return AgentResponse {
                turn_id,
                surface_mode: SurfaceMode::Ambient,
                spoken_text: spoken(req.silent_mode, text),
                cards: vec![Card {
                    id: format!("card_{}", Uuid::new_v4()),
                    card_type: CardType::Approval,
                    title: "Dosya Silme Onayı".to_string(),
                    subtitle: Some(target.clone()),
                    body: Some(body),
                    status: Some(decision.reason),
                    items: vec![CardItem {
                        title: "Hedef Dosya".to_string(),
                        detail: target.clone(),
                        severity: Some(CardSeverity::High),
                    }],
                    actions: vec![CardAction {
                        id: "approve_delete".to_string(),
                        label: "Onayla ve Sil".to_string(),
                        tier: RiskTier::Tier2ExplicitAuth.as_u8(),
                        tool: Some("files.delete".to_string()),
                        target: Some(target),
                    }],
                }],
                embedded_surface: None,
            };
        }

        let (status, detail, text) = match self.tools.delete_file(&target).await {
            Ok(msg) => ("ok", msg, format!("{target} dosyası silindi.")),
            Err(err) => ("error", err, "Dosya silme işlemi başarısız oldu.".to_string()),
        };

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Ambient,
            spoken_text: spoken(req.silent_mode, &text),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::Summary,
                title: "Dosya Silindi".to_string(),
                subtitle: Some(target),
                body: Some(detail),
                status: Some(status.to_string()),
                items: Vec::new(),
                actions: Vec::new(),
            }],
            embedded_surface: None,
        }
    }

    async fn handle_email_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
    ) -> AgentResponse {
        let recipient = extract_email_recipient(&req.utterance);
        let subject = extract_quoted(&req.utterance).unwrap_or_else(|| "AIOS Notification".to_string());
        let decision =
            self.policy
                .evaluate("mail.send", &recipient, req.approval_token.as_ref());

        if !decision.allowed {
            return AgentResponse {
                turn_id,
                surface_mode: SurfaceMode::Ambient,
                spoken_text: spoken(
                    req.silent_mode,
                    "E-posta gönderimi için açık onayınız gerekiyor.",
                ),
                cards: vec![Card {
                    id: format!("card_{}", Uuid::new_v4()),
                    card_type: CardType::Approval,
                    title: "E-posta Gönderim Onayı".to_string(),
                    subtitle: Some(recipient.clone()),
                    body: Some(format!(
                        "Alıcı: {recipient} | Konu: {subject}. Gönderim için onay verin."
                    )),
                    status: Some(decision.reason),
                    items: vec![CardItem {
                        title: "Alıcı".to_string(),
                        detail: recipient.clone(),
                        severity: Some(CardSeverity::High),
                    }],
                    actions: vec![CardAction {
                        id: "approve_mail_send".to_string(),
                        label: "Onayla ve Gönder".to_string(),
                        tier: RiskTier::Tier2ExplicitAuth.as_u8(),
                        tool: Some("mail.send".to_string()),
                        target: Some(recipient),
                    }],
                }],
                embedded_surface: None,
            };
        }

        let (status, detail, text) = match self.tools.send_email(&recipient, &subject).await {
            Ok(msg) => ("ok", msg, format!("{recipient} adresine e-posta gönderildi.")),
            Err(err) => ("error", err, "E-posta gönderilemedi.".to_string()),
        };

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Ambient,
            spoken_text: spoken(req.silent_mode, &text),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::Summary,
                title: "E-posta Gönderildi".to_string(),
                subtitle: Some(recipient),
                body: Some(detail),
                status: Some(status.to_string()),
                items: Vec::new(),
                actions: Vec::new(),
            }],
            embedded_surface: None,
        }
    }

    async fn search_memory(&self, query: &str) -> Vec<MemorySearchHit> {
        let Some(ref sock) = self.memory_socket else {
            return Vec::new();
        };

        let params = match serde_json::to_value(MemorySearchQuery {
            query: query.to_string(),
            limit: 5,
        }) {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        };

        let rpc_req = JsonRpcRequest::new("memory.search", params);
        match uds_rpc_call(sock, &rpc_req).await {
            Ok(resp) => {
                if let Some(val) = resp.result {
                    if let Ok(hits) = serde_json::from_value::<Vec<MemorySearchHit>>(val.clone()) {
                        return hits;
                    }
                    if let Some(hits_val) = val.get("hits")
                        && let Ok(hits) =
                            serde_json::from_value::<Vec<MemorySearchHit>>(hits_val.clone())
                    {
                        return hits;
                    }
                }
                Vec::new()
            }
            Err(e) => {
                warn!("memory.search UDS call failed: {e}");
                Vec::new()
            }
        }
    }

    /// Issue an approval token for a requested action & target, refusing secret paths or tier downgrades.
    pub fn approve_action(&self, req: &AgentApproveRequest) -> Result<ApprovalToken, (i32, String)> {
        if PolicyEngine::is_secret_path(&req.target) {
            return Err((
                -32003,
                format!("Access to secret path denied: {}", req.target),
            ));
        }

        let classified = PolicyEngine::classify_action(&req.action);
        if let Some(requested_tier) = req.tier
            && requested_tier < classified.as_u8()
        {
            return Err((
                -32602,
                format!(
                    "Requested tier {requested_tier} cannot downgrade action tier {}",
                    classified.as_u8()
                ),
            ));
        }

        Ok(self
            .policy
            .issue_approval_token(&req.action, &req.target, classified))
    }

    /// Serve JSON-RPC 2.0 NDJSON requests (`agent.turn`, `agent.approve`) over a Unix Domain Socket.
    pub async fn serve_uds(self: Arc<Self>, socket_path: PathBuf) -> std::io::Result<JoinHandle<()>> {
        if let Some(parent) = socket_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        if socket_path.exists() {
            let _ = std::fs::remove_file(&socket_path);
        }

        let listener = UnixListener::bind(&socket_path)?;
        info!("os-agentd listening on {}", socket_path.display());

        let handle = tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        let daemon = Arc::clone(&self);
                        tokio::spawn(async move {
                            handle_connection(daemon, stream).await;
                        });
                    }
                    Err(e) => {
                        error!("os-agentd accept error: {e}");
                        break;
                    }
                }
            }
        });

        Ok(handle)
    }
}

async fn handle_connection(daemon: Arc<AgentDaemon>, stream: UnixStream) {
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);

    loop {
        match read_ndjson::<JsonRpcRequest, _>(&mut reader).await {
            Ok(Some(req)) => {
                let resp = dispatch_rpc(&daemon, req).await;
                let mut bytes = match serde_json::to_vec(&resp) {
                    Ok(b) => b,
                    Err(e) => {
                        error!("failed to serialize JsonRpcResponse: {e}");
                        break;
                    }
                };
                bytes.push(b'\n');
                use tokio::io::AsyncWriteExt;
                if let Err(e) = write_half.write_all(&bytes).await {
                    warn!("os-agentd write error: {e}");
                    break;
                }
                let _ = write_half.flush().await;
            }
            Ok(None) => break,
            Err(e) => {
                let err_resp =
                    JsonRpcResponse::err("", -32700, format!("Invalid NDJSON request: {e}"), None);
                let _ = send_err_on_split(&mut write_half, &err_resp).await;
                break;
            }
        }
    }
}

async fn send_err_on_split(
    write_half: &mut tokio::net::unix::OwnedWriteHalf,
    resp: &JsonRpcResponse,
) -> std::io::Result<()> {
    use tokio::io::AsyncWriteExt;
    if let Ok(mut bytes) = serde_json::to_vec(resp) {
        bytes.push(b'\n');
        write_half.write_all(&bytes).await?;
        write_half.flush().await?;
    }
    Ok(())
}

// Keep write_ndjson imported and exercised cleanly via helper for standalone stream responses.
#[allow(dead_code)]
async fn _write_frame(stream: &mut UnixStream, resp: &JsonRpcResponse) -> Result<(), String> {
    write_ndjson(stream, resp).await.map_err(|e| e.to_string())
}

async fn dispatch_rpc(daemon: &AgentDaemon, req: JsonRpcRequest) -> JsonRpcResponse {
    if req.jsonrpc != "2.0" {
        return JsonRpcResponse::err(
            req.id,
            -32600,
            format!("Invalid jsonrpc version: {}", req.jsonrpc),
            None,
        );
    }

    match req.method.as_str() {
        "agent.turn" => match serde_json::from_value::<AgentTurnRequest>(req.params) {
            Ok(turn_req) => {
                let out = daemon.handle_turn(turn_req).await;
                match serde_json::to_value(out) {
                    Ok(v) => JsonRpcResponse::ok(req.id, v),
                    Err(e) => JsonRpcResponse::err(req.id, -32603, e.to_string(), None),
                }
            }
            Err(e) => JsonRpcResponse::err(req.id, -32602, format!("Invalid params: {e}"), None),
        },
        "agent.approve" => match serde_json::from_value::<AgentApproveRequest>(req.params) {
            Ok(approve_req) => match daemon.approve_action(&approve_req) {
                Ok(token) => match serde_json::to_value(token) {
                    Ok(v) => JsonRpcResponse::ok(req.id, v),
                    Err(e) => JsonRpcResponse::err(req.id, -32603, e.to_string(), None),
                },
                Err((code, msg)) => JsonRpcResponse::err(req.id, code, msg, None),
            },
            Err(e) => JsonRpcResponse::err(req.id, -32602, format!("Invalid params: {e}"), None),
        },
        other => JsonRpcResponse::err(req.id, -32601, format!("Method not found: {other}"), None),
    }
}

fn denied_card_response(
    turn_id: String,
    silent_mode: bool,
    action: &str,
    target: &str,
    reason: String,
) -> AgentResponse {
    AgentResponse {
        turn_id,
        surface_mode: SurfaceMode::Ambient,
        spoken_text: spoken(silent_mode, "Bu işlem politika tarafından engellendi."),
        cards: vec![Card {
            id: format!("card_{}", Uuid::new_v4()),
            card_type: CardType::Approval,
            title: "Politika Onayı Gerekiyor".to_string(),
            subtitle: Some(target.to_string()),
            body: Some(format!("İşlem engellendi: {reason}")),
            status: Some(reason),
            items: Vec::new(),
            actions: vec![CardAction {
                id: "approve_action".to_string(),
                label: "Onayla".to_string(),
                tier: RiskTier::Tier2ExplicitAuth.as_u8(),
                tool: Some(action.to_string()),
                target: Some(target.to_string()),
            }],
        }],
        embedded_surface: None,
    }
}

fn spoken(silent_mode: bool, text: &str) -> String {
    if silent_mode {
        String::new()
    } else {
        text.to_string()
    }
}

pub(crate) fn sanitize_llm_response(
    policy: &PolicyEngine,
    turn_id: &str,
    silent_mode: bool,
    approval_token: Option<&ApprovalToken>,
    resp: &mut AgentResponse,
) -> Option<AgentResponse> {
    if resp.turn_id.trim().is_empty() {
        resp.turn_id = turn_id.to_string();
    }
    if silent_mode {
        resp.spoken_text.clear();
    }

    if let Some(ref surface) = resp.embedded_surface {
        let target = surface.target.as_deref().unwrap_or(&surface.app_id);
        let decision = policy.evaluate("surface.launch_app", target, approval_token);
        if !decision.allowed {
            return Some(denied_card_response(
                turn_id.to_string(),
                silent_mode,
                "surface.launch_app",
                target,
                decision.reason,
            ));
        }
    }

    for card in &mut resp.cards {
        for action in &mut card.actions {
            let tool_name = action.tool.as_deref().unwrap_or("system.sudo");
            let required_tier = PolicyEngine::classify_action(tool_name).as_u8();
            if action.tier < required_tier {
                action.tier = required_tier;
            }

            if let Some(ref target) = action.target
                && PolicyEngine::is_secret_path(target)
            {
                let decision = policy.evaluate(tool_name, target, approval_token);
                return Some(denied_card_response(
                    turn_id.to_string(),
                    silent_mode,
                    tool_name,
                    target,
                    decision.reason,
                ));
            }
        }
    }

    None
}

fn normalize_turkish_lower(input: &str) -> String {
    input.to_lowercase().replace('\u{307}', "")
}

fn contains_word(haystack: &str, word: &str) -> bool {
    haystack
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
        .any(|token| token == word)
}

fn is_delete_intent(norm: &str) -> bool {
    contains_word(norm, "sil")
        || contains_word(norm, "delete")
        || norm.contains("dosyayı sil")
        || norm.contains("dosyayi sil")
}

fn is_email_intent(norm: &str) -> bool {
    let has_mail = norm.contains("e-posta")
        || norm.contains("eposta")
        || norm.contains("email")
        || contains_word(norm, "mail");
    let has_send = norm.contains("gönder")
        || norm.contains("gonder")
        || contains_word(norm, "send")
        || norm.contains("yolla");
    has_mail && has_send
}

fn is_document_intent(norm: &str) -> bool {
    norm.contains("sözleşme")
        || norm.contains("sozlesme")
        || norm.contains("contract")
        || contains_word(norm, "pdf")
        || norm.contains("belge")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SurfaceIntent {
    Immersive,
    Ambient,
    CloseApp,
}

fn detect_surface_intent(norm: &str) -> Option<SurfaceIntent> {
    if norm.contains("uygulamayı kapat")
        || norm.contains("uygulamayi kapat")
        || norm.contains("close app")
    {
        return Some(SurfaceIntent::CloseApp);
    }
    if norm.contains("normal ekran") || contains_word(norm, "ambient") {
        return Some(SurfaceIntent::Ambient);
    }
    if norm.contains("tam ekran") || contains_word(norm, "immersive") {
        return Some(SurfaceIntent::Immersive);
    }
    None
}

fn is_volume_intent(norm: &str) -> bool {
    contains_word(norm, "ses")
        || norm.contains("sesi")
        || norm.contains("sesini")
        || contains_word(norm, "volume")
}

fn is_brightness_intent(norm: &str) -> bool {
    norm.contains("parlak") || norm.contains("brightness")
}

fn is_wifi_intent(norm: &str) -> bool {
    norm.contains("wifi") || norm.contains("wi-fi")
}

fn is_bluetooth_intent(norm: &str) -> bool {
    norm.contains("bluetooth") || norm.contains("kulakl")
}

fn is_battery_intent(norm: &str) -> bool {
    contains_word(norm, "pil")
        || norm.contains("pili")
        || norm.contains("batarya")
        || norm.contains("battery")
        || norm.contains("şarj")
        || norm.contains("sarj")
}

fn parse_percentage(norm: &str, default: u8) -> u8 {
    if contains_word(norm, "mute") || norm.contains("sessiz") {
        return 0;
    }
    if contains_word(norm, "max") || contains_word(norm, "full") {
        return 100;
    }

    let mut current = String::new();
    for ch in norm.chars() {
        if ch.is_ascii_digit() {
            current.push(ch);
        } else if !current.is_empty() {
            if let Ok(val) = current.parse::<u16>() {
                return val.min(100) as u8;
            }
            current.clear();
        }
    }
    if !current.is_empty()
        && let Ok(val) = current.parse::<u16>()
    {
        return val.min(100) as u8;
    }

    if norm.contains("kıs") || norm.contains("azalt") || norm.contains("down") {
        return 25;
    }
    if norm.contains("artır") || norm.contains("yükselt") || norm.contains("up") {
        return 75;
    }

    default
}

fn extract_quoted(input: &str) -> Option<String> {
    for quote in ['"', '\''] {
        if let Some(start) = input.find(quote) {
            let rest = &input[start + 1..];
            if let Some(end) = rest.find(quote) {
                let slice = rest[..end].trim();
                if !slice.is_empty() {
                    return Some(slice.to_string());
                }
            }
        }
    }
    None
}

fn extract_file_target(utterance: &str) -> String {
    if let Some(q) = extract_quoted(utterance) {
        return q;
    }
    if utterance.contains("Login Data") {
        if let Some(idx) = utterance.find('/') {
            let slice = &utterance[idx..];
            if let Some(end_idx) = slice.find("Login Data") {
                return slice[..end_idx + "Login Data".len()].to_string();
            }
        }
        return "Login Data".to_string();
    }

    for token in utterance.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| matches!(c, ',' | ';' | ':' | '!' | '?'));
        if cleaned.starts_with('/')
            || cleaned.starts_with("~/")
            || cleaned.starts_with("./")
            || cleaned.starts_with("../")
            || cleaned.contains('/')
            || (cleaned.contains('.') && cleaned.len() > 1)
        {
            return cleaned.trim_end_matches('.').to_string();
        }
    }

    "unknown_file".to_string()
}

fn extract_document_path(utterance: &str) -> Option<String> {
    if let Some(q) = extract_quoted(utterance) {
        return Some(q);
    }
    for token in utterance.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| matches!(c, ',' | ';' | ':' | '!' | '?'));
        if cleaned.starts_with('/')
            || cleaned.starts_with("~/")
            || cleaned.to_lowercase().ends_with(".pdf")
        {
            return Some(cleaned.to_string());
        }
    }
    None
}

fn extract_email_recipient(utterance: &str) -> String {
    for token in utterance.split_whitespace() {
        let cleaned =
            token.trim_matches(|c: char| matches!(c, '<' | '>' | ',' | ';' | ':' | '!' | '?'));
        if cleaned.contains('@') && cleaned.len() > 3 {
            return cleaned.trim_end_matches('.').to_string();
        }
    }

    let norm = normalize_turkish_lower(utterance);
    if norm.contains("hukuk") || norm.contains("legal") {
        "legal@company.com".to_string()
    } else {
        "unknown@recipient".to_string()
    }
}

fn extract_bluetooth_device(utterance: &str) -> String {
    if let Some(q) = extract_quoted(utterance) {
        return q;
    }
    const STOP_WORDS: &[&str] = &[
        "bluetooth",
        "connect",
        "to",
        "baglan",
        "bağlan",
        "bağla",
        "kulaklık",
        "kulaklığa",
        "kulakligi",
        "kulaklığı",
        "cihazına",
        "cihazina",
        "ile",
        "open",
        "aç",
    ];
    let kept: Vec<&str> = utterance
        .split_whitespace()
        .filter(|tok| {
            let lower = normalize_turkish_lower(tok);
            !STOP_WORDS.contains(&lower.as_str())
        })
        .collect();

    if kept.is_empty() {
        "Bluetooth Headset".to_string()
    } else {
        kept.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;

    fn test_daemon(
        memory_socket: Option<PathBuf>,
        audit_path: Option<PathBuf>,
    ) -> (Arc<AgentDaemon>, Arc<PolicyEngine>, Arc<MockOsToolBridge>) {
        let policy = Arc::new(PolicyEngine::new("test-agent-secret", audit_path));
        let tools = Arc::new(MockOsToolBridge::new());
        let daemon = Arc::new(AgentDaemon::new(
            Arc::clone(&policy),
            tools.clone(),
            memory_socket,
        ));
        (daemon, policy, tools)
    }

    #[tokio::test]
    async fn tier0_and_tier1_turkish_and_english_routing() {
        let (daemon, policy, tools) = test_daemon(None, None);

        // Volume (Turkish)
        let r_vol = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "sesi %40 yap".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(r_vol.surface_mode, SurfaceMode::Ambient);
        assert_eq!(r_vol.cards[0].card_type, CardType::SystemControl);
        assert!(!r_vol.spoken_text.is_empty());
        assert_eq!(tools.snapshot().volume, 40);

        // Brightness (English)
        let r_bri = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "set brightness to 75%".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(r_bri.cards[0].card_type, CardType::SystemControl);
        assert_eq!(tools.snapshot().brightness, 75);

        // Wi-Fi off (Turkish)
        let r_wifi = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "wifi kapat".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(r_wifi.cards[0].card_type, CardType::SystemControl);
        assert!(!tools.snapshot().wifi_enabled);

        // Bluetooth connect
        let r_bt = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "bluetooth Sony WH-1000XM5 bağlan".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(r_bt.cards[0].card_type, CardType::SystemControl);
        assert_eq!(
            tools.snapshot().connected_bluetooth.as_deref(),
            Some("Sony WH-1000XM5")
        );

        // Battery
        let r_bat = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "pil durumu nedir?".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(r_bat.cards[0].card_type, CardType::SystemControl);
        assert!(
            r_bat.cards[0]
                .subtitle
                .as_deref()
                .unwrap_or("")
                .contains("84")
        );

        assert_eq!(policy.audit_entries().len(), 5);
    }

    #[tokio::test]
    async fn silent_mode_suppresses_spoken_text() {
        let (daemon, _, _) = test_daemon(None, None);
        let resp = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "volume 60%".to_string(),
                silent_mode: true,
                approval_token: None,
            })
            .await;
        assert_eq!(resp.spoken_text, "");
        assert_eq!(resp.cards[0].card_type, CardType::SystemControl);
    }

    #[tokio::test]
    async fn document_turn_queries_memoryd_and_launches_split_evince() {
        let dir = tempdir().unwrap();
        let mem_sock = dir.path().join("memoryd.sock");
        let listener = UnixListener::bind(&mem_sock).unwrap();

        let mem_server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (read_half, mut write_half) = stream.into_split();
            let mut reader = BufReader::new(read_half);
            let req: JsonRpcRequest = read_ndjson(&mut reader).await.unwrap().unwrap();
            assert_eq!(req.method, "memory.search");

            let hits = vec![MemorySearchHit {
                id: "doc_1".to_string(),
                path: "/home/user/Documents/contract.pdf".to_string(),
                title: "Madde 7.2 - Fesih Cezası".to_string(),
                snippet: "Tek taraflı fesih halinde %20 ceza uygulanır.".to_string(),
                score: 0.94,
            }];
            let resp = JsonRpcResponse::ok(req.id, serde_json::to_value(hits).unwrap());
            let mut bytes = serde_json::to_vec(&resp).unwrap();
            bytes.push(b'\n');
            use tokio::io::AsyncWriteExt;
            write_half.write_all(&bytes).await.unwrap();
        });

        let (daemon, _, tools) = test_daemon(Some(mem_sock), None);
        let resp = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "sözleşmeyi aç ve riskli maddeleri göster".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;

        mem_server.await.unwrap();

        assert_eq!(resp.surface_mode, SurfaceMode::Split);
        assert_eq!(resp.cards[0].card_type, CardType::ActionList);
        assert_eq!(resp.cards[0].items.len(), 1);
        assert_eq!(resp.cards[0].items[0].title, "Madde 7.2 - Fesih Cezası");

        let surface = resp.embedded_surface.expect("embedded surface");
        assert_eq!(surface.app_id, "org.gnome.Evince");
        assert_eq!(surface.layout, EmbeddedLayout::Left70);
        assert_eq!(
            surface.target.as_deref(),
            Some("/home/user/Documents/contract.pdf")
        );

        let snap = tools.snapshot();
        assert_eq!(snap.launched_apps.len(), 1);
        assert_eq!(snap.launched_apps[0].0, "org.gnome.Evince");
        assert_eq!(snap.launched_apps[0].2, EmbeddedLayout::Left70);
    }

    #[tokio::test]
    async fn tier2_delete_and_mail_hard_block_without_token_and_succeed_with_valid_token() {
        let dir = tempdir().unwrap();
        let audit_path = dir.path().join("audit.jsonl");
        let (daemon, policy, tools) = test_daemon(None, Some(audit_path.clone()));

        // 1. Delete without token -> hard-blocked with Approval card
        let blocked = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "/tmp/old_report.txt dosyasını sil".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(blocked.cards[0].card_type, CardType::Approval);
        assert_eq!(blocked.cards[0].actions[0].tier, 2);
        assert_eq!(
            blocked.cards[0].actions[0].tool.as_deref(),
            Some("files.delete")
        );
        assert!(tools.snapshot().deleted_files.is_empty());

        // 2. Delete with valid token -> executed and confirmed
        let del_token = policy.issue_approval_token(
            "files.delete",
            "/tmp/old_report.txt",
            RiskTier::Tier2ExplicitAuth,
        );
        let allowed = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "/tmp/old_report.txt dosyasını sil".to_string(),
                silent_mode: false,
                approval_token: Some(del_token),
            })
            .await;
        assert_eq!(allowed.cards[0].card_type, CardType::Summary);
        assert_eq!(
            tools.snapshot().deleted_files,
            vec!["/tmp/old_report.txt".to_string()]
        );

        // 3. Mail without token -> hard-blocked
        let mail_blocked = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "legal@company.com adresine e-posta gönder".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(mail_blocked.cards[0].card_type, CardType::Approval);
        assert_eq!(mail_blocked.cards[0].actions[0].tier, 2);
        assert!(tools.snapshot().sent_emails.is_empty());

        // 4. Mail with valid token -> executed
        let mail_token = policy.issue_approval_token(
            "mail.send",
            "legal@company.com",
            RiskTier::Tier2ExplicitAuth,
        );
        let mail_allowed = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "legal@company.com adresine e-posta gönder".to_string(),
                silent_mode: false,
                approval_token: Some(mail_token),
            })
            .await;
        assert_eq!(mail_allowed.cards[0].card_type, CardType::Summary);
        assert_eq!(tools.snapshot().sent_emails.len(), 1);
        assert_eq!(tools.snapshot().sent_emails[0].0, "legal@company.com");

        // Verify audit file emitted all 4 evaluations
        let audit_raw = std::fs::read_to_string(&audit_path).unwrap();
        assert_eq!(audit_raw.lines().count(), 4);
    }

    #[tokio::test]
    async fn secret_paths_always_denied_even_with_valid_token() {
        let (daemon, policy, tools) = test_daemon(None, None);
        let secret_token = policy.issue_approval_token(
            "files.delete",
            "/home/user/.ssh/id_rsa",
            RiskTier::Tier2ExplicitAuth,
        );

        let resp = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "delete /home/user/.ssh/id_rsa".to_string(),
                silent_mode: false,
                approval_token: Some(secret_token),
            })
            .await;

        assert_eq!(resp.cards[0].card_type, CardType::Approval);
        assert_eq!(
            resp.cards[0].status.as_deref(),
            Some("secret_path_denied")
        );
        assert!(tools.snapshot().deleted_files.is_empty());

        let entries = policy.audit_entries();
        assert_eq!(entries.len(), 1);
        assert!(!entries[0].allowed);
        assert_eq!(entries[0].reason, "secret_path_denied");
    }

    #[tokio::test]
    async fn uds_server_handles_agent_turn_and_agent_approve() {
        let dir = tempdir().unwrap();
        let sock = dir.path().join("agent.sock");
        let (daemon, _, tools) = test_daemon(None, None);
        let handle = Arc::clone(&daemon).serve_uds(sock.clone()).await.unwrap();

        // 1. Call agent.turn to delete file (blocked)
        let req1 = JsonRpcRequest::new(
            "agent.turn",
            serde_json::to_value(AgentTurnRequest {
                utterance: "delete /tmp/cache.bin".to_string(),
                silent_mode: true,
                approval_token: None,
            })
            .unwrap(),
        );
        let resp1 = uds_rpc_call(&sock, &req1).await.unwrap();
        let agent_resp1: AgentResponse = serde_json::from_value(resp1.result.unwrap()).unwrap();
        assert_eq!(agent_resp1.spoken_text, "");
        assert_eq!(agent_resp1.cards[0].card_type, CardType::Approval);

        // 2. Secret path approval via agent.approve is rejected
        let secret_approve = JsonRpcRequest::new(
            "agent.approve",
            json!({"action": "files.delete", "target": "/etc/shadow"}),
        );
        let secret_resp = uds_rpc_call(&sock, &secret_approve).await.unwrap();
        assert!(secret_resp.error.is_some());

        // 3. Call agent.approve for /tmp/cache.bin -> get ApprovalToken
        let req_approve = JsonRpcRequest::new(
            "agent.approve",
            json!({"action": "files.delete", "target": "/tmp/cache.bin"}),
        );
        let resp_approve = uds_rpc_call(&sock, &req_approve).await.unwrap();
        let token: ApprovalToken = serde_json::from_value(resp_approve.result.unwrap()).unwrap();

        // 4. Call agent.turn with token -> succeeds
        let req2 = JsonRpcRequest::new(
            "agent.turn",
            serde_json::to_value(AgentTurnRequest {
                utterance: "delete /tmp/cache.bin".to_string(),
                silent_mode: false,
                approval_token: Some(token),
            })
            .unwrap(),
        );
        let resp2 = uds_rpc_call(&sock, &req2).await.unwrap();
        let agent_resp2: AgentResponse = serde_json::from_value(resp2.result.unwrap()).unwrap();
        assert_eq!(agent_resp2.cards[0].card_type, CardType::Summary);
        assert_eq!(tools.snapshot().deleted_files, vec!["/tmp/cache.bin"]);

        handle.abort();
    }

    #[tokio::test]
    async fn tier0_surface_mode_and_close_transitions() {
        let (daemon, _, _) = test_daemon(None, None);

        let immersive = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "tam ekran".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(immersive.surface_mode, SurfaceMode::Immersive);
        assert_eq!(immersive.cards[0].card_type, CardType::EmbeddedSurface);
        assert!(!immersive.spoken_text.is_empty());

        let ambient = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "normal ekrana dön".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(ambient.surface_mode, SurfaceMode::Ambient);
        assert_eq!(ambient.cards[0].card_type, CardType::Summary);
        assert!(!ambient.spoken_text.is_empty());

        let immersive_en = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "switch to immersive".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(immersive_en.surface_mode, SurfaceMode::Immersive);
        assert_eq!(immersive_en.cards[0].card_type, CardType::EmbeddedSurface);

        let close_tr = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "uygulamayı kapat".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(close_tr.surface_mode, SurfaceMode::Ambient);
        assert_eq!(close_tr.cards[0].card_type, CardType::Summary);

        let close_en = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "close app".to_string(),
                silent_mode: true,
                approval_token: None,
            })
            .await;
        assert_eq!(close_en.surface_mode, SurfaceMode::Ambient);
        assert_eq!(close_en.cards[0].card_type, CardType::Summary);
        assert_eq!(close_en.spoken_text, "");
    }
}
