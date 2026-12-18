//! Native GTK4 + gtk4-layer-shell + WebKitGTK 6.0 Wayland host for `ai-shell`.

use std::ffi::CString;
use std::fmt;
use std::io::ErrorKind;
use std::net::SocketAddr;
use std::os::raw::c_int;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tracing::{debug, warn};

const DEFAULT_DIST_DIR: &str = "/opt/aios/shell";
const MAX_REQUEST_BYTES: usize = 16 * 1024;

mod ffi {
    use std::os::raw::{c_char, c_int};

    unsafe extern "C" {
        pub fn aios_layer_host_check_support() -> c_int;
        pub fn aios_layer_host_run(
            url: *const c_char,
            layer_mode: c_int,
            exclusive_zone: c_int,
        ) -> c_int;
    }
}

/// Wayland `zwlr_layer_shell_v1` layer assignment for the ambient shell surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerMode {
    Background,
    Bottom,
    Top,
    Overlay,
}

impl LayerMode {
    /// Returns the integer code expected by `aios_layer_host_run`.
    pub fn as_c_int(self) -> c_int {
        match self {
            Self::Background => 0,
            Self::Bottom => 1,
            Self::Top => 2,
            Self::Overlay => 3,
        }
    }

    /// Returns the canonical lowercase CLI/JSON representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Bottom => "bottom",
            Self::Top => "top",
            Self::Overlay => "overlay",
        }
    }
}

impl fmt::Display for LayerMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for LayerMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "background" => Ok(Self::Background),
            "bottom" => Ok(Self::Bottom),
            "top" => Ok(Self::Top),
            "overlay" => Ok(Self::Overlay),
            other => Err(format!(
                "invalid layer '{other}' (expected background|bottom|top|overlay)"
            )),
        }
    }
}

/// Checks that native GTK4, gtk4-layer-shell, and WebKitGTK 6.0 symbols are linked and valid.
pub fn check_native_support() -> bool {
    // SAFETY: Pure version-query FFI call requiring no display server or arguments.
    unsafe { ffi::aios_layer_host_check_support() == 1 }
}

/// Launches the borderless Wayland layer-shell WebKitGTK host pointing at `url`.
pub fn run_layer_host(
    url: &str,
    layer: LayerMode,
    exclusive_zone: i32,
) -> Result<i32, String> {
    let c_url = CString::new(url).map_err(|_| "url contains interior NUL byte".to_string())?;
    // SAFETY: `c_url` is a valid NUL-terminated C string that outlives `aios_layer_host_run`.
    let status = unsafe {
        ffi::aios_layer_host_run(
            c_url.as_ptr(),
            layer.as_c_int(),
            exclusive_zone as c_int,
        )
    };
    Ok(status as i32)
}

/// Parsed runtime configuration for `aios-shell-host`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellHostConfig {
    pub dist_dir: PathBuf,
    pub url: Option<String>,
    pub layer: LayerMode,
    pub exclusive_zone: i32,
    pub check_env: bool,
}

impl Default for ShellHostConfig {
    fn default() -> Self {
        Self {
            dist_dir: PathBuf::from(DEFAULT_DIST_DIR),
            url: None,
            layer: LayerMode::Overlay,
            exclusive_zone: -1,
            check_env: false,
        }
    }
}

impl ShellHostConfig {
    /// Parses CLI flags (excluding argv[0], e.g. `std::env::args().skip(1)`).
    pub fn from_args<I, S>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut config = Self::default();
        let mut iter = args.into_iter().map(|s| s.as_ref().to_owned());

        while let Some(arg) = iter.next() {
            let (flag, inline_val) = match arg.split_once('=') {
                Some((k, v)) => (k.to_owned(), Some(v.to_owned())),
                None => (arg, None),
            };

            match flag.as_str() {
                "--dist-dir" => {
                    let val = take_flag_value("--dist-dir", inline_val, &mut iter)?;
                    config.dist_dir = PathBuf::from(val);
                }
                "--url" => {
                    let val = take_flag_value("--url", inline_val, &mut iter)?;
                    config.url = Some(val);
                }
                "--layer" => {
                    let val = take_flag_value("--layer", inline_val, &mut iter)?;
                    config.layer = LayerMode::from_str(&val)?;
                }
                "--exclusive-zone" => {
                    let val = take_flag_value("--exclusive-zone", inline_val, &mut iter)?;
                    config.exclusive_zone = val
                        .parse::<i32>()
                        .map_err(|e| format!("invalid --exclusive-zone '{val}': {e}"))?;
                }
                "--check-env" => {
                    if inline_val.is_some() {
                        return Err("--check-env does not take a value".to_string());
                    }
                    config.check_env = true;
                }
                other => {
                    return Err(format!("unknown argument: {other}"));
                }
            }
        }

        Ok(config)
    }
}

