//! Adaptive Voice Activity Detection (VAD) and local voice model inventory scanning.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Voice Activity Detection engine operating on 16kHz mono 16-bit PCM frames
/// (typically 20-30ms = 320-480 samples per frame).
pub trait VadEngine: Send + Sync {
    /// Returns `true` if `frame_pcm` contains active speech or is within trailing hangover.
    fn is_speech(&mut self, frame_pcm: &[i16]) -> bool;

    /// Resets adaptive noise floor and hangover state.
    fn reset(&mut self);
}

/// Adaptive energy + zero-crossing rate (ZCR) VAD with EMA noise floor tracking
/// and configurable hangover for clean utterance endpointing.
#[derive(Debug, Clone)]
pub struct AdaptiveEnergyVad {
    initial_noise_floor: f64,
    noise_floor: f64,
    min_rms: f64,
    energy_ratio: f64,
    ema_alpha: f64,
    min_zcr: f64,
    max_zcr: f64,
    hangover_frames: usize,
    hangover_remaining: usize,
    in_speech: bool,
}

impl Default for AdaptiveEnergyVad {
    fn default() -> Self {
        Self::new(50.0, 300.0, 3.0, 0.05, 0.005, 0.45, 20)
    }
}

impl AdaptiveEnergyVad {
    /// Creates an [`AdaptiveEnergyVad`] with explicit tuning parameters.
    pub fn new(
        initial_noise_floor: f64,
        min_rms: f64,
        energy_ratio: f64,
        ema_alpha: f64,
        min_zcr: f64,
        max_zcr: f64,
        hangover_frames: usize,
    ) -> Self {
        let clamped_floor = initial_noise_floor.max(0.0);
        Self {
            initial_noise_floor: clamped_floor,
            noise_floor: clamped_floor,
            min_rms: min_rms.max(1.0),
            energy_ratio: energy_ratio.max(1.0),
            ema_alpha: ema_alpha.clamp(0.0, 1.0),
            min_zcr: min_zcr.clamp(0.0, 1.0),
            max_zcr: max_zcr.clamp(0.0, 1.0),
            hangover_frames,
            hangover_remaining: 0,
            in_speech: false,
        }
    }

    /// Overrides the hangover duration (number of trailing silent frames held as speech).
    pub fn with_hangover_frames(mut self, hangover_frames: usize) -> Self {
        self.hangover_frames = hangover_frames;
        self
    }

    pub fn noise_floor(&self) -> f64 {
        self.noise_floor
    }

    pub fn hangover_frames(&self) -> usize {
        self.hangover_frames
    }

    pub fn current_threshold(&self) -> f64 {
        self.min_rms.max(self.noise_floor * self.energy_ratio)
    }

    pub fn in_speech(&self) -> bool {
        self.in_speech
    }

    /// Computes frame root-mean-square (RMS) energy on 16-bit PCM samples.
    pub fn compute_rms(frame_pcm: &[i16]) -> f64 {
        if frame_pcm.is_empty() {
            return 0.0;
        }
        let sum_sq: f64 = frame_pcm
            .iter()
            .map(|&s| {
                let f = f64::from(s);
                f * f
            })
            .sum();
        (sum_sq / frame_pcm.len() as f64).sqrt()
    }

    /// Computes zero-crossing rate (fraction of adjacent sample pairs crossing zero).
    pub fn compute_zcr(frame_pcm: &[i16]) -> f64 {
        if frame_pcm.len() < 2 {
            return 0.0;
        }
        let crossings = frame_pcm
            .windows(2)
            .filter(|w| (w[0] >= 0 && w[1] < 0) || (w[0] < 0 && w[1] >= 0))
            .count();
        crossings as f64 / (frame_pcm.len() - 1) as f64
    }
}

impl VadEngine for AdaptiveEnergyVad {
    fn is_speech(&mut self, frame_pcm: &[i16]) -> bool {
        if frame_pcm.is_empty() {
            return false;
        }

        let rms = Self::compute_rms(frame_pcm);
        let zcr = Self::compute_zcr(frame_pcm);
        let threshold = self.current_threshold();

        let energy_active = rms > threshold;
        let zcr_active = zcr >= self.min_zcr && zcr <= self.max_zcr;
        let frame_is_speech = energy_active && zcr_active;

        if frame_is_speech {
            self.hangover_remaining = self.hangover_frames;
            self.in_speech = true;
            return true;
        }

        if !energy_active {
            self.noise_floor =
                (1.0 - self.ema_alpha) * self.noise_floor + self.ema_alpha * rms;
        }

        if self.hangover_remaining > 0 {
            self.hangover_remaining -= 1;
            self.in_speech = true;
            true
        } else {
            self.in_speech = false;
            false
        }
    }

    fn reset(&mut self) {
        self.noise_floor = self.initial_noise_floor;
        self.hangover_remaining = 0;
        self.in_speech = false;
    }
}

/// Inventory of local offline STT (`whisper.cpp`) and TTS (`Piper`) models discovered
/// under a model directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInventory {
    pub model_dir: PathBuf,
    pub whisper_model: Option<PathBuf>,
    pub piper_tr_model: Option<PathBuf>,
    pub piper_en_model: Option<PathBuf>,
}

