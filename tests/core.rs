//! Milestone 1 acceptance tests, run headless with `cargo test`.

use std::collections::HashSet;

use ornament_jar::merge::{Candidate, MergeResolver};
use ornament_jar::overflow::{OrnamentSnapshot, OverflowMonitor};
use ornament_jar::score::Score;
use ornament_jar::spawner::Spawner;
use ornament_jar::{Game, GameConfig, GameEvent, GameState, JAR_H, JAR_W, OrnamentTable};

fn game() -> Game {
    Game::new(OrnamentTable::builtin(), GameConfig::default(), 1)
}

fn run(game: &mut Game, seconds: f32) {
    let steps = (seconds / game.cfg.dt).round() as u32;
    for _ in 0..steps {
        game.step();
    }
}

fn merges(events: &[GameEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, GameEvent::Merged { .. } | GameEvent::TopMerge { .. }))
        .count()
}

// ---- table ----------------------------------------------------------------

#[test]
fn builtin_table_matches_spec() {
    let t = OrnamentTable::builtin();
    let radii: Vec<f32> = t.ornaments.iter().map(|o| o.radius).collect();
    assert_eq!(radii, vec![0.050, 0.064, 0.080, 0.100, 0.122, 0.146, 0.172, 0.200, 0.235]);
    let pts: Vec<u32> = t.ornaments.iter().map(|o| o.points).collect();
    assert_eq!(pts, vec![0, 20, 60, 120, 200, 300, 420, 560, 720]);
    assert_eq!(t.top_merge_bonus, 1000);
    assert_eq!(t.spawn_weights, vec![38, 30, 20, 12]);
}

#[test]
fn bad_table_is_rejected() {
    assert!(OrnamentTable::from_toml("not toml [").is_err());
    let shrinking = r##"
        top_merge_bonus = 1
        spawn_weights = [1]
        [[ornament]]
        name = "a"
        radius = 0.2
        points = 0
        color = "#ffffff"
        [[ornament]]
        name = "b"
        radius = 0.1
        points = 1
        color = "#ffffff"
    "##;
    assert!(OrnamentTable::from_toml(shrinking).is_err());
}

// ---- merging --------------------------------------------------------------

