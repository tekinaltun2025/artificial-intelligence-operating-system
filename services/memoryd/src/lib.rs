//! Local hybrid semantic memory daemon library.

pub mod embeddings;
pub mod sqlite_store;
pub mod watcher;
pub use embeddings::{Embedder, LocalTrigramEmbedder, OpenAiCompatEmbedder};
pub use sqlite_store::SqliteFtsMemoryStore;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use aios_protocol::{
    read_ndjson, write_ndjson, JsonRpcRequest, JsonRpcResponse, MemoryDocument, MemorySearchHit,
    MemorySearchQuery,
};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use tokio::io::BufReader;
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

/// Trait abstracting local vector/keyword search indexes (ready for `sqlite-vec` / `FTS5` drop-in).
pub trait VectorIndex: Send + Sync {
    fn upsert(&mut self, doc: MemoryDocument) -> Result<(), String>;
    fn search(&self, query: &MemorySearchQuery) -> Vec<MemorySearchHit>;
    fn remove(&mut self, id: &str) -> bool;
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Hardcoded secret-path denylist refusing sensitive files, keys, and credential stores.
pub fn is_secret_path(path: &str) -> bool {
    let normalized = path.trim().replace('\\', "/");
    if normalized.is_empty() {
        return false;
    }

    if normalized == "/etc/shadow" || normalized.ends_with("/etc/shadow") {
        return true;
    }

    for segment in normalized.split('/').filter(|s| !s.is_empty()) {
        let lower = segment.to_ascii_lowercase();
        if segment == ".ssh"
            || lower == "keyrings"
            || segment == ".env"
            || segment.starts_with(".env.")
            || segment == "id_rsa"
            || segment.starts_with("id_rsa.")
            || segment == "id_ed25519"
            || segment.starts_with("id_ed25519.")
            || lower == "cookies.sqlite"
            || lower.starts_with("cookies.sqlite-")
            || lower == "login data"
        {
            return true;
        }
    }

    false
}

pub(crate) fn push_normalized_char(out: &mut String, ch: char) {
    if ch == 'İ' {
        out.push('i');
        return;
    }
    for lc in ch.to_lowercase() {
        if lc != '\u{0307}' {
            out.push(lc);
        }
    }
}

/// Tokenizes text using Unicode alphanumeric boundaries while preserving Turkish characters
/// (`ğüşıöçĞÜŞİÖÇ`) and normalizing `'İ'` cleanly without combining-dot splitting.
pub fn tokenize(text: &str) -> Vec<String> {
    tokenize_with_spans(text)
        .into_iter()
        .map(|(_, _, tok)| tok)
        .collect()
}

fn tokenize_with_spans(text: &str) -> Vec<(usize, usize, String)> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut start_byte = 0;

    for (idx, ch) in text.char_indices() {
        if ch.is_alphanumeric() {
            if current.is_empty() {
                start_byte = idx;
            }
            push_normalized_char(&mut current, ch);
        } else if !current.is_empty() {
            tokens.push((start_byte, idx, std::mem::take(&mut current)));
        }
    }

    if !current.is_empty() {
        tokens.push((start_byte, text.len(), current));
    }

    tokens
}

