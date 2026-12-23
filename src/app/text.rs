//! Text drawing with the bundled font. Arabic is shaped once and cached;
//! sizes are snapped to a few rasterized sizes and scaled, so animated text
//! does not fill the glyph atlas with one-off sizes.

use std::collections::HashMap;

use macroquad::prelude::*;
use ornament_jar::i18n;

const FONT_BYTES: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans-Bold.ttf");
const SIZES: [u16; 9] = [14, 18, 22, 28, 36, 46, 60, 78, 100];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub struct Text {
    font: Font,
    shaped: HashMap<String, String>,
    /// Cap height per rasterized size, for vertical centring that does not
    /// jump around with the letters in the string.
    cap: HashMap<u16, f32>,
}

impl Text {
    pub fn new() -> Self {
        let font = load_ttf_font_from_bytes(FONT_BYTES).expect("bundled font loads");
        Self { font, shaped: HashMap::new(), cap: HashMap::new() }
    }

    fn snap(size: f32) -> (u16, f32) {
        let base = *SIZES.iter().find(|s| **s as f32 >= size * 0.9).unwrap_or(&SIZES[SIZES.len() - 1]);
        (base, size / base as f32)
    }

    fn shaped(&mut self, s: &str) -> String {
        if s.is_ascii() {
            return s.to_owned();
        }
        self.shaped.entry(s.to_owned()).or_insert_with(|| i18n::shape(s)).clone()
    }

    pub fn width(&mut self, s: &str, size: f32) -> f32 {
        let s = self.shaped(s);
        let (base, scale) = Self::snap(size);
        measure_text(&s, Some(&self.font), base, scale).width
    }

    /// Draws `s` with its vertical centre at `y`; `x` is the left edge, the
    /// centre or the right edge depending on `align`.
    pub fn draw(&mut self, s: &str, x: f32, y: f32, size: f32, align: Align, color: Color) {
        let shaped = self.shaped(s);
        let (base, scale) = Self::snap(size);
        let dims = measure_text(&shaped, Some(&self.font), base, scale);
        let cap = *self
            .cap
            .entry(base)
            .or_insert_with(|| measure_text("H", Some(&self.font), base, 1.0).offset_y);
        let left = match align {
            Align::Left => x,
            Align::Center => x - dims.width / 2.0,
            Align::Right => x - dims.width,
        };
        draw_text_ex(
            &shaped,
            left.round(),
            (y + cap * scale / 2.0).round(),
            TextParams { font: Some(&self.font), font_size: base, font_scale: scale, color, ..Default::default() },
        );
    }

    /// Shrinks `size` until `s` fits in `max_width`.
    pub fn fit(&mut self, s: &str, size: f32, max_width: f32) -> f32 {
        let w = self.width(s, size);
        if w > max_width && w > 0.0 { size * max_width / w } else { size }
    }

    /// Breaks `s` into lines no wider than `max_width`. Works on the logical
    /// text, so each Arabic line is shaped and ordered on its own.
    pub fn wrap(&mut self, s: &str, size: f32, max_width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        for word in s.split_whitespace() {
            let candidate = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if !line.is_empty() && self.width(&candidate, size) > max_width {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                line = candidate;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }
}
