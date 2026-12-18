//! Advanced OS capabilities for `os-agentd`:
//! - Real Wi-Fi scanning & connecting via `nmcli`
//! - Undoable OS snapshot management via `aether-snapshot.sh`
//! - Multimodal Vision screen context capture & analysis via `grim` + OpenAI-compatible Vision LLM
//! - Live LLM endpoint connectivity probe (`agent.test_llm`)
//! - Hardware security probes (TPM 2.0 device node & `fprintd` biometric availability)
//! - Background job lifecycle tracker (`agent.list_jobs`)

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::sync::RwLock;
use std::time::{Duration, Instant};

use aios_policy::PolicyEngine;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::RuntimeConfig;

const SNAPSHOT_BIN_PATH: &str = "/opt/aios/bin/aether-snapshot.sh";
const SCREEN_CAPTURE_PATH: &str = "/tmp/aios-screen-context.png";
const MAX_VISION_IMAGE_BYTES: usize = 4 * 1024 * 1024;

/// A real Wi-Fi network discovered by `nmcli`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal: u8,
    pub security: String,
    pub in_use: bool,
}

/// Real tracked background job status.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackgroundJob {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub status: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub summary: Option<String>,
}

/// Thread-safe background job tracker owned by `AgentDaemon`.
#[derive(Debug, Default)]
pub struct JobTracker {
    jobs: RwLock<Vec<BackgroundJob>>,
}

impl JobTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start_job(&self, kind: impl Into<String>, title: impl Into<String>) -> String {
        let id = format!("job-{}", &Uuid::new_v4().to_string()[..8]);
        let job = BackgroundJob {
            id: id.clone(),
            kind: kind.into(),
            title: title.into(),
            status: "running".to_string(),
            started_at: Utc::now().to_rfc3339(),
            finished_at: None,
            summary: None,
        };
        let mut guard = self.jobs.write().expect("JobTracker RwLock poisoned");
        guard.insert(0, job);
        if guard.len() > 50 {
            guard.truncate(50);
        }
        id
    }

    pub fn finish_job(&self, id: &str, ok: bool, summary: impl Into<String>) {
        let mut guard = self.jobs.write().expect("JobTracker RwLock poisoned");
        if let Some(job) = guard.iter_mut().find(|j| j.id == id) {
            job.status = if ok { "completed" } else { "failed" }.to_string();
            job.finished_at = Some(Utc::now().to_rfc3339());
            job.summary = Some(summary.into());
        }
    }

    pub fn list(&self) -> Vec<BackgroundJob> {
        self.jobs
            .read()
            .expect("JobTracker RwLock poisoned")
            .clone()
    }

    pub fn active_count(&self) -> usize {
        self.jobs
            .read()
            .expect("JobTracker RwLock poisoned")
            .iter()
            .filter(|j| j.status == "running")
            .count()
    }
}

/// Probes real hardware security devices: TPM 2.0 (`/dev/tpmrm0` or `/dev/tpm0`)
/// and fingerprint reader (`fprintd-list`).
pub fn probe_hardware_security() -> (bool, bool) {
    let tpm2_present = Path::new("/dev/tpmrm0").exists() || Path::new("/dev/tpm0").exists();
    let biometric_available = Command::new("fprintd-list")
        .arg(std::env::var("USER").unwrap_or_else(|_| "aios".to_string()))
        .output()
        .map(|out| {
            out.status.success()
                && !String::from_utf8_lossy(&out.stdout)
                    .to_ascii_lowercase()
                    .contains("no devices available")
        })
        .unwrap_or(false);
    (tpm2_present, biometric_available)
}

