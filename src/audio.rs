//! Sound, synthesized at start-up: no audio files, nothing copied. Milestone 3
//! may replace these with recorded sounds; the names stay the same.
//!
//! Everything here is plain sample math so it is testable; the front end
//! hands the WAV bytes to the audio device.

use std::f32::consts::TAU;

pub const SAMPLE_RATE: u32 = 22_050;

/// The sounds the game plays. `Merge(level)` rises in pitch with the level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cue {
    Drop,
    /// A landing thud; 0 = small ornament, 2 = big (lower and longer).
    Land(u8),
    Merge(u8),
    /// The revive: a rising sweep with a sparkle.
    Revive,
    GoldenStar,
    TopMerge,
    GameOver,
    Click,
}

/// Merge pitch: a major pentatonic scale climbing from C5, one step per
/// level, so bigger ornaments sound higher and the run "climbs" musically.
pub fn merge_freq(level: u8) -> f32 {
    const STEPS: [i32; 5] = [0, 2, 4, 7, 9];
    let l = level as i32;
    let semis = 12 * (l / 5) + STEPS[(l % 5) as usize];
    523.25 * 2f32.powf(semis as f32 / 12.0)
}

/// A bell: a few inharmonic partials with exponential decay. Each partial is
/// a rotating phasor whose length shrinks a little every sample, so the inner
/// loop has no `sin` or `exp` calls (start-up time matters on phones).
fn bell(out: &mut [f32], start: usize, freq: f32, amp: f32, decay: f32) {
    const PARTIALS: [(f32, f32, f32); 4] = [(1.0, 1.0, 1.0), (2.0, 0.45, 1.6), (2.76, 0.25, 2.3), (5.4, 0.12, 3.5)];
    let sr = SAMPLE_RATE as f32;
    // Stop once the slowest partial has fallen below -60 dB.
    let end = (start + (6.9 / decay * sr) as usize).min(out.len());
    if start >= end {
        return;
    }
    let attack_len = (0.004 * sr) as usize;
    for (mult, a, d) in PARTIALS {
        let w = TAU * freq * mult / sr;
        if w >= std::f32::consts::PI {
            continue; // above Nyquist
        }
        let (rs, rc) = w.sin_cos();
        let shrink = (-decay * d / sr).exp();
        let (mut re, mut im) = (amp * a, 0.0f32);
        for (k, s) in out[start..end].iter_mut().enumerate() {
            let attack = if k < attack_len { k as f32 / attack_len as f32 } else { 1.0 };
            *s += attack * im;
            let nre = (re * rc - im * rs) * shrink;
            im = (re * rs + im * rc) * shrink;
            re = nre;
        }
    }
}

fn buffer(seconds: f32) -> Vec<f32> {
    vec![0.0; (seconds * SAMPLE_RATE as f32) as usize]
}

