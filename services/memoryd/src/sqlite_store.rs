//! Persistent SQLite + FTS5 + dense vector RRF memory store implementing `VectorIndex`.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

use aios_protocol::{MemoryDocument, MemorySearchHit, MemorySearchQuery};
use rusqlite::{params, Connection};

use crate::embeddings::{
    cosine_similarity, decode_embedding_blob, encode_embedding_blob, Embedder, LocalTrigramEmbedder,
};
use crate::{extract_snippet, is_secret_path, push_normalized_char, tokenize, VectorIndex};

const RRF_K: f64 = 60.0;
const DENSE_COSINE_THRESHOLD: f32 = 0.08;

/// Persistent SQLite + FTS5 (`unicode61`) + dense vector RRF memory index implementing `VectorIndex`.
pub struct SqliteFtsMemoryStore {
    conn: Mutex<Connection>,
    embedder: Arc<dyn Embedder>,
}

impl std::fmt::Debug for SqliteFtsMemoryStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SqliteFtsMemoryStore")
            .field("dims", &self.embedder.dims())
            .finish_non_exhaustive()
    }
}

impl SqliteFtsMemoryStore {
    /// Opens (or creates) a persistent SQLite FTS5 + vector memory database at `path`.
    pub fn open(path: &Path) -> Result<Self, String> {
        Self::open_with_embedder(path, Arc::new(LocalTrigramEmbedder::default()))
    }

