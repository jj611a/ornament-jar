//! Drawing the backdrop, jar, ornaments, particles and HUD.
//!
//! Ornament art comes from `ornament_jar::art`: sprites rasterized at the
//! size the screen needs, on a worker thread (circles stand in for the first
//! frames). Each ornament is a textured quad rotated with the body, plus a
//! shine that does not rotate.

use std::sync::mpsc::{Receiver, channel};

use macroquad::prelude::*;
use ornament_jar::art::{self, Design, Sprite};
use ornament_jar::feel::{Particles, Shape, Squash};
use ornament_jar::ornaments::parse_hex_color;
use ornament_jar::{Game, JAR_H, JAR_W, OrnamentTable, theme};

use super::text::{Align, Text};
use super::ui::{col, with_alpha};

pub const GLASS: Color = Color::new(0.85, 0.95, 1.0, 0.10);

/// Maps physics units (y-up, jar floor at 0) to screen pixels.
#[derive(Clone, Copy)]
pub struct Layout {
    pub scale: f32,
    pub origin: Vec2, // screen position of the jar's inside bottom-left
    pub hud_top: f32,
    pub hud_h: f32,
}

impl Layout {
    pub fn compute() -> Self {
        let (w, h) = (screen_width(), screen_height());
        // Conservative safe-area insets: notches/cutouts on top, gesture bar
        // below. Real insets need the Android WindowInsets API (not wired).
        let top_inset = (h * 0.035).max(24.0);
        let bottom_inset = (h * 0.03).max(16.0);
        let side = w * 0.04;
        let hud_h = (h * 0.09).clamp(56.0, 120.0);
        let avail_w = w - 2.0 * side;
        let avail_h = h - top_inset - hud_h - bottom_inset;
        let view_w = JAR_W + 0.6;
        let view_h = JAR_H + 3.0;
        let scale = (avail_w / view_w).min(avail_h / view_h);
        let origin = vec2(w / 2.0 - JAR_W * scale / 2.0, h - bottom_inset - 0.3 * scale);
        Layout { scale, origin, hud_top: top_inset, hud_h }
    }

    pub fn to_screen(&self, x: f32, y: f32) -> Vec2 {
        vec2(self.origin.x + x * self.scale, self.origin.y - y * self.scale)
    }

    pub fn to_physics_x(&self, sx: f32) -> f32 {
        (sx - self.origin.x) / self.scale
    }

    pub fn pause_button(&self) -> Rect {
        let s = self.hud_h * 0.72;
        Rect::new(screen_width() / 2.0 - s / 2.0, self.hud_top + (self.hud_h - s) / 2.0, s, s)
    }
}

pub struct Palette {
    pub fills: Vec<Color>,
    designs: Vec<Design>,
    radii: Vec<f32>,
    /// Per level: the pattern (rotates) and the shine (does not).
    sprites: Vec<(Texture2D, Texture2D)>,
    built_scale: f32,
    want_scale: f32,
    want_since: f64,
    pending: Option<(f32, Receiver<Vec<(Sprite, Sprite)>>)>,
}

impl Palette {
    pub fn new(table: &OrnamentTable) -> Self {
        let fills = table
            .ornaments
            .iter()
            .map(|o| {
                let [r, g, b] = parse_hex_color(&o.color).unwrap_or([1.0, 1.0, 1.0]);
                Color::new(r, g, b, 1.0)
            })
            .collect();
        Palette {
            fills,
            designs: table.ornaments.iter().map(|o| o.design()).collect(),
            radii: table.ornaments.iter().map(|o| o.radius * JAR_W).collect(),
            sprites: Vec::new(),
            built_scale: 0.0,
            want_scale: 0.0,
            want_since: 0.0,
            pending: None,
        }
    }

    pub fn rgb(&self, level: u8) -> [f32; 3] {
        let c = self.fills[level as usize];
        [c.r, c.g, c.b]
    }

    pub fn art_ready(&self) -> bool {
        !self.sprites.is_empty()
    }