/// Extracts a concise UTF-8-safe snippet centered around the densest query term match.
pub fn extract_snippet(content: &str, query_tokens: &[String]) -> String {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let query_set: HashSet<&str> = query_tokens.iter().map(String::as_str).collect();
    let content_spans = tokenize_with_spans(trimmed);
    let match_offsets: Vec<usize> = content_spans
        .iter()
        .filter(|(_, _, tok)| query_set.contains(tok.as_str()))
        .map(|(start, _, _)| *start)
        .collect();

    const MAX_WINDOW_CHARS: usize = 160;
    const PREFIX_CHARS: usize = 50;

    if match_offsets.is_empty() {
        return slice_char_window(trimmed, 0, MAX_WINDOW_CHARS);
    }

    // Pick the match that maximizes hits within a 140-byte forward span.
    let mut best_offset = match_offsets[0];
    let mut best_count = 0usize;
    for (i, &start) in match_offsets.iter().enumerate() {
        let count = match_offsets[i..]
            .iter()
            .take_while(|&&pos| pos <= start + 140)
            .count();
        if count > best_count {
            best_count = count;
            best_offset = start;
        }
    }

    let char_positions: Vec<(usize, char)> = trimmed.char_indices().collect();
    let match_char_idx = char_positions
        .binary_search_by_key(&best_offset, |(byte_idx, _)| *byte_idx)
        .unwrap_or_else(|ins| ins.saturating_sub(1));

    let mut start_char = match_char_idx.saturating_sub(PREFIX_CHARS);
    // Snap backward/forward to whitespace so we avoid cutting a word when possible.
    if start_char > 0 {
        let search_limit = (start_char + 15).min(match_char_idx);
        if let Some(ws) = (start_char..search_limit).find(|&i| char_positions[i].1.is_whitespace()) {
            start_char = (ws + 1).min(match_char_idx);
        }
    }

    slice_char_window(trimmed, start_char, MAX_WINDOW_CHARS)
}

fn slice_char_window(text: &str, start_char: usize, max_chars: usize) -> String {
    let char_positions: Vec<(usize, char)> = text.char_indices().collect();
    let total_chars = char_positions.len();
    if total_chars == 0 || start_char >= total_chars {
        return String::new();
    }

    let mut end_char = (start_char + max_chars).min(total_chars);
    if end_char < total_chars {
        let min_end = (start_char + max_chars / 2).min(end_char);
        if let Some(ws) = (min_end..end_char)
            .rev()
            .find(|&i| char_positions[i].1.is_whitespace())
        {
            end_char = ws;
        }
    }

    let start_byte = char_positions[start_char].0;
    let end_byte = if end_char < total_chars {
        char_positions[end_char].0
    } else {
        text.len()
    };

    let core = text[start_byte..end_byte].trim();
    let mut out = String::new();
    if start_char > 0 {
        out.push_str("...");
    }
    out.push_str(core);
    if end_char < total_chars {
        out.push_str("...");
    }
    out
}

#[derive(Debug, Clone)]
struct IndexedDocument {
    doc: MemoryDocument,
    tf: HashMap<String, usize>,
    unique_terms: HashSet<String>,
    title_tokens: HashSet<String>,
    tag_tokens: HashSet<String>,
}

impl IndexedDocument {
    fn from_doc(doc: MemoryDocument) -> Self {
        let title_vec = tokenize(&doc.title);
        let tag_vec: Vec<String> = doc.tags.iter().flat_map(|t| tokenize(t)).collect();
        let content_vec = tokenize(&doc.content);

        let mut tf = HashMap::new();
        for tok in title_vec
            .iter()
            .chain(tag_vec.iter())
            .chain(content_vec.iter())
        {
            *tf.entry(tok.clone()).or_insert(0) += 1;
        }

        let unique_terms: HashSet<String> = tf.keys().cloned().collect();
        let title_tokens: HashSet<String> = title_vec.into_iter().collect();
        let tag_tokens: HashSet<String> = tag_vec.into_iter().collect();

        Self {
            doc,
            tf,
            unique_terms,
            title_tokens,
            tag_tokens,
        }
    }
}

/// In-memory hybrid TF-IDF + title/tag keyword boost index implementing `VectorIndex`.
#[derive(Debug, Default)]
pub struct HybridMemoryStore {
    docs: HashMap<String, IndexedDocument>,
    df: HashMap<String, usize>,
}

impl HybridMemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn idf(&self, term: &str) -> f64 {
        let n = self.docs.len() as f64;
        let df_t = self.df.get(term).copied().unwrap_or(0) as f64;
        ((n + 1.0) / (df_t + 1.0)).ln() + 1.0
    }
}