/// Parses `nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY dev wifi list` output into deduplicated networks.
pub fn parse_nmcli_wifi_list(raw: &str) -> Vec<WifiNetwork> {
    let mut best_by_ssid: HashMap<String, WifiNetwork> = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // `nmcli -t` escapes literal colons as `\:`
        let unescaped = trimmed.replace("\\:", "\x00");
        let parts: Vec<&str> = unescaped.splitn(4, ':').collect();
        if parts.len() < 4 {
            continue;
        }
        let in_use = parts[0].trim() == "*";
        let ssid = parts[1].replace('\x00', ":").trim().to_string();
        if ssid.is_empty() {
            continue;
        }
        let signal = parts[2].trim().parse::<u8>().unwrap_or(0).min(100);
        let security = parts[3].replace('\x00', ":").trim().to_string();
        let entry = WifiNetwork {
            ssid: ssid.clone(),
            signal,
            security: if security.is_empty() || security == "--" {
                "Açık".to_string()
            } else {
                security
            },
            in_use,
        };
        match best_by_ssid.get(&ssid) {
            Some(prev) if prev.in_use && !entry.in_use => {}
            Some(prev) if !entry.in_use && prev.signal >= entry.signal => {}
            _ => {
                best_by_ssid.insert(ssid, entry);
            }
        }
    }
    let mut list: Vec<WifiNetwork> = best_by_ssid.into_values().collect();
    list.sort_by(|a, b| {
        b.in_use
            .cmp(&a.in_use)
            .then_with(|| b.signal.cmp(&a.signal))
            .then_with(|| a.ssid.cmp(&b.ssid))
    });
    list
}

/// Scans real nearby Wi-Fi networks via `nmcli`.
pub fn wifi_scan_blocking() -> Value {
    let output = Command::new("nmcli")
        .args([
            "-t",
            "-f",
            "IN-USE,SSID,SIGNAL,SECURITY",
            "dev",
            "wifi",
            "list",
            "--rescan",
            "auto",
        ])
        .output();

    match output {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let networks = parse_nmcli_wifi_list(&stdout);
            json!({
                "ok": true,
                "available": true,
                "networks": networks,
            })
        }
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            json!({
                "ok": false,
                "available": false,
                "networks": [],
                "error": if stderr.is_empty() {
                    format!("nmcli hata kodu: {}", out.status)
                } else {
                    stderr
                }
            })
        }
        Err(err) => json!({
            "ok": false,
            "available": false,
            "networks": [],
            "error": format!("nmcli çalıştırılamadı: {err}")
        }),
    }
}

/// Connects to a real Wi-Fi SSID via `nmcli`, gated by `PolicyEngine`.
pub fn wifi_connect_blocking(
    policy: &PolicyEngine,
    ssid: &str,
    password: Option<&str>,
) -> Result<Value, (i32, String)> {
    let ssid = ssid.trim();
    if ssid.is_empty() || ssid.starts_with('-') || ssid.chars().any(|c| c.is_control()) {
        return Err((-32602, format!("Geçersiz Wi-Fi SSID: '{ssid}'")));
    }

    let decision = policy.evaluate("system.network.wifi", ssid, None);
    if !decision.allowed {
        return Err((
            -32003,
            format!("Wi-Fi bağlantısı politika tarafından engellendi: {}", decision.reason),
        ));
    }

    let mut cmd = Command::new("nmcli");
    cmd.args(["dev", "wifi", "connect", ssid]);
    if let Some(pw) = password.map(str::trim).filter(|p| !p.is_empty()) {
        cmd.args(["password", pw]);
    }

    match cmd.output() {
        Ok(out) if out.status.success() => Ok(json!({
            "ok": true,
            "ssid": ssid,
            "summary": format!("'{ssid}' Wi-Fi ağına bağlanıldı."),
        })),
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let msg = if !stderr.is_empty() { stderr } else { stdout };
            Ok(json!({
                "ok": false,
                "ssid": ssid,
                "summary": format!("'{ssid}' ağına bağlanılamadı: {msg}"),
            }))
        }
        Err(err) => Ok(json!({
            "ok": false,
            "ssid": ssid,
            "summary": format!("nmcli çalıştırılamadı: {err}"),
        })),
    }
}

fn resolve_snapshot_script() -> Option<std::path::PathBuf> {
    let installed = Path::new(SNAPSHOT_BIN_PATH);
    if installed.is_file() {
        return Some(installed.to_path_buf());
    }
    let fallback = Path::new("os-build/scripts/aether-snapshot.sh");
    if fallback.is_file() {
        return Some(fallback.to_path_buf());
    }
    None
}

pub fn list_snapshots_blocking() -> Value {
    let Some(script) = resolve_snapshot_script() else {
        return json!({ "ok": true, "snapshots": [] });
    };
    match Command::new(script).arg("--list").output() {
        Ok(out) if out.status.success() => {
            let parsed: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| json!([]));
            json!({ "ok": true, "snapshots": parsed })
        }
        Ok(out) => json!({
            "ok": false,
            "snapshots": [],
            "error": String::from_utf8_lossy(&out.stderr).trim().to_string()
        }),
        Err(err) => json!({
            "ok": false,
            "snapshots": [],
            "error": err.to_string()
        }),
    }
}

