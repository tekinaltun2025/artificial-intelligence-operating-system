//! Core OS Agent daemon library: deterministic intent routing, policy enforcement,
//! system tool bridge, and JSON-RPC 2.0 UDS server.

pub mod advanced;
pub mod catalog;
pub mod dbus_bridge;
pub mod hardware;
pub mod kernel;
pub mod llm;
pub mod mcp;
pub mod surface;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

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
    async fn is_wifi_enabled(&self) -> bool {
        true
    }
    async fn is_bluetooth_connected(&self) -> bool {
        false
    }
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

    async fn is_wifi_enabled(&self) -> bool {
        let guard = self.state.lock().expect("mock bridge mutex poisoned");
        guard.wifi_enabled
    }

    async fn is_bluetooth_connected(&self) -> bool {
        let guard = self.state.lock().expect("mock bridge mutex poisoned");
        guard.connected_bluetooth.is_some()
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

    async fn is_wifi_enabled(&self) -> bool {
        if let Ok(mut entries) = tokio::fs::read_dir("/sys/class/net").await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let name = entry.file_name();
                if name.to_string_lossy().starts_with("wl") {
                    let operstate = entry.path().join("operstate");
                    if let Ok(state) = tokio::fs::read_to_string(operstate).await
                        && state.trim().eq_ignore_ascii_case("up")
                    {
                        return true;
                    }
                }
            }
        }
        false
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

const DEFAULT_CONFIG_PATH: &str = "/tmp/aios-config.json";
const DEFAULT_LOCAL_LLM_URL: &str = "http://127.0.0.1:8080";
const DEFAULT_MODEL_DIR: &str = "/var/lib/aios/models";

/// Persisted runtime configuration for `os-agentd` (`agent.get_config` / `agent.set_config`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RuntimeConfig {
    pub air_gapped_mode: bool,
    pub local_llm_url: String,
    #[serde(default)]
    pub cloud_llm_url: Option<String>,
    pub wake_word_enabled: bool,
    #[serde(default = "default_local_llm_model")]
    pub local_llm_model: String,
    #[serde(default)]
    pub cloud_api_key: Option<String>,
    #[serde(default = "default_language")]
    pub language: String,
}

fn default_language() -> String {
    std::env::var("AIOS_LANGUAGE")
        .ok()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| matches!(s.as_str(), "tr" | "en"))
        .unwrap_or_else(|| "tr".to_string())
}

fn default_local_llm_model() -> String {
    std::env::var("AIOS_LOCAL_LLM_MODEL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "local-q4".to_string())
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            air_gapped_mode: false,
            local_llm_url: DEFAULT_LOCAL_LLM_URL.to_string(),
            cloud_llm_url: None,
            wake_word_enabled: true,
            local_llm_model: default_local_llm_model(),
            cloud_api_key: None,
            language: default_language(),
        }
    }
}

impl RuntimeConfig {
    /// Returns the configuration file path from `AIOS_CONFIG_PATH` or `/tmp/aios-config.json`.
    pub fn config_path_from_env() -> PathBuf {
        std::env::var("AIOS_CONFIG_PATH")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG_PATH))
    }

    /// Builds default configuration honoring `AIOS_AIR_GAPPED`, `AIOS_LOCAL_LLM_URL`, and `AIOS_CLOUD_LLM_URL`.
    pub fn from_env_defaults() -> Self {
        let air_gapped_mode = std::env::var("AIOS_AIR_GAPPED")
            .ok()
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
            .unwrap_or(false);
        let local_llm_url = std::env::var("AIOS_LOCAL_LLM_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_LOCAL_LLM_URL.to_string());
        let cloud_llm_url = std::env::var("AIOS_CLOUD_LLM_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let cloud_api_key = std::env::var("AIOS_CLOUD_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Self {
            air_gapped_mode,
            local_llm_url,
            cloud_llm_url,
            wake_word_enabled: true,
            local_llm_model: default_local_llm_model(),
            cloud_api_key,
            language: default_language(),
        }
    }

    /// Loads [`RuntimeConfig`] from `path`, falling back to [`Self::from_env_defaults`] if missing or invalid.
    pub fn load_from_path(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str::<RuntimeConfig>(&raw).unwrap_or_else(|err| {
                warn!(path = %path.display(), error = %err, "invalid RuntimeConfig JSON, using defaults");
                Self::from_env_defaults()
            }),
            Err(_) => Self::from_env_defaults(),
        }
    }

    /// Saves [`RuntimeConfig`] as formatted JSON to `path`, creating parent directories as needed.
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create config parent dir: {e}"))?;
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| format!("failed to serialize RuntimeConfig: {e}"))?;
        std::fs::write(path, body).map_err(|e| format!("failed to write config file: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }
}

/// System and agent telemetry returned by `agent.get_telemetry`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AgentTelemetry {
    pub battery_percent: u8,
    pub battery_state: String,
    pub wifi_enabled: bool,
    pub bluetooth_connected: bool,
    pub power_profile: String,
    pub llm_ready: bool,
    pub voice_models_ready: bool,
    pub mcp_tools: Vec<mcp::McpToolDef>,
    #[serde(default)]
    pub tpm2_present: bool,
    #[serde(default)]
    pub biometric_available: bool,
    #[serde(default)]
    pub active_jobs: usize,
}

/// Core OS Agent daemon combining `PolicyEngine`, `OsToolBridge`, optional `memoryd` UDS IPC,
/// runtime configuration, built-in MCP tools, and an optional [`llm::HybridLlmRouter`]
/// for open-ended reasoning.
pub struct AgentDaemon {
    policy: Arc<PolicyEngine>,
    tools: Arc<dyn OsToolBridge>,
    memory_socket: Option<PathBuf>,
    llm_router: RwLock<Option<Arc<llm::HybridLlmRouter>>>,
    surface_controller: Option<surface::NiriSurfaceController>,
    config: RwLock<RuntimeConfig>,
    config_path: PathBuf,
    mcp: mcp::McpRegistry,
    jobs: Arc<advanced::JobTracker>,
    scheduler: Arc<kernel::AgentScheduler>,
    contexts: kernel::ContextStore,
    blackboard: Arc<kernel::Blackboard>,
    mcp_servers: Arc<kernel::McpServerStore>,
    triggers: Arc<kernel::AmbientTriggers>,
}

impl AgentDaemon {
    pub fn new(
        policy: Arc<PolicyEngine>,
        tools: Arc<dyn OsToolBridge>,
        memory_socket: Option<PathBuf>,
    ) -> Self {
        let config_path = RuntimeConfig::config_path_from_env();
        let config = RuntimeConfig::load_from_path(&config_path);
        Self {
            policy,
            tools,
            memory_socket,
            llm_router: RwLock::new(None),
            surface_controller: None,
            config: RwLock::new(config),
            config_path,
            mcp: mcp::McpRegistry::new(),
            jobs: Arc::new(advanced::JobTracker::new()),
            scheduler: Arc::new(kernel::AgentScheduler::new(2)),
            contexts: kernel::ContextStore::from_env(),
            blackboard: Arc::new(kernel::Blackboard::from_env()),
            mcp_servers: Arc::new(kernel::McpServerStore::from_env()),
            triggers: Arc::new(kernel::AmbientTriggers::from_env()),
        }
    }

    /// Overrides the JSON persistence path used for [`RuntimeConfig`].
    pub fn with_config_path(mut self, path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let loaded = RuntimeConfig::load_from_path(&path);
        self.config = RwLock::new(loaded);
        self.config_path = path;
        self
    }

    /// Overrides the built-in [`mcp::McpRegistry`] (useful for testing isolated notes directories).
    pub fn with_mcp_registry(mut self, mcp: mcp::McpRegistry) -> Self {
        self.mcp = mcp;
        self
    }