impl VectorIndex for HybridMemoryStore {
    fn upsert(&mut self, doc: MemoryDocument) -> Result<(), String> {
        if is_secret_path(&doc.path) {
            return Err(format!("refused to index secret path: {}", doc.path));
        }

        if let Some(old) = self.docs.remove(&doc.id) {
            for term in old.unique_terms {
                if let Some(count) = self.df.get_mut(&term) {
                    if *count <= 1 {
                        self.df.remove(&term);
                    } else {
                        *count -= 1;
                    }
                }
            }
        }

        let indexed = IndexedDocument::from_doc(doc);
        for term in &indexed.unique_terms {
            *self.df.entry(term.clone()).or_insert(0) += 1;
        }
        self.docs.insert(indexed.doc.id.clone(), indexed);
        Ok(())
    }

    fn search(&self, query: &MemorySearchQuery) -> Vec<MemorySearchHit> {
        if query.limit == 0 || self.docs.is_empty() {
            return Vec::new();
        }

        let query_tokens = tokenize(&query.query);
        if query_tokens.is_empty() {
            return Vec::new();
        }

        let mut q_tf: HashMap<String, usize> = HashMap::new();
        for tok in &query_tokens {
            *q_tf.entry(tok.clone()).or_insert(0) += 1;
        }

        let mut q_weights: HashMap<&str, f64> = HashMap::with_capacity(q_tf.len());
        let mut q_norm_sq = 0.0;
        for (term, &count) in &q_tf {
            let tf_w = 1.0 + (count as f64).ln();
            let w = tf_w * self.idf(term);
            q_norm_sq += w * w;
            q_weights.insert(term.as_str(), w);
        }
        let q_norm = q_norm_sq.sqrt();
        if q_norm == 0.0 {
            return Vec::new();
        }

        let unique_q_len = q_tf.len() as f64;
        let mut hits = Vec::new();

        for indexed in self.docs.values() {
            let mut dot = 0.0;
            for (term, &q_w) in &q_weights {
                if let Some(&d_count) = indexed.tf.get(*term) {
                    let d_tf = 1.0 + (d_count as f64).ln();
                    let d_w = d_tf * self.idf(term);
                    dot += q_w * d_w;
                }
            }

            if dot == 0.0 {
                continue;
            }

            let d_norm_sq: f64 = indexed
                .tf
                .iter()
                .map(|(term, &count)| {
                    let d_tf = 1.0 + (count as f64).ln();
                    let d_w = d_tf * self.idf(term);
                    d_w * d_w
                })
                .sum();
            let d_norm = d_norm_sq.sqrt();
            if d_norm == 0.0 {
                continue;
            }

            let cosine = dot / (q_norm * d_norm);
            let title_matches = q_tf
                .keys()
                .filter(|t| indexed.title_tokens.contains(*t))
                .count() as f64;
            let tag_matches = q_tf
                .keys()
                .filter(|t| indexed.tag_tokens.contains(*t))
                .count() as f64;

            let title_boost = 0.35 * (title_matches / unique_q_len);
            let tag_boost = 0.25 * (tag_matches / unique_q_len);
            let score = cosine + title_boost + tag_boost;

            let snippet = extract_snippet(&indexed.doc.content, &query_tokens);
            hits.push(MemorySearchHit {
                id: indexed.doc.id.clone(),
                path: indexed.doc.path.clone(),
                title: indexed.doc.title.clone(),
                snippet,
                score,
            });
        }

        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.id.cmp(&b.id))
        });
        hits.truncate(query.limit);
        hits
    }

    fn remove(&mut self, id: &str) -> bool {
        let Some(old) = self.docs.remove(id) else {
            return false;
        };
        for term in old.unique_terms {
            if let Some(count) = self.df.get_mut(&term) {
                if *count <= 1 {
                    self.df.remove(&term);
                } else {
                    *count -= 1;
                }
            }
        }
        true
    }

    fn len(&self) -> usize {
        self.docs.len()
    }
}

