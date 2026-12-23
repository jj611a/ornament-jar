//! The app around a run: screens, menus, saving, sound, haptics, analytics
//! and game feel. The run itself is `ornament_jar::Game`.

mod platform;
mod render;
mod sound;
mod text;
mod ui;

use std::path::PathBuf;

use macroquad::prelude::*;
use ornament_jar::ads::{AdKind, AdLoad, AdOutcome, AdPolicy, AdService, Consent, StubAdService, StubNetwork};
use ornament_jar::analytics::{Analytics, AnalyticsEvent, AnalyticsSink};
use ornament_jar::audio::Cue;
use ornament_jar::feel::{Particles, Shape, Squash};
use ornament_jar::i18n::{self, Lang, T, tr};
use ornament_jar::save::{Profile, SaveStore};
use ornament_jar::{Back, Game, GameConfig, GameEvent, GameState, JAR_W, OrnamentTable, Screen, ScreenEvent, theme};

use platform::Lifecycle;
use render::{Layout, Palette};
use sound::Sounds;
use text::{Align, Text};
use ui::{Pointer, Style, Ui, col, with_alpha};

/// Ads are compiled in only with `--features ads`. Without it there is no
/// consent question, no continue offer, no interstitial and no Ads setting.
const ADS: bool = cfg!(feature = "ads");

pub struct Args {
    pub shot: Option<String>,
    pub frames: u32,
    pub size: (i32, i32),
    /// Screen to end on in `--shot` mode: home, play, pause, over, settings.
    pub screen: String,
    pub lang: Option<Lang>,
    pub data: Option<PathBuf>,
    /// Self-play without a screenshot (for lifecycle checks by hand).
    pub autoplay: bool,
    /// In self-play, continue the saved run instead of starting a new one.
    pub cont: bool,
    /// Simulation speed-up in self-play.
    pub speed: u32,
    /// How the stub ad service behaves: online, offline, nofill or hang.
    pub ads: StubNetwork,
    /// Self-play: the consent answer to start with (`ask` shows the question).
    pub consent: Option<Consent>,
}

impl Args {
    pub fn parse() -> Args {
        let mut a = Args {
            shot: None,
            frames: 900,
            size: (450, 900),
            screen: "play".into(),
            lang: None,
            data: None,
            autoplay: false,
            cont: false,
            speed: 1,
            ads: StubNetwork::Online,
            consent: None,
        };
        let v: Vec<String> = std::env::args().collect();
        let mut i = 1;
        while i < v.len() {
            let next = v.get(i + 1).cloned();
            let mut used = true;
            match (v[i].as_str(), next) {
                ("--shot", Some(n)) => a.shot = Some(n),
                ("--frames", Some(n)) => a.frames = n.parse().unwrap_or(a.frames),
                ("--screen", Some(n)) => a.screen = n,
                ("--data", Some(n)) => a.data = Some(PathBuf::from(n)),
                ("--speed", Some(n)) => a.speed = n.parse().unwrap_or(1).clamp(1, 16),
                ("--ads", Some(n)) => {
                    a.ads = match n.as_str() {
                        "offline" => StubNetwork::Offline,
                        "nofill" => StubNetwork::NoFill,
                        "hang" => StubNetwork::Hang,
                        _ => StubNetwork::Online,
                    }
                }
                ("--consent", Some(n)) => {
                    a.consent = Some(match n.as_str() {
                        "personal" => Consent::Personalized,
                        "general" => Consent::NonPersonalized,
                        _ => Consent::Unknown,
                    })
                }
                ("--lang", Some(n)) => a.lang = Some(if n == "ar" { Lang::Ar } else { Lang::En }),
                ("--size", Some(n)) => {
                    if let Some((w, h)) = n.split_once('x') {
                        if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) {
                            a.size = (w, h);
                        }
                    }
                }
                _ => {
                    used = false;
                    match v[i].as_str() {
                        "--autoplay" => a.autoplay = true,
                        "--continue" => a.cont = true,
                        _ => {}
                    }
                }
            }
            i += if used { 2 } else { 1 };
        }
        a
    }

    fn self_play(&self) -> bool {
        self.shot.is_some() || self.autoplay
    }
}

/// Analytics go to the log for now; an uploader can read `recent()` later.
struct LogSink;

impl AnalyticsSink for LogSink {
    fn send(&mut self, e: &AnalyticsEvent) {
        platform::log(&format!("[analytics] {}", e.to_line()));
    }
}

struct Popup {
    x: f32,
    y: f32,
    text: String,
    age: f32,
    big: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Play,
    NewGame,
    Pause,
    Resume,
    Restart,
    OpenSettings,
    CloseSettings,
    Home,
    ToggleSound,
    ToggleMusic,
    ToggleHaptics,
    CycleLang,
    ShowTutorial,
    WatchRevive,
    CloseAd,
    SetConsent(Consent),
    OpenConsent,
    ConsentBack,
    Quit,
}

struct App {
    args: Args,
    table: OrnamentTable,
    palette: Palette,
    game: Game,
    screen: Screen,
    profile: Profile,
    store: SaveStore,
    text: Text,
    sounds: Sounds,
    analytics: Analytics,
    lifecycle: Lifecycle,
    particles: Particles,
    squash: Squash,
    popups: Vec<Popup>,
    rng: fastrand::Rng,
    ptr: Pointer,
    /// A run is in memory that can be continued (paused or restored).
    run_live: bool,
    aiming: bool,
    flash: f32,
    banner: Option<(String, f32)>,
    slowmo: f32,
    bump: f32,
    merge_hint: f32,
    new_best: bool,
    over_at: f64,
    last_autosave: f64,
    last_total: u64,
    time: f32,
    debug: bool,
    frame: u32,
    ads: Box<dyn AdService>,
    /// Which ad is on screen (to know what its outcome means).
    ad_kind: Option<AdKind>,
    policy: AdPolicy,
    /// Game over with the revive still on offer: the run has not ended yet.
    revive_pending: bool,
    /// `revive_shown` was sent for this offer.
    revive_shown: bool,
    /// The player watched the rewarded ad in this run.
    watched_rewarded: bool,
    /// What to do once the interstitial on screen closes.
    after_ad: Option<Action>,
    backgrounded: bool,
    revived_at: f64,
}

