// Sound module: 音效反馈（基于 rodio，程序合成）
//
// 三种音效：
// - place: 放置成功 — 短促上升音
// - error: 放置失败 — 低沉短促音
// - win:   胜利     — 上升琶音

use rodio::source::Source;
use rodio::{OutputStream, Sink};
use std::time::Duration;

/// 正弦波音源
struct SineWave {
    freq: f32,
    sample_rate: u32,
    sample_idx: u32,
    duration_samples: u32,
    volume: f32,
}

impl SineWave {
    fn new(freq: f32, duration_ms: u32, volume: f32) -> Self {
        let sample_rate = 44100;
        SineWave {
            freq,
            sample_rate,
            sample_idx: 0,
            duration_samples: sample_rate * duration_ms / 1000,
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
        // 线性淡出，避免爆音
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
            (self.duration_samples as u64) * 1000 / self.sample_rate as u64,
        ))
    }
}

/// 音效类型
#[derive(Clone, Copy)]
pub enum SoundEffect {
    Place,
    Error,
    Win,
    /// Memory match — bright ascending two-note (pair found).
    Match,
    /// Memory mismatch — soft descending two-note (pair not found).
    Mismatch,
}

/// 在后台线程播放音效（非阻塞）
pub fn play(effect: SoundEffect) {
    std::thread::spawn(move || {
        let Ok((_stream, handle)) = OutputStream::try_default() else {
            return;
        };
        let Ok(sink) = Sink::try_new(&handle) else { return };
        sink.set_volume(0.3);

        match effect {
            SoundEffect::Place => {
                // 短促上升音：C5 → E5
                sink.append(SineWave::new(523.0, 60, 0.5));
                sink.append(SineWave::new(659.0, 80, 0.4));
            }
            SoundEffect::Error => {
                // 低沉短促双音
                sink.append(SineWave::new(200.0, 80, 0.4));
                sink.append(SineWave::new(150.0, 100, 0.3));
            }
            SoundEffect::Win => {
                // 上升琶音：C5 → E5 → G5 → C6
                sink.append(SineWave::new(523.0, 120, 0.5));
                sink.append(SineWave::new(659.0, 120, 0.5));
                sink.append(SineWave::new(784.0, 120, 0.5));
                sink.append(SineWave::new(1047.0, 250, 0.4));
            }
            SoundEffect::Match => {
                // 明亮上升双音：E5 → G5
                sink.append(SineWave::new(659.0, 80, 0.5));
                sink.append(SineWave::new(784.0, 100, 0.45));
            }
            SoundEffect::Mismatch => {
                // 柔和下降双音：A4 → F4
                sink.append(SineWave::new(440.0, 90, 0.4));
                sink.append(SineWave::new(349.0, 110, 0.35));
            }
        }

        sink.sleep_until_end();
    });
}
