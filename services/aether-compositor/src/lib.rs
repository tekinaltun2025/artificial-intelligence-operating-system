//! Aether AI OS v2.0 Wayland Surface Scene Graph & Compositor IPC Core.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use aios_protocol::{
    read_ndjson, write_ndjson, EmbeddedLayout, JsonRpcRequest, JsonRpcResponse, SurfaceCommand,
    SurfaceMode,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use tokio::io::BufReader;
use tokio::net::{UnixListener, UnixStream};
use tokio::task::JoinHandle;
use tracing::{debug, info, warn};

/// Compositor scene graph z-order layers from bottom (`Background`) to top (`ApprovalOverlay`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum LayerZOrder {
    Background = 0,
    EmbeddedApp = 1,
    AiContextRail = 2,
    FloatingPill = 3,
    ApprovalOverlay = 4,
}

impl LayerZOrder {
    /// Numeric z-index corresponding to this layer.
    pub fn z_index(self) -> u8 {
        self as u8
    }
}

/// Logical compositor coordinate rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    pub fn bottom(&self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }

    /// Returns `true` if two non-empty rectangles overlap in area.
    pub fn intersects(&self, other: &Self) -> bool {
        if self.width == 0 || self.height == 0 || other.width == 0 || other.height == 0 {
            return false;
        }
        i64::from(self.x) < other.right()
            && self.right() > i64::from(other.x)
            && i64::from(self.y) < other.bottom()
            && self.bottom() > i64::from(other.y)
    }
}

fn default_scale() -> f64 {
    1.0
}

/// Physical monitor output descriptor with HiDPI scale conversion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonitorOutput {
    pub name: String,
    pub width: u32,
    pub height: u32,
    #[serde(default = "default_scale")]
    pub scale: f64,
    #[serde(default)]
    pub primary: bool,
}

impl MonitorOutput {
    pub fn new(
        name: impl Into<String>,
        width: u32,
        height: u32,
        scale: f64,
        primary: bool,
    ) -> Self {
        Self {
            name: name.into(),
            width,
            height,
            scale,
            primary,
        }
    }

    /// Default laptop internal HiDPI display: `eDP-1` 2560x1600 @ 2.0x -> 1280x800 logical.
    pub fn default_laptop_panel() -> Self {
        Self {
            name: "eDP-1".to_string(),
            width: 2560,
            height: 1600,
            scale: 2.0,
            primary: true,
        }
    }

    fn effective_scale(&self) -> f64 {
        if self.scale.is_finite() && self.scale > 0.0 {
            self.scale
        } else {
            1.0
        }
    }

    /// Logical width in compositor coordinates after applying HiDPI scale.
    pub fn logical_width(&self) -> u32 {
        ((self.width as f64) / self.effective_scale())
            .round()
            .max(1.0) as u32
    }

    /// Logical height in compositor coordinates after applying HiDPI scale.
    pub fn logical_height(&self) -> u32 {
        ((self.height as f64) / self.effective_scale())
            .round()
            .max(1.0) as u32
    }

    /// Full logical bounds of this monitor output.
    pub fn logical_rect(&self) -> Rect {
        Rect {
            x: 0,
            y: 0,
            width: self.logical_width(),
            height: self.logical_height(),
        }
    }
}

/// Embedded traditional application surface tracked in the scene graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbeddedWindow {
    pub app_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub layout: EmbeddedLayout,
    pub monitor: String,
    pub focused: bool,
    pub rect: Rect,
}

/// Immutable snapshot of the compositor scene graph sent to clients and the shell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneSnapshot {
    pub mode: SurfaceMode,
    pub monitors: Vec<MonitorOutput>,
    pub windows: Vec<EmbeddedWindow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ai_rail_rect: Option<Rect>,
    pub ambient_canvas_rect: Rect,
}

/// Errors produced by compositor scene graph or hotplug operations.
#[derive(Debug, Error)]
pub enum CompositorError {
    #[error("invalid hotplug parameters: {0}")]
    InvalidHotplugParams(String),
}

/// Wayland surface scene graph managing outputs, embedded windows, and layout geometry.
#[derive(Debug, Clone)]
pub struct SurfaceSceneGraph {
    mode: SurfaceMode,
    monitors: Vec<MonitorOutput>,
    windows: Vec<EmbeddedWindow>,
    ai_rail_rect: Option<Rect>,
}

impl Default for SurfaceSceneGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl SurfaceSceneGraph {
    /// Creates a scene graph initialized with the default `eDP-1` 2560x1600 @ 2.0x laptop panel
    /// in `Ambient` mode.
    pub fn new() -> Self {
        let mut graph = Self {
            mode: SurfaceMode::Ambient,
            monitors: vec![MonitorOutput::default_laptop_panel()],
            windows: Vec::new(),
            ai_rail_rect: None,
        };
        graph.recompute_layout();
        graph
    }