pub async fn run(args: Args) {
    let started = get_time();
    prevent_quit();
    let table = OrnamentTable::builtin();
    let data = args.data.clone().or_else(|| {
        // Self-play must never touch the player's real saves.
        args.self_play().then(|| std::env::temp_dir().join("ornament-jar-selfplay"))
    });
    let store = SaveStore::new(platform::data_dir(data));
    let (mut profile, perr) = store.load_profile();
    if let Some(e) = perr {
        platform::log(&format!("profile unreadable ({e}); starting with defaults"));
    }
    if let Some(l) = args.lang {
        profile.lang = l;
    }
    if args.self_play() {
        match args.consent {
            Some(c) => profile.consent = c,
            None if profile.consent == Consent::Unknown && args.screen != "consent" => {
                profile.consent = Consent::NonPersonalized
            }
            None => {}
        }
    }
    if args.self_play() && matches!(args.screen.as_str(), "star" | "feature") {
        profile.tutorial_done = true; // a clean picture
    }
    let mut ads = StubAdService::new(args.ads);
    ads.set_consent(profile.consent);
    let mut policy = AdPolicy::new(profile.games_since_interstitial);
    if args.self_play() && args.screen == "interstitial" {
        policy.games_since_interstitial = policy.interstitial_every - 1;
    }
    let first_screen = if ADS && profile.consent == Consent::Unknown { Screen::Consent(None) } else { Screen::Home };
    let seed = (miniquad::date::now() * 1000.0) as u64;
    let mut game = Game::new(table.clone(), GameConfig::default(), seed);
    let run_live = match store.load_run(&table) {
        Ok(r) => match game.restore(&r) {
            Ok(()) => true,
            Err(e) => {
                platform::log(&format!("saved run rejected ({e}); clean game"));
                false
            }
        },
        Err(ornament_jar::save::SaveError::Missing) => false,
        Err(e) => {
            platform::log(&format!("saved run unreadable ({e}); clean game"));
            false
        }
    };
    let text = Text::new();
    let sounds = Sounds::load().await;
    for f in &sounds.failed {
        platform::log(&format!("sound failed to load: {f}"));
    }
    platform::log(&format!(
        "ready in {:.0} ms | saves in {} | saved run: {}",
        (get_time() - started) * 1000.0,
        store.dir().display(),
        if run_live { "restored" } else { "none" }
    ));
    let mut app = App {
        palette: Palette::new(&table),
        table,
        game,
        screen: first_screen,
        profile,
        store,
        text,
        sounds,
        analytics: Analytics::new(Box::new(LogSink)),
        lifecycle: Lifecycle::new(),
        particles: Particles::new(600),
        squash: Squash::default(),
        popups: Vec::new(),
        rng: fastrand::Rng::with_seed(seed ^ 0x5eed),
        ptr: Pointer::default(),
        run_live,
        aiming: false,
        flash: 0.0,
        banner: None,
        slowmo: 0.0,
        bump: 0.0,
        merge_hint: 0.0,
        new_best: false,
        over_at: 0.0,
        last_autosave: 0.0,
        last_total: 0,
        time: 0.0,
        debug: false,
        frame: 0,
        ads: Box::new(ads),
        ad_kind: None,
        policy,
        revive_pending: false,
        revive_shown: false,
        watched_rewarded: false,
        after_ad: None,
        backgrounded: false,
        revived_at: 0.0,
        args,
    };
    app.last_total = app.game.score.total();
    app.preload_ads();
    loop {
        if !app.frame_tick().await {
            break;
        }
        next_frame().await;
    }
}

impl App {
    fn lang(&self) -> Lang {
        self.profile.lang
    }