/// Semantic memory daemon exposing `index_document`, `search`, and a JSON-RPC 2.0 UDS server.
pub struct MemoryDaemon {
    index: RwLock<Box<dyn VectorIndex>>,
}

impl Default for MemoryDaemon {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryDaemon {
    pub fn new() -> Self {
        Self::with_index(Box::new(HybridMemoryStore::new()))
    }

    pub fn with_index(index: Box<dyn VectorIndex>) -> Self {
        Self {
            index: RwLock::new(index),
        }
    }

    pub async fn index_document(&self, doc: MemoryDocument) -> Result<(), String> {
        if is_secret_path(&doc.path) {
            return Err(format!("refused to index secret path: {}", doc.path));
        }
        let mut guard = self.index.write().await;
        guard.upsert(doc)
    }

    pub async fn remove_document(&self, id: &str) -> bool {
        let mut guard = self.index.write().await;
        guard.remove(id)
    }

    pub async fn search(&self, query: MemorySearchQuery) -> Vec<MemorySearchHit> {
        let guard = self.index.read().await;
        guard.search(&query)
    }

    pub async fn document_count(&self) -> usize {
        let guard = self.index.read().await;
        guard.len()
    }

    /// Recursively walks `root`, skipping hidden/system directories and secret paths,
    /// indexing `.md`, `.txt`, `.json`, `.rs`, `.toml` (<= 512 KB) and `.pdf` (<= 10 MB via `pdftotext`).
    pub async fn index_directory(&self, root: &Path) -> Result<usize, String> {
        let root_buf = root.to_path_buf();
        let docs = tokio::task::spawn_blocking(move || collect_directory_documents(&root_buf))
            .await
            .map_err(|err| format!("directory walk task failed: {err}"))??;

        let mut indexed = 0usize;
        let mut guard = self.index.write().await;
        for doc in docs {
            guard.upsert(doc)?;
            indexed += 1;
        }
        Ok(indexed)
    }

    async fn handle_rpc(self: &Arc<Self>, req: JsonRpcRequest) -> JsonRpcResponse {
        match req.method.as_str() {
            "memory.index" => {
                let doc_value = req.params.get("document").unwrap_or(&req.params);
                let doc: MemoryDocument = match serde_json::from_value(doc_value.clone()) {
                    Ok(doc) => doc,
                    Err(err) => {
                        return JsonRpcResponse::err(
                            req.id,
                            -32602,
                            format!("Invalid MemoryDocument params: {err}"),
                            None,
                        );
                    }
                };
                let doc_id = doc.id.clone();
                match self.index_document(doc).await {
                    Ok(()) => JsonRpcResponse::ok(
                        req.id,
                        json!({
                            "indexed": true,
                            "id": doc_id,
                        }),
                    ),
                    Err(err) => JsonRpcResponse::err(req.id, -32003, err, None),
                }
            }
            "memory.search" => {
                let query: MemorySearchQuery = match serde_json::from_value(req.params) {
                    Ok(query) => query,
                    Err(err) => {
                        return JsonRpcResponse::err(
                            req.id,
                            -32602,
                            format!("Invalid MemorySearchQuery params: {err}"),
                            None,
                        );
                    }
                };
                let hits = self.search(query).await;
                let hits_val: Value = serde_json::to_value(&hits).unwrap_or_else(|_| json!([]));
                JsonRpcResponse::ok(req.id, json!({ "hits": hits_val }))
            }
            "memory.stats" => {
                let count = self.document_count().await;
                let watched_dirs: Vec<String> = std::env::var("AIOS_WATCH_DIR")
                    .unwrap_or_default()
                    .split(':')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .collect();
                JsonRpcResponse::ok(
                    req.id,
                    json!({
                        "document_count": count,
                        "watched_dirs": watched_dirs,
                    }),
                )
            }
            other => JsonRpcResponse::err(
                req.id,
                -32601,
                format!("Method not found: {other}"),
                None,
            ),
        }
    }