    /// Returns the current surface mode.
    pub fn mode(&self) -> SurfaceMode {
        self.mode
    }

    /// Returns the currently attached monitors.
    pub fn monitors(&self) -> &[MonitorOutput] {
        &self.monitors
    }

    /// Returns a snapshot of the current scene graph.
    pub fn snapshot(&self) -> SceneSnapshot {
        let primary = self.primary_monitor();
        let ambient_canvas_rect = primary.logical_rect();
        let visible_windows = match self.mode {
            SurfaceMode::Ambient => Vec::new(),
            SurfaceMode::Split | SurfaceMode::Immersive => self.windows.clone(),
        };

        SceneSnapshot {
            mode: self.mode,
            monitors: self.monitors.clone(),
            windows: visible_windows,
            ai_rail_rect: self.ai_rail_rect,
            ambient_canvas_rect,
        }
    }

    /// Adds or updates a monitor output and recomputes scene geometry.
    pub fn add_monitor(&mut self, monitor: MonitorOutput) -> SceneSnapshot {
        if monitor.primary {
            for existing in &mut self.monitors {
                existing.primary = false;
            }
        }

        if let Some(existing) = self.monitors.iter_mut().find(|m| m.name == monitor.name) {
            *existing = monitor;
        } else {
            self.monitors.push(monitor);
        }

        self.ensure_primary_monitor();
        self.recompute_layout();
        self.snapshot()
    }

    /// Removes a monitor by name and automatically reflows any embedded windows onto the
    /// remaining primary monitor. Refuses to remove the final remaining monitor.
    pub fn remove_monitor(&mut self, name: &str) -> SceneSnapshot {
        if self.monitors.len() <= 1 {
            return self.snapshot();
        }

        let prev_len = self.monitors.len();
        self.monitors.retain(|m| m.name != name);
        if self.monitors.len() == prev_len {
            return self.snapshot();
        }

        self.ensure_primary_monitor();
        let fallback_monitor = self.primary_monitor().name.clone();

        for win in &mut self.windows {
            if !self.monitors.iter().any(|m| m.name == win.monitor) {
                win.monitor = fallback_monitor.clone();
            }
        }

        self.recompute_layout();
        self.snapshot()
    }

    /// Moves an existing embedded window to a specific attached monitor and recomputes geometry.
    pub fn move_window_to_monitor(&mut self, app_id: &str, monitor_name: &str) -> SceneSnapshot {
        if !self.monitors.iter().any(|m| m.name == monitor_name) {
            return self.snapshot();
        }

        if let Some(win) = self.windows.iter_mut().find(|w| w.app_id == app_id) {
            win.monitor = monitor_name.to_string();
        }
        self.recompute_layout();
        self.snapshot()
    }

    /// Applies an IPC [`SurfaceCommand`] to the scene graph and returns the updated [`SceneSnapshot`].
    pub fn apply_command(&mut self, cmd: SurfaceCommand) -> SceneSnapshot {
        match cmd {
            SurfaceCommand::SetMode { mode } => {
                self.mode = mode;
                if mode == SurfaceMode::Split {
                    if let Some(active) = self.active_window_mut() {
                        if active.layout == EmbeddedLayout::Fullscreen {
                            active.layout = EmbeddedLayout::Left70;
                        }
                    }
                }
            }
            SurfaceCommand::LaunchEmbedded {
                app_id,
                target,
                layout,
            } => {
                let target_monitor = self.primary_monitor().name.clone();
                for win in &mut self.windows {
                    win.focused = false;
                }

                if let Some(existing) = self.windows.iter_mut().find(|w| w.app_id == app_id) {
                    existing.target = target;
                    existing.layout = layout;
                    existing.monitor = target_monitor;
                    existing.focused = true;
                } else {
                    self.windows.push(EmbeddedWindow {
                        app_id,
                        target,
                        layout,
                        monitor: target_monitor,
                        focused: true,
                        rect: Rect::new(0, 0, 0, 0),
                    });
                }

                self.mode = match layout {
                    EmbeddedLayout::Fullscreen => SurfaceMode::Immersive,
                    EmbeddedLayout::Left70 | EmbeddedLayout::Right70 => SurfaceMode::Split,
                };
            }
            SurfaceCommand::FocusEmbedded { app_id } => {
                if self.windows.iter().any(|w| w.app_id == app_id) {
                    let mut target_layout = EmbeddedLayout::Left70;
                    for win in &mut self.windows {
                        let is_target = win.app_id == app_id;
                        win.focused = is_target;
                        if is_target {
                            target_layout = win.layout;
                        }
                    }
                    if self.mode == SurfaceMode::Ambient {
                        self.mode = match target_layout {
                            EmbeddedLayout::Fullscreen => SurfaceMode::Immersive,
                            EmbeddedLayout::Left70 | EmbeddedLayout::Right70 => SurfaceMode::Split,
                        };
                    }
                }
            }
            SurfaceCommand::CloseEmbedded { app_id } => {
                self.windows.retain(|w| w.app_id != app_id);
                if self.windows.is_empty() {
                    self.mode = SurfaceMode::Ambient;
                } else if !self.windows.iter().any(|w| w.focused) {
                    if let Some(last) = self.windows.last_mut() {
                        last.focused = true;
                    }
                }
            }
            SurfaceCommand::LockScreen => {}
        }

        self.recompute_layout();
        self.snapshot()
    }

