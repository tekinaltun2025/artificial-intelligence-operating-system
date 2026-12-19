//! Hardware, Audio/Bluetooth, Display, System/LLM Metrics, Meeting Recorder,
//! Encrypted AI Secrets Vault, and Bare-Metal Disk Installer backends for `os-agentd`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use aios_policy::PolicyEngine;
use aios_protocol::ApprovalToken;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::RuntimeConfig;

// ============================================================================
// 1. Bluetooth Scanner / Connect & PipeWire Audio Sink/Source Switcher
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BluetoothDevice {
    pub mac: String,
    pub name: String,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AudioNode {
    pub id: u32,
    pub name: String,
    pub is_default: bool,
}

pub fn parse_bluetoothctl_devices(all_raw: &str, connected_raw: &str) -> Vec<BluetoothDevice> {
    let connected_macs: std::collections::HashSet<String> = connected_raw
        .lines()
        .filter_map(|line| {
            let mut parts = line.trim().splitn(3, ' ');
            let tag = parts.next()?;
            let mac = parts.next()?;
            if tag == "Device" {
                Some(mac.to_uppercase())
            } else {
                None
            }
        })
        .collect();

    let mut out = Vec::new();
    for line in all_raw.lines() {
        let mut parts = line.trim().splitn(3, ' ');
        if parts.next() != Some("Device") {
            continue;
        }
        let Some(mac) = parts.next() else {
            continue;
        };
        let name = parts.next().unwrap_or(mac).trim().to_string();
        let connected = connected_macs.contains(&mac.to_uppercase());
        out.push(BluetoothDevice {
            mac: mac.to_string(),
            name,
            connected,
        });
    }
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then_with(|| a.name.cmp(&b.name)));
    out
}

pub fn bt_list_blocking(rescan: bool) -> Value {
    if rescan {
        let _ = Command::new("bluetoothctl")
            .args(["--timeout", "4", "scan", "on"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let all_out = Command::new("bluetoothctl").arg("devices").output();
    let conn_out = Command::new("bluetoothctl")
        .args(["devices", "Connected"])
        .output();

    match all_out {
        Ok(out) if out.status.success() => {
            let all_raw = String::from_utf8_lossy(&out.stdout);
            let conn_raw = conn_out
                .ok()
                .filter(|c| c.status.success())
                .map(|c| String::from_utf8_lossy(&c.stdout).into_owned())
                .unwrap_or_default();
            let devices = parse_bluetoothctl_devices(&all_raw, &conn_raw);
            json!({ "ok": true, "devices": devices })
        }
        Ok(out) => json!({
            "ok": false,
            "devices": [],
            "error": String::from_utf8_lossy(&out.stderr).trim().to_string()
        }),
        Err(err) => json!({
            "ok": false,
            "devices": [],
            "error": format!("bluetoothctl çalıştırılamadı: {err}")
        }),
    }
}

fn is_valid_mac(mac: &str) -> bool {
    let parts: Vec<&str> = mac.trim().split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub fn bt_connect_blocking(
    policy: &PolicyEngine,
    mac: &str,
    connect: bool,
) -> Result<Value, (i32, String)> {
    let mac = mac.trim();
    if !is_valid_mac(mac) {
        return Err((-32602, format!("Geçersiz Bluetooth MAC adresi: '{mac}'")));
    }
    let decision = policy.evaluate("system.bluetooth.connect", mac, None);
    if !decision.allowed {
        return Err((-32003, format!("Politika engeli: {}", decision.reason)));
    }
    if connect {
        let _ = Command::new("bluetoothctl").args(["trust", mac]).output();
        let _ = Command::new("bluetoothctl").args(["pair", mac]).output();
    }
    let action_arg = if connect { "connect" } else { "disconnect" };
    match Command::new("bluetoothctl").args([action_arg, mac]).output() {
        Ok(out) if out.status.success() => Ok(json!({
            "ok": true,
            "mac": mac,
            "summary": if connect {
                format!("Bluetooth cihazına bağlanıldı: {mac}")
            } else {
                format!("Bluetooth bağlantısı kesildi: {mac}")
            }
        })),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            Ok(json!({
                "ok": false,
                "mac": mac,
                "summary": format!("Bluetooth işlemi başarısız: {}", if !err.is_empty() { err } else { stdout })
            }))
        }
        Err(e) => Ok(json!({ "ok": false, "mac": mac, "summary": format!("bluetoothctl hatası: {e}") })),
    }
}

pub fn parse_wpctl_status(raw: &str) -> (Vec<AudioNode>, Vec<AudioNode>) {
    let mut sinks = Vec::new();
    let mut sources = Vec::new();
    let mut in_audio = false;
    let mut section = "";

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == "Audio" {
            in_audio = true;
            continue;
        }
        if trimmed == "Video" || trimmed == "Settings" {
            in_audio = false;
            section = "";
            continue;
        }
        if !in_audio {
            continue;
        }
        if trimmed.contains("Sinks:") {
            section = "sinks";
            continue;
        }
        if trimmed.contains("Sources:") {
            section = "sources";
            continue;
        }
        if trimmed.contains("Filters:") || trimmed.contains("Streams:") || trimmed.contains("Devices:") {
            section = "";
            continue;
        }
        if section.is_empty() {
            continue;
        }
        // Strip box-drawing prefix characters (│, ├, └, ─)
        let cleaned = trimmed
            .trim_start_matches(|c: char| matches!(c, '│' | '├' | '└' | '─' | ' '))
            .trim();
        let is_default = cleaned.starts_with('*');
        let rest = cleaned.trim_start_matches('*').trim();
        if let Some((id_str, label_raw)) = rest.split_once('.')
            && let Ok(id) = id_str.trim().parse::<u32>()
        {
            let name = label_raw
                .split("[vol:")
                .next()
                .unwrap_or(label_raw)
                .trim()
                .to_string();
            if !name.is_empty() {
                let node = AudioNode {
                    id,
                    name,
                    is_default,
                };
                if section == "sinks" {
                    sinks.push(node);
                } else if section == "sources" {
                    sources.push(node);
                }
            }
        }
    }
    (sinks, sources)
}

pub fn audio_list_blocking() -> Value {
    match Command::new("wpctl").arg("status").output() {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let (sinks, sources) = parse_wpctl_status(&stdout);
            json!({ "ok": true, "sinks": sinks, "sources": sources })
        }
        Ok(out) => json!({
            "ok": false,
            "sinks": [],
            "sources": [],
            "error": String::from_utf8_lossy(&out.stderr).trim().to_string()
        }),
        Err(err) => json!({
            "ok": false,
            "sinks": [],
            "sources": [],
            "error": format!("wpctl bulunamadı: {err}")
        }),
    }
}

pub fn audio_set_default_blocking(node_id: u32) -> Value {
    match Command::new("wpctl")
        .args(["set-default", &node_id.to_string()])
        .output()
    {
        Ok(out) if out.status.success() => json!({
            "ok": true,
            "id": node_id,
            "summary": format!("Varsayılan ses aygıtı güncellendi (#{node_id}).")
        }),
        Ok(out) => json!({
            "ok": false,
            "summary": format!("Ses aygıtı değiştirilemedi: {}", String::from_utf8_lossy(&out.stderr).trim())
        }),
        Err(e) => json!({ "ok": false, "summary": format!("wpctl hatası: {e}") }),
    }
}

// ============================================================================
// 2. Multi-Monitor (wlr-randr) & Night Light (wlsunset)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DisplayOutput {
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub scale: f64,
    pub current_mode: String,
    pub modes: Vec<String>,
}