    async fn serve_connection(self: Arc<Self>, stream: UnixStream) {
        let mut reader = BufReader::new(stream);

        loop {
            match read_ndjson::<JsonRpcRequest, _>(&mut reader).await {
                Ok(Some(req)) => {
                    if req.jsonrpc != "2.0" {
                        let resp = JsonRpcResponse::err(
                            req.id,
                            -32600,
                            format!("Invalid JSON-RPC version: {}", req.jsonrpc),
                            None,
                        );
                        if write_ndjson(reader.get_mut(), &resp).await.is_err() {
                            break;
                        }
                        continue;
                    }
                    let resp = self.handle_rpc(req).await;
                    if write_ndjson(reader.get_mut(), &resp).await.is_err() {
                        break;
                    }
                }
                Ok(None) => break,
                Err(err) => {
                    debug!(error = %err, "failed to parse NDJSON request on memoryd UDS");
                    let resp = JsonRpcResponse::err("", -32700, format!("Parse error: {err}"), None);
                    let _ = write_ndjson(reader.get_mut(), &resp).await;
                    break;
                }
            }
        }
    }

    /// Serves JSON-RPC 2.0 NDJSON requests over a Unix Domain Socket.
    pub async fn serve_uds(
        self: Arc<Self>,
        socket_path: PathBuf,
    ) -> std::io::Result<tokio::task::JoinHandle<()>> {
        if let Some(parent) = socket_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        if socket_path.exists() {
            let _ = std::fs::remove_file(&socket_path);
        }

        let listener = UnixListener::bind(&socket_path)?;
        info!(path = %socket_path.display(), "memoryd UDS server listening");

        let handle = tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        let daemon = Arc::clone(&self);
                        tokio::spawn(async move {
                            daemon.serve_connection(stream).await;
                        });
                    }
                    Err(err) => {
                        warn!(error = %err, "memoryd UDS accept error");
                        break;
                    }
                }
            }
        });

        Ok(handle)
    }
}

const MAX_INDEXED_FILE_BYTES: u64 = 512 * 1024;
const MAX_INDEXED_PDF_BYTES: u64 = 10 * 1024 * 1024;
const INDEXABLE_EXTENSIONS: &[&str] = &[
    "md", "txt", "json", "rs", "toml", "pdf", "py", "ts", "tsx", "js", "sh", "yaml", "yml",
];
const SKIPPED_DIR_NAMES: &[&str] = &[".git", "target", "node_modules", ".ssh"];

/// Extracts UTF-8 text from a `.pdf` file using `pdftotext -enc UTF-8 <path> -`.
pub fn extract_pdf_text(path: &Path) -> Result<String, String> {
    let output = std::process::Command::new("pdftotext")
        .arg("-enc")
        .arg("UTF-8")
        .arg(path)
        .arg("-")
        .output()
        .map_err(|err| format!("failed to execute pdftotext for '{}': {err}", path.display()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "pdftotext failed for '{}' (status {}): {}",
            path.display(),
            output.status,
            stderr.trim()
        ));
    }

    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(format!(
            "pdftotext produced empty text for '{}'",
            path.display()
        ));
    }

    Ok(trimmed.to_string())
}

pub(crate) fn should_skip_dir_name(name: &str) -> bool {
    name.starts_with('.') || SKIPPED_DIR_NAMES.contains(&name)
}

pub(crate) fn is_supported_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .is_some_and(|ext| INDEXABLE_EXTENSIONS.contains(&ext.as_str()))
}

