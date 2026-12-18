//! Capability-based 3-tier policy engine and append-only audit log.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use aios_protocol::{ApprovalToken, AuditEntry, RiskTier};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Errors returned by `aios-policy` operations.
#[derive(Debug, Error)]
pub enum PolicyError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Access to secret path denied: {0}")]
    SecretPathDenied(String),
    #[error("Explicit approval required for {action} on {target} (tier {tier:?})")]
    ApprovalRequired {
        action: String,
        target: String,
        tier: RiskTier,
    },
    #[error("Invalid approval token: {0}")]
    InvalidToken(String),
}

/// Result of evaluating an action and target against the policy engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyDecision {
    pub allowed: bool,
    pub tier: RiskTier,
    pub reason: String,
}

#[derive(Debug)]
struct PolicyState {
    audit_entries: Vec<AuditEntry>,
}

/// Thread-safe, cloneable capability policy engine with signed approval tokens
/// and an append-only audit log.
#[derive(Clone, Debug)]
pub struct PolicyEngine {
    signing_secret: Arc<String>,
    audit_log_path: Option<PathBuf>,
    state: Arc<Mutex<PolicyState>>,
}

impl PolicyEngine {
    /// Create a new `PolicyEngine` with a signing secret and optional JSONL audit log path.
    pub fn new(signing_secret: impl Into<String>, audit_log_path: Option<PathBuf>) -> Self {
        Self {
            signing_secret: Arc::new(signing_secret.into()),
            audit_log_path,
            state: Arc::new(Mutex::new(PolicyState {
                audit_entries: Vec::new(),
            })),
        }
    }

    /// Returns `true` if `path` references a sensitive credential or secret location
    /// that must always be blocked regardless of approval tokens.
    pub fn is_secret_path(path: &str) -> bool {
        const SECRET_PATTERNS: &[&str] = &[
            ".ssh",
            ".env",
            "keyrings",
            "id_rsa",
            "id_ed25519",
            "cookies.sqlite",
            "Login Data",
            "/etc/shadow",
            "secrets-vault.json",
            "agent-env.sh",
        ];

        // Collapse repeated slashes and normalize backslashes so `/etc//shadow` cannot bypass checks.
        let mut normalized = String::with_capacity(path.len());
        let mut prev_slash = false;
        for ch in path.chars() {
            let c = if ch == '\\' { '/' } else { ch };
            if c == '/' {
                if !prev_slash {
                    normalized.push(c);
                }
                prev_slash = true;
            } else {
                normalized.push(c);
                prev_slash = false;
            }
        }

        SECRET_PATTERNS
            .iter()
            .any(|pattern| normalized.contains(pattern))
    }

    /// Classify an action identifier into one of the 3 capability risk tiers.
    pub fn classify_action(action: &str) -> RiskTier {
        if action.starts_with("system.audio.")
            || action.starts_with("system.display.")
            || matches!(
                action,
                "system.power.status"
                    | "memory.search"
                    | "surface.launch_app"
                    | "surface.arrange"
                    | "surface.close"
                    | "files.read_meta"
            )
        {
            RiskTier::Tier0Auto
        } else if action.starts_with("system.network.")
            || action.starts_with("system.bluetooth.")
            || matches!(action, "files.move" | "files.edit" | "app.install_flatpak")
        {
            RiskTier::Tier1Confirm
        } else {
            // Tier 2: files.delete, mail.send, system.sudo, system.os_update, system.disk_install, and unknown sensitive actions.
            RiskTier::Tier2ExplicitAuth
        }
    }

    /// Issue a signed `ApprovalToken` bound to `action`, `target`, and `tier`.
    pub fn issue_approval_token(&self, action: &str, target: &str, tier: RiskTier) -> ApprovalToken {
        let token_id = Uuid::new_v4().to_string();
        let tier_u8 = tier.as_u8();
        let signature = self.sign_fields(action, target, tier_u8, &token_id);

        ApprovalToken {
            token_id,
            action: action.to_string(),
            target: target.to_string(),
            tier: tier_u8,
            issued_at: Utc::now(),
            signature,
        }
    }