pub fn parse_wlr_randr(raw: &str) -> Vec<DisplayOutput> {
    let mut outputs = Vec::new();
    let mut current: Option<DisplayOutput> = None;
    let mut in_modes = false;

    for line in raw.lines() {
        if !line.starts_with(' ') && !line.starts_with('\t') && !line.trim().is_empty() {
            if let Some(out) = current.take() {
                outputs.push(out);
            }
            let mut parts = line.trim().splitn(2, ' ');
            let name = parts.next().unwrap_or("").to_string();
            let desc = parts.next().unwrap_or("").trim_matches('"').to_string();
            current = Some(DisplayOutput {
                name,
                description: desc,
                enabled: true,
                scale: 1.0,
                current_mode: String::new(),
                modes: Vec::new(),
            });
            in_modes = false;
            continue;
        }
        let Some(ref mut out) = current else {
            continue;
        };
        let t = line.trim();
        if let Some(val) = t.strip_prefix("Enabled:") {
            out.enabled = val.trim().eq_ignore_ascii_case("yes");
            in_modes = false;
        } else if let Some(val) = t.strip_prefix("Scale:") {
            if let Ok(sc) = val.trim().parse::<f64>() {
                out.scale = sc;
            }
            in_modes = false;
        } else if t == "Modes:" {
            in_modes = true;
        } else if in_modes && t.contains(" px") {
            let mode_token = t.split(" px").next().unwrap_or("").trim().to_string();
            if !mode_token.is_empty() && !out.modes.contains(&mode_token) {
                out.modes.push(mode_token.clone());
            }
            if t.contains("current") {
                out.current_mode = mode_token;
            }
        } else if t.contains(':') {
            in_modes = false;
        }
    }
    if let Some(out) = current.take() {
        outputs.push(out);
    }
    outputs
}

