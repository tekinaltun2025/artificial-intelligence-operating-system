//! Optional first-boot software catalog loading, validation, and policy-audited installation.

use std::path::{Path, PathBuf};
use std::process::Command;

use aios_policy::PolicyEngine;
use aios_protocol::ApprovalToken;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tracing::warn;

const DEFAULT_CATALOG_PATH: &str = "/etc/aios/packages.json";
const INSTALLER_BIN_PATH: &str = "/opt/aios/bin/aether-pkg-installer.sh";

/// Descriptor for an optional first-boot package in the AIOS catalog.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatalogPackage {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub method: String,
    pub source: String,
    #[serde(default)]
    pub default_selected: bool,
}

/// JSON-RPC request parameters for `agent.install_catalog`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogInstallRequest {
    pub packages: Vec<String>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub approval_token: Option<ApprovalToken>,
}

#[derive(Debug, Deserialize)]
struct CatalogFileWrapper {
    packages: Vec<CatalogPackage>,
}

/// Returns the catalog file path from `AIOS_CATALOG_PATH` or `/etc/aios/packages.json`.
pub fn catalog_path_from_env() -> PathBuf {
    std::env::var("AIOS_CATALOG_PATH")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_CATALOG_PATH))
}

/// Loads the catalog from `${AIOS_CATALOG_PATH:-/etc/aios/packages.json}` if present and valid,
/// falling back to the embedded [`default_catalog`].
pub fn load_catalog() -> Vec<CatalogPackage> {
    let path = catalog_path_from_env();
    load_catalog_from_path(&path)
}

/// Loads a catalog JSON file (either an array of [`CatalogPackage`] or `{ "packages": [...] }`),
/// falling back to [`default_catalog`] if missing, unreadable, or invalid.
pub fn load_catalog_from_path(path: &Path) -> Vec<CatalogPackage> {
    let raw = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(_) => return default_catalog(),
    };

    if let Ok(pkgs) = serde_json::from_str::<Vec<CatalogPackage>>(&raw)
        && !pkgs.is_empty()
    {
        return pkgs;
    }

    if let Ok(wrapper) = serde_json::from_str::<CatalogFileWrapper>(&raw)
        && !wrapper.packages.is_empty()
    {
        return wrapper.packages;
    }

    warn!(
        path = %path.display(),
        "invalid or empty catalog JSON, falling back to embedded default catalog"
    );
    default_catalog()
}