fn take_flag_value(
    flag: &str,
    inline_val: Option<String>,
    iter: &mut impl Iterator<Item = String>,
) -> Result<String, String> {
    match inline_val {
        Some(v) => Ok(v),
        None => iter
            .next()
            .ok_or_else(|| format!("missing value for {flag}")),
    }
}

/// Starts an embedded HTTP/1.1 static file server on `127.0.0.1:0` serving `dist_dir`.
///
/// Rejects path traversal attempts (`..` segments, symlinks escaping `dist_dir`, etc.)
/// with `403 Forbidden`.
pub async fn serve_dist_dir(dist_dir: PathBuf) -> std::io::Result<(SocketAddr, JoinHandle<()>)> {
    let canonical_root = tokio::fs::canonicalize(&dist_dir).await?;
    if !canonical_root.is_dir() {
        return Err(std::io::Error::new(
            ErrorKind::InvalidInput,
            format!("dist_dir '{}' is not a directory", dist_dir.display()),
        ));
    }

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let local_addr = listener.local_addr()?;

    let handle = tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((stream, _peer)) => {
                    let root = canonical_root.clone();
                    tokio::spawn(async move {
                        if let Err(err) = handle_connection(stream, &root).await {
                            debug!(error = %err, "static server connection error");
                        }
                    });
                }
                Err(err) => {
                    warn!(error = %err, "static server accept failed");
                    break;
                }
            }
        }
    });

    Ok((local_addr, handle))
}

async fn handle_connection(mut stream: TcpStream, canonical_root: &Path) -> std::io::Result<()> {
    let mut buf = [0u8; MAX_REQUEST_BYTES];
    let n = stream.read(&mut buf).await?;
    if n == 0 {
        return Ok(());
    }

    let req_text = String::from_utf8_lossy(&buf[..n]);
    let Some(request_line) = req_text.lines().next() else {
        return write_status_response(&mut stream, 400, "Bad Request", b"Bad Request").await;
    };

    let mut parts = request_line.split_whitespace();
    let (Some(method), Some(raw_target), Some(version)) =
        (parts.next(), parts.next(), parts.next())
    else {
        return write_status_response(&mut stream, 400, "Bad Request", b"Malformed request line")
            .await;
    };

    if !version.starts_with("HTTP/1.") {
        return write_status_response(
            &mut stream,
            400,
            "Bad Request",
            b"Unsupported HTTP version",
        )
        .await;
    }

    let is_head = match method {
        "GET" => false,
        "HEAD" => true,
        _ => {
            return write_status_response(
                &mut stream,
                405,
                "Method Not Allowed",
                b"Method Not Allowed",
            )
            .await;
        }
    };

    let path_only = raw_target
        .split(['?', '#'])
        .next()
        .unwrap_or(raw_target);

    let Some(decoded_path) = percent_decode(path_only) else {
        return write_status_response(&mut stream, 400, "Bad Request", b"Invalid URI encoding")
            .await;
    };

    let rel_path = match sanitize_request_path(&decoded_path) {
        Ok(rel) => rel,
        Err(()) => {
            return write_status_response(&mut stream, 403, "Forbidden", b"Forbidden").await;
        }
    };

    let candidate = canonical_root.join(&rel_path);
    let resolved = match tokio::fs::canonicalize(&candidate).await {
        Ok(path) => path,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            return write_status_response(&mut stream, 404, "Not Found", b"Not Found").await;
        }
        Err(err) if err.kind() == ErrorKind::PermissionDenied => {
            return write_status_response(&mut stream, 403, "Forbidden", b"Forbidden").await;
        }
        Err(_) => {
            return write_status_response(
                &mut stream,
                500,
                "Internal Server Error",
                b"Internal Server Error",
            )
            .await;
        }
    };

    if !resolved.starts_with(canonical_root) {
        return write_status_response(&mut stream, 403, "Forbidden", b"Forbidden").await;
    }

    let final_path = if resolved.is_dir() {
        let index = resolved.join("index.html");
        match tokio::fs::canonicalize(&index).await {
            Ok(p) if p.starts_with(canonical_root) => p,
            Ok(_) => {
                return write_status_response(&mut stream, 403, "Forbidden", b"Forbidden").await;
            }
            Err(_) => {
                return write_status_response(&mut stream, 404, "Not Found", b"Not Found").await;
            }
        }
    } else {
        resolved
    };

    let bytes = match tokio::fs::read(&final_path).await {
        Ok(data) => data,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            return write_status_response(&mut stream, 404, "Not Found", b"Not Found").await;
        }
        Err(err) if err.kind() == ErrorKind::PermissionDenied => {
            return write_status_response(&mut stream, 403, "Forbidden", b"Forbidden").await;
        }
        Err(_) => {
            return write_status_response(
                &mut stream,
                500,
                "Internal Server Error",
                b"Internal Server Error",
            )
            .await;
        }
    };

    let content_type = content_type_for_path(&final_path);
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
        bytes.len()
    );
    stream.write_all(header.as_bytes()).await?;
    if !is_head {
        stream.write_all(&bytes).await?;
    }
    stream.flush().await
}