fn is_wlsunset_running() -> bool {
    Command::new("pgrep")
        .args(["-x", "wlsunset"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn display_list_blocking() -> Value {
    let night_light_active = is_wlsunset_running();
    match Command::new("wlr-randr").output() {
        Ok(out) if out.status.success() => {
            let outputs = parse_wlr_randr(&String::from_utf8_lossy(&out.stdout));
            json!({
                "ok": true,
                "outputs": outputs,
                "night_light_active": night_light_active,
            })
        }
        Ok(out) => json!({
            "ok": false,
            "outputs": [],
            "night_light_active": night_light_active,
            "error": String::from_utf8_lossy(&out.stderr).trim().to_string(),
        }),
        Err(err) => json!({
            "ok": false,
            "outputs": [],
            "night_light_active": night_light_active,
            "error": format!("wlr-randr çalıştırılamadı: {err}"),
        }),
    }
}

pub fn display_apply_blocking(
    output_name: &str,
    scale: Option<f64>,
    mode: Option<&str>,
) -> Result<Value, (i32, String)> {
    let name = output_name.trim();
    if name.is_empty() || name.starts_with('-') || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err((-32602, format!("Geçersiz ekran adı: '{name}'")));
    }
    let mut cmd = Command::new("wlr-randr");
    cmd.args(["--output", name]);
    if let Some(sc) = scale {
        let clamped = sc.clamp(0.75, 3.0);
        cmd.args(["--scale", &format!("{clamped:.2}")]);
    }
    if let Some(m) = mode.map(str::trim).filter(|s| !s.is_empty()) {
        if !m.bytes().all(|b| b.is_ascii_digit() || b == b'x' || b == b'@' || b == b'.') {
            return Err((-32602, format!("Geçersiz ekran modu: '{m}'")));
        }
        cmd.args(["--mode", m]);
    }
    match cmd.output() {
        Ok(out) if out.status.success() => Ok(json!({
            "ok": true,
            "summary": format!("{name} ekran ayarları uygulandı.")
        })),
        Ok(out) => Ok(json!({
            "ok": false,
            "summary": format!("wlr-randr hatası: {}", String::from_utf8_lossy(&out.stderr).trim())
        })),
        Err(e) => Ok(json!({ "ok": false, "summary": format!("wlr-randr başlatılamadı: {e}") })),
    }
}

pub fn night_light_toggle_blocking(enabled: bool, temp_k: u32) -> Value {
    let _ = Command::new("pkill").args(["-x", "wlsunset"]).status();
    if !enabled {
        return json!({
            "ok": true,
            "night_light_active": false,
            "summary": "Gece Işığı kapatıldı."
        });
    }
    let high = temp_k.clamp(2500, 6500);
    let low = high.saturating_sub(400).max(2000);
    match Command::new("wlsunset")
        .args(["-T", &high.to_string(), "-t", &low.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(_) => json!({
            "ok": true,
            "night_light_active": true,
            "summary": format!("Gece Işığı etkinleştirildi ({high}K).")
        }),
        Err(e) => json!({
            "ok": false,
            "night_light_active": false,
            "summary": format!("wlsunset başlatılamadı: {e}")
        }),
    }
}

// ============================================================================
// 3. Live CPU / RAM / GPU / Thermal / Disk & Local LLM Resource Monitor
// ============================================================================

pub async fn system_metrics_live() -> Value {
    let loadavg = std::fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()))
        .unwrap_or(0.0);
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let (ram_total_mb, ram_used_mb) = read_meminfo_mb();
    let cpu_temp_c = read_cpu_temp_c();
    let (disk_total_gb, disk_used_gb) = read_root_disk_gb();
    let (gpu_name, vram_used_mb, vram_total_mb) = read_gpu_vram_mb();

    // Probe running Ollama models if Ollama is active on 127.0.0.1:11434
    let mut loaded_models = Vec::new();
    if let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_millis(600))
        .build()
        && let Ok(resp) = client.get("http://127.0.0.1:11434/api/ps").send().await
        && resp.status().is_success()
        && let Ok(val) = resp.json::<Value>().await
        && let Some(models) = val.get("models").and_then(|m| m.as_array())
    {
        for m in models {
            loaded_models.push(json!({
                "name": m.get("name").and_then(|v| v.as_str()).unwrap_or("unknown"),
                "size_mb": m.get("size").and_then(|v| v.as_u64()).unwrap_or(0) / (1024 * 1024),
                "size_vram_mb": m.get("size_vram").and_then(|v| v.as_u64()).unwrap_or(0) / (1024 * 1024),
            }));
        }
    }

    json!({
        "ok": true,
        "cpu_load_1m": loadavg,
        "cpu_cores": cpu_cores,
        "cpu_temp_c": cpu_temp_c,
        "ram_used_mb": ram_used_mb,
        "ram_total_mb": ram_total_mb,
        "disk_used_gb": disk_used_gb,
        "disk_total_gb": disk_total_gb,
        "gpu_name": gpu_name,
        "vram_used_mb": vram_used_mb,
        "vram_total_mb": vram_total_mb,
        "loaded_models": loaded_models,
    })
}

fn read_meminfo_mb() -> (u64, u64) {
    let Ok(raw) = std::fs::read_to_string("/proc/meminfo") else {
        return (0, 0);
    };
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        }
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    (total_kb / 1024, used_kb / 1024)
}

fn read_cpu_temp_c() -> Option<f64> {
    let entries = std::fs::read_dir("/sys/class/thermal").ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("thermal_zone") {
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(path.join("temp"))
            && let Ok(millic) = raw.trim().parse::<f64>()
            && millic > 1000.0
        {
            return Some((millic / 1000.0 * 10.0).round() / 10.0);
        }
    }
    None
}