pub fn create_snapshot_blocking(
    policy: &PolicyEngine,
    label: &str,
    target: &str,
) -> Result<Value, (i32, String)> {
    let label = label.trim();
    let target = target.trim();
    if label.is_empty() || target.is_empty() {
        return Err((-32602, "label ve target zorunludur".to_string()));
    }
    if PolicyEngine::is_secret_path(target) {
        return Err((-32003, format!("Gizli dizin anlık görüntüsü engellendi: {target}")));
    }
    let decision = policy.evaluate("system.snapshot.create", target, None);
    if !decision.allowed {
        return Err((-32003, format!("Politika engeli: {}", decision.reason)));
    }
    let Some(script) = resolve_snapshot_script() else {
        return Err((-32000, "aether-snapshot.sh bulunamadı".to_string()));
    };
    let out = Command::new(script)
        .args(["--create", label, target])
        .output()
        .map_err(|e| (-32603, format!("aether-snapshot.sh başlatılamadı: {e}")))?;
    if out.status.success() {
        let meta: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| json!({}));
        Ok(json!({
            "ok": true,
            "snapshot": meta,
            "summary": format!("Anlık görüntü oluşturuldu: {target}")
        }))
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Ok(json!({
            "ok": false,
            "summary": format!("Anlık görüntü oluşturulamadı: {stderr}")
        }))
    }
}

pub fn restore_snapshot_blocking(
    policy: &PolicyEngine,
    snapshot_id: &str,
) -> Result<Value, (i32, String)> {
    let id = snapshot_id.trim();
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.') {
        return Err((-32602, format!("Geçersiz anlık görüntü kimliği: '{id}'")));
    }
    let decision = policy.evaluate("system.snapshot.restore", id, None);
    if !decision.allowed {
        return Err((-32003, format!("Politika engeli: {}", decision.reason)));
    }
    let Some(script) = resolve_snapshot_script() else {
        return Err((-32000, "aether-snapshot.sh bulunamadı".to_string()));
    };
    let out = Command::new(script)
        .args(["--restore", id])
        .output()
        .map_err(|e| (-32603, format!("aether-snapshot.sh başlatılamadı: {e}")))?;
    if out.status.success() {
        let res: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| json!({"ok": true}));
        Ok(res)
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Ok(json!({
            "ok": false,
            "summary": format!("Geri yükleme başarısız: {stderr}")
        }))
    }
}

/// Minimal dependency-free standard RFC 4648 base64 encoder.
pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(b2 & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Probes active local or cloud OpenAI-compatible LLM endpoint with a real HTTP request.
pub async fn test_llm_endpoint(cfg: &RuntimeConfig) -> Value {
    let (endpoint, api_key) = if !cfg.local_llm_url.trim().is_empty() {
        (cfg.local_llm_url.trim().to_string(), None)
    } else if !cfg.air_gapped_mode {
        match cfg.cloud_llm_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(url) => (url.to_string(), cfg.cloud_api_key.clone()),
            None => {
                return json!({
                    "ok": false,
                    "endpoint": "",
                    "latency_ms": 0,
                    "message": "Yapılandırılmış bir LLM uç noktası yok."
                });
            }
        }
    } else {
        return json!({
            "ok": false,
            "endpoint": "",
            "latency_ms": 0,
            "message": "Air-gapped modda yerel LLM URL'si boş."
        });
    };

    let models_url = if let Some(prefix) = endpoint.strip_suffix("/chat/completions") {
        format!("{prefix}/models")
    } else {
        endpoint.clone()
    };

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .build()
    {
        Ok(c) => c,
        Err(err) => {
            return json!({
                "ok": false,
                "endpoint": endpoint,
                "latency_ms": 0,
                "message": format!("HTTP istemcisi başlatılamadı: {err}")
            });
        }
    };

    let started = Instant::now();
    let mut req = client.get(&models_url);
    if let Some(ref key) = api_key
        && !key.trim().is_empty()
    {
        req = req.bearer_auth(key.trim());
    }

    match req.send().await {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let latency_ms = started.elapsed().as_millis() as u64;
            let ok = resp.status().is_success();
            let body_text = resp.text().await.unwrap_or_default();
            let model_count = serde_json::from_str::<Value>(&body_text)
                .ok()
                .and_then(|v| v.get("data").and_then(|d| d.as_array()).map(|a| a.len()));
            let message = if ok {
                match model_count {
                    Some(n) => format!("Bağlantı başarılı ({latency_ms} ms, {n} model hazır)."),
                    None => format!("Bağlantı başarılı (HTTP {status}, {latency_ms} ms)."),
                }
            } else {
                format!("Uç nokta HTTP {status} döndürdü ({latency_ms} ms).")
            };
            json!({
                "ok": ok,
                "endpoint": endpoint,
                "status_code": status,
                "latency_ms": latency_ms,
                "message": message,
            })
        }
        Err(err) => {
            let latency_ms = started.elapsed().as_millis() as u64;
            json!({
                "ok": false,
                "endpoint": endpoint,
                "latency_ms": latency_ms,
                "message": format!("Bağlanılamadı: {err}")
            })
        }
    }
}

