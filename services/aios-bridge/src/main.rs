//! `aios-bridge` WebSocket <-> UDS JSON-RPC 2.0 daemon entrypoint.

use std::path::PathBuf;
use std::sync::Arc;

use aios_bridge::{AiosBridge, BridgeConfig};
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let defaults = BridgeConfig::default();
    let bind_addr = std::env::var("AIOS_BRIDGE_ADDR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(defaults.bind_addr);
    let agent_sock = std::env::var("AIOS_AGENT_SOCK")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or(defaults.agent_sock);
    let voiced_sock = std::env::var("AIOS_VOICED_SOCK")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or(defaults.voiced_sock);
    let memory_sock = std::env::var("AIOS_MEMORY_SOCK")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or(defaults.memory_sock);
    let surface_ctl_script = std::env::var("AIOS_SURFACE_CTL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);

    let config = BridgeConfig {
        bind_addr,
        agent_sock: agent_sock.clone(),
        voiced_sock: voiced_sock.clone(),
        memory_sock: memory_sock.clone(),
        surface_ctl_script,
    };

    let bridge = Arc::new(AiosBridge::new(config));
    let (local_addr, server_handle) = Arc::clone(&bridge).serve_ws().await?;

    info!(
        ws = %format!("ws://{local_addr}/rpc"),
        agent_sock = %agent_sock.display(),
        voiced_sock = %voiced_sock.display(),
        memory_sock = %memory_sock.display(),
        "aios-bridge ready"
    );

    tokio::select! {
        _ = tokio::signal::ctrl_c() => {
            info!("aios-bridge shutting down on Ctrl-C");
        }
        res = server_handle => {
            if let Err(err) = res {
                tracing::error!(error = %err, "aios-bridge server task exited with error");
            }
        }
    }

    Ok(())
}