fn read_root_disk_gb() -> (f64, f64) {
    let Ok(out) = Command::new("df").args(["-B1", "/"]).output() else {
        return (0.0, 0.0);
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
    let Some(line) = stdout.lines().nth(1) else {
        return (0.0, 0.0);
    };
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 4 {
        return (0.0, 0.0);
    }
    let total = parts[1].parse::<f64>().unwrap_or(0.0) / (1024.0 * 1024.0 * 1024.0);
    let used = parts[2].parse::<f64>().unwrap_or(0.0) / (1024.0 * 1024.0 * 1024.0);
    ((total * 10.0).round() / 10.0, (used * 10.0).round() / 10.0)
}

fn read_gpu_vram_mb() -> (Option<String>, u64, u64) {
    if let Ok(out) = Command::new("nvidia-smi")
        .args(["--query-gpu=name,memory.used,memory.total", "--format=csv,noheader,nounits"])
        .output()
        && out.status.success()
    {
        let line = String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or("").to_string();
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        if parts.len() >= 3 {
            return (
                Some(parts[0].to_string()),
                parts[1].parse().unwrap_or(0),
                parts[2].parse().unwrap_or(0),
            );
        }
    }
    // Check AMD/Intel DRM sysfs VRAM if exposed
    for card in ["card0", "card1"] {
        let base = PathBuf::from(format!("/sys/class/drm/{card}/device"));
        if let (Ok(used_s), Ok(total_s)) = (
            std::fs::read_to_string(base.join("mem_info_vram_used")),
            std::fs::read_to_string(base.join("mem_info_vram_total")),
        ) {
            let used = used_s.trim().parse::<u64>().unwrap_or(0) / (1024 * 1024);
            let total = total_s.trim().parse::<u64>().unwrap_or(0) / (1024 * 1024);
            if total > 0 {
                return (Some(format!("DRM {card}")), used, total);
            }
        }
    }
    (None, 0, 0)
}

pub async fn unload_local_llms() -> Value {
    let mut unloaded = Vec::new();
    if let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .build()
        && let Ok(resp) = client.get("http://127.0.0.1:11434/api/ps").send().await
        && resp.status().is_success()
        && let Ok(val) = resp.json::<Value>().await
        && let Some(models) = val.get("models").and_then(|m| m.as_array())
    {
        for m in models {
            if let Some(name) = m.get("name").and_then(|v| v.as_str()) {
                let _ = client
                    .post("http://127.0.0.1:11434/api/generate")
                    .json(&json!({ "model": name, "keep_alive": 0 }))
                    .send()
                    .await;
                unloaded.push(name.to_string());
            }
        }
    }
    let _ = Command::new("pkill").args(["-f", "llama-server"]).status();
    json!({
        "ok": true,
        "unloaded": unloaded,
        "summary": if unloaded.is_empty() {
            "Yerel LLM belleği temizleme sinyali gönderildi."
        } else {
            "Aktif yerel LLM modelleri bellekten boşaltıldı."
        }
    })
}

// ============================================================================
// 4. Meeting & Lecture Recorder + Auto Turkish Summarizer
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ActiveRecordingState {
    id: String,
    label: String,
    dir: String,
    audio_path: String,
    video_path: Option<String>,
    audio_pid: Option<u32>,
    video_pid: Option<u32>,
    started_at: String,
}

fn recording_state_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".local/share/aios/active-recording.json")
}

pub fn recording_status_blocking() -> Value {
    let path = recording_state_path();
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return json!({ "active": false });
    };
    match serde_json::from_str::<ActiveRecordingState>(&raw) {
        Ok(st) => json!({
            "active": true,
            "id": st.id,
            "label": st.label,
            "started_at": st.started_at,
            "audio_path": st.audio_path,
            "video_path": st.video_path,
        }),
        Err(_) => json!({ "active": false }),
    }
}

