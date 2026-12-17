//! `voiced` daemon binary entrypoint.

use std::path::PathBuf;
use std::sync::Arc;

use tracing::info;
use tracing_subscriber::EnvFilter;
use voiced::adapters::{
    PipeWireAudioCapture, PiperTtsEngine, VoiceAdapterConfig, WhisperCppSttEngine,
};
use voiced::VoiceDaemon;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let socket_path = std::env::var("AIOS_VOICED_SOCK")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/tmp/aios-voiced.sock"));

    let use_real = std::env::var("AIOS_VOICE_BACKEND")
        .map(|v| v.eq_ignore_ascii_case("real"))
        .unwrap_or(false);

    let daemon = if use_real {
        let cfg = VoiceAdapterConfig::from_env();
        info!(
            mic_node = %cfg.mic_node,
            sink_node = %cfg.sink_node,
            whisper_bin = %cfg.whisper_bin,
            piper_bin = %cfg.piper_bin,
            "voiced booting with real Linux PipeWire/whisper.cpp/Piper adapters"
        );
        Arc::new(VoiceDaemon::new(
            Arc::new(PipeWireAudioCapture::from_config(&cfg)),
            Arc::new(WhisperCppSttEngine::from_config(&cfg)),
            Arc::new(PiperTtsEngine::from_config(&cfg)),
        ))
    } else {
        Arc::new(VoiceDaemon::with_mocks())
    };

    let server = Arc::clone(&daemon).serve_uds(socket_path.clone()).await?;

    info!(socket = %socket_path.display(), "voiced booted");

    tokio::select! {
        _ = tokio::signal::ctrl_c() => {
            info!("voiced shutting down on ctrl-c");
        }
        res = server => {
            if let Err(err) = res {
                tracing::error!(error = %err, "voiced server task exited with error");
            }
        }
    }

    if socket_path.exists() {
        let _ = std::fs::remove_file(&socket_path);
    }

    Ok(())
}
