//! Real Linux voice adapters for PipeWire (`pw-record` / `pw-play`), `whisper.cpp`, and `Piper`.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::{AudioCapture, SttEngine, TtsCancelSignal, TtsEngine, TtsOutcome};

const DEFAULT_PW_RECORD_BIN: &str = "pw-record";
const DEFAULT_PW_PLAY_BIN: &str = "pw-play";
const DEFAULT_MIC_NODE: &str = "aios_mic_clean";
const DEFAULT_SINK_NODE: &str = "aios_speaker_ref";
const DEFAULT_WHISPER_BIN: &str = "whisper-cli";
const DEFAULT_PIPER_BIN: &str = "piper";
const CAPTURE_SAMPLE_RATE: u32 = 16_000;

/// Environment-driven configuration for Linux voice hardware/model adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceAdapterConfig {
    pub pw_record_bin: String,
    pub pw_play_bin: String,
    pub mic_node: String,
    pub sink_node: String,
    pub whisper_bin: String,
    pub whisper_model: Option<PathBuf>,
    pub piper_bin: String,
    pub piper_model: Option<PathBuf>,
}

impl Default for VoiceAdapterConfig {
    fn default() -> Self {
        Self {
            pw_record_bin: DEFAULT_PW_RECORD_BIN.to_string(),
            pw_play_bin: DEFAULT_PW_PLAY_BIN.to_string(),
            mic_node: DEFAULT_MIC_NODE.to_string(),
            sink_node: DEFAULT_SINK_NODE.to_string(),
            whisper_bin: DEFAULT_WHISPER_BIN.to_string(),
            whisper_model: None,
            piper_bin: DEFAULT_PIPER_BIN.to_string(),
            piper_model: None,
        }
    }
}

impl VoiceAdapterConfig {
    /// Loads adapter binaries, PipeWire node names, and model paths from `AIOS_*` env vars.
    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    fn from_lookup<F>(lookup: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let non_empty = |key: &str| -> Option<String> {
            lookup(key).and_then(|v| {
                let trimmed = v.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            })
        };

        Self {
            pw_record_bin: non_empty("AIOS_PW_RECORD_BIN")
                .unwrap_or_else(|| DEFAULT_PW_RECORD_BIN.to_string()),
            pw_play_bin: non_empty("AIOS_PW_PLAY_BIN")
                .unwrap_or_else(|| DEFAULT_PW_PLAY_BIN.to_string()),
            mic_node: non_empty("AIOS_MIC_NODE")
                .unwrap_or_else(|| DEFAULT_MIC_NODE.to_string()),
            sink_node: non_empty("AIOS_SINK_NODE")
                .unwrap_or_else(|| DEFAULT_SINK_NODE.to_string()),
            whisper_bin: non_empty("AIOS_WHISPER_BIN")
                .unwrap_or_else(|| DEFAULT_WHISPER_BIN.to_string()),
            whisper_model: non_empty("AIOS_WHISPER_MODEL").map(PathBuf::from),
            piper_bin: non_empty("AIOS_PIPER_BIN")
                .unwrap_or_else(|| DEFAULT_PIPER_BIN.to_string()),
            piper_model: non_empty("AIOS_PIPER_MODEL").map(PathBuf::from),
        }
    }
}

/// Encodes 16-bit mono little-endian PCM samples with a standard 44-byte RIFF/WAVE header.
pub fn build_wav_bytes(pcm: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_len = u32::try_from(pcm.len().saturating_mul(2)).unwrap_or(u32::MAX);
    let riff_size = data_len.saturating_add(36);
    let channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let block_align: u16 = channels * (bits_per_sample / 8);
    let byte_rate: u32 = sample_rate.saturating_mul(u32::from(block_align));

    let mut out = Vec::with_capacity(44 + pcm.len().saturating_mul(2));
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());

    for &sample in pcm {
        out.extend_from_slice(&sample.to_le_bytes());
    }

    out
}

struct ActiveCapture {
    child: Child,
    pcm_task: JoinHandle<Result<Vec<i16>, String>>,
    stderr_task: JoinHandle<String>,
}

