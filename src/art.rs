//! Ornament art, drawn from code (no image files): each ornament is a set of
//! shapes described by signed distance functions, rasterized with smooth
//! edges at whatever pixel size the screen needs.
//!
//! Every level has its own shape or pattern, so levels never differ by
//! colour alone. The pattern rotates with the ornament; the shine
//! ([`render_gloss`]) is a separate overlay that does not rotate, so the
//! light stays put while an ornament rolls.
//!
//! Units: the ornament's collision circle has radius 1, y points up.

use std::f32::consts::{PI, TAU};

/// The pattern drawn on one level, named in `assets/ornaments.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Design {
    /// Plain glossy bauble with a metal cap.
    Bauble,
    /// A bell emblem with a knob and clapper.
    Bell,
    /// Two bands around the middle, with a cap.
    Striped,
    /// Polka dots, with a cap.
    Dotted,
    /// A zigzag band, with a cap.
    Zigzag,
    /// Diagonal candy stripes.
    Candy,
    /// Glass facets: spokes and an inner ring, with a cap.
    Faceted,
    /// A snowflake inside, on a wooden base.
    Globe,
    /// A five-pointed star.
    Star,
}

impl Design {
    pub const ALL: [Design; 9] = [
        Design::Bauble,
        Design::Bell,
        Design::Striped,
        Design::Dotted,
        Design::Zigzag,
        Design::Candy,
        Design::Faceted,
        Design::Globe,
        Design::Star,
    ];

    pub fn from_name(s: &str) -> Option<Design> {
        Some(match s {
            "bauble" => Design::Bauble,
            "bell" => Design::Bell,
            "striped" => Design::Striped,
            "dotted" => Design::Dotted,
            "zigzag" => Design::Zigzag,
            "candy" => Design::Candy,
            "faceted" => Design::Faceted,
            "globe" => Design::Globe,
            "star" => Design::Star,
            _ => return None,
        })
    }

    fn has_cap(self) -> bool {
        matches!(self, Design::Bauble | Design::Striped | Design::Dotted | Design::Zigzag | Design::Faceted)
    }
}

/// How far the sprite reaches beyond the circle (the cap and its loop).
pub const SPRITE_EXTENT: f32 = 1.2;

/// A square RGBA image (straight alpha, 8 bits per channel). The ornament's
/// circle has radius `size / (2 * SPRITE_EXTENT)` pixels, centred.
#[derive(Debug, Clone)]
pub struct Sprite {
    pub size: usize,
    pub rgba: Vec<u8>,
}

impl Sprite {
    pub fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.size + x) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }
}

/// Side length in pixels of a sprite for an ornament of `radius_px`.
pub fn sprite_size(radius_px: f32) -> usize {
    ((radius_px * 2.0 * SPRITE_EXTENT).ceil() as usize).max(8)
}

// ---- colours ----------------------------------------------------------------

type Rgb = [f32; 3];

const SNOW: Rgb = [0.992, 0.973, 0.937];
const GOLD: Rgb = [0.965, 0.769, 0.325];
const SILVER: Rgb = [0.80, 0.82, 0.85];
const WOOD: Rgb = [0.45, 0.27, 0.16];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn darken(c: Rgb, t: f32) -> Rgb {
    mix(c, [0.0, 0.0, 0.0], t)
}

fn lighten(c: Rgb, t: f32) -> Rgb {
    mix(c, [1.0, 1.0, 1.0], t)
}

/// Premultiplied colour accumulator.
#[derive(Clone, Copy, Default)]
struct Px([f32; 4]);

impl Px {
    fn over(&mut self, c: Rgb, a: f32) {
        let a = a.clamp(0.0, 1.0);
        let k = 1.0 - a;
        self.0 = [c[0] * a + self.0[0] * k, c[1] * a + self.0[1] * k, c[2] * a + self.0[2] * k, a + self.0[3] * k];
    }