    /// Attach a [`llm::HybridLlmRouter`] for general/unmatched open-ended turns.
    pub fn with_llm_router(self, router: Arc<llm::HybridLlmRouter>) -> Self {
        let cfg_air_gapped = self.get_config().air_gapped_mode;
        if self.config_path.exists() || cfg_air_gapped {
            router.set_air_gapped(cfg_air_gapped);
        } else if router.is_air_gapped() {
            let mut cfg = self.config.write().expect("config RwLock poisoned");
            cfg.air_gapped_mode = true;
        }
        *self.llm_router.write().expect("llm_router RwLock poisoned") = Some(router);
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

    /// Returns a snapshot of the current [`RuntimeConfig`].
    pub fn get_config(&self) -> RuntimeConfig {
        self.config.read().expect("config RwLock poisoned").clone()
    }

    /// Updates and persists [`RuntimeConfig`], cleanly syncing `air_gapped_mode` and hot-reloading
    /// the [`llm::HybridLlmRouter`] when local or cloud LLM endpoints change.
    pub fn set_config(&self, next: RuntimeConfig) -> Result<RuntimeConfig, String> {
        let prev = self.get_config();
        next.save_to_path(&self.config_path)?;
        let endpoints_changed = prev.local_llm_url != next.local_llm_url
            || prev.cloud_llm_url != next.cloud_llm_url
            || prev.local_llm_model != next.local_llm_model
            || prev.cloud_api_key != next.cloud_api_key;

        {
            let mut router_guard = self.llm_router.write().expect("llm_router RwLock poisoned");
            if let Some(ref existing) = *router_guard {
                existing.set_air_gapped(next.air_gapped_mode);
            }
            if endpoints_changed || router_guard.is_none() {
                let mut router_cfg = llm::HybridRouterConfig::from_env();
                router_cfg.air_gapped_mode = next.air_gapped_mode;
                if !next.local_llm_model.trim().is_empty() {
                    router_cfg.local_model = next.local_llm_model.trim().to_string();
                }
                if let Some(ref key) = next.cloud_api_key
                    && !key.trim().is_empty()
                {
                    router_cfg.cloud_api_key = Some(key.trim().to_string());
                }
                router_cfg.local_endpoint = if next.local_llm_url.trim().is_empty() {
                    None
                } else {
                    Some(next.local_llm_url.trim().to_string())
                };
                router_cfg.cloud_endpoint = next
                    .cloud_llm_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string);
                if let Some(rebuilt) = llm::HybridLlmRouter::from_config(&router_cfg) {
                    *router_guard = Some(Arc::new(rebuilt));
                }
            }
        }

        let mut guard = self.config.write().expect("config RwLock poisoned");
        *guard = next.clone();
        Ok(next)
    }

    /// Parses full or partial JSON config params, persists [`RuntimeConfig`], and syncs runtime state.
    pub fn update_config_from_json(
        &self,
        params: serde_json::Value,
    ) -> Result<RuntimeConfig, (i32, String)> {
        let next = if let Ok(full) = serde_json::from_value::<RuntimeConfig>(params.clone()) {
            full
        } else if let Some(obj) = params.as_object() {
            let mut merged = self.get_config();
            let mut recognized = false;

            if let Some(v) = obj.get("air_gapped_mode") {
                let b = v.as_bool().ok_or_else(|| {
                    (-32602, "Invalid `air_gapped_mode` boolean".to_string())
                })?;
                merged.air_gapped_mode = b;
                recognized = true;
            }
            if let Some(v) = obj.get("local_llm_url") {
                let s = v
                    .as_str()
                    .ok_or_else(|| (-32602, "Invalid `local_llm_url` string".to_string()))?;
                merged.local_llm_url = s.trim().to_string();
                recognized = true;
            }
            if let Some(v) = obj.get("cloud_llm_url") {
                if v.is_null() {
                    merged.cloud_llm_url = None;
                } else {
                    let s = v.as_str().ok_or_else(|| {
                        (-32602, "Invalid `cloud_llm_url` string or null".to_string())
                    })?;
                    let trimmed = s.trim();
                    merged.cloud_llm_url = if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    };
                }
                recognized = true;
            }
            if let Some(v) = obj.get("wake_word_enabled") {
                let b = v.as_bool().ok_or_else(|| {
                    (-32602, "Invalid `wake_word_enabled` boolean".to_string())
                })?;
                merged.wake_word_enabled = b;
                recognized = true;
            }
            if let Some(v) = obj.get("local_llm_model") {
                let s = v
                    .as_str()
                    .ok_or_else(|| (-32602, "Invalid `local_llm_model` string".to_string()))?;
                merged.local_llm_model = s.trim().to_string();
                recognized = true;
            }
            if let Some(v) = obj.get("cloud_api_key") {
                if v.is_null() {
                    merged.cloud_api_key = None;
                } else {
                    let s = v.as_str().ok_or_else(|| {
                        (-32602, "Invalid `cloud_api_key` string or null".to_string())
                    })?;
                    let trimmed = s.trim();
                    merged.cloud_api_key = if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    };
                }
                recognized = true;
            }
            if let Some(v) = obj.get("language") {
                let s = v
                    .as_str()
                    .ok_or_else(|| (-32602, "Invalid `language` string".to_string()))?
                    .trim()
                    .to_ascii_lowercase();
                if !matches!(s.as_str(), "tr" | "en") {
                    return Err((
                        -32602,
                        "Unsupported language (expected 'tr' or 'en')".to_string(),
                    ));
                }
                merged.language = s;
                recognized = true;
            }