/// Captures the live Wayland display with `grim` and analyzes it via OpenAI-compatible Vision LLM
/// when an endpoint is reachable; reports honest capture metadata when no Vision LLM is available.
pub async fn analyze_screen(
    policy: &PolicyEngine,
    cfg: &RuntimeConfig,
    prompt: &str,
) -> Result<Value, (i32, String)> {
    let decision = policy.evaluate("screen.capture_context", SCREEN_CAPTURE_PATH, None);
    if !decision.allowed {
        return Err((-32003, format!("Ekran yakalama reddedildi: {}", decision.reason)));
    }

    let grim_out = tokio::task::spawn_blocking(|| {
        Command::new("grim").arg(SCREEN_CAPTURE_PATH).output()
    })
    .await
    .map_err(|e| (-32603, format!("grim görevi başarısız: {e}")))?;

    match grim_out {
        Ok(out) if out.status.success() => {}
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Ok(json!({
                "ok": false,
                "image_path": SCREEN_CAPTURE_PATH,
                "used_vision_llm": false,
                "summary": format!("Ekran görüntüsü alınamadı (grim): {stderr}")
            }));
        }
        Err(err) => {
            return Ok(json!({
                "ok": false,
                "image_path": SCREEN_CAPTURE_PATH,
                "used_vision_llm": false,
                "summary": format!("grim çalıştırılamadı: {err}")
            }));
        }
    }

    let bytes = tokio::fs::read(SCREEN_CAPTURE_PATH)
        .await
        .map_err(|e| (-32603, format!("Yakalanan ekran dosyası okunamadı: {e}")))?;
    let size_bytes = bytes.len();

    let (endpoint, model, api_key) = if !cfg.air_gapped_mode
        && cfg
            .cloud_llm_url
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
    {
        (
            cfg.cloud_llm_url.clone().unwrap_or_default(),
            std::env::var("AIOS_CLOUD_LLM_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_string()),
            cfg.cloud_api_key.clone(),
        )
    } else if !cfg.local_llm_url.trim().is_empty() {
        (
            cfg.local_llm_url.trim().to_string(),
            if cfg.local_llm_model.trim().is_empty() {
                "llava".to_string()
            } else {
                cfg.local_llm_model.trim().to_string()
            },
            None,
        )
    } else {
        return Ok(json!({
            "ok": true,
            "image_path": SCREEN_CAPTURE_PATH,
            "size_bytes": size_bytes,
            "used_vision_llm": false,
            "summary": format!(
                "Ekran görüntüsü yakalandı ({} KB -> {}). Görsel analiz için Ayarlar'dan bir Vision LLM bağlayın.",
                size_bytes / 1024,
                SCREEN_CAPTURE_PATH
            )
        }));
    };

    if bytes.len() > MAX_VISION_IMAGE_BYTES {
        return Ok(json!({
            "ok": true,
            "image_path": SCREEN_CAPTURE_PATH,
            "size_bytes": size_bytes,
            "used_vision_llm": false,
            "summary": format!("Ekran yakalandı ({} KB), ancak Vision limiti (4 MB) aşıldı.", size_bytes / 1024)
        }));
    }

    let b64 = encode_base64(&bytes);
    let data_url = format!("data:image/png;base64,{b64}");
    let user_prompt = if prompt.trim().is_empty() {
        "Ekranda ne göründüğünü kısaca Türkçe özetle; varsa hata mesajlarını ve çözüm önerisini belirt."
    } else {
        prompt.trim()
    };

    let payload = json!({
        "model": model,
        "messages": [
            {
                "role": "user",
                "content": [
                    { "type": "text", "text": user_prompt },
                    { "type": "image_url", "image_url": { "url": data_url } }
                ]
            }
        ],
        "max_tokens": 400
    });

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| (-32603, e.to_string()))?;

    let mut req = client.post(&endpoint).json(&payload);
    if let Some(ref key) = api_key
        && !key.trim().is_empty()
    {
        req = req.bearer_auth(key.trim());
    }

    match req.send().await {
        Ok(resp) if resp.status().is_success() => {
            let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
            let text = body
                .pointer("/choices/0/message/content")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            Ok(json!({
                "ok": true,
                "image_path": SCREEN_CAPTURE_PATH,
                "size_bytes": size_bytes,
                "used_vision_llm": !text.is_empty(),
                "analysis": text,
                "summary": if text.is_empty() {
                    format!("Ekran yakalandı ({} KB), model metin yanıtı döndürmedi.", size_bytes / 1024)
                } else {
                    text.clone()
                }
            }))
        }
        Ok(resp) => {
            let status = resp.status().as_u16();
            Ok(json!({
                "ok": true,
                "image_path": SCREEN_CAPTURE_PATH,
                "size_bytes": size_bytes,
                "used_vision_llm": false,
                "summary": format!(
                    "Ekran yakalandı ({} KB -> {}). Vision LLM HTTP {status} döndürdü.",
                    size_bytes / 1024,
                    SCREEN_CAPTURE_PATH
                )
            }))
        }
        Err(err) => Ok(json!({
            "ok": true,
            "image_path": SCREEN_CAPTURE_PATH,
            "size_bytes": size_bytes,
            "used_vision_llm": false,
            "summary": format!(
                "Ekran yakalandı ({} KB -> {}). Vision LLM bağlantısı kurulamadı: {err}",
                size_bytes / 1024,
                SCREEN_CAPTURE_PATH
            )
        })),
    }
}

