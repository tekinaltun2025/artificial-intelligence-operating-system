//! `aether-compositor` daemon binary entrypoint.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use aether_compositor::CompositorDaemon;
use serde_json::json;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

fn detect_drm_available() -> bool {
    let dri_dir = Path::new("/dev/dri");
    if !dri_dir.is_dir() {
        return false;
    }
    match std::fs::read_dir(dri_dir) {
        Ok(entries) => entries.flatten().any(|entry| {
            entry
                .file_name()
                .to_str()
                .map(|name| name.starts_with("card"))
                .unwrap_or(false)
        }),
        Err(_) => false,
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|arg| arg == "--check-env") {
        let drm_available = detect_drm_available();
        println!(
            "{}",
            json!({
                "compositor": "aether-compositor",
                "scene_graph": true,
                "drm_available": drm_available,
            })
        );
        return Ok(());
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    let cli_socket = args
        .windows(2)
        .find(|w| w[0] == "--socket")
        .map(|w| PathBuf::from(&w[1]));

    let socket_path = cli_socket
        .or_else(|| {
            std::env::var("AIOS_COMPOSITOR_SOCK")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .map(PathBuf::from)
        })
        .unwrap_or_else(|| PathBuf::from("/tmp/aios-compositor.sock"));

    let daemon = Arc::new(CompositorDaemon::new());
    let server = Arc::clone(&daemon).serve_uds(socket_path.clone()).await?;

    info!(socket = %socket_path.display(), "aether-compositor booted");

    tokio::select! {
        _ = tokio::signal::ctrl_c() => {
            info!("aether-compositor shutting down on ctrl-c");
        }
        res = server => {
            if let Err(err) = res {
                error!(error = %err, "aether-compositor server task exited with error");
            }
        }
    }

    if socket_path.exists() {
        let _ = std::fs::remove_file(&socket_path);
    }

    Ok(())
}