    fn ensure_primary_monitor(&mut self) {
        if self.monitors.is_empty() {
            self.monitors.push(MonitorOutput::default_laptop_panel());
            return;
        }

        let primary_count = self.monitors.iter().filter(|m| m.primary).count();
        if primary_count == 0 {
            if let Some(edp) = self.monitors.iter_mut().find(|m| m.name == "eDP-1") {
                edp.primary = true;
            } else if let Some(first) = self.monitors.first_mut() {
                first.primary = true;
            }
        } else if primary_count > 1 {
            let mut seen_primary = false;
            for mon in &mut self.monitors {
                if mon.primary {
                    if seen_primary {
                        mon.primary = false;
                    } else {
                        seen_primary = true;
                    }
                }
            }
        }
    }

    fn primary_monitor(&self) -> &MonitorOutput {
        self.monitors
            .iter()
            .find(|m| m.primary)
            .or_else(|| self.monitors.first())
            .expect("scene graph always maintains at least one monitor")
    }

    fn monitor_by_name(&self, name: &str) -> &MonitorOutput {
        self.monitors
            .iter()
            .find(|m| m.name == name)
            .unwrap_or_else(|| self.primary_monitor())
    }

    fn active_window_index(&self) -> Option<usize> {
        self.windows
            .iter()
            .position(|w| w.focused)
            .or_else(|| self.windows.len().checked_sub(1))
    }

    fn active_window_mut(&mut self) -> Option<&mut EmbeddedWindow> {
        let idx = self.active_window_index()?;
        self.windows.get_mut(idx)
    }

    fn recompute_layout(&mut self) {
        if !self.windows.is_empty() && !self.windows.iter().any(|w| w.focused) {
            if let Some(last) = self.windows.last_mut() {
                last.focused = true;
            }
        }

        let active_idx = self.active_window_index();

        match self.mode {
            SurfaceMode::Ambient => {
                self.ai_rail_rect = None;
                for win in &mut self.windows {
                    win.rect = Rect::new(0, 0, 0, 0);
                }
            }
            SurfaceMode::Split => {
                let primary_bounds = self.primary_monitor().logical_rect();
                let mut active_rail = None;

                let monitors = self.monitors.clone();
                let find_monitor = |name: &str| -> MonitorOutput {
                    monitors
                        .iter()
                        .find(|m| m.name == name)
                        .cloned()
                        .unwrap_or_else(|| {
                            monitors
                                .iter()
                                .find(|m| m.primary)
                                .cloned()
                                .unwrap_or_else(MonitorOutput::default_laptop_panel)
                        })
                };

                for (idx, win) in self.windows.iter_mut().enumerate() {
                    let bounds = find_monitor(&win.monitor).logical_rect();
                    let effective_layout = match win.layout {
                        EmbeddedLayout::Right70 => EmbeddedLayout::Right70,
                        EmbeddedLayout::Left70 | EmbeddedLayout::Fullscreen => {
                            EmbeddedLayout::Left70
                        }
                    };
                    let (win_rect, rail_rect) = compute_split_rects(bounds, effective_layout);
                    win.rect = win_rect;
                    if Some(idx) == active_idx {
                        active_rail = Some(rail_rect);
                    }
                }

                self.ai_rail_rect = Some(active_rail.unwrap_or_else(|| {
                    compute_split_rects(primary_bounds, EmbeddedLayout::Left70).1
                }));
            }
            SurfaceMode::Immersive => {
                self.ai_rail_rect = None;
                let rects: Vec<Rect> = self
                    .windows
                    .iter()
                    .map(|w| self.monitor_by_name(&w.monitor).logical_rect())
                    .collect();
                for (win, rect) in self.windows.iter_mut().zip(rects) {
                    win.rect = rect;
                }
            }
        }
    }
}