/// Discovers actually installed desktop & AI apps on the system (zero fake/uninstalled apps).
pub fn list_installed_apps_blocking() -> Value {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/aios".to_string());
    let local_bin = format!("{home}/.local/bin");
    let path_env = std::env::var("PATH").unwrap_or_else(|_| "/usr/local/bin:/usr/bin:/bin".to_string());
    let search_dirs: Vec<String> = std::iter::once(local_bin)
        .chain(path_env.split(':').map(ToString::to_string))
        .collect();

    let exists_bin = |bin: &str| -> bool {
        search_dirs
            .iter()
            .any(|dir| Path::new(dir).join(bin).is_file())
    };

    let candidates: &[(&str, &str, &str, &str, &str)] = &[
        ("ghostty", "Ghostty", "terminal", "ghostty", "gui"),
        ("foot", "Foot Terminal", "terminal", "foot", "gui"),
        ("zed", "Zed AI Editör", "editor", "zed", "gui"),
        ("code", "VS Code", "editor", "code", "gui"),
        ("zen-browser", "Zen Browser", "browser", "zen-browser", "gui"),
        ("google-chrome", "Google Chrome", "browser", "google-chrome", "gui"),
        ("evince", "Evince PDF", "docs", "evince", "gui"),
        ("yazi", "Yazi Dosyalar", "files", "yazi", "tui"),
        ("lm-studio", "LM Studio", "ai", "lm-studio", "gui"),
        ("jan", "Jan AI", "ai", "jan", "gui"),
        ("anything-llm", "AnythingLLM", "ai", "anything-llm", "gui"),
        ("remmina", "Remmina", "system", "remmina", "gui"),
        ("gparted", "GParted", "system", "gparted", "gui"),
        ("ghex", "GHex", "dev", "ghex", "gui"),
        ("ollama", "Ollama", "ai-cli", "ollama", "cli"),
        ("claude", "Claude Code", "ai-cli", "claude", "cli"),
        ("opencode", "OpenCode", "ai-cli", "opencode", "cli"),
        ("codex", "Codex CLI", "ai-cli", "codex", "cli"),
        ("goose", "Goose Agent", "ai-cli", "goose", "cli"),
        ("screenpipe", "Screenpipe", "ai-cli", "screenpipe", "cli"),
        ("n8n", "n8n Studio", "ai-cli", "n8n", "cli"),
        ("herdr", "Herdr", "ai-cli", "herdr", "cli"),
    ];

    let mut apps = Vec::new();
    for &(bin, name, category, launch_id, kind) in candidates {
        if exists_bin(bin) {
            apps.push(json!({
                "id": bin,
                "name": name,
                "category": category,
                "launch_id": launch_id,
                "kind": kind,
            }));
        }
    }
    json!({ "ok": true, "apps": apps })
}

