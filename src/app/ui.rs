//! Immediate-mode buttons for the menus. A press counts only if it starts
//! and ends on the same button, so a drag that wanders off cancels it.
//! macroquad turns touches into mouse events, so this covers phones too.

use macroquad::prelude::*;
use ornament_jar::theme;

use super::text::{Align, Text};

pub fn col(hex: u32) -> Color {
    let [r, g, b] = theme::rgb(hex);
    Color::new(r, g, b, 1.0)
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

#[derive(Clone, Copy, Default)]
pub struct Pointer {
    pub pos: Vec2,
    pub pressed: bool,
    pub down: bool,
    pub released: bool,
    pub press_pos: Vec2,
}

impl Pointer {
    pub fn read(prev: &Pointer) -> Pointer {
        let (x, y) = mouse_position();
        let pos = vec2(x, y);
        let pressed = is_mouse_button_pressed(MouseButton::Left);
        Pointer {
            pos,
            pressed,
            down: is_mouse_button_down(MouseButton::Left),
            released: is_mouse_button_released(MouseButton::Left),
            press_pos: if pressed { pos } else { prev.press_pos },
        }
    }

    /// A tap or click that began and ended inside `r`.
    pub fn clicked(&self, r: Rect) -> bool {
        self.released && r.contains(self.pos) && r.contains(self.press_pos)
    }

    pub fn holding(&self, r: Rect) -> bool {
        self.down && r.contains(self.pos) && r.contains(self.press_pos)
    }
}

/// A filled rounded rectangle. The pieces never overlap, so translucent
/// colours come out even.
pub fn rounded_rect(r: Rect, radius: f32, color: Color) {
    let rad = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    draw_rectangle(r.x + rad, r.y, r.w - 2.0 * rad, r.h, color);
    draw_rectangle(r.x, r.y + rad, rad, r.h - 2.0 * rad, color);
    draw_rectangle(r.x + r.w - rad, r.y + rad, rad, r.h - 2.0 * rad, color);
    const SEG: usize = 8;
    let corners = [
        (r.x + rad, r.y + rad, std::f32::consts::PI),
        (r.x + r.w - rad, r.y + rad, 1.5 * std::f32::consts::PI),
        (r.x + r.w - rad, r.y + r.h - rad, 0.0),
        (r.x + rad, r.y + r.h - rad, 0.5 * std::f32::consts::PI),
    ];
    for (cx, cy, start) in corners {
        let c = vec2(cx, cy);
        for i in 0..SEG {
            let a0 = start + i as f32 / SEG as f32 * std::f32::consts::FRAC_PI_2;
            let a1 = start + (i + 1) as f32 / SEG as f32 * std::f32::consts::FRAC_PI_2;
            draw_triangle(c, c + vec2(a0.cos(), a0.sin()) * rad, c + vec2(a1.cos(), a1.sin()) * rad, color);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Primary,
    Secondary,
}

pub struct Ui<'a> {
    pub ptr: Pointer,
    pub text: &'a mut Text,
    pub rtl: bool,
    /// Set when any control was activated this frame (for the click sound).
    pub clicked_any: bool,
}

impl Ui<'_> {
    pub fn button(&mut self, r: Rect, label: &str, style: Style) -> bool {
        self.button_sized(r, label, style, None)
    }

    /// A button whose label uses at most `size` (to match a neighbour).
    pub fn button_sized(&mut self, r: Rect, label: &str, style: Style, size: Option<f32>) -> bool {
        let held = self.ptr.holding(r);
        let (bg, fg) = match style {
            Style::Primary => (col(theme::GOLD), col(theme::PINE)),
            Style::Secondary => (col(theme::PANEL), col(theme::SNOW)),
        };
        let r_draw = if held { Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0) } else { r };
        if style == Style::Secondary {
            // a thin outline so the button reads as a button, not a label
            rounded_rect(r_draw, r.h * 0.3, with_alpha(col(theme::SNOW), 0.3));
            let inset = Rect::new(r_draw.x + 1.5, r_draw.y + 1.5, r_draw.w - 3.0, r_draw.h - 3.0);
            rounded_rect(inset, r.h * 0.3 - 1.5, bg);
        } else {
            rounded_rect(r_draw, r.h * 0.3, bg);
        }
        let size = self.text.fit(label, r.h * 0.42, r.w * 0.86).min(size.unwrap_or(f32::MAX));
        self.text.draw(label, r.x + r.w / 2.0, r.y + r.h / 2.0, size, Align::Center, fg);
        let hit = self.ptr.clicked(r);
        self.clicked_any |= hit;
        hit
    }

    /// A button that cannot be pressed yet (shown dimmed, ignores taps).
    pub fn disabled(&mut self, r: Rect, label: &str) {
        rounded_rect(r, r.h * 0.3, with_alpha(col(theme::SNOW), 0.15));
        let inset = Rect::new(r.x + 1.5, r.y + 1.5, r.w - 3.0, r.h - 3.0);
        rounded_rect(inset, r.h * 0.3 - 1.5, col(theme::PINE));
        let size = self.text.fit(label, r.h * 0.42, r.w * 0.86);
        self.text.draw(label, r.x + r.w / 2.0, r.y + r.h / 2.0, size, Align::Center, col(theme::SNOW_DIM));
    }

    /// A settings row: the label on the reading side, a switch showing the
    /// state in words (not colour alone) on the other. Returns true when
    /// tapped.
    pub fn toggle_row(&mut self, r: Rect, label: &str, on: bool, on_text: &str, off_text: &str) -> bool {
        let held = self.ptr.holding(r);
        rounded_rect(r, r.h * 0.25, with_alpha(col(theme::PANEL), if held { 0.7 } else { 1.0 }));
        let pad = r.h * 0.35;
        let size = r.h * 0.34;
        let sw_w = r.h * 1.9;
        let sw_h = r.h * 0.56;
        let (label_x, label_align, sw_x) = if self.rtl {
            (r.x + r.w - pad, Align::Right, r.x + pad)
        } else {
            (r.x + pad, Align::Left, r.x + r.w - pad - sw_w)
        };
        let label_size = self.text.fit(label, size, r.w - sw_w - pad * 3.0);
        self.text.draw(label, label_x, r.y + r.h / 2.0, label_size, label_align, col(theme::SNOW));
        let sw = Rect::new(sw_x, r.y + (r.h - sw_h) / 2.0, sw_w, sw_h);
        let (track, knob_side) = if on { (col(theme::GOLD), 1.0) } else { (col(0x2c5247), 0.0) };
        rounded_rect(sw, sw_h / 2.0, track);
        // In RTL the "on" side is the left.
        let on_right = if self.rtl { knob_side < 0.5 } else { knob_side > 0.5 };
        let kx = if on_right { sw.x + sw.w - sw_h / 2.0 } else { sw.x + sw_h / 2.0 };
        draw_circle(kx, sw.y + sw_h / 2.0, sw_h * 0.4, col(theme::SNOW));
        let word = if on { on_text } else { off_text };
        let tx = if on_right { sw.x + (sw.w - sw_h) / 2.0 } else { sw.x + sw_h + (sw.w - sw_h) / 2.0 };
        let fg = if on { col(theme::PINE) } else { col(theme::SNOW) };
        let ws = self.text.fit(word, sw_h * 0.48, sw.w - sw_h - 4.0);
        self.text.draw(word, tx, sw.y + sw_h / 2.0, ws, Align::Center, fg);
        let hit = self.ptr.clicked(r);
        self.clicked_any |= hit;
        hit
    }

    /// A row with a label and a current value, tapped to cycle the value.
    pub fn value_row(&mut self, r: Rect, label: &str, value: &str) -> bool {
        let held = self.ptr.holding(r);
        rounded_rect(r, r.h * 0.25, with_alpha(col(theme::PANEL), if held { 0.7 } else { 1.0 }));
        let pad = r.h * 0.35;
        let size = r.h * 0.34;
        let (lx, la, vx, va) = if self.rtl {
            (r.x + r.w - pad, Align::Right, r.x + pad, Align::Left)
        } else {
            (r.x + pad, Align::Left, r.x + r.w - pad, Align::Right)
        };
        let label_size = self.text.fit(label, size, r.w * 0.45);
        let label_w = self.text.width(label, label_size);
        // The value gets the rest of the row, shrinking if it must.
        let value_size = self.text.fit(value, size, r.w - label_w - pad * 3.0);
        self.text.draw(label, lx, r.y + r.h / 2.0, label_size, la, col(theme::SNOW));
        self.text.draw(value, vx, r.y + r.h / 2.0, value_size, va, col(theme::GOLD));
        let hit = self.ptr.clicked(r);
        self.clicked_any |= hit;
        hit
    }
}
