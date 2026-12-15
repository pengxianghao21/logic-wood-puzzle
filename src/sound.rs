// Sound module: procedural sound-effect synthesis via rodio.
//
// Five cues:
// - Place:    ascending two-note chime (C5 -> E5)
// - Error:    low muted two-note thud
// - Win:      ascending major arpeggio (C5 -> E5 -> G5 -> C6)
// - Match:    bright ascending pair chime (E5 -> G5)
// - Mismatch: soft descending two-note cue (A4 -> F4)
//
// A single lazy persistent background worker thread owns the `OutputStream`
// and dispatches cues over an `mpsc` channel, avoiding thread/stream churn per
// sound and degrading cleanly to a no-op when no audio device is available.

use rodio::source::Source;
use rodio::{OutputStream, Sink};
use std::sync::mpsc;
use std::sync::OnceLock;
use std::time::Duration;

const SAMPLE_RATE: u32 = 44_100;
const MASTER_VOLUME: f32 = 0.3;

/// Procedural mono sine-wave audio source with a linear fade-out envelope.
struct SineWave {
    freq: f32,
    sample_rate: u32,
    sample_idx: u32,
    duration_samples: u32,
    volume: f32,
}

impl SineWave {
    fn new(freq: f32, duration_ms: u32, volume: f32) -> Self {
        let duration_samples = ((u64::from(SAMPLE_RATE) * u64::from(duration_ms)) / 1000) as u32;
        SineWave {
            freq,
            sample_rate: SAMPLE_RATE,
            sample_idx: 0,
            duration_samples,
            volume,
        }
    }
}

impl Iterator for SineWave {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.sample_idx >= self.duration_samples {
            return None;
        }
        let t = self.sample_idx as f32 / self.sample_rate as f32;
        // Linear fade-out avoids end-of-tone clicks.
        let fade = 1.0 - (self.sample_idx as f32 / self.duration_samples as f32);
        let sample = (t * self.freq * 2.0 * std::f32::consts::PI).sin() * self.volume * fade;
        self.sample_idx += 1;
        Some(sample)
    }
}

impl Source for SineWave {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        1
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_millis(
            (u64::from(self.duration_samples) * 1000) / u64::from(self.sample_rate),
        ))
    }
}

/// Synthesized UI/gameplay sound effect cue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundEffect {
    Place,
    Error,
    Win,
    /// Memory match — bright ascending two-note (pair found).
    Match,
    /// Memory mismatch — soft descending two-note (pair not found).
    Mismatch,
}

static AUDIO_TX: OnceLock<mpsc::Sender<SoundEffect>> = OnceLock::new();

fn audio_sender() -> &'static mpsc::Sender<SoundEffect> {
    AUDIO_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<SoundEffect>();
        let _ = std::thread::Builder::new()
            .name("lwp-audio".to_string())
            .spawn(move || audio_worker(rx));
        tx
    })
}

fn audio_worker(rx: mpsc::Receiver<SoundEffect>) {
    let Ok((_stream, handle)) = OutputStream::try_default() else {
        // Headless or audio-less host: drop `rx` so sends become cheap no-ops.
        return;
    };
    while let Ok(effect) = rx.recv() {
        let Ok(sink) = Sink::try_new(&handle) else {
            continue;
        };
        sink.set_volume(MASTER_VOLUME);
        append_effect(&sink, effect);
        sink.detach();
    }
}

fn append_effect(sink: &Sink, effect: SoundEffect) {
    match effect {
        SoundEffect::Place => {
            // Short ascending chime: C5 -> E5.
            sink.append(SineWave::new(523.0, 60, 0.5));
            sink.append(SineWave::new(659.0, 80, 0.4));
        }
        SoundEffect::Error => {
            // Low muted two-note thud.
            sink.append(SineWave::new(200.0, 80, 0.4));
            sink.append(SineWave::new(150.0, 100, 0.3));
        }
        SoundEffect::Win => {
            // Ascending major arpeggio: C5 -> E5 -> G5 -> C6.
            sink.append(SineWave::new(523.0, 120, 0.5));
            sink.append(SineWave::new(659.0, 120, 0.5));
            sink.append(SineWave::new(784.0, 120, 0.5));
            sink.append(SineWave::new(1047.0, 250, 0.4));
        }
        SoundEffect::Match => {
            // Bright ascending two-note: E5 -> G5.
            sink.append(SineWave::new(659.0, 80, 0.5));
            sink.append(SineWave::new(784.0, 100, 0.45));
        }
        SoundEffect::Mismatch => {
            // Soft descending two-note: A4 -> F4.
            sink.append(SineWave::new(440.0, 90, 0.4));
            sink.append(SineWave::new(349.0, 110, 0.35));
        }
    }
}

/// Enqueue a sound effect on the persistent background audio worker (non-blocking).
/// Silently becomes a no-op if no audio output device is available.
pub fn play(effect: SoundEffect) {
    let _ = audio_sender().send(effect);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_wave_sample_count_metadata_and_termination() {
        let mut wave = SineWave::new(440.0, 100, 0.5);
        assert_eq!(wave.channels(), 1);
        assert_eq!(wave.sample_rate(), SAMPLE_RATE);
        assert_eq!(wave.total_duration(), Some(Duration::from_millis(100)));

        let samples: Vec<f32> = (&mut wave).collect();
        assert_eq!(samples.len(), 4410, "100ms at 44,100 Hz must yield 4,410 samples");
        assert_eq!(wave.next(), None, "iterator must stay terminated after duration");

        // Zero-duration wave terminates immediately without division by zero.
        let mut zero = SineWave::new(440.0, 0, 0.5);
        assert_eq!(zero.next(), None);
        assert_eq!(zero.total_duration(), Some(Duration::from_millis(0)));
    }

    #[test]
    fn sine_wave_samples_stay_within_volume_bounds_and_fade_out() {
        let volume = 0.4_f32;
        let samples: Vec<f32> = SineWave::new(440.0, 100, volume).collect();
        assert!(!samples.is_empty());
        assert!(samples[0].abs() < 1e-6, "sine wave starts at 0.0");

        for &s in &samples {
            assert!(s.is_finite(), "sample must be finite");
            assert!(s.abs() <= volume + 1e-6, "sample {s} exceeded volume bound {volume}");
        }

        let first_quarter_peak = samples[..samples.len() / 4]
            .iter()
            .map(|s| s.abs())
            .fold(0.0_f32, f32::max);
        let last_quarter_peak = samples[samples.len() * 3 / 4..]
            .iter()
            .map(|s| s.abs())
            .fold(0.0_f32, f32::max);
        assert!(
            first_quarter_peak > last_quarter_peak * 2.0,
            "linear fade-out must attenuate tail (first={first_quarter_peak}, last={last_quarter_peak})"
        );
    }

    #[test]
    fn sine_wave_frequency_matches_expected_zero_crossings() {
        // 441 Hz over 1000ms = 441 full cycles -> 441 rising zero-crossings.
        let samples: Vec<f32> = SineWave::new(441.0, 1000, 0.5).collect();
        let rising_crossings = samples.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!(
            (440..=442).contains(&rising_crossings),
            "expected ~441 rising crossings for 441 Hz over 1s, got {rising_crossings}"
        );
    }
}
