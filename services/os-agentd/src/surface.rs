//! Niri Wayland compositor IPC controller for surface mode & embedded app orchestration.

use std::path::{Path, PathBuf};

use aios_protocol::{SurfaceCommand, SurfaceMode};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tracing::{debug, info};

/// Controller translating [`SurfaceCommand`]s into Niri Wayland IPC JSON requests
/// sent over `$NIRI_SOCKET` (or logging a clean dry-run when running headless).
#[derive(Debug, Clone)]
pub struct NiriSurfaceController {
    niri_socket: Option<PathBuf>,
}

impl Default for NiriSurfaceController {
    fn default() -> Self {
        Self::from_env()
    }
}

impl NiriSurfaceController {
    /// Creates a controller configured with an explicit `niri_socket` path
    /// (or `None` for headless dry-run).
    pub fn new(niri_socket: Option<PathBuf>) -> Self {
        Self { niri_socket }
    }

    /// Reads `NIRI_SOCKET` from the environment (`None` if unset or blank).
    pub fn from_env() -> Self {
        let niri_socket = std::env::var("NIRI_SOCKET")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        Self { niri_socket }
    }

    pub fn niri_socket(&self) -> Option<&Path> {
        self.niri_socket.as_deref()
    }

    /// Translates a [`SurfaceCommand`] into a Niri IPC `{"Action": ...}` JSON payload.
    pub fn to_niri_ipc_json(cmd: &SurfaceCommand) -> Value {
        match cmd {
            SurfaceCommand::SetMode { mode } => match mode {
                SurfaceMode::Immersive => json!({
                    "Action": {
                        "FullscreenWindow": { "id": null }
                    }
                }),
                SurfaceMode::Split => json!({
                    "Action": {
                        "SetColumnWidth": {
                            "change": { "SetProportion": 70.0 }
                        }
                    }
                }),
                SurfaceMode::Ambient => json!({
                    "Action": {
                        "FocusWorkspace": {
                            "reference": { "Name": "ambient" }
                        }
                    }
                }),
            },
            SurfaceCommand::LaunchEmbedded {
                app_id,
                target,
                layout: _,
            } => {
                let mut command = if app_id.contains('.') {
                    vec!["flatpak".to_string(), "run".to_string(), app_id.clone()]
                } else {
                    vec![app_id.clone()]
                };
                if let Some(t) = target.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    command.push(t.to_string());
                }
                json!({
                    "Action": {
                        "Spawn": {
                            "command": command
                        }
                    }
                })
            }
            SurfaceCommand::FocusEmbedded { app_id } => json!({
                "Action": {
                    "FocusWorkspace": {
                        "reference": { "Name": app_id }
                    }
                }
            }),
            SurfaceCommand::CloseEmbedded { app_id: _ } => json!({
                "Action": {
                    "CloseWindow": { "id": null }
                }
            }),
            SurfaceCommand::LockScreen => json!({
                "Action": {
                    "Spawn": {
                        "command": ["/opt/aios/bin/surface-ctl.sh", "lock"]
                    }
                }
            }),
        }
    }

    /// Sends `cmd` as a single-line JSON request over `niri_socket` when configured,
    /// or logs a clean headless dry-run when `niri_socket` is `None`.
    pub async fn send_surface_command(&self, cmd: &SurfaceCommand) -> Result<String, String> {
        let payload = Self::to_niri_ipc_json(cmd);
        let line = serde_json::to_string(&payload)
            .map_err(|e| format!("failed to serialize Niri IPC request: {e}"))?;

        let Some(ref sock) = self.niri_socket else {
            info!(command = %line, "NIRI_SOCKET not set; dry-run surface command");
            return Ok(format!("dry-run: {line}"));
        };

        let stream = UnixStream::connect(sock)
            .await
            .map_err(|e| format!("failed to connect to Niri socket '{}': {e}", sock.display()))?;

        let (read_half, mut write_half) = stream.into_split();
        let mut frame = line.clone().into_bytes();
        frame.push(b'\n');

        write_half
            .write_all(&frame)
            .await
            .map_err(|e| format!("failed to write Niri IPC command: {e}"))?;
        write_half
            .flush()
            .await
            .map_err(|e| format!("failed to flush Niri IPC command: {e}"))?;
        let _ = write_half.shutdown().await;

        let mut reader = BufReader::new(read_half);
        let mut reply = String::new();
        match reader.read_line(&mut reply).await {
            Ok(0) => {
                debug!(socket = %sock.display(), command = %line, "sent Niri IPC command");
                Ok(line)
            }
            Ok(_) => {
                let trimmed = reply.trim().to_string();
                debug!(
                    socket = %sock.display(),
                    command = %line,
                    reply = %trimmed,
                    "sent Niri IPC command"
                );
                Ok(trimmed)
            }
            Err(e) => Err(format!("failed reading Niri IPC response: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aios_protocol::EmbeddedLayout;
    use tempfile::tempdir;
    use tokio::net::UnixListener;

    #[tokio::test]
    async fn niri_surface_controller_sends_single_line_json_ipc_for_modes_and_launch() {
        let dir = tempdir().unwrap();
        let sock_path = dir.path().join("niri-mock.sock");
        let listener = UnixListener::bind(&sock_path).unwrap();

        let server = tokio::spawn(async move {
            let mut received = Vec::new();
            for _ in 0..3 {
                let (stream, _) = listener.accept().await.unwrap();
                let (read_half, mut write_half) = stream.into_split();
                let mut reader = BufReader::new(read_half);
                let mut raw_line = String::new();
                let n = reader.read_line(&mut raw_line).await.unwrap();
                assert!(n > 0, "expected non-empty single-line JSON IPC payload");
                assert!(raw_line.ends_with('\n'));
                let trimmed = raw_line.trim_end_matches('\n');
                assert!(
                    !trimmed.contains('\n'),
                    "Niri IPC request must be single-line JSON"
                );
                let parsed: Value =
                    serde_json::from_str(trimmed).expect("Niri IPC payload must be valid JSON");
                assert!(
                    parsed.get("Action").is_some(),
                    "Niri IPC request must have top-level Action key"
                );
                received.push(parsed);

                write_half.write_all(b"{\"Ok\":\"Handled\"}\n").await.unwrap();
                write_half.flush().await.unwrap();
            }
            received
        });

        let controller = NiriSurfaceController::new(Some(sock_path));

        let res_immersive = controller
            .send_surface_command(&SurfaceCommand::SetMode {
                mode: SurfaceMode::Immersive,
            })
            .await
            .unwrap();
        assert_eq!(res_immersive, "{\"Ok\":\"Handled\"}");

        let res_ambient = controller
            .send_surface_command(&SurfaceCommand::SetMode {
                mode: SurfaceMode::Ambient,
            })
            .await
            .unwrap();
        assert_eq!(res_ambient, "{\"Ok\":\"Handled\"}");

        let res_launch = controller
            .send_surface_command(&SurfaceCommand::LaunchEmbedded {
                app_id: "org.gnome.Evince".to_string(),
                target: Some("/home/user/Documents/contract.pdf".to_string()),
                layout: EmbeddedLayout::Left70,
            })
            .await
            .unwrap();
        assert_eq!(res_launch, "{\"Ok\":\"Handled\"}");

        let cmds = server.await.unwrap();
        assert_eq!(cmds.len(), 3);
        assert!(cmds[0]["Action"].get("FullscreenWindow").is_some());
        assert_eq!(
            cmds[1]["Action"]["FocusWorkspace"]["reference"]["Name"],
            "ambient"
        );
        assert_eq!(
            cmds[2]["Action"]["Spawn"]["command"],
            json!([
                "flatpak",
                "run",
                "org.gnome.Evince",
                "/home/user/Documents/contract.pdf"
            ])
        );
    }

    #[tokio::test]
    async fn niri_surface_controller_headless_dry_run_succeeds_without_socket() {
        let controller = NiriSurfaceController::new(None);
        let out = controller
            .send_surface_command(&SurfaceCommand::CloseEmbedded {
                app_id: "org.gnome.Evince".to_string(),
            })
            .await
            .unwrap();
        assert!(out.starts_with("dry-run:"));
        assert!(out.contains("CloseWindow"));
    }
}