    /// Keeps the sprites matched to the screen: (re)draws them on a worker
    /// thread when the layout scale settles at a new value, and uploads
    /// them when they are done.
    pub fn update(&mut self, scale: f32) {
        if let Some((s, rx)) = &self.pending {
            if let Ok(sprites) = rx.try_recv() {
                let up = |sp: &Sprite| {
                    let t = Texture2D::from_rgba8(sp.size as u16, sp.size as u16, &sp.rgba);
                    t.set_filter(FilterMode::Linear);
                    t
                };
                self.sprites = sprites.iter().map(|(a, b)| (up(a), up(b))).collect();
                self.built_scale = *s;
                self.pending = None;
            }
            return;
        }
        let off = (scale - self.built_scale).abs() / scale.max(1.0);
        if off < 0.04 {
            return;
        }
        let now = get_time();
        if (scale - self.want_scale).abs() > 0.5 {
            self.want_scale = scale;
            self.want_since = now;
        }
        // The first set is wanted at once; after a resize, wait until the
        // window has stopped changing.
        if self.art_ready() && now - self.want_since < 0.25 {
            return;
        }
        let jobs: Vec<(Design, [f32; 3], usize)> = self
            .designs
            .iter()
            .zip(&self.radii)
            .enumerate()
            .map(|(i, (d, r))| (*d, self.rgb(i as u8), art::sprite_size(r * scale)))
            .collect();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let out: Vec<(Sprite, Sprite)> =
                jobs.into_iter().map(|(d, rgb, size)| (art::render(d, rgb, size), art::render_gloss(size))).collect();
            let _ = tx.send(out);
        });
        self.pending = Some((scale, rx));
    }
}

/// A textured quad centred on `c`, `half` pixels from centre to edge,
/// rotated by the physics angle, then scaled on screen axes (squash).
fn quad(tex: &Texture2D, c: Vec2, half: f32, angle: f32, sx: f32, sy: f32, color: Color) {
    let (sn, cs) = angle.sin_cos();
    let corner = |x: f32, y: f32, u: f32, v: f32| {
        let rx = x * cs + y * sn;
        let ry = -x * sn + y * cs;
        Vertex::new(c.x + rx * half * sx, c.y + ry * half * sy, 0.0, u, v, color)
    };
    let mesh = Mesh {
        vertices: vec![corner(-1.0, -1.0, 0.0, 0.0), corner(1.0, -1.0, 1.0, 0.0), corner(1.0, 1.0, 1.0, 1.0), corner(-1.0, 1.0, 0.0, 1.0)],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: Some(tex.clone()),
    };
    draw_mesh(&mesh);
}

/// The background: a soft vertical gradient and slow, sparse snow.
pub fn draw_backdrop(time: f32) {
    let (w, h) = (screen_width(), screen_height());
    let top = col(0x15392f);
    let bottom = col(theme::PINE);
    let v = |x: f32, y: f32, c: Color| Vertex::new(x, y, 0.0, 0.0, 0.0, c);
    draw_mesh(&Mesh {
        vertices: vec![v(0.0, 0.0, top), v(w, 0.0, top), v(w, h, bottom), v(0.0, h, bottom)],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: None,
    });
    let unit = (w.min(h) / 400.0).max(1.0);
    for i in 0..48u32 {
        // Fixed pseudo-random per flake: column, speed, size, sway.
        let f = |k: u32| (((i.wrapping_mul(2_654_435_761) ^ k.wrapping_mul(40_503)) % 10_000) as f32) / 10_000.0;
        let speed = 0.012 + 0.025 * f(1);
        let y = ((f(2) + time * speed).fract()) * (h + 20.0) - 10.0;
        let x = f(3) * w + (time * (0.3 + f(4)) + f(5) * 6.0).sin() * 8.0 * unit;
        let size = (0.8 + 1.8 * f(6)) * unit;
        draw_circle(x, y, size, with_alpha(col(theme::SNOW), 0.10 + 0.22 * f(7)));
    }
}