impl ModelInventory {
    /// Scans `model_dir` (and optional `whisper/` / `piper/` subdirectories) for local
    /// `whisper.cpp` and `Piper` ONNX models.
    pub fn scan(model_dir: &Path) -> Self {
        let mut inventory = Self {
            model_dir: model_dir.to_path_buf(),
            whisper_model: None,
            piper_tr_model: None,
            piper_en_model: None,
        };

        if !model_dir.is_dir() {
            return inventory;
        }

        let candidate_dirs = [
            model_dir.to_path_buf(),
            model_dir.join("whisper"),
            model_dir.join("piper"),
        ];

        let mut files = Vec::new();
        for dir in candidate_dirs {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        files.push(path);
                    }
                }
            }
        }
        files.sort();

        for path in files {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();

            if inventory.whisper_model.is_none()
                && (lower.ends_with(".bin") || lower.ends_with(".gguf"))
                && (lower.starts_with("ggml-") || lower.contains("whisper"))
            {
                inventory.whisper_model = Some(path);
                continue;
            }

            if lower.ends_with(".onnx") {
                if inventory.piper_tr_model.is_none()
                    && (lower.starts_with("tr_") || lower.starts_with("tr-"))
                {
                    inventory.piper_tr_model = Some(path);
                } else if inventory.piper_en_model.is_none()
                    && (lower.starts_with("en_") || lower.starts_with("en-"))
                {
                    inventory.piper_en_model = Some(path);
                }
            }
        }

        inventory
    }

    /// Returns `true` when at least one STT model and at least one Piper TTS model are present.
    pub fn is_voice_ready(&self) -> bool {
        self.whisper_model.is_some()
            && (self.piper_tr_model.is_some() || self.piper_en_model.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;
    use tempfile::tempdir;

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

    #[test]
    fn adaptive_vad_distinguishes_silence_from_speech_and_applies_hangover() {
        let mut vad = AdaptiveEnergyVad::default();
        let frame_len = 320; // 20ms at 16kHz
        let silence = vec![0i16; frame_len];

        // 1. Leading silence frames must classify as non-speech.
        for _ in 0..10 {
            assert!(
                !vad.is_speech(&silence),
                "zero-amplitude silence must not trigger speech"
            );
        }

        // 2. 440Hz sine-wave speech burst must trigger speech immediately.
        for idx in 0..8 {
            let speech = sine_frame_440hz(frame_len, 8_000.0, idx * frame_len);
            assert!(
                vad.is_speech(&speech),
                "440Hz speech burst frame {idx} must be detected as speech"
            );
        }

        // 3. Trailing silence must be held as speech for exactly `hangover_frames` frames.
        let hangover = vad.hangover_frames();
        for idx in 0..hangover {
            assert!(
                vad.is_speech(&silence),
                "trailing silence frame {idx} within hangover ({hangover}) must hold speech state"
            );
        }

        // 4. Immediately after hangover expires, VAD must endpoint back to silence.
        assert!(
            !vad.is_speech(&silence),
            "VAD must return false once hangover expires"
        );
        assert!(!vad.in_speech());

        vad.reset();
        assert!(!vad.is_speech(&silence));
    }

    #[test]
    fn model_inventory_detects_present_and_missing_models() {
        let dir = tempdir().unwrap();

        // Empty directory -> no models, not voice ready.
        let empty = ModelInventory::scan(dir.path());
        assert_eq!(empty.model_dir, dir.path());
        assert_eq!(empty.whisper_model, None);
        assert_eq!(empty.piper_tr_model, None);
        assert_eq!(empty.piper_en_model, None);
        assert!(!empty.is_voice_ready());

        // Whisper only -> still not voice ready without Piper TTS.
        let whisper_path = dir.path().join("ggml-base.bin");
        std::fs::write(&whisper_path, b"mock-whisper").unwrap();
        let whisper_only = ModelInventory::scan(dir.path());
        assert_eq!(whisper_only.whisper_model.as_deref(), Some(whisper_path.as_path()));
        assert!(!whisper_only.is_voice_ready());

        // Add Turkish Piper ONNX (+ ignore sidecar .onnx.json) -> voice ready.
        let piper_tr_path = dir.path().join("tr_TR-dfki-medium.onnx");
        std::fs::write(&piper_tr_path, b"mock-piper-tr").unwrap();
        std::fs::write(dir.path().join("tr_TR-dfki-medium.onnx.json"), b"{}").unwrap();

        let with_tr = ModelInventory::scan(dir.path());
        assert_eq!(with_tr.whisper_model.as_deref(), Some(whisper_path.as_path()));
        assert_eq!(with_tr.piper_tr_model.as_deref(), Some(piper_tr_path.as_path()));
        assert_eq!(with_tr.piper_en_model, None);
        assert!(with_tr.is_voice_ready());

        // Add English Piper ONNX in `piper/` subdirectory -> all three detected.
        let piper_subdir = dir.path().join("piper");
        std::fs::create_dir_all(&piper_subdir).unwrap();
        let piper_en_path = piper_subdir.join("en_US-lessac-medium.onnx");
        std::fs::write(&piper_en_path, b"mock-piper-en").unwrap();

        let full = ModelInventory::scan(dir.path());
        assert_eq!(full.whisper_model.as_deref(), Some(whisper_path.as_path()));
        assert_eq!(full.piper_tr_model.as_deref(), Some(piper_tr_path.as_path()));
        assert_eq!(full.piper_en_model.as_deref(), Some(piper_en_path.as_path()));
        assert!(full.is_voice_ready());
    }
}
