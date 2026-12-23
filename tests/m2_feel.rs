//! Milestone 2: text in both languages, contrast, sound synthesis, particles
//! and squash.

use ornament_jar::audio::{self, Cue, SAMPLE_RATE};
use ornament_jar::feel::{Particle, Particles, Shape, Squash};
use ornament_jar::i18n::{self, ALL, Lang};
use ornament_jar::theme;

const FONT: &[u8] = include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf");

#[test]
fn every_ui_string_has_glyphs_in_the_bundled_font() {
    let face = ttf_parser::Face::parse(FONT, 0).expect("font parses");
    for lang in [Lang::En, Lang::Ar] {
        for t in ALL {
            let shaped = i18n::shape(i18n::tr(lang, t));
            for c in shaped.chars() {
                assert!(
                    c == ' ' || face.glyph_index(c).is_some(),
                    "{lang:?} {t:?}: no glyph for U+{:04X} in {shaped:?}",
                    c as u32
                );
            }
        }
    }
    // Digits and signs used in scores and popups.
    for c in "0123456789+!:-".chars() {
        assert!(face.glyph_index(c).is_some());
    }
}

#[test]
fn arabic_is_joined_and_reordered() {
    for t in ALL {
        let shaped = i18n::shape(i18n::tr(Lang::Ar, t));
        // After shaping, no base Arabic letter is left: each one became its
        // joined presentation form.
        let raw: Vec<char> = shaped.chars().filter(|c| ('\u{0621}'..='\u{064A}').contains(c)).collect();
        assert!(raw.is_empty(), "{t:?}: unshaped letters {raw:?} in {shaped:?}");
    }
    // "العب" (play): logical alef-lam-ain-beh. Drawn left to right, the
    // final beh comes first and the isolated alef comes last.
    let shaped: Vec<char> = i18n::shape("العب").chars().collect();
    assert_eq!(shaped.first(), Some(&'\u{FE90}'), "final beh first: {shaped:?}");
    assert_eq!(shaped.last(), Some(&'\u{FE8D}'), "isolated alef last: {shaped:?}");
    // Numbers inside Arabic keep their left-to-right order.
    let mixed = i18n::shape("النقاط 1250");
    assert!(mixed.contains("1250"), "{mixed:?}");
    // Brackets in Arabic text are mirrored, so "(2)" still reads "(2)".
    let close = i18n::shape("إغلاق (2)");
    assert!(close.starts_with("(2) "), "{close:?}");
    // English is left alone.
    assert_eq!(i18n::shape("Score 10"), "Score 10");
    assert!(i18n::is_rtl(Lang::Ar) && !i18n::is_rtl(Lang::En));
}

#[test]
fn text_colours_meet_wcag_aa() {
    for (what, fg, bg, need) in theme::TEXT_PAIRS {
        let c = theme::contrast(fg, bg);
        assert!(c >= need, "{what}: contrast {c:.2} < {need}");
    }
    // Sanity: the formula gives the known extremes.
    assert!((theme::contrast(0x000000, 0xffffff) - 21.0).abs() < 0.01);
    assert!((theme::contrast(0x777777, 0x777777) - 1.0).abs() < 1e-6);
}

// ---- sound -------------------------------------------------------------------

#[test]
fn merge_pitch_rises_with_level() {
    let f: Vec<f32> = (0..9).map(audio::merge_freq).collect();
    for w in f.windows(2) {
        assert!(w[1] > w[0], "{f:?}");
    }
    assert!((f[0] - 523.25).abs() < 0.01);
    assert!((f[5] - 1046.5).abs() < 0.1, "level 5 is an octave up");
}

/// Dominant frequency by zero crossings over the first 100 ms.
fn zero_cross_freq(s: &[f32]) -> f32 {
    let n = (SAMPLE_RATE as f32 * 0.1) as usize;
    let crossings = s[..n].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    crossings as f32 / 0.1
}