            if !recognized {
                return Err((
                    -32602,
                    "Invalid params: expected RuntimeConfig fields".to_string(),
                ));
            }
            merged
        } else {
            return Err((
                -32602,
                "Invalid params: expected JSON object for RuntimeConfig".to_string(),
            ));
        };

        self.set_config(next).map_err(|e| (-32000, e))
    }

    /// Queries battery, connectivity, readiness, and MCP tool inventory for `agent.get_telemetry`.
    pub async fn get_telemetry(&self) -> AgentTelemetry {
        let (battery_percent, battery_state) = match self.tools.get_battery().await {
            Ok((pct, state)) => (pct.min(100), state),
            Err(_) => (100, "Unknown".to_string()),
        };
        let wifi_enabled = self.tools.is_wifi_enabled().await;
        let bluetooth_connected = self.tools.is_bluetooth_connected().await;
        let power_profile = detect_power_profile(battery_percent, &battery_state);
        let llm_ready = self
            .llm_router
            .read()
            .expect("llm_router RwLock poisoned")
            .as_ref()
            .is_some_and(|r| r.is_ready());
        let voice_models_ready = check_voice_models_ready();
        let mcp_tools = self.mcp.list_tools().to_vec();
        let (tpm2_present, biometric_available) = advanced::probe_hardware_security();
        let active_jobs = self.jobs.active_count();
        self.triggers.evaluate_live(battery_percent, &battery_state);

        AgentTelemetry {
            battery_percent,
            battery_state,
            wifi_enabled,
            bluetooth_connected,
            power_profile,
            llm_ready,
            voice_models_ready,
            mcp_tools,
            tpm2_present,
            biometric_available,
            active_jobs,
        }
    }

    /// Process a single user turn with fast deterministic Tier 0/1 routing
    /// and strict Tier 2 policy enforcement.
    pub async fn handle_turn(&self, req: AgentTurnRequest) -> AgentResponse {
        let turn_id = format!("turn_{}", Uuid::new_v4());
        let norm = normalize_turkish_lower(&req.utterance);

        if is_delete_intent(&norm) {
            return self.handle_delete_turn(turn_id, &req, &norm).await;
        }
        if is_note_intent(&norm) {
            return self.handle_note_turn(turn_id, &req).await;
        }
        if is_email_intent(&norm) {
            return self.handle_email_turn(turn_id, &req).await;
        }
        if is_list_apps_intent(&norm) {
            return self.handle_list_apps_turn(turn_id, &req).await;
        }
        if is_install_app_intent(&norm) {
            return self.handle_install_app_turn(turn_id, &req).await;
        }
        if is_screen_capture_intent(&norm) {
            return self.handle_screen_capture_turn(turn_id, &req).await;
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

        let active_router = self
            .llm_router
            .read()
            .expect("llm_router RwLock poisoned")
            .clone();
        if let Some(ref router) = active_router {
            let _sched_permit = self
                .scheduler
                .acquire(kernel::AgentPriority::Interactive)
                .await;
            let low_battery = if router.low_battery_local_only() {
                matches!(self.tools.get_battery().await, Ok((pct, _)) if pct < 20)
            } else {
                false
            };

            let ui_lang = self.get_config().language;
            let context_str = if low_battery {
                format!("power_state.low_battery=true; preferred_language={ui_lang}")
            } else {
                format!("preferred_language={ui_lang}")
            };
            let context = Some(context_str.as_str());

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
                    let est_tokens = ((req.utterance.len() + resp.spoken_text.len()) / 4).max(16) as u64;
                    self.scheduler.record_tokens("os-agentd", est_tokens);
                    info!(?tier, est_tokens, "os-agentd handled open-ended turn via hybrid LLM router");

                    // Intent Manifest & Prompt-Injection Semantic Firewall
                    for card in &resp.cards {
                        for action in &card.actions {
                            if let Some(ref tool_name) = action.tool {
                                let target = action.target.as_deref().unwrap_or("");
                                let fw = self.policy.check_intent_firewall(
                                    &req.utterance,
                                    tool_name,
                                    target,
                                );
                                if !fw.allowed && fw.reason == "prompt_injection_intent_drift" {
                                    return denied_card_response(
                                        turn_id,
                                        req.silent_mode,
                                        tool_name,
                                        target,
                                        fw.reason,
                                    );
                                }
                            }
                        }
                    }

                    if let Some(denied) = sanitize_llm_response(
                        &self.policy,
                        &turn_id,
                        req.silent_mode,
                        req.approval_token.as_ref(),
                        &mut resp,
                    ) {
                        return denied;
                    }
                    self.record_episodic_memory(&req.utterance, &resp.spoken_text)
                        .await;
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

        if Path::new(&target).exists() {
            let snap_policy = Arc::clone(&self.policy);
            let snap_target = target.clone();
            let _ = tokio::task::spawn_blocking(move || {
                advanced::create_snapshot_blocking(&snap_policy, "pre-delete", &snap_target)
            })
            .await;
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

    async fn handle_note_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
    ) -> AgentResponse {
        let note_text = extract_note_text(&req.utterance);
        let res = self.mcp.quick_capture_note(&note_text).await;

        if !res.ok && res.status == "secret_path_denied" {
            let path = res
                .data
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("quick-notes.md");
            return denied_card_response(
                turn_id,
                req.silent_mode,
                "notes.quick_capture",
                path,
                res.status,
            );
        }

        let spoken_msg = if res.ok {
            "Notunuz hızlı notlara kaydedildi.".to_string()
        } else {
            res.summary.clone()
        };
        let subtitle = res
            .data
            .get("path")
            .and_then(|v| v.as_str())
            .map(str::to_string);

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Ambient,
            spoken_text: spoken(req.silent_mode, &spoken_msg),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::Summary,
                title: if res.ok {
                    "Hızlı Not Kaydedildi".to_string()
                } else {
                    "Not Kaydedilemedi".to_string()
                },
                subtitle,
                body: Some(res.summary),
                status: Some(res.status),
                items: Vec::new(),
                actions: Vec::new(),
            }],
            embedded_surface: None,
        }
    }

    async fn handle_list_apps_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
    ) -> AgentResponse {
        let _ = self.policy.evaluate(
            "files.read_meta",
            "flatpak.list_apps",
            req.approval_token.as_ref(),
        );
        let res = self.mcp.list_flatpak_apps().await;

        let items: Vec<CardItem> = res
            .data
            .get("apps")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .map(|app| CardItem {
                        title: app
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("Uygulama")
                            .to_string(),
                        detail: app
                            .get("id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        severity: Some(CardSeverity::Info),
                    })
                    .collect()
            })
            .unwrap_or_default();

        let spoken_msg = if items.is_empty() {
            res.summary.clone()
        } else {
            format!("{} yüklü uygulama listelendi.", items.len())
        };

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Ambient,
            spoken_text: spoken(req.silent_mode, &spoken_msg),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::ActionList,
                title: "Yüklü Uygulamalar".to_string(),
                subtitle: Some("Flatpak".to_string()),
                body: Some(res.summary),
                status: Some(res.status),
                items,
                actions: Vec::new(),
            }],
            embedded_surface: None,
        }
    }

    async fn handle_screen_capture_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
    ) -> AgentResponse {
        let res = self
            .mcp
            .capture_screen_context(&self.policy, req.approval_token.as_ref())
            .await;

        if !res.ok
            && (res.status == "secret_path_denied"
                || res.status.contains("invalid_approval_token")
                || res.status.contains("approval_required"))
        {
            let target = res
                .data
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("screen.capture_context");
            return denied_card_response(
                turn_id,
                req.silent_mode,
                "screen.capture_context",
                target,
                res.status,
            );
        }

        let subtitle = res
            .data
            .get("path")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let spoken_msg = if res.ok {
            "Ekran bağlamı yakalandı ve analiz için hazır.".to_string()
        } else {
            res.summary.clone()
        };

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Ambient,
            spoken_text: spoken(req.silent_mode, &spoken_msg),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::Summary,
                title: "Ekran Bağlamı".to_string(),
                subtitle,
                body: Some(res.summary),
                status: Some(res.status),
                items: Vec::new(),
                actions: Vec::new(),
            }],
            embedded_surface: None,
        }
    }

    async fn handle_install_app_turn(
        &self,
        turn_id: String,
        req: &AgentTurnRequest,
    ) -> AgentResponse {
        let app_name = extract_install_app_target(&req.utterance);
        let decision =
            self.policy
                .evaluate("app.install_flatpak", &app_name, req.approval_token.as_ref());

        if !decision.allowed {
            return denied_card_response(
                turn_id,
                req.silent_mode,
                "flatpak.install_app",
                &app_name,
                decision.reason,
            );
        }

        if req.approval_token.is_some() {
            let res = self
                .mcp
                .install_flatpak_app(&self.policy, &app_name, req.approval_token.as_ref())
                .await;
            return AgentResponse {
                turn_id,
                surface_mode: SurfaceMode::Ambient,
                spoken_text: spoken(req.silent_mode, &res.summary),
                cards: vec![Card {
                    id: format!("card_{}", Uuid::new_v4()),
                    card_type: CardType::Summary,
                    title: "Flatpak Kurulumu".to_string(),
                    subtitle: Some(app_name),
                    body: Some(res.summary),
                    status: Some(res.status),
                    items: Vec::new(),
                    actions: Vec::new(),
                }],
                embedded_surface: None,
            };
        }

        AgentResponse {
            turn_id,
            surface_mode: SurfaceMode::Ambient,
            spoken_text: spoken(
                req.silent_mode,
                &format!("{app_name} uygulamasını kurmak için onay kartı hazırlandı."),
            ),
            cards: vec![Card {
                id: format!("card_{}", Uuid::new_v4()),
                card_type: CardType::ActionList,
                title: "Uygulama Kurulumu".to_string(),
                subtitle: Some(app_name.clone()),
                body: Some(format!(
                    "'{app_name}' uygulamasını Flatpak üzerinden kurmak için onaylayın (Tier 1)."
                )),
                status: Some("confirm_required".to_string()),
                items: vec![CardItem {
                    title: "Hedef Uygulama".to_string(),
                    detail: app_name.clone(),
                    severity: Some(CardSeverity::Medium),
                }],
                actions: vec![CardAction {
                    id: "install_flatpak_app".to_string(),
                    label: format!("{app_name} Kur"),
                    tier: RiskTier::Tier1Confirm.as_u8(),
                    tool: Some("flatpak.install_app".to_string()),
                    target: Some(app_name),
                }],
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

    /// Persists a non-secret episodic recall record into `memoryd` when connected.
    async fn record_episodic_memory(&self, utterance: &str, response_text: &str) {
        let Some(ref sock) = self.memory_socket else {
            return;
        };
        if PolicyEngine::is_secret_path(utterance) || utterance.trim().len() < 4 {
            return;
        }
        let now = chrono::Utc::now();
        let id = format!("episodic-{}", &Uuid::new_v4().to_string()[..8]);
        let doc = serde_json::json!({
            "document": {
                "id": id,
                "path": format!("recall://{id}"),
                "title": format!("Oturum Anısı: {}", utterance.chars().take(64).collect::<String>()),
                "content": format!("İstek: {utterance}\nYanıt: {response_text}"),
                "tags": ["episodic", "recall"],
                "updated_at": now.to_rfc3339(),
            }
        });
        let req = JsonRpcRequest::new("memory.index", doc);
        let _ = uds_rpc_call(sock, &req).await;
    }

    /// Evaluates proactive ambient triggers against live battery/downloads/services.
    pub async fn tick_proactive_triggers(&self) {
        let (pct, state) = self
            .tools
            .get_battery()
            .await
            .unwrap_or((100, "Unknown".to_string()));
        self.triggers.evaluate_live(pct, &state);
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
        "agent.get_config" => {
            let cfg = daemon.get_config();
            match serde_json::to_value(cfg) {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, e.to_string(), None),
            }
        }
        "agent.set_config" => match daemon.update_config_from_json(req.params) {
            Ok(cfg) => match serde_json::to_value(cfg) {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, e.to_string(), None),
            },
            Err((code, msg)) => JsonRpcResponse::err(req.id, code, msg, None),
        },
        "agent.get_telemetry" => {
            let telemetry = daemon.get_telemetry().await;
            match serde_json::to_value(telemetry) {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, e.to_string(), None),
            }
        }
        "agent.get_catalog" => {
            let packages = catalog::load_catalog();
            match serde_json::to_value(packages) {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, e.to_string(), None),
            }
        }
        "agent.install_catalog" => {
            match serde_json::from_value::<catalog::CatalogInstallRequest>(req.params) {
                Ok(install_req) => {
                    let policy = Arc::clone(&daemon.policy);
                    let jobs = Arc::clone(&daemon.jobs);
                    let job_title = format!(
                        "{} paket {}",
                        install_req.packages.len(),
                        if install_req.dry_run {
                            "doğrulanıyor"
                        } else {
                            "kuruluyor"
                        }
                    );
                    let job_id = jobs.start_job("pkg_install", job_title);
                    match tokio::task::spawn_blocking(move || {
                        catalog::install_packages(&policy, &install_req)
                    })
                    .await
                    {
                        Ok(Ok(v)) => {
                            let ok = v.get("ok").and_then(|b| b.as_bool()).unwrap_or(false);
                            let summary = v
                                .get("summary")
                                .and_then(|s| s.as_str())
                                .unwrap_or("Tamamlandı");
                            jobs.finish_job(&job_id, ok, summary);
                            JsonRpcResponse::ok(req.id, v)
                        }
                        Ok(Err((code, msg))) => {
                            jobs.finish_job(&job_id, false, &msg);
                            JsonRpcResponse::err(req.id, code, msg, None)
                        }
                        Err(e) => {
                            let msg = format!("Catalog install task failed: {e}");
                            jobs.finish_job(&job_id, false, &msg);
                            JsonRpcResponse::err(req.id, -32603, msg, None)
                        }
                    }
                }
                Err(e) => {
                    JsonRpcResponse::err(req.id, -32602, format!("Invalid params: {e}"), None)
                }
            }
        }
        "agent.fetch_voice_models" => {
            let job_id = daemon
                .jobs
                .start_job("voice_models", "Whisper + Piper ses modelleri indiriliyor");
            match tokio::task::spawn_blocking(fetch_voice_models_blocking).await {
                Ok(Ok(v)) => {
                    let ok = v.get("ok").and_then(|b| b.as_bool()).unwrap_or(false);
                    let summary = v
                        .get("summary")
                        .and_then(|s| s.as_str())
                        .unwrap_or("Tamamlandı");
                    daemon.jobs.finish_job(&job_id, ok, summary);
                    JsonRpcResponse::ok(req.id, v)
                }
                Ok(Err((code, msg))) => {
                    daemon.jobs.finish_job(&job_id, false, &msg);
                    JsonRpcResponse::err(req.id, code, msg, None)
                }
                Err(e) => {
                    let msg = format!("Voice model download task failed: {e}");
                    daemon.jobs.finish_job(&job_id, false, &msg);
                    JsonRpcResponse::err(req.id, -32603, msg, None)
                }
            }
        }
        "agent.wifi_scan" => match tokio::task::spawn_blocking(advanced::wifi_scan_blocking).await {
            Ok(v) => JsonRpcResponse::ok(req.id, v),
            Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Wi-Fi tarama hatası: {e}"), None),
        },
        "agent.wifi_connect" => {
            let ssid = req
                .params
                .get("ssid")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let password = req
                .params
                .get("password")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let policy = Arc::clone(&daemon.policy);
            match tokio::task::spawn_blocking(move || {
                advanced::wifi_connect_blocking(&policy, &ssid, password.as_deref())
            })
            .await
            {
                Ok(Ok(v)) => JsonRpcResponse::ok(req.id, v),
                Ok(Err((code, msg))) => JsonRpcResponse::err(req.id, code, msg, None),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Wi-Fi bağlantı hatası: {e}"), None),
            }
        }
        "agent.list_snapshots" => {
            match tokio::task::spawn_blocking(advanced::list_snapshots_blocking).await {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Snapshot listesi hatası: {e}"), None),
            }
        }
        "agent.create_snapshot" => {
            let label = req
                .params
                .get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("manuel-yedek")
                .to_string();
            let target = req
                .params
                .get("target")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let policy = Arc::clone(&daemon.policy);
            let job_id = daemon
                .jobs
                .start_job("snapshot", format!("Anlık görüntü: {target}"));
            match tokio::task::spawn_blocking(move || {
                advanced::create_snapshot_blocking(&policy, &label, &target)
            })
            .await
            {
                Ok(Ok(v)) => {
                    let ok = v.get("ok").and_then(|b| b.as_bool()).unwrap_or(false);
                    let summary = v.get("summary").and_then(|s| s.as_str()).unwrap_or("Tamamlandı");
                    daemon.jobs.finish_job(&job_id, ok, summary);
                    JsonRpcResponse::ok(req.id, v)
                }
                Ok(Err((code, msg))) => {
                    daemon.jobs.finish_job(&job_id, false, &msg);
                    JsonRpcResponse::err(req.id, code, msg, None)
                }
                Err(e) => {
                    let msg = format!("Snapshot oluşturma hatası: {e}");
                    daemon.jobs.finish_job(&job_id, false, &msg);
                    JsonRpcResponse::err(req.id, -32603, msg, None)
                }
            }
        }
        "agent.restore_snapshot" => {
            let snap_id = req
                .params
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let policy = Arc::clone(&daemon.policy);
            match tokio::task::spawn_blocking(move || {
                advanced::restore_snapshot_blocking(&policy, &snap_id)
            })
            .await
            {
                Ok(Ok(v)) => JsonRpcResponse::ok(req.id, v),
                Ok(Err((code, msg))) => JsonRpcResponse::err(req.id, code, msg, None),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Snapshot geri yükleme hatası: {e}"), None),
            }
        }
        "agent.analyze_screen" => {
            let prompt = req
                .params
                .get("prompt")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let cfg = daemon.get_config();
            let job_id = daemon.jobs.start_job("vision", "Ekran bağlamı analiz ediliyor");
            match advanced::analyze_screen(&daemon.policy, &cfg, &prompt).await {
                Ok(v) => {
                    let ok = v.get("ok").and_then(|b| b.as_bool()).unwrap_or(false);
                    let summary = v.get("summary").and_then(|s| s.as_str()).unwrap_or("Tamamlandı");
                    daemon.jobs.finish_job(&job_id, ok, summary);
                    JsonRpcResponse::ok(req.id, v)
                }
                Err((code, msg)) => {
                    daemon.jobs.finish_job(&job_id, false, &msg);
                    JsonRpcResponse::err(req.id, code, msg, None)
                }
            }
        }
        "agent.test_llm" => {
            let cfg = daemon.get_config();
            let res = advanced::test_llm_endpoint(&cfg).await;
            JsonRpcResponse::ok(req.id, res)
        }
        "agent.list_jobs" => {
            let jobs = daemon.jobs.list();
            JsonRpcResponse::ok(req.id, serde_json::json!({ "jobs": jobs }))
        }
        "agent.kernel_stats" => JsonRpcResponse::ok(
            req.id,
            serde_json::json!({
                "scheduler": daemon.scheduler.stats(),
                "contexts_count": daemon.contexts.list_contexts().len(),
                "blackboard_count": daemon.blackboard.read(None, None, 100).len(),
                "mcp_servers_count": daemon.mcp_servers.list().len(),
                "trigger_events_count": daemon.triggers.list_events().len(),
            }),
        ),
        "agent.context_save" => {
            let ctx_id = req.params.get("context_id").and_then(|v| v.as_str()).unwrap_or("");
            let agent_id = req.params.get("agent_id").and_then(|v| v.as_str()).unwrap_or("os-agentd");
            let msgs: Vec<kernel::ContextMessage> = req
                .params
                .get("messages")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            match daemon.contexts.save_context(ctx_id, agent_id, msgs) {
                Ok(page) => JsonRpcResponse::ok(req.id, serde_json::to_value(page).unwrap_or_default()),
                Err(e) => JsonRpcResponse::err(req.id, -32602, e, None),
            }
        }
        "agent.context_restore" => {
            let ctx_id = req.params.get("context_id").and_then(|v| v.as_str()).unwrap_or("");
            match daemon.contexts.restore_context(ctx_id) {
                Ok(page) => JsonRpcResponse::ok(req.id, serde_json::to_value(page).unwrap_or_default()),
                Err(e) => JsonRpcResponse::err(req.id, -32000, e, None),
            }
        }
        "agent.context_list" => {
            let list = daemon.contexts.list_contexts();
            JsonRpcResponse::ok(req.id, serde_json::json!({ "contexts": list }))
        }
        "agent.a2a_post" => {
            let from = req.params.get("from_agent").and_then(|v| v.as_str()).unwrap_or("os-agentd");
            let to = req.params.get("to_agent").and_then(|v| v.as_str()).unwrap_or("*");
            let topic = req.params.get("topic").and_then(|v| v.as_str()).unwrap_or("general");
            let payload = req.params.get("payload").cloned().unwrap_or(serde_json::Value::Null);
            match daemon.blackboard.post(from, to, topic, payload) {
                Ok(msg) => JsonRpcResponse::ok(req.id, serde_json::to_value(msg).unwrap_or_default()),
                Err(e) => JsonRpcResponse::err(req.id, -32602, e, None),
            }
        }
        "agent.a2a_read" => {
            let topic = req.params.get("topic").and_then(|v| v.as_str());
            let to = req.params.get("to_agent").and_then(|v| v.as_str());
            let limit = req.params.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
            let messages = daemon.blackboard.read(topic, to, limit);
            JsonRpcResponse::ok(req.id, serde_json::json!({ "messages": messages }))
        }
        "agent.mcp_list" => {
            let servers = daemon.mcp_servers.list();
            JsonRpcResponse::ok(req.id, serde_json::json!({ "servers": servers }))
        }
        "agent.mcp_upsert" => match serde_json::from_value::<kernel::McpServerEntry>(req.params) {
            Ok(entry) => match daemon.mcp_servers.upsert(entry) {
                Ok(saved) => JsonRpcResponse::ok(req.id, serde_json::to_value(saved).unwrap_or_default()),
                Err(e) => JsonRpcResponse::err(req.id, -32602, e, None),
            },
            Err(e) => JsonRpcResponse::err(req.id, -32602, format!("Invalid MCP server: {e}"), None),
        },
        "agent.mcp_remove" => {
            let id = req.params.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let removed = daemon.mcp_servers.remove(id);
            JsonRpcResponse::ok(req.id, serde_json::json!({ "ok": removed }))
        }
        "agent.capability_issue" => {
            let agent_id = req.params.get("agent_id").and_then(|v| v.as_str()).unwrap_or("agent");
            let workspace = req.params.get("workspace_dir").and_then(|v| v.as_str()).unwrap_or("");
            let allow_net = req.params.get("allow_network").and_then(|v| v.as_bool()).unwrap_or(false);
            let ttl_secs = req.params.get("ttl_secs").and_then(|v| v.as_i64()).unwrap_or(600);
            let max_uses = req.params.get("max_uses").and_then(|v| v.as_u64()).unwrap_or(25) as u32;
            if workspace.trim().is_empty() || PolicyEngine::is_secret_path(workspace) {
                return JsonRpcResponse::err(req.id, -32003, "Geçersiz veya gizli çalışma dizini", None);
            }
            let tok = daemon
                .policy
                .issue_capability_token(agent_id, workspace, allow_net, ttl_secs, max_uses);
            JsonRpcResponse::ok(req.id, serde_json::to_value(tok).unwrap_or_default())
        }
        "agent.list_triggers" => JsonRpcResponse::ok(
            req.id,
            serde_json::json!({
                "rules": daemon.triggers.list_rules(),
                "events": daemon.triggers.list_events(),
            }),
        ),
        "agent.toggle_trigger" => {
            let id = req.params.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let enabled = req.params.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            match daemon.triggers.toggle_rule(id, enabled) {
                Ok(rule) => JsonRpcResponse::ok(req.id, serde_json::to_value(rule).unwrap_or_default()),
                Err(e) => JsonRpcResponse::err(req.id, -32602, e, None),
            }
        }
        "agent.semantic_view_create" => {
            let name = req.params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let query = req.params.get("query").and_then(|v| v.as_str()).unwrap_or("");
            if name.trim().is_empty() || query.trim().is_empty() {
                return JsonRpcResponse::err(req.id, -32602, "name ve query zorunludur", None);
            }
            let hits = daemon.search_memory(query).await;
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            let base = PathBuf::from(home).join("Semantic");
            match kernel::materialize_semantic_view(&base, name, &hits) {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32000, e, None),
            }
        }
        "agent.recall" => {
            let query = req.params.get("query").and_then(|v| v.as_str()).unwrap_or("Oturum");
            let limit = req.params.get("limit").and_then(|v| v.as_u64()).unwrap_or(10) as usize;
            let mut hits = daemon.search_memory(query).await;
            hits.truncate(limit);
            JsonRpcResponse::ok(req.id, serde_json::json!({ "hits": hits }))
        }
        "agent.list_installed_apps" => {
            match tokio::task::spawn_blocking(advanced::list_installed_apps_blocking).await {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Uygulama listesi hatası: {e}"), None),
            }
        }
        "agent.fs_list" => {
            let path = req
                .params
                .get("path")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            match tokio::task::spawn_blocking(move || advanced::fs_list_blocking(path.as_deref()))
                .await
            {
                Ok(Ok(v)) => JsonRpcResponse::ok(req.id, v),
                Ok(Err((code, msg))) => JsonRpcResponse::err(req.id, code, msg, None),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Dosya listeleme hatası: {e}"), None),
            }
        }
        "agent.bt_list" => {
            let rescan = req
                .params
                .get("rescan")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            match tokio::task::spawn_blocking(move || hardware::bt_list_blocking(rescan)).await {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Bluetooth tarama hatası: {e}"), None),
            }
        }
        "agent.bt_connect" => {
            let mac = req
                .params
                .get("mac")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let connect = req
                .params
                .get("connect")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let policy = Arc::clone(&daemon.policy);
            match tokio::task::spawn_blocking(move || {
                hardware::bt_connect_blocking(&policy, &mac, connect)
            })
            .await
            {
                Ok(Ok(v)) => JsonRpcResponse::ok(req.id, v),
                Ok(Err((code, msg))) => JsonRpcResponse::err(req.id, code, msg, None),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Bluetooth bağlantı hatası: {e}"), None),
            }
        }
        "agent.audio_list" => {
            match tokio::task::spawn_blocking(hardware::audio_list_blocking).await {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Ses aygıtı listesi hatası: {e}"), None),
            }
        }
        "agent.audio_set_default" => {
            let Some(node_id) = req.params.get("id").and_then(|v| v.as_u64()).map(|n| n as u32) else {
                return JsonRpcResponse::err(req.id, -32602, "Geçerli ses düğümü id zorunludur", None);
            };
            match tokio::task::spawn_blocking(move || hardware::audio_set_default_blocking(node_id))
                .await
            {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Ses aygıtı seçme hatası: {e}"), None),
            }
        }
        "agent.display_list" => {
            match tokio::task::spawn_blocking(hardware::display_list_blocking).await {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Ekran listeleme hatası: {e}"), None),
            }
        }
        "agent.display_apply" => {
            let output = req
                .params
                .get("output")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let scale = req.params.get("scale").and_then(|v| v.as_f64());
            let mode = req
                .params
                .get("mode")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            match tokio::task::spawn_blocking(move || {
                hardware::display_apply_blocking(&output, scale, mode.as_deref())
            })
            .await
            {
                Ok(Ok(v)) => JsonRpcResponse::ok(req.id, v),
                Ok(Err((code, msg))) => JsonRpcResponse::err(req.id, code, msg, None),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Ekran ayarı hatası: {e}"), None),
            }
        }
        "agent.night_light" => {
            let enabled = req
                .params
                .get("enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let temp_k = req
                .params
                .get("temp_k")
                .and_then(|v| v.as_u64())
                .unwrap_or(4000) as u32;
            match tokio::task::spawn_blocking(move || {
                hardware::night_light_toggle_blocking(enabled, temp_k)
            })
            .await
            {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Gece ışığı hatası: {e}"), None),
            }
        }
        "agent.system_metrics" => {
            let metrics = hardware::system_metrics_live().await;
            JsonRpcResponse::ok(req.id, metrics)
        }
        "agent.unload_llm" => {
            let res = hardware::unload_local_llms().await;
            JsonRpcResponse::ok(req.id, res)
        }
        "agent.recording_status" => {
            match tokio::task::spawn_blocking(hardware::recording_status_blocking).await {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Kayıt durumu hatası: {e}"), None),
            }
        }
        "agent.recording_start" => {
            let label = req
                .params
                .get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("Toplantı")
                .to_string();
            let record_screen = req
                .params
                .get("record_screen")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            match tokio::task::spawn_blocking(move || {
                hardware::recording_start_blocking(&label, record_screen)
            })
            .await
            {
                Ok(Ok(v)) => JsonRpcResponse::ok(req.id, v),
                Ok(Err((code, msg))) => JsonRpcResponse::err(req.id, code, msg, None),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Kayıt başlatma hatası: {e}"), None),
            }
        }
        "agent.recording_stop" => {
            let cfg = daemon.get_config();
            let job_id = daemon
                .jobs
                .start_job("recording_summary", "Toplantı kaydı dökümü ve AI özeti hazırlanıyor");
            match hardware::recording_stop_and_summarize(&cfg).await {
                Ok(v) => {
                    let summary = v
                        .get("summary")
                        .and_then(|s| s.as_str())
                        .unwrap_or("Kayıt tamamlandı");
                    daemon.jobs.finish_job(&job_id, true, summary);
                    JsonRpcResponse::ok(req.id, v)
                }
                Err((code, msg)) => {
                    daemon.jobs.finish_job(&job_id, false, &msg);
                    JsonRpcResponse::err(req.id, code, msg, None)
                }
            }
        }
        "agent.vault_list" => {
            match tokio::task::spawn_blocking(hardware::vault_list_blocking).await {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Sır kasası okuma hatası: {e}"), None),
            }
        }
        "agent.vault_set" => {
            let key = req
                .params
                .get("key")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let value = req
                .params
                .get("value")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            match tokio::task::spawn_blocking(move || hardware::vault_set_blocking(&key, &value))
                .await
            {
                Ok(Ok(v)) => JsonRpcResponse::ok(req.id, v),
                Ok(Err((code, msg))) => JsonRpcResponse::err(req.id, code, msg, None),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Sır kasası yazma hatası: {e}"), None),
            }
        }
        "agent.vault_delete" => {
            let key = req
                .params
                .get("key")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            match tokio::task::spawn_blocking(move || hardware::vault_delete_blocking(&key)).await {
                Ok(Ok(v)) => JsonRpcResponse::ok(req.id, v),
                Ok(Err((code, msg))) => JsonRpcResponse::err(req.id, code, msg, None),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Sır kasası silme hatası: {e}"), None),
            }
        }
        "agent.disk_list" => {
            match tokio::task::spawn_blocking(hardware::disk_list_blocking).await {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Disk listeleme hatası: {e}"), None),
            }
        }
        "agent.disk_install" => {
            let target = req
                .params
                .get("target")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let encrypt = req
                .params
                .get("encrypt")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let tpm2 = req
                .params
                .get("tpm2")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let dry_run = req
                .params
                .get("dry_run")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let approval_token: Option<ApprovalToken> = req
                .params
                .get("approval_token")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok());
            let policy = Arc::clone(&daemon.policy);
            let job_id = daemon.jobs.start_job(
                "disk_install",
                if dry_run {
                    format!("Disk kurulum planı: {target}")
                } else {
                    format!("Diske kalıcı kurulum: {target}")
                },
            );
            match tokio::task::spawn_blocking(move || {
                hardware::disk_install_blocking(
                    &policy,
                    &target,
                    encrypt,
                    tpm2,
                    dry_run,
                    approval_token.as_ref(),
                )
            })
            .await
            {
                Ok(Ok(v)) => {
                    let ok = v.get("ok").and_then(|b| b.as_bool()).unwrap_or(false);
                    let summary = v.get("summary").and_then(|s| s.as_str()).unwrap_or("Tamamlandı");
                    daemon.jobs.finish_job(&job_id, ok, summary);
                    JsonRpcResponse::ok(req.id, v)
                }
                Ok(Err((code, msg))) => {
                    daemon.jobs.finish_job(&job_id, false, &msg);
                    JsonRpcResponse::err(req.id, code, msg, None)
                }
                Err(e) => {
                    let msg = format!("Disk kurulumu hatası: {e}");
                    daemon.jobs.finish_job(&job_id, false, &msg);
                    JsonRpcResponse::err(req.id, -32603, msg, None)
                }
            }
        }
        "agent.hardware_info" => {
            match tokio::task::spawn_blocking(hardware::hardware_info_blocking).await {
                Ok(v) => JsonRpcResponse::ok(req.id, v),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Donanım bilgisi hatası: {e}"), None),
            }
        }
        "agent.set_power_profile" => {
            let profile = req
                .params
                .get("profile")
                .and_then(|v| v.as_str())
                .unwrap_or("balanced")
                .to_string();
            match tokio::task::spawn_blocking(move || hardware::set_power_profile_blocking(&profile))
                .await
            {
                Ok(Ok(v)) => JsonRpcResponse::ok(req.id, v),
                Ok(Err((code, msg))) => JsonRpcResponse::err(req.id, code, msg, None),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Güç profili hatası: {e}"), None),
            }
        }
        "agent.set_keyboard_layout" => {
            let layout = req
                .params
                .get("layout")
                .and_then(|v| v.as_str())
                .unwrap_or("tr")
                .to_string();
            match tokio::task::spawn_blocking(move || hardware::set_keyboard_layout_blocking(&layout))
                .await
            {
                Ok(Ok(v)) => JsonRpcResponse::ok(req.id, v),
                Ok(Err((code, msg))) => JsonRpcResponse::err(req.id, code, msg, None),
                Err(e) => JsonRpcResponse::err(req.id, -32603, format!("Klavye düzeni hatası: {e}"), None),
            }
        }
        "agent.install_drivers" => {
            let job_id = daemon
                .jobs
                .start_job("drivers", "Önerilen donanım/GPU sürücüleri kuruluyor");
            match tokio::task::spawn_blocking(hardware::install_drivers_blocking).await {
                Ok(Ok(v)) => {
                    let ok = v.get("ok").and_then(|b| b.as_bool()).unwrap_or(false);
                    let summary = v.get("summary").and_then(|s| s.as_str()).unwrap_or("Tamamlandı");
                    daemon.jobs.finish_job(&job_id, ok, summary);
                    JsonRpcResponse::ok(req.id, v)
                }
                Ok(Err((code, msg))) => {
                    daemon.jobs.finish_job(&job_id, false, &msg);
                    JsonRpcResponse::err(req.id, code, msg, None)
                }
                Err(e) => {
                    let msg = format!("Sürücü kurulumu hatası: {e}");
                    daemon.jobs.finish_job(&job_id, false, &msg);
                    JsonRpcResponse::err(req.id, -32603, msg, None)
                }
            }
        }
        other => JsonRpcResponse::err(req.id, -32601, format!("Method not found: {other}"), None),
    }
}