/// PipeWire `pw-record` capture adapter targeting the AEC/RNNoise clean virtual mic node.
pub struct PipeWireAudioCapture {
    record_bin: String,
    node: String,
    aec_enabled: AtomicBool,
    rnnoise_enabled: AtomicBool,
    active: Mutex<Option<ActiveCapture>>,
}

impl PipeWireAudioCapture {
    pub fn new(record_bin: impl Into<String>, node: impl Into<String>) -> Self {
        Self {
            record_bin: record_bin.into(),
            node: node.into(),
            aec_enabled: AtomicBool::new(true),
            rnnoise_enabled: AtomicBool::new(true),
            active: Mutex::new(None),
        }
    }

    pub fn from_config(cfg: &VoiceAdapterConfig) -> Self {
        Self::new(cfg.pw_record_bin.clone(), cfg.mic_node.clone())
    }
}

impl Default for PipeWireAudioCapture {
    fn default() -> Self {
        Self::new(DEFAULT_PW_RECORD_BIN, DEFAULT_MIC_NODE)
    }
}

#[async_trait]
impl AudioCapture for PipeWireAudioCapture {
    async fn start_capture(&self) -> Result<(), String> {
        let mut guard = self.active.lock().await;
        if guard.is_some() {
            return Err("PipeWire audio capture is already running".to_string());
        }

        let mut child = Command::new(&self.record_bin)
            .args([
                "--target",
                &self.node,
                "--rate",
                "16000",
                "--channels",
                "1",
                "--format",
                "s16",
                "-",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|err| {
                format!(
                    "failed to spawn '{}' for PipeWire node '{}': {err}",
                    self.record_bin, self.node
                )
            })?;

        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| "pw-record stdout pipe unavailable".to_string())?;
        let mut stderr = child
            .stderr
            .take()
            .ok_or_else(|| "pw-record stderr pipe unavailable".to_string())?;

        let stderr_task = tokio::spawn(async move {
            let mut buf = String::new();
            let _ = tokio::io::AsyncReadExt::read_to_string(&mut stderr, &mut buf).await;
            buf
        });

        let pcm_task = tokio::spawn(async move {
            let mut raw = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                match stdout.read(&mut chunk).await {
                    Ok(0) => break,
                    Ok(n) => raw.extend_from_slice(&chunk[..n]),
                    Err(err) => return Err(format!("failed reading pw-record PCM stream: {err}")),
                }
            }
            let samples = raw
                .chunks_exact(2)
                .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            Ok(samples)
        });

        // Detect immediate startup failure (e.g., PipeWire daemon down or missing audio node).
        tokio::time::sleep(Duration::from_millis(25)).await;
        match child.try_wait() {
            Ok(Some(status)) => {
                let err_text = stderr_task.await.unwrap_or_default();
                let _ = pcm_task.await;
                return Err(format!(
                    "pw-record exited early ({status}) on node '{}': {}",
                    self.node,
                    err_text.trim()
                ));
            }
            Ok(None) => {}
            Err(err) => {
                let _ = child.kill().await;
                return Err(format!("failed checking pw-record child status: {err}"));
            }
        }

