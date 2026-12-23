//! Milestone 2: save/restore, corrupt saves, screens, analytics, landings.

use ornament_jar::analytics::{Analytics, AnalyticsEvent, AnalyticsSink};
use ornament_jar::save::{
    Lang, Profile, RunSave, SaveError, SaveStore, SavedOrnament, fnv1a, table_id,
};
use ornament_jar::{Back, Game, GameConfig, GameEvent, JAR_H, JAR_W, OrnamentTable, Screen, ScreenEvent};

fn game(seed: u64) -> Game {
    Game::new(OrnamentTable::builtin(), GameConfig::default(), seed)
}

/// Plays `drops` random drops, letting physics run between them.
fn play(g: &mut Game, drops: usize, seed: u64) {
    let mut rng = fastrand::Rng::with_seed(seed);
    for _ in 0..drops {
        g.aim(rng.f32() * JAR_W);
        g.drop_current();
        for _ in 0..30 {
            g.step();
        }
    }
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("ornament-jar-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// Rewrites a save's body and fixes its checksum, so only validation can
/// catch the change.
fn reseal(text: &str, edit: impl Fn(&str) -> String) -> String {
    let (header, body) = text.split_once('\n').unwrap();
    let body = edit(body);
    let mut parts: Vec<&str> = header.split(' ').collect();
    let sum = format!("{:016x}", fnv1a(body.as_bytes()));
    parts[3] = &sum;
    format!("{}\n{}", parts.join(" "), body)
}

// ---- save / restore round trip ---------------------------------------------

#[test]
fn run_save_round_trip_restores_the_same_run() {
    let mut a = game(11);
    play(&mut a, 25, 3);
    assert!(a.ornament_count() > 5, "need a real pile");
    let snap = a.snapshot();
    let text = snap.to_text();

    let table = OrnamentTable::builtin();
    let loaded = RunSave::from_text(&text, &table).expect("own save loads");
    assert_eq!(loaded.score, snap.score);
    assert_eq!(loaded.ornaments.len(), snap.ornaments.len());

    let mut b = game(999);
    b.restore(&loaded).expect("restore");
    let again = b.snapshot();
    assert_eq!(again.score, snap.score);
    assert_eq!(again.max_level, snap.max_level);
    assert_eq!(again.merges, snap.merges);
    assert_eq!((again.current, again.next), (snap.current, snap.next));
    assert_eq!(again.rng, snap.rng);
    assert!((again.time - snap.time).abs() < 1e-4);
    assert!((again.overflow_timer - snap.overflow_timer).abs() < 1e-5);
    assert_eq!(again.ornaments.len(), snap.ornaments.len());
    for (x, y) in again.ornaments.iter().zip(&snap.ornaments) {
        assert_eq!(x.level, y.level);
        for (p, q) in [(x.x, y.x), (x.y, y.y), (x.vx, y.vx), (x.vy, y.vy), (x.spin, y.spin)] {
            assert!((p - q).abs() < 1e-4, "{p} vs {q}");
        }
        let da = (x.angle - y.angle).rem_euclid(std::f32::consts::TAU);
        assert!(da < 1e-3 || da > std::f32::consts::TAU - 1e-3, "angle {} vs {}", x.angle, y.angle);
        assert!((x.age - y.age).abs() < 1e-3);
    }
    assert_eq!(b.score.displayed(), snap.score, "display starts at the total");
}

#[test]
fn restored_run_deals_the_same_next_ornaments() {
    let mut a = game(5);
    play(&mut a, 6, 1);
    let mut b = game(77);
    b.restore(&a.snapshot()).unwrap();
    let mut seq_a = Vec::new();
    let mut seq_b = Vec::new();
    for _ in 0..12 {
        seq_a.push(a.current_level());
        seq_b.push(b.current_level());
        for g in [&mut a, &mut b] {
            g.aim(JAR_W / 2.0);
            g.drop_current();
            for _ in 0..30 {
                g.step();
            }
        }
    }
    assert_eq!(seq_a, seq_b);
}

#[test]
fn restored_run_keeps_playing_stably() {
    let mut a = game(21);
    play(&mut a, 30, 9);
    let mut b = game(0);
    b.restore(&a.snapshot()).unwrap();
    for _ in 0..120 {
        b.step();
    }
    for o in b.ornaments() {
        assert!(o.x > -0.2 && o.x < JAR_W + 0.2, "x {}", o.x);
        assert!(o.y > -0.2 && o.y < JAR_H + 4.0, "y {}", o.y);
    }
}

#[test]
fn save_store_round_trip_on_disk() {
    let dir = temp_dir("store");
    let store = SaveStore::new(&dir);
    let table = OrnamentTable::builtin();
    assert!(matches!(store.load_run(&table), Err(SaveError::Missing)));
    let (p, err) = store.load_profile();
    assert_eq!(p, Profile::default());
    assert!(err.is_none(), "a missing profile is not an error");

    let mut profile = Profile::default();
    assert!(profile.record_score(4200));
    assert!(!profile.record_score(100));
    profile.lang = Lang::Ar;
    profile.music = false;
    profile.tutorial_done = true;
    store.save_profile(&profile).unwrap();
    assert_eq!(store.load_profile(), (profile.clone(), None));

    let mut g = game(3);
    play(&mut g, 10, 4);
    store.save_run(&g.snapshot()).unwrap();
    assert!(store.has_run());
    assert!(!dir.join("run.sav.tmp").exists(), "temporary file renamed away");
    let back = store.load_run(&table).unwrap();
    assert_eq!(back, RunSave::from_text(&g.snapshot().to_text(), &table).unwrap());
    store.clear_run();
    assert!(!store.has_run());
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- corrupt saves ---------------------------------------------------------

/// Replaces the first `from` inside the ornament entries only.
fn in_ornaments(body: &str, from: &str, to: &str) -> String {
    let at = body.find("[[ornaments]]").expect("ornament entries");
    let (head, tail) = body.split_at(at);
    format!("{head}{}", tail.replacen(from, to, 1))
}

fn sample_run_text() -> String {
    let mut g = game(8);
    play(&mut g, 12, 2);
    g.snapshot().to_text()
}

#[test]
fn corrupt_run_saves_are_rejected() {
    let table = OrnamentTable::builtin();
    let good = sample_run_text();
    assert!(RunSave::from_text(&good, &table).is_ok());

    let truncated = good[..good.len() / 2].to_owned();
    let mut flipped = good.clone().into_bytes();
    let at = flipped.len() - 20;
    flipped[at] = if flipped[at] == b'1' { b'2' } else { b'1' };
    let flipped = String::from_utf8(flipped).unwrap();
    let wrong_version = good.replacen(" v1 ", " v9 ", 1);
    let wrong_kind = good.replacen(" run ", " profile ", 1);
    let nan_position = reseal(&good, |b| in_ornaments(b, "\nx = ", "\nx = nan\nignored_x = "));
    let bad_level = reseal(&good, |b| in_ornaments(b, "\nlevel = ", "\nlevel = 99\nignored = "));
    let far_away = reseal(&good, |b| in_ornaments(b, "\ny = ", "\ny = 9000.0\nignored_y = "));
    let bad_spawner = reseal(&good, |b| b.replacen("\ncurrent = ", "\ncurrent = 7\nignored_c = ", 1));
    let other_table = reseal(&good, |b| b.replacen("table_id = \"", "table_id = \"x", 1));
    let wrong_type = reseal(&good, |b| b.replacen("\nscore = ", "\nscore = \"lots\"\nignored_s = ", 1));

    use SaveError as E;
    let invalid = |want: &'static str| move |e: &SaveError| matches!(e, E::Invalid(m) if m.contains(want));
    let cases: Vec<(&str, String, Box<dyn Fn(&SaveError) -> bool>)> = vec![
        ("empty", String::new(), Box::new(|e| *e == E::BadHeader)),
        ("garbage", "\u{1}\u{2}not a save at all".to_owned(), Box::new(|e| *e == E::BadHeader)),
        ("truncated", truncated, Box::new(|e| *e == E::ChecksumMismatch)),
        ("flipped byte", flipped, Box::new(|e| *e == E::ChecksumMismatch)),
        ("wrong version", wrong_version, Box::new(|e| *e == E::UnsupportedVersion(9))),
        ("wrong kind", wrong_kind, Box::new(|e| *e == E::WrongKind)),
        ("NaN position", nan_position, Box::new(invalid("ornament 0: position"))),
        ("level 99", bad_level, Box::new(invalid("ornament 0: level"))),
        ("far away", far_away, Box::new(invalid("ornament 0: position"))),
        ("bad spawner", bad_spawner, Box::new(invalid("spawner level"))),
        ("other table", other_table, Box::new(invalid("different ornament table"))),
        ("wrong type", wrong_type, Box::new(|e| matches!(e, E::Parse(_)))),
    ];
    for (name, text, expect) in &cases {
        match RunSave::from_text(text, &table) {
            Ok(_) => panic!("{name} should be rejected"),
            Err(e) => assert!(expect(&e), "{name}: wrong reason {e:?}"),
        }
    }

    // Too many ornaments, built directly.
    let mut r = RunSave::from_text(&good, &table).unwrap();
    let o = SavedOrnament { level: 0, x: 5.0, y: 5.0, angle: 0.0, vx: 0.0, vy: 0.0, spin: 0.0, age: 0.0 };
    r.ornaments = vec![o; 401];
    assert!(r.validate(&table).is_err());
}

#[test]
fn corrupt_save_on_disk_starts_a_clean_game_and_is_removed() {
    let dir = temp_dir("corrupt");
    std::fs::create_dir_all(&dir).unwrap();
    let store = SaveStore::new(&dir);
    let table = OrnamentTable::builtin();
    let good = sample_run_text();
    std::fs::write(dir.join("run.sav"), &good[..good.len() - 30]).unwrap();
    std::fs::write(dir.join("profile.sav"), "ORNAMENT-JAR profile v1 0000\nbest_score = 5").unwrap();

    // What the app does at launch: try the run, fall back to a fresh game.
    let mut g = game(1);
    let fresh = g.snapshot();
    match store.load_run(&table) {
        Ok(r) => g.restore(&r).unwrap(),
        Err(e) => assert!(!matches!(e, SaveError::Missing), "it was present"),
    }
    assert_eq!(g.ornament_count(), 0);
    assert_eq!(g.score.total(), 0);
    assert_eq!(g.snapshot().ornaments, fresh.ornaments);
    assert!(!store.has_run(), "the damaged run is deleted");

    let (p, err) = store.load_profile();
    assert_eq!(p, Profile::default());
    assert!(matches!(err, Some(SaveError::ChecksumMismatch)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn failed_restore_leaves_the_game_untouched() {
    let mut g = game(4);
    play(&mut g, 8, 6);
    let before = g.snapshot();
    let mut bad = before.clone();
    bad.ornaments[0].x = f32::NAN;
    assert!(g.restore(&bad).is_err());
    let after = g.snapshot();
    assert_eq!(after.ornaments.len(), before.ornaments.len());
    assert_eq!(after.score, before.score);
}

#[test]
fn table_id_ignores_colours_but_not_sizes() {
    let a = OrnamentTable::builtin();
    let mut b = a.clone();
    b.ornaments[0].color = "#123456".into();
    assert_eq!(table_id(&a), table_id(&b));
    b.ornaments[3].radius += 0.001;
    assert_ne!(table_id(&a), table_id(&b));
}

// ---- screens ---------------------------------------------------------------

#[test]
fn screen_transitions() {
    use Screen as S;
    use ScreenEvent as E;
    assert_eq!(S::Home.on(E::Play), Some(S::Playing));
    assert_eq!(S::Home.on(E::OpenSettings), Some(S::Settings(Back::Home)));
    assert_eq!(S::Settings(Back::Home).on(E::CloseSettings), Some(S::Home));
    assert_eq!(S::Playing.on(E::Pause), Some(S::Paused));
    assert_eq!(S::Playing.on(E::Background), Some(S::Paused));
    assert_eq!(S::Playing.on(E::Overflowed), Some(S::GameOver));
    assert_eq!(S::Paused.on(E::Resume), Some(S::Playing));
    assert_eq!(S::Paused.on(E::OpenSettings), Some(S::Settings(Back::Paused)));
    assert_eq!(S::Settings(Back::Paused).on(E::CloseSettings), Some(S::Paused));
    assert_eq!(S::Paused.on(E::GoHome), Some(S::Home));
    assert_eq!(S::Paused.on(E::Restart), Some(S::Playing));
    assert_eq!(S::GameOver.on(E::Restart), Some(S::Playing));
    assert_eq!(S::GameOver.on(E::GoHome), Some(S::Home));
    // Things that must not happen.
    assert_eq!(S::Paused.on(E::Background), None, "already paused");
    assert_eq!(S::Home.on(E::Background), None);
    assert_eq!(S::GameOver.on(E::Resume), None);
    assert_eq!(S::Home.on(E::Overflowed), None);
    assert_eq!(S::Playing.on(E::GoHome), None, "pause first");
    assert!(S::Playing.simulates());
    for s in [S::Home, S::Paused, S::GameOver, S::Settings(Back::Paused)] {
        assert!(!s.simulates(), "{s:?} must freeze the jar");
    }
}

// ---- analytics -------------------------------------------------------------

struct Collect(std::rc::Rc<std::cell::RefCell<Vec<String>>>);

impl AnalyticsSink for Collect {
    fn send(&mut self, e: &AnalyticsEvent) {
        self.0.borrow_mut().push(e.to_line());
    }
}

#[test]
fn analytics_events_and_fields() {
    let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut a = Analytics::new(Box::new(Collect(log.clone())));
    a.track(AnalyticsEvent::RunStart);
    a.track(AnalyticsEvent::RunEnd { score: 1234, max_level: 6, duration: 95.25, reason: "overflow" });
    a.track(AnalyticsEvent::ReviveShown);
    a.track(AnalyticsEvent::ReviveUsed);
    assert_eq!(
        *log.borrow(),
        vec![
            "run_start",
            "run_end score=1234 max_level=6 duration=95.2 reason=overflow",
            "revive_shown",
            "revive_used"
        ]
    );
    for _ in 0..1000 {
        a.track(AnalyticsEvent::RunStart);
    }
    assert_eq!(a.recent().count(), 256, "memory stays bounded");
}

#[test]
fn game_over_event_carries_run_end_fields() {
    let mut g = game(2);
    g.set_gravity(0.0);
    let id = g.spawn(3, JAR_W / 2.0, JAR_H - 0.5, 0.0, 0.0);
    let _ = id;
    let mut over = None;
    for _ in 0..400 {
        g.step();
        for e in g.drain_events() {
            if let GameEvent::GameOver { score, max_level, duration } = e {
                over = Some((score, max_level, duration));
            }
        }
    }
    let (score, max_level, duration) = over.expect("held above the line, the run ends");
    assert_eq!(score, 0);
    assert_eq!(max_level, 3);
    assert!(duration > 3.0 && duration < 3.4, "{duration}");
}

// ---- feel ------------------------------------------------------------------

#[test]
fn dropping_onto_the_floor_lands_once() {
    let mut g = game(6);
    let id = g.spawn(4, JAR_W / 2.0, 6.0, 0.0, 0.0);
    let mut landings = Vec::new();
    for _ in 0..120 {
        g.step();
        for e in g.drain_events() {
            if let GameEvent::Landed { id: who, strength, .. } = e {
                landings.push((who, strength));
            }
        }
    }
    assert!(!landings.is_empty(), "a 6-unit fall must register");
    assert_eq!(landings[0].0, id);
    assert!(landings[0].1 > 0.0 && landings[0].1 <= 1.0);
    assert!(landings.len() <= 2, "settling must not spam landings: {landings:?}");

    // Resting ornaments do not land again.
    for _ in 0..120 {
        g.step();
        assert!(!g.drain_events().any(|e| matches!(e, GameEvent::Landed { .. })));
    }
}
