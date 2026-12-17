//! Live `inotify` (`notify::RecommendedWatcher`) directory watcher for `memoryd`.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use notify::event::{AccessKind, AccessMode, ModifyKind, RenameMode};
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tracing::{debug, info, warn};

use crate::{
    document_id_for_path, is_secret_path, is_supported_extension, normalize_path_for_id,
    read_indexable_file, should_skip_dir_name, MemoryDaemon,
};

/// Handle keeping a recursive filesystem watcher alive until dropped.
pub struct MemoryWatcher {
    _watcher: RecommendedWatcher,
    shutdown_tx: Option<oneshot::Sender<()>>,
    task_handle: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for MemoryWatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemoryWatcher").finish_non_exhaustive()
    }
}

impl MemoryWatcher {
    /// Starts a live recursive `inotify` / `RecommendedWatcher` on `root`, indexing created
    /// or modified supported files and removing deleted files from `daemon`.
    pub fn start(daemon: Arc<MemoryDaemon>, root: PathBuf) -> Result<Self, String> {
        if !root.exists() {
            return Err(format!("watch directory does not exist: {}", root.display()));
        }
        if !root.is_dir() {
            return Err(format!("watch path is not a directory: {}", root.display()));
        }
        if is_secret_path(&root.to_string_lossy()) {
            return Err(format!(
                "refused to watch secret directory: {}",
                root.display()
            ));
        }

        let canonical_root = std::fs::canonicalize(&root).map_err(|err| {
            format!(
                "failed to canonicalize watch directory '{}': {err}",
                root.display()
            )
        })?;
        if is_secret_path(&canonical_root.to_string_lossy()) {
            return Err(format!(
                "refused to watch secret directory: {}",
                canonical_root.display()
            ));
        }

        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|err| format!("MemoryWatcher::start requires an active Tokio runtime: {err}"))?;

        let (tx, mut rx) = mpsc::unbounded_channel::<notify::Result<Event>>();
        let mut watcher = RecommendedWatcher::new(
            move |res| {
                let _ = tx.send(res);
            },
            Config::default(),
        )
        .map_err(|err| format!("failed to initialize filesystem watcher: {err}"))?;

        watcher
            .watch(&canonical_root, RecursiveMode::Recursive)
            .map_err(|err| {
                format!(
                    "failed to watch directory '{}': {err}",
                    canonical_root.display()
                )
            })?;

        info!(root = %canonical_root.display(), "live memory watcher started");

        let (shutdown_tx, mut shutdown_rx) = oneshot::channel();
        let watcher_root = canonical_root.clone();
        let task_handle = runtime.spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => {
                        debug!(root = %watcher_root.display(), "memory watcher shutting down");
                        break;
                    }
                    maybe_ev = rx.recv() => {
                        let Some(res) = maybe_ev else {
                            break;
                        };
                        match res {
                            Ok(event) => handle_fs_event(&daemon, &watcher_root, event).await,
                            Err(err) => warn!(error = %err, "filesystem watcher event error"),
                        }
                    }
                }
            }
        });

        Ok(Self {
            _watcher: watcher,
            shutdown_tx: Some(shutdown_tx),
            task_handle: Some(task_handle),
        })
    }
}

impl Drop for MemoryWatcher {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.task_handle.take() {
            handle.abort();
        }
    }
}

fn is_ignored_path(root: &Path, path: &Path) -> bool {
    if is_secret_path(&path.to_string_lossy()) {
        return true;
    }

    let norm = normalize_path_for_id(path);
    if is_secret_path(&norm.to_string_lossy()) {
        return true;
    }

    if let Ok(rel) = norm.strip_prefix(root) {
        if rel.as_os_str().is_empty() {
            return true;
        }
        for comp in rel.components() {
            if let Component::Normal(seg) = comp {
                let name = seg.to_string_lossy();
                if should_skip_dir_name(&name) {
                    return true;
                }
            }
        }
        return false;
    }

    // Fallback if path lies outside canonical root representation.
    for comp in norm.components() {
        if let Component::Normal(seg) = comp {
            let name = seg.to_string_lossy();
            if matches!(name.as_ref(), ".git" | "target" | "node_modules" | ".ssh") {
                return true;
            }
        }
    }
    norm.file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

async fn handle_fs_event(daemon: &Arc<MemoryDaemon>, root: &Path, event: Event) {
    match event.kind {
        EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(RenameMode::From)) => {
            for path in &event.paths {
                remove_if_applicable(daemon, root, path).await;
            }
        }
        EventKind::Modify(ModifyKind::Name(RenameMode::Both)) => {
            if event.paths.len() >= 2 {
                remove_if_applicable(daemon, root, &event.paths[0]).await;
                upsert_if_applicable(daemon, root, &event.paths[1]).await;
            } else {
                for path in &event.paths {
                    sync_path_state(daemon, root, path).await;
                }
            }
        }
        EventKind::Modify(ModifyKind::Name(RenameMode::To | RenameMode::Any)) => {
            for path in &event.paths {
                sync_path_state(daemon, root, path).await;
            }
        }
        EventKind::Create(_)
        | EventKind::Modify(_)
        | EventKind::Access(AccessKind::Close(AccessMode::Write)) => {
            for path in &event.paths {
                upsert_if_applicable(daemon, root, path).await;
            }
        }
        _ => {}
    }
}

