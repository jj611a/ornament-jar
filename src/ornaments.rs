//! The ornament theme table, loaded from `assets/ornaments.toml`.

use serde::Deserialize;

/// The table shipped with the game, embedded at build time so the game works
/// offline on every platform without file access.
pub const DEFAULT_TABLE_TOML: &str = include_str!("../assets/ornaments.toml");

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct OrnamentDef {
    pub name: String,
    /// Radius as a fraction of the jar width.
    pub radius: f32,
    /// Points awarded when this level is created by a merge.
    pub points: u32,
    /// Main colour of the ornament's art, `#rrggbb`.
    pub color: String,
    /// Pattern name (see `art::Design`).
    #[serde(default = "default_art")]
    pub art: String,
}

fn default_art() -> String {
    "bauble".into()
}

impl OrnamentDef {
    pub fn design(&self) -> crate::art::Design {
        crate::art::Design::from_name(&self.art).unwrap_or(crate::art::Design::Bauble)
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct OrnamentTable {
    pub top_merge_bonus: u32,
    pub spawn_weights: Vec<u32>,
    #[serde(rename = "ornament")]
    pub ornaments: Vec<OrnamentDef>,
}

#[derive(Debug)]
pub enum TableError {
    Parse(toml::de::Error),
    Invalid(String),
}

impl std::fmt::Display for TableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TableError::Parse(e) => write!(f, "ornament table parse error: {e}"),
            TableError::Invalid(s) => write!(f, "ornament table invalid: {s}"),
        }
    }
}

impl std::error::Error for TableError {}

impl OrnamentTable {
    pub fn from_toml(src: &str) -> Result<Self, TableError> {
        let table: OrnamentTable = toml::from_str(src).map_err(TableError::Parse)?;
        table.validate()?;
        Ok(table)
    }

    /// The table shipped with the game. Panics only if the embedded file is
    /// broken, which the test suite checks.
    pub fn builtin() -> Self {
        Self::from_toml(DEFAULT_TABLE_TOML).expect("embedded ornaments.toml is valid")
    }

    fn validate(&self) -> Result<(), TableError> {
        if self.ornaments.len() < 2 {
            return Err(TableError::Invalid("need at least two levels".into()));
        }
        if self.spawn_weights.is_empty() || self.spawn_weights.iter().all(|w| *w == 0) {
            return Err(TableError::Invalid("spawn_weights must have a non-zero weight".into()));
        }
        if self.spawn_weights.len() > self.ornaments.len() {
            return Err(TableError::Invalid("more spawn weights than levels".into()));
        }
        let mut prev = 0.0_f32;
        for (i, o) in self.ornaments.iter().enumerate() {
            if !(o.radius > 0.0 && o.radius < 0.5) {
                return Err(TableError::Invalid(format!("level {i}: radius out of range")));
            }
            if o.radius <= prev {
                return Err(TableError::Invalid(format!("level {i}: radius must grow")));
            }
            prev = o.radius;
            if parse_hex_color(&o.color).is_none() {
                return Err(TableError::Invalid(format!("level {i}: bad color {}", o.color)));
            }
            if crate::art::Design::from_name(&o.art).is_none() {
                return Err(TableError::Invalid(format!("level {i}: unknown art {}", o.art)));
            }
        }
        Ok(())
    }

    pub fn max_level(&self) -> u8 {
        (self.ornaments.len() - 1) as u8
    }

    pub fn def(&self, level: u8) -> &OrnamentDef {
        &self.ornaments[level as usize]
    }
}

/// `#rrggbb` to linear-ish 0..1 RGB as the renderer expects.
pub fn parse_hex_color(s: &str) -> Option<[f32; 3]> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([
        ((v >> 16) & 0xff) as f32 / 255.0,
        ((v >> 8) & 0xff) as f32 / 255.0,
        (v & 0xff) as f32 / 255.0,
    ])
}