fn compute_split_rects(bounds: Rect, layout: EmbeddedLayout) -> (Rect, Rect) {
    let embedded_width = ((bounds.width as f64) * 0.7).round() as u32;
    let rail_width = bounds.width.saturating_sub(embedded_width);

    match layout {
        EmbeddedLayout::Right70 => {
            let rail = Rect::new(bounds.x, bounds.y, rail_width, bounds.height);
            let win = Rect::new(
                bounds.x + rail_width as i32,
                bounds.y,
                embedded_width,
                bounds.height,
            );
            (win, rail)
        }
        EmbeddedLayout::Left70 | EmbeddedLayout::Fullscreen => {
            let win = Rect::new(bounds.x, bounds.y, embedded_width, bounds.height);
            let rail = Rect::new(
                bounds.x + embedded_width as i32,
                bounds.y,
                rail_width,
                bounds.height,
            );
            (win, rail)
        }
    }
}

/// Target specification accepted by `compositor.hotplug_monitor` `"remove"` action.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum MonitorRemoveTarget {
    Name(String),
    Monitor { name: String },
}

impl MonitorRemoveTarget {
    fn into_name(self) -> String {
        match self {
            Self::Name(name) => name,
            Self::Monitor { name } => name,
        }
    }
}

/// Parsed payload for `compositor.hotplug_monitor`.
#[derive(Debug, Clone)]
pub enum HotplugAction {
    Add(MonitorOutput),
    Remove(String),
}

impl HotplugAction {
    /// Parses `{"action": "add"|"remove", "monitor": ...}` into a typed hotplug action.
    pub fn from_value(value: Value) -> Result<Self, CompositorError> {
        let obj = value
            .as_object()
            .ok_or_else(|| CompositorError::InvalidHotplugParams("expected JSON object".into()))?;

        let action = obj
            .get("action")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                CompositorError::InvalidHotplugParams("missing string field 'action'".into())
            })?;

        match action {
            "add" => {
                let monitor_val = obj.get("monitor").cloned().ok_or_else(|| {
                    CompositorError::InvalidHotplugParams("missing 'monitor' for add action".into())
                })?;
                let monitor: MonitorOutput =
                    serde_json::from_value(monitor_val).map_err(|e| {
                        CompositorError::InvalidHotplugParams(format!("invalid MonitorOutput: {e}"))
                    })?;
                if monitor.name.trim().is_empty() {
                    return Err(CompositorError::InvalidHotplugParams(
                        "monitor name cannot be empty".into(),
                    ));
                }
                Ok(Self::Add(monitor))
            }
            "remove" => {
                let target_val = obj
                    .get("monitor")
                    .or_else(|| obj.get("name"))
                    .cloned()
                    .ok_or_else(|| {
                        CompositorError::InvalidHotplugParams(
                            "missing 'monitor' (or 'name') for remove action".into(),
                        )
                    })?;
                let target: MonitorRemoveTarget =
                    serde_json::from_value(target_val).map_err(|e| {
                        CompositorError::InvalidHotplugParams(format!(
                            "invalid monitor remove target: {e}"
                        ))
                    })?;
                let name = target.into_name();
                if name.trim().is_empty() {
                    return Err(CompositorError::InvalidHotplugParams(
                        "monitor name cannot be empty".into(),
                    ));
                }
                Ok(Self::Remove(name))
            }
            other => Err(CompositorError::InvalidHotplugParams(format!(
                "unsupported hotplug action '{other}', expected 'add' or 'remove'"
            ))),
        }
    }
}

/// Async compositor daemon serving scene graph state and layout commands over UDS JSON-RPC 2.0 NDJSON.
#[derive(Debug, Clone)]
pub struct CompositorDaemon {
    scene: Arc<Mutex<SurfaceSceneGraph>>,
}

impl Default for CompositorDaemon {
    fn default() -> Self {
        Self::new()
    }
}

impl CompositorDaemon {
    pub fn new() -> Self {
        Self {
            scene: Arc::new(Mutex::new(SurfaceSceneGraph::new())),
        }
    }

    pub fn with_scene(scene: SurfaceSceneGraph) -> Self {
        Self {
            scene: Arc::new(Mutex::new(scene)),
        }
    }

    /// Returns a handle to the underlying scene graph mutex.
    pub fn scene(&self) -> Arc<Mutex<SurfaceSceneGraph>> {
        Arc::clone(&self.scene)
    }