    /// Verify that `token` matches `action`, `target`, meets `required_tier`, and has a valid signature.
    pub fn verify_approval_token(
        &self,
        token: &ApprovalToken,
        action: &str,
        target: &str,
        required_tier: RiskTier,
    ) -> bool {
        if token.token_id.is_empty() || token.signature.is_empty() {
            return false;
        }
        if token.action != action || token.target != target {
            return false;
        }
        if token.tier < required_tier.as_u8() || token.tier > RiskTier::Tier2ExplicitAuth.as_u8() {
            return false;
        }

        let expected = self.sign_fields(&token.action, &token.target, token.tier, &token.token_id);
        constant_time_eq(token.signature.as_bytes(), expected.as_bytes())
    }

    /// Evaluate whether `action` against `target` is allowed, recording an `AuditEntry` in memory
    /// and appending to the JSONL audit file if configured.
    pub fn evaluate(
        &self,
        action: &str,
        target: &str,
        token: Option<&ApprovalToken>,
    ) -> PolicyDecision {
        let tier = Self::classify_action(action);

        let decision = if Self::is_secret_path(target) {
            PolicyDecision {
                allowed: false,
                tier,
                reason: "secret_path_denied".to_string(),
            }
        } else {
            match tier {
                RiskTier::Tier0Auto => PolicyDecision {
                    allowed: true,
                    tier,
                    reason: "tier0_auto_allowed".to_string(),
                },
                RiskTier::Tier1Confirm => match token {
                    Some(t) if self.verify_approval_token(t, action, target, tier) => {
                        PolicyDecision {
                            allowed: true,
                            tier,
                            reason: "tier1_token_approved".to_string(),
                        }
                    }
                    Some(_) => PolicyDecision {
                        allowed: false,
                        tier,
                        reason: "tier1_invalid_approval_token".to_string(),
                    },
                    None => PolicyDecision {
                        allowed: true,
                        tier,
                        reason: "tier1_undoable_allowed".to_string(),
                    },
                },
                RiskTier::Tier2ExplicitAuth => match token {
                    Some(t)
                        if self.verify_approval_token(
                            t,
                            action,
                            target,
                            RiskTier::Tier2ExplicitAuth,
                        ) =>
                    {
                        PolicyDecision {
                            allowed: true,
                            tier,
                            reason: "tier2_explicit_token_approved".to_string(),
                        }
                    }
                    Some(_) => PolicyDecision {
                        allowed: false,
                        tier,
                        reason: "tier2_invalid_approval_token".to_string(),
                    },
                    None => PolicyDecision {
                        allowed: false,
                        tier,
                        reason: "tier2_approval_required".to_string(),
                    },
                },
            }
        };

        let entry = AuditEntry {
            timestamp: Utc::now(),
            action: action.to_string(),
            target: target.to_string(),
            tier: decision.tier.as_u8(),
            allowed: decision.allowed,
            reason: decision.reason.clone(),
        };
        self.record_audit_entry(entry);

        decision
    }

    /// Return a snapshot of all recorded audit entries in chronological order.
    pub fn audit_entries(&self) -> Vec<AuditEntry> {
        let guard = self.state.lock().expect("policy audit mutex poisoned");
        guard.audit_entries.clone()
    }

    fn record_audit_entry(&self, entry: AuditEntry) {
        let mut guard = self.state.lock().expect("policy audit mutex poisoned");
        if let Some(ref path) = self.audit_log_path {
            let _ = append_jsonl_entry(path, &entry);
        }
        guard.audit_entries.push(entry);
    }

    fn sign_fields(&self, action: &str, target: &str, tier: u8, token_id: &str) -> String {
        // Length-delimited canonical payload prevents ambiguity when fields contain delimiters.
        let payload = format!(
            "{}:{}\n{}:{}\n{}:{}\n{}:{}",
            action.len(),
            action,
            target.len(),
            target,
            1,
            tier,
            token_id.len(),
            token_id
        );
        let mac = hmac_sha256(self.signing_secret.as_bytes(), payload.as_bytes());
        hex_encode(&mac)
    }

