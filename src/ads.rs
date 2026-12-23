//! Ads, behind a small interface so a real SDK can replace the stub later.
//!
//! - [`AdPolicy`] holds the rules from the brief: one rewarded revive per run,
//!   an interstitial at most every third game over, never during play.
//! - [`AdService`] is what the game talks to. Every call returns at once;
//!   loading and showing are polled each frame, so a missing network or an
//!   empty ad inventory never blocks the game.
//! - [`StubAdService`] simulates an SDK: load time, offline, no fill, and an
//!   ad that runs for a few seconds. The front end draws a placeholder while
//!   it "plays". No network, no SDK, no tracking.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdKind {
    Rewarded,
    Interstitial,
}

/// The player's answer to the consent question. Until they answer, no ad is
/// requested at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Consent {
    #[default]
    Unknown,
    Personalized,
    NonPersonalized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdError {
    NoConsent,
    NoNetwork,
    NoFill,
    Timeout,
    NotReady,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdLoad {
    Idle,
    Loading,
    Ready,
    Failed(AdError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdOutcome {
    /// A rewarded ad played to the end: grant the reward.
    Rewarded,
    /// The ad closed. For a rewarded ad this means no reward.
    Closed,
}

pub trait AdService {
    fn set_consent(&mut self, consent: Consent);
    /// Starts loading an ad of this kind (does nothing if one is loading or
    /// ready). Never blocks.
    fn request(&mut self, kind: AdKind);
    fn load_state(&self, kind: AdKind) -> AdLoad;
    /// Starts showing a ready ad. Errors at once if none is ready.
    fn show(&mut self, kind: AdKind) -> Result<(), AdError>;
    /// The ad on screen, if any.
    fn showing(&self) -> Option<AdKind>;
    /// Seconds left before a rewarded ad grants its reward / before an
    /// interstitial can be closed.
    fn time_left(&self) -> f32;
    /// The player closed the ad.
    fn close(&mut self);
    /// Advances timers; returns how the shown ad ended, once.
    fn update(&mut self, dt: f32) -> Option<AdOutcome>;
}

// ---- policy -------------------------------------------------------------------

/// The pacing rules. The one-revive-per-run flag lives in the run itself
/// (`Game::revive_used`), so it survives a save and restore;
/// `games_since_interstitial` lives in the profile, so restarting the app
/// does not reset it.
#[derive(Debug, Clone, PartialEq)]
pub struct AdPolicy {
    pub interstitial_every: u32,
    pub games_since_interstitial: u32,
}

impl AdPolicy {
    pub fn new(games_since_interstitial: u32) -> Self {
        Self { interstitial_every: 3, games_since_interstitial }
    }

    /// Offer the rewarded revive only if this run has not used it.
    pub fn can_offer_revive(&self, revive_used: bool) -> bool {
        !revive_used
    }

    /// A run has ended for good (game over, and no revive taken).
    pub fn on_run_ended(&mut self) {
        self.games_since_interstitial = self.games_since_interstitial.saturating_add(1);
    }

    /// Whether to show an interstitial now. Never during play, and not
    /// after a run in which the player already watched a rewarded ad.
    pub fn interstitial_due(&self, during_play: bool, watched_rewarded: bool) -> bool {
        !during_play && !watched_rewarded && self.games_since_interstitial >= self.interstitial_every
    }

    /// Whether the end of the coming run could show one (so it can preload).
    pub fn interstitial_soon(&self) -> bool {
        self.games_since_interstitial + 1 >= self.interstitial_every
    }

    pub fn on_interstitial_shown(&mut self) {
        self.games_since_interstitial = 0;
    }
}

// ---- stub -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StubNetwork {
    Online,
    Offline,
    /// Online, but no ad to give.
    NoFill,
    /// Loading never finishes; the timeout must catch it.
    Hang,
}

#[derive(Debug, Clone, Copy)]
struct Slot {
    load: AdLoad,
    elapsed: f32,
}

pub struct StubAdService {
    pub network: StubNetwork,
    pub load_time: f32,
    pub timeout: f32,
    pub rewarded_length: f32,
    pub interstitial_length: f32,
    consent: Consent,
    rewarded: Slot,
    interstitial: Slot,
    showing: Option<(AdKind, f32)>, // kind, seconds left
    finished: Option<AdOutcome>,
}

impl StubAdService {
    pub fn new(network: StubNetwork) -> Self {
        let idle = Slot { load: AdLoad::Idle, elapsed: 0.0 };
        Self {
            network,
            load_time: 1.0,
            timeout: 8.0,
            rewarded_length: 5.0,
            interstitial_length: 3.0,
            consent: Consent::Unknown,
            rewarded: idle,
            interstitial: idle,
            showing: None,
            finished: None,
        }
    }

    pub fn consent(&self) -> Consent {
        self.consent
    }

    fn slot(&mut self, kind: AdKind) -> &mut Slot {
        match kind {
            AdKind::Rewarded => &mut self.rewarded,
            AdKind::Interstitial => &mut self.interstitial,
        }
    }
}

impl AdService for StubAdService {
    fn set_consent(&mut self, consent: Consent) {
        self.consent = consent;
    }

    fn request(&mut self, kind: AdKind) {
        let consent = self.consent;
        let network = self.network;
        let s = self.slot(kind);
        if matches!(s.load, AdLoad::Loading | AdLoad::Ready) {
            return;
        }
        s.elapsed = 0.0;
        s.load = if consent == Consent::Unknown {
            AdLoad::Failed(AdError::NoConsent)
        } else if network == StubNetwork::Offline {
            // A real SDK reports this after a quick connectivity check.
            AdLoad::Failed(AdError::NoNetwork)
        } else {
            AdLoad::Loading
        };
    }

    fn load_state(&self, kind: AdKind) -> AdLoad {
        match kind {
            AdKind::Rewarded => self.rewarded.load,
            AdKind::Interstitial => self.interstitial.load,
        }
    }

    fn show(&mut self, kind: AdKind) -> Result<(), AdError> {
        if self.showing.is_some() {
            return Err(AdError::NotReady);
        }
        let s = self.slot(kind);
        if s.load != AdLoad::Ready {
            return Err(AdError::NotReady);
        }
        s.load = AdLoad::Idle; // an ad is shown once
        let len = match kind {
            AdKind::Rewarded => self.rewarded_length,
            AdKind::Interstitial => self.interstitial_length,
        };
        self.showing = Some((kind, len));
        Ok(())
    }

    fn showing(&self) -> Option<AdKind> {
        self.showing.map(|(k, _)| k)
    }

    fn time_left(&self) -> f32 {
        self.showing.map(|(_, t)| t.max(0.0)).unwrap_or(0.0)
    }

    fn close(&mut self) {
        if let Some((kind, left)) = self.showing.take() {
            self.finished = Some(if kind == AdKind::Rewarded && left <= 0.0 {
                AdOutcome::Rewarded
            } else {
                AdOutcome::Closed
            });
        }
    }

    fn update(&mut self, dt: f32) -> Option<AdOutcome> {
        let (network, load_time, timeout) = (self.network, self.load_time, self.timeout);
        for s in [&mut self.rewarded, &mut self.interstitial] {
            if s.load == AdLoad::Loading {
                s.elapsed += dt;
                if s.elapsed >= timeout {
                    s.load = AdLoad::Failed(AdError::Timeout);
                } else if s.elapsed >= load_time {
                    match network {
                        StubNetwork::Online => s.load = AdLoad::Ready,
                        StubNetwork::NoFill => s.load = AdLoad::Failed(AdError::NoFill),
                        StubNetwork::Hang | StubNetwork::Offline => {}
                    }
                }
            }
        }
        if let Some((_, left)) = &mut self.showing {
            *left -= dt;
        }
        self.finished.take()
    }
}