    /// Returns a snapshot of the current scene graph.
    pub fn get_scene(&self) -> SceneSnapshot {
        self.scene
            .lock()
            .expect("scene graph mutex poisoned")
            .snapshot()
    }

    /// Applies a [`SurfaceCommand`] and returns the resulting [`SceneSnapshot`].
    pub fn apply_command(&self, cmd: SurfaceCommand) -> SceneSnapshot {
        self.scene
            .lock()
            .expect("scene graph mutex poisoned")
            .apply_command(cmd)
    }

    /// Applies a monitor hotplug action and returns the reflowed [`SceneSnapshot`].
    pub fn hotplug_monitor(&self, action: HotplugAction) -> SceneSnapshot {
        let mut guard = self.scene.lock().expect("scene graph mutex poisoned");
        match action {
            HotplugAction::Add(monitor) => guard.add_monitor(monitor),
            HotplugAction::Remove(name) => guard.remove_monitor(&name),
        }
    }

    /// Serves JSON-RPC 2.0 NDJSON requests over a Unix Domain Socket.
    pub async fn serve_uds(self: Arc<Self>, socket_path: PathBuf) -> std::io::Result<JoinHandle<()>> {
        if let Some(parent) = socket_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        if socket_path.exists() {
            let _ = std::fs::remove_file(&socket_path);
        }

        let listener = UnixListener::bind(&socket_path)?;
        info!(path = %socket_path.display(), "aether-compositor UDS server listening");

        let handle = tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        let daemon = Arc::clone(&self);
                        tokio::spawn(async move {
                            daemon.serve_connection(stream).await;
                        });
                    }
                    Err(err) => {
                        warn!(error = %err, "aether-compositor UDS accept error");
                        break;
                    }
                }
            }
        });

        Ok(handle)
    }

    async fn serve_connection(self: Arc<Self>, stream: UnixStream) {
        let mut reader = BufReader::new(stream);

        loop {
            match read_ndjson::<JsonRpcRequest, _>(&mut reader).await {
                Ok(Some(req)) => {
                    let resp = self.handle_rpc(req).await;
                    if write_ndjson(reader.get_mut(), &resp).await.is_err() {
                        break;
                    }
                }
                Ok(None) => break,
                Err(err) => {
                    debug!(error = %err, "failed to parse NDJSON request on aether-compositor UDS");
                    let resp =
                        JsonRpcResponse::err("", -32700, format!("Parse error: {err}"), None);
                    let _ = write_ndjson(reader.get_mut(), &resp).await;
                    break;
                }
            }
        }
    }

    async fn handle_rpc(&self, req: JsonRpcRequest) -> JsonRpcResponse {
        if req.jsonrpc != "2.0" {
            return JsonRpcResponse::err(
                req.id,
                -32600,
                format!("Invalid JSON-RPC version: {}", req.jsonrpc),
                None,
            );
        }

        match req.method.as_str() {
            "surface.command" => {
                let cmd: SurfaceCommand = match serde_json::from_value(req.params) {
                    Ok(cmd) => cmd,
                    Err(err) => {
                        return JsonRpcResponse::err(
                            req.id,
                            -32602,
                            format!("Invalid SurfaceCommand params: {err}"),
                            None,
                        );
                    }
                };
                let snapshot = self.apply_command(cmd);
                serialize_snapshot_response(req.id, snapshot)
            }
            "compositor.get_scene" => {
                let snapshot = self.get_scene();
                serialize_snapshot_response(req.id, snapshot)
            }
            "compositor.hotplug_monitor" => match HotplugAction::from_value(req.params) {
                Ok(action) => {
                    let snapshot = self.hotplug_monitor(action);
                    serialize_snapshot_response(req.id, snapshot)
                }
                Err(err) => JsonRpcResponse::err(req.id, -32602, err.to_string(), None),
            },
            other => JsonRpcResponse::err(req.id, -32601, format!("Method not found: {other}"), None),
        }
    }
}

