// Sound module: embedded wooden Foley WAV playback via rodio.
//
// Seven tactile handcrafted acoustic cues embedded at compile time:
// - Place:    warm resonant wooden block thud/clack (~110 ms)
// - Rotate:   light crisp wood-on-wood flick/click (~55 ms)
// - Error:    soft dull low hollow wood knock (~140 ms, gentle)
// - Match:    bright warm wooden marimba ascending dyad C5 -> G5 (~215 ms)
// - Mismatch: soft muted descending wooden tap E4 -> C4 (~195 ms)
// - Step:     short soft timber slide/tap for Sokoban movement (~45 ms)
// - Win:      joyful warm marimba arpeggio chord C5-E5-G5-C6 (~280 ms)
//
// A single lazy persistent background worker thread owns the `OutputStream`
// and dispatches cues over an `mpsc` channel, avoiding thread/stream churn per
// sound and degrading cleanly to a no-op when no audio device is available.

use rodio::{Decoder, OutputStream, Sink};
use std::io::Cursor;
use std::sync::mpsc;
use std::sync::OnceLock;

const MASTER_VOLUME: f32 = 0.42;

const WAV_PLACE: &[u8] = include_bytes!("../assets/audio/place.wav");
const WAV_ROTATE: &[u8] = include_bytes!("../assets/audio/rotate.wav");
const WAV_ERROR: &[u8] = include_bytes!("../assets/audio/error.wav");
const WAV_MATCH: &[u8] = include_bytes!("../assets/audio/match.wav");
const WAV_MISMATCH: &[u8] = include_bytes!("../assets/audio/mismatch.wav");
const WAV_STEP: &[u8] = include_bytes!("../assets/audio/step.wav");
const WAV_WIN: &[u8] = include_bytes!("../assets/audio/win.wav");

/// Tactile wooden Foley UI/gameplay sound effect cue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundEffect {
    /// Warm resonant wooden block placement thud/clack.
    Place,
    /// Light crisp wood-on-wood flick/click when rotating or flipping a piece.
    Rotate,
    /// Soft dull low hollow wood knock for invalid placement or blocked move.
    Error,
    /// Joyful warm marimba/xylophone arpeggio chord on level completion.
    Win,
    /// Memory match — bright warm wooden marimba ascending dyad (pair found).
    Match,
    /// Memory mismatch — soft muted descending wooden tap (pair not found).
    Mismatch,
    /// Short soft timber slide/tap for Sokoban movement.
    Step,
}

impl SoundEffect {
    const fn wav_bytes(self) -> &'static [u8] {
        match self {
            SoundEffect::Place => WAV_PLACE,
            SoundEffect::Rotate => WAV_ROTATE,
            SoundEffect::Error => WAV_ERROR,
            SoundEffect::Win => WAV_WIN,
            SoundEffect::Match => WAV_MATCH,
            SoundEffect::Mismatch => WAV_MISMATCH,
            SoundEffect::Step => WAV_STEP,
        }
    }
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
    if let Ok(source) = Decoder::new(Cursor::new(effect.wav_bytes())) {
        sink.append(source);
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
    use rodio::source::Source;
    use std::time::Duration;

    const ALL_EFFECTS: [SoundEffect; 7] = [
        SoundEffect::Place,
        SoundEffect::Rotate,
        SoundEffect::Error,
        SoundEffect::Win,
        SoundEffect::Match,
        SoundEffect::Mismatch,
        SoundEffect::Step,
    ];

    #[test]
    fn all_embedded_wavs_decode_cleanly_with_positive_duration() {
        for effect in ALL_EFFECTS {
            let bytes = effect.wav_bytes();
            assert!(!bytes.is_empty(), "{effect:?} WAV bytes must not be empty");
            assert!(
                bytes.len() < 25_600,
                "{effect:?} WAV exceeded 25 KB budget ({} bytes)",
                bytes.len()
            );

            let decoder =
                Decoder::new(Cursor::new(bytes)).unwrap_or_else(|err| panic!("failed to decode {effect:?} WAV: {err}"));

            assert_eq!(decoder.channels(), 1, "{effect:?} should be mono");
            assert_eq!(decoder.sample_rate(), 44_100, "{effect:?} should be 44.1 kHz");

            let duration = decoder
                .total_duration()
                .unwrap_or_else(|| panic!("{effect:?} WAV missing total_duration"));
            assert!(duration > Duration::ZERO, "{effect:?} WAV must have positive duration");
            assert!(
                duration >= Duration::from_millis(35) && duration <= Duration::from_millis(450),
                "{effect:?} WAV duration {duration:?} outside tactile Foley range (35..=450ms)"
            );

            let samples: Vec<i16> = decoder.collect();
            assert!(!samples.is_empty(), "{effect:?} WAV must produce decoded PCM samples");
            let peak = samples.iter().map(|s| i32::from(*s).abs()).max().unwrap_or(0);
            assert!(
                peak > 10_000,
                "{effect:?} WAV peak {peak} too quiet (expected audible normalized Foley)"
            );
        }
    }

    #[test]
    fn embedded_wav_tails_fade_cleanly_without_end_click() {
        for effect in ALL_EFFECTS {
            let decoder = Decoder::new(Cursor::new(effect.wav_bytes())).expect("embedded WAV must decode");
            let samples: Vec<i16> = decoder.collect();
            let last_sample = samples.last().copied().unwrap_or(i16::MAX);
            assert!(
                i32::from(last_sample).abs() < 256,
                "{effect:?} tail sample {last_sample} is too loud and risks end-of-clip click"
            );
        }
    }
}
