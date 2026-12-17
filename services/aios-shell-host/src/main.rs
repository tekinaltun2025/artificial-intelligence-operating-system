use std::process::ExitCode;

use aios_shell_host::{
    ShellHostConfig, check_native_support, run_layer_host, serve_dist_dir,
};
use serde_json::json;
use tracing::{error, info};

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = match ShellHostConfig::from_args(std::env::args().skip(1)) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::from(2);
        }
    };

    let native_ok = check_native_support();
    if config.check_env {
        let report = json!({
            "native_gtk4_layer_shell": native_ok,
            "dist_dir": config.dist_dir.display().to_string(),
            "layer": config.layer.as_str(),
        });
        println!("{report}");
        return if native_ok {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }

    if !native_ok {
        error!("native GTK4 / gtk4-layer-shell / WebKitGTK 6.0 support check failed");
        return ExitCode::FAILURE;
    }

    let (target_url, server_handle) = match config.url {
        Some(url) => (url, None),
        None => match serve_dist_dir(config.dist_dir.clone()).await {
            Ok((addr, handle)) => {
                let url = format!("http://{addr}/");
                info!(
                    dist_dir = %config.dist_dir.display(),
                    url = %url,
                    "embedded static server listening"
                );
                (url, Some(handle))
            }
            Err(err) => {
                error!(
                    dist_dir = %config.dist_dir.display(),
                    error = %err,
                    "failed to start embedded static server"
                );
                return ExitCode::FAILURE;
            }
        },
    };

    info!(
        url = %target_url,
        layer = %config.layer,
        exclusive_zone = config.exclusive_zone,
        "launching GTK4 layer-shell host"
    );

    let result = tokio::task::spawn_blocking(move || {
        run_layer_host(&target_url, config.layer, config.exclusive_zone)
    })
    .await;

    if let Some(handle) = server_handle {
        handle.abort();
    }

    match result {
        Ok(Ok(0)) => ExitCode::SUCCESS,
        Ok(Ok(code)) => ExitCode::from(code.clamp(1, 255) as u8),
        Ok(Err(err)) => {
            error!(error = %err, "layer-shell host failed");
            ExitCode::FAILURE
        }
        Err(err) => {
            error!(error = %err, "layer-shell host task panicked");
            ExitCode::FAILURE
        }
    }
}