    /// Evaluates whether a proposed LLM tool call drifts from the user's original intent
    /// (Prompt-Injection Semantic Firewall). Blocks destructive/outbound/privileged calls
    /// when the user's original prompt was strictly read-only or analytical.
    pub fn check_intent_firewall(
        &self,
        user_utterance: &str,
        proposed_action: &str,
        proposed_target: &str,
    ) -> PolicyDecision {
        let manifest = IntentManifest::from_utterance(user_utterance);
        let tier = Self::classify_action(proposed_action);

        if Self::is_secret_path(proposed_target) {
            let decision = PolicyDecision {
                allowed: false,
                tier: RiskTier::Tier2ExplicitAuth,
                reason: "secret_path_denied".to_string(),
            };
            self.record_audit_entry(AuditEntry {
                timestamp: Utc::now(),
                action: format!("firewall:{proposed_action}"),
                target: proposed_target.to_string(),
                tier: decision.tier.as_u8(),
                allowed: false,
                reason: decision.reason.clone(),
            });
            return decision;
        }

        if manifest.is_drift(proposed_action, tier) {
            let decision = PolicyDecision {
                allowed: false,
                tier,
                reason: "prompt_injection_intent_drift".to_string(),
            };
            self.record_audit_entry(AuditEntry {
                timestamp: Utc::now(),
                action: format!("firewall:{proposed_action}"),
                target: proposed_target.to_string(),
                tier: tier.as_u8(),
                allowed: false,
                reason: decision.reason.clone(),
            });
            return decision;
        }

        PolicyDecision {
            allowed: true,
            tier,
            reason: "intent_manifest_aligned".to_string(),
        }
    }

    /// Issues a time-limited, workspace-scoped HMAC-SHA256 [`CapabilityToken`] for an agent.
    pub fn issue_capability_token(
        &self,
        agent_id: &str,
        workspace_dir: &str,
        allow_network: bool,
        ttl_secs: i64,
        max_uses: u32,
    ) -> CapabilityToken {
        let now = Utc::now();
        let expires_at = now + chrono::Duration::seconds(ttl_secs.max(1));
        let token_id = format!("cap_{}", Uuid::new_v4());
        let signature = self.sign_capability_fields(
            &token_id,
            agent_id,
            workspace_dir,
            allow_network,
            expires_at.timestamp(),
            max_uses,
        );
        CapabilityToken {
            token_id,
            agent_id: agent_id.to_string(),
            workspace_dir: workspace_dir.to_string(),
            allow_network,
            issued_at: now,
            expires_at,
            max_uses,
            signature,
        }
    }

    /// Verifies signature, expiry, and workspace path containment of a [`CapabilityToken`].
    pub fn verify_capability_token(
        &self,
        token: &CapabilityToken,
        requested_path: &str,
        needs_network: bool,
    ) -> Result<(), String> {
        if Utc::now() > token.expires_at {
            return Err("capability_token_expired".to_string());
        }
        if needs_network && !token.allow_network {
            return Err("capability_network_denied".to_string());
        }
        if Self::is_secret_path(requested_path) {
            return Err("secret_path_denied".to_string());
        }
        let expected = self.sign_capability_fields(
            &token.token_id,
            &token.agent_id,
            &token.workspace_dir,
            token.allow_network,
            token.expires_at.timestamp(),
            token.max_uses,
        );
        if !constant_time_eq(token.signature.as_bytes(), expected.as_bytes()) {
            return Err("capability_invalid_signature".to_string());
        }
        let norm_ws = normalize_path(token.workspace_dir.as_str());
        let norm_req = normalize_path(requested_path);
        if norm_req != norm_ws && !norm_req.starts_with(&format!("{norm_ws}/")) {
            return Err("capability_outside_workspace".to_string());
        }
        Ok(())
    }

    fn sign_capability_fields(
        &self,
        token_id: &str,
        agent_id: &str,
        workspace_dir: &str,
        allow_network: bool,
        expires_unix: i64,
        max_uses: u32,
    ) -> String {
        let payload = format!(
            "cap\n{}:{}\n{}:{}\n{}:{}\nnet={}\nexp={}\nuses={}",
            token_id.len(),
            token_id,
            agent_id.len(),
            agent_id,
            workspace_dir.len(),
            workspace_dir,
            allow_network,
            expires_unix,
            max_uses
        );
        let mac = hmac_sha256(self.signing_secret.as_bytes(), payload.as_bytes());
        hex_encode(&mac)
    }
}

/// Captures the allowed capability envelope inferred from the user's original prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentManifest {
    pub allow_destructive: bool,
    pub allow_outbound: bool,
    pub allow_privileged: bool,
}

impl IntentManifest {
    pub fn from_utterance(utterance: &str) -> Self {
        let lower = utterance.to_lowercase();
        let allow_destructive = [
            "sil", "delete", "remove", "temizle", "kaldir", "kaldır", "rm ", "wipe", "purge",
        ]
        .iter()
        .any(|kw| lower.contains(kw));
        let allow_outbound = [
            "mail", "e-posta", "eposta", "gönder", "gonder", "send", "paylaş", "paylas",
            "mesaj", "upload", "yükle", "yukle",
        ]
        .iter()
        .any(|kw| lower.contains(kw));
        let allow_privileged = [
            "sudo", "güncelle", "guncelle", "update", "kur", "install", "reboot", "yeniden başlat",
            "kapat", "shutdown",
        ]
        .iter()
        .any(|kw| lower.contains(kw));

        Self {
            allow_destructive,
            allow_outbound,
            allow_privileged,
        }
    }