    /// Opens (or creates) a persistent SQLite FTS5 + vector memory database with a custom `Embedder`.
    pub fn open_with_embedder(path: &Path, embedder: Arc<dyn Embedder>) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|err| {
                    format!(
                        "failed to create directory '{}' for SQLite memory store: {err}",
                        parent.display()
                    )
                })?;
            }
        }

        let conn = Connection::open(path).map_err(|err| {
            format!(
                "failed to open SQLite memory database '{}': {err}",
                path.display()
            )
        })?;

        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        let _ = conn.pragma_update(None, "synchronous", "NORMAL");

        Self::from_connection(conn, embedder)
    }

    /// Opens an in-memory SQLite FTS5 + vector database (useful for ephemeral runs and tests).
    pub fn open_in_memory() -> Result<Self, String> {
        Self::open_in_memory_with_embedder(Arc::new(LocalTrigramEmbedder::default()))
    }

    /// Opens an in-memory SQLite FTS5 + vector database with a custom `Embedder`.
    pub fn open_in_memory_with_embedder(embedder: Arc<dyn Embedder>) -> Result<Self, String> {
        let conn = Connection::open_in_memory()
            .map_err(|err| format!("failed to open in-memory SQLite database: {err}"))?;
        Self::from_connection(conn, embedder)
    }

    fn from_connection(conn: Connection, embedder: Arc<dyn Embedder>) -> Result<Self, String> {
        Self::init_schema(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            embedder,
        })
    }

    fn init_schema(conn: &Connection) -> Result<(), String> {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS documents (
                id TEXT PRIMARY KEY,
                path TEXT NOT NULL,
                title TEXT NOT NULL,
                content TEXT NOT NULL,
                tags_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS documents_fts USING fts5(
                id UNINDEXED,
                title,
                content,
                tags,
                tokenize='unicode61'
            );

            CREATE TABLE IF NOT EXISTS document_vectors (
                id TEXT PRIMARY KEY,
                embedding BLOB NOT NULL
            );
            "#,
        )
        .map_err(|err| format!("failed to initialize SQLite FTS5 schema: {err}"))
    }

    fn build_fts_query(query_tokens: &[String]) -> Option<String> {
        if query_tokens.is_empty() {
            return None;
        }

        let mut seen = HashSet::with_capacity(query_tokens.len());
        let mut terms = Vec::with_capacity(query_tokens.len());
        for tok in query_tokens {
            if seen.insert(tok.as_str()) {
                let escaped = tok.replace('"', "\"\"");
                terms.push(format!("\"{escaped}\""));
            }
        }

        if terms.is_empty() {
            None
        } else {
            Some(terms.join(" OR "))
        }
    }

    fn normalize_for_substring(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for ch in text.chars() {
            push_normalized_char(&mut out, ch);
        }
        out
    }

    fn compute_boosts(
        query_tokens: &[String],
        title: &str,
        content: &str,
        tags: &[String],
    ) -> (f64, f64, f64) {
        if query_tokens.is_empty() {
            return (0.0, 0.0, 0.0);
        }

        let unique_q: HashSet<&str> = query_tokens.iter().map(String::as_str).collect();
        let q_len = unique_q.len() as f64;

        let title_tokens: HashSet<String> = tokenize(title).into_iter().collect();
        let tag_tokens: HashSet<String> = tags.iter().flat_map(|t| tokenize(t)).collect();
        let content_tokens: HashSet<String> = tokenize(content).into_iter().collect();

        let title_matches = unique_q
            .iter()
            .filter(|t| title_tokens.contains(**t))
            .count() as f64;
        let tag_matches = unique_q
            .iter()
            .filter(|t| tag_tokens.contains(**t))
            .count() as f64;
        let any_matches = unique_q
            .iter()
            .filter(|t| {
                title_tokens.contains(**t)
                    || tag_tokens.contains(**t)
                    || content_tokens.contains(**t)
            })
            .count() as f64;

        (
            0.50 * (any_matches / q_len),
            0.35 * (title_matches / q_len),
            0.25 * (tag_matches / q_len),
        )
    }

    fn fallback_substring_search(
        conn: &Connection,
        raw_query: &str,
        query_tokens: &[String],
        limit: usize,
    ) -> Vec<MemorySearchHit> {
        let mut stmt = match conn.prepare(
            "SELECT id, path, title, content, tags_json FROM documents ORDER BY id ASC",
        ) {
            Ok(stmt) => stmt,
            Err(_) => return Vec::new(),
        };

        let normalized_needle = Self::normalize_for_substring(raw_query.trim());
        let rows = match stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        }) {
            Ok(rows) => rows,
            Err(_) => return Vec::new(),
        };

        let mut hits = Vec::new();
        for row in rows.flatten() {
            let (id, path, title, content, tags_json) = row;
            let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();

            let norm_title = Self::normalize_for_substring(&title);
            let norm_content = Self::normalize_for_substring(&content);
            let norm_tags = Self::normalize_for_substring(&tags.join(" "));

            let mut score = 0.0;

            if !normalized_needle.is_empty() {
                if norm_title.contains(&normalized_needle) {
                    score += 1.0;
                }
                if norm_tags.contains(&normalized_needle) {
                    score += 0.7;
                }
                let content_count = norm_content.matches(&normalized_needle).count();
                if content_count > 0 {
                    score += 0.5 + (content_count.min(10) as f64) * 0.05;
                }
            }

            for tok in query_tokens {
                if norm_title.contains(tok.as_str()) {
                    score += 0.35;
                }
                if norm_tags.contains(tok.as_str()) {
                    score += 0.25;
                }
                if norm_content.contains(tok.as_str()) {
                    score += 0.2;
                }
            }

            if score > 0.0 {
                let snippet_tokens = if query_tokens.is_empty() && !normalized_needle.is_empty() {
                    vec![normalized_needle.clone()]
                } else {
                    query_tokens.to_vec()
                };
                let snippet = extract_snippet(&content, &snippet_tokens);
                hits.push(MemorySearchHit {
                    id,
                    path,
                    title,
                    snippet,
                    score,
                });
            }
        }

        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.id.cmp(&b.id))
        });
        hits.truncate(limit);
        hits
    }
}

impl VectorIndex for SqliteFtsMemoryStore {
    fn upsert(&mut self, doc: MemoryDocument) -> Result<(), String> {
        if is_secret_path(&doc.path) {
            return Err(format!("refused to index secret path: {}", doc.path));
        }

        let tags_json = serde_json::to_string(&doc.tags)
            .map_err(|err| format!("failed to serialize tags for '{}': {err}", doc.id))?;
        let updated_at = doc.updated_at.to_rfc3339();

        // Normalize text with `tokenize()` so Turkish `'İ'` and punctuation align
        // consistently between FTS5 indexing and FTS5 queries.
        let fts_title = tokenize(&doc.title).join(" ");
        let fts_content = tokenize(&doc.content).join(" ");
        let fts_tags = doc
            .tags
            .iter()
            .flat_map(|t| tokenize(t))
            .collect::<Vec<_>>()
            .join(" ");

        let embed_input = format!("{}\n{}\n{}", doc.title, doc.tags.join(" "), doc.content);
        let embedding = self.embedder.embed(&embed_input);
        let embedding_blob = encode_embedding_blob(&embedding);

        let mut conn = self
            .conn
            .lock()
            .map_err(|_| "SQLite memory store mutex poisoned".to_string())?;
        let tx = conn
            .transaction()
            .map_err(|err| format!("failed to start SQLite transaction: {err}"))?;

        tx.execute(
            "INSERT OR REPLACE INTO documents (id, path, title, content, tags_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                doc.id,
                doc.path,
                doc.title,
                doc.content,
                tags_json,
                updated_at
            ],
        )
        .map_err(|err| format!("failed to upsert document '{}': {err}", doc.id))?;

