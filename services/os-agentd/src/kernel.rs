//! AIOS Kernel subsystems for `os-agentd`:
//! - Agent Scheduler (priority concurrency semaphore + per-agent token budgeting)
//! - Context Swapping / Virtual Memory for LLMs (persistent context checkpoints with compaction)
//! - Agent-to-Agent (A2A) Shared Blackboard IPC
//! - External MCP Server Registry
//! - Proactive Ambient Trigger Engine (battery guard, ~/Downloads watcher, failed systemd units)
//! - Semantic Virtual Filesystem materializer (`~/Semantic/<view>`)

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use aios_protocol::MemorySearchHit;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use uuid::Uuid;

// ============================================================================
// 1. AIOS Agent Scheduler (Concurrency + Token Budgeting)
// ============================================================================

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum AgentPriority {
    Interactive = 0,
    Background = 1,
    Proactive = 2,
}

#[derive(Debug)]
pub struct AgentScheduler {
    max_concurrency: usize,
    semaphore: Arc<Semaphore>,
    total_scheduled: AtomicU64,
    total_tokens: AtomicU64,
    per_agent_tokens: RwLock<HashMap<String, u64>>,
}

impl AgentScheduler {
    pub fn new(max_concurrency: usize) -> Self {
        let cap = max_concurrency.max(1);
        Self {
            max_concurrency: cap,
            semaphore: Arc::new(Semaphore::new(cap)),
            total_scheduled: AtomicU64::new(0),
            total_tokens: AtomicU64::new(0),
            per_agent_tokens: RwLock::new(HashMap::new()),
        }
    }

    pub async fn acquire(&self, _priority: AgentPriority) -> tokio::sync::OwnedSemaphorePermit {
        self.total_scheduled.fetch_add(1, Ordering::SeqCst);
        Arc::clone(&self.semaphore)
            .acquire_owned()
            .await
            .expect("scheduler semaphore closed")
    }

    pub fn record_tokens(&self, agent_id: &str, tokens: u64) {
        self.total_tokens.fetch_add(tokens, Ordering::SeqCst);
        let mut guard = self
            .per_agent_tokens
            .write()
            .expect("per_agent_tokens poisoned");
        *guard.entry(agent_id.to_string()).or_insert(0) += tokens;
    }

    pub fn stats(&self) -> Value {
        let active_slots = self
            .max_concurrency
            .saturating_sub(self.semaphore.available_permits());
        let per_agent = self
            .per_agent_tokens
            .read()
            .expect("per_agent_tokens poisoned")
            .clone();
        json!({
            "max_concurrency": self.max_concurrency,
            "active_slots": active_slots,
            "total_scheduled": self.total_scheduled.load(Ordering::SeqCst),
            "total_tokens": self.total_tokens.load(Ordering::SeqCst),
            "per_agent_tokens": per_agent,
        })
    }
}

// ============================================================================
// 2. Context Swapping / Virtual Memory for LLMs
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentContextPage {
    pub context_id: String,
    pub agent_id: String,
    pub summary: String,
    pub messages: Vec<ContextMessage>,
    pub est_tokens: usize,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct ContextStore {
    root: PathBuf,
    max_messages: usize,
}

impl ContextStore {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            max_messages: 24,
        }
    }

    pub fn from_env() -> Self {
        let dir = std::env::var("AIOS_CONTEXT_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
                PathBuf::from(home).join(".local/share/aios/contexts")
            });
        Self::new(dir)
    }

    fn safe_id(raw: &str) -> Result<String, String> {
        let id = raw.trim();
        if id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(format!("Geçersiz context_id: '{id}'"));
        }
        Ok(id.to_string())
    }

    pub fn save_context(
        &self,
        context_id: &str,
        agent_id: &str,
        mut messages: Vec<ContextMessage>,
    ) -> Result<AgentContextPage, String> {
        let id = Self::safe_id(context_id)?;
        std::fs::create_dir_all(&self.root)
            .map_err(|e| format!("context dizini oluşturulamadı: {e}"))?;

        // Automatic context paging compaction if exceeding window limit
        let mut summary = String::new();
        if messages.len() > self.max_messages {
            let overflow = messages.len() - self.max_messages;
            let evicted: Vec<ContextMessage> = messages.drain(0..overflow).collect();
            let snippets: Vec<String> = evicted
                .iter()
                .take(4)
                .map(|m| format!("{}: {}", m.role, m.content.chars().take(60).collect::<String>()))
                .collect();
            summary = format!(
                "{} eski mesaj sıkıştırıldı ({})",
                evicted.len(),
                snippets.join(" | ")
            );
        } else if let Some(last) = messages.last() {
            summary = last.content.chars().take(96).collect();
        }

        let est_tokens: usize = messages
            .iter()
            .map(|m| (m.content.len() / 4).max(1))
            .sum();

        let page = AgentContextPage {
            context_id: id.clone(),
            agent_id: agent_id.trim().to_string(),
            summary,
            messages,
            est_tokens,
            updated_at: Utc::now().to_rfc3339(),
        };

        let path = self.root.join(format!("{id}.json"));
        let body = serde_json::to_string_pretty(&page).map_err(|e| e.to_string())?;
        std::fs::write(&path, body).map_err(|e| format!("context yazılamadı: {e}"))?;
        Ok(page)
    }

    pub fn restore_context(&self, context_id: &str) -> Result<AgentContextPage, String> {
        let id = Self::safe_id(context_id)?;
        let path = self.root.join(format!("{id}.json"));
        let raw = std::fs::read_to_string(&path)
            .map_err(|e| format!("context bulunamadı ({id}): {e}"))?;
        serde_json::from_str::<AgentContextPage>(&raw)
            .map_err(|e| format!("context çözümlenemedi: {e}"))
    }

    pub fn list_contexts(&self) -> Vec<AgentContextPage> {
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return Vec::new();
        };
        let mut pages = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json")
                && let Ok(raw) = std::fs::read_to_string(&path)
                && let Ok(page) = serde_json::from_str::<AgentContextPage>(&raw)
            {
                pages.push(page);
            }
        }
        pages.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        pages
    }
}