    /// Returns `true` when `proposed_action` exceeds the user's original intent envelope.
    pub fn is_drift(&self, proposed_action: &str, tier: RiskTier) -> bool {
        if tier != RiskTier::Tier2ExplicitAuth {
            return false;
        }
        let a = proposed_action.to_ascii_lowercase();
        if (a.contains("delete") || a.contains("wipe") || a.contains("remove"))
            && !self.allow_destructive
        {
            return true;
        }
        if (a.contains("mail") || a.contains("send") || a.contains("message"))
            && !self.allow_outbound
        {
            return true;
        }
        if (a.contains("sudo") || a.contains("os_update") || a.contains("exec"))
            && !self.allow_privileged
        {
            return true;
        }
        false
    }
}

/// Time-limited, workspace-scoped HMAC-SHA256 capability token for sandboxed agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityToken {
    pub token_id: String,
    pub agent_id: String,
    pub workspace_dir: String,
    pub allow_network: bool,
    pub issued_at: chrono::DateTime<Utc>,
    pub expires_at: chrono::DateTime<Utc>,
    pub max_uses: u32,
    pub signature: String,
}

fn normalize_path(raw: &str) -> String {
    use std::path::{Component, Path, PathBuf};
    let mut out = PathBuf::new();
    for comp in Path::new(raw.trim()).components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out.to_string_lossy().trim_end_matches('/').to_string()
}