#[test]
fn synthesized_merge_sounds_really_rise() {
    let mut last = 0.0;
    for level in 0..9 {
        let f = zero_cross_freq(&audio::synth(Cue::Merge(level)));
        assert!(f > last, "level {level}: {f} Hz not above {last} Hz");
        last = f;
    }
}

#[test]
fn every_cue_makes_a_valid_wav() {
    let cues = [Cue::Drop, Cue::Land(0), Cue::Land(2), Cue::Revive, Cue::Merge(0), Cue::Merge(8), Cue::GoldenStar, Cue::TopMerge, Cue::GameOver, Cue::Click];
    for cue in cues {
        let s = audio::synth(cue);
        assert!(!s.is_empty());
        assert!(s.iter().all(|v| v.is_finite()), "{cue:?}");
        let peak = s.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.05 && peak < 1.5, "{cue:?} peak {peak}");
        let w = audio::wav_bytes(&s);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), SAMPLE_RATE);
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize, s.len() * 2);
        assert_eq!(w.len(), 44 + s.len() * 2);
    }
}

#[test]
fn all_sounds_synthesize_quickly_for_cold_start() {
    let t0 = std::time::Instant::now();
    let mut n = audio::music_loop().len();
    for cue in [Cue::Drop, Cue::Land(0), Cue::Land(1), Cue::Land(2), Cue::Revive, Cue::GoldenStar, Cue::TopMerge, Cue::GameOver, Cue::Click] {
        n += audio::synth(cue).len();
    }
    for level in 0..9 {
        n += audio::synth(Cue::Merge(level)).len();
    }
    let ms = t0.elapsed().as_secs_f32() * 1000.0;
    println!("{n} samples in {ms:.0} ms");
    // Desktop budget for the optimized build (what ships); a phone is several
    // times slower, so keep it small. Unoptimized test builds are not timed.
    if !cfg!(debug_assertions) {
        assert!(ms < 150.0, "{ms} ms");
    }
}

#[test]
fn music_loop_is_seamless() {
    let t0 = std::time::Instant::now();
    let m = audio::music_loop();
    let ms = t0.elapsed().as_secs_f32() * 1000.0;
    println!("music loop synthesized in {ms:.0} ms");
    let secs = m.len() as f32 / SAMPLE_RATE as f32;
    assert!((secs - 40.0).abs() < 0.1, "16 bars at 96 bpm = 40 s, got {secs}");
    // No click at the loop point: the jump from the last sample to the first
    // is no bigger than ordinary sample-to-sample steps.
    let max_step = m.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
    let seam = (m[0] - m[m.len() - 1]).abs();
    assert!(seam <= max_step, "seam {seam} > max step {max_step}");
}

// ---- particles and squash ----------------------------------------------------

#[test]
fn particles_are_pooled() {
    let mut p = Particles::new(256);
    let mut rng = fastrand::Rng::with_seed(1);
    for _ in 0..50 {
        p.burst(&mut rng, 5.0, 5.0, 40, 8.0, 0.2, [1.0, 0.8, 0.3], Shape::Star);
        p.update(1.0 / 60.0, 10.0);
        assert!(p.len() <= 256);
        assert_eq!(p.capacity(), 256, "the pool never reallocates");
    }
    for _ in 0..120 {
        p.update(1.0 / 60.0, 10.0);
    }
    assert!(p.is_empty(), "every particle dies within its life");
    let one = Particle {
        x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, life: 0.5, max_life: 1.0, size: 1.0,
        color: [1.0; 3], shape: Shape::Dot, spin: 0.0,
    };
    assert!((one.alpha() - 0.5).abs() < 1e-6);
}

#[test]
fn squash_wobbles_and_settles() {
    let mut s = Squash::default();
    assert_eq!(s.scale(7), (1.0, 1.0));
    s.hit(7, 1.0);
    let (sx, sy) = s.scale(7);
    assert!(sx > 1.1 && sy < 0.9, "wide and flat on impact: {sx} {sy}");
    for _ in 0..30 {
        s.update(1.0 / 60.0);
    }
    assert_eq!(s.scale(7), (1.0, 1.0), "settled after the wobble");
    assert!(s.is_empty());
}