async fn sync_path_state(daemon: &Arc<MemoryDaemon>, root: &Path, path: &Path) {
    if path.exists() {
        upsert_if_applicable(daemon, root, path).await;
    } else {
        remove_if_applicable(daemon, root, path).await;
    }
}

async fn upsert_if_applicable(daemon: &Arc<MemoryDaemon>, root: &Path, path: &Path) {
    if is_ignored_path(root, path) {
        return;
    }

    if path.is_dir() {
        if let Err(err) = daemon.index_directory(path).await {
            debug!(path = %path.display(), error = %err, "skipped directory sync");
        }
        return;
    }

    let path_buf = path.to_path_buf();
    let doc = match tokio::task::spawn_blocking(move || read_indexable_file(&path_buf)).await {
        Ok(Some(doc)) => doc,
        Ok(None) => return,
        Err(err) => {
            warn!(path = %path.display(), error = %err, "blocking file read task failed");
            return;
        }
    };

    let doc_id = doc.id.clone();
    match daemon.index_document(doc).await {
        Ok(()) => debug!(id = %doc_id, "live watcher indexed file"),
        Err(err) => warn!(id = %doc_id, error = %err, "live watcher failed to index file"),
    }
}

async fn remove_if_applicable(daemon: &Arc<MemoryDaemon>, root: &Path, path: &Path) {
    if is_ignored_path(root, path) || !is_supported_extension(path) {
        return;
    }

    let id = document_id_for_path(path);
    if daemon.remove_document(&id).await {
        debug!(id = %id, "live watcher removed deleted file");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SqliteFtsMemoryStore;
    use aios_protocol::MemorySearchQuery;
    use std::time::Duration;
    use tempfile::tempdir;

    async fn wait_for_search<F>(
        daemon: &MemoryDaemon,
        query: &str,
        timeout: Duration,
        predicate: F,
    ) -> Vec<aios_protocol::MemorySearchHit>
    where
        F: Fn(&[aios_protocol::MemorySearchHit]) -> bool,
    {
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let hits = daemon
                .search(MemorySearchQuery {
                    query: query.to_string(),
                    limit: 5,
                })
                .await;
            if predicate(&hits) || tokio::time::Instant::now() >= deadline {
                return hits;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    }

    #[tokio::test]
    async fn inotify_watcher_indexes_created_and_modified_files_removes_deleted_and_ignores_secrets() {
        let db_dir = tempdir().unwrap();
        let watch_dir = tempdir().unwrap();

        let store = SqliteFtsMemoryStore::open(&db_dir.path().join("memory.db")).unwrap();
        let daemon = Arc::new(MemoryDaemon::with_index(Box::new(store)));

        let _watcher =
            MemoryWatcher::start(Arc::clone(&daemon), watch_dir.path().to_path_buf()).unwrap();

        // Give inotify watch setup a brief moment before creating files.
        tokio::time::sleep(Duration::from_millis(50)).await;

        let notes_path = watch_dir.path().join("notlar.md");
        std::fs::write(
            &notes_path,
            "İstanbul şube toplantısı: tedarik sözleşmesi ve ses mimarisi planı.",
        )
        .unwrap();

        let created_hits = wait_for_search(&daemon, "İstanbul tedarik sözleşmesi", Duration::from_secs(3), |hits| {
            !hits.is_empty()
        })
        .await;
        assert_eq!(created_hits.len(), 1);
        assert!(created_hits[0].path.ends_with("notlar.md"));
        assert!(created_hits[0].snippet.contains("tedarik sözleşmesi"));

        // Modify the file and confirm updated Turkish content replaces old content.
        std::fs::write(
            &notes_path,
            "Güncellenmiş PipeWire yankı engelleme ve gizlilik mimarisi notları.",
        )
        .unwrap();

        let modified_hits = wait_for_search(&daemon, "PipeWire yankı engelleme", Duration::from_secs(3), |hits| {
            !hits.is_empty()
        })
        .await;
        assert_eq!(modified_hits.len(), 1);
        assert!(modified_hits[0].snippet.contains("yankı engelleme"));

        let stale_hits = wait_for_search(&daemon, "tedarik", Duration::from_secs(2), |hits| {
            hits.is_empty()
        })
        .await;
        assert!(stale_hits.is_empty(), "modified file should replace stale terms");

        // Write a secret `.env` file and verify memoryd never indexes it.
        std::fs::write(
            watch_dir.path().join(".env"),
            "SECRET_TOKEN=super_secret_token_999",
        )
        .unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;

        let secret_hits = daemon
            .search(MemorySearchQuery {
                query: "super_secret_token_999 SECRET_TOKEN".to_string(),
                limit: 5,
            })
            .await;
        assert!(secret_hits.is_empty(), ".env secret file must not be indexed");

        // Delete `notlar.md` and verify it is removed immediately from the index.
        std::fs::remove_file(&notes_path).unwrap();
        let after_delete_hits = wait_for_search(&daemon, "PipeWire yankı engelleme", Duration::from_secs(3), |hits| {
            hits.is_empty()
        })
        .await;
        assert!(
            after_delete_hits.is_empty(),
            "deleted file must disappear from search results"
        );
    }
}