fn serialize_snapshot_response(id: String, snapshot: SceneSnapshot) -> JsonRpcResponse {
    match serde_json::to_value(snapshot) {
        Ok(val) => JsonRpcResponse::ok(id, val),
        Err(err) => JsonRpcResponse::err(
            id,
            -32603,
            format!("Failed to serialize SceneSnapshot: {err}"),
            None,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aios_protocol::uds_rpc_call;
    use serde_json::json;
    use tempfile::tempdir;

    #[test]
    fn layer_z_order_maintains_compositor_stacking_hierarchy() {
        assert!(LayerZOrder::Background < LayerZOrder::EmbeddedApp);
        assert!(LayerZOrder::EmbeddedApp < LayerZOrder::AiContextRail);
        assert!(LayerZOrder::AiContextRail < LayerZOrder::FloatingPill);
        assert!(LayerZOrder::FloatingPill < LayerZOrder::ApprovalOverlay);
    }

    #[test]
    fn split_layout_computes_exact_70_30_hidpi_geometry_for_left_and_right() {
        let mut graph = SurfaceSceneGraph::new();
        let initial = graph.snapshot();
        assert_eq!(initial.mode, SurfaceMode::Ambient);
        assert_eq!(initial.monitors.len(), 1);
        assert_eq!(initial.monitors[0].name, "eDP-1");
        assert_eq!(initial.monitors[0].logical_width(), 1280);
        assert_eq!(initial.monitors[0].logical_height(), 800);
        assert_eq!(initial.ambient_canvas_rect, Rect::new(0, 0, 1280, 800));
        assert_eq!(initial.ai_rail_rect, None);
        assert!(initial.windows.is_empty());

        // Launch with Left70 -> 70% window at x=0 (896x800), 30% AI rail at x=896 (384x800).
        let left_scene = graph.apply_command(SurfaceCommand::LaunchEmbedded {
            app_id: "org.gnome.Evince".to_string(),
            target: Some("/tmp/contract.pdf".to_string()),
            layout: EmbeddedLayout::Left70,
        });
        assert_eq!(left_scene.mode, SurfaceMode::Split);
        assert_eq!(left_scene.windows.len(), 1);
        let left_win = &left_scene.windows[0];
        assert!(left_win.focused);
        assert_eq!(left_win.monitor, "eDP-1");
        assert_eq!(left_win.rect, Rect::new(0, 0, 896, 800));
        let left_rail = left_scene.ai_rail_rect.expect("ai_rail_rect in split");
        assert_eq!(left_rail, Rect::new(896, 0, 384, 800));
        assert!(!left_win.rect.intersects(&left_rail));
        assert_eq!(left_win.rect.width + left_rail.width, 1280);

        // Launch/update with Right70 -> 30% AI rail at x=0 (384x800), 70% window at x=384 (896x800).
        let right_scene = graph.apply_command(SurfaceCommand::LaunchEmbedded {
            app_id: "org.gnome.Evince".to_string(),
            target: Some("/tmp/contract.pdf".to_string()),
            layout: EmbeddedLayout::Right70,
        });
        assert_eq!(right_scene.mode, SurfaceMode::Split);
        assert_eq!(right_scene.windows.len(), 1);
        let right_win = &right_scene.windows[0];
        let right_rail = right_scene.ai_rail_rect.expect("ai_rail_rect in split");
        assert_eq!(right_rail, Rect::new(0, 0, 384, 800));
        assert_eq!(right_win.rect, Rect::new(384, 0, 896, 800));
        assert!(!right_win.rect.intersects(&right_rail));
        assert_eq!(right_win.rect.width + right_rail.width, 1280);
    }

    #[test]
    fn immersive_and_close_transitions_return_to_ambient() {
        let mut graph = SurfaceSceneGraph::new();

        // Launch two embedded windows: first Right70, second Fullscreen -> Immersive.
        let split_scene = graph.apply_command(SurfaceCommand::LaunchEmbedded {
            app_id: "org.mozilla.firefox".to_string(),
            target: Some("https://example.com".to_string()),
            layout: EmbeddedLayout::Right70,
        });
        assert_eq!(split_scene.mode, SurfaceMode::Split);

        let immersive_scene = graph.apply_command(SurfaceCommand::LaunchEmbedded {
            app_id: "org.gnome.Ptyxis".to_string(),
            target: None,
            layout: EmbeddedLayout::Fullscreen,
        });
        assert_eq!(immersive_scene.mode, SurfaceMode::Immersive);
        assert_eq!(immersive_scene.ai_rail_rect, None);
        let term = immersive_scene
            .windows
            .iter()
            .find(|w| w.app_id == "org.gnome.Ptyxis")
            .unwrap();
        assert!(term.focused);
        assert_eq!(term.rect, Rect::new(0, 0, 1280, 800));

        // Switching to Ambient hides embedded windows and clears ai_rail_rect.
        let ambient_scene = graph.apply_command(SurfaceCommand::SetMode {
            mode: SurfaceMode::Ambient,
        });
        assert_eq!(ambient_scene.mode, SurfaceMode::Ambient);
        assert_eq!(ambient_scene.ai_rail_rect, None);
        assert!(ambient_scene.windows.is_empty());
        assert_eq!(
            ambient_scene.ambient_canvas_rect,
            Rect::new(0, 0, 1280, 800)
        );

        // FocusEmbedded brings firefox back in Split mode with Right70 preserved.
        let refocused = graph.apply_command(SurfaceCommand::FocusEmbedded {
            app_id: "org.mozilla.firefox".to_string(),
        });
        assert_eq!(refocused.mode, SurfaceMode::Split);
        let ff = refocused
            .windows
            .iter()
            .find(|w| w.app_id == "org.mozilla.firefox")
            .unwrap();
        assert!(ff.focused);
        assert_eq!(ff.rect, Rect::new(384, 0, 896, 800));
        assert_eq!(refocused.ai_rail_rect, Some(Rect::new(0, 0, 384, 800)));

        // SetMode(Immersive) expands focused firefox to 100% fullscreen.
        let ff_immersive = graph.apply_command(SurfaceCommand::SetMode {
            mode: SurfaceMode::Immersive,
        });
        assert_eq!(ff_immersive.mode, SurfaceMode::Immersive);
        assert_eq!(ff_immersive.ai_rail_rect, None);
        let ff_full = ff_immersive
            .windows
            .iter()
            .find(|w| w.app_id == "org.mozilla.firefox")
            .unwrap();
        assert_eq!(ff_full.rect, Rect::new(0, 0, 1280, 800));

        // SetMode(Split) restores 70/30 split for focused firefox.
        let ff_split = graph.apply_command(SurfaceCommand::SetMode {
            mode: SurfaceMode::Split,
        });
        assert_eq!(ff_split.mode, SurfaceMode::Split);
        assert_eq!(ff_split.ai_rail_rect, Some(Rect::new(0, 0, 384, 800)));

        // Closing one of two windows keeps Split mode and focuses the remaining window.
        let after_first_close = graph.apply_command(SurfaceCommand::CloseEmbedded {
            app_id: "org.mozilla.firefox".to_string(),
        });
        assert_eq!(after_first_close.mode, SurfaceMode::Split);
        assert_eq!(after_first_close.windows.len(), 1);
        assert_eq!(after_first_close.windows[0].app_id, "org.gnome.Ptyxis");
        assert!(after_first_close.windows[0].focused);
        assert_eq!(
            after_first_close.windows[0].rect,
            Rect::new(0, 0, 896, 800)
        );
        assert_eq!(
            after_first_close.ai_rail_rect,
            Some(Rect::new(896, 0, 384, 800))
        );

        // Closing the last embedded window returns cleanly to Ambient.
        let after_last_close = graph.apply_command(SurfaceCommand::CloseEmbedded {
            app_id: "org.gnome.Ptyxis".to_string(),
        });
        assert_eq!(after_last_close.mode, SurfaceMode::Ambient);
        assert!(after_last_close.windows.is_empty());
        assert_eq!(after_last_close.ai_rail_rect, None);
        assert_eq!(
            after_last_close.ambient_canvas_rect,
            Rect::new(0, 0, 1280, 800)
        );
    }

    #[test]
    fn external_monitor_unplug_reflows_embedded_windows_to_laptop_panel() {
        let mut graph = SurfaceSceneGraph::new();

        // Plug in an external 4K display (3840x2160 @ 1.5x -> 2560x1440 logical) as primary.
        let with_ext = graph.add_monitor(MonitorOutput::new("DP-1", 3840, 2160, 1.5, true));
        assert_eq!(with_ext.monitors.len(), 2);
        assert_eq!(with_ext.ambient_canvas_rect, Rect::new(0, 0, 2560, 1440));

        // Launch embedded app onto the external display.
        let on_ext = graph.apply_command(SurfaceCommand::LaunchEmbedded {
            app_id: "org.libreoffice.Writer".to_string(),
            target: Some("/home/user/report.odt".to_string()),
            layout: EmbeddedLayout::Left70,
        });
        assert_eq!(on_ext.windows[0].monitor, "DP-1");
        // 70% of 2560 = 1792, 30% = 768.
        assert_eq!(on_ext.windows[0].rect, Rect::new(0, 0, 1792, 1440));
        assert_eq!(on_ext.ai_rail_rect, Some(Rect::new(1792, 0, 768, 1440)));

        // Unplug external monitor -> embedded window automatically reflows onto eDP-1 (1280x800).
        let after_unplug = graph.remove_monitor("DP-1");
        assert_eq!(after_unplug.monitors.len(), 1);
        assert_eq!(after_unplug.monitors[0].name, "eDP-1");
        assert!(after_unplug.monitors[0].primary);
        assert_eq!(after_unplug.ambient_canvas_rect, Rect::new(0, 0, 1280, 800));
        assert_eq!(after_unplug.windows.len(), 1);
        assert_eq!(after_unplug.windows[0].monitor, "eDP-1");
        assert_eq!(after_unplug.windows[0].rect, Rect::new(0, 0, 896, 800));
        assert_eq!(after_unplug.ai_rail_rect, Some(Rect::new(896, 0, 384, 800)));
    }

    #[tokio::test]
    async fn uds_ipc_handles_surface_commands_and_hotplug_events() {
        let dir = tempdir().unwrap();
        let sock = dir.path().join("aether-compositor.sock");

        let daemon = Arc::new(CompositorDaemon::new());
        let server = Arc::clone(&daemon)
            .serve_uds(sock.clone())
            .await
            .expect("start compositor UDS server");

        // 1. compositor.get_scene
        let scene_resp = uds_rpc_call(&sock, &JsonRpcRequest::new("compositor.get_scene", json!({})))
            .await
            .expect("get_scene RPC");
        let initial: SceneSnapshot =
            serde_json::from_value(scene_resp.result.expect("get_scene result"))
                .expect("deserialize SceneSnapshot");
        assert_eq!(initial.mode, SurfaceMode::Ambient);
        assert_eq!(initial.monitors[0].name, "eDP-1");
        assert_eq!(initial.ambient_canvas_rect, Rect::new(0, 0, 1280, 800));

        // 2. compositor.hotplug_monitor (add external 1920x1080 @ 1.0x primary display)
        let add_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new(
                "compositor.hotplug_monitor",
                json!({
                    "action": "add",
                    "monitor": {
                        "name": "HDMI-A-1",
                        "width": 1920,
                        "height": 1080,
                        "scale": 1.0,
                        "primary": true
                    }
                }),
            ),
        )
        .await
        .expect("hotplug add RPC");
        let after_add: SceneSnapshot =
            serde_json::from_value(add_resp.result.expect("hotplug add result"))
                .expect("deserialize after_add");
        assert_eq!(after_add.monitors.len(), 2);
        assert_eq!(after_add.ambient_canvas_rect, Rect::new(0, 0, 1920, 1080));

        // 3. surface.command (LaunchEmbedded Left70 on HDMI-A-1)
        let launch_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new(
                "surface.command",
                serde_json::to_value(SurfaceCommand::LaunchEmbedded {
                    app_id: "org.gnome.Evince".to_string(),
                    target: Some("/tmp/spec.pdf".to_string()),
                    layout: EmbeddedLayout::Left70,
                })
                .unwrap(),
            ),
        )
        .await
        .expect("surface.command launch RPC");
        let launched: SceneSnapshot =
            serde_json::from_value(launch_resp.result.expect("launch result"))
                .expect("deserialize launched");
        assert_eq!(launched.mode, SurfaceMode::Split);
        assert_eq!(launched.windows[0].monitor, "HDMI-A-1");
        // 70% of 1920 = 1344, 30% = 576.
        assert_eq!(launched.windows[0].rect, Rect::new(0, 0, 1344, 1080));
        assert_eq!(launched.ai_rail_rect, Some(Rect::new(1344, 0, 576, 1080)));

        // 4. compositor.hotplug_monitor (remove HDMI-A-1 -> reflows back to eDP-1)
        let remove_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new(
                "compositor.hotplug_monitor",
                json!({
                    "action": "remove",
                    "monitor": "HDMI-A-1"
                }),
            ),
        )
        .await
        .expect("hotplug remove RPC");
        let after_remove: SceneSnapshot =
            serde_json::from_value(remove_resp.result.expect("hotplug remove result"))
                .expect("deserialize after_remove");
        assert_eq!(after_remove.monitors.len(), 1);
        assert_eq!(after_remove.windows[0].monitor, "eDP-1");
        assert_eq!(after_remove.windows[0].rect, Rect::new(0, 0, 896, 800));
        assert_eq!(
            after_remove.ai_rail_rect,
            Some(Rect::new(896, 0, 384, 800))
        );

        // 5. surface.command (CloseEmbedded -> returns to Ambient)
        let close_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new(
                "surface.command",
                serde_json::to_value(SurfaceCommand::CloseEmbedded {
                    app_id: "org.gnome.Evince".to_string(),
                })
                .unwrap(),
            ),
        )
        .await
        .expect("surface.command close RPC");
        let closed: SceneSnapshot =
            serde_json::from_value(close_resp.result.expect("close result"))
                .expect("deserialize closed");
        assert_eq!(closed.mode, SurfaceMode::Ambient);
        assert!(closed.windows.is_empty());
        assert_eq!(closed.ai_rail_rect, None);

        server.abort();
    }
}
