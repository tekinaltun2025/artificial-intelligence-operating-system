//! Adaptive-VAD speech endpointing pipeline wired to `SttEngine` and `VoiceEvent` broadcast.

use std::sync::{Arc, Mutex};

use aios_protocol::VoiceEvent;
use tokio::sync::broadcast;

use crate::vad::{AdaptiveEnergyVad, VadEngine};
use crate::SttEngine;

#[derive(Debug)]
struct PipelineState {
    vad: AdaptiveEnergyVad,
    in_speech: bool,
    speech_buffer: Vec<i16>,
}

/// Real-time speech endpointing pipeline combining [`AdaptiveEnergyVad`],
/// [`SttEngine`], and a [`VoiceEvent`] broadcast channel.
pub struct VoicePipeline {
    state: Mutex<PipelineState>,
    stt: Arc<dyn SttEngine>,
    events_tx: broadcast::Sender<VoiceEvent>,
}

impl VoicePipeline {
    /// Creates a new [`VoicePipeline`] from a configured VAD, STT backend, and event sender.
    pub fn new(
        vad: AdaptiveEnergyVad,
        stt: Arc<dyn SttEngine>,
        events_tx: broadcast::Sender<VoiceEvent>,
    ) -> Self {
        Self {
            state: Mutex::new(PipelineState {
                vad,
                in_speech: false,
                speech_buffer: Vec::new(),
            }),
            stt,
            events_tx,
        }
    }

    /// Subscribes to [`VoiceEvent`] notifications emitted by this pipeline.
    pub fn subscribe_events(&self) -> broadcast::Receiver<VoiceEvent> {
        self.events_tx.subscribe()
    }

    /// Resets VAD adaptive state and clears any buffered speech samples.
    pub fn reset(&self) {
        let mut guard = self.state.lock().expect("pipeline mutex poisoned");
        guard.vad.reset();
        guard.in_speech = false;
        guard.speech_buffer.clear();
    }

    /// Feeds 16kHz PCM frames through [`AdaptiveEnergyVad`], collects speech segment frames
    /// until speech ends after hangover, transcribes via [`SttEngine`], emits
    /// [`VoiceEvent::TranscriptFinal`], and returns the transcript if an utterance completed.
    pub async fn process_pcm_stream(
        &self,
        frames: Vec<Vec<i16>>,
    ) -> Result<Option<String>, String> {
        let mut endpointed_segment: Option<Vec<i16>> = None;

        {
            let mut guard = self.state.lock().expect("pipeline mutex poisoned");
            for frame in frames {
                if frame.is_empty() {
                    continue;
                }
                if guard.vad.is_speech(&frame) {
                    guard.in_speech = true;
                    guard.speech_buffer.extend_from_slice(&frame);
                } else if guard.in_speech {
                    guard.in_speech = false;
                    let segment = std::mem::take(&mut guard.speech_buffer);
                    if !segment.is_empty() {
                        endpointed_segment = Some(segment);
                        break;
                    }
                }
            }
        }

        let Some(segment) = endpointed_segment else {
            return Ok(None);
        };

        let transcript = self.stt.transcribe(&segment).await?;
        let trimmed = transcript.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }

        let final_text = trimmed.to_string();
        let _ = self.events_tx.send(VoiceEvent::TranscriptFinal {
            text: final_text.clone(),
        });

        Ok(Some(final_text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::f64::consts::PI;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct SpySttEngine {
        transcript: String,
        calls: AtomicUsize,
        last_sample_count: AtomicUsize,
    }

    impl SpySttEngine {
        fn new(transcript: impl Into<String>) -> Self {
            Self {
                transcript: transcript.into(),
                calls: AtomicUsize::new(0),
                last_sample_count: AtomicUsize::new(0),
            }
        }
    }

    #[async_trait]
    impl SttEngine for SpySttEngine {
        async fn transcribe(&self, pcm_samples: &[i16]) -> Result<String, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.last_sample_count
                .store(pcm_samples.len(), Ordering::SeqCst);
            Ok(self.transcript.clone())
        }
    }

    fn sine_frame_440hz(sample_count: usize, amplitude: f64, sample_offset: usize) -> Vec<i16> {
        let sample_rate = 16_000.0;
        let freq = 440.0;
        (0..sample_count)
            .map(|i| {
                let t = (sample_offset + i) as f64 / sample_rate;
                (amplitude * (2.0 * PI * freq * t).sin()).round() as i16
            })
            .collect()
    }

    #[tokio::test]
    async fn voice_pipeline_endpoints_speech_with_vad_and_transcribes() {
        let vad = AdaptiveEnergyVad::default();
        let hangover = vad.hangover_frames();
        let stt = Arc::new(SpySttEngine::new("sesi yüzde otuz yap"));
        let (tx, mut rx) = broadcast::channel(16);

        let pipeline = VoicePipeline::new(vad, stt.clone(), tx);

        let frame_len = 320; // 20ms @ 16kHz
        let silence = vec![0i16; frame_len];

        // 1. Silence-only stream must not trigger STT or emit TranscriptFinal.
        let silence_only = vec![silence.clone(); 10];
        let none_res = pipeline.process_pcm_stream(silence_only).await.unwrap();
        assert_eq!(none_res, None);
        assert_eq!(stt.calls.load(Ordering::SeqCst), 0);
        assert!(rx.try_recv().is_err());

        // 2. Leading silence -> 440Hz speech -> hangover + 1 silence frames -> endpoints & transcribes.
        let mut frames = Vec::new();
        for _ in 0..8 {
            frames.push(silence.clone());
        }
        let speech_frames = 10;
        for idx in 0..speech_frames {
            frames.push(sine_frame_440hz(frame_len, 8_000.0, idx * frame_len));
        }
        for _ in 0..=hangover {
            frames.push(silence.clone());
        }

        let transcript = pipeline
            .process_pcm_stream(frames)
            .await
            .unwrap()
            .expect("expected transcript after hangover");
        assert_eq!(transcript, "sesi yüzde otuz yap");
        assert_eq!(stt.calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            stt.last_sample_count.load(Ordering::SeqCst),
            (speech_frames + hangover) * frame_len
        );

        let ev = rx.recv().await.expect("expected TranscriptFinal event");
        assert_eq!(
            ev,
            VoiceEvent::TranscriptFinal {
                text: "sesi yüzde otuz yap".to_string()
            }
        );
    }
}
