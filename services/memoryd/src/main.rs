//! `memoryd` daemon binary entrypoint.

use std::path::PathBuf;
use std::sync::Arc;

use memoryd::MemoryDaemon;
use tracing::info;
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

    let daemon = Arc::new(MemoryDaemon::new());
    let server = Arc::clone(&daemon).serve_uds(socket_path.clone()).await?;

    info!(socket = %socket_path.display(), "memoryd booted");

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

    Ok(())
}
