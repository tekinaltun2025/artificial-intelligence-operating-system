use std::path::PathBuf;
use std::sync::Arc;

use aios_policy::PolicyEngine;
use os_agentd::dbus_bridge::ZbusSystemToolBridge;
use os_agentd::llm::{HybridLlmRouter, HybridRouterConfig};
use os_agentd::surface::NiriSurfaceController;
use os_agentd::{AgentDaemon, MockOsToolBridge, OsToolBridge};
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let socket_path = std::env::var("AIOS_AGENT_SOCK")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/tmp/aios-agent.sock"));
    let memory_socket = std::env::var("AIOS_MEMORY_SOCK")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let signing_secret = std::env::var("AIOS_POLICY_SECRET")
        .unwrap_or_else(|_| "aios-dev-signing-secret".to_string());
    let audit_log_path = std::env::var("AIOS_AUDIT_LOG")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    let policy = Arc::new(PolicyEngine::new(signing_secret, audit_log_path));
    let use_mock_bridge = std::env::var("AIOS_TOOL_BRIDGE")
        .map(|v| v.eq_ignore_ascii_case("mock"))
        .unwrap_or(false);
    let tools: Arc<dyn OsToolBridge> = if use_mock_bridge {
        info!("using MockOsToolBridge (AIOS_TOOL_BRIDGE=mock)");
        Arc::new(MockOsToolBridge::new())
    } else {
        info!("using ZbusSystemToolBridge with LinuxSystemToolBridge fallback");
        Arc::new(ZbusSystemToolBridge::new())
    };
    let mut daemon = AgentDaemon::new(policy, tools, memory_socket)
        .with_surface_controller(NiriSurfaceController::from_env());

    let mut llm_config = HybridRouterConfig::from_env();
    let runtime_cfg = daemon.get_config();
    if llm_config.local_endpoint.is_none() && !runtime_cfg.local_llm_url.trim().is_empty() {
        llm_config.local_endpoint = Some(runtime_cfg.local_llm_url.trim().to_string());
    }
    if !runtime_cfg.local_llm_model.trim().is_empty() {
        llm_config.local_model = runtime_cfg.local_llm_model.trim().to_string();
    }
    if llm_config.cloud_api_key.is_none() {
        llm_config.cloud_api_key = runtime_cfg
            .cloud_api_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
    }
    if llm_config.cloud_endpoint.is_none() {
        llm_config.cloud_endpoint = runtime_cfg
            .cloud_llm_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
    }
    if runtime_cfg.air_gapped_mode {
        llm_config.air_gapped_mode = true;
    }
    if let Some(router) = HybridLlmRouter::from_config(&llm_config) {
        info!(
            air_gapped = llm_config.air_gapped_mode,
            has_local = llm_config.local_endpoint.is_some(),
            has_cloud = llm_config.cloud_endpoint.is_some(),
            "hybrid LLM router enabled"
        );
        daemon = daemon.with_llm_router(Arc::new(router));
    }

    let daemon = Arc::new(daemon);

    let server_handle = daemon.clone().serve_uds(socket_path.clone()).await?;
    info!("os-agentd ready on {}", socket_path.display());

    // Background proactive ambient trigger loop (evaluates real battery, ~/Downloads, systemd)
    let trigger_daemon = Arc::clone(&daemon);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(30));
        loop {
            interval.tick().await;
            trigger_daemon.tick_proactive_triggers().await;
        }
    });

    tokio::select! {
        res = server_handle => {
            if let Err(e) = res {
                tracing::error!("os-agentd server task terminated: {e}");
            }
        }
        _ = tokio::signal::ctrl_c() => {
            info!("os-agentd shutting down on Ctrl+C");
        }
    }

    if socket_path.exists() {
        let _ = std::fs::remove_file(&socket_path);
    }

    Ok(())
}