        *guard = Some(ActiveCapture {
            child,
            pcm_task,
            stderr_task,
        });
        Ok(())
    }

    async fn stop_capture(&self) -> Result<Vec<i16>, String> {
        let active = {
            let mut guard = self.active.lock().await;
            guard.take()
        }
        .ok_or_else(|| "PipeWire audio capture is not active".to_string())?;

        let ActiveCapture {
            mut child,
            pcm_task,
            stderr_task,
        } = active;

        let _ = child.kill().await;
        let _ = child.wait().await;

        let samples = pcm_task
            .await
            .map_err(|err| format!("pw-record capture task panicked: {err}"))??;
        let stderr_output = stderr_task.await.unwrap_or_default();

        if samples.is_empty() && !stderr_output.trim().is_empty() {
            return Err(format!(
                "pw-record captured no audio on node '{}': {}",
                self.node,
                stderr_output.trim()
            ));
        }

        Ok(samples)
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

/// `whisper.cpp` CLI (`whisper-cli`) speech-to-text adapter.
#[derive(Debug, Clone)]
pub struct WhisperCppSttEngine {
    pub binary_path: String,
    pub model_path: Option<PathBuf>,
    pub language: Option<String>,
}

impl WhisperCppSttEngine {
    pub fn new(binary_path: impl Into<String>, model_path: Option<PathBuf>) -> Self {
        Self {
            binary_path: binary_path.into(),
            model_path,
            language: None,
        }
    }

    pub fn from_config(cfg: &VoiceAdapterConfig) -> Self {
        Self::new(cfg.whisper_bin.clone(), cfg.whisper_model.clone())
    }
}

impl Default for WhisperCppSttEngine {
    fn default() -> Self {
        Self::new(DEFAULT_WHISPER_BIN, None)
    }
}

#[async_trait]
impl SttEngine for WhisperCppSttEngine {
    async fn transcribe(&self, pcm_samples: &[i16]) -> Result<String, String> {
        if pcm_samples.is_empty() {
            return Ok(String::new());
        }

        let model_path = self.model_path.as_ref().ok_or_else(|| {
            "whisper.cpp model path is not configured (set AIOS_WHISPER_MODEL)".to_string()
        })?;
        if !model_path.exists() {
            return Err(format!(
                "whisper.cpp model file not found at '{}'",
                model_path.display()
            ));
        }

        let wav_bytes = build_wav_bytes(pcm_samples, CAPTURE_SAMPLE_RATE);
        let wav_path =
            std::env::temp_dir().join(format!("aios-whisper-{}.wav", uuid::Uuid::new_v4()));
        struct TempWavGuard(PathBuf);
        impl Drop for TempWavGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let _wav_guard = TempWavGuard(wav_path.clone());

        tokio::fs::write(&wav_path, &wav_bytes)
            .await
            .map_err(|err| format!("failed writing temporary WAV file '{}': {err}", wav_path.display()))?;

        let mut cmd = Command::new(&self.binary_path);
        cmd.arg("-m")
            .arg(model_path)
            .arg("-f")
            .arg(&wav_path)
            .arg("-nt")
            .arg("-np");

        if let Some(ref lang) = self.language {
            cmd.arg("-l").arg(lang);
        }

        let output = cmd.output().await.map_err(|err| {
            format!(
                "failed to execute whisper.cpp binary '{}': {err}",
                self.binary_path
            )
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "whisper.cpp failed ({}): {}",
                output.status,
                stderr.trim()
            ));
        }

        let transcript = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(transcript)
    }
}

/// Streaming Piper TTS + PipeWire `pw-play` adapter with instant child-process kill on barge-in.
#[derive(Debug, Clone)]
pub struct PiperTtsEngine {
    pub piper_bin: String,
    pub voice_model: Option<PathBuf>,
    pub player_bin: String,
    pub sink_node: Option<String>,
    pub piper_args: Option<Vec<String>>,
    pub player_args: Option<Vec<String>>,
}

impl PiperTtsEngine {
    pub fn new(
        piper_bin: impl Into<String>,
        voice_model: Option<PathBuf>,
        player_bin: impl Into<String>,
    ) -> Self {
        Self {
            piper_bin: piper_bin.into(),
            voice_model,
            player_bin: player_bin.into(),
            sink_node: Some(DEFAULT_SINK_NODE.to_string()),
            piper_args: None,
            player_args: None,
        }
    }

    pub fn from_config(cfg: &VoiceAdapterConfig) -> Self {
        Self {
            piper_bin: cfg.piper_bin.clone(),
            voice_model: cfg.piper_model.clone(),
            player_bin: cfg.pw_play_bin.clone(),
            sink_node: Some(cfg.sink_node.clone()),
            piper_args: None,
            player_args: None,
        }
    }

    async fn kill_and_reap(piper_child: &mut Child, player_child: &mut Child) {
        let _ = piper_child.kill().await;
        let _ = player_child.kill().await;
        let _ = piper_child.wait().await;
        let _ = player_child.wait().await;
    }
}