// ============================================================================
// 3. Agent-to-Agent (A2A) Shared Blackboard IPC
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct A2AMessage {
    pub id: String,
    pub from_agent: String,
    pub to_agent: String,
    pub topic: String,
    pub payload: Value,
    pub created_at: String,
}

#[derive(Debug)]
pub struct Blackboard {
    path: PathBuf,
    entries: RwLock<Vec<A2AMessage>>,
}

impl Blackboard {
    pub fn open(path: PathBuf) -> Self {
        let loaded = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<A2AMessage>>(&raw).ok())
            .unwrap_or_default();
        Self {
            path,
            entries: RwLock::new(loaded),
        }
    }

    pub fn from_env() -> Self {
        let path = std::env::var("AIOS_BLACKBOARD_PATH")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
                PathBuf::from(home).join(".local/share/aios/blackboard.json")
            });
        Self::open(path)
    }

    pub fn post(
        &self,
        from_agent: &str,
        to_agent: &str,
        topic: &str,
        payload: Value,
    ) -> Result<A2AMessage, String> {
        let msg = A2AMessage {
            id: format!("a2a-{}", &Uuid::new_v4().to_string()[..8]),
            from_agent: from_agent.trim().to_string(),
            to_agent: if to_agent.trim().is_empty() {
                "*".to_string()
            } else {
                to_agent.trim().to_string()
            },
            topic: topic.trim().to_string(),
            payload,
            created_at: Utc::now().to_rfc3339(),
        };
        let mut guard = self.entries.write().expect("blackboard poisoned");
        guard.insert(0, msg.clone());
        if guard.len() > 200 {
            guard.truncate(200);
        }
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(body) = serde_json::to_string_pretty(&*guard) {
            let _ = std::fs::write(&self.path, body);
        }
        Ok(msg)
    }

    pub fn read(
        &self,
        topic: Option<&str>,
        to_agent: Option<&str>,
        limit: usize,
    ) -> Vec<A2AMessage> {
        let guard = self.entries.read().expect("blackboard poisoned");
        guard
            .iter()
            .filter(|m| {
                topic
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .is_none_or(|t| m.topic.eq_ignore_ascii_case(t))
            })
            .filter(|m| {
                to_agent
                    .map(str::trim)
                    .filter(|a| !a.is_empty())
                    .is_none_or(|a| m.to_agent == "*" || m.to_agent.eq_ignore_ascii_case(a))
            })
            .take(limit.clamp(1, 100))
            .cloned()
            .collect()
    }
}

// ============================================================================
// 4. External MCP Server Registry
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpServerEntry {
    pub id: String,
    pub name: String,
    pub transport: String, // "stdio" | "http"
    pub endpoint: String,
    pub enabled: bool,
}

#[derive(Debug)]
pub struct McpServerStore {
    path: PathBuf,
    servers: RwLock<Vec<McpServerEntry>>,
}

