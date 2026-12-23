//! Save files: the player's profile (best score, settings) and the run in
//! progress, kept in two files so a damaged run never costs the best score.
//!
//! File layout, both files:
//!
//! ```text
//! ORNAMENT-JAR <kind> v<version> <checksum, 16 hex digits>
//! <TOML body>
//! ```
//!
//! The checksum is FNV-1a 64 over the body bytes. Loading checks the header,
//! the version, the checksum, parses the TOML and then range-checks every
//! value. Anything wrong is a [`SaveError`]; the caller then starts clean.
//! Writes go to a temporary file that is renamed over the old one, so a crash
//! mid-write leaves the previous save intact.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::ads::Consent;
use serde::{Deserialize, Serialize};

use crate::config::{JAR_H, JAR_W};
use crate::ornaments::OrnamentTable;

pub const PROFILE_VERSION: u32 = 1;
pub const RUN_VERSION: u32 = 1;
pub const PROFILE_FILE: &str = "profile.sav";
pub const RUN_FILE: &str = "run.sav";
/// More ornaments than this cannot fit in the jar; a save claiming more is
/// damaged.
pub const MAX_SAVED_ORNAMENTS: usize = 400;

#[derive(Debug, Clone, PartialEq)]
pub enum SaveError {
    Missing,
    Io(String),
    BadHeader,
    WrongKind,
    UnsupportedVersion(u32),
    ChecksumMismatch,
    Parse(String),
    Invalid(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Missing => write!(f, "no save file"),
            SaveError::Io(e) => write!(f, "i/o error: {e}"),
            SaveError::BadHeader => write!(f, "bad header"),
            SaveError::WrongKind => write!(f, "wrong kind of save file"),
            SaveError::UnsupportedVersion(v) => write!(f, "unsupported version {v}"),
            SaveError::ChecksumMismatch => write!(f, "checksum mismatch"),
            SaveError::Parse(e) => write!(f, "parse error: {e}"),
            SaveError::Invalid(e) => write!(f, "invalid value: {e}"),
        }
    }
}

impl std::error::Error for SaveError {}

fn invalid(msg: impl Into<String>) -> SaveError {
    SaveError::Invalid(msg.into())
}

// ---- profile ----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    En,
    Ar,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub best_score: u64,
    pub sound: bool,
    pub music: bool,
    pub haptics: bool,
    pub lang: Lang,
    pub tutorial_done: bool,
    /// Runs that ended in an overflow.
    pub games_over: u32,
    /// The ads consent answer. Fields added after version 1 default, so
    /// older profiles still load.
    #[serde(default)]
    pub consent: Consent,
    /// Finished runs since the last interstitial ad.
    #[serde(default)]
    pub games_since_interstitial: u32,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            best_score: 0,
            sound: true,
            music: true,
            haptics: true,
            lang: Lang::En,
            tutorial_done: false,
            games_over: 0,
            consent: Consent::Unknown,
            games_since_interstitial: 0,
        }
    }
}

impl Profile {
    /// Records a finished run; returns true if it is a new best.
    pub fn record_score(&mut self, score: u64) -> bool {
        if score > self.best_score {
            self.best_score = score;
            true
        } else {
            false
        }
    }

    pub fn to_text(&self) -> String {
        encode("profile", PROFILE_VERSION, self)
    }

    pub fn from_text(text: &str) -> Result<Self, SaveError> {
        let p: Profile = decode(text, "profile", PROFILE_VERSION)?;
        // Every field's type already bounds it; nothing else to check.
        Ok(p)
    }
}

// ---- run --------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedOrnament {
    pub level: u8,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub vx: f32,
    pub vy: f32,
    pub spin: f32,
    /// Seconds since it entered the jar (the overflow rule needs it).
    pub age: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunSave {
    /// Identifies the ornament table the run was played with; a run saved
    /// with a different set of sizes cannot be restored.
    pub table_id: String,
    pub score: u64,
    pub max_level: u8,
    pub time: f32,
    pub merges: u32,
    pub overflow_timer: f32,
    pub current: u8,
    pub next: u8,
    pub cooldown_left: f32,
    /// Spawner RNG state, as a hex string (TOML integers are signed 64-bit).
    pub rng: String,
    pub aim_x: f32,
    /// The run's one rewarded revive is spent (absent in older saves).
    #[serde(default)]
    pub revive_used: bool,
    pub ornaments: Vec<SavedOrnament>,
}

impl RunSave {
    pub fn to_text(&self) -> String {
        encode("run", RUN_VERSION, self)
    }

    /// Parses and validates a run against the table it will be played with.
    pub fn from_text(text: &str, table: &OrnamentTable) -> Result<Self, SaveError> {
        let r: RunSave = decode(text, "run", RUN_VERSION)?;
        r.validate(table)?;
        Ok(r)
    }

    pub fn rng_state(&self) -> Result<u64, SaveError> {
        u64::from_str_radix(&self.rng, 16).map_err(|_| invalid("rng"))
    }

