//! Ornament Jar: a 2D physics merge puzzle.
//!
//! The game logic is a plain library so it runs headless under `cargo test`;
//! `main.rs` is the macroquad front end.

pub mod ads;
pub mod analytics;
pub mod art;
pub mod audio;
pub mod config;
pub mod feel;
pub mod game;
pub mod i18n;
pub mod jar;
pub mod merge;
pub mod ornaments;
pub mod overflow;
pub mod save;
pub mod score;
pub mod spawner;
pub mod state;
pub mod theme;

pub use config::{GameConfig, JAR_H, JAR_W};
pub use game::{Game, GameEvent, OrnamentView};
pub use ornaments::OrnamentTable;
pub use state::{Back, GameState, Screen, ScreenEvent};