fn fetch_voice_models_blocking() -> Result<serde_json::Value, (i32, String)> {
    let script = PathBuf::from("/opt/aios/bin/fetch-models.sh");
    if !script.is_file() {
        return Err((
            -32000,
            format!("Ses modeli indirici betiği bulunamadı: {}", script.display()),
        ));
    }
    let output = std::process::Command::new(&script)
        .output()
        .map_err(|e| (-32603, format!("fetch-models.sh başlatılamadı: {e}")))?;
    let ready = check_voice_models_ready();
    if output.status.success() {
        Ok(serde_json::json!({
            "ok": true,
            "voice_models_ready": ready,
            "summary": if ready {
                "Whisper ve Piper Türkçe/İngilizce ses modelleri başarıyla indirildi."
            } else {
                "İndirme betiği tamamlandı."
            }
        }))
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let detail = if stderr.is_empty() {
            format!("fetch-models.sh hata koduyla çıktı ({})", output.status)
        } else {
            stderr.lines().last().unwrap_or(&stderr).to_string()
        };
        Ok(serde_json::json!({
            "ok": false,
            "voice_models_ready": ready,
            "summary": format!("Ses modelleri indirilemedi: {detail}")
        }))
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

fn is_note_intent(norm: &str) -> bool {
    norm.contains("not al") || norm.contains("note:")
}

fn is_list_apps_intent(norm: &str) -> bool {
    norm.contains("yüklü uygulamalar")
        || norm.contains("yuklu uygulamalar")
        || norm.contains("list apps")
}

fn is_install_app_intent(norm: &str) -> bool {
    norm.contains("uygulama kur") || contains_word(norm, "install")
}

fn is_screen_capture_intent(norm: &str) -> bool {
    let has_screen = norm.contains("ekran") || contains_word(norm, "screen");
    let has_capture_cue = norm.contains("hatayı")
        || norm.contains("hatayi")
        || norm.contains("açıkla")
        || norm.contains("acikla")
        || norm.contains("capture");
    has_screen && has_capture_cue
}

fn detect_power_profile(battery_percent: u8, battery_state: &str) -> String {
    if battery_percent < 20 && !battery_state.eq_ignore_ascii_case("charging") {
        return "power-saver".to_string();
    }
    if let Ok(profile) = std::fs::read_to_string("/sys/firmware/acpi/platform_profile") {
        let trimmed = profile.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "balanced".to_string()
}

fn check_voice_models_ready() -> bool {
    let model_dir = std::env::var("AIOS_MODEL_DIR")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_MODEL_DIR));

    if !model_dir.is_dir() {
        return false;
    }

    let mut has_whisper = false;
    let mut has_piper = false;
    for dir in [
        model_dir.clone(),
        model_dir.join("whisper"),
        model_dir.join("piper"),
    ] {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(lower) = path.file_name().and_then(|n| n.to_str()).map(str::to_ascii_lowercase)
            else {
                continue;
            };
            if (lower.ends_with(".bin") || lower.ends_with(".gguf"))
                && (lower.starts_with("ggml-") || lower.contains("whisper"))
            {
                has_whisper = true;
            } else if lower.ends_with(".onnx")
                && (lower.starts_with("tr_")
                    || lower.starts_with("tr-")
                    || lower.starts_with("en_")
                    || lower.starts_with("en-"))
            {
                has_piper = true;
            }
        }
    }

    has_whisper && has_piper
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

fn extract_note_text(utterance: &str) -> String {
    let lower = normalize_turkish_lower(utterance);
    for marker in ["note:", "not al:", "not al"] {
        if let Some(byte_idx) = lower.find(marker) {
            let after_byte = byte_idx + marker.len();
            if let Some(rest) = utterance.get(after_byte..) {
                let cleaned = rest.trim_start_matches(|c: char| matches!(c, ':' | '-' | ' ' | '\t'));
                if !cleaned.trim().is_empty() {
                    return cleaned.trim().to_string();
                }
            }
        }
    }
    utterance.trim().to_string()
}

fn extract_install_app_target(utterance: &str) -> String {
    if let Some(q) = extract_quoted(utterance) {
        return q;
    }
    const STOP_WORDS: &[&str] = &[
        "uygulama",
        "uygulaması",
        "uygulamasını",
        "uygulamasini",
        "kur",
        "install",
        "flatpak",
        "app",
        "lütfen",
        "lutfen",
        "please",
    ];
    let kept: Vec<&str> = utterance
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| matches!(c, ',' | ';' | ':' | '!' | '?')))
        .filter(|tok| {
            let lower = normalize_turkish_lower(tok);
            !tok.is_empty() && !STOP_WORDS.contains(&lower.as_str())
        })
        .collect();

    if kept.is_empty() {
        "unknown_app".to_string()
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

    #[tokio::test]
    async fn uds_rpc_get_config_and_set_config_persist_and_sync_air_gapped_mode() {
        let dir = tempdir().unwrap();
        let sock = dir.path().join("agent-config.sock");
        let cfg_path = dir.path().join("aios-config.json");

        let policy = Arc::new(PolicyEngine::new("cfg-secret", None));
        let tools = Arc::new(MockOsToolBridge::new());
        let router = Arc::new(llm::HybridLlmRouter::new(None, None, false));
        let daemon = Arc::new(
            AgentDaemon::new(policy, tools, None)
                .with_config_path(cfg_path.clone())
                .with_llm_router(Arc::clone(&router)),
        );
        let handle = Arc::clone(&daemon).serve_uds(sock.clone()).await.unwrap();

        // 1. agent.get_config returns defaults initially.
        let get_resp = uds_rpc_call(&sock, &JsonRpcRequest::new("agent.get_config", json!({})))
            .await
            .unwrap();
        assert!(get_resp.error.is_none());
        let initial: RuntimeConfig = serde_json::from_value(get_resp.result.unwrap()).unwrap();
        assert!(!initial.air_gapped_mode);
        assert!(initial.wake_word_enabled);
        assert!(!router.is_air_gapped());

        // 2. agent.set_config updates config, persists to disk, and syncs air_gapped_mode.
        let updated_payload = RuntimeConfig {
            air_gapped_mode: true,
            local_llm_url: "http://127.0.0.1:11434".to_string(),
            cloud_llm_url: Some("https://cloud.example/v1".to_string()),
            wake_word_enabled: false,
            ..RuntimeConfig::default()
        };
        let set_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new(
                "agent.set_config",
                serde_json::to_value(&updated_payload).unwrap(),
            ),
        )
        .await
        .unwrap();
        assert!(set_resp.error.is_none());
        let returned: RuntimeConfig = serde_json::from_value(set_resp.result.unwrap()).unwrap();
        assert_eq!(returned, updated_payload);
        assert!(router.is_air_gapped());

        // Verify persisted JSON on disk.
        let reloaded = RuntimeConfig::load_from_path(&cfg_path);
        assert_eq!(reloaded, updated_payload);

        // Verify subsequent agent.get_config reflects the update.
        let get_after = uds_rpc_call(&sock, &JsonRpcRequest::new("agent.get_config", json!({})))
            .await
            .unwrap();
        let after_cfg: RuntimeConfig = serde_json::from_value(get_after.result.unwrap()).unwrap();
        assert_eq!(after_cfg, updated_payload);

        handle.abort();
    }

    #[tokio::test]
    async fn uds_rpc_get_telemetry_queries_battery_and_returns_mcp_tools() {
        let dir = tempdir().unwrap();
        let sock = dir.path().join("agent-telemetry.sock");
        let cfg_path = dir.path().join("aios-config.json");

        let policy = Arc::new(PolicyEngine::new("tel-secret", None));
        let tools = Arc::new(MockOsToolBridge::new());
        tools.set_mock_battery(15, "Discharging");
        tools.connect_bluetooth("Keychron K2").await.unwrap();

        let daemon = Arc::new(
            AgentDaemon::new(policy, tools, None).with_config_path(cfg_path),
        );
        let handle = Arc::clone(&daemon).serve_uds(sock.clone()).await.unwrap();

        let resp = uds_rpc_call(&sock, &JsonRpcRequest::new("agent.get_telemetry", json!({})))
            .await
            .unwrap();
        assert!(resp.error.is_none());
        let val = resp.result.unwrap();
        assert_eq!(val["battery_percent"], 15);
        assert_eq!(val["battery_state"], "Discharging");
        assert_eq!(val["wifi_enabled"], true);
        assert_eq!(val["bluetooth_connected"], true);
        assert_eq!(val["power_profile"], "power-saver");
        assert_eq!(val["llm_ready"], false);
        assert!(val["voice_models_ready"].is_boolean());

        let mcp_tools = val["mcp_tools"].as_array().expect("mcp_tools array");
        assert_eq!(mcp_tools.len(), 4);
        assert!(mcp_tools.iter().any(|t| t["name"] == "flatpak.list_apps"));
        assert!(mcp_tools.iter().any(|t| t["name"] == "flatpak.install_app"));
        assert!(mcp_tools.iter().any(|t| t["name"] == "screen.capture_context"));
        assert!(mcp_tools.iter().any(|t| t["name"] == "notes.quick_capture"));

        handle.abort();
    }

    #[tokio::test]
    async fn handle_turn_routes_mcp_notes_apps_screen_and_install_intents() {
        let dir = tempdir().unwrap();
        let notes_dir = dir.path().join("notes");
        let cfg_path = dir.path().join("aios-config.json");
        let policy = Arc::new(PolicyEngine::new("mcp-turn-secret", None));
        let tools = Arc::new(MockOsToolBridge::new());
        let daemon = AgentDaemon::new(policy, tools, None)
            .with_config_path(cfg_path)
            .with_mcp_registry(mcp::McpRegistry::new().with_notes_dir(&notes_dir));

        // 1. "not al" / "note:" -> notes.quick_capture -> CardType::Summary
        let note_tr = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "not al: yarın saat 10:00 sunum var".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(note_tr.cards[0].card_type, CardType::Summary);
        assert_eq!(note_tr.cards[0].status.as_deref(), Some("ok"));

        let note_en = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "note: check pipewire latency".to_string(),
                silent_mode: true,
                approval_token: None,
            })
            .await;
        assert_eq!(note_en.cards[0].card_type, CardType::Summary);
        assert_eq!(note_en.spoken_text, "");
        let saved_notes = std::fs::read_to_string(notes_dir.join("quick-notes.md")).unwrap();
        assert!(saved_notes.contains("yarın saat 10:00 sunum var"));
        assert!(saved_notes.contains("check pipewire latency"));

        // 2. "yüklü uygulamalar" / "list apps" -> flatpak.list_apps -> CardType::ActionList
        let apps_tr = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "yüklü uygulamalar neler?".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(apps_tr.cards[0].card_type, CardType::ActionList);

        let apps_en = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "list apps".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(apps_en.cards[0].card_type, CardType::ActionList);

        // 3. "ekran" + ("hatayı" / "açıkla" / "capture") -> screen.capture_context -> CardType::Summary
        let screen_tr = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "ekrandaki hatayı açıkla".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(screen_tr.cards[0].card_type, CardType::Summary);

        let screen_cap = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "ekran capture al".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(screen_cap.cards[0].card_type, CardType::Summary);

        // 4. "uygulama kur" / "install" + app name -> Tier 1 flatpak.install_app card/action
        let install_tr = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "uygulama kur org.mozilla.firefox".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(install_tr.cards[0].card_type, CardType::ActionList);
        assert_eq!(install_tr.cards[0].actions[0].tier, 1);
        assert_eq!(
            install_tr.cards[0].actions[0].tool.as_deref(),
            Some("flatpak.install_app")
        );
        assert_eq!(
            install_tr.cards[0].actions[0].target.as_deref(),
            Some("org.mozilla.firefox")
        );

        let install_en = daemon
            .handle_turn(AgentTurnRequest {
                utterance: "install org.gimp.GIMP".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .await;
        assert_eq!(install_en.cards[0].actions[0].tier, 1);
        assert_eq!(
            install_en.cards[0].actions[0].target.as_deref(),
            Some("org.gimp.GIMP")
        );
    }

    #[tokio::test]
    async fn uds_rpc_get_catalog_and_install_catalog_dry_run() {
        let dir = tempdir().unwrap();
        let sock = dir.path().join("agent-catalog.sock");
        let cfg_path = dir.path().join("aios-config.json");

        let policy = Arc::new(PolicyEngine::new("catalog-rpc-secret", None));
        let tools = Arc::new(MockOsToolBridge::new());
        let daemon = Arc::new(
            AgentDaemon::new(Arc::clone(&policy), tools, None).with_config_path(cfg_path),
        );
        let handle = Arc::clone(&daemon).serve_uds(sock.clone()).await.unwrap();

        // 1. agent.get_catalog returns the 22 default packages.
        let get_resp = uds_rpc_call(&sock, &JsonRpcRequest::new("agent.get_catalog", json!({})))
            .await
            .unwrap();
        assert!(get_resp.error.is_none());
        let catalog: Vec<catalog::CatalogPackage> =
            serde_json::from_value(get_resp.result.unwrap()).unwrap();
        assert_eq!(catalog.len(), 22);
        assert!(catalog.iter().any(|p| p.id == "claude-code"));
        assert!(catalog.iter().any(|p| p.id == "tailscale"));

        // 2. agent.install_catalog with invalid package id returns -32602.
        let bad_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new(
                "agent.install_catalog",
                json!({
                    "packages": ["ollama;id"],
                    "dry_run": true
                }),
            ),
        )
        .await
        .unwrap();
        assert_eq!(bad_resp.error.unwrap().code, -32602);

        // 3. agent.install_catalog with valid packages in dry_run mode succeeds and records audits.
        let install_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new(
                "agent.install_catalog",
                json!({
                    "packages": ["claude-code", "ollama"],
                    "dry_run": true
                }),
            ),
        )
        .await
        .unwrap();
        assert!(install_resp.error.is_none());
        let install_val = install_resp.result.unwrap();
        assert_eq!(install_val["ok"], true);
        assert_eq!(install_val["dry_run"], true);
        let results = install_val["results"].as_array().unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0]["id"], "claude-code");
        assert_eq!(results[0]["status"], "simulated");
        assert_eq!(results[1]["id"], "ollama");
        assert_eq!(results[1]["status"], "simulated");

        let audits = policy.audit_entries();
        assert_eq!(audits.len(), 2);
        assert_eq!(audits[0].action, "app.install_flatpak");
        assert_eq!(audits[0].target, "claude-code");
        assert_eq!(audits[1].action, "app.install_flatpak");
        assert_eq!(audits[1].target, "ollama");

        handle.abort();
    }
}
