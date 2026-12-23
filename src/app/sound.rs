//! Plays the synthesized sounds. Effects are built at start-up (a few ms);
//! the 40 s music loop is built on a worker thread and starts once ready, so
//! it never delays the first frame.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};

use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound, stop_sound};
use ornament_jar::audio::{self, Cue};

pub struct Sounds {
    cues: HashMap<Cue, Sound>,
    music: Option<Sound>,
    music_rx: Option<Receiver<Vec<u8>>>,
    music_playing: bool,
    last_land: f64,
    pub failed: Vec<String>,
}

const MUSIC_VOLUME: f32 = 0.35;

impl Sounds {
    pub async fn load() -> Self {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(audio::wav_bytes(&audio::music_loop()));
        });
        let mut cues = HashMap::new();
        let mut failed = Vec::new();
        let mut list = vec![Cue::Drop, Cue::Land(0), Cue::Land(1), Cue::Land(2), Cue::Revive, Cue::GoldenStar, Cue::TopMerge, Cue::GameOver, Cue::Click];
        list.extend((0..9).map(Cue::Merge));
        for cue in list {
            match load_sound_from_bytes(&audio::wav_bytes(&audio::synth(cue))).await {
                Ok(s) => {
                    cues.insert(cue, s);
                }
                Err(e) => failed.push(format!("{cue:?}: {e:?}")),
            }
        }
        Self { cues, music: None, music_rx: Some(rx), music_playing: false, last_land: -1.0, failed }
    }

    /// Picks up the music once the worker has built it, and starts or stops
    /// it to match the setting.
    pub async fn update(&mut self, music_on: bool) {
        if let Some(rx) = &self.music_rx {
            if let Ok(bytes) = rx.try_recv() {
                self.music_rx = None;
                match load_sound_from_bytes(&bytes).await {
                    Ok(s) => self.music = Some(s),
                    Err(e) => self.failed.push(format!("music: {e:?}")),
                }
            }
        }
        if let Some(m) = &self.music {
            if music_on && !self.music_playing {
                play_sound(m, PlaySoundParams { looped: true, volume: MUSIC_VOLUME });
                self.music_playing = true;
            } else if !music_on && self.music_playing {
                stop_sound(m);
                self.music_playing = false;
            }
        }
    }

    pub fn music_ready(&self) -> bool {
        self.music.is_some()
    }

    pub fn play(&mut self, cue: Cue, volume: f32, enabled: bool) {
        if !enabled {
            return;
        }
        if matches!(cue, Cue::Land(_)) {
            // A settling pile produces many small landings; keep it calm.
            let now = macroquad::time::get_time();
            if now - self.last_land < 0.07 {
                return;
            }
            self.last_land = now;
        }
        if let Some(s) = self.cues.get(&cue) {
            play_sound(s, PlaySoundParams { looped: false, volume: volume.clamp(0.0, 1.0) });
        }
    }
}