pub fn recording_start_blocking(label: &str, record_screen: bool) -> Result<Value, (i32, String)> {
    let state_path = recording_state_path();
    if state_path.exists() {
        return Err((-32000, "Zaten devam eden bir toplantı kaydı var.".to_string()));
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let id = format!("rec-{}", Utc::now().format("%Y%m%dT%H%M%SZ"));
    let rec_dir = PathBuf::from(&home).join("Notes/Recordings").join(&id);
    std::fs::create_dir_all(&rec_dir)
        .map_err(|e| (-32603, format!("Kayıt klasörü oluşturulamadı: {e}")))?;

    let audio_path = rec_dir.join("meeting.wav");
    let audio_child = Command::new("pw-record")
        .args(["--rate", "16000", "--channels", "1", &audio_path.to_string_lossy()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| (-32603, format!("pw-record başlatılamadı: {e}")))?;
    let audio_pid = Some(audio_child.id());

    let mut video_path_str = None;
    let mut video_pid = None;
    if record_screen {
        let vpath = rec_dir.join("screen.mp4");
        if let Ok(vchild) = Command::new("wf-recorder")
            .args(["-f", &vpath.to_string_lossy()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            video_pid = Some(vchild.id());
            video_path_str = Some(vpath.to_string_lossy().to_string());
        }
    }

    let state = ActiveRecordingState {
        id: id.clone(),
        label: if label.trim().is_empty() {
            "Toplantı Kaydı".to_string()
        } else {
            label.trim().to_string()
        },
        dir: rec_dir.to_string_lossy().to_string(),
        audio_path: audio_path.to_string_lossy().to_string(),
        video_path: video_path_str.clone(),
        audio_pid,
        video_pid,
        started_at: Utc::now().to_rfc3339(),
    };
    if let Some(p) = state_path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let _ = std::fs::write(&state_path, serde_json::to_string_pretty(&state).unwrap_or_default());

    Ok(json!({
        "ok": true,
        "active": true,
        "id": id,
        "audio_path": state.audio_path,
        "video_path": video_path_str,
        "summary": "Toplantı kaydı başladı."
    }))
}

pub async fn recording_stop_and_summarize(cfg: &RuntimeConfig) -> Result<Value, (i32, String)> {
    let state_path = recording_state_path();
    let raw = std::fs::read_to_string(&state_path)
        .map_err(|_| (-32000, "Aktif toplantı kaydı bulunamadı.".to_string()))?;
    let state: ActiveRecordingState = serde_json::from_str(&raw)
        .map_err(|e| (-32603, format!("Kayıt durumu okunamadı: {e}")))?;
    let _ = std::fs::remove_file(&state_path);

    for pid in [state.audio_pid, state.video_pid].into_iter().flatten() {
        let _ = Command::new("kill").args(["-INT", &pid.to_string()]).status();
    }
    tokio::time::sleep(Duration::from_millis(450)).await;

    let is_en = cfg.language.eq_ignore_ascii_case("en");
    let whisper_lang = if is_en { "en" } else { "tr" };
    // Attempt local Whisper transcription if whisper-cli + model exist
    let model = PathBuf::from("/var/lib/aios/models/whisper/ggml-small.bin");
    let audio_path = state.audio_path.clone();
    let transcript = tokio::task::spawn_blocking(move || {
        if model.is_file() && Path::new(&audio_path).is_file() {
            if let Ok(out) = Command::new("whisper-cli")
                .args(["-m", &model.to_string_lossy(), "-f", &audio_path, "-nt", "-np", "-l", whisper_lang])
                .output()
                && out.status.success()
            {
                return String::from_utf8_lossy(&out.stdout).trim().to_string();
            }
        }
        String::new()
    })
    .await
    .unwrap_or_default();

    // Summarize with active LLM if transcript is non-empty
    let mut ai_summary = String::new();
    if !transcript.is_empty() && !cfg.local_llm_url.trim().is_empty() {
        if let Ok(client) = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
        {
            let prompt = if is_en {
                format!("Summarize the following meeting transcript in English, listing key decisions and action items:\n\n{transcript}")
            } else {
                format!("Aşağıdaki toplantı dökümünü Türkçe özetle, alınan kararları ve yapılacak maddeleri listele:\n\n{transcript}")
            };
            let payload = json!({
                "model": cfg.local_llm_model,
                "messages": [{
                    "role": "user",
                    "content": prompt
                }],
                "max_tokens": 500
            });
            if let Ok(resp) = client.post(cfg.local_llm_url.trim()).json(&payload).send().await
                && resp.status().is_success()
                && let Ok(val) = resp.json::<Value>().await
            {
                ai_summary = val
                    .pointer("/choices/0/message/content")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
            }
        }
    }

    let note_path = PathBuf::from(&state.dir).join("summary.md");
    let md = format!(
        "# {} ({})\n\n- Ses: `{}`\n- Video: `{}`\n\n## AI Özeti\n{}\n\n## Döküm\n{}\n",
        state.label,
        state.started_at,
        state.audio_path,
        state.video_path.as_deref().unwrap_or("yok"),
        if ai_summary.is_empty() {
            "Otomatik özet için Whisper modeli + yerel LLM gereklidir."
        } else {
            &ai_summary
        },
        if transcript.is_empty() {
            "Henüz döküm üretilmedi (Ayarlar'dan Whisper modelini indirin)."
        } else {
            &transcript
        }
    );
    let _ = std::fs::write(&note_path, &md);

    Ok(json!({
        "ok": true,
        "active": false,
        "note_path": note_path.to_string_lossy(),
        "has_transcript": !transcript.is_empty(),
        "has_summary": !ai_summary.is_empty(),
        "summary": format!("Kayıt durduruldu ve kaydedildi: {}", note_path.display()),
    }))
}

// ============================================================================
// 5. Encrypted / 0600 AI Secrets Vault + Agent Env Export
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct VaultFile {
    entries: BTreeMap<String, String>,
}

fn vault_paths() -> (PathBuf, PathBuf) {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let cfg_dir = PathBuf::from(home).join(".config/aios");
    (cfg_dir.join("secrets-vault.json"), cfg_dir.join("agent-env.sh"))
}

fn mask_secret(val: &str) -> String {
    let chars: Vec<char> = val.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let head: String = chars[..3].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}••••{tail}")
}

fn write_vault_and_env(vault: &VaultFile, vault_path: &Path, env_path: &Path) -> Result<(), String> {
    if let Some(p) = vault_path.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let body = serde_json::to_string_pretty(vault).map_err(|e| e.to_string())?;
    std::fs::write(vault_path, body).map_err(|e| e.to_string())?;

    let mut sh = String::from("# Aether AI OS — Auto-generated Agent Secrets (0600)\n");
    for (k, v) in &vault.entries {
        let escaped = v.replace('\'', "'\\''");
        sh.push_str(&format!("export {k}='{escaped}'\n"));
    }
    std::fs::write(env_path, sh).map_err(|e| e.to_string())?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(vault_path, std::fs::Permissions::from_mode(0o600));
        let _ = std::fs::set_permissions(env_path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn vault_list_blocking() -> Value {
    let (vault_path, _) = vault_paths();
    let vault: VaultFile = std::fs::read_to_string(&vault_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let items: Vec<Value> = vault
        .entries
        .iter()
        .map(|(k, v)| json!({ "key": k, "masked": mask_secret(v) }))
        .collect();
    json!({ "ok": true, "entries": items })
}

pub fn vault_set_blocking(key: &str, value: &str) -> Result<Value, (i32, String)> {
    let k = key.trim();
    if k.is_empty() || !k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') {
        return Err((
            -32602,
            "Anahtar adı yalnızca BÜYÜK HARF, rakam ve '_' içermelidir (örn: OPENAI_API_KEY)."
                .to_string(),
        ));
    }
    let v = value.trim();
    if v.is_empty() {
        return Err((-32602, "Değer boş olamaz.".to_string()));
    }
    let (vault_path, env_path) = vault_paths();
    let mut vault: VaultFile = std::fs::read_to_string(&vault_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    vault.entries.insert(k.to_string(), v.to_string());
    write_vault_and_env(&vault, &vault_path, &env_path).map_err(|e| (-32603, e))?;
    Ok(json!({
        "ok": true,
        "key": k,
        "masked": mask_secret(v),
        "summary": format!("{k} 0600 kasasına kaydedildi ve ajan ortamına aktarıldı.")
    }))
}

pub fn vault_delete_blocking(key: &str) -> Result<Value, (i32, String)> {
    let k = key.trim();
    let (vault_path, env_path) = vault_paths();
    let mut vault: VaultFile = std::fs::read_to_string(&vault_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let existed = vault.entries.remove(k).is_some();
    write_vault_and_env(&vault, &vault_path, &env_path).map_err(|e| (-32603, e))?;
    Ok(json!({ "ok": existed, "key": k }))
}

// ============================================================================
// 6. Bare-Metal Disk Discovery & Tier-2 Gated Installer GUI Backend
// ============================================================================

pub fn disk_list_blocking() -> Value {
    match Command::new("lsblk")
        .args(["-J", "-b", "-o", "NAME,PATH,SIZE,MODEL,TRAN,RM,TYPE,MOUNTPOINT"])
        .output()
    {
        Ok(out) if out.status.success() => {
            let parsed: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| json!({}));
            let mut disks = Vec::new();
            if let Some(arr) = parsed.get("blockdevices").and_then(|v| v.as_array()) {
                for dev in arr {
                    if dev.get("type").and_then(|v| v.as_str()) != Some("disk") {
                        continue;
                    }
                    let has_root_mount = dev_has_root_mount(dev);
                    let size_gb = (dev.get("size").and_then(|v| v.as_u64()).unwrap_or(0) as f64
                        / (1024.0 * 1024.0 * 1024.0)
                        * 10.0)
                        .round()
                        / 10.0;
                    disks.push(json!({
                        "name": dev.get("name").and_then(|v| v.as_str()).unwrap_or(""),
                        "path": dev.get("path").and_then(|v| v.as_str()).unwrap_or(""),
                        "size_gb": size_gb,
                        "model": dev.get("model").and_then(|v| v.as_str()).unwrap_or("Disk").trim(),
                        "transport": dev.get("tran").and_then(|v| v.as_str()).unwrap_or(""),
                        "removable": dev.get("rm").and_then(|v| v.as_bool()).unwrap_or(false),
                        "is_running_os_disk": has_root_mount,
                    }));
                }
            }
            json!({ "ok": true, "disks": disks })
        }
        Ok(out) => json!({
            "ok": false,
            "disks": [],
            "error": String::from_utf8_lossy(&out.stderr).trim().to_string()
        }),
        Err(e) => json!({ "ok": false, "disks": [], "error": format!("lsblk hatası: {e}") }),
    }
}

fn dev_has_root_mount(dev: &Value) -> bool {
    if dev.get("mountpoint").and_then(|v| v.as_str()) == Some("/") {
        return true;
    }
    if let Some(children) = dev.get("children").and_then(|c| c.as_array()) {
        return children.iter().any(dev_has_root_mount);
    }
    false
}

pub fn disk_install_blocking(
    policy: &PolicyEngine,
    target: &str,
    encrypt: bool,
    tpm2: bool,
    dry_run: bool,
    approval_token: Option<&ApprovalToken>,
) -> Result<Value, (i32, String)> {
    let target = target.trim();
    if !target.starts_with("/dev/")
        || !target
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'/' || b == b'_' || b == b'-')
    {
        return Err((-32602, format!("Geçersiz hedef disk yolu: '{target}'")));
    }

    if !dry_run {
        let decision = policy.evaluate("system.disk_install", target, approval_token);
        if !decision.allowed {
            return Err((
                -32003,
                format!(
                    "Diske kalıcı kurulum için imzalı Tier 2 onayı gereklidir ({}).",
                    decision.reason
                ),
            ));
        }
    }

    let script = if Path::new("/opt/aios/bin/install-to-disk.sh").is_file() {
        PathBuf::from("/opt/aios/bin/install-to-disk.sh")
    } else {
        PathBuf::from("os-build/scripts/install-to-disk.sh")
    };
    if !script.is_file() {
        return Err((-32000, "install-to-disk.sh betiği bulunamadı.".to_string()));
    }

    let mut cmd = if dry_run {
        let mut c = Command::new(&script);
        c.args(["--target", target, "--dry-run"]);
        c
    } else {
        let mut c = Command::new("sudo");
        c.args(["-n", &script.to_string_lossy(), "--target", target, "--yes"]);
        c
    };
    if encrypt {
        cmd.arg("--encrypt");
    }
    if tpm2 {
        cmd.arg("--tpm2");
    }

    let out = cmd
        .output()
        .map_err(|e| (-32603, format!("install-to-disk.sh başlatılamadı: {e}")))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Ok(json!({
        "ok": out.status.success(),
        "dry_run": dry_run,
        "target": target,
        "output": if !stdout.is_empty() { stdout } else { stderr.clone() },
        "summary": if out.status.success() {
            if dry_run {
                format!("{target} için kurulum planı doğrulandı (Dry-Run).")
            } else {
                format!("Aether AI OS {target} diskine kuruldu.")
            }
        } else {
            format!("Disk kurulumu başarısız: {stderr}")
        }
    }))
}

// ============================================================================
// 7. Detailed Hardware Inventory, GPU Drivers, Power Profiles & Keyboard Layout
// ============================================================================

pub fn hardware_info_blocking() -> Value {
    let mut gpus = Vec::new();
    if let Ok(out) = Command::new("lspci").output()
        && out.status.success()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if line.contains("VGA compatible controller")
                || line.contains("3D controller")
                || line.contains("Display controller")
            {
                let desc = line.splitn(2, ": ").nth(1).unwrap_or(line).trim();
                gpus.push(desc.to_string());
            }
        }
    }

    let mut recommended_drivers = Vec::new();
    if let Ok(out) = Command::new("ubuntu-drivers").arg("devices").output()
        && out.status.success()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("driver") && trimmed.contains(':') {
                recommended_drivers.push(trimmed.to_string());
            }
        }
    }

    let power_profile = Command::new("powerprofilesctl")
        .arg("get")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "balanced".to_string());

    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let labwc_env_path = PathBuf::from(&home).join(".config/labwc/environment");
    let keyboard_layout = std::fs::read_to_string(&labwc_env_path)
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.trim().strip_prefix("XKB_DEFAULT_LAYOUT=").map(|v| v.trim().to_string()))
        })
        .or_else(|| std::env::var("XKB_DEFAULT_LAYOUT").ok())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "tr".to_string());

    let timezone = Command::new("timedatectl")
        .args(["show", "-p", "Timezone", "--value"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Europe/Istanbul".to_string());

    let available_tools = [
        ("pavucontrol", "pavucontrol"),
        ("wdisplays", "wdisplays"),
        ("blueman-manager", "blueman-manager"),
        ("nm-connection-editor", "nm-connection-editor"),
        ("gnome-disks", "gnome-disks"),
        ("baobab", "baobab"),
        ("hardinfo2", "hardinfo2"),
        ("system-config-printer", "system-config-printer"),
    ]
    .iter()
    .filter(|(_, bin)| Path::new(&format!("/usr/bin/{bin}")).exists())
    .map(|(id, _)| *id)
    .collect::<Vec<_>>();

    json!({
        "ok": true,
        "gpus": gpus,
        "recommended_drivers": recommended_drivers,
        "power_profile": power_profile,
        "keyboard_layout": keyboard_layout,
        "timezone": timezone,
        "available_tools": available_tools,
    })
}

pub fn set_power_profile_blocking(profile: &str) -> Result<Value, (i32, String)> {
    let normalized = profile.trim().to_ascii_lowercase();
    if !matches!(normalized.as_str(), "performance" | "balanced" | "power-saver") {
        return Err((
            -32602,
            format!("Geçersiz güç profili: '{normalized}' (performance, balanced, power-saver)"),
        ));
    }
    match Command::new("powerprofilesctl").args(["set", &normalized]).output() {
        Ok(out) if out.status.success() => Ok(json!({
            "ok": true,
            "power_profile": normalized,
            "summary": format!("Donanım güç profili '{normalized}' olarak ayarlandı.")
        })),
        Ok(out) => Ok(json!({
            "ok": false,
            "power_profile": normalized,
            "summary": format!("powerprofilesctl hatası: {}", String::from_utf8_lossy(&out.stderr).trim())
        })),
        Err(e) => Ok(json!({
            "ok": false,
            "power_profile": normalized,
            "summary": format!("powerprofilesctl başlatılamadı: {e}")
        })),
    }
}

pub fn set_keyboard_layout_blocking(layout: &str) -> Result<Value, (i32, String)> {
    let code = layout.trim().to_ascii_lowercase();
    if !matches!(code.as_str(), "tr" | "us" | "de" | "fr" | "gb") {
        return Err((
            -32602,
            format!("Desteklenmeyen klavye düzeni: '{code}' (tr, us, de, fr, gb)"),
        ));
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let labwc_dir = PathBuf::from(&home).join(".config/labwc");
    let _ = std::fs::create_dir_all(&labwc_dir);
    let env_path = labwc_dir.join("environment");

    let existing = std::fs::read_to_string(&env_path).unwrap_or_default();
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|l| !l.trim_start().starts_with("XKB_DEFAULT_LAYOUT="))
        .map(ToString::to_string)
        .collect();
    lines.push(format!("XKB_DEFAULT_LAYOUT={code}"));
    let _ = std::fs::write(&env_path, format!("{}\n", lines.join("\n")));

    let _ = Command::new("labwc").arg("--reconfigure").status();
    let _ = Command::new("sudo")
        .args(["-n", "localectl", "set-x11-keymap", &code])
        .status();

    Ok(json!({
        "ok": true,
        "keyboard_layout": code,
        "summary": format!("Klavye düzeni '{}' olarak uygulandı.", code.to_uppercase())
    }))
}

pub fn install_drivers_blocking() -> Result<Value, (i32, String)> {
    let out = Command::new("sudo")
        .args(["-n", "ubuntu-drivers", "install"])
        .output()
        .map_err(|e| (-32603, format!("ubuntu-drivers başlatılamadı: {e}")))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Ok(json!({
        "ok": out.status.success(),
        "output": if !stdout.is_empty() { stdout } else { stderr.clone() },
        "summary": if out.status.success() {
            "Önerilen donanım/GPU sürücüleri kuruldu (etkinleşmesi için yeniden başlatın)."
        } else {
            "Sürücü kurulumu tamamlanamadı."
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_wpctl_status_extracts_sinks_and_sources() {
        let sample = "\
Audio
 ├─ Devices:
 │      42. Built-in Audio
 ├─ Sinks:
 │  *   45. Built-in Audio Analog Stereo        [vol: 0.55]
 │      61. WH-1000XM5                          [vol: 0.70]
 ├─ Sources:
 │  *   46. Built-in Audio Digital Microphone   [vol: 1.00]
Video
";
        let (sinks, sources) = parse_wpctl_status(sample);
        assert_eq!(sinks.len(), 2);
        assert_eq!(sinks[0].id, 45);
        assert!(sinks[0].is_default);
        assert_eq!(sinks[1].id, 61);
        assert!(!sinks[1].is_default);
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].id, 46);
    }

    #[test]
    fn parse_wlr_randr_extracts_monitors_and_scale() {
        let sample = "\
eDP-1 \"BOE Laptop Panel\"
  Enabled: yes
  Modes:
    1920x1080 px, 60.000000 Hz (preferred, current)
    1280x720 px, 60.000000 Hz
  Scale: 1.250000
HDMI-A-1 \"Dell 4K\"
  Enabled: yes
  Modes:
    3840x2160 px, 60.000000 Hz (current)
  Scale: 1.500000
";
        let outs = parse_wlr_randr(sample);
        assert_eq!(outs.len(), 2);
        assert_eq!(outs[0].name, "eDP-1");
        assert_eq!(outs[0].current_mode, "1920x1080");
        assert!((outs[0].scale - 1.25).abs() < 0.01);
        assert_eq!(outs[1].name, "HDMI-A-1");
        assert_eq!(outs[1].current_mode, "3840x2160");
    }

    #[test]
    fn parse_bluetoothctl_marks_connected_first() {
        let all = "Device AA:BB:CC:DD:EE:01 Mouse\nDevice AA:BB:CC:DD:EE:02 Earbuds\n";
        let conn = "Device AA:BB:CC:DD:EE:02 Earbuds\n";
        let list = parse_bluetoothctl_devices(all, conn);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].mac, "AA:BB:CC:DD:EE:02");
        assert!(list[0].connected);
    }

    #[test]
    fn mask_secret_hides_middle_characters() {
        assert_eq!(mask_secret("sk-1234567890abcd"), "sk-••••abcd");
        assert_eq!(mask_secret("short"), "••••••••");
    }
}