pub fn draw_jar(l: &Layout, game: &Game, time: f32) {
    let s = l.scale;
    let bl = l.to_screen(0.0, 0.0);
    let tr = l.to_screen(JAR_W, JAR_H);
    // a soft shadow under the jar
    for k in 0..4 {
        let k = k as f32;
        let wdt = (tr.x - bl.x) * (0.62 + 0.08 * k);
        draw_ellipse(bl.x + (tr.x - bl.x) / 2.0, bl.y + 0.18 * s, wdt / 2.0, 0.16 * s * (1.0 + 0.4 * k), 0.0, Color::new(0.0, 0.0, 0.0, 0.07));
    }
    draw_rectangle(bl.x, tr.y, tr.x - bl.x, bl.y - tr.y, GLASS);
    // light catching the glass: a long streak near the left wall
    draw_rectangle(bl.x + 0.3 * s, tr.y + 0.6 * s, 0.22 * s, bl.y - tr.y - 1.2 * s, Color::new(1.0, 1.0, 1.0, 0.05));
    draw_rectangle(bl.x + 0.62 * s, tr.y + 0.6 * s, 0.07 * s, (bl.y - tr.y) * 0.4, Color::new(1.0, 1.0, 1.0, 0.05));
    let wall = (0.12 * s).max(2.0);
    let edge = Color::new(0.85, 0.95, 1.0, 0.55);
    draw_line(bl.x, tr.y, bl.x, bl.y, wall, edge);
    draw_line(tr.x, tr.y, tr.x, bl.y, wall, edge);
    draw_line(bl.x - wall / 2.0, bl.y, tr.x + wall / 2.0, bl.y, wall, edge);
    draw_line(bl.x - 0.25 * s, tr.y, bl.x + 0.25 * s, tr.y, wall, edge);
    draw_line(tr.x - 0.25 * s, tr.y, tr.x + 0.25 * s, tr.y, wall, edge);

    // Danger line: dashed; flashes cranberry while the overflow timer runs.
    let ov = game.overflow();
    let ly = l.to_screen(0.0, ov.line_y()).y;
    let danger = ov.danger();
    let flash = if danger > 0.0 { (time * (6.0 + 14.0 * danger)).sin() * 0.5 + 0.5 } else { 0.0 };
    let c = if danger > 0.0 {
        with_alpha(col(theme::CRANBERRY), 0.45 + 0.55 * flash)
    } else {
        Color::new(0.99, 0.97, 0.94, 0.30)
    };
    let dash = 0.45 * s;
    let mut x = bl.x;
    while x < tr.x {
        draw_line(x, ly, (x + dash * 0.6).min(tr.x), ly, (0.08 * s).max(2.0), c);
        x += dash;
    }
}

/// One ornament of `level` with its centre at `c` and radius `r` pixels.
/// `squash` is (horizontal, vertical) scale; the bottom stays put.
pub fn draw_ornament(pal: &Palette, c: Vec2, r: f32, angle: f32, level: u8, alpha: f32, squash: (f32, f32)) {
    let (sx, sy) = squash;
    let cy = c.y + r * (1.0 - sy);
    let c = vec2(c.x, cy);
    if let Some((pattern, shine)) = pal.sprites.get(level as usize) {
        let half = r * art::SPRITE_EXTENT;
        let tint = Color::new(1.0, 1.0, 1.0, alpha);
        quad(pattern, c, half, angle, sx, sy, tint);
        quad(shine, c, half, 0.0, sx, sy, tint);
    } else {
        let fill = Color { a: alpha, ..pal.fills[level as usize] };
        draw_ellipse(c.x, c.y, r * sx, r * sy, 0.0, fill);
    }
}

pub fn draw_ornaments(l: &Layout, game: &Game, pal: &Palette, squash: &Squash) {
    for o in game.ornaments() {
        let c = l.to_screen(o.x, o.y);
        draw_ornament(pal, c, o.radius * l.scale, o.angle, o.level, 1.0, squash.scale(o.id));
    }
}

pub fn draw_aim(l: &Layout, game: &Game, pal: &Palette) {
    let level = game.current_level();
    let r = game.radius_of(level);
    let c = l.to_screen(game.aim_x(), game.current_spawn_y());
    let floor = l.to_screen(game.aim_x(), 0.0);
    let mut sy = c.y + r * l.scale;
    let dash = 0.35 * l.scale;
    let gc = Color::new(0.99, 0.97, 0.94, if game.can_drop() { 0.45 } else { 0.15 });
    while sy < floor.y {
        draw_line(c.x, sy, c.x, (sy + dash * 0.5).min(floor.y), (0.06 * l.scale).max(1.5), gc);
        sy += dash;
    }
    let alpha = if game.can_drop() { 1.0 } else { 0.5 };
    draw_ornament(pal, c, r * l.scale, 0.0, level, alpha, (1.0, 1.0));
}

