//! Pure-Rust native D-Bus (`zbus`) system tool bridge with graceful fallback to
//! [`LinuxSystemToolBridge`] when system services or D-Bus are unavailable.

use std::path::Path;
use std::time::Duration;

use aios_protocol::{EmbeddedLayout, SurfaceCommand};
use async_trait::async_trait;
use tokio::time::timeout;
use tracing::{debug, warn};
use zbus::fdo::ObjectManagerProxy;
use zbus::zvariant::OwnedValue;
use zbus::{Connection, Proxy};

const DBUS_CALL_TIMEOUT: Duration = Duration::from_millis(800);
const FALLBACK_CMD_TIMEOUT: Duration = Duration::from_millis(1200);

use crate::surface::NiriSurfaceController;
use crate::{LinuxSystemToolBridge, OsToolBridge};

/// Maps UPower `Device.State` numeric codes to human-readable status strings.
pub fn map_upower_state(code: u32) -> &'static str {
    match code {
        1 => "Charging",
        2 => "Discharging",
        3 => "Empty",
        4 => "Fully Charged",
        _ => "Unknown",
    }
}

/// Pure-Rust async D-Bus (`zbus`) implementation of [`OsToolBridge`].
///
/// Queries `org.freedesktop.UPower`, `org.freedesktop.NetworkManager`, `org.bluez`,
/// and `org.freedesktop.login1` over the system bus, transparently falling back to
/// [`LinuxSystemToolBridge`] whenever D-Bus or a target service is unavailable.
#[derive(Debug)]
pub struct ZbusSystemToolBridge {
    fallback: LinuxSystemToolBridge,
    surface: NiriSurfaceController,
}

impl Default for ZbusSystemToolBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl ZbusSystemToolBridge {
    /// Creates a new D-Bus tool bridge reading `NIRI_SOCKET` from the environment.
    pub fn new() -> Self {
        Self {
            fallback: LinuxSystemToolBridge::new(),
            surface: NiriSurfaceController::from_env(),
        }
    }

    /// Creates a D-Bus tool bridge with an explicit [`NiriSurfaceController`].
    pub fn with_surface_controller(mut self, controller: NiriSurfaceController) -> Self {
        self.surface = controller;
        self
    }

    async fn system_connection() -> Result<Connection, String> {
        Connection::system()
            .await
            .map_err(|err| format!("D-Bus system connection unavailable: {err}"))
    }

    async fn get_battery_dbus(&self) -> Result<(u8, String), String> {
        let conn = Self::system_connection().await?;
        let proxy = Proxy::new(
            &conn,
            "org.freedesktop.UPower",
            "/org/freedesktop/UPower/devices/DisplayDevice",
            "org.freedesktop.UPower.Device",
        )
        .await
        .map_err(|err| format!("UPower proxy creation failed: {err}"))?;

        let pct_f64: f64 = proxy
            .get_property("Percentage")
            .await
            .map_err(|err| format!("UPower Percentage property read failed: {err}"))?;
        let state_code: u32 = proxy
            .get_property("State")
            .await
            .map_err(|err| format!("UPower State property read failed: {err}"))?;

        let percent = pct_f64.round().clamp(0.0, 100.0) as u8;
        let state = map_upower_state(state_code).to_string();
        Ok((percent, state))
    }

    async fn set_wifi_dbus(&self, enabled: bool) -> Result<String, String> {
        let conn = Self::system_connection().await?;
        let proxy = Proxy::new(
            &conn,
            "org.freedesktop.NetworkManager",
            "/org/freedesktop/NetworkManager",
            "org.freedesktop.NetworkManager",
        )
        .await
        .map_err(|err| format!("NetworkManager proxy creation failed: {err}"))?;

        proxy
            .set_property("WirelessEnabled", enabled)
            .await
            .map_err(|err| format!("NetworkManager WirelessEnabled write failed: {err}"))?;

        Ok(if enabled {
            "Wi-Fi turned on".to_string()
        } else {
            "Wi-Fi turned off".to_string()
        })
    }