/// Strictly validates package ID syntax (`^[a-z0-9-]+$`).
fn is_valid_package_id_syntax(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Strictly allows only non-empty ASCII lowercase alphanumeric + hyphen (`^[a-z0-9-]+$`)
/// and verifies that the ID exists in the active catalog.
pub fn validate_package_id(id: &str) -> bool {
    if !is_valid_package_id_syntax(id) {
        return false;
    }
    load_catalog().iter().any(|pkg| pkg.id == id)
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|meta| meta.is_file() && (meta.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(path: &Path) -> bool {
    path.is_file()
}

/// Validates requested package IDs, evaluates each with [`PolicyEngine::evaluate`] using
/// `app.install_flatpak`, and either returns structured dry-run results or executes the
/// system package installer cleanly with `--install <csv>`.
pub fn install_packages(
    policy: &PolicyEngine,
    req: &CatalogInstallRequest,
) -> Result<serde_json::Value, (i32, String)> {
    let catalog = load_catalog();
    install_packages_with_catalog_and_installer(policy, req, &catalog, Path::new(INSTALLER_BIN_PATH))
}

fn install_packages_with_catalog_and_installer(
    policy: &PolicyEngine,
    req: &CatalogInstallRequest,
    catalog: &[CatalogPackage],
    installer_path: &Path,
) -> Result<serde_json::Value, (i32, String)> {
    // Validate all requested IDs upfront before recording audit events or executing anything.
    let mut resolved_packages = Vec::with_capacity(req.packages.len());
    for pkg_id in &req.packages {
        if !is_valid_package_id_syntax(pkg_id) {
            return Err((
                -32602,
                format!("Invalid package id '{pkg_id}': must match ^[a-z0-9-]+$"),
            ));
        }
        let Some(pkg) = catalog.iter().find(|p| p.id == *pkg_id) else {
            return Err((
                -32602,
                format!("Unknown catalog package id: '{pkg_id}'"),
            ));
        };
        resolved_packages.push(pkg);
    }

    let installer_available = is_executable_file(installer_path);
    let effective_dry_run = req.dry_run || !installer_available;

    let mut approved_pkgs: Vec<(&CatalogPackage, u8, String)> = Vec::new();
    let mut results = Vec::with_capacity(resolved_packages.len());
    let mut failed = Vec::new();

    for pkg in resolved_packages {
        let decision = policy.evaluate(
            "app.install_flatpak",
            &pkg.id,
            req.approval_token.as_ref(),
        );
        if !decision.allowed {
            failed.push(pkg.id.clone());
            results.push(json!({
                "id": pkg.id,
                "name": pkg.name,
                "method": pkg.method,
                "source": pkg.source,
                "status": "failed",
                "allowed": false,
                "tier": decision.tier.as_u8(),
                "reason": decision.reason,
                "dry_run": effective_dry_run,
                "message": format!("Politika tarafından reddedildi: {}", decision.reason),
            }));
        } else {
            approved_pkgs.push((pkg, decision.tier.as_u8(), decision.reason));
        }
    }

    if effective_dry_run || approved_pkgs.is_empty() {
        for (pkg, tier, reason) in &approved_pkgs {
            results.push(json!({
                "id": pkg.id,
                "name": pkg.name,
                "method": pkg.method,
                "source": pkg.source,
                "status": "simulated",
                "allowed": true,
                "tier": tier,
                "reason": reason,
                "dry_run": true,
                "message": if !req.dry_run && !installer_available {
                    format!("Kurulum betiği hazır değil; {} için simülasyon tamamlandı.", pkg.name)
                } else {
                    format!("Dry-run: {} ({}) kurulumu simüle edildi.", pkg.name, pkg.method)
                },
            }));
        }

        let summary = if results.is_empty() {
            "Kurulum için paket seçilmedi.".to_string()
        } else {
            format!(
                "{} paket için dry-run kurulum değerlendirmesi tamamlandı.",
                approved_pkgs.len()
            )
        };

        return Ok(json!({
            "ok": failed.is_empty(),
            "dry_run": true,
            "installed": [],
            "failed": failed,
            "results": results,
            "summary": summary,
        }));
    }

    let mut installed = Vec::new();
    for (pkg, tier, reason) in &approved_pkgs {
        let output = Command::new(installer_path)
            .arg("--install")
            .arg(&pkg.id)
            .output()
            .map_err(|e| (-32603, format!("Failed to launch {}: {e}", installer_path.display())))?;

        if output.status.success() {
            installed.push(pkg.id.clone());
            results.push(json!({
                "id": pkg.id,
                "name": pkg.name,
                "method": pkg.method,
                "source": pkg.source,
                "status": "installed",
                "allowed": true,
                "tier": tier,
                "reason": reason,
                "dry_run": false,
                "message": format!("{} başarıyla kuruldu.", pkg.name),
            }));
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let detail = if !stderr.is_empty() {
                stderr.lines().last().unwrap_or(&stderr).to_string()
            } else if !stdout.is_empty() {
                stdout.lines().last().unwrap_or(&stdout).to_string()
            } else {
                format!("Kurulum betiği hata koduyla çıktı ({})", output.status)
            };
            failed.push(pkg.id.clone());
            results.push(json!({
                "id": pkg.id,
                "name": pkg.name,
                "method": pkg.method,
                "source": pkg.source,
                "status": "failed",
                "allowed": true,
                "tier": tier,
                "reason": reason,
                "dry_run": false,
                "message": detail,
            }));
        }
    }

    let summary = if failed.is_empty() {
        format!("{} paket başarıyla kuruldu.", installed.len())
    } else if installed.is_empty() {
        format!("{} paket kurulumu başarısız oldu.", failed.len())
    } else {
        format!(
            "{} paket kuruldu, {} paket kurulumunda hata oluştu.",
            installed.len(),
            failed.len()
        )
    };

    Ok(json!({
        "ok": failed.is_empty(),
        "dry_run": false,
        "installed": installed,
        "failed": failed,
        "results": results,
        "summary": summary,
    }))
}

/// Embedded default catalog containing all 22 optional first-boot packages.
pub fn default_catalog() -> Vec<CatalogPackage> {
    vec![
        CatalogPackage {
            id: "claude-code".to_string(),
            name: "Claude Code".to_string(),
            category: "AI Kodlama Ajanları".to_string(),
            description: "Anthropic terminal tabanlı otonom kodlama ajanı.".to_string(),
            method: "npm".to_string(),
            source: "@anthropic-ai/claude-code".to_string(),
            default_selected: true,
        },
        CatalogPackage {
            id: "antigravity".to_string(),
            name: "Antigravity".to_string(),
            category: "AI Kodlama Ajanları".to_string(),
            description: "Google Antigravity ajan odaklı geliştirme ortamı ve CLI.".to_string(),
            method: "script".to_string(),
            source: "https://antigravity.google/install.sh".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "opencode".to_string(),
            name: "OpenCode".to_string(),
            category: "AI Kodlama Ajanları".to_string(),
            description: "Açık kaynaklı terminal AI kodlama asistanı.".to_string(),
            method: "npm".to_string(),
            source: "opencode-ai".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "codex".to_string(),
            name: "OpenAI Codex CLI".to_string(),
            category: "AI Kodlama Ajanları".to_string(),
            description: "OpenAI terminal kodlama ve otomasyon ajanı.".to_string(),
            method: "npm".to_string(),
            source: "@openai/codex".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "hermes".to_string(),
            name: "Hermes".to_string(),
            category: "AI Kodlama Ajanları".to_string(),
            description: "Araştırma ve kod üretimi için otonom ajan çalışma ortamı.".to_string(),
            method: "pip".to_string(),
            source: "hermes-agent".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "openclaw".to_string(),
            name: "OpenClaw".to_string(),
            category: "AI Kodlama Ajanları".to_string(),
            description: "Yerel araçlar ve iş akışları için açık kaynak ajan servisi.".to_string(),
            method: "npm".to_string(),
            source: "openclaw".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "herdr".to_string(),
            name: "Herdr".to_string(),
            category: "AI Kodlama Ajanları".to_string(),
            description: "Çoklu ajan orkestrasyonu ve görev gözetim aracı.".to_string(),
            method: "script".to_string(),
            source: "https://herdr.dev/install.sh".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "claude-core-free".to_string(),
            name: "Claude Core Free".to_string(),
            category: "AI Kodlama Ajanları".to_string(),
            description: "Ücretsiz ve açık uyumlu çekirdek kodlama ajanı paketi.".to_string(),
            method: "npm".to_string(),
            source: "claude-core-free".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "ollama".to_string(),
            name: "Ollama".to_string(),
            category: "Yerel LLM & Fine-Tuning".to_string(),
            description: "Yerel dil modellerini çalıştırmak ve yönetmek için hafif motor.".to_string(),
            method: "script".to_string(),
            source: "https://ollama.com/install.sh".to_string(),
            default_selected: true,
        },
        CatalogPackage {
            id: "lm-studio".to_string(),
            name: "LM Studio".to_string(),
            category: "Yerel LLM & Fine-Tuning".to_string(),
            description: "GGUF modellerini keşfetmek ve yerel sunmak için masaüstü stüdyosu.".to_string(),
            method: "appimage".to_string(),
            source: "https://lmstudio.ai/download/latest/linux/x64".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "openwebui".to_string(),
            name: "Open WebUI".to_string(),
            category: "Yerel LLM & Fine-Tuning".to_string(),
            description: "Yerel LLM uç noktaları için kendi kendine barındırılan web arayüzü.".to_string(),
            method: "pip".to_string(),
            source: "open-webui".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "unsloth".to_string(),
            name: "Unsloth".to_string(),
            category: "Yerel LLM & Fine-Tuning".to_string(),
            description: "Hızlı ve düşük bellekli LoRA model ince ayar kütüphanesi.".to_string(),
            method: "pip".to_string(),
            source: "unsloth".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "bionci".to_string(),
            name: "Bionci".to_string(),
            category: "Yerel LLM & Fine-Tuning".to_string(),
            description: "Yerel model çıkarım ve değerlendirme araç seti.".to_string(),
            method: "pip".to_string(),
            source: "bionci".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "tekno-router".to_string(),
            name: "Tekno Router".to_string(),
            category: "Yerel LLM & Fine-Tuning".to_string(),
            description: "Yerel ve bulut LLM istekleri için akıllı yönlendirici.".to_string(),
            method: "pip".to_string(),
            source: "tekno-router".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "vscode".to_string(),
            name: "Visual Studio Code".to_string(),
            category: "Geliştirme & Otomasyon".to_string(),
            description: "Geniş eklenti ekosistemine sahip modern kod editörü.".to_string(),
            method: "flatpak".to_string(),
            source: "com.visualstudio.code".to_string(),
            default_selected: true,
        },
        CatalogPackage {
            id: "chrome".to_string(),
            name: "Google Chrome".to_string(),
            category: "Geliştirme & Otomasyon".to_string(),
            description: "Web geliştirme ve tarayıcı otomasyonu için hızlı web tarayıcısı.".to_string(),
            method: "flatpak".to_string(),
            source: "com.google.Chrome".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "magnitude".to_string(),
            name: "Magnitude".to_string(),
            category: "Geliştirme & Otomasyon".to_string(),
            description: "Görüş tabanlı tarayıcı ve arayüz test otomasyon aracı.".to_string(),
            method: "npm".to_string(),
            source: "magnitude-test".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "hex".to_string(),
            name: "Hex".to_string(),
            category: "Geliştirme & Otomasyon".to_string(),
            description: "İkili dosya ve düşük seviye veri inceleme editörü.".to_string(),
            method: "flatpak".to_string(),
            source: "org.gnome.GHex".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "kickside".to_string(),
            name: "Kickside".to_string(),
            category: "Geliştirme & Otomasyon".to_string(),
            description: "Geliştirici iş akışı başlatıcısı ve yan panel yardımcısı.".to_string(),
            method: "script".to_string(),
            source: "https://kickside.dev/install.sh".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "remmina".to_string(),
            name: "Remmina".to_string(),
            category: "Sistem & Uzak Erişim".to_string(),
            description: "RDP, VNC ve SSH destekli uzak masaüstü istemcisi.".to_string(),
            method: "apt".to_string(),
            source: "remmina".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "gparted".to_string(),
            name: "GParted".to_string(),
            category: "Sistem & Uzak Erişim".to_string(),
            description: "Grafiksel disk bölümleme ve dosya sistemi yönetim aracı.".to_string(),
            method: "apt".to_string(),
            source: "gparted".to_string(),
            default_selected: false,
        },
        CatalogPackage {
            id: "tailscale".to_string(),
            name: "Tailscale".to_string(),
            category: "Sistem & Uzak Erişim".to_string(),
            description: "Sıfır yapılandırmalı WireGuard tabanlı özel ağ (VPN).".to_string(),
            method: "apt".to_string(),
            source: "tailscale".to_string(),
            default_selected: true,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn default_catalog_contains_all_22_requested_packages() {
        let expected_ids = [
            "claude-code",
            "antigravity",
            "opencode",
            "codex",
            "hermes",
            "openclaw",
            "herdr",
            "claude-core-free",
            "ollama",
            "lm-studio",
            "openwebui",
            "unsloth",
            "bionci",
            "tekno-router",
            "vscode",
            "chrome",
            "magnitude",
            "hex",
            "kickside",
            "remmina",
            "gparted",
            "tailscale",
        ];

        let catalog = default_catalog();
        assert_eq!(catalog.len(), 22);

        let actual_ids: HashSet<&str> = catalog.iter().map(|pkg| pkg.id.as_str()).collect();
        assert_eq!(actual_ids.len(), 22);

        for id in expected_ids {
            assert!(
                actual_ids.contains(id),
                "missing expected package '{id}' in default_catalog"
            );
            assert!(
                is_valid_package_id_syntax(id),
                "default catalog package '{id}' failed syntax validation"
            );
        }

        for pkg in &catalog {
            assert!(!pkg.name.trim().is_empty());
            assert!(!pkg.category.trim().is_empty());
            assert!(!pkg.description.trim().is_empty());
            assert!(!pkg.method.trim().is_empty());
            assert!(!pkg.source.trim().is_empty());
        }
    }

    #[test]
    fn install_catalog_rejects_shell_injection_and_unknown_ids() {
        let policy = PolicyEngine::new("catalog-test-secret", None);

        let malicious_inputs = [
            "",
            "ollama; rm -rf /",
            "ollama && whoami",
            "$(cat /etc/shadow)",
            "ollama`id`",
            "../etc/passwd",
            "Ollama",
            "claude_code",
            "unknown-package-xyz",
        ];

        for bad_id in malicious_inputs {
            assert!(
                !validate_package_id(bad_id),
                "validate_package_id should reject '{bad_id}'"
            );
            let req = CatalogInstallRequest {
                packages: vec![bad_id.to_string()],
                dry_run: true,
                approval_token: None,
            };
            let err = install_packages(&policy, &req).unwrap_err();
            assert_eq!(err.0, -32602, "expected -32602 for '{bad_id}'");
        }

        // Mixed valid + invalid batch must fail without recording any audit entries.
        let mixed_req = CatalogInstallRequest {
            packages: vec!["ollama".to_string(), "bad;id".to_string()],
            dry_run: true,
            approval_token: None,
        };
        let mixed_err = install_packages(&policy, &mixed_req).unwrap_err();
        assert_eq!(mixed_err.0, -32602);
        assert!(policy.audit_entries().is_empty());
    }

    #[test]
    fn install_catalog_dry_run_audits_and_returns_package_results() {
        let policy = PolicyEngine::new("catalog-dry-run-secret", None);
        let req = CatalogInstallRequest {
            packages: vec!["ollama".to_string(), "vscode".to_string()],
            dry_run: true,
            approval_token: None,
        };

        let result = install_packages(&policy, &req).expect("dry-run install should succeed");
        assert_eq!(result["ok"], true);
        assert_eq!(result["dry_run"], true);

        let results = result["results"].as_array().expect("results must be array");
        assert_eq!(results.len(), 2);
        assert_eq!(results[0]["id"], "ollama");
        assert_eq!(results[0]["status"], "simulated");
        assert_eq!(results[0]["allowed"], true);
        assert_eq!(results[1]["id"], "vscode");
        assert_eq!(results[1]["status"], "simulated");
        assert_eq!(results[1]["allowed"], true);

        let audits = policy.audit_entries();
        assert_eq!(audits.len(), 2);
        assert_eq!(audits[0].action, "app.install_flatpak");
        assert_eq!(audits[0].target, "ollama");
        assert!(audits[0].allowed);
        assert_eq!(audits[1].action, "app.install_flatpak");
        assert_eq!(audits[1].target, "vscode");
        assert!(audits[1].allowed);
    }
}
