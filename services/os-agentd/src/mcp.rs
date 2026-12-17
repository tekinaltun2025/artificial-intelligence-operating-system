//! Built-in OS MCP tool registry and policy-gated execution helpers.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use aios_policy::PolicyEngine;
use aios_protocol::ApprovalToken;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::time::timeout;

const CMD_TIMEOUT: Duration = Duration::from_secs(5);
const DEFAULT_NOTES_DIR: &str = "/tmp/aios-notes";
const DEFAULT_SCREEN_CAPTURE_PATH: &str = "/tmp/aios-screen-context.png";

/// Definition of a built-in OS MCP tool exposed by `os-agentd`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpToolDef {
    pub name: String,
    pub description: String,
    pub risk_tier: u8,
}

/// Structured result returned after invoking an OS MCP tool.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct McpToolResult {
    pub tool: String,
    pub ok: bool,
    pub status: String,
    pub summary: String,
    pub data: Value,
}

/// Registry of built-in OS MCP tools (`flatpak.*`, `screen.*`, `notes.*`).
#[derive(Debug, Clone)]
pub struct McpRegistry {
    tools: Vec<McpToolDef>,
    notes_dir_override: Option<PathBuf>,
}

impl Default for McpRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl McpRegistry {
    /// Creates an [`McpRegistry`] pre-populated with all built-in OS MCP tools.
    pub fn new() -> Self {
        let tools = vec![
            McpToolDef {
                name: "flatpak.list_apps".to_string(),
                description: "List installed Flatpak desktop applications".to_string(),
                risk_tier: 0,
            },
            McpToolDef {
                name: "flatpak.install_app".to_string(),
                description: "Install a Flatpak application (Tier 1 PolicyEngine gated)".to_string(),
                risk_tier: 1,
            },
            McpToolDef {
                name: "screen.capture_context".to_string(),
                description: "Capture current screen context via grim/portal (Tier 1 PolicyEngine gated)"
                    .to_string(),
                risk_tier: 1,
            },
            McpToolDef {
                name: "notes.quick_capture".to_string(),
                description: "Append a timestamped markdown note to quick-notes.md".to_string(),
                risk_tier: 0,
            },
        ];
        Self {
            tools,
            notes_dir_override: None,
        }
    }

