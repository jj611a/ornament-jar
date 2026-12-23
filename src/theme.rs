//! Brand colours from the brief, and the WCAG contrast check that keeps text
//! readable on them.

pub const PINE: u32 = 0x0b1f1a; // night pine background
pub const SNOW: u32 = 0xfdf8ef; // text
pub const CRANBERRY: u32 = 0xe23b3b;
pub const GOLD: u32 = 0xf6c453;
/// Dimmed snow for secondary labels on the background.
pub const SNOW_DIM: u32 = 0xc9c4ba;
/// Darker cranberry used behind snow text (cranberry itself is too light
/// for small snow text to pass AA).
pub const CRANBERRY_DEEP: u32 = 0xa8232a;
/// Raised panels and secondary buttons.
pub const PANEL: u32 = 0x163a31;

pub fn rgb(c: u32) -> [f32; 3] {
    [
        ((c >> 16) & 0xff) as f32 / 255.0,
        ((c >> 8) & 0xff) as f32 / 255.0,
        (c & 0xff) as f32 / 255.0,
    ]
}

/// WCAG 2.x relative luminance.
pub fn luminance(c: u32) -> f32 {
    let lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let [r, g, b] = rgb(c);
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

pub fn contrast(a: u32, b: u32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Every text/background pair the UI uses, with the ratio it must reach:
/// 4.5 for normal text, 3.0 for large text (≥ 24 px, or ≥ 18.7 px bold).
pub const TEXT_PAIRS: [(&str, u32, u32, f32); 8] = [
    ("body text on background", SNOW, PINE, 4.5),
    ("secondary labels on background", SNOW_DIM, PINE, 4.5),
    ("score and highlights", GOLD, PINE, 4.5),
    ("primary button label", PINE, GOLD, 4.5),
    ("secondary button label", SNOW, PANEL, 4.5),
    ("danger button label", SNOW, CRANBERRY_DEEP, 4.5),
    ("large warning text", CRANBERRY, PINE, 3.0),
    ("panel labels", SNOW_DIM, PANEL, 4.5),
];