    async fn connect_bluetooth_dbus(&self, device: &str) -> Result<String, String> {
        let query = device.trim();
        if query.is_empty() {
            return Err("Bluetooth device identifier cannot be empty".to_string());
        }
        let query_lower = query.to_lowercase();

        let conn = Self::system_connection().await?;
        let om = ObjectManagerProxy::builder(&conn)
            .destination("org.bluez")
            .map_err(|err| format!("BlueZ destination invalid: {err}"))?
            .path("/")
            .map_err(|err| format!("BlueZ path invalid: {err}"))?
            .build()
            .await
            .map_err(|err| format!("BlueZ ObjectManager proxy failed: {err}"))?;

        let objects = om
            .get_managed_objects()
            .await
            .map_err(|err| format!("BlueZ GetManagedObjects failed: {err}"))?;

        let mut exact_match = None;
        let mut partial_match = None;

        for (path, interfaces) in objects {
            let Some(props) = interfaces.get("org.bluez.Device1") else {
                continue;
            };

            let candidates = ["Address", "Alias", "Name"]
                .into_iter()
                .filter_map(|key| props.get(key).and_then(owned_value_to_string));

            for candidate in candidates {
                let cand_lower = candidate.to_lowercase();
                if cand_lower == query_lower {
                    exact_match = Some(path.clone());
                    break;
                }
                if partial_match.is_none() && cand_lower.contains(&query_lower) {
                    partial_match = Some(path.clone());
                }
            }

            if exact_match.is_some() {
                break;
            }
        }

        let target_path = exact_match
            .or(partial_match)
            .ok_or_else(|| format!("BlueZ device matching '{query}' not found"))?;

        let dev_proxy = Proxy::new(&conn, "org.bluez", target_path, "org.bluez.Device1")
            .await
            .map_err(|err| format!("BlueZ Device1 proxy creation failed: {err}"))?;

        dev_proxy
            .call_method("Connect", &())
            .await
            .map_err(|err| format!("BlueZ Device1.Connect failed: {err}"))?;

        Ok(format!("Connected to {query}"))
    }

    async fn set_brightness_dbus(&self, percent: u8) -> Result<String, String> {
        let clamped = percent.min(100);
        let (device_name, max_brightness) = find_sysfs_backlight(Path::new("/sys/class/backlight"))
            .await
            .ok_or_else(|| "no backlight device found under /sys/class/backlight".to_string())?;

        let raw_brightness = ((f64::from(clamped) / 100.0) * f64::from(max_brightness))
            .round()
            .clamp(0.0, f64::from(max_brightness)) as u32;

        let conn = Self::system_connection().await?;
        let proxy = Proxy::new(
            &conn,
            "org.freedesktop.login1",
            "/org/freedesktop/login1/session/auto",
            "org.freedesktop.login1.Session",
        )
        .await
        .map_err(|err| format!("login1 session proxy creation failed: {err}"))?;

        proxy
            .call_method(
                "SetBrightness",
                &("backlight", device_name.as_str(), raw_brightness),
            )
            .await
            .map_err(|err| format!("login1 SetBrightness failed: {err}"))?;

        Ok(format!("Brightness set to {clamped}%"))
    }
}

#[async_trait]
impl OsToolBridge for ZbusSystemToolBridge {
    async fn set_volume(&self, percent: u8) -> Result<String, String> {
        self.fallback.set_volume(percent).await
    }

    async fn set_brightness(&self, percent: u8) -> Result<String, String> {
        match timeout(DBUS_CALL_TIMEOUT, self.set_brightness_dbus(percent)).await {
            Ok(Ok(msg)) => Ok(msg),
            Ok(Err(err)) => {
                debug!(error = %err, "D-Bus login1 SetBrightness unavailable, falling back to brightnessctl");
                timeout(FALLBACK_CMD_TIMEOUT, self.fallback.set_brightness(percent))
                    .await
                    .unwrap_or_else(|_| Err("brightnessctl timed out".to_string()))
            }
            Err(_) => {
                debug!("D-Bus login1 SetBrightness timed out, falling back to brightnessctl");
                timeout(FALLBACK_CMD_TIMEOUT, self.fallback.set_brightness(percent))
                    .await
                    .unwrap_or_else(|_| Err("brightnessctl timed out".to_string()))
            }
        }
    }

    async fn set_wifi(&self, enabled: bool) -> Result<String, String> {
        match timeout(DBUS_CALL_TIMEOUT, self.set_wifi_dbus(enabled)).await {
            Ok(Ok(msg)) => Ok(msg),
            Ok(Err(err)) => {
                debug!(error = %err, "D-Bus NetworkManager unavailable, falling back to nmcli");
                timeout(FALLBACK_CMD_TIMEOUT, self.fallback.set_wifi(enabled))
                    .await
                    .unwrap_or_else(|_| Err("nmcli timed out".to_string()))
            }
            Err(_) => {
                debug!("D-Bus NetworkManager timed out, falling back to nmcli");
                timeout(FALLBACK_CMD_TIMEOUT, self.fallback.set_wifi(enabled))
                    .await
                    .unwrap_or_else(|_| Err("nmcli timed out".to_string()))
            }
        }
    }

    async fn connect_bluetooth(&self, device: &str) -> Result<String, String> {
        match timeout(DBUS_CALL_TIMEOUT, self.connect_bluetooth_dbus(device)).await {
            Ok(Ok(msg)) => Ok(msg),
            Ok(Err(err)) => {
                debug!(error = %err, "D-Bus BlueZ unavailable, falling back to bluetoothctl");
                timeout(FALLBACK_CMD_TIMEOUT, self.fallback.connect_bluetooth(device))
                    .await
                    .unwrap_or_else(|_| Err("bluetoothctl timed out".to_string()))
            }
            Err(_) => {
                debug!("D-Bus BlueZ timed out, falling back to bluetoothctl");
                timeout(FALLBACK_CMD_TIMEOUT, self.fallback.connect_bluetooth(device))
                    .await
                    .unwrap_or_else(|_| Err("bluetoothctl timed out".to_string()))
            }
        }
    }