    fn to_u8(self) -> [u8; 4] {
        let a = self.0[3];
        if a <= 1e-4 {
            return [0, 0, 0, 0];
        }
        let q = |v: f32| ((v / a).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        [q(self.0[0]), q(self.0[1]), q(self.0[2]), (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8]
    }
}

// ---- distance functions -------------------------------------------------------

#[derive(Clone, Copy)]
struct V(f32, f32);

impl V {
    fn len(self) -> f32 {
        (self.0 * self.0 + self.1 * self.1).sqrt()
    }
    fn sub(self, o: V) -> V {
        V(self.0 - o.0, self.1 - o.1)
    }
    fn dot(self, o: V) -> f32 {
        self.0 * o.0 + self.1 * o.1
    }
    fn scale(self, k: f32) -> V {
        V(self.0 * k, self.1 * k)
    }
}

fn circle(p: V, c: V, r: f32) -> f32 {
    p.sub(c).len() - r
}

fn rounded_box(p: V, c: V, half: V, r: f32) -> f32 {
    let q = p.sub(c);
    let dx = q.0.abs() - half.0 + r;
    let dy = q.1.abs() - half.1 + r;
    V(dx.max(0.0), dy.max(0.0)).len() + dx.max(dy).min(0.0) - r
}

fn segment(p: V, a: V, b: V, w: f32) -> f32 {
    let pa = p.sub(a);
    let ba = b.sub(a);
    let h = (pa.dot(ba) / ba.dot(ba)).clamp(0.0, 1.0);
    pa.sub(ba.scale(h)).len() - w
}

/// Isosceles trapezoid centred at the origin: half-width `r1` at the bottom
/// (y = -he), `r2` at the top (y = +he).
fn trapezoid(p: V, r1: f32, r2: f32, he: f32) -> f32 {
    let k1 = V(r2, he);
    let k2 = V(r2 - r1, 2.0 * he);
    let p = V(p.0.abs(), p.1);
    let ca = V(p.0 - p.0.min(if p.1 < 0.0 { r1 } else { r2 }), p.1.abs() - he);
    let t = (k1.sub(p).dot(k2) / k2.dot(k2)).clamp(0.0, 1.0);
    let cb = p.sub(k1).sub(k2.scale(-t));
    let s = if cb.0 < 0.0 && ca.1 < 0.0 { -1.0 } else { 1.0 };
    s * ca.dot(ca).min(cb.dot(cb)).sqrt()
}

/// Five-pointed star of outer radius `r`; `rf` sets how deep the dents are.
fn star5(p: V, r: f32, rf: f32) -> f32 {
    let k1 = V(0.809_017, -0.587_785);
    let k2 = V(-k1.0, k1.1);
    let mut p = V(p.0.abs(), p.1);
    p = p.sub(k1.scale(2.0 * p.dot(k1).max(0.0)));
    p = p.sub(k2.scale(2.0 * p.dot(k2).max(0.0)));
    p = V(p.0.abs(), p.1 - r);
    let ba = V(-k1.1, k1.0).scale(rf).sub(V(0.0, 1.0));
    let h = (p.dot(ba) / ba.dot(ba)).clamp(0.0, r);
    let d = p.sub(ba.scale(h)).len();
    if p.1 * ba.0 - p.0 * ba.1 < 0.0 { -d } else { d }
}

/// Folds `p` into one of `n` mirrored wedges around the origin; the wedge
/// runs along +x.
fn fold(p: V, n: f32) -> V {
    let s = TAU / n;
    let a = (p.1.atan2(p.0) + s / 2.0).rem_euclid(s) - s / 2.0;
    let r = p.len();
    V(r * a.cos(), (r * a.sin()).abs())
}

/// Turns a distance into coverage, one pixel wide.
fn cov(d: f32, px: f32) -> f32 {
    (0.5 - d / px).clamp(0.0, 1.0)
}

// ---- the designs ----------------------------------------------------------------

fn bell_shape(p: V) -> f32 {
    let dome = circle(p, V(0.0, 0.16), 0.36);
    let skirt = trapezoid(p.sub(V(0.0, -0.12)), 0.56, 0.36, 0.28);
    let rim = rounded_box(p, V(0.0, -0.45), V(0.62, 0.08), 0.07);
    let knob = circle(p, V(0.0, 0.58), 0.1);
    dome.min(skirt).min(rim).min(knob)
}

fn snowflake(p: V) -> f32 {
    let q = fold(p, 6.0);
    let arm = segment(q, V(0.0, 0.0), V(0.6, 0.0), 0.045);
    let b1 = segment(q, V(0.3, 0.0), V(0.42, 0.13), 0.035);
    let b2 = segment(q, V(0.46, 0.0), V(0.54, 0.08), 0.03);
    arm.min(b1).min(b2)
}

/// Draws one ornament's body and pattern into `acc` at point `p`.
fn shade(design: Design, base: Rgb, p: V, px: f32, acc: &mut Px) {
    let r = p.len();
    let body = cov(r - 1.0, px);
    let rim_c = darken(base, 0.45);

    match design {
        Design::Globe => {
            // Glass: pale, see-through; then the snowflake and the base.
            acc.over(lighten(base, 0.15), body);
            let fall = [(-0.55, 0.35), (0.5, 0.5), (0.35, -0.25), (-0.3, -0.15), (0.05, 0.7), (-0.65, -0.05)];
            for (x, y) in fall {
                acc.over(SNOW, body * cov(circle(p, V(x, y), 0.05), px));
            }
            acc.over(SNOW, body * cov(snowflake(p.sub(V(0.0, 0.12))), px));
            let base_d = rounded_box(p, V(0.0, -0.95), V(0.9, 0.3), 0.1);
            acc.over(WOOD, body * cov(base_d, px));
            acc.over(lighten(WOOD, 0.25), body * cov(rounded_box(p, V(0.0, -0.68), V(0.8, 0.03), 0.03), px));
        }
        Design::Candy => {
            acc.over(SNOW, body);
            let u = (p.0 + p.1) * std::f32::consts::FRAC_1_SQRT_2;
            let period = 0.42;
            let m = ((u / period).rem_euclid(1.0) - 0.5).abs() * period;
            acc.over(base, body * cov(m - 0.1, px));
            // a thin darker edge on each stripe
            acc.over(darken(base, 0.25), body * cov((m - 0.1).abs() - 0.012, px) * 0.6);
        }
        _ => acc.over(base, body),
    }

    let pattern = match design {
        Design::Bauble | Design::Globe | Design::Candy => None,
        Design::Bell => {
            let d = bell_shape(p);
            // emblem with a light edge
            acc.over(lighten(base, 0.45), body * cov(d - 0.05, px));
            Some((darken(base, 0.3), d))
        }
        Design::Striped => {
            let d = ((p.1 - 0.32).abs() - 0.1).min((p.1 + 0.32).abs() - 0.1);
            Some((lighten(base, 0.7), d))
        }
        Design::Dotted => {
            let (sx, sy) = (0.44, 0.44 * 3f32.sqrt());
            let cell = |q: V| {
                let mx = q.0.rem_euclid(sx) - sx / 2.0;
                let my = q.1.rem_euclid(sy) - sy / 2.0;
                V(mx, my).len()
            };
            let d = cell(p).min(cell(V(p.0 + sx / 2.0, p.1 + sy / 2.0))) - 0.11;
            Some((darken(base, 0.4), d))
        }
        Design::Zigzag => {
            let k = 2.2;
            let tri = 2.0 * ((p.0 * k).rem_euclid(1.0) - 0.5).abs();
            let yc = 0.22 * (2.0 * tri - 1.0);
            let slope = 0.22 * 4.0 * k;
            let d = (p.1 - yc).abs() / (1.0 + slope * slope).sqrt() - 0.07;
            // a dark edge, so the band reads in grey scale too
            acc.over(darken(base, 0.55), body * cov(d - 0.05, px));
            Some((GOLD, d))
        }
        Design::Faceted => {
            let q = fold(p, 8.0);
            let spokes = (q.1 - 0.05).max(0.24 - r).max(r - 0.9);
            let ring = (r - 0.5).abs() - 0.05;
            let hub = circle(p, V(0.0, 0.0), 0.18);
            let d = spokes.min(ring).min(hub);
            acc.over(darken(base, 0.5), body * cov(d - 0.04, px));
            Some((lighten(base, 0.6), d))
        }
        Design::Star => {
            let ring = (r - 0.86).abs() - 0.045;
            acc.over(lighten(base, 0.5), body * cov(ring, px));
            let s = star5(p, 0.72, 0.45);
            acc.over(darken(base, 0.35), body * cov(s - 0.06, px));
            Some((lighten(base, 0.75), s))
        }
    };
    if let Some((c, d)) = pattern {
        acc.over(c, body * cov(d, px));
    }

    // Rim, for a clean silhouette against neighbours of any colour.
    let rim_w = (0.035f32).max(px * 0.9);
    acc.over(rim_c, cov((r - 1.0 + rim_w * 0.5).abs() - rim_w * 0.5, px) * 0.9);

    if design.has_cap() {
        let cap = rounded_box(p, V(0.0, 0.98), V(0.2, 0.1), 0.04);
        let loop_d = circle(p, V(0.0, 1.13), 0.055).abs() - 0.02;
        acc.over(darken(SILVER, 0.35), cov(loop_d, px));
        acc.over(GOLD, cov(cap, px));
        acc.over(darken(GOLD, 0.35), cov(cap.abs() - 0.012, px) * 0.8);
        for x in [-0.1, 0.0, 0.1] {
            acc.over(darken(GOLD, 0.25), cov(segment(p, V(x, 0.92), V(x, 1.04), 0.012), px) * 0.6);
        }
    }
}

/// Rasterizes one ornament design in `base` colour at `size` pixels.
pub fn render(design: Design, base: Rgb, size: usize) -> Sprite {
    let mut rgba = vec![0u8; size * size * 4];
    let scale = 2.0 * SPRITE_EXTENT / size as f32; // units per pixel
    let half = size as f32 / 2.0;
    for y in 0..size {
        for x in 0..size {
            let p = V((x as f32 + 0.5 - half) * scale, (half - (y as f32 + 0.5)) * scale);
            if p.len() > SPRITE_EXTENT + scale {
                continue;
            }
            let mut acc = Px::default();
            shade(design, base, p, scale, &mut acc);
            let i = (y * size + x) * 4;
            rgba[i..i + 4].copy_from_slice(&acc.to_u8());
        }
    }
    Sprite { size, rgba }
}

/// The shine and shadow laid over every ornament, without rotation: a soft
/// highlight up and to the left, a darker rim down and to the right. Same
/// layout as [`render`], so it lines up when drawn at the same size.
pub fn render_gloss(size: usize) -> Sprite {
    let mut rgba = vec![0u8; size * size * 4];
    let scale = 2.0 * SPRITE_EXTENT / size as f32;
    let half = size as f32 / 2.0;
    let (sn, cs) = (-PI / 6.0).sin_cos();
    for y in 0..size {
        for x in 0..size {
            let p = V((x as f32 + 0.5 - half) * scale, (half - (y as f32 + 0.5)) * scale);
            let body = cov(p.len() - 1.0, scale);
            if body <= 0.0 {
                continue;
            }
            let mut acc = Px::default();
            // shadow toward the lower right
            let off = p.sub(V(-0.3, 0.3)).len() / 1.3;
            let shadow = smooth(0.62, 1.0, off) * 0.42;
            acc.over([0.0, 0.02, 0.02], shadow * body);
            // highlight: a tilted soft ellipse
            let q = p.sub(V(-0.36, 0.42));
            let e = V(q.0 * cs - q.1 * sn, q.0 * sn + q.1 * cs);
            let ed = (e.0 / 0.36).powi(2) + (e.1 / 0.2).powi(2);
            acc.over([1.0, 1.0, 1.0], (1.0 - smooth(0.35, 1.0, ed)) * 0.42 * body);
            // a small bright spot
            let spot = circle(p, V(-0.5, 0.5), 0.07);
            acc.over([1.0, 1.0, 1.0], cov(spot, scale) * 0.75 * body);
            let i = (y * size + x) * 4;
            rgba[i..i + 4].copy_from_slice(&acc.to_u8());
        }
    }
    Sprite { size, rgba }
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Luminance of a straight-alpha pixel composited on black, 0..1.
pub fn luminance(px: [u8; 4]) -> f32 {
    let a = px[3] as f32 / 255.0;
    let c = |v: u8| v as f32 / 255.0;
    (0.2126 * c(px[0]) + 0.7152 * c(px[1]) + 0.0722 * c(px[2])) * a
}