    /// Overrides the directory used by `notes.quick_capture` (useful for deterministic tests).
    pub fn with_notes_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.notes_dir_override = Some(dir.into());
        self
    }

    /// Returns all registered MCP tool definitions.
    pub fn list_tools(&self) -> &[McpToolDef] {
        &self.tools
    }

    /// Looks up an MCP tool definition by exact name.
    pub fn get_tool(&self, name: &str) -> Option<&McpToolDef> {
        self.tools.iter().find(|t| t.name == name)
    }

    /// Resolves the active notes directory (`notes_dir_override`, `AIOS_NOTES_DIR`, or `/tmp/aios-notes`).
    pub fn resolve_notes_dir(&self) -> PathBuf {
        if let Some(ref dir) = self.notes_dir_override {
            return dir.clone();
        }
        std::env::var("AIOS_NOTES_DIR")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_NOTES_DIR))
    }

    /// Tier 0: Lists installed Flatpak applications via `flatpak list --app --columns=application,name`,
    /// falling back cleanly when `flatpak` is absent.
    pub async fn list_flatpak_apps(&self) -> McpToolResult {
        let output = timeout(
            CMD_TIMEOUT,
            Command::new("flatpak")
                .args(["list", "--app", "--columns=application,name"])
                .output(),
        )
        .await;

        match output {
            Ok(Ok(out)) if out.status.success() => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let apps: Vec<Value> = stdout
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(|line| {
                        let mut parts = line.splitn(2, '\t');
                        let app_id = parts.next().unwrap_or("").trim();
                        let name = parts.next().unwrap_or(app_id).trim();
                        json!({
                            "id": app_id,
                            "name": if name.is_empty() { app_id } else { name },
                        })
                    })
                    .collect();
                let count = apps.len();
                McpToolResult {
                    tool: "flatpak.list_apps".to_string(),
                    ok: true,
                    status: "ok".to_string(),
                    summary: format!("{count} yüklü Flatpak uygulaması bulundu."),
                    data: json!({
                        "available": true,
                        "apps": apps,
                    }),
                }
            }
            Ok(Ok(out)) => {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                McpToolResult {
                    tool: "flatpak.list_apps".to_string(),
                    ok: true,
                    status: "fallback".to_string(),
                    summary: "Yüklü Flatpak uygulamaları okunamadı; varsayılan boş liste döndürüldü."
                        .to_string(),
                    data: json!({
                        "available": false,
                        "apps": [],
                        "error": stderr,
                    }),
                }
            }
            Ok(Err(err)) if err.kind() == ErrorKind::NotFound => McpToolResult {
                tool: "flatpak.list_apps".to_string(),
                ok: true,
                status: "fallback".to_string(),
                summary: "Flatpak bu sistemde kurulu değil (fallback modu).".to_string(),
                data: json!({
                    "available": false,
                    "apps": [],
                }),
            },
            Ok(Err(err)) => McpToolResult {
                tool: "flatpak.list_apps".to_string(),
                ok: true,
                status: "fallback".to_string(),
                summary: format!("Flatpak çalıştırılamadı: {err}"),
                data: json!({
                    "available": false,
                    "apps": [],
                    "error": err.to_string(),
                }),
            },
            Err(_) => McpToolResult {
                tool: "flatpak.list_apps".to_string(),
                ok: true,
                status: "fallback".to_string(),
                summary: "Flatpak sorgusu zaman aşımına uğradı.".to_string(),
                data: json!({
                    "available": false,
                    "apps": [],
                }),
            },
        }
    }

    /// Tier 1: Installs a Flatpak application, strictly gated by [`PolicyEngine`].
    pub async fn install_flatpak_app(
        &self,
        policy: &PolicyEngine,
        app_id: &str,
        approval_token: Option<&ApprovalToken>,
    ) -> McpToolResult {
        let trimmed = app_id.trim();
        if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.contains(char::is_whitespace) {
            return McpToolResult {
                tool: "flatpak.install_app".to_string(),
                ok: false,
                status: "invalid_app_id".to_string(),
                summary: format!("Geçersiz Flatpak uygulama kimliği: '{trimmed}'"),
                data: json!({ "app_id": trimmed }),
            };
        }

        let decision = policy.evaluate("app.install_flatpak", trimmed, approval_token);
        if !decision.allowed {
            return McpToolResult {
                tool: "flatpak.install_app".to_string(),
                ok: false,
                status: decision.reason.clone(),
                summary: format!(
                    "Flatpak kurulumu politika tarafından engellendi: {}",
                    decision.reason
                ),
                data: json!({
                    "app_id": trimmed,
                    "allowed": false,
                    "tier": decision.tier.as_u8(),
                    "reason": decision.reason,
                }),
            };
        }

        let output = timeout(
            CMD_TIMEOUT,
            Command::new("flatpak")
                .args(["install", "-y", "--noninteractive", trimmed])
                .output(),
        )
        .await;

        match output {
            Ok(Ok(out)) if out.status.success() => McpToolResult {
                tool: "flatpak.install_app".to_string(),
                ok: true,
                status: "ok".to_string(),
                summary: format!("{trimmed} başarıyla kuruldu."),
                data: json!({
                    "app_id": trimmed,
                    "allowed": true,
                    "tier": decision.tier.as_u8(),
                    "policy_reason": decision.reason,
                }),
            },
            Ok(Ok(out)) => {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                McpToolResult {
                    tool: "flatpak.install_app".to_string(),
                    ok: false,
                    status: "install_failed".to_string(),
                    summary: format!("{trimmed} kurulamadı: {stderr}"),
                    data: json!({
                        "app_id": trimmed,
                        "allowed": true,
                        "error": stderr,
                    }),
                }
            }
            Ok(Err(err)) if err.kind() == ErrorKind::NotFound => McpToolResult {
                tool: "flatpak.install_app".to_string(),
                ok: false,
                status: "flatpak_unavailable".to_string(),
                summary: "Flatpak bu sistemde kurulu değil; uygulama kurulamadı.".to_string(),
                data: json!({
                    "app_id": trimmed,
                    "allowed": true,
                    "available": false,
                }),
            },
            Ok(Err(err)) => McpToolResult {
                tool: "flatpak.install_app".to_string(),
                ok: false,
                status: "install_failed".to_string(),
                summary: format!("Flatpak kurulumu başlatılamadı: {err}"),
                data: json!({
                    "app_id": trimmed,
                    "error": err.to_string(),
                }),
            },
            Err(_) => McpToolResult {
                tool: "flatpak.install_app".to_string(),
                ok: false,
                status: "timeout".to_string(),
                summary: format!("{trimmed} kurulumu zaman aşımına uğradı."),
                data: json!({ "app_id": trimmed }),
            },
        }
    }

    /// Tier 1: Captures screen context via `grim` / portal path, strictly gated by [`PolicyEngine`].
    pub async fn capture_screen_context(
        &self,
        policy: &PolicyEngine,
        approval_token: Option<&ApprovalToken>,
    ) -> McpToolResult {
        let capture_path = std::env::var("AIOS_SCREEN_CAPTURE_PATH")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_SCREEN_CAPTURE_PATH));

        self.capture_screen_context_to_path(policy, &capture_path, approval_token)
            .await
    }

    /// Tier 1: Captures screen context to `output_path`, strictly gated by [`PolicyEngine`].
    pub async fn capture_screen_context_to_path(
        &self,
        policy: &PolicyEngine,
        output_path: &Path,
        approval_token: Option<&ApprovalToken>,
    ) -> McpToolResult {
        let path_str = output_path.to_string_lossy().to_string();
        let decision = policy.evaluate("files.edit", &path_str, approval_token);
        if !decision.allowed {
            return McpToolResult {
                tool: "screen.capture_context".to_string(),
                ok: false,
                status: decision.reason.clone(),
                summary: format!(
                    "Ekran yakalama politika tarafından engellendi: {}",
                    decision.reason
                ),
                data: json!({
                    "path": path_str,
                    "allowed": false,
                    "tier": decision.tier.as_u8(),
                    "reason": decision.reason,
                }),
            };
        }

        let has_wayland = std::env::var("WAYLAND_DISPLAY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
        if !has_wayland {
            return McpToolResult {
                tool: "screen.capture_context".to_string(),
                ok: false,
                status: "headless".to_string(),
                summary: "Başsız (headless) oturum: Wayland ekranı bulunamadığı için ekran görüntüsü alınamadı."
                    .to_string(),
                data: json!({
                    "path": path_str,
                    "headless": true,
                    "method": "grim",
                    "allowed": true,
                }),
            };
        }

        let output = timeout(
            CMD_TIMEOUT,
            Command::new("grim").arg(output_path).output(),
        )
        .await;

        match output {
            Ok(Ok(out)) if out.status.success() => McpToolResult {
                tool: "screen.capture_context".to_string(),
                ok: true,
                status: "ok".to_string(),
                summary: format!("Ekran bağlamı yakalandı: {path_str}"),
                data: json!({
                    "path": path_str,
                    "method": "grim",
                    "allowed": true,
                }),
            },
            Ok(Ok(out)) => {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                McpToolResult {
                    tool: "screen.capture_context".to_string(),
                    ok: false,
                    status: "capture_unavailable".to_string(),
                    summary: format!("Ekran yakalama başarısız oldu: {stderr}"),
                    data: json!({
                        "path": path_str,
                        "method": "grim",
                        "error": stderr,
                    }),
                }
            }
            Ok(Err(err)) if err.kind() == ErrorKind::NotFound => McpToolResult {
                tool: "screen.capture_context".to_string(),
                ok: false,
                status: "capture_unavailable".to_string(),
                summary: "Ekran yakalama aracı (grim) bulunamadı.".to_string(),
                data: json!({
                    "path": path_str,
                    "method": "grim",
                    "available": false,
                }),
            },
            Ok(Err(err)) => McpToolResult {
                tool: "screen.capture_context".to_string(),
                ok: false,
                status: "capture_unavailable".to_string(),
                summary: format!("Ekran yakalama hatası: {err}"),
                data: json!({
                    "path": path_str,
                    "error": err.to_string(),
                }),
            },
            Err(_) => McpToolResult {
                tool: "screen.capture_context".to_string(),
                ok: false,
                status: "timeout".to_string(),
                summary: "Ekran yakalama zaman aşımına uğradı.".to_string(),
                data: json!({ "path": path_str }),
            },
        }
    }

    /// Tier 0: Appends a timestamped markdown note to `${AIOS_NOTES_DIR:-/tmp/aios-notes}/quick-notes.md`,
    /// refusing secret paths.
    pub async fn quick_capture_note(&self, note_text: &str) -> McpToolResult {
        let dir = self.resolve_notes_dir();
        self.quick_capture_note_in_dir(&dir, note_text).await
    }

    /// Tier 0: Appends a timestamped markdown note to `<notes_dir>/quick-notes.md`,
    /// refusing secret paths.
    pub async fn quick_capture_note_in_dir(
        &self,
        notes_dir: &Path,
        note_text: &str,
    ) -> McpToolResult {
        let dir_str = notes_dir.to_string_lossy();
        let file_path = notes_dir.join("quick-notes.md");
        let file_str = file_path.to_string_lossy().to_string();

        if PolicyEngine::is_secret_path(&dir_str) || PolicyEngine::is_secret_path(&file_str) {
            return McpToolResult {
                tool: "notes.quick_capture".to_string(),
                ok: false,
                status: "secret_path_denied".to_string(),
                summary: format!("Güvenlik politikası gereği gizli not yolu engellendi: {file_str}"),
                data: json!({
                    "path": file_str,
                    "reason": "secret_path_denied",
                }),
            };
        }

        let trimmed = note_text.trim();
        if trimmed.is_empty() {
            return McpToolResult {
                tool: "notes.quick_capture".to_string(),
                ok: false,
                status: "empty_note".to_string(),
                summary: "Kaydedilecek not metni boş olamaz.".to_string(),
                data: json!({ "path": file_str }),
            };
        }

        if let Err(err) = tokio::fs::create_dir_all(notes_dir).await {
            return McpToolResult {
                tool: "notes.quick_capture".to_string(),
                ok: false,
                status: "io_error".to_string(),
                summary: format!("Not dizini oluşturulamadı: {err}"),
                data: json!({ "path": file_str }),
            };
        }

        let timestamp = Utc::now().format("%Y-%m-%d %H:%M:%S UTC");
        let line = format!("- [{timestamp}] {trimmed}\n");

        let mut file = match tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&file_path)
            .await
        {
            Ok(f) => f,
            Err(err) => {
                return McpToolResult {
                    tool: "notes.quick_capture".to_string(),
                    ok: false,
                    status: "io_error".to_string(),
                    summary: format!("Not dosyası açılamadı: {err}"),
                    data: json!({ "path": file_str }),
                };
            }
        };

        if let Err(err) = file.write_all(line.as_bytes()).await {
            return McpToolResult {
                tool: "notes.quick_capture".to_string(),
                ok: false,
                status: "io_error".to_string(),
                summary: format!("Not yazılamadı: {err}"),
                data: json!({ "path": file_str }),
            };
        }
        let _ = file.flush().await;

        McpToolResult {
            tool: "notes.quick_capture".to_string(),
            ok: true,
            status: "ok".to_string(),
            summary: format!("Not kaydedildi: {trimmed}"),
            data: json!({
                "path": file_str,
                "note": trimmed,
                "timestamp": timestamp.to_string(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aios_protocol::RiskTier;
    use tempfile::tempdir;

    #[test]
    fn mcp_registry_lookup_exposes_builtin_tools_and_tiers() {
        let registry = McpRegistry::new();
        assert_eq!(registry.list_tools().len(), 4);

        let list_apps = registry.get_tool("flatpak.list_apps").expect("flatpak.list_apps");
        assert_eq!(list_apps.risk_tier, 0);

        let install_app = registry
            .get_tool("flatpak.install_app")
            .expect("flatpak.install_app");
        assert_eq!(install_app.risk_tier, 1);

        let capture = registry
            .get_tool("screen.capture_context")
            .expect("screen.capture_context");
        assert_eq!(capture.risk_tier, 1);

        let notes = registry
            .get_tool("notes.quick_capture")
            .expect("notes.quick_capture");
        assert_eq!(notes.risk_tier, 0);

        assert!(registry.get_tool("unknown.tool").is_none());
    }

    #[tokio::test]
    async fn notes_quick_capture_persists_markdown_and_refuses_secret_paths() {
        let registry = McpRegistry::new();
        let dir = tempdir().unwrap();

        let res1 = registry
            .quick_capture_note_in_dir(dir.path(), "Toplantı saat 14:00")
            .await;
        assert!(res1.ok);
        assert_eq!(res1.status, "ok");

        let res2 = registry
            .quick_capture_note_in_dir(dir.path(), "Sözleşme maddelerini gözden geçir")
            .await;
        assert!(res2.ok);

        let notes_file = dir.path().join("quick-notes.md");
        let content = std::fs::read_to_string(&notes_file).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("- ["));
        assert!(lines[0].contains("Toplantı saat 14:00"));
        assert!(lines[1].contains("Sözleşme maddelerini gözden geçir"));

        // Secret paths must be refused.
        let secret_dir = PathBuf::from("/home/user/.ssh");
        let denied = registry
            .quick_capture_note_in_dir(&secret_dir, "should not write")
            .await;
        assert!(!denied.ok);
        assert_eq!(denied.status, "secret_path_denied");
    }

    #[tokio::test]
    async fn policy_engine_gates_flatpak_install_and_screen_capture() {
        let registry = McpRegistry::new();
        let policy = PolicyEngine::new("mcp-test-secret", None);

        // 1. Invalid token for flatpak.install_app -> denied.
        let wrong_token = policy.issue_approval_token(
            "app.install_flatpak",
            "org.other.App",
            RiskTier::Tier1Confirm,
        );
        let denied_install = registry
            .install_flatpak_app(&policy, "org.mozilla.firefox", Some(&wrong_token))
            .await;
        assert!(!denied_install.ok);
        assert_eq!(denied_install.status, "tier1_invalid_approval_token");

        // 2. Secret path target for flatpak.install_app -> denied even with token.
        let secret_token = policy.issue_approval_token(
            "app.install_flatpak",
            "/home/user/.ssh/id_rsa",
            RiskTier::Tier1Confirm,
        );
        let secret_install = registry
            .install_flatpak_app(&policy, "/home/user/.ssh/id_rsa", Some(&secret_token))
            .await;
        assert!(!secret_install.ok);
        assert_eq!(secret_install.status, "secret_path_denied");

        // 3. Invalid token for screen.capture_context -> denied.
        let bad_capture_token = policy.issue_approval_token(
            "files.edit",
            "/tmp/other.png",
            RiskTier::Tier1Confirm,
        );
        let denied_capture = registry
            .capture_screen_context_to_path(
                &policy,
                Path::new("/tmp/aios-test-capture.png"),
                Some(&bad_capture_token),
            )
            .await;
        assert!(!denied_capture.ok);
        assert_eq!(denied_capture.status, "tier1_invalid_approval_token");

        // 4. Secret output path for screen.capture_context -> denied.
        let secret_capture = registry
            .capture_screen_context_to_path(
                &policy,
                Path::new("/home/user/.ssh/screen.png"),
                None,
            )
            .await;
        assert!(!secret_capture.ok);
        assert_eq!(secret_capture.status, "secret_path_denied");

        // 5. Valid Tier 1 token for screen.capture_context -> passes policy gate
        // (and returns clean headless/unavailable status when no Wayland compositor is running).
        let valid_capture_token = policy.issue_approval_token(
            "files.edit",
            "/tmp/aios-test-capture.png",
            RiskTier::Tier1Confirm,
        );
        let allowed_capture = registry
            .capture_screen_context_to_path(
                &policy,
                Path::new("/tmp/aios-test-capture.png"),
                Some(&valid_capture_token),
            )
            .await;
        assert_ne!(allowed_capture.status, "tier1_invalid_approval_token");
        assert_ne!(allowed_capture.status, "secret_path_denied");

        // 6. flatpak.list_apps returns clean result or fallback.
        let listed = registry.list_flatpak_apps().await;
        assert!(listed.ok);
        assert!(listed.data.get("apps").is_some());
    }
}