    fn t(&self, key: T) -> &'static str {
        tr(self.lang(), key)
    }

    fn set_screen(&mut self, ev: ScreenEvent) {
        if let Some(s) = self.screen.on(ev) {
            platform::log(&format!("screen: {:?} -> {:?} ({ev:?})", self.screen, s));
            self.screen = s;
            self.aiming = false;
        }
    }

    fn buzz(&self, ms: u32) {
        if self.profile.haptics {
            platform::vibrate(ms);
        }
    }

    fn play(&mut self, cue: Cue, volume: f32) {
        let on = self.profile.sound;
        self.sounds.play(cue, volume, on);
    }

    fn save_profile(&self) {
        if let Err(e) = self.store.save_profile(&self.profile) {
            platform::log(&format!("could not save profile: {e}"));
        }
    }

    /// Saves the run in progress, if there is one.
    fn save_run(&mut self) {
        if self.run_live && self.game.state() == GameState::Playing {
            match self.store.save_run(&self.game.snapshot()) {
                Ok(()) => self.last_autosave = get_time(),
                Err(e) => platform::log(&format!("could not save run: {e}")),
            }
        }
    }

    fn end_run(&mut self, reason: &'static str) {
        if self.run_live {
            self.analytics.track(AnalyticsEvent::RunEnd {
                score: self.game.score.total(),
                max_level: self.game.score.max_level(),
                duration: self.game.time(),
                reason,
            });
        }
        self.run_live = false;
    }

    fn new_run(&mut self) {
        let seed = self.rng.u64(..);
        self.game = Game::new(self.table.clone(), GameConfig::default(), seed);
        self.store.clear_run();
        self.particles.clear();
        self.squash.clear();
        self.popups.clear();
        self.banner = None;
        self.flash = 0.0;
        self.slowmo = 0.0;
        self.new_best = false;
        self.last_total = 0;
        self.run_live = true;
        self.watched_rewarded = false;
        self.revive_pending = false;
        self.analytics.track(AnalyticsEvent::RunStart);
        self.preload_ads();
    }

    // ---- ads ------------------------------------------------------------

    fn ad_showing(&self) -> bool {
        self.ads.showing().is_some()
    }

    fn request_ad(&mut self, kind: AdKind) {
        if matches!(self.ads.load_state(kind), AdLoad::Idle | AdLoad::Failed(_)) {
            self.ads.request(kind);
        }
    }

    /// Starts loading the ads the next moments may need. Called at a few
    /// moments (run start, game over, consent), never every frame, so a
    /// failing network is not hammered.
    fn preload_ads(&mut self) {
        if !ADS || self.profile.consent == Consent::Unknown {
            return;
        }
        if self.run_live && self.policy.can_offer_revive(self.game.revive_used()) {
            self.request_ad(AdKind::Rewarded);
        }
        if self.policy.interstitial_soon() {
            self.request_ad(AdKind::Interstitial);
        }
    }

    /// The run has ended for good (no revive taken).
    fn finish_run(&mut self, reason: &'static str) {
        self.revive_pending = false;
        self.profile.games_over += 1;
        self.end_run(reason);
        self.policy.on_run_ended();
        self.profile.games_since_interstitial = self.policy.games_since_interstitial;
        self.save_profile();
        self.preload_ads();
    }

    /// Leaving the game-over screen. The revive offer lapses; an
    /// interstitial plays first if one is due and ready (never waited for).
    fn leave_game_over(&mut self, next: Action) {
        if self.revive_pending {
            self.finish_run("overflow");
        }
        let due = ADS && self.policy.interstitial_due(false, self.watched_rewarded);
        if due && self.ads.load_state(AdKind::Interstitial) == AdLoad::Ready && self.ads.show(AdKind::Interstitial).is_ok() {
            self.ad_kind = Some(AdKind::Interstitial);
            self.policy.on_interstitial_shown();
            self.profile.games_since_interstitial = 0;
            self.save_profile();
            platform::log("ad: interstitial shown");
            self.after_ad = Some(next);
            return;
        }
        if due {
            platform::log(&format!("ad: interstitial due but not ready ({:?}); skipped", self.ads.load_state(AdKind::Interstitial)));
        }
        self.leave_to(next);
    }

    fn leave_to(&mut self, next: Action) {
        match next {
            Action::Restart => {
                self.new_run();
                self.set_screen(ScreenEvent::Restart);
            }
            _ => self.set_screen(ScreenEvent::GoHome),
        }
    }

    fn on_ad_outcome(&mut self, outcome: AdOutcome) {
        let kind = self.ad_kind.take();
        platform::log(&format!("ad: {kind:?} ended: {outcome:?}"));
        match (kind, outcome) {
            (_, AdOutcome::Rewarded) => {
                if let Some(removed) = self.game.revive() {
                    self.analytics.track(AnalyticsEvent::ReviveUsed);
                    self.watched_rewarded = true;
                    self.revive_pending = false;
                    platform::log(&format!("revive: {removed} ornaments cleared"));
                    self.set_screen(ScreenEvent::Revive);
                    self.revived_at = get_time();
                    self.play(Cue::Revive, 0.8);
                    self.save_run();
                }
            }
            (Some(AdKind::Rewarded), AdOutcome::Closed) => {
                // Closed early: no reward. Load another so they can try again.
                self.request_ad(AdKind::Rewarded);
            }
            (_, AdOutcome::Closed) => {
                if let Some(next) = self.after_ad.take() {
                    self.leave_to(next);
                }
            }
        }
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::Play => {
                if !self.run_live {
                    self.new_run();
                } else {
                    self.preload_ads();
                }
                self.set_screen(ScreenEvent::Play);
            }
            Action::NewGame => {
                self.end_run("abandoned");
                self.new_run();
                self.set_screen(ScreenEvent::Play);
            }
            Action::Pause => {
                self.set_screen(ScreenEvent::Pause);
                self.save_run();
            }
            Action::Resume => self.set_screen(ScreenEvent::Resume),
            Action::Restart if self.screen == Screen::GameOver => self.leave_game_over(Action::Restart),
            Action::Restart => {
                if self.screen == Screen::Paused {
                    self.end_run("restart");
                }
                self.new_run();
                self.set_screen(ScreenEvent::Restart);
            }
            Action::OpenSettings => self.set_screen(ScreenEvent::OpenSettings),
            Action::CloseSettings => self.set_screen(ScreenEvent::CloseSettings),
            Action::Home if self.screen == Screen::GameOver => self.leave_game_over(Action::Home),
            Action::Home => {
                self.save_run();
                self.set_screen(ScreenEvent::GoHome);
            }
            Action::WatchRevive => {
                if self.ads.show(AdKind::Rewarded).is_ok() {
                    self.ad_kind = Some(AdKind::Rewarded);
                    platform::log("ad: rewarded shown");
                } else {
                    self.request_ad(AdKind::Rewarded);
                }
            }
            Action::CloseAd => self.ads.close(),
            Action::SetConsent(c) => {
                self.profile.consent = c;
                self.ads.set_consent(c);
                self.save_profile();
                platform::log(&format!("consent: {c:?}"));
                self.set_screen(ScreenEvent::ConsentDone);
                self.preload_ads();
            }
            Action::OpenConsent => self.set_screen(ScreenEvent::OpenConsent),
            Action::ConsentBack => self.set_screen(ScreenEvent::ConsentDone),
            Action::ToggleSound => {
                self.profile.sound = !self.profile.sound;
                self.save_profile();
            }
            Action::ToggleMusic => {
                self.profile.music = !self.profile.music;
                self.save_profile();
            }
            Action::ToggleHaptics => {
                self.profile.haptics = !self.profile.haptics;
                self.save_profile();
                self.buzz(30); // so the player feels it switch on
            }
            Action::CycleLang => {
                self.profile.lang = match self.profile.lang {
                    Lang::En => Lang::Ar,
                    Lang::Ar => Lang::En,
                };
                self.save_profile();
            }
            Action::ShowTutorial => {
                self.profile.tutorial_done = false;
                self.save_profile();
            }
            Action::Quit => {}
        }
    }

    /// Back button (Android) / Escape (desktop).
    fn back_action(&self) -> Option<Action> {
        match self.screen {
            Screen::Playing => Some(Action::Pause),
            Screen::Paused => Some(Action::Resume),
            Screen::Settings(_) => Some(Action::CloseSettings),
            Screen::GameOver => Some(Action::Home),
            Screen::Home => Some(Action::Quit),
            // The first-launch question must be answered.
            Screen::Consent(None) => None,
            Screen::Consent(Some(_)) => Some(Action::ConsentBack),
        }
    }

    /// One frame. Returns false to exit.
    async fn frame_tick(&mut self) -> bool {
        self.frame += 1;
        let dt = get_frame_time().min(0.1);
        self.time += dt;
        let layout = Layout::compute();
        self.ptr = Pointer::read(&self.ptr);

        // ---- lifecycle ----------------------------------------------------
        let (bg, fg) = self.lifecycle.poll();
        if bg {
            platform::log("app went to the background");
            if self.screen == Screen::Playing {
                self.set_screen(ScreenEvent::Background);
            }
            self.save_run();
            self.save_profile();
            self.backgrounded = true;
        }
        if fg {
            platform::log("app came back");
            self.backgrounded = false;
        }
        if is_quit_requested() {
            if self.revive_pending {
                self.finish_run("overflow");
            }
            self.save_run();
            self.save_profile();
            platform::log("quit: saved");
            return false;
        }

        // ---- keys -----------------------------------------------------------
        let mut action: Option<Action> = None;
        if is_key_pressed(KeyCode::F3) {
            self.debug = !self.debug;
        }
        if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Back) {
            action = if self.ad_showing() {
                // Back skips a rewarded ad (no reward) or closes an
                // interstitial once it may be closed.
                let can = self.ads.showing() == Some(AdKind::Rewarded) || self.ads.time_left() <= 0.0;
                can.then_some(Action::CloseAd)
            } else {
                self.back_action()
            };
        }
        if is_key_pressed(KeyCode::B) && self.screen == Screen::Playing {
            fill_for_benchmark(&mut self.game);
        }

        // ---- gameplay input ---------------------------------------------
        if self.screen == Screen::Playing {
            if self.args.self_play() {
                if self.game.can_drop() && !matches!(self.args.screen.as_str(), "tutorial" | "star") {
                    self.game.aim(self.rng.f32() * JAR_W);
                    self.game.drop_current();
                }
            } else {
                self.gameplay_input(&layout, dt, &mut action);
            }
        }

        // ---- simulate -----------------------------------------------------
        if self.screen.simulates() {
            let scale = if self.slowmo > 0.0 { 0.35 } else { 1.0 };
            let reps = if self.args.self_play() { self.args.speed } else { 1 };
            for _ in 0..reps {
                self.game.update(dt * scale);
            }
        } else {
            self.game.score.tick_display(dt);
        }
        self.handle_events();
        self.update_feel(dt);
        if !self.backgrounded {
            if let Some(outcome) = self.ads.update(dt) {
                self.on_ad_outcome(outcome);
            }
        }
        if self.screen == Screen::GameOver
            && self.revive_pending
            && !self.revive_shown
            && self.ads.load_state(AdKind::Rewarded) == AdLoad::Ready
        {
            self.revive_shown = true;
            self.analytics.track(AnalyticsEvent::ReviveShown);
        }

        // ---- draw ---------------------------------------------------------
        if self.args.screen == "feature" {
            return self.feature_graphic().await;
        }
        self.palette.update(layout.scale);
        clear_background(col(theme::PINE));
        render::draw_backdrop(self.time);
        let in_run = matches!(
            self.screen,
            Screen::Playing | Screen::Paused | Screen::GameOver | Screen::Settings(Back::Paused) | Screen::Consent(Some(Back::Paused))
        );
        if in_run || (self.screen != Screen::Settings(Back::Home) && self.run_live) || self.screen == Screen::Home {
            render::draw_jar(&layout, &self.game, self.time);
            if in_run || self.run_live {
                render::draw_ornaments(&layout, &self.game, &self.palette, &self.squash);
            }
            render::draw_particles(&layout, &self.particles, self.time);
        }
        if self.screen == Screen::Playing {
            render::draw_aim(&layout, &self.game, &self.palette);
            self.draw_tutorial(&layout);
        }
        self.draw_popups(&layout);
        if in_run {
            let labels = (self.t(T::Score), self.t(T::Best), self.t(T::Next));
            let best = self.profile.best_score.max(self.game.score.displayed());
            let rtl = i18n::is_rtl(self.lang());
            render::draw_hud(&layout, &self.game, &self.palette, &mut self.text, labels, best, rtl, self.bump);
        }
        self.draw_moment();

        let menu_action = if self.ad_showing() { self.draw_ad() } else { self.draw_menu(&layout) };
        action = action.or(menu_action);

        if self.debug {
            let s = format!(
                "fps {}  ornaments {}  bodies {}  particles {}  t {:.1}s  {:?}",
                get_fps(),
                self.game.ornament_count(),
                self.game.bodies_created(),
                self.particles.len(),
                self.game.time(),
                self.screen
            );
            draw_text(&s, 8.0, screen_height() - 8.0, 18.0, col(theme::SNOW));
        }

        // ---- self-play script (screenshots) -------------------------------
        if self.args.self_play() {
            if let Some(a) = self.script_action() {
                action = Some(a);
            }
        }

        if let Some(a) = action {
            if a == Action::Quit {
                if self.revive_pending {
                    self.finish_run("overflow");
                }
                self.save_run();
                self.save_profile();
                platform::log("quit from home: saved");
                return false;
            }
            self.apply(a);
        }

        // Autosave every few seconds of play, so a crash or a kill in the
        // background loses little.
        if self.screen == Screen::Playing && get_time() - self.last_autosave > 4.0 {
            self.save_run();
        }

        let music_on = self.profile.music && !self.ad_showing() && !self.backgrounded;
        self.sounds.update(music_on).await;

        if let Some(path) = self.args.shot.clone() {
            if self.shot_due() {
                let mut img = get_screen_data();
                for px in img.bytes.chunks_exact_mut(4) {
                    px[3] = 255;
                }
                if let Some(dir) = std::path::Path::new(&path).parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                img.export_png(&path);
                self.save_run();
                self.save_profile();
                println!(
                    "shot saved: {path} | screen {:?} | frames {} | ornaments {} | merges {} | score {} | best {} | music ready {} | particles {}",
                    self.screen,
                    self.frame,
                    self.game.ornament_count(),
                    self.game.merges_total(),
                    self.game.score.total(),
                    self.profile.best_score,
                    self.sounds.music_ready(),
                    self.particles.len(),
                );
                return false;
            }
        }
        true
    }

    fn gameplay_input(&mut self, layout: &Layout, dt: f32, action: &mut Option<Action>) {
        let pause = layout.pause_button();
        if self.ptr.pressed && !pause.contains(self.ptr.pos) {
            self.aiming = true;
        }
        if self.aiming {
            self.game.aim(layout.to_physics_x(self.ptr.pos.x));
        }
        if self.ptr.released && self.aiming {
            self.aiming = false;
            self.game.drop_current();
        }
        if self.ptr.clicked(pause) {
            *action = Some(Action::Pause);
        }
        let kx = (is_key_down(KeyCode::Right) as i32 - is_key_down(KeyCode::Left) as i32) as f32;
        if kx != 0.0 {
            self.game.aim(self.game.aim_x() + kx * 12.0 * dt);
        }
        if is_key_pressed(KeyCode::Space) {
            self.game.drop_current();
        }
    }

    fn handle_events(&mut self) {
        let events: Vec<GameEvent> = self.game.drain_events().collect();
        let max = self.table.max_level();
        for ev in events {
            match ev {
                GameEvent::Dropped { .. } => {
                    self.play(Cue::Drop, 0.6);
                    if !self.profile.tutorial_done {
                        self.profile.tutorial_done = true;
                        self.merge_hint = 4.5;
                        self.save_profile();
                    }
                }
                GameEvent::Landed { id, strength, .. } => {
                    self.squash.hit(id, strength);
                    if strength > 0.15 {
                        let weight = self.game.ornament(id).map_or(0, |o| (o.level / 3).min(2));
                        self.play(Cue::Land(weight), 0.25 + 0.5 * strength);
                    }
                }
                GameEvent::Merged { level, x, y, points } => {
                    let color = self.palette.rgb(level);
                    let n = 10 + 3 * level as usize;
                    self.particles.burst(&mut self.rng, x, y, n, 4.0 + 0.6 * level as f32, 0.12, color, Shape::Dot);
                    self.particles.burst(&mut self.rng, x, y, 1, 0.0, 0.3 + 0.05 * level as f32, color, Shape::Ring);
                    self.play(Cue::Merge(level), 0.7);
                    if points > 0 {
                        self.popups.push(Popup { x, y, text: format!("+{points}"), age: 0.0, big: false });
                    }
                    if level >= 5 {
                        self.buzz(20 + 15 * (level as u32 - 5));
                    }
                    if level == max {
                        self.golden_star(x, y);
                    }
                }
                GameEvent::TopMerge { x, y, points } => {
                    let (gold, snow) = (theme::rgb(theme::GOLD), theme::rgb(theme::SNOW));
                    self.particles.burst(&mut self.rng, x, y, 60, 18.0, 0.24, gold, Shape::Star);
                    self.particles.burst(&mut self.rng, x, y, 40, 14.0, 0.2, snow, Shape::Star);
                    self.particles.burst(&mut self.rng, x, y, 3, 0.0, 1.2, gold, Shape::Ring);
                    self.flash = 1.0;
                    self.slowmo = 0.6;
                    let label = format!("{} +{points}", self.t(T::Star));
                    self.popups.push(Popup { x, y, text: label, age: 0.0, big: true });
                    self.play(Cue::TopMerge, 0.9);
                    self.buzz(150);
                }
                GameEvent::GameOver { score, .. } => {
                    // The best score is kept at once, whatever happens next.
                    self.new_best = self.profile.record_score(score);
                    self.save_profile();
                    self.store.clear_run();
                    self.over_at = get_time();
                    self.play(Cue::GameOver, 0.8);
                    self.buzz(90);
                    self.set_screen(ScreenEvent::Overflowed);
                    let can_revive = ADS
                        && self.profile.consent != Consent::Unknown
                        && self.policy.can_offer_revive(self.game.revive_used());
                    if can_revive {
                        // The run ends when the player turns the offer down.
                        self.revive_pending = true;
                        self.revive_shown = false;
                        self.request_ad(AdKind::Rewarded);
                    } else {
                        self.finish_run("overflow");
                    }
                }
                GameEvent::Cleared { level, x, y } => {
                    let color = self.palette.rgb(level);
                    self.particles.burst(&mut self.rng, x, y, 8, 5.0, 0.14, color, Shape::Dot);
                    self.particles.burst(&mut self.rng, x, y, 4, 4.0, 0.12, theme::rgb(theme::SNOW), Shape::Star);
                }
                GameEvent::Revived { .. } => {}
            }
        }
        let total = self.game.score.total();
        if total > self.last_total {
            self.bump = 1.0;
        }
        self.last_total = total;
    }

    /// The golden star: the top ornament was just made.
    fn golden_star(&mut self, x: f32, y: f32) {
        let (gold, snow) = (theme::rgb(theme::GOLD), theme::rgb(theme::SNOW));
        // Snow-white stars too: gold alone vanishes against the gold star.
        self.particles.burst(&mut self.rng, x, y, 40, 16.0, 0.22, gold, Shape::Star);
        self.particles.burst(&mut self.rng, x, y, 30, 13.0, 0.18, snow, Shape::Star);
        self.particles.burst(&mut self.rng, x, y, 2, 0.0, 1.0, gold, Shape::Ring);
        self.flash = 0.8;
        self.slowmo = 0.7;
        self.banner = Some((self.t(T::GoldenStar).to_owned(), 0.0));
        self.play(Cue::GoldenStar, 0.9);
        self.buzz(120);
    }

    fn update_feel(&mut self, dt: f32) {
        let sim = self.screen.simulates();
        if sim {
            self.particles.update(dt, 9.0);
            self.squash.update(dt);
        }
        for p in &mut self.popups {
            p.age += dt;
        }
        self.popups.retain(|p| p.age < if p.big { 1.6 } else { 0.8 });
        self.flash = (self.flash - dt * 2.5).max(0.0);
        self.slowmo = (self.slowmo - dt).max(0.0);
        self.bump = (self.bump - dt * 5.0).max(0.0);
        self.merge_hint = (self.merge_hint - dt).max(0.0);
        if let Some((_, age)) = &mut self.banner {
            *age += dt;
            if *age > 2.2 {
                self.banner = None;
            }
        }
    }

    fn draw_popups(&mut self, l: &Layout) {
        for p in &self.popups {
            let c = l.to_screen(p.x, p.y);
            let life = if p.big { 1.6 } else { 0.8 };
            let size = if p.big { 40.0 } else { 26.0 } * (l.scale / 40.0).clamp(0.7, 2.0);
            let a = 1.0 - p.age / life;
            let color = with_alpha(col(if p.big { theme::GOLD } else { theme::SNOW }), a);
            self.text.draw(&p.text, c.x, c.y - p.age * 60.0, size, Align::Center, color);
        }
    }

    fn draw_moment(&mut self) {
        let (w, h) = (screen_width(), screen_height());
        if self.flash > 0.0 {
            draw_rectangle(0.0, 0.0, w, h, with_alpha(col(theme::GOLD), 0.35 * self.flash));
        }
        if let Some((label, age)) = &self.banner {
            let pop = if *age < 0.25 { 0.6 + 0.4 * (age / 0.25) + 0.15 * (age / 0.25 * std::f32::consts::PI).sin() } else { 1.0 };
            let a = if *age > 1.7 { (2.2 - age) / 0.5 } else { 1.0 };
            let size = (w / 9.0).clamp(28.0, 80.0) * pop;
            let y = h * 0.3;
            self.text.draw(label, w / 2.0 + 2.0, y + 3.0, size, Align::Center, with_alpha(col(theme::PINE), 0.6 * a));
            self.text.draw(label, w / 2.0, y, size, Align::Center, with_alpha(col(theme::GOLD), a));
        }
    }

    /// The one-gesture tutorial: a finger sweeping along the aim line until
    /// the first drop, then a line about merging.
    fn draw_tutorial(&mut self, l: &Layout) {
        let w = screen_width();
        let size = (w / 20.0).clamp(15.0, 30.0);
        let y_text = l.to_screen(0.0, 15.0 * 0.62).y;
        if !self.profile.tutorial_done {
            let sweep = (self.time * 1.6).sin();
            let x = l.to_screen(JAR_W / 2.0 + sweep * JAR_W * 0.3, 0.0).x;
            let y = l.to_screen(0.0, self.game.current_spawn_y()).y + l.scale * 1.6;
            let r = l.scale * 0.45;
            draw_circle(x, y, r * 1.5, with_alpha(col(theme::SNOW), 0.15));
            draw_circle(x, y, r, with_alpha(col(theme::SNOW), 0.85));
            let arrow = l.scale * 1.2;
            let ac = with_alpha(col(theme::SNOW), 0.6);
            draw_line(x - arrow * 2.0, y, x - r * 1.8, y, 2.0, ac);
            draw_line(x + r * 1.8, y, x + arrow * 2.0, y, 2.0, ac);
            let msg = self.t(T::TutorialAim);
            let s = self.text.fit(msg, size, w * 0.86);
            self.text.draw(msg, w / 2.0, y_text, s, Align::Center, col(theme::SNOW));
        } else if self.merge_hint > 0.0 {
            let a = (self.merge_hint / 0.6).min(1.0);
            let msg = self.t(T::TutorialMerge);
            let s = self.text.fit(msg, size, w * 0.86);
            self.text.draw(msg, w / 2.0, y_text, s, Align::Center, with_alpha(col(theme::SNOW), a));
        }
    }

    /// Menus for the non-playing screens. Returns what was tapped.
    fn draw_menu(&mut self, l: &Layout) -> Option<Action> {
        let (w, h) = (screen_width(), screen_height());
        let bw = (w * 0.74).min(h * 0.5);
        let bh = (h * 0.072).clamp(46.0, 96.0);
        let gap = bh * 0.28;
        let x = (w - bw) / 2.0;
        let title_size = (w / 10.0).clamp(26.0, 72.0);
        let lang = self.lang();
        let rtl = i18n::is_rtl(lang);
        let screen = self.screen;
        let run_live = self.run_live;
        let best = self.profile.best_score;
        let score = self.game.score.total();
        let new_best = self.new_best;
        let profile = self.profile.clone();
        let over_ready = get_time() - self.over_at > 0.6;
        let revive = self.revive_pending.then(|| self.ads.load_state(AdKind::Rewarded));
        let _ = l;

        let y_after = |start: f32, n: usize| start + n as f32 * (bh + gap);
        // A panel behind a menu, from `top` to just below the last button.
        let panel = |top: f32, bottom: f32| {
            let pad = bh * 0.45;
            let r = Rect::new(x - pad, top - pad, bw + 2.0 * pad, bottom - gap - top + 2.0 * pad);
            ui::rounded_rect(r, bh * 0.4, with_alpha(col(theme::SNOW), 0.12));
            let inner = Rect::new(r.x + 1.5, r.y + 1.5, r.w - 3.0, r.h - 3.0);
            ui::rounded_rect(inner, bh * 0.4 - 1.5, with_alpha(col(theme::PINE), 0.94));
        };
        let mut ui = Ui { ptr: self.ptr, text: &mut self.text, rtl, clicked_any: false };
        let tr = |k| tr(lang, k);
        let fit_w = w * 0.88;
        let mut act = None;
        let mut y;
        let next_rect = |y: &mut f32| {
            let r = Rect::new(x, *y, bw, bh);
            *y += bh + gap;
            r
        };
        match screen {
            Screen::Playing => {}
            Screen::Home => {
                render::scrim(0.7);
                let ts = ui.text.fit(tr(T::Title), title_size * 1.15, fit_w);
                ui.text.draw(tr(T::Title), w / 2.0, h * 0.12, ts, Align::Center, col(theme::GOLD));
                if best > 0 {
                    let s = format!("{} {best}", tr(T::Best));
                    ui.text.draw(&s, w / 2.0, h * 0.19, title_size * 0.45, Align::Center, col(theme::SNOW_DIM));
                }
                y = h * 0.4;
                if run_live {
                    if ui.button(next_rect(&mut y), tr(T::Continue), Style::Primary) {
                        act = Some(Action::Play);
                    }
                    if ui.button(next_rect(&mut y), tr(T::NewGame), Style::Secondary) {
                        act = Some(Action::NewGame);
                    }
                } else if ui.button(next_rect(&mut y), tr(T::Play), Style::Primary) {
                    act = Some(Action::Play);
                }
                if ui.button(next_rect(&mut y), tr(T::Settings), Style::Secondary) {
                    act = Some(Action::OpenSettings);
                }
            }
            Screen::Paused => {
                render::scrim(0.6);
                panel(h * 0.24, y_after(h * 0.38, 4));
                let ts = ui.text.fit(tr(T::Paused), title_size, bw);
                ui.text.draw(tr(T::Paused), w / 2.0, h * 0.30, ts, Align::Center, col(theme::SNOW));
                y = h * 0.38;
                if ui.button(next_rect(&mut y), tr(T::Resume), Style::Primary) {
                    act = Some(Action::Resume);
                }
                if ui.button(next_rect(&mut y), tr(T::Restart), Style::Secondary) {
                    act = Some(Action::Restart);
                }
                if ui.button(next_rect(&mut y), tr(T::Settings), Style::Secondary) {
                    act = Some(Action::OpenSettings);
                }
                if ui.button(next_rect(&mut y), tr(T::Home), Style::Secondary) {
                    act = Some(Action::Home);
                }
            }
            Screen::GameOver => {
                render::scrim(0.6);
                let rows = if revive.is_some() { 3 } else { 2 };
                panel(h * 0.20, y_after(h * 0.52, rows));
                let ts = ui.text.fit(tr(T::Overflowed), title_size, bw);
                ui.text.draw(tr(T::Overflowed), w / 2.0, h * 0.26, ts, Align::Center, col(theme::CRANBERRY));
                ui.text.draw(&score.to_string(), w / 2.0, h * 0.36, title_size * 1.4, Align::Center, col(theme::GOLD));
                let line = if new_best { tr(T::NewBest).to_owned() } else { format!("{} {best}", tr(T::Best)) };
                let c = if new_best { col(theme::GOLD) } else { col(theme::SNOW_DIM) };
                ui.text.draw(&line, w / 2.0, h * 0.44, title_size * 0.5, Align::Center, c);
                y = h * 0.52;
                // The rewarded revive, if this run still has it. It never
                // waits for an ad: loading shows a dimmed button, no ad a
                // short note, and the other choices work all along.
                let mut again_style = Style::Primary;
                match revive {
                    Some(AdLoad::Ready) => {
                        if ui.button(next_rect(&mut y), tr(T::ReviveWatch), Style::Primary) && over_ready {
                            act = Some(Action::WatchRevive);
                        }
                        again_style = Style::Secondary;
                    }
                    Some(AdLoad::Loading) => ui.disabled(next_rect(&mut y), tr(T::ReviveLoading)),
                    Some(_) => {
                        let r = next_rect(&mut y);
                        let size = ui.text.fit(tr(T::ReviveNone), bh * 0.34, bw);
                        ui.text.draw(tr(T::ReviveNone), w / 2.0, r.y + r.h / 2.0, size, Align::Center, col(theme::SNOW_DIM));
                    }
                    None => {}
                }
                // Ignore taps for a moment so the tap that ended the run does
                // not also skip the screen.
                let r1 = next_rect(&mut y);
                let r2 = next_rect(&mut y);
                if ui.button(r1, tr(T::PlayAgain), again_style) && over_ready {
                    act = Some(Action::Restart);
                }
                if ui.button(r2, tr(T::Home), Style::Secondary) && over_ready {
                    act = Some(Action::Home);
                }
            }
            Screen::Settings(_) => {
                render::scrim(if screen == Screen::Settings(Back::Home) { 0.6 } else { 0.8 });
                let ts = ui.text.fit(tr(T::Settings), title_size, fit_w);
                ui.text.draw(tr(T::Settings), w / 2.0, h * 0.14, ts, Align::Center, col(theme::SNOW));
                y = h * 0.23;
                let (on, off) = (tr(T::On), tr(T::Off));
                if ui.toggle_row(next_rect(&mut y), tr(T::Sound), profile.sound, on, off) {
                    act = Some(Action::ToggleSound);
                }
                if ui.toggle_row(next_rect(&mut y), tr(T::Music), profile.music, on, off) {
                    act = Some(Action::ToggleMusic);
                }
                if ui.toggle_row(next_rect(&mut y), tr(T::Haptics), profile.haptics, on, off) {
                    act = Some(Action::ToggleHaptics);
                }
                // The language row names the other language in its own
                // script, so a player who cannot read the current one finds it.
                let other = match lang {
                    Lang::En => tr_other(Lang::Ar),
                    Lang::Ar => tr_other(Lang::En),
                };
                let value = format!("{}  ⇄  {}", ornament_jar::i18n::tr(lang, T::LangName), other);
                if ui.value_row(next_rect(&mut y), tr(T::Language), &value) {
                    act = Some(Action::CycleLang);
                }
                if ADS {
                    let ads = if profile.consent == Consent::Personalized { tr(T::AdsPersonal) } else { tr(T::AdsGeneral) };
                    if ui.value_row(next_rect(&mut y), tr(T::Ads), ads) {
                        act = Some(Action::OpenConsent);
                    }
                }
                if ui.button(next_rect(&mut y), tr(T::ShowTutorial), Style::Secondary) {
                    act = Some(Action::ShowTutorial);
                }
                if ui.button(next_rect(&mut y), tr(T::Back), Style::Primary) {
                    act = Some(Action::CloseSettings);
                }
            }
            Screen::Consent(from) => {
                render::scrim(0.85);
                let ts = ui.text.fit(tr(T::ConsentTitle), title_size * 0.8, fit_w);
                ui.text.draw(tr(T::ConsentTitle), w / 2.0, h * 0.13, ts, Align::Center, col(theme::GOLD));
                let size = (w / 23.0).clamp(14.0, 26.0);
                let tw = (w * 0.84).min(bw * 1.15);
                let tx = (w - tw) / 2.0;
                let lines = ui.text.wrap(tr(T::ConsentBody), size, tw);
                let mut ly = h * 0.2 + size;
                for line in &lines {
                    let (lx, align) = if rtl { (tx + tw, Align::Right) } else { (tx, Align::Left) };
                    ui.text.draw(line, lx, ly, size, align, col(theme::SNOW));
                    ly += size * 1.5;
                }
                // Both answers look the same: neither is pushed.
                y = (ly + size).max(h * 0.5);
                let current = profile.consent;
                let mark = |c: Consent, label: &str| {
                    if from.is_some() && current == c { format!("✓ {label}") } else { label.to_owned() }
                };
                let (la, lb) = (mark(Consent::Personalized, tr(T::ConsentPersonal)), mark(Consent::NonPersonalized, tr(T::ConsentGeneral)));
                // Same type size for both labels too.
                let same = ui.text.fit(&la, bh * 0.42, bw * 0.86).min(ui.text.fit(&lb, bh * 0.42, bw * 0.86));
                if ui.button_sized(next_rect(&mut y), &la, Style::Secondary, Some(same)) {
                    act = Some(Action::SetConsent(Consent::Personalized));
                }
                if ui.button_sized(next_rect(&mut y), &lb, Style::Secondary, Some(same)) {
                    act = Some(Action::SetConsent(Consent::NonPersonalized));
                }
                if from.is_some() {
                    y += gap;
                    if ui.button(next_rect(&mut y), tr(T::Back), Style::Primary) {
                        act = Some(Action::ConsentBack);
                    }
                }
            }
        }
        if ui.clicked_any {
            let on = self.profile.sound;
            self.sounds.play(Cue::Click, 0.5, on);
        }
        act
    }

    /// The stub's stand-in for an ad: a full-screen card with a countdown.
    /// A real ad SDK draws its own screen instead.
    fn draw_ad(&mut self) -> Option<Action> {
        let kind = self.ads.showing()?;
        let left = self.ads.time_left();
        let (w, h) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, w, h, col(0x06120f));
        let lang = self.lang();
        let rtl = i18n::is_rtl(lang);
        let tr = |k| tr(lang, k);
        let bw = (w * 0.74).min(h * 0.5);
        let bh = (h * 0.072).clamp(46.0, 96.0);
        let x = (w - bw) / 2.0;
        let mut ui = Ui { ptr: self.ptr, text: &mut self.text, rtl, clicked_any: false };
        ui.text.draw(tr(T::AdLabel), w / 2.0, h * 0.07, (w / 26.0).clamp(13.0, 22.0), Align::Center, col(theme::SNOW_DIM));
        let card = Rect::new(w * 0.08, h * 0.12, w * 0.84, h * 0.52);
        ui::rounded_rect(card, bh * 0.4, with_alpha(col(theme::SNOW), 0.18));
        let inner = Rect::new(card.x + 1.5, card.y + 1.5, card.w - 3.0, card.h - 3.0);
        ui::rounded_rect(inner, bh * 0.4 - 1.5, col(theme::PANEL));
        let size = (w / 22.0).clamp(14.0, 26.0);
        let mut ly = card.y + card.h * 0.3;
        for line in ui.text.wrap(tr(T::AdTest), size, card.w * 0.8) {
            ui.text.draw(&line, w / 2.0, ly, size, Align::Center, col(theme::SNOW));
            ly += size * 1.5;
        }
        let n = left.ceil() as u32;
        if left > 0.0 {
            ui.text.draw(&n.to_string(), w / 2.0, card.y + card.h * 0.72, size * 3.0, Align::Center, col(theme::GOLD));
        }
        let r = Rect::new(x, h * 0.76, bw, bh);
        let mut act = None;
        match (kind, left > 0.0) {
            (AdKind::Rewarded, true) => {
                let s = format!("{} {n}", tr(T::AdReward));
                ui.text.draw(&s, w / 2.0, h * 0.70, size, Align::Center, col(theme::SNOW_DIM));
                if ui.button(r, tr(T::AdSkip), Style::Secondary) {
                    act = Some(Action::CloseAd);
                }
            }
            (AdKind::Interstitial, true) => ui.disabled(r, &format!("{} ({n})", tr(T::AdClose))),
            (_, false) => {
                if ui.button(r, tr(T::AdClose), Style::Primary) {
                    act = Some(Action::CloseAd);
                }
            }
        }
        act
    }

    /// The store's feature graphic (`--screen feature --size 1024x500`):
    /// the title beside a cluster of ornaments.
    async fn feature_graphic(&mut self) -> bool {
        let (w, h) = (screen_width(), screen_height());
        let s = h / 9.0; // pixels per physics unit
        self.palette.update(s);
        clear_background(col(theme::PINE));
        render::draw_backdrop(self.time + 40.0);
        let lang = self.lang();
        let rtl = i18n::is_rtl(lang);
        // (level, x, y) in fractions of the canvas; drawn back to front
        let cluster: [(u8, f32, f32); 7] = [
            (6, 0.80, 0.22),
            (5, 0.61, 0.80),
            (2, 0.97, 0.80),
            (3, 0.70, 0.46),
            (1, 0.93, 0.47),
            (0, 0.57, 0.36),
            (8, 0.83, 0.64),
        ];
        for (level, fx, fy) in cluster {
            let fx = if rtl { 1.0 - fx } else { fx };
            let r = self.game.radius_of(level) * s;
            let c = vec2(fx * w, fy * h);
            draw_circle(c.x, c.y + r * 0.12, r * 1.02, Color::new(0.0, 0.03, 0.02, 0.3));
            render::draw_ornament(&self.palette, c, r, (level as f32 * 0.7).sin() * 0.3, level, 1.0, (1.0, 1.0));
        }
        let title = tr(lang, T::Title);
        let tag = tr(lang, T::Tagline);
        let (tx, align) = if rtl { (w * 0.94, Align::Right) } else { (w * 0.06, Align::Left) };
        let ts = self.text.fit(title, h * 0.2, w * 0.46);
        self.text.draw(title, tx + 3.0, h * 0.42 + 4.0, ts, align, with_alpha(col(0x05100d), 0.7));
        self.text.draw(title, tx, h * 0.42, ts, align, col(theme::GOLD));
        let gs = self.text.fit(tag, h * 0.075, w * 0.46);
        self.text.draw(tag, tx, h * 0.6, gs, align, col(theme::SNOW));
        if self.frame >= self.args.frames && self.palette.art_ready() {
            if let Some(path) = self.args.shot.clone() {
                let mut img = get_screen_data();
                for px in img.bytes.chunks_exact_mut(4) {
                    px[3] = 255;
                }
                if let Some(dir) = std::path::Path::new(&path).parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                img.export_png(&path);
                println!("shot saved: {path} | feature graphic {w}x{h}");
            }
            return false;
        }
        true
    }

    // ---- self-play (screenshots and lifecycle checks) -------------------

    fn script_action(&mut self) -> Option<Action> {
        let target = self.args.screen.as_str();
        match self.screen {
            Screen::Home if self.frame == 3 => match target {
                "settings" => Some(Action::OpenSettings),
                "home" => None,
                _ if self.args.cont && self.run_live => Some(Action::Play),
                _ => Some(Action::NewGame),
            },
            Screen::Playing if target == "pause" && self.frame + 1 >= self.args.frames => Some(Action::Pause),
            Screen::GameOver if matches!(target, "revived" | "ad") => {
                let ready = self.ads.load_state(AdKind::Rewarded) == AdLoad::Ready;
                if !self.ad_showing() && self.revive_pending && ready && get_time() - self.over_at > 1.0 {
                    Some(Action::WatchRevive)
                } else if target == "revived" && self.ad_showing() && self.ads.time_left() <= 0.0 {
                    Some(Action::CloseAd)
                } else {
                    None
                }
            }
            Screen::GameOver if target == "interstitial" && !self.ad_showing() && get_time() - self.over_at > 1.5 => {
                Some(Action::Restart)
            }
            Screen::Playing if target == "star" && self.frame == 5 => {
                // Two snow globes side by side on the floor: they merge into
                // the golden star on the next steps.
                let r = self.game.radius_of(self.table.max_level() - 1);
                self.game.spawn(self.table.max_level() - 1, JAR_W / 2.0 - r, r, 0.0, 0.0);
                self.game.spawn(self.table.max_level() - 1, JAR_W / 2.0 + r, r, 0.0, 0.0);
                None
            }
            _ => None,
        }
    }

    fn shot_due(&self) -> bool {
        let over_for = |s: f64| self.screen == Screen::GameOver && get_time() - self.over_at > s;
        match self.args.screen.as_str() {
            "revive" => over_for(1.6) || self.frame > 20_000,
            "ad" => (self.ad_showing() && self.ads.time_left() < 3.0) || self.frame > 20_000,
            "interstitial" => {
                (self.ads.showing() == Some(AdKind::Interstitial) && self.ads.time_left() < 2.0) || self.frame > 20_000
            }
            "revived" => {
                (self.screen == Screen::Playing && self.game.revive_used() && get_time() - self.revived_at > 1.0)
                    || self.frame > 20_000
            }
            "over" => {
                (self.screen == Screen::GameOver && get_time() - self.over_at > 1.0) || self.frame > 20_000
            }
            _ => self.frame >= self.args.frames,
        }
    }
}

fn tr_other(l: Lang) -> &'static str {
    tr(l, T::LangName)
}

fn fill_for_benchmark(game: &mut Game) {
    game.cfg.merging_enabled = false;
    let mut rng = fastrand::Rng::with_seed(42);
    for i in 0..80 {
        let level = rng.u8(0..4);
        let r = game.radius_of(level);
        let x = r + rng.f32() * (JAR_W - 2.0 * r);
        let y = 1.0 + (i / 8) as f32 * 1.6;
        game.spawn(level, x, y, 0.0, 0.0);
    }
}