    async fn get_battery(&self) -> Result<(u8, String), String> {
        match timeout(DBUS_CALL_TIMEOUT, self.get_battery_dbus()).await {
            Ok(Ok(info)) => Ok(info),
            Ok(Err(err)) => {
                debug!(error = %err, "D-Bus UPower unavailable, falling back to sysfs");
                timeout(FALLBACK_CMD_TIMEOUT, self.fallback.get_battery())
                    .await
                    .unwrap_or_else(|_| Err("battery fallback timed out".to_string()))
            }
            Err(_) => {
                debug!("D-Bus UPower timed out, falling back to sysfs");
                timeout(FALLBACK_CMD_TIMEOUT, self.fallback.get_battery())
                    .await
                    .unwrap_or_else(|_| Err("battery fallback timed out".to_string()))
            }
        }
    }

    async fn launch_embedded_app(
        &self,
        app_id: &str,
        target: Option<&str>,
        layout: EmbeddedLayout,
    ) -> Result<String, String> {
        let cmd = SurfaceCommand::LaunchEmbedded {
            app_id: app_id.to_string(),
            target: target.map(str::to_string),
            layout,
        };

        if self.surface.niri_socket().is_some() {
            match self.surface.send_surface_command(&cmd).await {
                Ok(reply) => return Ok(format!("Launched {app_id} via Niri ({reply})")),
                Err(err) => {
                    warn!(error = %err, "Niri launch_embedded_app failed, falling back to flatpak");
                }
            }
        } else {
            let _ = self.surface.send_surface_command(&cmd).await;
        }

        self.fallback
            .launch_embedded_app(app_id, target, layout)
            .await
    }

    async fn delete_file(&self, path: &str) -> Result<String, String> {
        self.fallback.delete_file(path).await
    }

    async fn send_email(&self, recipient: &str, subject: &str) -> Result<String, String> {
        self.fallback.send_email(recipient, subject).await
    }
}

fn owned_value_to_string(val: &OwnedValue) -> Option<String> {
    val.downcast_ref::<&str>().ok().map(str::to_string)
}

async fn find_sysfs_backlight(base_dir: &Path) -> Option<(String, u32)> {
    let mut entries = tokio::fs::read_dir(base_dir).await.ok()?;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name().to_string_lossy().into_owned();
        let max_path = entry.path().join("max_brightness");
        if let Ok(raw) = tokio::fs::read_to_string(&max_path).await
            && let Ok(max_val) = raw.trim().parse::<u32>()
            && max_val > 0
        {
            return Some((name, max_val));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn upower_state_mapping_covers_all_standard_codes() {
        assert_eq!(map_upower_state(0), "Unknown");
        assert_eq!(map_upower_state(1), "Charging");
        assert_eq!(map_upower_state(2), "Discharging");
        assert_eq!(map_upower_state(3), "Empty");
        assert_eq!(map_upower_state(4), "Fully Charged");
        assert_eq!(map_upower_state(99), "Unknown");
    }

    #[test]
    fn zbus_bridge_construction_and_custom_surface_controller() {
        let default_bridge = ZbusSystemToolBridge::default();
        assert_eq!(
            default_bridge.surface.niri_socket().is_some(),
            std::env::var("NIRI_SOCKET")
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
        );

        let custom_sock = std::path::PathBuf::from("/tmp/custom-niri.sock");
        let bridge = ZbusSystemToolBridge::new()
            .with_surface_controller(NiriSurfaceController::new(Some(custom_sock.clone())));
        assert_eq!(bridge.surface.niri_socket(), Some(custom_sock.as_path()));
    }

    #[tokio::test]
    async fn zbus_bridge_gracefully_falls_back_when_dbus_is_unavailable() {
        let bridge = ZbusSystemToolBridge::new();

        // In headless test containers without system D-Bus or hardware utilities,
        // calls must return cleanly (either fallback success on a real laptop or structured Err),
        // never panicking.
        let batt = bridge.get_battery().await;
        if let Ok((pct, state)) = batt {
            assert!(pct <= 100);
            assert!(!state.is_empty());
        }

        let bt = bridge.connect_bluetooth("nonexistent-bt-device").await;
        assert!(
            bt.is_err(),
            "connecting to nonexistent BT device should fail gracefully via fallback"
        );

        let wifi = timeout(DBUS_CALL_TIMEOUT, bridge.set_wifi_dbus(true)).await;
        let _ = wifi; // Either Ok on a host with NM or clean Err/timeout without D-Bus.
    }

    #[tokio::test]
    async fn sysfs_backlight_discovery_reads_max_brightness() {
        let dir = tempdir().unwrap();
        let bl = dir.path().join("intel_backlight");
        std::fs::create_dir_all(&bl).unwrap();
        std::fs::write(bl.join("max_brightness"), "1200\n").unwrap();

        let found = find_sysfs_backlight(dir.path()).await;
        assert_eq!(found, Some(("intel_backlight".to_string(), 1200)));
    }
}