fn lexical_normalize(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub(crate) fn normalize_path_for_id(path: &Path) -> PathBuf {
    if let Ok(canon) = std::fs::canonicalize(path) {
        return canon;
    }

    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(path)
    } else {
        path.to_path_buf()
    };

    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    let mut cursor = abs.as_path();
    loop {
        if let Ok(canon) = std::fs::canonicalize(cursor) {
            let mut out = canon;
            for seg in tail.into_iter().rev() {
                out.push(seg);
            }
            return lexical_normalize(&out);
        }
        let Some(name) = cursor.file_name() else {
            return lexical_normalize(&abs);
        };
        tail.push(name.to_os_string());
        let Some(parent) = cursor.parent() else {
            return lexical_normalize(&abs);
        };
        cursor = parent;
    }
}

pub(crate) fn document_id_for_path(path: &Path) -> String {
    let norm = normalize_path_for_id(path);
    format!("file:{}", norm.to_string_lossy())
}

pub(crate) fn read_indexable_file(path: &Path) -> Option<MemoryDocument> {
    let norm = normalize_path_for_id(path);
    let path_str = norm.to_string_lossy().to_string();
    if is_secret_path(&path_str) {
        return None;
    }

    let meta = std::fs::symlink_metadata(&norm).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }

    let name_str = norm.file_name()?.to_string_lossy();
    if name_str.starts_with('.') {
        return None;
    }

    let ext = norm
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())?;
    if !INDEXABLE_EXTENSIONS.contains(&ext.as_str()) {
        return None;
    }

    let max_bytes = if ext == "pdf" {
        MAX_INDEXED_PDF_BYTES
    } else {
        MAX_INDEXED_FILE_BYTES
    };
    if meta.len() > max_bytes {
        return None;
    }

    let content = if ext == "pdf" {
        match extract_pdf_text(&norm) {
            Ok(text) => text,
            Err(err) => {
                warn!(path = %norm.display(), error = %err, "failed to extract PDF text");
                return None;
            }
        }
    } else {
        std::fs::read_to_string(&norm).ok()?
    };
    let updated_at = meta
        .modified()
        .ok()
        .map(DateTime::<Utc>::from)
        .unwrap_or_else(Utc::now);

    Some(MemoryDocument {
        id: format!("file:{path_str}"),
        path: path_str,
        title: name_str.to_string(),
        content,
        tags: vec![ext],
        updated_at,
    })
}