/// Raw samples for a cue, roughly in -1..1.
pub fn synth(cue: Cue) -> Vec<f32> {
    let sr = SAMPLE_RATE as f32;
    match cue {
        Cue::Drop => {
            // soft wooden pluck, falling slightly in pitch
            let mut b = buffer(0.12);
            for (i, s) in b.iter_mut().enumerate() {
                let t = i as f32 / sr;
                let f = 420.0 - 900.0 * t;
                *s = 0.5 * (TAU * f * t).sin() * (-38.0 * t).exp();
            }
            b
        }
        Cue::Land(weight) => {
            // muffled thud: low sine with a short noise burst; heavier
            // ornaments land lower and ring a little longer
            let w = weight.min(2) as f32;
            let freq = 150.0 * 0.72f32.powf(w);
            let decay = 45.0 / (1.0 + 0.35 * w);
            let mut b = buffer(0.10 + 0.04 * w);
            let mut rng = fastrand::Rng::with_seed(17);
            for (i, s) in b.iter_mut().enumerate() {
                let t = i as f32 / sr;
                let noise = (rng.f32() * 2.0 - 1.0) * (-90.0 * t).exp();
                *s = 0.45 * (TAU * freq * t).sin() * (-decay * t).exp() + 0.12 * noise;
            }
            b
        }
        Cue::Revive => {
            // a quick upward sweep, then two bright bell notes
            let mut b = buffer(0.9);
            let n = (0.35 * sr) as usize;
            let mut phase = 0.0f32;
            for (i, s) in b.iter_mut().take(n).enumerate() {
                let t = i as f32 / sr;
                let f = 300.0 + 1500.0 * (t / 0.35).powi(2);
                phase += TAU * f / sr;
                *s = 0.25 * phase.sin() * (t / 0.35 * std::f32::consts::PI).sin();
            }
            bell(&mut b, (0.3 * sr) as usize, merge_freq(6), 0.35, 5.0);
            bell(&mut b, (0.42 * sr) as usize, merge_freq(8), 0.35, 5.0);
            b
        }
        Cue::Merge(level) => {
            let mut b = buffer(0.55);
            let f = merge_freq(level);
            bell(&mut b, 0, f, 0.35, 6.0);
            // a quick grace note a fifth below gives it a "pop"
            bell(&mut b, 0, f * 0.667, 0.12, 14.0);
            b
        }
        Cue::GoldenStar => {
            // rising arpeggio, then a held chord with shimmer
            let mut b = buffer(1.6);
            let notes = [523.25, 659.25, 783.99, 1046.5, 1318.5];
            for (k, f) in notes.iter().enumerate() {
                bell(&mut b, (k as f32 * 0.07 * sr) as usize, *f, 0.22, 3.0);
            }
            for (i, s) in b.iter_mut().enumerate() {
                let t = i as f32 / sr;
                *s += 0.04 * (TAU * 2093.0 * t).sin() * (TAU * 7.0 * t).sin().abs() * (-1.5 * t).exp();
            }
            b
        }
        Cue::TopMerge => {
            let mut b = buffer(1.8);
            for (k, f) in [261.63, 392.0, 523.25, 659.25, 783.99, 1046.5].iter().enumerate() {
                bell(&mut b, (k as f32 * 0.045 * sr) as usize, *f, 0.2, 2.2);
            }
            b
        }
        Cue::GameOver => {
            let mut b = buffer(1.3);
            for (k, f) in [659.25, 523.25, 440.0, 349.23].iter().enumerate() {
                bell(&mut b, (k as f32 * 0.18 * sr) as usize, *f, 0.25, 4.0);
            }
            b
        }
        Cue::Click => {
            let mut b = buffer(0.05);
            for (i, s) in b.iter_mut().enumerate() {
                let t = i as f32 / sr;
                *s = 0.3 * (TAU * 1200.0 * t).sin() * (-120.0 * t).exp();
            }
            b
        }
    }
}

/// A quiet music-box loop (16 bars at 96 bpm), seamless when looped: notes
/// still ringing at the end are folded back onto the start.
pub fn music_loop() -> Vec<f32> {
    let sr = SAMPLE_RATE as f32;
    let beat = 60.0 / 96.0;
    let bars = 16;
    let len = (bars as f32 * 4.0 * beat * sr) as usize;
    let mut b = vec![0.0; len + (2.0 * sr) as usize];
    // I - vi - IV - V in C, arpeggiated in eighths; a melody note every bar.
    let chords: [[f32; 3]; 4] = [
        [261.63, 329.63, 392.0],
        [220.0, 261.63, 329.63],
        [174.61, 220.0, 261.63],
        [196.0, 246.94, 293.66],
    ];
    let melody = [783.99, 659.25, 698.46, 587.33, 659.25, 523.25, 587.33, 493.88];
    const PATTERN: [usize; 8] = [0, 1, 2, 1, 0, 1, 2, 1];
    for bar in 0..bars {
        let ch = chords[bar % 4];
        for (eighth, idx) in PATTERN.iter().enumerate() {
            let t0 = (bar as f32 * 4.0 + eighth as f32 * 0.5) * beat;
            bell(&mut b, (t0 * sr) as usize, ch[*idx] * 2.0, 0.06, 5.0);
        }
        bell(&mut b, (bar as f32 * 4.0 * beat * sr) as usize, melody[bar % 8], 0.07, 2.0);
    }
    let tail = b.split_off(len);
    for (i, v) in tail.into_iter().enumerate() {
        b[i] += v;
    }
    b
}

/// 16-bit mono PCM WAV. Clips softly so loud chords never wrap around.
pub fn wav_bytes(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = s.tanh();
        out.extend_from_slice(&((v * 32767.0) as i16).to_le_bytes());
    }
    out
}
