//! Ornament Jar: macroquad front end. The screens and menus live in `app`.
//!
//! Desktop extras (not shown on phones): F3 toggles the debug overlay,
//! B fills the jar with 80 non-merging ornaments for a frame-rate check,
//! arrow keys + Space aim and drop, Escape is the Android back button.
//!
//! Self-play, for checking the build without a person:
//! `--shot <file.png> [--screen home|play|pause|over|settings] [--frames N]
//!  [--size WxH] [--lang en|ar] [--data DIR] [--continue] [--speed N]`
//! plays by itself, saves a screenshot and exits. `--autoplay` self-plays
//! without exiting. Self-play uses a temporary save folder unless `--data`
//! is given, so it never touches the player's saves.

mod app;

use macroquad::prelude::*;

fn window_conf() -> Conf {
    let a = app::Args::parse();
    Conf {
        window_title: "Ornament Jar".to_owned(),
        window_width: a.size.0,
        window_height: a.size.1,
        high_dpi: true,
        // Android: ask for no multisampling. miniquad aborts when the phone
        // has no matching graphics mode, and many (and the emulator) have no
        // 4x mode. The ornament art is already anti-aliased.
        sample_count: if cfg!(target_os = "android") { 0 } else { 4 },
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    app::run(app::Args::parse()).await;
}
