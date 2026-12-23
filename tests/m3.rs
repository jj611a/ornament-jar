//! Milestone 3: ad pacing, the stub ad service, the rewarded revive, consent
//! and its saving, and the ornament art.

use ornament_jar::ads::{AdError, AdKind, AdLoad, AdOutcome, AdPolicy, AdService, Consent, StubAdService, StubNetwork};
use ornament_jar::art::{self, Design, SPRITE_EXTENT};
use ornament_jar::save::{Profile, RunSave, fnv1a};
use ornament_jar::{Back, Game, GameConfig, GameEvent, GameState, JAR_H, JAR_W, OrnamentTable, Screen, ScreenEvent};

fn game(seed: u64) -> Game {
    Game::new(OrnamentTable::builtin(), GameConfig::default(), seed)
}

fn reseal(text: &str, edit: impl Fn(&str) -> String) -> String {
    let (header, body) = text.split_once('\n').unwrap();
    let body = edit(body);
    let mut parts: Vec<&str> = header.split(' ').collect();
    let sum = format!("{:016x}", fnv1a(body.as_bytes()));
    parts[3] = &sum;
    format!("{}\n{}", parts.join(" "), body)
}

fn without_line(body: &str, key: &str) -> String {
    let out: Vec<&str> = body.lines().filter(|l| !l.starts_with(key)).collect();
    assert!(out.len() < body.lines().count(), "no line starting with {key}");
    out.join("\n") + "\n"
}

/// Steps until the run ends; returns the events seen.
fn run_until_over(g: &mut Game) -> Vec<GameEvent> {
    let mut seen = Vec::new();
    for _ in 0..600 {
        g.step();
        seen.extend(g.drain_events());
        if g.state() == GameState::GameOver {
            return seen;
        }
    }
    panic!("the run did not end");
}

// ---- ad pacing ----------------------------------------------------------------

#[test]
fn interstitial_at_most_every_third_game_over_and_never_in_play() {
    let mut p = AdPolicy::new(0);
    let mut shown_after = Vec::new();
    for run in 1..=10 {
        // During play it is never due, whatever the count.
        assert!(!p.interstitial_due(true, false));
        p.on_run_ended();
        if p.interstitial_due(false, false) {
            p.on_interstitial_shown();
            shown_after.push(run);
        }
    }
    assert_eq!(shown_after, vec![3, 6, 9]);
}

#[test]
fn interstitial_waits_when_no_ad_was_ready_and_skips_after_a_rewarded_ad() {
    let mut p = AdPolicy::new(0);
    for _ in 0..3 {
        p.on_run_ended();
    }
    // A run where the player watched the revive ad: no interstitial on top.
    assert!(!p.interstitial_due(false, true));
    // No ad was ready at the third game over: still due at the fourth, and
    // the gap since the last one is still at least three.
    p.on_run_ended();
    assert!(p.interstitial_due(false, false));
    p.on_interstitial_shown();
    assert!(!p.interstitial_due(false, false));
    assert!(!p.interstitial_soon());
    p.on_run_ended();
    assert!(!p.interstitial_soon());
    p.on_run_ended();
    assert!(p.interstitial_soon(), "preload before the run that can show one");
}

#[test]
fn revive_is_offered_once_per_run() {
    let p = AdPolicy::new(0);
    assert!(p.can_offer_revive(false));
    assert!(!p.can_offer_revive(true));
}

// ---- stub ad service --------------------------------------------------------

fn stub(net: StubNetwork) -> StubAdService {
    let mut s = StubAdService::new(net);
    s.set_consent(Consent::NonPersonalized);
    s
}

fn tick(s: &mut StubAdService, seconds: f32) -> Option<AdOutcome> {
    let mut out = None;
    let steps = (seconds / 0.05).round() as usize;
    for _ in 0..steps {
        if let Some(o) = s.update(0.05) {
            out = Some(o);
        }
    }
    out
}

