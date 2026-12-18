//! `memoryd` daemon binary entrypoint.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use memoryd::watcher::MemoryWatcher;
use memoryd::{MemoryDaemon, SqliteFtsMemoryStore};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let socket_path = std::env::var("AIOS_MEMORY_SOCK")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/tmp/aios-memory.sock"));

    let db_path = std::env::var("AIOS_MEMORY_DB")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp/aios-memory.db"));

    let store = SqliteFtsMemoryStore::open(&db_path)?;
    let daemon = Arc::new(MemoryDaemon::with_index(Box::new(store)));

    let mut _watchers: Vec<MemoryWatcher> = Vec::new();
    if let Ok(watch_dirs_raw) = std::env::var("AIOS_WATCH_DIR") {
        for raw_entry in watch_dirs_raw.split(':') {
            let trimmed = raw_entry.trim();
            if trimmed.is_empty() {
                continue;
            }
            let watch_path = Path::new(trimmed);
            if !watch_path.exists() {
                let _ = std::fs::create_dir_all(watch_path);
            }
            if !watch_path.is_dir() {
                continue;
            }
            match daemon.index_directory(watch_path).await {
                Ok(indexed) => {
                    info!(dir = %trimmed, indexed, "indexed startup watch directory");
                }
                Err(err) => {
                    warn!(dir = %trimmed, error = %err, "failed to index startup watch directory");
                }
            }

            match MemoryWatcher::start(Arc::clone(&daemon), watch_path.to_path_buf()) {
                Ok(watcher) => {
                    info!(dir = %trimmed, "live inotify watcher active");
                    _watchers.push(watcher);
                }
                Err(err) => {
                    warn!(dir = %trimmed, error = %err, "failed to start live inotify watcher");
                }
            }
        }
    }

    let server = Arc::clone(&daemon).serve_uds(socket_path.clone()).await?;

    info!(
        socket = %socket_path.display(),
        db = %db_path.display(),
        "memoryd booted"
    );

    tokio::select! {
        _ = tokio::signal::ctrl_c() => {
            info!("memoryd shutting down on ctrl-c");
        }
        res = server => {
            if let Err(err) = res {
                tracing::error!(error = %err, "memoryd server task exited with error");
            }
        }
    }

    if socket_path.exists() {
        let _ = std::fs::remove_file(&socket_path);
    }

    drop(_watchers);

    Ok(())
}