fn sanitize_request_path(decoded_path: &str) -> Result<PathBuf, ()> {
    if !decoded_path.starts_with('/') || decoded_path.contains('\0') || decoded_path.contains('\\') {
        return Err(());
    }

    let trimmed = decoded_path.trim_start_matches('/');
    if trimmed.is_empty() {
        return Ok(PathBuf::from("index.html"));
    }

    let mut clean = PathBuf::new();
    for segment in trimmed.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(());
        }
        clean.push(segment);
    }

    if clean.as_os_str().is_empty() {
        return Ok(PathBuf::from("index.html"));
    }

    for component in clean.components() {
        if !matches!(component, Component::Normal(_)) {
            return Err(());
        }
    }

    Ok(clean)
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8(out).ok()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn content_type_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("json") => "application/json; charset=utf-8",
        Some("png") => "image/png",
        _ => "application/octet-stream",
    }
}

async fn write_status_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes()).await?;
    stream.write_all(body).await?;
    stream.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    async fn http_get(addr: SocketAddr, target: &str) -> (String, Vec<u8>) {
        let mut stream = TcpStream::connect(addr).await.expect("connect to server");
        let req = format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
        stream.write_all(req.as_bytes()).await.expect("write request");
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await.expect("read response");
        let split = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("HTTP header separator");
        let headers = String::from_utf8_lossy(&raw[..split]).into_owned();
        let body = raw[split + 4..].to_vec();
        (headers, body)
    }

    #[test]
    fn native_gtk4_layer_shell_and_webkit_are_linked() {
        assert!(check_native_support());
    }

    #[tokio::test]
    async fn embedded_static_server_serves_dist_and_blocks_path_traversal() {
        let dir = tempdir().expect("tempdir");
        std::fs::write(dir.path().join("index.html"), b"<html><body>AIOS</body></html>")
            .expect("write index.html");
        std::fs::write(dir.path().join("app.js"), b"console.log('aios');")
            .expect("write app.js");
        std::fs::write(dir.path().join("style.css"), b"body{background:#080a0f}")
            .expect("write style.css");

        let (addr, handle) = serve_dist_dir(dir.path().to_path_buf())
            .await
            .expect("serve_dist_dir");

        let (hdr_index, body_index) = http_get(addr, "/").await;
        assert!(hdr_index.starts_with("HTTP/1.1 200 OK"), "headers: {hdr_index}");
        assert!(
            hdr_index.contains("Content-Type: text/html; charset=utf-8"),
            "headers: {hdr_index}"
        );
        assert_eq!(body_index, b"<html><body>AIOS</body></html>");

        let (hdr_js, body_js) = http_get(addr, "/app.js").await;
        assert!(hdr_js.starts_with("HTTP/1.1 200 OK"), "headers: {hdr_js}");
        assert!(
            hdr_js.contains("Content-Type: application/javascript; charset=utf-8"),
            "headers: {hdr_js}"
        );
        assert_eq!(body_js, b"console.log('aios');");

        let (hdr_css, _) = http_get(addr, "/style.css").await;
        assert!(hdr_css.starts_with("HTTP/1.1 200 OK"), "headers: {hdr_css}");
        assert!(hdr_css.contains("Content-Type: text/css; charset=utf-8"));

        let (hdr_traversal, _) = http_get(addr, "/../etc/passwd").await;
        assert!(
            hdr_traversal.starts_with("HTTP/1.1 403 ")
                || hdr_traversal.starts_with("HTTP/1.1 404 "),
            "expected 403 or 404 for traversal, got: {hdr_traversal}"
        );

        let (hdr_encoded, _) = http_get(addr, "/%2e%2e/etc/passwd").await;
        assert!(
            hdr_encoded.starts_with("HTTP/1.1 403 "),
            "expected 403 for percent-encoded traversal, got: {hdr_encoded}"
        );

        handle.abort();
    }

    #[test]
    fn cli_config_parses_layer_and_dist_flags() {
        let cfg = ShellHostConfig::from_args([
            "--dist-dir",
            "/srv/aios/shell",
            "--layer",
            "top",
            "--exclusive-zone",
            "48",
            "--url",
            "http://127.0.0.1:5173",
            "--check-env",
        ])
        .expect("parse valid args");

        assert_eq!(cfg.dist_dir, PathBuf::from("/srv/aios/shell"));
        assert_eq!(cfg.layer, LayerMode::Top);
        assert_eq!(cfg.exclusive_zone, 48);
        assert_eq!(cfg.url.as_deref(), Some("http://127.0.0.1:5173"));
        assert!(cfg.check_env);

        let err = ShellHostConfig::from_args(["--layer", "invalid"])
            .expect_err("invalid layer must error");
        assert!(err.contains("invalid layer"));
    }
}