impl Default for PiperTtsEngine {
    fn default() -> Self {
        Self::new(DEFAULT_PIPER_BIN, None, DEFAULT_PW_PLAY_BIN)
    }
}

#[async_trait]
impl TtsEngine for PiperTtsEngine {
    async fn synthesize_streaming(
        &self,
        text: &str,
        cancel: Arc<TtsCancelSignal>,
    ) -> Result<TtsOutcome, String> {
        let started_at = Instant::now();
        if cancel.is_cancelled() {
            return Ok(TtsOutcome::Interrupted {
                chunks_emitted: 0,
                elapsed_ms: 0,
            });
        }
        if text.trim().is_empty() {
            return Ok(TtsOutcome::Completed {
                chunks_emitted: 0,
                elapsed_ms: 0,
            });
        }

        let model_ready = self
            .voice_model
            .as_ref()
            .is_some_and(|p| p.exists());

        if self.piper_args.is_none() && !model_ready {
            // Instant built-in Turkish/English TTS fallback via espeak-ng before neural models are fetched
            let mut espeak = Command::new("espeak-ng")
                .args(["-v", "tr", text])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|err| {
                    format!(
                        "Piper modeli henüz indirilmedi ve espeak-ng başlatılamadı: {err}"
                    )
                })?;
            tokio::select! {
                _ = cancel.cancelled() => {
                    let _ = espeak.kill().await;
                    let _ = espeak.wait().await;
                    return Ok(TtsOutcome::Interrupted {
                        chunks_emitted: 1,
                        elapsed_ms: started_at.elapsed().as_millis() as u64,
                    });
                }
                status = espeak.wait() => {
                    let _ = status;
                    return Ok(TtsOutcome::Completed {
                        chunks_emitted: 1,
                        elapsed_ms: started_at.elapsed().as_millis() as u64,
                    });
                }
            }
        }

        let model_path = self.voice_model.as_ref().ok_or_else(|| {
            "Piper voice model is not configured (set AIOS_PIPER_MODEL)".to_string()
        })?;
        if !model_path.exists() {
            return Err(format!(
                "Piper voice model file not found at '{}'",
                model_path.display()
            ));
        }