#[test]
fn rewarded_ad_watched_to_the_end_grants_the_reward() {
    let mut s = stub(StubNetwork::Online);
    s.request(AdKind::Rewarded);
    assert_eq!(s.load_state(AdKind::Rewarded), AdLoad::Loading);
    assert_eq!(s.show(AdKind::Rewarded), Err(AdError::NotReady), "cannot show while loading");
    tick(&mut s, 1.2);
    assert_eq!(s.load_state(AdKind::Rewarded), AdLoad::Ready);
    s.request(AdKind::Rewarded); // asking again keeps the ready ad
    assert_eq!(s.load_state(AdKind::Rewarded), AdLoad::Ready);

    s.show(AdKind::Rewarded).unwrap();
    assert_eq!(s.showing(), Some(AdKind::Rewarded));
    assert_eq!(s.load_state(AdKind::Rewarded), AdLoad::Idle, "an ad is shown once");
    assert!(tick(&mut s, 5.1).is_none(), "nothing until the player closes it");
    s.close();
    assert_eq!(s.update(0.0), Some(AdOutcome::Rewarded));
    assert_eq!(s.update(0.0), None, "the outcome is reported once");
    assert_eq!(s.showing(), None);
}

#[test]
fn rewarded_ad_closed_early_gives_no_reward() {
    let mut s = stub(StubNetwork::Online);
    s.request(AdKind::Rewarded);
    tick(&mut s, 1.2);
    s.show(AdKind::Rewarded).unwrap();
    tick(&mut s, 2.0);
    assert!(s.time_left() > 2.5);
    s.close();
    assert_eq!(s.update(0.0), Some(AdOutcome::Closed));
}

#[test]
fn no_network_no_fill_and_hangs_fail_without_blocking() {
    let mut off = stub(StubNetwork::Offline);
    off.request(AdKind::Rewarded);
    assert_eq!(off.load_state(AdKind::Rewarded), AdLoad::Failed(AdError::NoNetwork), "reported at once");
    assert_eq!(off.show(AdKind::Rewarded), Err(AdError::NotReady));

    let mut empty = stub(StubNetwork::NoFill);
    empty.request(AdKind::Interstitial);
    tick(&mut empty, 1.2);
    assert_eq!(empty.load_state(AdKind::Interstitial), AdLoad::Failed(AdError::NoFill));

    let mut hang = stub(StubNetwork::Hang);
    hang.request(AdKind::Rewarded);
    tick(&mut hang, 5.0);
    assert_eq!(hang.load_state(AdKind::Rewarded), AdLoad::Loading);
    tick(&mut hang, 3.5);
    assert_eq!(hang.load_state(AdKind::Rewarded), AdLoad::Failed(AdError::Timeout));
    // A failed load can be retried.
    hang.network = StubNetwork::Online;
    hang.request(AdKind::Rewarded);
    tick(&mut hang, 1.2);
    assert_eq!(hang.load_state(AdKind::Rewarded), AdLoad::Ready);
}

#[test]
fn no_ad_is_requested_before_consent() {
    let mut s = StubAdService::new(StubNetwork::Online);
    assert_eq!(s.consent(), Consent::Unknown);
    s.request(AdKind::Rewarded);
    assert_eq!(s.load_state(AdKind::Rewarded), AdLoad::Failed(AdError::NoConsent));
    s.set_consent(Consent::Personalized);
    s.request(AdKind::Rewarded);
    assert_eq!(s.load_state(AdKind::Rewarded), AdLoad::Loading);
}

// ---- revive -------------------------------------------------------------------

#[test]
fn revive_clears_the_top_of_the_jar_and_plays_on_once() {
    let mut g = game(5);
    g.set_gravity(0.0);
    let low = g.spawn(2, 2.0, 1.0, 0.0, 0.0);
    g.spawn(3, JAR_W / 2.0, JAR_H - 0.5, 0.0, 0.0);
    g.spawn(1, 8.0, JAR_H * 0.6, 0.0, 0.0);
    run_until_over(&mut g);
    assert_eq!(g.ornament_count(), 3);
    let score = g.score.total();

    assert_eq!(g.revive(), Some(2), "the two ornaments in the top half go");
    assert_eq!(g.state(), GameState::Playing);
    assert!(g.ornament(low).is_some(), "the bottom of the pile stays");
    assert_eq!(g.score.total(), score, "a revive gives no points");
    assert_eq!(g.overflow().timer(), 0.0);
    let ev: Vec<_> = g.drain_events().collect();
    assert_eq!(ev.iter().filter(|e| matches!(e, GameEvent::Cleared { .. })).count(), 2);
    assert!(ev.contains(&GameEvent::Revived { removed: 2 }));

    // It plays on: drops work, and a second overflow ends the run for good.
    g.spawn(3, JAR_W / 2.0, JAR_H - 0.5, 0.0, 0.0);
    run_until_over(&mut g);
    assert!(g.revive_used());
    assert_eq!(g.revive(), None, "one revive per run");
    assert_eq!(g.state(), GameState::GameOver);
}

