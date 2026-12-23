//! Writes the app icons from the game's own ornament art:
//!
//! - `store/icon-512.png`: Google Play hi-res icon (512 x 512)
//! - `store/ios-icon-1024.png`: App Store icon (1024 x 1024, no transparency)
//! - `android/res/mipmap-*/ic_launcher.png`: launcher icons, 48 to 192 px
//! - `docs/ornaments/level-N.png`: each ornament on a transparent background,
//!   for the README
//!
//! Each size is drawn from scratch at that size (no downscaling), so small
//! icons stay sharp. Run: `cargo run --release --example store_assets`.
//! The feature graphic and screenshots come from the game itself
//! (`--screen feature`, `--shot`), since they need the bundled font.

use macroquad::texture::Image;
use ornament_jar::OrnamentTable;
use ornament_jar::art::{self, Sprite};
use ornament_jar::ornaments::parse_hex_color;

type Canvas = Vec<[f32; 4]>; // straight RGBA, 0..1

fn hex(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

fn over(dst: &mut [f32; 4], c: [f32; 3], a: f32) {
    let out_a = a + dst[3] * (1.0 - a);
    if out_a <= 0.0 {
        return;
    }
    for i in 0..3 {
        dst[i] = (c[i] * a + dst[i] * dst[3] * (1.0 - a)) / out_a;
    }
    dst[3] = out_a;
}

fn blit(canvas: &mut Canvas, n: usize, s: &Sprite, cx: f32, cy: f32) {
    let x0 = (cx - s.size as f32 / 2.0).round() as i64;
    let y0 = (cy - s.size as f32 / 2.0).round() as i64;
    for y in 0..s.size {
        for x in 0..s.size {
            let (tx, ty) = (x0 + x as i64, y0 + y as i64);
            if tx < 0 || ty < 0 || tx >= n as i64 || ty >= n as i64 {
                continue;
            }
            let p = s.pixel(x, y);
            if p[3] == 0 {
                continue;
            }
            let c = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0];
            over(&mut canvas[ty as usize * n + tx as usize], c, p[3] as f32 / 255.0);
        }
    }
}

/// One ornament at (`fx`, `fy`) with radius `fr`, all as fractions of the
/// icon size, with a soft shadow.
fn ornament(canvas: &mut Canvas, n: usize, table: &OrnamentTable, level: u8, fx: f32, fy: f32, fr: f32) {
    let def = table.def(level);
    let rgb = parse_hex_color(&def.color).unwrap();
    let r = fr * n as f32;
    let (cx, cy) = (fx * n as f32, fy * n as f32);
    // shadow
    for y in 0..n {
        for x in 0..n {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy - r * 0.12).powi(2)).sqrt() / r;
            if d < 1.25 {
                let a = (1.0 - ((d - 0.85) / 0.4).clamp(0.0, 1.0)) * 0.35;
                over(&mut canvas[y * n + x], [0.0, 0.03, 0.02], a);
            }
        }
    }
    let size = art::sprite_size(r);
    blit(canvas, n, &art::render(def.design(), rgb, size), cx, cy);
    blit(canvas, n, &art::render_gloss(size), cx, cy);
}

fn icon(n: usize, table: &OrnamentTable) -> Canvas {
    let inner = hex(0x24574a);
    let outer = hex(0x0b1f1a);
    let mut c: Canvas = (0..n * n)
        .map(|i| {
            let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32);
            let d = (((x - 0.5).powi(2) + (y - 0.42).powi(2)).sqrt() / 0.75).clamp(0.0, 1.0);
            let t = d * d;
            let m = |k: usize| inner[k] + (outer[k] - inner[k]) * t;
            [m(0), m(1), m(2), 1.0]
        })
        .collect();
    // a little snow
    let flakes = [(0.16, 0.18, 0.012), (0.85, 0.12, 0.010), (0.9, 0.45, 0.008), (0.1, 0.42, 0.009), (0.35, 0.1, 0.007)];
    for (fx, fy, fr) in flakes {
        let (cx, cy, r) = (fx * n as f32, fy * n as f32, (fr * n as f32).max(0.7));
        for y in 0..n {
            for x in 0..n {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let a = (r + 0.5 - d).clamp(0.0, 1.0) * 0.6;
                if a > 0.0 {
                    over(&mut c[y * n + x], hex(0xfdf8ef), a);
                }
            }
        }
    }
    ornament(&mut c, n, table, 5, 0.26, 0.64, 0.19); // candy orb
    ornament(&mut c, n, table, 2, 0.77, 0.67, 0.145); // blue bauble
    ornament(&mut c, n, table, 0, 0.71, 0.25, 0.085); // red bauble
    ornament(&mut c, n, table, 8, 0.5, 0.49, 0.27); // golden star, in front
    c
}

fn save(c: &Canvas, n: usize, path: &str) {
    // macroquad's exporter flips rows (it expects screen data), so flip first.
    let mut bytes = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let p = c[(n - 1 - y) * n + x];
            let i = (y * n + x) * 4;
            for k in 0..3 {
                bytes[i + k] = (p[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            bytes[i + 3] = 255; // store icons must be opaque
        }
    }
    if let Some(dir) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    Image { bytes, width: n as u16, height: n as u16 }.export_png(path);
    println!("wrote {path} ({n} x {n})");
}

/// One ornament with its shine, on a transparent background.
fn ornament_png(table: &OrnamentTable, level: u8, n: usize, path: &str) {
    let def = table.def(level);
    let rgb = parse_hex_color(&def.color).unwrap();
    let size = n;
    let base = art::render(def.design(), rgb, size);
    let gloss = art::render_gloss(size);
    let mut bytes = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (b, g) = (base.pixel(x, y), gloss.pixel(x, y));
            let ba = b[3] as f32 / 255.0;
            // The shine only shows where the ornament is.
            let ga = g[3] as f32 / 255.0 * ba;
            let i = ((n - 1 - y) * n + x) * 4; // exporter flips rows
            for k in 0..3 {
                let c = b[k] as f32 * (1.0 - ga) + g[k] as f32 * ga;
                bytes[i + k] = c.round().clamp(0.0, 255.0) as u8;
            }
            bytes[i + 3] = b[3];
        }
    }
    if let Some(dir) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    Image { bytes, width: n as u16, height: n as u16 }.export_png(path);
    println!("wrote {path} ({n} x {n})");
}

fn main() {
    let table = OrnamentTable::builtin();
    for level in 0..=table.max_level() {
        ornament_png(&table, level, 96, &format!("docs/ornaments/level-{level}.png"));
    }
    save(&icon(512, &table), 512, "store/icon-512.png");
    save(&icon(1024, &table), 1024, "store/ios-icon-1024.png");
    for (dir, n) in [("mdpi", 48), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)] {
        save(&icon(n, &table), n, &format!("android/res/mipmap-{dir}/ic_launcher.png"));
    }
}