fn collect_directory_documents(root: &Path) -> Result<Vec<MemoryDocument>, String> {
    if !root.exists() {
        return Err(format!("directory does not exist: {}", root.display()));
    }
    if !root.is_dir() {
        return Err(format!("path is not a directory: {}", root.display()));
    }
    if is_secret_path(&root.to_string_lossy()) {
        return Err(format!("refused to index secret directory: {}", root.display()));
    }

    let mut docs = Vec::new();
    let mut stack = vec![root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(err) => {
                warn!(path = %dir.display(), error = %err, "failed to read directory during indexing");
                continue;
            }
        };

        for entry in entries.flatten() {
            let path = entry.path();
            let path_str = path.to_string_lossy().to_string();
            if is_secret_path(&path_str) {
                continue;
            }

            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }

            let file_name = entry.file_name();
            let name_str = file_name.to_string_lossy();

            if file_type.is_dir() {
                if !should_skip_dir_name(&name_str) {
                    stack.push(path);
                }
                continue;
            }

            if !file_type.is_file() || name_str.starts_with('.') {
                continue;
            }

            if let Some(doc) = read_indexable_file(&path) {
                docs.push(doc);
            }
        }
    }

    Ok(docs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aios_protocol::uds_rpc_call;
    use chrono::Utc;
    use tempfile::tempdir;

    fn sample_doc(id: &str, path: &str, title: &str, content: &str, tags: &[&str]) -> MemoryDocument {
        MemoryDocument {
            id: id.to_string(),
            path: path.to_string(),
            title: title.to_string(),
            content: content.to_string(),
            tags: tags.iter().map(|s| (*s).to_string()).collect(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn turkish_tokenization_preserves_unicode_and_handles_dotted_i() {
        let tokens = tokenize("İstanbul'da güvenli öğrenme, çalışma ve şifre yönetimi!");
        assert_eq!(
            tokens,
            vec![
                "istanbul",
                "da",
                "güvenli",
                "öğrenme",
                "çalışma",
                "ve",
                "şifre",
                "yönetimi"
            ]
        );
    }

    #[test]
    fn secret_path_denylist_blocks_sensitive_locations_without_false_positives() {
        assert!(is_secret_path("/home/user/.ssh/id_rsa"));
        assert!(is_secret_path(".ssh/id_rsa"));
        assert!(is_secret_path("/home/user/project/.env"));
        assert!(is_secret_path("/home/user/project/.env.production"));
        assert!(is_secret_path("/home/user/.local/share/keyrings/login.keyring"));
        assert!(is_secret_path("/home/user/.ssh/id_ed25519"));
        assert!(is_secret_path("/home/user/.mozilla/firefox/default/cookies.sqlite"));
        assert!(is_secret_path("/home/user/.config/chromium/Default/Login Data"));
        assert!(is_secret_path("/etc/shadow"));

        assert!(!is_secret_path("/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf"));
        assert!(!is_secret_path("/home/user/notes/environment_architecture.md"));
        assert!(!is_secret_path("/home/user/docs/ssh_guide.md"));
    }

    #[tokio::test]
    async fn turkish_and_english_search_relevance_and_snippet_extraction() {
        let daemon = MemoryDaemon::new();

        daemon
            .index_document(sample_doc(
                "doc_contract_tr",
                "/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf",
                "2026 Tedarik Sözleşmesi",
                "Bölüm 1: Taraflar arasındaki genel hükümler. \
                 Bölüm 2: Ödeme takvimi otuz gün olarak belirlenmiştir. \
                 Madde 7.2: Tek taraflı fesih cezası %20 oranında uygulanır ve yazılı bildirim gerektirir.",
                &["sözleşme", "hukuk", "pdf"],
            ))
            .await
            .unwrap();

        daemon
            .index_document(sample_doc(
                "doc_pipewire_en",
                "/home/user/Notes/audio_pipeline.md",
                "Laptop PipeWire AEC Notes",
                "Configure WebRTC acoustic echo cancellation and RNNoise suppression \
                 for low-latency laptop microphone capture during barge-in.",
                &["audio", "pipewire", "barge-in"],
            ))
            .await
            .unwrap();

        daemon
            .index_document(sample_doc(
                "doc_cooking_tr",
                "/home/user/Notes/tarifler.md",
                "Akşam Yemeği Notları",
                "Zeytinyağlı enginar ve mercimek çorbası tarifi.",
                &["mutfak"],
            ))
            .await
            .unwrap();

        // Turkish query with Turkish characters (`ş`, `ı`, `ö`, `ğ`, `ç`, `ü`).
        let tr_hits = daemon
            .search(MemorySearchQuery {
                query: "fesih cezası sözleşme".to_string(),
                limit: 5,
            })
            .await;
        assert!(!tr_hits.is_empty());
        assert_eq!(tr_hits[0].id, "doc_contract_tr");
        assert!(tr_hits[0].snippet.contains("fesih cezası"));
        assert!(tr_hits[0].score > 0.0);

        // English query with title/tag boost.
        let en_hits = daemon
            .search(MemorySearchQuery {
                query: "PipeWire echo cancellation".to_string(),
                limit: 5,
            })
            .await;
        assert_eq!(en_hits.len(), 1);
        assert_eq!(en_hits[0].id, "doc_pipewire_en");
        assert!(en_hits[0].snippet.to_lowercase().contains("echo cancellation"));
    }

    #[tokio::test]
    async fn daemon_and_uds_strictly_reject_secret_paths_with_minus_32003() {
        let daemon = Arc::new(MemoryDaemon::new());

        let err_ssh = daemon
            .index_document(sample_doc(
                "secret_1",
                "/home/user/.ssh/id_rsa",
                "Private Key",
                "-----BEGIN OPENSSH PRIVATE KEY-----",
                &[],
            ))
            .await
            .unwrap_err();
        assert!(err_ssh.contains("secret path"));

        let err_env = daemon
            .index_document(sample_doc(
                "secret_2",
                "/home/user/app/.env",
                "Env",
                "API_KEY=secret",
                &[],
            ))
            .await
            .unwrap_err();
        assert!(err_env.contains("secret path"));

        // Verify over UDS JSON-RPC 2.0 NDJSON.
        let dir = tempdir().unwrap();
        let sock = dir.path().join("memoryd.sock");
        let server = Arc::clone(&daemon).serve_uds(sock.clone()).await.unwrap();

        let secret_doc = sample_doc(
            "secret_3",
            ".ssh/id_rsa",
            "Key",
            "SECRET",
            &[],
        );
        let resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new("memory.index", serde_json::to_value(&secret_doc).unwrap()),
        )
        .await
        .unwrap();
        let rpc_err = resp.error.expect("secret path must return JSON-RPC error");
        assert_eq!(rpc_err.code, -32003);

        // Index a safe document and search for it over UDS.
        let safe_doc = sample_doc(
            "safe_1",
            "/home/user/Documents/güvenlik_özeti.md",
            "Güvenlik Özeti",
            "İstanbul ofisi ağ yapılandırması ve yedekleme planı.",
            &["güvenlik", "istanbul"],
        );
        let ok_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new("memory.index", serde_json::to_value(&safe_doc).unwrap()),
        )
        .await
        .unwrap();
        assert_eq!(ok_resp.result.unwrap()["indexed"], true);

        let search_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new(
                "memory.search",
                json!({ "query": "İstanbul yedekleme", "limit": 3 }),
            ),
        )
        .await
        .unwrap();
        let hits = search_resp.result.unwrap()["hits"].as_array().unwrap().clone();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0]["id"], "safe_1");

        server.abort();
    }

    #[tokio::test]
    async fn upsert_replaces_existing_doc_and_title_boost_ranks_higher() {
        let daemon = MemoryDaemon::new();
        daemon
            .index_document(sample_doc(
                "doc_a",
                "/home/user/notes/a.md",
                "Genel Notlar",
                "Bugün güneşli bir gün ve batarya ömrü test edildi.",
                &["günlük"],
            ))
            .await
            .unwrap();
        daemon
            .index_document(sample_doc(
                "doc_b",
                "/home/user/notes/b.md",
                "Batarya Politikası",
                "Dizüstü bilgisayarda batarya %20 altına inince wake-word durur.",
                &["batarya", "güç"],
            ))
            .await
            .unwrap();

        let hits = daemon
            .search(MemorySearchQuery {
                query: "batarya".to_string(),
                limit: 2,
            })
            .await;
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].id, "doc_b");

        // Re-index doc_a replacing content so old terms no longer match.
        daemon
            .index_document(sample_doc(
                "doc_a",
                "/home/user/notes/a.md",
                "Güncel Notlar",
                "Artık burada sadece ağ yapılandırması var.",
                &["ağ"],
            ))
            .await
            .unwrap();

        let hits_after = daemon
            .search(MemorySearchQuery {
                query: "batarya".to_string(),
                limit: 5,
            })
            .await;
        assert_eq!(hits_after.len(), 1);
        assert_eq!(hits_after[0].id, "doc_b");
    }

    #[test]
    fn extract_pdf_text_returns_clear_error_for_invalid_pdf() {
        let dir = tempdir().unwrap();
        let bad_pdf = dir.path().join("broken.pdf");
        std::fs::write(&bad_pdf, b"not a valid pdf file").unwrap();

        let err = extract_pdf_text(&bad_pdf).unwrap_err();
        assert!(
            err.contains("pdftotext"),
            "expected clear pdftotext error message, got: {err}"
        );
        assert!(read_indexable_file(&bad_pdf).is_none());
    }
}