#[test]
fn revive_is_refused_while_playing() {
    let mut g = game(6);
    assert_eq!(g.revive(), None);
    assert!(!g.revive_used());
}

#[test]
fn spent_revive_survives_save_and_restore() {
    let mut g = game(7);
    g.set_gravity(0.0);
    g.spawn(3, JAR_W / 2.0, JAR_H - 0.5, 0.0, 0.0);
    run_until_over(&mut g);
    g.revive().unwrap();
    let text = g.snapshot().to_text();
    assert!(text.contains("revive_used = true"));

    let table = OrnamentTable::builtin();
    let mut h = game(8);
    h.restore(&RunSave::from_text(&text, &table).unwrap()).unwrap();
    assert!(h.revive_used(), "quitting and continuing does not earn a second revive");
    h.set_gravity(0.0);
    h.spawn(3, JAR_W / 2.0, JAR_H - 0.5, 0.0, 0.0);
    run_until_over(&mut h);
    assert_eq!(h.revive(), None);
}

#[test]
fn milestone_2_saves_still_load() {
    let table = OrnamentTable::builtin();
    // A run saved before `revive_used` existed.
    let run = reseal(&game(9).snapshot().to_text(), |b| without_line(b, "revive_used"));
    let r = RunSave::from_text(&run, &table).expect("older run loads");
    assert!(!r.revive_used);

    // A profile saved before consent and ad pacing existed.
    let old = reseal(&Profile::default().to_text(), |b| {
        without_line(&without_line(b, "consent"), "games_since_interstitial")
    });
    let p = Profile::from_text(&old).expect("older profile loads");
    assert_eq!(p.consent, Consent::Unknown, "so the consent question is asked");
    assert_eq!(p.games_since_interstitial, 0);
}

#[test]
fn consent_and_ad_pacing_are_saved() {
    let mut p = Profile::default();
    p.consent = Consent::NonPersonalized;
    p.games_since_interstitial = 2;
    let back = Profile::from_text(&p.to_text()).unwrap();
    assert_eq!(back.consent, Consent::NonPersonalized);
    assert_eq!(back.games_since_interstitial, 2);
}

#[test]
fn consent_and_revive_screens() {
    use Screen as S;
    use ScreenEvent as E;
    assert_eq!(S::Consent(None).on(E::ConsentDone), Some(S::Home));
    assert_eq!(S::Settings(Back::Home).on(E::OpenConsent), Some(S::Consent(Some(Back::Home))));
    assert_eq!(S::Settings(Back::Paused).on(E::OpenConsent), Some(S::Consent(Some(Back::Paused))));
    assert_eq!(S::Consent(Some(Back::Paused)).on(E::ConsentDone), Some(S::Settings(Back::Paused)));
    assert_eq!(S::GameOver.on(E::Revive), Some(S::Playing));
    for s in [S::Home, S::Playing, S::Paused, S::Consent(None)] {
        assert_eq!(s.on(E::Revive), None, "{s:?}");
    }
    assert!(!S::Consent(None).simulates());
}

// ---- art ------------------------------------------------------------------------

#[test]
fn every_level_names_a_design_and_each_is_different() {
    let table = OrnamentTable::builtin();
    let designs: Vec<Design> = table.ornaments.iter().map(|o| o.design()).collect();
    assert_eq!(designs, Design::ALL.to_vec());
    let bad = ornament_jar::ornaments::DEFAULT_TABLE_TOML.replacen("art = \"bauble\"", "art = \"sparkly\"", 1);
    assert!(OrnamentTable::from_toml(&bad).is_err(), "an unknown pattern name is rejected");
}

/// Grey-scale "structure" of a sprite: luminance on the ornament's disc.
fn structure(s: &art::Sprite) -> Vec<f32> {
    let n = s.size;
    let r = n as f32 / (2.0 * SPRITE_EXTENT);
    let mut v = Vec::new();
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - n as f32 / 2.0, y as f32 + 0.5 - n as f32 / 2.0);
            if (dx * dx + dy * dy).sqrt() < r * 0.95 {
                v.push(art::luminance(s.pixel(x, y)));
            }
        }
    }
    v
}