        let mut piper_cmd = Command::new(&self.piper_bin);
        if let Some(ref custom_args) = self.piper_args {
            piper_cmd.args(custom_args);
        } else {
            piper_cmd
                .arg("--model")
                .arg(model_path)
                .arg("--output-raw");
        }
        let mut piper_child = piper_cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|err| format!("failed to spawn Piper binary '{}': {err}", self.piper_bin))?;

        let mut player_cmd = Command::new(&self.player_bin);
        if let Some(ref custom_args) = self.player_args {
            player_cmd.args(custom_args);
        } else {
            player_cmd.args(["--rate", "22050", "--channels", "1", "--format", "s16"]);
            if let Some(ref sink) = self.sink_node {
                if !sink.trim().is_empty() {
                    player_cmd.args(["--target", sink]);
                }
            }
            player_cmd.arg("-");
        }
        let mut player_child = match player_cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
        {
            Ok(child) => child,
            Err(err) => {
                let _ = piper_child.kill().await;
                let _ = piper_child.wait().await;
                return Err(format!(
                    "failed to spawn audio player '{}': {err}",
                    self.player_bin
                ));
            }
        };

        if let Some(mut piper_stdin) = piper_child.stdin.take() {
            let payload = format!("{text}\n");
            let _ = piper_stdin.write_all(payload.as_bytes()).await;
            let _ = piper_stdin.shutdown().await;
        }

        let mut piper_stdout = piper_child
            .stdout
            .take()
            .ok_or_else(|| "Piper stdout pipe unavailable".to_string())?;
        let mut player_stdin = player_child.stdin.take();

        let piper_stderr = piper_child.stderr.take();
        let player_stderr = player_child.stderr.take();
        let piper_err_task = tokio::spawn(async move {
            let mut s = String::new();
            if let Some(mut err) = piper_stderr {
                let _ = err.read_to_string(&mut s).await;
            }
            s
        });
        let player_err_task = tokio::spawn(async move {
            let mut s = String::new();
            if let Some(mut err) = player_stderr {
                let _ = err.read_to_string(&mut s).await;
            }
            s
        });

        let mut chunks_emitted = 0usize;
        let mut buf = [0u8; 4096];

        loop {
            tokio::select! {
                biased;
                _ = cancel.cancelled() => {
                    Self::kill_and_reap(&mut piper_child, &mut player_child).await;
                    return Ok(TtsOutcome::Interrupted {
                        chunks_emitted,
                        elapsed_ms: started_at.elapsed().as_millis() as u64,
                    });
                }
                read_res = piper_stdout.read(&mut buf) => {
                    match read_res {
                        Ok(0) => break,
                        Ok(n) => {
                            if let Some(ref mut sink_in) = player_stdin {
                                tokio::select! {
                                    biased;
                                    _ = cancel.cancelled() => {
                                        Self::kill_and_reap(&mut piper_child, &mut player_child).await;
                                        return Ok(TtsOutcome::Interrupted {
                                            chunks_emitted,
                                            elapsed_ms: started_at.elapsed().as_millis() as u64,
                                        });
                                    }
                                    write_res = sink_in.write_all(&buf[..n]) => {
                                        if let Err(err) = write_res {
                                            Self::kill_and_reap(&mut piper_child, &mut player_child).await;
                                            return Err(format!("failed streaming TTS audio to '{}': {err}", self.player_bin));
                                        }
                                    }
                                }
                            }
                            chunks_emitted += 1;
                        }
                        Err(err) => {
                            Self::kill_and_reap(&mut piper_child, &mut player_child).await;
                            return Err(format!("failed reading Piper stdout: {err}"));
                        }
                    }
                }
            }
        }

        // Close player stdin so playback drains cleanly.
        drop(player_stdin.take());

        let (piper_status, player_status) = tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                Self::kill_and_reap(&mut piper_child, &mut player_child).await;
                return Ok(TtsOutcome::Interrupted {
                    chunks_emitted,
                    elapsed_ms: started_at.elapsed().as_millis() as u64,
                });
            }
            statuses = async {
                let p = piper_child.wait().await;
                let a = player_child.wait().await;
                (p, a)
            } => statuses
        };

        let piper_status = piper_status
            .map_err(|err| format!("failed waiting on Piper child process: {err}"))?;
        let player_status = player_status
            .map_err(|err| format!("failed waiting on audio player process: {err}"))?;

        if !piper_status.success() {
            let err_text = piper_err_task.await.unwrap_or_default();
            return Err(format!(
                "Piper exited with {piper_status}: {}",
                err_text.trim()
            ));
        }
        if !player_status.success() {
            let err_text = player_err_task.await.unwrap_or_default();
            return Err(format!(
                "audio player '{}' exited with {player_status}: {}",
                self.player_bin,
                err_text.trim()
            ));
        }

        Ok(TtsOutcome::Completed {
            chunks_emitted,
            elapsed_ms: started_at.elapsed().as_millis() as u64,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use tempfile::NamedTempFile;

    #[test]
    fn wav_header_encoding_is_valid_16khz_mono_pcm() {
        let samples = vec![0i16, 16384, -16384, 32767];
        let wav = build_wav_bytes(&samples, 16_000);

        // 44-byte RIFF header + 4 samples * 2 bytes = 52 bytes.
        assert_eq!(wav.len(), 52);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), 44);
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(u32::from_le_bytes(wav[16..20].try_into().unwrap()), 16);
        assert_eq!(u16::from_le_bytes(wav[20..22].try_into().unwrap()), 1); // PCM
        assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 1); // Mono
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
        assert_eq!(u32::from_le_bytes(wav[28..32].try_into().unwrap()), 32_000); // ByteRate
        assert_eq!(u16::from_le_bytes(wav[32..34].try_into().unwrap()), 2); // BlockAlign
        assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 16); // BitsPerSample
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 8);
        assert_eq!(i16::from_le_bytes(wav[44..46].try_into().unwrap()), 0);
        assert_eq!(i16::from_le_bytes(wav[46..48].try_into().unwrap()), 16384);
        assert_eq!(i16::from_le_bytes(wav[48..50].try_into().unwrap()), -16384);
        assert_eq!(i16::from_le_bytes(wav[50..52].try_into().unwrap()), 32767);
    }

    #[tokio::test]
    async fn piper_barge_in_cancellation_kills_running_process_immediately() {
        let model_file = NamedTempFile::new().unwrap();
        let mut tts = PiperTtsEngine::new("sleep", Some(model_file.path().to_path_buf()), "sleep");
        tts.piper_args = Some(vec!["5".to_string()]);
        tts.player_args = Some(vec!["5".to_string()]);

        let cancel = Arc::new(TtsCancelSignal::new());
        let cancel_clone = Arc::clone(&cancel);

        let handle = tokio::spawn(async move {
            tts.synthesize_streaming("Bu sesli çıktı kullanıcı konuşunca kesilmelidir.", cancel_clone)
                .await
        });

        // Give child processes a brief moment to spawn.
        tokio::time::sleep(Duration::from_millis(30)).await;

        let cancel_started = Instant::now();
        cancel.cancel();

        let outcome = tokio::time::timeout(Duration::from_millis(250), handle)
            .await
            .expect("PiperTtsEngine must kill child process within 250ms on barge-in")
            .expect("task join must succeed")
            .expect("cancellation must return Ok(TtsOutcome::Interrupted)");

        assert!(
            cancel_started.elapsed() < Duration::from_millis(250),
            "expected < 250ms kill latency, took {:?}",
            cancel_started.elapsed()
        );
        assert!(matches!(outcome, TtsOutcome::Interrupted { .. }));
    }

    #[test]
    fn adapter_config_parses_defaults_cleanly() {
        let empty = VoiceAdapterConfig::from_lookup(|_| None);
        assert_eq!(empty.pw_record_bin, "pw-record");
        assert_eq!(empty.pw_play_bin, "pw-play");
        assert_eq!(empty.mic_node, "aios_mic_clean");
        assert_eq!(empty.sink_node, "aios_speaker_ref");
        assert_eq!(empty.whisper_bin, "whisper-cli");
        assert_eq!(empty.whisper_model, None);
        assert_eq!(empty.piper_bin, "piper");
        assert_eq!(empty.piper_model, None);
        assert_eq!(empty, VoiceAdapterConfig::default());

        let mut env_map = HashMap::new();
        env_map.insert("AIOS_WHISPER_BIN", "/opt/bin/whisper-cli");
        env_map.insert("AIOS_WHISPER_MODEL", "/models/ggml-base.bin");
        env_map.insert("AIOS_PIPER_BIN", "/opt/bin/piper");
        env_map.insert("AIOS_PIPER_MODEL", "/models/tr_TR-dfki-medium.onnx");
        env_map.insert("AIOS_MIC_NODE", "custom_mic");

        let parsed = VoiceAdapterConfig::from_lookup(|k| env_map.get(k).map(|v| (*v).to_string()));
        assert_eq!(parsed.whisper_bin, "/opt/bin/whisper-cli");
        assert_eq!(
            parsed.whisper_model,
            Some(PathBuf::from("/models/ggml-base.bin"))
        );
        assert_eq!(parsed.piper_bin, "/opt/bin/piper");
        assert_eq!(
            parsed.piper_model,
            Some(PathBuf::from("/models/tr_TR-dfki-medium.onnx"))
        );
        assert_eq!(parsed.mic_node, "custom_mic");
        assert_eq!(parsed.pw_play_bin, "pw-play");

        // Ensure from_env() is callable and returns valid non-empty binary names.
        let from_proc = VoiceAdapterConfig::from_env();
        assert!(!from_proc.pw_record_bin.is_empty());
        assert!(!from_proc.whisper_bin.is_empty());
        assert!(!from_proc.piper_bin.is_empty());
    }
}
