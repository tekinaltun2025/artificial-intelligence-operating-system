//! Voice perception and streaming TTS/barge-in daemon library.

pub mod adapters;
pub mod pipeline;
pub mod vad;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aios_protocol::{
    read_ndjson, write_ndjson, JsonRpcNotification, JsonRpcRequest, JsonRpcResponse, VoiceEvent,
    VoiceState,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::BufReader;
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{broadcast, Notify};
use tracing::{debug, info, warn};

const EVENT_CHANNEL_CAPACITY: usize = 128;

/// Abstraction over PipeWire WebRTC AEC + RNNoise audio capture.
#[async_trait]
pub trait AudioCapture: Send + Sync {
    async fn start_capture(&self) -> Result<(), String>;
    async fn stop_capture(&self) -> Result<Vec<i16>, String>;
    async fn set_aec_enabled(&self, enabled: bool) -> Result<(), String>;
    async fn set_rnnoise_enabled(&self, enabled: bool) -> Result<(), String>;
}

/// Deterministic mock audio capture simulating PipeWire AEC + RNNoise.
#[derive(Debug)]
pub struct MockAudioCapture {
    capturing: AtomicBool,
    aec_enabled: AtomicBool,
    rnnoise_enabled: AtomicBool,
}

impl Default for MockAudioCapture {
    fn default() -> Self {
        Self {
            capturing: AtomicBool::new(false),
            aec_enabled: AtomicBool::new(true),
            rnnoise_enabled: AtomicBool::new(true),
        }
    }
}

impl MockAudioCapture {
    pub fn is_capturing(&self) -> bool {
        self.capturing.load(Ordering::SeqCst)
    }

    pub fn is_aec_enabled(&self) -> bool {
        self.aec_enabled.load(Ordering::SeqCst)
    }

    pub fn is_rnnoise_enabled(&self) -> bool {
        self.rnnoise_enabled.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl AudioCapture for MockAudioCapture {
    async fn start_capture(&self) -> Result<(), String> {
        self.capturing.store(true, Ordering::SeqCst);
        Ok(())
    }

    async fn stop_capture(&self) -> Result<Vec<i16>, String> {
        self.capturing.store(false, Ordering::SeqCst);
        // Simulated 16kHz mono clean PCM frame slice.
        Ok(vec![0i16; 1600])
    }

    async fn set_aec_enabled(&self, enabled: bool) -> Result<(), String> {
        self.aec_enabled.store(enabled, Ordering::SeqCst);
        Ok(())
    }

    async fn set_rnnoise_enabled(&self, enabled: bool) -> Result<(), String> {
        self.rnnoise_enabled.store(enabled, Ordering::SeqCst);
        Ok(())
    }
}

/// Abstraction over local speech-to-text (`whisper.cpp` / `Sherpa-ONNX`).
#[async_trait]
pub trait SttEngine: Send + Sync {
    async fn transcribe(&self, pcm_samples: &[i16]) -> Result<String, String>;
}

/// Deterministic mock STT engine for unit and integration testing.
#[derive(Debug, Clone)]
pub struct MockSttEngine {
    default_transcript: String,
}

impl Default for MockSttEngine {
    fn default() -> Self {
        Self {
            default_transcript: "sesi yüzde kırk yap".to_string(),
        }
    }
}

impl MockSttEngine {
    pub fn new(default_transcript: impl Into<String>) -> Self {
        Self {
            default_transcript: default_transcript.into(),
        }
    }
}

#[async_trait]
impl SttEngine for MockSttEngine {
    async fn transcribe(&self, pcm_samples: &[i16]) -> Result<String, String> {
        if pcm_samples.is_empty() {
            return Ok(String::new());
        }
        Ok(self.default_transcript.clone())
    }
}

/// Cooperative cancellation signal combining an `AtomicBool` and `tokio::sync::Notify`
/// for instant barge-in interruption of streaming TTS.
#[derive(Debug, Default)]
pub struct TtsCancelSignal {
    cancelled: AtomicBool,
    notify: Notify,
}

impl TtsCancelSignal {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Waits until `cancel()` has been called without missed-wakeup races.
    pub async fn cancelled(&self) {
        loop {
            let notified = self.notify.notified();
            if self.is_cancelled() {
                return;
            }
            notified.await;
            if self.is_cancelled() {
                return;
            }
        }
    }
}

/// Outcome of a streaming TTS synthesis pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TtsOutcome {
    Completed {
        chunks_emitted: usize,
        elapsed_ms: u64,
    },
    Interrupted {
        chunks_emitted: usize,
        elapsed_ms: u64,
    },
}

/// Abstraction over streaming local TTS (`Piper` / `Kokoro`).
#[async_trait]
pub trait TtsEngine: Send + Sync {
    async fn synthesize_streaming(
        &self,
        text: &str,
        cancel: Arc<TtsCancelSignal>,
    ) -> Result<TtsOutcome, String>;
}

/// Mock streaming TTS engine that yields chunks with small async delays and
/// aborts immediately when `TtsCancelSignal` is triggered.
#[derive(Debug, Clone)]
pub struct MockStreamingTtsEngine {
    chunk_delay: Duration,
}

impl Default for MockStreamingTtsEngine {
    fn default() -> Self {
        Self {
            chunk_delay: Duration::from_millis(25),
        }
    }
}

impl MockStreamingTtsEngine {
    pub fn new(chunk_delay: Duration) -> Self {
        Self { chunk_delay }
    }
}

#[async_trait]
impl TtsEngine for MockStreamingTtsEngine {
    async fn synthesize_streaming(
        &self,
        text: &str,
        cancel: Arc<TtsCancelSignal>,
    ) -> Result<TtsOutcome, String> {
        let started_at = Instant::now();
        let total_chunks = text.split_whitespace().count().max(1);
        let mut chunks_emitted = 0;

        for _ in 0..total_chunks {
            if cancel.is_cancelled() {
                return Ok(TtsOutcome::Interrupted {
                    chunks_emitted,
                    elapsed_ms: started_at.elapsed().as_millis() as u64,
                });
            }

            tokio::select! {
                biased;
                _ = cancel.cancelled() => {
                    return Ok(TtsOutcome::Interrupted {
                        chunks_emitted,
                        elapsed_ms: started_at.elapsed().as_millis() as u64,
                    });
                }
                _ = tokio::time::sleep(self.chunk_delay) => {
                    chunks_emitted += 1;
                }
            }
        }

        Ok(TtsOutcome::Completed {
            chunks_emitted,
            elapsed_ms: started_at.elapsed().as_millis() as u64,
        })
    }
}

/// Snapshot of `VoiceDaemon` state returned by `get_state` / `status`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VoiceStatus {
    pub state: VoiceState,
    pub wake_word_enabled: bool,
    pub wake_word_requested: bool,
    pub battery_percent: u8,
}

struct ActiveTts {
    id: u64,
    cancel: Arc<TtsCancelSignal>,
    started_at: Instant,
}

struct VoiceInner {
    state: VoiceState,
    wake_word_requested: bool,
    wake_word_enabled: bool,
    battery_percent: u8,
    next_tts_id: u64,
    active_tts: Option<ActiveTts>,
}

/// Voice daemon coordinating audio capture, STT, streaming TTS, barge-in, and battery policy.
pub struct VoiceDaemon {
    capture: Arc<dyn AudioCapture>,
    stt: Arc<dyn SttEngine>,
    tts: Arc<dyn TtsEngine>,
    inner: Mutex<VoiceInner>,
    events_tx: broadcast::Sender<VoiceEvent>,
    model_dir: Option<PathBuf>,
}

impl VoiceDaemon {
    pub fn new(
        capture: Arc<dyn AudioCapture>,
        stt: Arc<dyn SttEngine>,
        tts: Arc<dyn TtsEngine>,
    ) -> Self {
        let (events_tx, _) = broadcast::channel(EVENT_CHANNEL_CAPACITY);
        Self {
            capture,
            stt,
            tts,
            inner: Mutex::new(VoiceInner {
                state: VoiceState::Idle,
                wake_word_requested: true,
                wake_word_enabled: true,
                battery_percent: 100,
                next_tts_id: 1,
                active_tts: None,
            }),
            events_tx,
            model_dir: None,
        }
    }