#[test]
fn levels_differ_by_pattern_not_only_colour() {
    // Paint every design in the SAME colour: they must still look different
    // in grey scale, which is what a colour-blind player relies on.
    let grey = [0.6, 0.6, 0.6];
    let s: Vec<Vec<f32>> = Design::ALL.iter().map(|&d| structure(&art::render(d, grey, 72))).collect();
    let mut worst = (f32::MAX, 0, 0);
    for i in 0..s.len() {
        for j in i + 1..s.len() {
            let diff: f32 = s[i].iter().zip(&s[j]).map(|(a, b)| (a - b).abs()).sum::<f32>() / s[i].len() as f32;
            if diff < worst.0 {
                worst = (diff, i, j);
            }
        }
    }
    println!("closest pair: {:?} vs {:?}, mean grey difference {:.3}", Design::ALL[worst.1], Design::ALL[worst.2], worst.0);
    assert!(worst.0 > 0.04, "{:?} and {:?} look alike in grey ({:.3})", Design::ALL[worst.1], Design::ALL[worst.2], worst.0);

}

#[test]
fn sprites_are_clean_discs_with_transparent_corners() {
    let table = OrnamentTable::builtin();
    for o in &table.ornaments {
        let rgb = ornament_jar::ornaments::parse_hex_color(&o.color).unwrap();
        let s = art::render(o.design(), rgb, 96);
        assert_eq!(s.rgba.len(), 96 * 96 * 4);
        for (x, y) in [(0, 0), (95, 0), (0, 95), (95, 95)] {
            assert_eq!(s.pixel(x, y)[3], 0, "{} corner ({x},{y})", o.name);
        }
        assert_eq!(s.pixel(48, 48)[3], 255, "{} centre is solid", o.name);
        // Left and right of the disc, just outside the circle: nothing there.
        let r = 96.0 / (2.0 * SPRITE_EXTENT);
        let out = (48.0 + r + 2.0) as usize;
        assert_eq!(s.pixel(out, 48)[3], 0, "{} beyond the rim", o.name);
    }
    let g = art::render_gloss(96);
    assert_eq!(g.pixel(0, 0)[3], 0);
    assert!(g.pixel(48, 48)[3] < 128, "the shine is see-through");
}

#[test]
fn art_renders_quickly_at_phone_size() {
    // A 1080-pixel-wide phone: the jar is about 1000 px wide.
    let table = OrnamentTable::builtin();
    let t = std::time::Instant::now();
    let mut pixels = 0;
    for o in &table.ornaments {
        let size = art::sprite_size(o.radius * 1000.0);
        let rgb = ornament_jar::ornaments::parse_hex_color(&o.color).unwrap();
        pixels += art::render(o.design(), rgb, size).rgba.len() / 4;
    }
    pixels += art::render_gloss(art::sprite_size(0.235 * 1000.0)).rgba.len() / 4;
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    println!("all ornament art at phone size: {pixels} px in {ms:.0} ms");
    // It is drawn on a worker thread, so this only guards against blow-ups.
    if !cfg!(debug_assertions) {
        assert!(ms < 500.0, "{ms} ms");
    }
}

// ---- audio ----------------------------------------------------------------------

#[test]
fn bigger_ornaments_land_with_a_lower_thud() {
    use ornament_jar::audio::{self, Cue, SAMPLE_RATE};
    // Pitch from zero crossings, after the short noise burst has died away.
    let pitch = |s: &[f32]| {
        let sr = SAMPLE_RATE as f32;
        let w = &s[(0.03 * sr) as usize..(0.09 * sr) as usize];
        w.windows(2).filter(|p| p[0] <= 0.0 && p[1] > 0.0).count() as f32 / 0.06
    };
    let f: Vec<f32> = (0..3).map(|w| pitch(&audio::synth(Cue::Land(w)))).collect();
    assert!(f[0] > f[1] && f[1] > f[2], "{f:?}");
    let len: Vec<usize> = (0..3).map(|w| audio::synth(Cue::Land(w)).len()).collect();
    assert!(len[0] < len[2], "heavier thuds ring longer: {len:?}");
}