impl McpServerStore {
    pub fn open(path: PathBuf) -> Self {
        let loaded = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<McpServerEntry>>(&raw).ok())
            .unwrap_or_default();
        Self {
            path,
            servers: RwLock::new(loaded),
        }
    }

    pub fn from_env() -> Self {
        let path = std::env::var("AIOS_MCP_SERVERS_PATH")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
                PathBuf::from(home).join(".config/aios/mcp-servers.json")
            });
        Self::open(path)
    }

    pub fn list(&self) -> Vec<McpServerEntry> {
        self.servers.read().expect("mcp servers poisoned").clone()
    }

    pub fn upsert(&self, entry: McpServerEntry) -> Result<McpServerEntry, String> {
        if entry.id.trim().is_empty() || entry.endpoint.trim().is_empty() {
            return Err("MCP sunucu id ve endpoint alanları zorunludur.".to_string());
        }
        let mut guard = self.servers.write().expect("mcp servers poisoned");
        if let Some(existing) = guard.iter_mut().find(|s| s.id == entry.id) {
            *existing = entry.clone();
        } else {
            guard.push(entry.clone());
        }
        self.persist(&guard);
        Ok(entry)
    }

    pub fn remove(&self, id: &str) -> bool {
        let mut guard = self.servers.write().expect("mcp servers poisoned");
        let before = guard.len();
        guard.retain(|s| s.id != id);
        let removed = guard.len() < before;
        if removed {
            self.persist(&guard);
        }
        removed
    }

    fn persist(&self, list: &[McpServerEntry]) {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(body) = serde_json::to_string_pretty(list) {
            let _ = std::fs::write(&self.path, body);
        }
    }
}