    pub fn validate(&self, table: &OrnamentTable) -> Result<(), SaveError> {
        if self.table_id != table_id(table) {
            return Err(invalid("saved with a different ornament table"));
        }
        let max = table.max_level();
        let spawn_levels = table.spawn_weights.len() as u8;
        if self.max_level > max {
            return Err(invalid("max_level"));
        }
        if self.current >= spawn_levels || self.next >= spawn_levels {
            return Err(invalid("spawner level"));
        }
        self.rng_state()?;
        let finite_in = |v: f32, lo: f32, hi: f32| v.is_finite() && v >= lo && v <= hi;
        if !finite_in(self.time, 0.0, 1.0e7) {
            return Err(invalid("time"));
        }
        if !finite_in(self.overflow_timer, 0.0, 60.0) {
            return Err(invalid("overflow_timer"));
        }
        if !finite_in(self.cooldown_left, -1.0, 10.0) {
            return Err(invalid("cooldown_left"));
        }
        if !finite_in(self.aim_x, 0.0, JAR_W) {
            return Err(invalid("aim_x"));
        }
        if self.score > 1_000_000_000_000 {
            return Err(invalid("score"));
        }
        if self.ornaments.len() > MAX_SAVED_ORNAMENTS {
            return Err(invalid("too many ornaments"));
        }
        for (i, o) in self.ornaments.iter().enumerate() {
            let bad = |what: &str| invalid(format!("ornament {i}: {what}"));
            if o.level > max {
                return Err(bad("level"));
            }
            if !finite_in(o.x, -0.5, JAR_W + 0.5) || !finite_in(o.y, -0.5, JAR_H + 10.0) {
                return Err(bad("position"));
            }
            if !finite_in(o.vx, -500.0, 500.0) || !finite_in(o.vy, -500.0, 500.0) {
                return Err(bad("velocity"));
            }
            if !finite_in(o.angle, -1.0e4, 1.0e4) || !finite_in(o.spin, -1.0e3, 1.0e3) {
                return Err(bad("rotation"));
            }
            if !finite_in(o.age, 0.0, self.time + 1.0) {
                return Err(bad("age"));
            }
        }
        Ok(())
    }
}

/// A short fingerprint of what matters for physics: how many levels and how
/// big each one is. Colours and names can change without invalidating runs.
pub fn table_id(table: &OrnamentTable) -> String {
    let mut s = String::new();
    for o in &table.ornaments {
        s.push_str(&format!("{:.5};", o.radius));
    }
    format!("{}-{:016x}", table.ornaments.len(), fnv1a(s.as_bytes()))
}

// ---- envelope ---------------------------------------------------------------

pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

const MAGIC: &str = "ORNAMENT-JAR";

fn encode<T: Serialize>(kind: &str, version: u32, value: &T) -> String {
    let body = toml::to_string(value).expect("save data always serializes");
    format!("{MAGIC} {kind} v{version} {:016x}\n{body}", fnv1a(body.as_bytes()))
}

fn decode<T: for<'de> Deserialize<'de>>(text: &str, kind: &str, version: u32) -> Result<T, SaveError> {
    let (header, body) = text.split_once('\n').ok_or(SaveError::BadHeader)?;
    let mut parts = header.trim_end_matches('\r').split(' ');
    if parts.next() != Some(MAGIC) {
        return Err(SaveError::BadHeader);
    }
    if parts.next() != Some(kind) {
        return Err(SaveError::WrongKind);
    }
    let v = parts
        .next()
        .and_then(|v| v.strip_prefix('v'))
        .and_then(|v| v.parse::<u32>().ok())
        .ok_or(SaveError::BadHeader)?;
    if v != version {
        return Err(SaveError::UnsupportedVersion(v));
    }
    let sum = parts
        .next()
        .and_then(|s| u64::from_str_radix(s, 16).ok())
        .ok_or(SaveError::BadHeader)?;
    if parts.next().is_some() {
        return Err(SaveError::BadHeader);
    }
    if fnv1a(body.as_bytes()) != sum {
        return Err(SaveError::ChecksumMismatch);
    }
    toml::from_str(body).map_err(|e| SaveError::Parse(e.message().to_owned()))
}

// ---- files ------------------------------------------------------------------

/// Reads and writes the two save files in one directory.
#[derive(Debug, Clone)]
pub struct SaveStore {
    dir: PathBuf,
}

impl SaveStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn read(&self, name: &str) -> Result<String, SaveError> {
        match std::fs::read(self.dir.join(name)) {
            Ok(bytes) => String::from_utf8(bytes).map_err(|_| SaveError::BadHeader),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(SaveError::Missing),
            Err(e) => Err(SaveError::Io(e.to_string())),
        }
    }

    fn write(&self, name: &str, text: &str) -> Result<(), SaveError> {
        let io = |e: std::io::Error| SaveError::Io(e.to_string());
        std::fs::create_dir_all(&self.dir).map_err(io)?;
        let tmp = self.dir.join(format!("{name}.tmp"));
        std::fs::write(&tmp, text).map_err(io)?;
        std::fs::rename(&tmp, self.dir.join(name)).map_err(io)
    }

    /// Loads the profile; a missing or damaged file gives the defaults and
    /// the reason, so the caller can log it.
    pub fn load_profile(&self) -> (Profile, Option<SaveError>) {
        match self.read(PROFILE_FILE).and_then(|t| Profile::from_text(&t)) {
            Ok(p) => (p, None),
            Err(SaveError::Missing) => (Profile::default(), None),
            Err(e) => (Profile::default(), Some(e)),
        }
    }

    pub fn save_profile(&self, p: &Profile) -> Result<(), SaveError> {
        self.write(PROFILE_FILE, &p.to_text())
    }

    /// Loads the saved run. A damaged file is deleted so it cannot fail
    /// again on the next launch.
    pub fn load_run(&self, table: &OrnamentTable) -> Result<RunSave, SaveError> {
        let r = self.read(RUN_FILE).and_then(|t| RunSave::from_text(&t, table));
        if let Err(e) = &r {
            if *e != SaveError::Missing {
                self.clear_run();
            }
        }
        r
    }

    pub fn save_run(&self, r: &RunSave) -> Result<(), SaveError> {
        self.write(RUN_FILE, &r.to_text())
    }

    pub fn has_run(&self) -> bool {
        self.dir.join(RUN_FILE).exists()
    }

    pub fn clear_run(&self) {
        let _ = std::fs::remove_file(self.dir.join(RUN_FILE));
    }
}