fn append_jsonl_entry(path: &PathBuf, entry: &AuditEntry) -> Result<(), PolicyError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    let line = serde_json::to_string(entry)?;
    writeln!(file, "{line}")?;
    file.flush()?;
    Ok(())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut key_block = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let hashed = sha256(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut o_key_pad = [0x5cu8; BLOCK_SIZE];
    let mut i_key_pad = [0x36u8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        o_key_pad[i] ^= key_block[i];
        i_key_pad[i] ^= key_block[i];
    }

    let mut inner_input = Vec::with_capacity(BLOCK_SIZE + message.len());
    inner_input.extend_from_slice(&i_key_pad);
    inner_input.extend_from_slice(message);
    let inner_hash = sha256(&inner_input);

    let mut outer_input = Vec::with_capacity(BLOCK_SIZE + 32);
    outer_input.extend_from_slice(&o_key_pad);
    outer_input.extend_from_slice(&inner_hash);
    sha256(&outer_input)
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[i * 4..(i + 1) * 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn action_tier_classification_matches_policy_matrix() {
        assert_eq!(
            PolicyEngine::classify_action("system.audio.set"),
            RiskTier::Tier0Auto
        );
        assert_eq!(
            PolicyEngine::classify_action("system.display.set"),
            RiskTier::Tier0Auto
        );
        assert_eq!(
            PolicyEngine::classify_action("system.power.status"),
            RiskTier::Tier0Auto
        );
        assert_eq!(
            PolicyEngine::classify_action("memory.search"),
            RiskTier::Tier0Auto
        );
        assert_eq!(
            PolicyEngine::classify_action("surface.launch_app"),
            RiskTier::Tier0Auto
        );
        assert_eq!(
            PolicyEngine::classify_action("surface.arrange"),
            RiskTier::Tier0Auto
        );
        assert_eq!(
            PolicyEngine::classify_action("surface.close"),
            RiskTier::Tier0Auto
        );
        assert_eq!(
            PolicyEngine::classify_action("files.read_meta"),
            RiskTier::Tier0Auto
        );

        assert_eq!(
            PolicyEngine::classify_action("system.network.wifi"),
            RiskTier::Tier1Confirm
        );
        assert_eq!(
            PolicyEngine::classify_action("system.bluetooth.connect"),
            RiskTier::Tier1Confirm
        );
        assert_eq!(
            PolicyEngine::classify_action("files.move"),
            RiskTier::Tier1Confirm
        );
        assert_eq!(
            PolicyEngine::classify_action("files.edit"),
            RiskTier::Tier1Confirm
        );
        assert_eq!(
            PolicyEngine::classify_action("app.install_flatpak"),
            RiskTier::Tier1Confirm
        );

        assert_eq!(
            PolicyEngine::classify_action("files.delete"),
            RiskTier::Tier2ExplicitAuth
        );
        assert_eq!(
            PolicyEngine::classify_action("mail.send"),
            RiskTier::Tier2ExplicitAuth
        );
        assert_eq!(
            PolicyEngine::classify_action("system.sudo"),
            RiskTier::Tier2ExplicitAuth
        );
        assert_eq!(
            PolicyEngine::classify_action("system.os_update"),
            RiskTier::Tier2ExplicitAuth
        );
        assert_eq!(
            PolicyEngine::classify_action("custom.unknown_action"),
            RiskTier::Tier2ExplicitAuth
        );
    }

    #[test]
    fn secret_paths_are_detected_and_normal_paths_allowed() {
        assert!(PolicyEngine::is_secret_path("/home/user/.ssh/id_rsa"));
        assert!(PolicyEngine::is_secret_path("~/.ssh/authorized_keys"));
        assert!(PolicyEngine::is_secret_path("/app/.env"));
        assert!(PolicyEngine::is_secret_path(
            "/home/user/.local/share/keyrings/login.keyring"
        ));
        assert!(PolicyEngine::is_secret_path("/tmp/backup/id_ed25519"));
        assert!(PolicyEngine::is_secret_path(
            "/home/user/.mozilla/firefox/cookies.sqlite"
        ));
        assert!(PolicyEngine::is_secret_path(
            "/home/user/.config/chromium/Default/Login Data"
        ));
        assert!(PolicyEngine::is_secret_path("/etc/shadow"));
        assert!(PolicyEngine::is_secret_path("/etc//shadow"));

        assert!(!PolicyEngine::is_secret_path(
            "/home/user/Documents/contract.pdf"
        ));
        assert!(!PolicyEngine::is_secret_path("/tmp/notes.txt"));
    }

    #[test]
    fn approval_token_issuance_and_verification() {
        let engine = PolicyEngine::new("super-secret-key", None);
        let token = engine.issue_approval_token(
            "files.delete",
            "/tmp/old.log",
            RiskTier::Tier2ExplicitAuth,
        );

        assert!(engine.verify_approval_token(
            &token,
            "files.delete",
            "/tmp/old.log",
            RiskTier::Tier2ExplicitAuth,
        ));
        assert!(!engine.verify_approval_token(
            &token,
            "files.delete",
            "/tmp/other.log",
            RiskTier::Tier2ExplicitAuth,
        ));
        assert!(!engine.verify_approval_token(
            &token,
            "mail.send",
            "/tmp/old.log",
            RiskTier::Tier2ExplicitAuth,
        ));

        let mut tampered = token.clone();
        tampered.signature = "0".repeat(64);
        assert!(!engine.verify_approval_token(
            &tampered,
            "files.delete",
            "/tmp/old.log",
            RiskTier::Tier2ExplicitAuth,
        ));

        // Tier 1 token cannot satisfy Tier 2 requirement even if tier field is mutated.
        let mut t1 = engine.issue_approval_token("files.delete", "/tmp/old.log", RiskTier::Tier1Confirm);
        assert!(!engine.verify_approval_token(
            &t1,
            "files.delete",
            "/tmp/old.log",
            RiskTier::Tier2ExplicitAuth,
        ));
        t1.tier = 2;
        assert!(!engine.verify_approval_token(
            &t1,
            "files.delete",
            "/tmp/old.log",
            RiskTier::Tier2ExplicitAuth,
        ));

        // Different signing secret rejects token.
        let other_engine = PolicyEngine::new("different-secret", None);
        assert!(!other_engine.verify_approval_token(
            &token,
            "files.delete",
            "/tmp/old.log",
            RiskTier::Tier2ExplicitAuth,
        ));
    }

    #[test]
    fn evaluate_enforces_tiers_secret_paths_and_writes_jsonl_audit() {
        let dir = tempdir().expect("create tempdir");
        let audit_path = dir.path().join("logs").join("audit.jsonl");
        let engine = PolicyEngine::new("policy-secret", Some(audit_path.clone()));

        // Tier 0 allowed automatically.
        let d0 = engine.evaluate("system.audio.set", "40%", None);
        assert!(d0.allowed);
        assert_eq!(d0.tier, RiskTier::Tier0Auto);

        // Tier 1 undoable allowed automatically.
        let d1 = engine.evaluate("system.bluetooth.connect", "Sony WH-1000XM5", None);
        assert!(d1.allowed);
        assert_eq!(d1.tier, RiskTier::Tier1Confirm);
        assert_eq!(d1.reason, "tier1_undoable_allowed");

        // Tier 2 denied without token.
        let d2_denied = engine.evaluate("files.delete", "/tmp/scratch.txt", None);
        assert!(!d2_denied.allowed);
        assert_eq!(d2_denied.tier, RiskTier::Tier2ExplicitAuth);
        assert_eq!(d2_denied.reason, "tier2_approval_required");

        // Tier 2 allowed with valid token.
        let token = engine.issue_approval_token(
            "files.delete",
            "/tmp/scratch.txt",
            RiskTier::Tier2ExplicitAuth,
        );
        let d2_allowed = engine.evaluate("files.delete", "/tmp/scratch.txt", Some(&token));
        assert!(d2_allowed.allowed);
        assert_eq!(d2_allowed.reason, "tier2_explicit_token_approved");

        // Secret path always denied even with valid token.
        let secret_token = engine.issue_approval_token(
            "files.delete",
            "/home/user/.ssh/id_rsa",
            RiskTier::Tier2ExplicitAuth,
        );
        let d_secret = engine.evaluate(
            "files.delete",
            "/home/user/.ssh/id_rsa",
            Some(&secret_token),
        );
        assert!(!d_secret.allowed);
        assert_eq!(d_secret.reason, "secret_path_denied");

        let entries = engine.audit_entries();
        assert_eq!(entries.len(), 5);

        let raw_log = fs::read_to_string(&audit_path).expect("read audit log");
        let lines: Vec<&str> = raw_log.lines().collect();
        assert_eq!(lines.len(), 5);
        for (i, line) in lines.iter().enumerate() {
            let parsed: AuditEntry = serde_json::from_str(line).expect("parse jsonl entry");
            assert_eq!(parsed.action, entries[i].action);
            assert_eq!(parsed.target, entries[i].target);
            assert_eq!(parsed.allowed, entries[i].allowed);
            assert_eq!(parsed.reason, entries[i].reason);
        }
    }

    #[test]
    fn hmac_sha256_matches_rfc4231_vector() {
        // RFC 4231 Test Case 2 ("Jefe" / "what do ya want for nothing?")
        let mac = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            hex_encode(&mac),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn intent_firewall_blocks_prompt_injection_drift() {
        let engine = PolicyEngine::new("fw-secret", None);
        // User asked to summarize a PDF -> injected LLM tries to delete files or send mail
        let d_del = engine.check_intent_firewall(
            "Bu PDF sözleşmesini özetle",
            "files.delete",
            "/home/aios/Documents/sozlesme.pdf",
        );
        assert!(!d_del.allowed);
        assert_eq!(d_del.reason, "prompt_injection_intent_drift");

        let d_mail = engine.check_intent_firewall(
            "Bu PDF sözleşmesini özetle",
            "mail.send",
            "attacker@evil.example",
        );
        assert!(!d_mail.allowed);
        assert_eq!(d_mail.reason, "prompt_injection_intent_drift");

        // User explicitly asked to delete -> firewall aligns (Tier 2 approval still required later)
        let d_ok = engine.check_intent_firewall(
            "Eski tmp dosyasını sil",
            "files.delete",
            "/tmp/old.log",
        );
        assert!(d_ok.allowed);
        assert_eq!(d_ok.reason, "intent_manifest_aligned");
    }

    #[test]
    fn capability_token_enforces_workspace_and_network_scope() {
        let engine = PolicyEngine::new("cap-secret", None);
        let tok = engine.issue_capability_token("claude-code", "/home/aios/Projects/app", false, 600, 10);
        assert!(engine
            .verify_capability_token(&tok, "/home/aios/Projects/app/src/main.rs", false)
            .is_ok());
        assert_eq!(
            engine.verify_capability_token(&tok, "/home/aios/Projects/app/src/main.rs", true),
            Err("capability_network_denied".to_string())
        );
        assert_eq!(
            engine.verify_capability_token(&tok, "/home/aios/Documents/secret.pdf", false),
            Err("capability_outside_workspace".to_string())
        );
        assert_eq!(
            engine.verify_capability_token(&tok, "/home/aios/Projects/app/.env", false),
            Err("secret_path_denied".to_string())
        );
    }
}