    pub fn with_mocks() -> Self {
        Self::new(
            Arc::new(MockAudioCapture::default()),
            Arc::new(MockSttEngine::default()),
            Arc::new(MockStreamingTtsEngine::default()),
        )
    }

    /// Overrides the directory scanned by `voice.get_models` (defaults to `AIOS_MODEL_DIR`
    /// or `/var/lib/aios/models`).
    pub fn with_model_dir(mut self, model_dir: impl Into<PathBuf>) -> Self {
        self.model_dir = Some(model_dir.into());
        self
    }

    fn resolved_model_dir(&self) -> PathBuf {
        if let Some(ref dir) = self.model_dir {
            return dir.clone();
        }
        std::env::var("AIOS_MODEL_DIR")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/var/lib/aios/models"))
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<VoiceEvent> {
        self.events_tx.subscribe()
    }

    pub fn status(&self) -> VoiceStatus {
        let inner = self.inner.lock().expect("voice inner mutex poisoned");
        VoiceStatus {
            state: inner.state,
            wake_word_enabled: inner.wake_word_enabled,
            wake_word_requested: inner.wake_word_requested,
            battery_percent: inner.battery_percent,
        }
    }

    fn emit_event(&self, event: VoiceEvent) {
        let _ = self.events_tx.send(event);
    }

    fn emit_state_changed(&self, state: VoiceState, wake_word_enabled: bool, battery_percent: u8) {
        self.emit_event(VoiceEvent::StateChanged {
            state,
            wake_word_enabled,
            battery_percent,
        });
    }

    /// Starts Push-to-Talk capture. If currently `Speaking`, interrupts active TTS first.
    pub async fn ptt_start(&self) -> VoiceState {
        let was_speaking = {
            let inner = self.inner.lock().expect("voice inner mutex poisoned");
            inner.state == VoiceState::Speaking || inner.active_tts.is_some()
        };

        if was_speaking {
            let _ = self.barge_in("ptt_start").await;
        }

        if let Err(err) = self.capture.start_capture().await {
            warn!(error = %err, "audio capture start failed during ptt_start");
        }

        let (wake_word_enabled, battery_percent, emit_needed) = {
            let mut inner = self.inner.lock().expect("voice inner mutex poisoned");
            let changed = inner.state != VoiceState::Listening || !was_speaking;
            inner.state = VoiceState::Listening;
            (inner.wake_word_enabled, inner.battery_percent, changed)
        };

        if emit_needed {
            self.emit_state_changed(VoiceState::Listening, wake_word_enabled, battery_percent);
        }

        VoiceState::Listening
    }

    /// Stops Push-to-Talk capture, runs STT (or uses `simulated_transcript`), emits
    /// `VoiceEvent::TranscriptFinal`, and returns to `VoiceState::Idle`.
    pub async fn ptt_stop(&self, simulated_transcript: Option<String>) -> Result<String, String> {
        let (wake_word_enabled, battery_percent) = {
            let mut inner = self.inner.lock().expect("voice inner mutex poisoned");
            if inner.state != VoiceState::Listening {
                return Err(format!(
                    "cannot stop PTT while in state {:?}",
                    inner.state
                ));
            }
            inner.state = VoiceState::Processing;
            (inner.wake_word_enabled, inner.battery_percent)
        };

        self.emit_state_changed(VoiceState::Processing, wake_word_enabled, battery_percent);

        let pcm = self.capture.stop_capture().await?;
        let transcript = match simulated_transcript {
            Some(text) => text,
            None => self.stt.transcribe(&pcm).await?,
        };

        self.emit_event(VoiceEvent::TranscriptFinal {
            text: transcript.clone(),
        });

        let (wake_word_enabled, battery_percent, transitioned_to_idle) = {
            let mut inner = self.inner.lock().expect("voice inner mutex poisoned");
            if inner.state == VoiceState::Processing {
                inner.state = VoiceState::Idle;
                (inner.wake_word_enabled, inner.battery_percent, true)
            } else {
                (inner.wake_word_enabled, inner.battery_percent, false)
            }
        };

        if transitioned_to_idle {
            self.emit_state_changed(VoiceState::Idle, wake_word_enabled, battery_percent);
        }

        Ok(transcript)
    }

    fn prepare_speak(&self) -> (u64, Arc<TtsCancelSignal>) {
        let (previous, tts_id, cancel, wake_word_enabled, battery_percent) = {
            let mut inner = self.inner.lock().expect("voice inner mutex poisoned");
            let previous = inner.active_tts.take();
            let tts_id = inner.next_tts_id;
            inner.next_tts_id += 1;
            let cancel = Arc::new(TtsCancelSignal::new());
            inner.active_tts = Some(ActiveTts {
                id: tts_id,
                cancel: cancel.clone(),
                started_at: Instant::now(),
            });
            inner.state = VoiceState::Speaking;
            (
                previous,
                tts_id,
                cancel,
                inner.wake_word_enabled,
                inner.battery_percent,
            )
        };

        if let Some(prev) = previous {
            prev.cancel.cancel();
            self.emit_event(VoiceEvent::TtsInterrupted {
                reason: "superseded".to_string(),
                elapsed_ms: prev.started_at.elapsed().as_millis() as u64,
            });
        }

        self.emit_state_changed(VoiceState::Speaking, wake_word_enabled, battery_percent);
        (tts_id, cancel)
    }

    async fn drive_speak(
        &self,
        tts_id: u64,
        cancel: Arc<TtsCancelSignal>,
        text: String,
    ) -> Result<(), String> {
        let result = self.tts.synthesize_streaming(&text, cancel).await;

        let (still_active, wake_word_enabled, battery_percent) = {
            let mut inner = self.inner.lock().expect("voice inner mutex poisoned");
            let active_entry = match inner.active_tts.as_ref() {
                Some(active) if active.id == tts_id => inner.active_tts.take(),
                _ => None,
            };

            if active_entry.is_some() && inner.state == VoiceState::Speaking {
                inner.state = VoiceState::Idle;
            }
            (
                active_entry,
                inner.wake_word_enabled,
                inner.battery_percent,
            )
        };

        match result {
            Ok(TtsOutcome::Completed { .. }) => {
                if still_active.is_some() {
                    self.emit_state_changed(VoiceState::Idle, wake_word_enabled, battery_percent);
                }
                Ok(())
            }
            Ok(TtsOutcome::Interrupted { elapsed_ms, .. }) => {
                // If `still_active` is `Some`, cancellation was triggered outside `barge_in()`,
                // so emit `TtsInterrupted` and transition to `Idle` here.
                // When `barge_in()` triggered it, `barge_in()` already consumed `active_tts`,
                // emitted `TtsInterrupted`, and transitioned state to `Listening`.
                if still_active.is_some() {
                    self.emit_event(VoiceEvent::TtsInterrupted {
                        reason: "cancelled".to_string(),
                        elapsed_ms,
                    });
                    self.emit_state_changed(VoiceState::Idle, wake_word_enabled, battery_percent);
                }
                Ok(())
            }
            Err(err) => {
                if still_active.is_some() {
                    self.emit_state_changed(VoiceState::Idle, wake_word_enabled, battery_percent);
                }
                Err(err)
            }
        }
    }

    /// Starts async streaming TTS in `VoiceState::Speaking` and stops cleanly on barge-in.
    pub async fn speak(&self, text: String) -> Result<(), String> {
        let (tts_id, cancel) = self.prepare_speak();
        self.drive_speak(tts_id, cancel, text).await
    }

    /// Immediately cancels active TTS, transitions to `VoiceState::Listening`, and emits
    /// `VoiceEvent::TtsInterrupted` (if TTS was active) plus `VoiceEvent::StateChanged`.
    pub async fn barge_in(&self, reason: impl Into<String>) -> bool {
        let reason = reason.into();
        let (interrupted, wake_word_enabled, battery_percent) = {
            let mut inner = self.inner.lock().expect("voice inner mutex poisoned");
            let active = inner.active_tts.take();
            if let Some(ref entry) = active {
                entry.cancel.cancel();
            }
            inner.state = VoiceState::Listening;
            (
                active.map(|entry| entry.started_at.elapsed().as_millis() as u64),
                inner.wake_word_enabled,
                inner.battery_percent,
            )
        };

        if let Some(elapsed_ms) = interrupted {
            self.emit_event(VoiceEvent::TtsInterrupted { reason, elapsed_ms });
        }
        self.emit_state_changed(VoiceState::Listening, wake_word_enabled, battery_percent);
        interrupted.is_some()
    }

    /// Enforces laptop battery policy: `< 20%` suspends wake-word, `>= 20%` restores it.
    pub async fn set_battery(&self, percent: u8) -> bool {
        let clamped = percent.min(100);
        let (state, wake_word_enabled, battery_percent) = {
            let mut inner = self.inner.lock().expect("voice inner mutex poisoned");
            inner.battery_percent = clamped;
            if clamped < 20 {
                inner.wake_word_enabled = false;
            } else {
                inner.wake_word_enabled = inner.wake_word_requested;
            }
            (inner.state, inner.wake_word_enabled, inner.battery_percent)
        };

        self.emit_state_changed(state, wake_word_enabled, battery_percent);
        wake_word_enabled
    }

    /// Updates user preference for wake-word detection, subject to battery policy.
    pub async fn set_wake_word_requested(&self, requested: bool) -> bool {
        let (state, wake_word_enabled, battery_percent) = {
            let mut inner = self.inner.lock().expect("voice inner mutex poisoned");
            inner.wake_word_requested = requested;
            inner.wake_word_enabled = requested && inner.battery_percent >= 20;
            (inner.state, inner.wake_word_enabled, inner.battery_percent)
        };

        self.emit_state_changed(state, wake_word_enabled, battery_percent);
        wake_word_enabled
    }

    async fn handle_rpc(self: &Arc<Self>, req: JsonRpcRequest) -> JsonRpcResponse {
        match req.method.as_str() {
            "voice.ptt_start" => {
                let state = self.ptt_start().await;
                JsonRpcResponse::ok(req.id, json!({ "state": state }))
            }
            "voice.ptt_stop" => {
                let simulated = req
                    .params
                    .get("simulated_transcript")
                    .and_then(|v| v.as_str())
                    .map(ToOwned::to_owned);
                match self.ptt_stop(simulated).await {
                    Ok(transcript) => {
                        let status = self.status();
                        JsonRpcResponse::ok(
                            req.id,
                            json!({
                                "transcript": transcript,
                                "state": status.state,
                            }),
                        )
                    }
                    Err(err) => JsonRpcResponse::err(req.id, -32000, err, None),
                }
            }
            "voice.speak" => {
                let Some(text) = req.params.get("text").and_then(|v| v.as_str()) else {
                    return JsonRpcResponse::err(
                        req.id,
                        -32602,
                        "Missing required string param `text`",
                        None,
                    );
                };
                let (tts_id, cancel) = self.prepare_speak();
                let daemon = Arc::clone(self);
                let text = text.to_owned();
                tokio::spawn(async move {
                    if let Err(err) = daemon.drive_speak(tts_id, cancel, text).await {
                        warn!(error = %err, "background TTS task failed");
                    }
                });
                JsonRpcResponse::ok(req.id, json!({ "speaking": true }))
            }
            "voice.barge_in" => {
                let reason = req
                    .params
                    .get("reason")
                    .and_then(|v| v.as_str())
                    .unwrap_or("barge_in");
                let interrupted = self.barge_in(reason).await;
                let status = self.status();
                JsonRpcResponse::ok(
                    req.id,
                    json!({
                        "interrupted": interrupted,
                        "state": status.state,
                    }),
                )
            }
            "voice.set_battery" => {
                let Some(percent_raw) = req.params.get("percent").and_then(|v| v.as_u64()) else {
                    return JsonRpcResponse::err(
                        req.id,
                        -32602,
                        "Missing required integer param `percent`",
                        None,
                    );
                };
                let percent = u8::try_from(percent_raw).unwrap_or(100);
                let wake_word_enabled = self.set_battery(percent).await;
                let status = self.status();
                JsonRpcResponse::ok(
                    req.id,
                    json!({
                        "battery_percent": status.battery_percent,
                        "wake_word_enabled": wake_word_enabled,
                        "wake_word_requested": status.wake_word_requested,
                    }),
                )
            }
            "voice.set_wake_word" => {
                let Some(requested) = req.params.get("enabled").and_then(|v| v.as_bool()) else {
                    return JsonRpcResponse::err(
                        req.id,
                        -32602,
                        "Missing required boolean param `enabled`",
                        None,
                    );
                };
                let wake_word_enabled = self.set_wake_word_requested(requested).await;
                let status = self.status();
                JsonRpcResponse::ok(
                    req.id,
                    json!({
                        "wake_word_enabled": wake_word_enabled,
                        "wake_word_requested": status.wake_word_requested,
                        "battery_percent": status.battery_percent,
                    }),
                )
            }
            "voice.get_state" => {
                let status = self.status();
                let val: Value = serde_json::to_value(status).unwrap_or_else(|_| json!({}));
                JsonRpcResponse::ok(req.id, val)
            }
            "voice.get_models" => {
                let model_dir = self.resolved_model_dir();
                let inv = vad::ModelInventory::scan(model_dir.as_path());
                let piper_voice = inv
                    .piper_tr_model
                    .as_ref()
                    .or(inv.piper_en_model.as_ref())
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .map(str::to_string);
                let val = json!({
                    "model_dir": inv.model_dir,
                    "whisper_model": inv.whisper_model,
                    "piper_tr_model": inv.piper_tr_model,
                    "piper_en_model": inv.piper_en_model,
                    "voice_ready": inv.is_voice_ready(),
                    "whisper_ready": inv.whisper_model.is_some(),
                    "piper_ready": inv.piper_tr_model.is_some() || inv.piper_en_model.is_some(),
                    "vad_ready": true,
                    "piper_voice": piper_voice,
                });
                JsonRpcResponse::ok(req.id, val)
            }
            other => JsonRpcResponse::err(
                req.id,
                -32601,
                format!("Method not found: {other}"),
                None,
            ),
        }
    }

    async fn stream_voice_events(&self, req_id: String, stream: &mut UnixStream) {
        let mut rx = self.subscribe_events();
        let resp = JsonRpcResponse::ok(req_id, json!({ "subscribed": true }));
        if write_ndjson(stream, &resp).await.is_err() {
            return;
        }

        loop {
            match rx.recv().await {
                Ok(event) => {
                    let notification = voice_event_to_notification(event);
                    if write_ndjson(stream, &notification).await.is_err() {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    warn!(skipped, "voice.subscribe client lagged behind broadcast events");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    }

    async fn serve_connection(self: Arc<Self>, stream: UnixStream) {
        let mut reader = BufReader::new(stream);

        loop {
            match read_ndjson::<JsonRpcRequest, _>(&mut reader).await {
                Ok(Some(req)) => {
                    if req.jsonrpc != "2.0" {
                        let resp = JsonRpcResponse::err(
                            req.id,
                            -32600,
                            format!("Invalid JSON-RPC version: {}", req.jsonrpc),
                            None,
                        );
                        if write_ndjson(reader.get_mut(), &resp).await.is_err() {
                            break;
                        }
                        continue;
                    }
                    if req.method == "voice.subscribe" {
                        self.stream_voice_events(req.id, reader.get_mut()).await;
                        break;
                    }
                    let resp = self.handle_rpc(req).await;
                    if write_ndjson(reader.get_mut(), &resp).await.is_err() {
                        break;
                    }
                }
                Ok(None) => break,
                Err(err) => {
                    debug!(error = %err, "failed to parse NDJSON request on voiced UDS");
                    let resp = JsonRpcResponse::err("", -32700, format!("Parse error: {err}"), None);
                    let _ = write_ndjson(reader.get_mut(), &resp).await;
                    break;
                }
            }
        }
    }

    /// Serves JSON-RPC 2.0 NDJSON requests over a Unix Domain Socket.
    pub async fn serve_uds(
        self: Arc<Self>,
        socket_path: PathBuf,
    ) -> std::io::Result<tokio::task::JoinHandle<()>> {
        if let Some(parent) = socket_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        if socket_path.exists() {
            let _ = std::fs::remove_file(&socket_path);
        }

        let listener = UnixListener::bind(&socket_path)?;
        info!(path = %socket_path.display(), "voiced UDS server listening");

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
                        warn!(error = %err, "voiced UDS accept error");
                        break;
                    }
                }
            }
        });

        Ok(handle)
    }
}

fn voice_event_to_notification(event: VoiceEvent) -> JsonRpcNotification {
    match event {
        VoiceEvent::StateChanged {
            state,
            wake_word_enabled,
            battery_percent,
        } => JsonRpcNotification::new(
            "voice.state_changed",
            json!({
                "state": state,
                "wake_word_enabled": wake_word_enabled,
                "battery_percent": battery_percent,
            }),
        ),
        VoiceEvent::TranscriptPartial { text } => {
            JsonRpcNotification::new("voice.transcript_partial", json!({ "text": text }))
        }
        VoiceEvent::TranscriptFinal { text } => {
            JsonRpcNotification::new("voice.transcript_final", json!({ "text": text }))
        }
        VoiceEvent::TtsInterrupted { reason, elapsed_ms } => JsonRpcNotification::new(
            "voice.tts_interrupted",
            json!({
                "reason": reason,
                "elapsed_ms": elapsed_ms,
            }),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aios_protocol::uds_rpc_call;
    use tempfile::tempdir;

    #[tokio::test]
    async fn push_to_talk_flow_transitions_and_emits_transcript() {
        let daemon = VoiceDaemon::new(
            Arc::new(MockAudioCapture::default()),
            Arc::new(MockSttEngine::new("tarayıcıyı aç")),
            Arc::new(MockStreamingTtsEngine::default()),
        );
        let mut rx = daemon.subscribe_events();

        let state = daemon.ptt_start().await;
        assert_eq!(state, VoiceState::Listening);
        assert_eq!(daemon.status().state, VoiceState::Listening);

        let transcript = daemon
            .ptt_stop(Some("Sözleşmeyi yan tarafa aç.".to_string()))
            .await
            .expect("ptt_stop should succeed");
        assert_eq!(transcript, "Sözleşmeyi yan tarafa aç.");
        assert_eq!(daemon.status().state, VoiceState::Idle);

        // Expect: StateChanged(Listening), StateChanged(Processing), TranscriptFinal, StateChanged(Idle)
        let ev1 = rx.recv().await.unwrap();
        let ev2 = rx.recv().await.unwrap();
        let ev3 = rx.recv().await.unwrap();
        let ev4 = rx.recv().await.unwrap();

        assert!(matches!(
            ev1,
            VoiceEvent::StateChanged {
                state: VoiceState::Listening,
                ..
            }
        ));
        assert!(matches!(
            ev2,
            VoiceEvent::StateChanged {
                state: VoiceState::Processing,
                ..
            }
        ));
        assert_eq!(
            ev3,
            VoiceEvent::TranscriptFinal {
                text: "Sözleşmeyi yan tarafa aç.".to_string()
            }
        );
        assert!(matches!(
            ev4,
            VoiceEvent::StateChanged {
                state: VoiceState::Idle,
                ..
            }
        ));

        // Also test STT fallback when `simulated_transcript` is `None`.
        assert_eq!(daemon.ptt_start().await, VoiceState::Listening);
        let stt_transcript = daemon.ptt_stop(None).await.expect("stt fallback");
        assert_eq!(stt_transcript, "tarayıcıyı aç");
    }

    #[tokio::test]
    async fn real_time_barge_in_cancels_active_tts_and_emits_interrupted() {
        let daemon = Arc::new(VoiceDaemon::new(
            Arc::new(MockAudioCapture::default()),
            Arc::new(MockSttEngine::default()),
            Arc::new(MockStreamingTtsEngine::new(Duration::from_millis(60))),
        ));
        let mut rx = daemon.subscribe_events();

        let speak_daemon = Arc::clone(&daemon);
        let speak_handle = tokio::spawn(async move {
            speak_daemon
                .speak("Bu çok uzun bir sesli yanıt cümlesidir ve kullanıcı konuşunca hemen kesilmelidir.".to_string())
                .await
        });

        // Wait until daemon enters Speaking state.
        loop {
            match rx.recv().await.unwrap() {
                VoiceEvent::StateChanged {
                    state: VoiceState::Speaking,
                    ..
                } => break,
                _ => continue,
            }
        }

        let start_cancel = Instant::now();
        let interrupted = daemon.barge_in("user_speech_vad").await;
        assert!(interrupted);
        assert_eq!(daemon.status().state, VoiceState::Listening);

        // Speak task must terminate immediately rather than sleeping through all chunks.
        let speak_res = tokio::time::timeout(Duration::from_millis(100), speak_handle)
            .await
            .expect("speak task should stop promptly on barge-in")
            .expect("join should succeed");
        assert!(speak_res.is_ok());
        assert!(start_cancel.elapsed() < Duration::from_millis(100));

        let ev_interrupted = rx.recv().await.unwrap();
        let ev_listening = rx.recv().await.unwrap();

        match ev_interrupted {
            VoiceEvent::TtsInterrupted { reason, .. } => {
                assert_eq!(reason, "user_speech_vad");
            }
            other => panic!("expected TtsInterrupted, got {other:?}"),
        }
        assert!(matches!(
            ev_listening,
            VoiceEvent::StateChanged {
                state: VoiceState::Listening,
                ..
            }
        ));
    }

    #[tokio::test]
    async fn battery_policy_suspends_and_restores_wake_word() {
        let daemon = VoiceDaemon::with_mocks();
        let mut rx = daemon.subscribe_events();

        assert!(daemon.status().wake_word_enabled);

        let enabled_low = daemon.set_battery(19).await;
        assert!(!enabled_low);
        assert!(!daemon.status().wake_word_enabled);
        assert_eq!(daemon.status().battery_percent, 19);

        let ev_low = rx.recv().await.unwrap();
        assert_eq!(
            ev_low,
            VoiceEvent::StateChanged {
                state: VoiceState::Idle,
                wake_word_enabled: false,
                battery_percent: 19,
            }
        );

        let enabled_restored = daemon.set_battery(20).await;
        assert!(enabled_restored);
        assert!(daemon.status().wake_word_enabled);
        assert_eq!(daemon.status().battery_percent, 20);

        let ev_restored = rx.recv().await.unwrap();
        assert_eq!(
            ev_restored,
            VoiceEvent::StateChanged {
                state: VoiceState::Idle,
                wake_word_enabled: true,
                battery_percent: 20,
            }
        );

        // If user explicitly disabled wake-word, charging >= 20% must keep it disabled.
        assert!(!daemon.set_wake_word_requested(false).await);
        assert!(!daemon.set_battery(85).await);
    }

    #[tokio::test]
    async fn uds_rpc_supports_ptt_speak_barge_in_and_battery() {
        let dir = tempdir().unwrap();
        let sock = dir.path().join("voiced.sock");

        let daemon = Arc::new(VoiceDaemon::new(
            Arc::new(MockAudioCapture::default()),
            Arc::new(MockSttEngine::default()),
            Arc::new(MockStreamingTtsEngine::new(Duration::from_millis(80))),
        ));
        let mut rx = daemon.subscribe_events();
        let server = Arc::clone(&daemon).serve_uds(sock.clone()).await.unwrap();

        // PTT start & stop over UDS.
        let resp = uds_rpc_call(&sock, &JsonRpcRequest::new("voice.ptt_start", json!({})))
            .await
            .unwrap();
        assert_eq!(resp.result.unwrap()["state"], "listening");

        let resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new(
                "voice.ptt_stop",
                json!({ "simulated_transcript": "parlaklığı artır" }),
            ),
        )
        .await
        .unwrap();
        let result = resp.result.unwrap();
        assert_eq!(result["transcript"], "parlaklığı artır");
        assert_eq!(result["state"], "idle");

        // Speak returns immediately while TTS runs in background, then barge_in interrupts it.
        let speak_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new(
                "voice.speak",
                json!({ "text": "bir iki üç dört beş altı yedi sekiz dokuz on" }),
            ),
        )
        .await
        .unwrap();
        assert_eq!(speak_resp.result.unwrap()["speaking"], true);

        let barge_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new("voice.barge_in", json!({ "reason": "keypress" })),
        )
        .await
        .unwrap();
        let barge_res = barge_resp.result.unwrap();
        assert_eq!(barge_res["interrupted"], true);
        assert_eq!(barge_res["state"], "listening");

        // Verify TtsInterrupted was broadcast.
        let mut saw_interrupted = false;
        while let Ok(ev) = rx.try_recv() {
            if let VoiceEvent::TtsInterrupted { reason, .. } = ev {
                assert_eq!(reason, "keypress");
                saw_interrupted = true;
            }
        }
        assert!(saw_interrupted);

        // Battery & get_state over UDS.
        let bat_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new("voice.set_battery", json!({ "percent": 15 })),
        )
        .await
        .unwrap();
        assert_eq!(bat_resp.result.unwrap()["wake_word_enabled"], false);