#[test]
fn resolver_three_touching_equal_gives_one_merge() {
    let mut r = MergeResolver::new();
    let mut locked = HashSet::new();
    let mut out = Vec::new();
    let c = |a, b, gap| Candidate { a, b, level: 2, gap };
    r.plan([c(1, 2, 0.0), c(2, 3, 0.0), c(1, 3, 0.01)], &mut locked, &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(locked.len(), 2);
}

#[test]
fn resolver_skips_locked() {
    let mut r = MergeResolver::new();
    let mut locked = HashSet::from([1]);
    let mut out = Vec::new();
    r.plan([Candidate { a: 1, b: 2, level: 0, gap: 0.0 }], &mut locked, &mut out);
    assert!(out.is_empty());
}

#[test]
fn three_touching_equal_ornaments_merge_exactly_once() {
    let mut g = game();
    let r = g.radius_of(2);
    // Three blue baubles resting on the floor, side by side, touching.
    let y = r;
    let a = g.spawn(2, 2.0, y, 0.0, 0.0);
    let b = g.spawn(2, 2.0 + 2.0 * r, y, 0.0, 0.0);
    let c = g.spawn(2, 2.0 + 4.0 * r, y, 0.0, 0.0);
    let mut events = Vec::new();
    for _ in 0..180 {
        g.step();
        events.extend(g.drain_events());
    }
    assert_eq!(merges(&events), 1, "events: {events:?}");
    assert_eq!(g.merges_total(), 1);
    let mut levels: Vec<u8> = g.ornaments().map(|o| o.level).collect();
    levels.sort();
    assert_eq!(levels, vec![2, 3]);
    // Exactly one of the originals survived.
    let alive = [a, b, c].iter().filter(|id| g.ornament(**id).is_some()).count();
    assert_eq!(alive, 1);
}

#[test]
fn merged_ornament_appears_at_midpoint_and_pops_up() {
    let mut g = game();
    g.set_gravity(0.0);
    let r = g.radius_of(1);
    g.spawn(1, 4.0, 5.0, 1.0, 0.0);
    g.spawn(1, 4.0 + 2.0 * r, 5.0, 1.0, 0.0);
    g.step();
    let ev: Vec<_> = g.drain_events().collect();
    let GameEvent::Merged { level, x, y, points } = ev[0] else { panic!("{ev:?}") };
    assert_eq!(level, 2);
    assert_eq!(points, 60);
    assert!((x - (4.0 + r + 1.0 / 60.0)).abs() < 0.05, "x {x}");
    assert!((y - 5.0).abs() < 0.05, "y {y}");
    let o = g.ornaments().next().unwrap();
    assert_eq!(o.level, 2);
    // starts at the parent size and grows to its own
    assert!(o.radius < g.radius_of(2));
    run(&mut g, 0.3);
    let o = g.ornaments().next().unwrap();
    assert!((o.radius - g.radius_of(2)).abs() < 1e-4);
    assert!(o.y > 5.0, "should have popped upward, y = {}", o.y);
}

#[test]
fn two_golden_stars_vanish_for_1000() {
    let mut g = game();
    g.set_gravity(0.0);
    let r = g.radius_of(8);
    g.spawn(8, 2.5, 6.0, 0.0, 0.0);
    g.spawn(8, 2.5 + 2.0 * r, 6.0, 0.0, 0.0);
    g.step();
    let ev: Vec<_> = g.drain_events().collect();
    assert!(matches!(ev[0], GameEvent::TopMerge { points: 1000, .. }), "{ev:?}");
    assert_eq!(g.ornament_count(), 0);
    assert_eq!(g.score.total(), 1000);
}

#[test]
fn different_levels_do_not_merge() {
    let mut g = game();
    let (r1, r2) = (g.radius_of(1), g.radius_of(2));
    g.spawn(1, 3.0, r1, 0.0, 0.0);
    g.spawn(2, 3.0 + r1 + r2, r2, 0.0, 0.0);
    run(&mut g, 2.0);
    assert_eq!(g.merges_total(), 0);
    assert_eq!(g.ornament_count(), 2);
}

// ---- scoring --------------------------------------------------------------

#[test]
fn scoring_follows_table() {
    let t = OrnamentTable::builtin();
    let mut s = Score::new();
    assert_eq!(s.on_merge(&t, 0), 20); // red + red -> gold bell
    assert_eq!(s.on_merge(&t, 1), 60);
    assert_eq!(s.on_merge(&t, 6), 560);
    assert_eq!(s.on_merge(&t, 7), 720); // -> golden star
    assert_eq!(s.on_merge(&t, 8), 1000); // star + star
    assert_eq!(s.total(), 20 + 60 + 560 + 720 + 1000);
    assert_eq!(s.max_level(), 8);
}

#[test]
fn score_display_counts_up_to_total() {
    let t = OrnamentTable::builtin();
    let mut s = Score::new();
    s.on_merge(&t, 3);
    assert_eq!(s.displayed(), 0);
    s.tick_display(1.0 / 60.0);
    assert!(s.displayed() > 0 && s.displayed() < 200);
    for _ in 0..120 {
        s.tick_display(1.0 / 60.0);
    }
    assert_eq!(s.displayed(), 200);
}

#[test]
fn dropping_two_reds_together_scores_20() {
    let mut g = game();
    let r = g.radius_of(0);
    g.spawn(0, 5.0 - r, r, 0.0, 0.0);
    g.spawn(0, 5.0 + r, r, 0.0, 0.0);
    run(&mut g, 0.5);
    assert_eq!(g.score.total(), 20);
}

// ---- overflow -------------------------------------------------------------

fn snap(age: f32, top_y: f32, speed: f32) -> OrnamentSnapshot {
    OrnamentSnapshot { age, top_y, speed }
}

#[test]
fn overflow_timer_rules() {
    let cfg = GameConfig::default();
    let line = cfg.danger_line_y();
    assert!((line - JAR_H * 0.92).abs() < 1e-4);
    let mut m = OverflowMonitor::new(&cfg);
    let dt = 1.0 / 60.0;
    let over = snap(2.0, line + 0.1, 0.0);

    // too young, below the line, or moving: never counts
    for s in [snap(1.0, line + 1.0, 0.0), snap(5.0, line - 0.01, 0.0), snap(5.0, line + 1.0, 3.0)] {
        assert!(!m.is_overflowing(&s));
    }

    // 1.9 s of overflow does not end the run, 2.0 s does
    for _ in 0..114 {
        assert!(!m.update(dt, [over]));
    }
    let mut ended = false;
    for _ in 0..6 {
        ended = m.update(dt, [over]);
    }
    assert!(ended, "timer {}", m.timer());

    // it accumulates across interruptions and drains while clear
    m.reset();
    for _ in 0..60 {
        m.update(dt, [over]);
    }
    for _ in 0..30 {
        m.update(dt, [snap(5.0, 0.0, 0.0)]);
    }
    assert!((m.timer() - 0.5).abs() < 0.02, "timer {}", m.timer());
    assert!(m.danger() > 0.0);
}

#[test]
fn overflow_ends_the_run_in_the_real_game() {
    let mut g = game();
    g.set_gravity(0.0);
    let line = g.cfg.danger_line_y();
    let r = g.radius_of(3);
    // An ornament held still above the danger line.
    g.spawn(3, JAR_W / 2.0, line, 0.0, 0.0);
    assert!(line + r > line);
    // Age 1.2 s + 1.9 s accumulated: still playing.
    run(&mut g, 3.1);
    assert_eq!(g.state(), GameState::Playing);
    // Another 0.2 s pushes it past 2.0 s.
    run(&mut g, 0.2);
    assert_eq!(g.state(), GameState::GameOver);
    let ev: Vec<_> = g.drain_events().collect();
    assert!(ev.iter().any(|e| matches!(e, GameEvent::GameOver { .. })));
    // No drops while the run is over; restart clears the jar.
    assert!(!g.drop_current());
    g.restart();
    assert_eq!(g.state(), GameState::Playing);
    assert_eq!(g.ornament_count(), 0);
    assert_eq!(g.score.total(), 0);
}

// ---- dropping -------------------------------------------------------------

#[test]
fn drop_cooldown_is_045s() {
    let mut g = game();
    assert!(g.drop_current());
    assert!(!g.drop_current());
    run(&mut g, 0.40);
    assert!(!g.drop_current());
    run(&mut g, 0.06);
    assert!(g.drop_current());
}

#[test]
fn aim_is_clamped_inside_the_jar() {
    let mut g = game();
    let r = g.radius_of(g.current_level());
    g.aim(-50.0);
    assert!((g.aim_x() - r).abs() < 1e-5);
    g.aim(50.0);
    assert!((g.aim_x() - (JAR_W - r)).abs() < 1e-5);
}

#[test]
fn spawn_odds_match_spec() {
    let mut s = Spawner::new(&[38, 30, 20, 12], 0.45, 99);
    let mut counts = [0u32; 4];
    let n = 200_000;
    for _ in 0..n {
        counts[s.sample() as usize] += 1;
    }
    for (c, want) in counts.iter().zip([0.38, 0.30, 0.20, 0.12]) {
        let got = *c as f64 / n as f64;
        assert!((got - want).abs() < 0.01, "got {got}, want {want}");
    }
}

// ---- physics --------------------------------------------------------------

#[test]
fn mass_is_proportional_to_radius_squared() {
    let mut g = game();
    let a = g.spawn(0, 2.0, 5.0, 0.0, 0.0);
    let b = g.spawn(8, 7.0, 5.0, 0.0, 0.0);
    let ratio_mass = g.mass_of(b).unwrap() / g.mass_of(a).unwrap();
    let ratio_r2 = (g.radius_of(8) / g.radius_of(0)).powi(2);
    assert!((ratio_mass / ratio_r2 - 1.0).abs() < 1e-3, "{ratio_mass} vs {ratio_r2}");
}

#[test]
fn bodies_are_pooled() {
    let mut g = game();
    let r = g.radius_of(0);
    let mut peak_live = 0;
    for _ in 0..20 {
        g.spawn(0, 5.0 - r, r, 0.0, 0.0);
        g.spawn(0, 5.0 + r, r, 0.0, 0.0);
        peak_live = peak_live.max(g.ornament_count());
        for _ in 0..60 {
            g.step();
            peak_live = peak_live.max(g.ornament_count());
        }
    }
    // Lots of merges, yet no more bodies were ever created than were alive
    // at the busiest moment: every merge reused pooled bodies.
    assert!(g.merges_total() >= 20, "merges {}", g.merges_total());
    assert!(g.bodies_created() <= peak_live, "created {} peak {}", g.bodies_created(), peak_live);
}

/// Drops 60 random ornaments the way a player would and checks nothing
/// tunnels out, nothing explodes, and the pile settles.
#[test]
fn random_play_is_stable() {
    let mut g = game();
    g.cfg.overflow_limit = f32::MAX; // keep the run going for the whole test
    let mut rng = fastrand::Rng::with_seed(5);
    let mut drops = 0;
    let mut highest: f32 = 0.0;
    for step in 0..(60 * 90) {
        if g.state() != GameState::Playing {
            break;
        }
        if drops < 60 && g.can_drop() && step % 30 == 0 {
            g.aim(rng.f32() * JAR_W);
            g.drop_current();
            drops += 1;
        }
        g.step();
        for o in g.ornaments() {
            assert!(o.x > -0.05 && o.x < JAR_W + 0.05, "tunnelled sideways: {o:?}");
            assert!(o.y > -0.05, "fell through the floor: {o:?}");
        }
        // Explosive separation would fling something far above the spawn
        // height; track the highest any ornament ever got.
        highest = highest.max(g.ornaments().map(|o| o.y).fold(0.0, f32::max));
    }
    assert!(drops >= 20, "drops {drops}");
    // Let whatever is in the jar settle with no new drops.
    if g.state() == GameState::Playing {
        run(&mut g, 6.0);
        let positions: Vec<_> = g.ornaments().map(|o| (o.id, o.x, o.y)).collect();
        run(&mut g, 1.0);
        let mut max_move: f32 = 0.0;
        for (id, x, y) in positions {
            if let Some(o) = g.ornament(id) {
                max_move = max_move.max(((o.x - x).powi(2) + (o.y - y).powi(2)).sqrt());
            }
        }
        assert!(max_move < 0.05, "pile still jittering, moved {max_move} in 1 s");
    }
    // Drops start at most ~JAR_H + 1.2 (+ a radius); allow a merge pop.
    assert!(highest < JAR_H + 3.0, "something was flung upward: y = {highest}");
}

/// Desktop timing of the physics step with 80 ornaments (merging off). This
/// is NOT the phone acceptance test; it only catches big regressions.
#[test]
fn eighty_ornaments_step_time() {
    let mut cfg = GameConfig::default();
    cfg.merging_enabled = false;
    let mut g = Game::new(OrnamentTable::builtin(), cfg, 3);
    let mut rng = fastrand::Rng::with_seed(42);
    for i in 0..80 {
        let level = rng.u8(0..4);
        let r = g.radius_of(level);
        g.spawn(level, r + rng.f32() * (JAR_W - 2.0 * r), 1.0 + (i / 8) as f32 * 1.6, 0.0, 0.0);
    }
    // Time the busy part: 80 bodies falling, colliding and piling up
    // (a settled pile goes to sleep and costs almost nothing).
    let t = std::time::Instant::now();
    let n = 180;
    for _ in 0..n {
        g.step();
    }
    let per = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
    println!("80 ornaments: {per:.3} ms per physics step (desktop, this build profile)");
    assert_eq!(g.ornament_count(), 80);
    assert!(per < 8.0, "{per} ms per step");
}