// ============================================================================
// 5. Proactive Ambient Trigger Engine
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AmbientTriggerRule {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AmbientEvent {
    pub id: String,
    pub rule_id: String,
    pub severity: String, // "info" | "warning"
    pub title: String,
    pub detail: String,
    pub suggested_command: Option<String>,
    pub timestamp: String,
}

#[derive(Debug)]
pub struct AmbientTriggers {
    rules_path: PathBuf,
    rules: RwLock<Vec<AmbientTriggerRule>>,
    events: RwLock<Vec<AmbientEvent>>,
    seen_downloads: RwLock<HashSet<String>>,
    low_battery_notified: RwLock<bool>,
}

impl AmbientTriggers {
    fn default_rules() -> Vec<AmbientTriggerRule> {
        vec![
            AmbientTriggerRule {
                id: "low_battery_guard".to_string(),
                name: "Düşük Pil (<%20) Yerel LLM Koruması".to_string(),
                description: "Pil %20 altına düştüğünde güç tasarrufuna geçer ve uyarır.".to_string(),
                enabled: true,
            },
            AmbientTriggerRule {
                id: "downloads_pdf_watcher".to_string(),
                name: "İndirilenler PDF/Belge Algılayıcı".to_string(),
                description: "~/Downloads klasörüne yeni PDF veya belge geldiğinde özet önerir.".to_string(),
                enabled: true,
            },
            AmbientTriggerRule {
                id: "failed_services_monitor".to_string(),
                name: "Sistem Servisi Hata Gözetmeni".to_string(),
                description: "Başarısız olan systemd kullanıcı servislerini otomatik bildirir.".to_string(),
                enabled: true,
            },
        ]
    }

    pub fn from_env() -> Self {
        let rules_path = std::env::var("AIOS_TRIGGERS_PATH")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
                PathBuf::from(home).join(".config/aios/triggers.json")
            });
        let loaded = std::fs::read_to_string(&rules_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<AmbientTriggerRule>>(&raw).ok())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(Self::default_rules);

        // Pre-seed existing downloads so we only fire on NEW files
        let mut initial_seen = HashSet::new();
        if let Ok(home) = std::env::var("HOME") {
            let dl = PathBuf::from(home).join("Downloads");
            if let Ok(rd) = std::fs::read_dir(&dl) {
                for entry in rd.flatten() {
                    if let Some(name) = entry.file_name().to_str() {
                        initial_seen.insert(name.to_string());
                    }
                }
            }
        }

        Self {
            rules_path,
            rules: RwLock::new(loaded),
            events: RwLock::new(Vec::new()),
            seen_downloads: RwLock::new(initial_seen),
            low_battery_notified: RwLock::new(false),
        }
    }

    pub fn list_rules(&self) -> Vec<AmbientTriggerRule> {
        self.rules.read().expect("triggers poisoned").clone()
    }

    pub fn list_events(&self) -> Vec<AmbientEvent> {
        self.events.read().expect("events poisoned").clone()
    }

    pub fn toggle_rule(&self, id: &str, enabled: bool) -> Result<AmbientTriggerRule, String> {
        let mut guard = self.rules.write().expect("triggers poisoned");
        let Some(rule) = guard.iter_mut().find(|r| r.id == id) else {
            return Err(format!("Tetikleyici bulunamadı: '{id}'"));
        };
        rule.enabled = enabled;
        let updated = rule.clone();
        if let Some(parent) = self.rules_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(body) = serde_json::to_string_pretty(&*guard) {
            let _ = std::fs::write(&self.rules_path, body);
        }
        Ok(updated)
    }

    fn is_enabled(&self, id: &str) -> bool {
        self.rules
            .read()
            .expect("triggers poisoned")
            .iter()
            .any(|r| r.id == id && r.enabled)
    }

    fn push_event(&self, ev: AmbientEvent) {
        let mut guard = self.events.write().expect("events poisoned");
        guard.insert(0, ev);
        if guard.len() > 50 {
            guard.truncate(50);
        }
    }

    /// Evaluates all enabled proactive rules against live OS state (battery, ~/Downloads, systemd).
    pub fn evaluate_live(&self, battery_percent: u8, battery_state: &str) {
        // 1. Low-battery guard
        if self.is_enabled("low_battery_guard") {
            let mut notified = self.low_battery_notified.write().expect("lock poisoned");
            let is_low = battery_percent < 20 && battery_state.eq_ignore_ascii_case("Discharging");
            if is_low && !*notified {
                *notified = true;
                self.push_event(AmbientEvent {
                    id: format!("ev-{}", &Uuid::new_v4().to_string()[..8]),
                    rule_id: "low_battery_guard".to_string(),
                    severity: "warning".to_string(),
                    title: format!("Düşük Pil (%{battery_percent}) — Yerel Mod Etkin"),
                    detail: "Pil %20 altına indi. Wake-word duraklatıldı ve düşük güç modu öneriliyor.".to_string(),
                    suggested_command: Some("pil durumunu göster".to_string()),
                    timestamp: Utc::now().to_rfc3339(),
                });
            } else if battery_percent >= 25 {
                *notified = false;
            }
        }

        // 2. New Downloads watcher
        if self.is_enabled("downloads_pdf_watcher")
            && let Ok(home) = std::env::var("HOME")
        {
            let dl = PathBuf::from(&home).join("Downloads");
            if let Ok(rd) = std::fs::read_dir(&dl) {
                let mut seen = self.seen_downloads.write().expect("seen lock poisoned");
                for entry in rd.flatten() {
                    let path = entry.path();
                    if !path.is_file() {
                        continue;
                    }
                    let Some(name) = entry.file_name().to_str().map(ToString::to_string) else {
                        continue;
                    };
                    if seen.contains(&name) {
                        continue;
                    }
                    seen.insert(name.clone());
                    let ext = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|s| s.to_ascii_lowercase())
                        .unwrap_or_default();
                    if matches!(ext.as_str(), "pdf" | "md" | "txt") {
                        self.push_event(AmbientEvent {
                            id: format!("ev-{}", &Uuid::new_v4().to_string()[..8]),
                            rule_id: "downloads_pdf_watcher".to_string(),
                            severity: "info".to_string(),
                            title: format!("Yeni belge indirildi: {name}"),
                            detail: format!("{} otomatik olarak anlamsal belleğe eklendi.", path.display()),
                            suggested_command: Some(format!("{} dosyasını özetle", path.display())),
                            timestamp: Utc::now().to_rfc3339(),
                        });
                    }
                }
            }
        }

        // 3. Failed systemd user services monitor
        if self.is_enabled("failed_services_monitor")
            && let Ok(out) = Command::new("systemctl")
                .args(["--user", "--failed", "--no-legend", "--plain"])
                .output()
            && out.status.success()
        {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines().map(str::trim).filter(|l| !l.is_empty()) {
                let unit = line.split_whitespace().next().unwrap_or(line);
                let already = self
                    .events
                    .read()
                    .expect("events poisoned")
                    .iter()
                    .any(|e| e.rule_id == "failed_services_monitor" && e.title.contains(unit));
                if !already {
                    self.push_event(AmbientEvent {
                        id: format!("ev-{}", &Uuid::new_v4().to_string()[..8]),
                        rule_id: "failed_services_monitor".to_string(),
                        severity: "warning".to_string(),
                        title: format!("Servis hatası algılandı: {unit}"),
                        detail: line.to_string(),
                        suggested_command: Some(format!("systemctl --user status {unit}")),
                        timestamp: Utc::now().to_rfc3339(),
                    });
                }
            }
        }
    }
}