        let state_resp = uds_rpc_call(&sock, &JsonRpcRequest::new("voice.get_state", json!({})))
            .await
            .unwrap();
        let st = state_resp.result.unwrap();
        assert_eq!(st["battery_percent"], 15);
        assert_eq!(st["wake_word_enabled"], false);
        assert_eq!(st["state"], "listening");

        server.abort();
    }

    #[tokio::test]
    async fn ptt_start_while_speaking_triggers_barge_in_first() {
        let daemon = Arc::new(VoiceDaemon::new(
            Arc::new(MockAudioCapture::default()),
            Arc::new(MockSttEngine::default()),
            Arc::new(MockStreamingTtsEngine::new(Duration::from_millis(60))),
        ));
        let mut rx = daemon.subscribe_events();

        let speak_daemon = Arc::clone(&daemon);
        let speak_handle = tokio::spawn(async move {
            speak_daemon
                .speak("bir iki üç dört beş altı yedi sekiz".to_string())
                .await
        });

        loop {
            match rx.recv().await.unwrap() {
                VoiceEvent::StateChanged {
                    state: VoiceState::Speaking,
                    ..
                } => break,
                _ => continue,
            }
        }

        let state = daemon.ptt_start().await;
        assert_eq!(state, VoiceState::Listening);
        assert_eq!(daemon.status().state, VoiceState::Listening);

        let speak_res = tokio::time::timeout(Duration::from_millis(100), speak_handle)
            .await
            .expect("speak task should cancel immediately when ptt_start runs")
            .unwrap();
        assert!(speak_res.is_ok());

        let mut saw_interrupted = false;
        while let Ok(ev) = rx.try_recv() {
            if let VoiceEvent::TtsInterrupted { reason, .. } = ev {
                assert_eq!(reason, "ptt_start");
                saw_interrupted = true;
            }
        }
        assert!(saw_interrupted);
    }

    #[tokio::test]
    async fn uds_voice_subscribe_streams_live_notifications() {
        let dir = tempdir().unwrap();
        let sock = dir.path().join("voiced-subscribe.sock");

        let daemon = Arc::new(VoiceDaemon::new(
            Arc::new(MockAudioCapture::default()),
            Arc::new(MockSttEngine::default()),
            Arc::new(MockStreamingTtsEngine::new(Duration::from_millis(80))),
        ));
        let server = Arc::clone(&daemon).serve_uds(sock.clone()).await.unwrap();

        let mut sub_stream = UnixStream::connect(&sock).await.expect("connect subscribe socket");
        let sub_req = JsonRpcRequest::new("voice.subscribe", json!({}));
        write_ndjson(&mut sub_stream, &sub_req)
            .await
            .expect("send voice.subscribe");

        let mut sub_reader = BufReader::new(sub_stream);
        let sub_resp = read_ndjson::<JsonRpcResponse, _>(&mut sub_reader)
            .await
            .expect("read subscribe response")
            .expect("subscribe response frame");
        assert_eq!(sub_resp.id, sub_req.id);
        assert!(sub_resp.error.is_none());
        assert_eq!(sub_resp.result.unwrap()["subscribed"], true);

        let speak_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new(
                "voice.speak",
                json!({ "text": "bir iki üç dört beş altı yedi sekiz" }),
            ),
        )
        .await
        .unwrap();
        assert_eq!(speak_resp.result.unwrap()["speaking"], true);

        let barge_resp = uds_rpc_call(
            &sock,
            &JsonRpcRequest::new("voice.barge_in", json!({ "reason": "user_barge_in" })),
        )
        .await
        .unwrap();
        assert_eq!(barge_resp.result.unwrap()["interrupted"], true);

        let mut notifications = Vec::new();
        for _ in 0..3 {
            let notif = tokio::time::timeout(
                Duration::from_secs(2),
                read_ndjson::<JsonRpcNotification, _>(&mut sub_reader),
            )
            .await
            .expect("timed out waiting for voice notification")
            .expect("valid notification NDJSON")
            .expect("notification frame present");
            assert_eq!(notif.jsonrpc, "2.0");
            notifications.push(notif);
        }

        assert!(notifications.iter().any(|n| {
            n.method == "voice.state_changed" && n.params["state"] == "speaking"
        }));
        assert!(notifications.iter().any(|n| {
            n.method == "voice.tts_interrupted"
                && n.params["reason"] == "user_barge_in"
                && n.params["elapsed_ms"].is_u64()
        }));
        assert!(notifications.iter().any(|n| {
            n.method == "voice.state_changed" && n.params["state"] == "listening"
        }));

        drop(sub_reader);
        server.abort();
    }

    #[tokio::test]
    async fn uds_rpc_get_models_scans_model_inventory() {
        let dir = tempdir().unwrap();
        let sock = dir.path().join("voiced-models.sock");
        let models_dir = dir.path().join("models");
        std::fs::create_dir_all(&models_dir).unwrap();

        let daemon = Arc::new(VoiceDaemon::with_mocks().with_model_dir(&models_dir));
        let server = Arc::clone(&daemon).serve_uds(sock.clone()).await.unwrap();

        // 1. Empty model dir -> models absent, not ready.
        let empty_resp = uds_rpc_call(&sock, &JsonRpcRequest::new("voice.get_models", json!({})))
            .await
            .unwrap();
        assert!(empty_resp.error.is_none());
        let empty_val = empty_resp.result.unwrap();
        let empty_inv: vad::ModelInventory = serde_json::from_value(empty_val.clone()).unwrap();
        assert_eq!(empty_inv.model_dir, models_dir);
        assert_eq!(empty_inv.whisper_model, None);
        assert_eq!(empty_inv.piper_tr_model, None);
        assert_eq!(empty_val["voice_ready"], false);
        assert_eq!(empty_val["whisper_ready"], false);
        assert_eq!(empty_val["piper_ready"], false);

        // 2. Populate whisper + Turkish & English piper models -> detected & ready.
        let whisper_path = models_dir.join("ggml-small-q5_1.bin");
        let piper_tr_path = models_dir.join("tr_TR-dfki-medium.onnx");
        let piper_en_path = models_dir.join("en_US-lessac-medium.onnx");
        std::fs::write(&whisper_path, b"mock-whisper").unwrap();
        std::fs::write(&piper_tr_path, b"mock-tr").unwrap();
        std::fs::write(&piper_en_path, b"mock-en").unwrap();

        let full_resp = uds_rpc_call(&sock, &JsonRpcRequest::new("voice.get_models", json!({})))
            .await
            .unwrap();
        assert!(full_resp.error.is_none());
        let full_val = full_resp.result.unwrap();
        let full_inv: vad::ModelInventory = serde_json::from_value(full_val.clone()).unwrap();
        assert_eq!(full_inv.whisper_model.as_deref(), Some(whisper_path.as_path()));
        assert_eq!(full_inv.piper_tr_model.as_deref(), Some(piper_tr_path.as_path()));
        assert_eq!(full_inv.piper_en_model.as_deref(), Some(piper_en_path.as_path()));
        assert!(full_inv.is_voice_ready());
        assert_eq!(full_val["voice_ready"], true);
        assert_eq!(full_val["whisper_ready"], true);
        assert_eq!(full_val["piper_ready"], true);

        server.abort();
    }
}