        tx.execute(
            "DELETE FROM documents_fts WHERE id = ?1",
            params![doc.id],
        )
        .map_err(|err| format!("failed to clear old FTS5 row '{}': {err}", doc.id))?;

        tx.execute(
            "INSERT INTO documents_fts (id, title, content, tags) VALUES (?1, ?2, ?3, ?4)",
            params![doc.id, fts_title, fts_content, fts_tags],
        )
        .map_err(|err| format!("failed to insert FTS5 row '{}': {err}", doc.id))?;

        tx.execute(
            "INSERT OR REPLACE INTO document_vectors (id, embedding) VALUES (?1, ?2)",
            params![doc.id, embedding_blob],
        )
        .map_err(|err| format!("failed to upsert vector row '{}': {err}", doc.id))?;

        tx.commit()
            .map_err(|err| format!("failed to commit SQLite upsert: {err}"))?;

        Ok(())
    }

    fn search(&self, query: &MemorySearchQuery) -> Vec<MemorySearchHit> {
        if query.limit == 0 || query.query.trim().is_empty() {
            return Vec::new();
        }

        let query_tokens = tokenize(&query.query);
        let Ok(conn) = self.conn.lock() else {
            return Vec::new();
        };

        let candidate_limit = (query.limit.saturating_mul(4)).max(50);

        // 1. FTS5 BM25 ranked hits.
        let mut fts_ranked: Vec<(String, String, String, String, f64)> = Vec::new();
        if let Some(fts_expr) = Self::build_fts_query(&query_tokens) {
            let sql = "
                SELECT d.id, d.path, d.title, d.content, d.tags_json,
                       bm25(documents_fts, 2.0, 1.0, 1.5) AS rank
                FROM documents_fts
                JOIN documents d ON d.id = documents_fts.id
                WHERE documents_fts MATCH ?1
                ORDER BY rank ASC, d.id ASC
                LIMIT ?2
            ";

            if let Ok(mut stmt) = conn.prepare(sql) {
                if let Ok(rows) = stmt.query_map(params![fts_expr, candidate_limit as i64], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, f64>(5)?,
                    ))
                }) {
                    let mut seen_ids = HashSet::new();
                    for row in rows.flatten() {
                        let (id, path, title, content, tags_json, rank) = row;
                        if !seen_ids.insert(id.clone()) {
                            continue;
                        }
                        let tags: Vec<String> =
                            serde_json::from_str(&tags_json).unwrap_or_default();
                        let bm25_pos = (-rank).max(0.0);
                        let (coverage_boost, title_boost, tag_boost) =
                            Self::compute_boosts(&query_tokens, &title, &content, &tags);
                        let fts_score =
                            (bm25_pos + coverage_boost + title_boost + tag_boost).max(0.001);
                        fts_ranked.push((id, path, title, content, fts_score));
                    }
                    fts_ranked.sort_by(|a, b| {
                        b.4.partial_cmp(&a.4)
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then_with(|| a.0.cmp(&b.0))
                    });
                }
            }
        }

        // 2. Dense cosine similarity ranked hits across `document_vectors` (cosine > 0.08).
        let query_vec = self.embedder.embed(&query.query);
        let mut dense_ranked: Vec<(String, String, String, String, f32)> = Vec::new();
        if !query_vec.is_empty() {
            let sql = "
                SELECT d.id, d.path, d.title, d.content, v.embedding
                FROM document_vectors v
                JOIN documents d ON d.id = v.id
                ORDER BY d.id ASC
            ";
            if let Ok(mut stmt) = conn.prepare(sql) {
                if let Ok(rows) = stmt.query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Vec<u8>>(4)?,
                    ))
                }) {
                    for row in rows.flatten() {
                        let (id, path, title, content, blob) = row;
                        let doc_vec = decode_embedding_blob(&blob);
                        let cosine = cosine_similarity(&query_vec, &doc_vec);
                        if cosine > DENSE_COSINE_THRESHOLD {
                            dense_ranked.push((id, path, title, content, cosine));
                        }
                    }
                    dense_ranked.sort_by(|a, b| {
                        b.4.partial_cmp(&a.4)
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then_with(|| a.0.cmp(&b.0))
                    });
                    dense_ranked.truncate(candidate_limit);
                }
            }
        }

        // 3. Reciprocal Rank Fusion (RRF, k = 60.0) combining FTS5 BM25 + dense vector hits.
        let mut rrf_scores: HashMap<String, f64> = HashMap::new();
        let mut doc_meta: HashMap<String, (String, String, String)> = HashMap::new();

        for (rank, (id, path, title, content, _)) in fts_ranked.into_iter().enumerate() {
            let rrf = 1.0 / (RRF_K + (rank as f64) + 1.0);
            *rrf_scores.entry(id.clone()).or_insert(0.0) += rrf;
            doc_meta.entry(id).or_insert((path, title, content));
        }

        for (rank, (id, path, title, content, _)) in dense_ranked.into_iter().enumerate() {
            let rrf = 1.0 / (RRF_K + (rank as f64) + 1.0);
            *rrf_scores.entry(id.clone()).or_insert(0.0) += rrf;
            doc_meta.entry(id).or_insert((path, title, content));
        }

        if !rrf_scores.is_empty() {
            let mut hits: Vec<MemorySearchHit> = rrf_scores
                .into_iter()
                .filter_map(|(id, score)| {
                    let (path, title, content) = doc_meta.remove(&id)?;
                    let snippet = extract_snippet(&content, &query_tokens);
                    Some(MemorySearchHit {
                        id,
                        path,
                        title,
                        snippet,
                        score,
                    })
                })
                .collect();

            hits.sort_by(|a, b| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.id.cmp(&b.id))
            });
            hits.truncate(query.limit);
            return hits;
        }

        // Fallback substring scan if both FTS5 and dense cosine search yielded empty.
        Self::fallback_substring_search(&conn, &query.query, &query_tokens, query.limit)
    }

    fn remove(&mut self, id: &str) -> bool {
        let Ok(mut conn) = self.conn.lock() else {
            return false;
        };
        let Ok(tx) = conn.transaction() else {
            return false;
        };

        let _ = tx.execute("DELETE FROM documents_fts WHERE id = ?1", params![id]);
        let _ = tx.execute("DELETE FROM document_vectors WHERE id = ?1", params![id]);
        let deleted = tx
            .execute("DELETE FROM documents WHERE id = ?1", params![id])
            .unwrap_or(0);

        if tx.commit().is_err() {
            return false;
        }
        deleted > 0
    }

    fn len(&self) -> usize {
        let Ok(conn) = self.conn.lock() else {
            return 0;
        };
        conn.query_row("SELECT COUNT(*) FROM documents", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap_or(0)
        .max(0) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemoryDaemon;
    use chrono::Utc;
    use tempfile::tempdir;

    fn sample_doc(
        id: &str,
        path: &str,
        title: &str,
        content: &str,
        tags: &[&str],
    ) -> MemoryDocument {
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
    fn sqlite_fts_persists_across_reopen_and_ranks_turkish_and_english_queries() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("memory.db");

        {
            let mut store = SqliteFtsMemoryStore::open(&db_path).unwrap();
            store
                .upsert(sample_doc(
                    "doc_tr",
                    "/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf",
                    "2026 Tedarik Sözleşmesi",
                    "İstanbul ofisi için hazırlanan metin. Madde 7.2: Tek taraflı fesih cezası %20 oranında uygulanır.",
                    &["sözleşme", "istanbul"],
                ))
                .unwrap();
            store
                .upsert(sample_doc(
                    "doc_en",
                    "/home/user/Notes/pipewire_aec.md",
                    "PipeWire WebRTC Echo Cancellation",
                    "Configure low-latency laptop microphone AEC and RNNoise suppression for barge-in.",
                    &["pipewire", "audio"],
                ))
                .unwrap();
            store
                .upsert(sample_doc(
                    "doc_other",
                    "/home/user/Notes/tarifler.md",
                    "Mutfak Notları",
                    "Akşam yemeği için mercimek çorbası ve salata tarifi.",
                    &["mutfak"],
                ))
                .unwrap();
            assert_eq!(store.len(), 3);
        }

        // Re-open the same database file to verify persistence on disk.
        let mut reopened = SqliteFtsMemoryStore::open(&db_path).unwrap();
        assert_eq!(reopened.len(), 3);

        let tr_hits = reopened.search(&MemorySearchQuery {
            query: "İstanbul fesih cezası sözleşme".to_string(),
            limit: 5,
        });
        assert!(!tr_hits.is_empty());
        assert_eq!(tr_hits[0].id, "doc_tr");
        assert!(tr_hits[0].score > 0.0);
        assert!(tr_hits[0].snippet.contains("fesih cezası"));

        let en_hits = reopened.search(&MemorySearchQuery {
            query: "PipeWire echo cancellation".to_string(),
            limit: 5,
        });
        assert_eq!(en_hits.len(), 1);
        assert_eq!(en_hits[0].id, "doc_en");
        assert!(en_hits[0].score > 0.0);

        // Fallback substring scan check when query is a partial substring not matching a full token.
        let sub_hits = reopened.search(&MemorySearchQuery {
            query: "mercime".to_string(),
            limit: 5,
        });
        assert_eq!(sub_hits.len(), 1);
        assert_eq!(sub_hits[0].id, "doc_other");

        // Verify remove keeps documents and FTS5 in sync.
        assert!(reopened.remove("doc_other"));
        assert_eq!(reopened.len(), 2);
        let after_remove = reopened.search(&MemorySearchQuery {
            query: "mercimek".to_string(),
            limit: 5,
        });
        assert!(after_remove.is_empty());
    }

    #[test]
    fn sqlite_fts_rejects_secret_paths() {
        let mut store = SqliteFtsMemoryStore::open_in_memory().unwrap();

        let err_ssh = store
            .upsert(sample_doc(
                "secret_ssh",
                "/home/user/.ssh/id_rsa",
                "SSH Private Key",
                "-----BEGIN OPENSSH PRIVATE KEY-----",
                &[],
            ))
            .unwrap_err();
        assert!(err_ssh.contains("secret path"));

        let err_env = store
            .upsert(sample_doc(
                "secret_env",
                "/home/user/project/.env.production",
                "Production Env",
                "SECRET_TOKEN=supersecret",
                &[],
            ))
            .unwrap_err();
        assert!(err_env.contains("secret path"));

        assert_eq!(store.len(), 0);
    }

    #[tokio::test]
    async fn index_directory_indexes_docs_and_skips_secret_files() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        // Allowed extensions inside normal subdirectories.
        std::fs::create_dir_all(root.join("notes")).unwrap();
        std::fs::write(
            root.join("notes/architecture.md"),
            "# AI-OS Architecture\nPipeWire WebRTC echo cancellation guide.",
        )
        .unwrap();
        std::fs::write(
            root.join("notes/todo.txt"),
            "İstanbul toplantısı için tedarik sözleşmesi özeti hazırla.",
        )
        .unwrap();
        std::fs::write(root.join("notes/config.json"), r#"{"voice":"piper"}"#).unwrap();
        std::fs::write(root.join("notes/sample.rs"), "fn main() {}").unwrap();
        std::fs::write(root.join("notes/Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();

        // Disallowed extension & >512KB file must be skipped.
        std::fs::write(root.join("notes/image.png"), [0u8; 64]).unwrap();
        std::fs::write(root.join("notes/huge.txt"), "a".repeat(600 * 1024)).unwrap();

        // Hidden / system directories and secret files must be skipped.
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::write(root.join(".git/HEAD.txt"), "ref: refs/heads/main").unwrap();
        std::fs::create_dir_all(root.join(".ssh")).unwrap();
        std::fs::write(root.join(".ssh/id_rsa"), "PRIVATE KEY").unwrap();
        std::fs::write(root.join(".ssh/notes.txt"), "ssh notes").unwrap();
        std::fs::create_dir_all(root.join("target/debug")).unwrap();
        std::fs::write(root.join("target/debug/build.json"), "{}").unwrap();
        std::fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
        std::fs::write(root.join("node_modules/pkg/README.md"), "ignored").unwrap();
        std::fs::write(root.join(".env"), "API_KEY=secret").unwrap();
        std::fs::write(root.join(".env.json"), r#"{"secret":"nope"}"#).unwrap();

        let store = SqliteFtsMemoryStore::open_in_memory().unwrap();
        let daemon = MemoryDaemon::with_index(Box::new(store));

        let count = daemon.index_directory(root).await.unwrap();
        assert_eq!(count, 5);

        let hits = daemon
            .search(MemorySearchQuery {
                query: "İstanbul tedarik sözleşmesi".to_string(),
                limit: 5,
            })
            .await;
        assert_eq!(hits.len(), 1);
        assert!(hits[0].path.ends_with("notes/todo.txt"));

        // Secret or ignored files must not be searchable.
        let secret_hits = daemon
            .search(MemorySearchQuery {
                query: "API_KEY supersecret ignored".to_string(),
                limit: 5,
            })
            .await;
        assert!(secret_hits.is_empty());
    }

    #[test]
    fn rrf_hybrid_search_matches_turkish_agglutinative_variants_via_dense_vectors() {
        let mut store = SqliteFtsMemoryStore::open_in_memory().unwrap();

        store
            .upsert(sample_doc(
                "doc_contract",
                "/home/user/Documents/hizmet_sozlesmesi.txt",
                "Hizmet Sözleşmesi",
                "Taraflar arasında imzalanan bu sözleşme kapsamında ihlal durumunda tazminat ödenir.",
                &["hukuk", "sözleşme"],
            ))
            .unwrap();

        store
            .upsert(sample_doc(
                "doc_audio",
                "/home/user/Notes/pipewire.md",
                "PipeWire Ses Ayarları",
                "Laptop mikrofonunda düşük gecikmeli yankı engelleme ve gürültü azaltma yapılandırması.",
                &["ses", "pipewire"],
            ))
            .unwrap();

        store
            .upsert(sample_doc(
                "doc_kitchen",
                "/home/user/Notes/tarif.md",
                "Yemek Tarifleri",
                "Zeytinyağlı fasulye ve mercimek çorbası pişirme süresi.",
                &["mutfak"],
            ))
            .unwrap();

        // Query uses agglutinative Turkish inflections ("sözleşmedeki", "tazminatı")
        // that do NOT match exact FTS5 tokens ("sözleşme", "tazminat").
        let hits = store.search(&MemorySearchQuery {
            query: "sözleşmedeki tazminatı".to_string(),
            limit: 5,
        });

        assert!(
            !hits.is_empty(),
            "dense RRF search must match inflected Turkish query"
        );
        assert_eq!(hits[0].id, "doc_contract");
        assert!(hits[0].score > 0.0);

        // Exact FTS5 + dense overlap must score higher than dense-only hits.
        let exact_hits = store.search(&MemorySearchQuery {
            query: "sözleşme tazminat".to_string(),
            limit: 5,
        });
        assert_eq!(exact_hits[0].id, "doc_contract");
        assert!(
            exact_hits[0].score > hits[0].score,
            "exact FTS5+dense RRF score ({}) should beat dense-only RRF score ({})",
            exact_hits[0].score,
            hits[0].score
        );
    }

    fn build_minimal_pdf(text: &str) -> Vec<u8> {
        let escaped = text
            .replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)");
        let stream_body = format!("BT /F1 12 Tf 72 720 Td ({escaped}) Tj ET\n");

        let obj1 = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_string();
        let obj2 = "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_string();
        let obj3 = "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n".to_string();
        let obj4 = format!(
            "4 0 obj\n<< /Length {} >>\nstream\n{stream_body}endstream\nendobj\n",
            stream_body.len()
        );
        let obj5 = "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_string();

        let mut out = Vec::from(&b"%PDF-1.4\n"[..]);
        let mut offsets = Vec::with_capacity(5);
        for obj in [obj1, obj2, obj3, obj4, obj5] {
            offsets.push(out.len());
            out.extend_from_slice(obj.as_bytes());
        }

        let xref_offset = out.len();
        out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
        for off in offsets {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
            )
            .as_bytes(),
        );
        out
    }

    #[tokio::test]
    async fn pdf_extraction_and_indexing_works_with_real_pdf_file() {
        let dir = tempdir().unwrap();
        let pdf_path = dir.path().join("contract_clause.pdf");
        std::fs::write(&pdf_path, build_minimal_pdf("Aether AI OS Contract Clause 7")).unwrap();

        let store = SqliteFtsMemoryStore::open_in_memory().unwrap();
        let daemon = MemoryDaemon::with_index(Box::new(store));

        let indexed = daemon.index_directory(dir.path()).await.unwrap();
        assert_eq!(indexed, 1);

        let hits = daemon
            .search(MemorySearchQuery {
                query: "Aether Contract Clause 7".to_string(),
                limit: 5,
            })
            .await;
        assert_eq!(hits.len(), 1);
        assert!(hits[0].path.ends_with("contract_clause.pdf"));
        assert!(hits[0].snippet.contains("Aether AI OS Contract Clause 7"));
        assert!(hits[0].score > 0.0);
    }
}