/// Lists real directory entries safely for the Light Liquid Glass File Explorer,
/// strictly blocking secret paths via `PolicyEngine::is_secret_path`.
pub fn fs_list_blocking(raw_path: Option<&str>) -> Result<Value, (i32, String)> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/aios".to_string());
    let requested = raw_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s == "~" {
                home.clone()
            } else if let Some(rest) = s.strip_prefix("~/") {
                format!("{home}/{rest}")
            } else {
                s.to_string()
            }
        })
        .unwrap_or_else(|| home.clone());

    if PolicyEngine::is_secret_path(&requested) {
        return Err((-32003, format!("Gizli dizin erişimi engellendi: {requested}")));
    }

    let path = std::path::PathBuf::from(&requested);
    if !path.is_dir() {
        return Err((-32602, format!("Dizin bulunamadı: {requested}")));
    }

    let mut entries = Vec::new();
    let rd = std::fs::read_dir(&path)
        .map_err(|e| (-32000, format!("Dizin okunamadı ({requested}): {e}")))?;

    for item in rd.flatten() {
        let entry_path = item.path();
        let entry_str = entry_path.to_string_lossy().to_string();
        if PolicyEngine::is_secret_path(&entry_str) {
            continue;
        }
        let Some(name) = item.file_name().to_str().map(ToString::to_string) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let meta = item.metadata().ok();
        let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified_at = meta
            .and_then(|m| m.modified().ok())
            .map(|t| chrono::DateTime::<Utc>::from(t).to_rfc3339())
            .unwrap_or_default();
        entries.push(json!({
            "name": name,
            "path": entry_str,
            "is_dir": is_dir,
            "size_bytes": size_bytes,
            "modified_at": modified_at,
        }));
    }

    entries.sort_by(|a, b| {
        let ad = a["is_dir"].as_bool().unwrap_or(false);
        let bd = b["is_dir"].as_bool().unwrap_or(false);
        bd.cmp(&ad).then_with(|| {
            a["name"]
                .as_str()
                .unwrap_or("")
                .to_lowercase()
                .cmp(&b["name"].as_str().unwrap_or("").to_lowercase())
        })
    });

    let parent = path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .filter(|p| !PolicyEngine::is_secret_path(p));

    Ok(json!({
        "ok": true,
        "path": path.to_string_lossy(),
        "home": home,
        "parent": parent,
        "entries": entries,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_nmcli_wifi_list_deduplicates_and_sorts_connected_first() {
        let sample = "\
 :OfficeNet:55:WPA2\n\
*:Home\\:5G:78:WPA2 WPA3\n\
 :OfficeNet:82:WPA2\n\
 :CafeOpen:40:--\n\
 : :90:WPA2\n";
        let nets = parse_nmcli_wifi_list(sample);
        assert_eq!(nets.len(), 3);
        assert_eq!(nets[0].ssid, "Home:5G");
        assert!(nets[0].in_use);
        assert_eq!(nets[1].ssid, "OfficeNet");
        assert_eq!(nets[1].signal, 82);
        assert_eq!(nets[2].ssid, "CafeOpen");
        assert_eq!(nets[2].security, "Açık");
    }

    #[test]
    fn base64_encoder_matches_rfc4648_vectors() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn job_tracker_tracks_active_and_completed_jobs() {
        let tracker = JobTracker::new();
        let id = tracker.start_job("pkg_install", "2 paket kuruluyor");
        assert_eq!(tracker.active_count(), 1);
        tracker.finish_job(&id, true, "Tamamlandı");
        assert_eq!(tracker.active_count(), 0);
        let jobs = tracker.list();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].status, "completed");
        assert_eq!(jobs[0].summary.as_deref(), Some("Tamamlandı"));
    }

    #[test]
    fn wifi_connect_rejects_flag_injection_ssids() {
        let policy = PolicyEngine::new("test-secret", None);
        let err = wifi_connect_blocking(&policy, "--help", None).unwrap_err();
        assert_eq!(err.0, -32602);
    }
}