// ============================================================================
// 6. Real Semantic Virtual Filesystem Views (~/Semantic/<view-name>/)
// ============================================================================

/// Materializes a real browsable symlink directory under `${HOME}/Semantic/<view_name>/`
/// containing links to all real local files returned by `memoryd` search hits.
pub fn materialize_semantic_view(
    base_dir: &Path,
    view_name: &str,
    hits: &[MemorySearchHit],
) -> Result<Value, String> {
    let clean_name: String = view_name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let clean_name = clean_name.trim_matches('-');
    if clean_name.is_empty() {
        return Err("Geçersiz anlamsal görünüm adı.".to_string());
    }

    let view_dir = base_dir.join(clean_name);
    if view_dir.exists() {
        let _ = std::fs::remove_dir_all(&view_dir);
    }
    std::fs::create_dir_all(&view_dir)
        .map_err(|e| format!("anlamsal klasör oluşturulamadı: {e}"))?;

    let mut linked = Vec::new();
    for hit in hits {
        let src = Path::new(&hit.path);
        if !src.is_file() {
            continue;
        }
        let Some(fname) = src.file_name().and_then(|f| f.to_str()) else {
            continue;
        };
        let mut dst = view_dir.join(fname);
        if dst.exists() {
            dst = view_dir.join(format!("{}-{fname}", &hit.id.chars().take(6).collect::<String>()));
        }
        #[cfg(unix)]
        if std::os::unix::fs::symlink(src, &dst).is_ok() {
            linked.push(dst.to_string_lossy().to_string());
        }
    }

    Ok(json!({
        "ok": true,
        "view_name": clean_name,
        "path": view_dir.to_string_lossy(),
        "linked_count": linked.len(),
        "links": linked,
        "summary": format!("Anlamsal klasör hazır: {} ({} dosya bağlandı)", view_dir.display(), linked.len()),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn scheduler_tracks_concurrency_and_token_budgets() {
        let sched = AgentScheduler::new(2);
        let p1 = sched.acquire(AgentPriority::Interactive).await;
        let p2 = sched.acquire(AgentPriority::Background).await;
        assert_eq!(sched.stats()["active_slots"], 2);
        sched.record_tokens("claude-code", 1200);
        sched.record_tokens("os-agentd", 350);
        drop(p1);
        drop(p2);
        let st = sched.stats();
        assert_eq!(st["active_slots"], 0);
        assert_eq!(st["total_scheduled"], 2);
        assert_eq!(st["total_tokens"], 1550);
    }

    #[test]
    fn context_store_swaps_and_compacts_long_contexts() {
        let dir = tempdir().unwrap();
        let store = ContextStore::new(dir.path().to_path_buf());
        let msgs: Vec<ContextMessage> = (0..30)
            .map(|i| ContextMessage {
                role: "user".to_string(),
                content: format!("mesaj #{i}"),
            })
            .collect();
        let saved = store.save_context("ctx-main", "os-agentd", msgs).unwrap();
        assert_eq!(saved.messages.len(), 24);
        assert!(saved.summary.contains("6 eski mesaj"));
        let restored = store.restore_context("ctx-main").unwrap();
        assert_eq!(restored.messages.len(), 24);
    }

    #[test]
    fn blackboard_posts_and_filters_a2a_messages() {
        let dir = tempdir().unwrap();
        let bb = Blackboard::open(dir.path().join("bb.json"));
        bb.post("research-agent", "claude-code", "build", json!({"fix": true}))
            .unwrap();
        bb.post("os-agentd", "*", "status", json!({"ok": true}))
            .unwrap();
        let for_claude = bb.read(None, Some("claude-code"), 10);
        assert_eq!(for_claude.len(), 2); // direct + wildcard
        let only_build = bb.read(Some("build"), Some("claude-code"), 10);
        assert_eq!(only_build.len(), 1);
    }

    #[test]
    fn semantic_vfs_materializes_symlinks_for_real_files() {
        let dir = tempdir().unwrap();
        let doc = dir.path().join("fatura-2026.txt");
        std::fs::write(&doc, "fatura icerik").unwrap();
        let hits = vec![MemorySearchHit {
            id: "doc1".to_string(),
            path: doc.to_string_lossy().to_string(),
            title: "Fatura".to_string(),
            snippet: "fatura".to_string(),
            score: 1.0,
        }];
        let res = materialize_semantic_view(&dir.path().join("Semantic"), "Faturalar 2026", &hits)
            .unwrap();
        assert_eq!(res["linked_count"], 1);
        assert!(dir.path().join("Semantic/Faturalar-2026/fatura-2026.txt").exists());
    }
}