pub fn draw_particles(l: &Layout, p: &Particles, time: f32) {
    for q in p.iter() {
        let c = l.to_screen(q.x, q.y);
        let a = q.alpha();
        let color = Color::new(q.color[0], q.color[1], q.color[2], a);
        let size = q.size * l.scale * (0.5 + 0.5 * a);
        match q.shape {
            Shape::Dot => draw_circle(c.x, c.y, size, color),
            Shape::Star => draw_star(c.x, c.y, size * 1.6, q.spin * time, color),
            Shape::Ring => draw_circle_lines(c.x, c.y, size * (3.0 - 2.0 * a), (size * 0.25).max(1.0), color),
        }
    }
}

pub fn draw_star(x: f32, y: f32, r: f32, rot: f32, color: Color) {
    let inner = r * 0.45;
    let mut pts = [Vec2::ZERO; 10];
    for (i, p) in pts.iter_mut().enumerate() {
        let a = rot + i as f32 * std::f32::consts::PI / 5.0 - std::f32::consts::FRAC_PI_2;
        let rr = if i % 2 == 0 { r } else { inner };
        *p = vec2(x + a.cos() * rr, y + a.sin() * rr);
    }
    for i in 0..10 {
        draw_triangle(vec2(x, y), pts[i], pts[(i + 1) % 10], color);
    }
}

/// HUD: score (with count-up and a bump), best, NEXT preview and the pause
/// button. Mirrored for right-to-left languages.
#[allow(clippy::too_many_arguments)]
pub fn draw_hud(
    l: &Layout,
    game: &Game,
    pal: &Palette,
    text: &mut Text,
    labels: (&str, &str, &str),
    best: u64,
    rtl: bool,
    bump: f32,
) {
    let w = screen_width();
    let size = (l.hud_h * 0.42).max(20.0);
    let y = l.hud_top + l.hud_h * 0.5;
    let (score_x, score_align, next_x) = if rtl { (w * 0.95, Align::Right, w * 0.14) } else { (w * 0.05, Align::Left, w * 0.86) };
    let dim = col(theme::SNOW_DIM);
    let (score_label, best_label, next_label) = labels;
    text.draw(score_label, score_x, y - size * 0.62, size * 0.42, score_align, dim);
    let s = game.score.displayed().to_string();
    text.draw(&s, score_x, y + size * 0.12, size * (1.0 + 0.25 * bump), score_align, col(theme::SNOW));
    let best_s = format!("{best_label} {best}");
    text.draw(&best_s, score_x, y + size * 0.85, size * 0.36, score_align, dim);

    text.draw(next_label, next_x, y - size * 0.62, size * 0.42, Align::Center, dim);
    let level = game.next_level();
    let r = (game.radius_of(level) / game.radius_of(3)) * l.hud_h * 0.26;
    draw_ornament(pal, vec2(next_x, y + size * 0.3), r, 0.0, level, 1.0, (1.0, 1.0));

    // Pause button: two bars, inside a ring so it reads as a button.
    let b = l.pause_button();
    let c = b.center();
    draw_circle(c.x, c.y, b.w / 2.0, col(theme::PANEL));
    draw_circle_lines(c.x, c.y, b.w / 2.0, 1.5, with_alpha(col(theme::SNOW), 0.3));
    let bw = b.w * 0.12;
    let bh = b.h * 0.38;
    draw_rectangle(c.x - bw * 1.6, c.y - bh / 2.0, bw, bh, col(theme::SNOW));
    draw_rectangle(c.x + bw * 0.6, c.y - bh / 2.0, bw, bh, col(theme::SNOW));
}

/// Darkens everything behind a menu.
pub fn scrim(alpha: f32) {
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.07, 0.06, alpha));
}
