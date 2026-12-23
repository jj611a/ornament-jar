<p align="center">
  <img src="store/feature-graphic.png" alt="Ornament Jar: drop, merge, make the golden star" width="100%">
</p>

<p align="center">
  <a href="https://github.com/jj611a/ornament-jar/releases/download/v0.3.0-beta.1/ornament-jar-0.3.0-beta.1.apk"><img src="https://img.shields.io/badge/Download-Android%20APK-3ddc84?style=for-the-badge&logo=android&logoColor=white" alt="Download the Android APK"></a>
</p>

<p align="center">
  <a href="https://github.com/jj611a/ornament-jar/releases"><img src="https://img.shields.io/github/v/release/jj611a/ornament-jar?include_prereleases&label=beta&color=f6c453" alt="Latest beta"></a>
  <img src="https://img.shields.io/badge/made%20with-Rust-e23b3b?logo=rust" alt="Made with Rust">
  <img src="https://img.shields.io/badge/ads-none-0b1f1a" alt="No ads">
  <img src="https://img.shields.io/badge/works-offline-0b1f1a" alt="Works offline">
</p>

**Ornament Jar** is a cosy physics puzzle. Drop festive ornaments into a
glass jar. When two of the same kind touch, they merge into the next, bigger
one. Keep going until you make the golden star, without letting the jar
overflow.

No ads, no in-app purchases, no account, no internet needed.

## Screenshots

<p align="center">
  <img src="store/screenshots/1-play.png" width="19%" alt="Playing">
  <img src="store/screenshots/2-golden-star.png" width="19%" alt="Making the golden star">
  <img src="store/screenshots/3-game-over.png" width="19%" alt="Game over with a new best score">
  <img src="store/screenshots/4-arabic.png" width="19%" alt="Playing in Arabic">
  <img src="store/screenshots/5-settings.png" width="19%" alt="Settings">
</p>

## How to play

1. **Drag** to aim, **let go** to drop the ornament.
2. Two ornaments of the **same kind** that touch merge into the next one up.
3. Don't let ornaments sit **above the dashed line**: if they stay there for
   2 seconds, the jar overflows and the run ends.

Every ornament has its own pattern, so you can tell them apart without
relying on colour:

| | | | | | | | | |
|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| <img src="docs/ornaments/level-0.png" width="40"> | <img src="docs/ornaments/level-1.png" width="44"> | <img src="docs/ornaments/level-2.png" width="48"> | <img src="docs/ornaments/level-3.png" width="52"> | <img src="docs/ornaments/level-4.png" width="56"> | <img src="docs/ornaments/level-5.png" width="60"> | <img src="docs/ornaments/level-6.png" width="64"> | <img src="docs/ornaments/level-7.png" width="68"> | <img src="docs/ornaments/level-8.png" width="72"> |
| Red bauble | Gold bell | Blue bauble | Silver bauble | Green bauble | Candy orb | Plum glass | Snow globe | **Golden star** |
| — | +20 | +60 | +120 | +200 | +300 | +420 | +560 | +720 |

Merge two golden stars and they both vanish for **+1000**.

## Install the beta on your phone

1. On your Android phone, open the
   [**download link**](https://github.com/jj611a/ornament-jar/releases/download/v0.3.0-beta.1/ornament-jar-0.3.0-beta.1.apk)
   (or the [release page](https://github.com/jj611a/ornament-jar/releases/tag/v0.3.0-beta.1)).
2. Open the downloaded `ornament-jar-0.3.0-beta.1.apk`. If Android asks,
   allow your browser to **install unknown apps**.
3. If Google Play Protect warns that it doesn't recognise the app, choose
   **More details → Install anyway**. That warning appears for any app that
   isn't from the Play Store.

Needs Android 8.0 or newer on a 64-bit (ARM64) phone, which covers nearly
every phone from the last several years.

## Features

- **Real physics** with [rapier2d]: ornaments roll, stack and settle, with no jitter or explosive overlaps
- **Hand-made look, drawn in code:** every ornament, the icon and the store art are generated from the game's own art code, with nothing copied
- **Sounds made in code**, including a music-box tune, and haptics on big merges
- **Your run is saved:** leave any time, even if the app is closed, and continue later
- **English and Arabic**, with the whole layout mirrored for Arabic
- **Accessible:** text meets WCAG AA contrast, and levels differ by pattern as well as colour
- **Tiny and fast:** a 1.9 MB download that starts in well under a second

## Build from source

You need a recent stable [Rust](https://rustup.rs) (the project uses the 2024 edition).

```powershell
git clone https://github.com/jj611a/ornament-jar
```
```powershell
cd ornament-jar; cargo run --release
```

On desktop, the mouse stands in for your finger. Run the tests with
`cargo test --release` (60 tests, all headless).

To build the Android APK yourself, see
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md#android-apk-export-guide). It also
covers the code layout, the physics and save design, self-play screenshots,
and how the (switched-off) ad code works.

## Built with

[macroquad] for graphics, input and audio, [rapier2d] for physics,
[ar-reshaper] and [unicode-bidi] for Arabic text, and DejaVu Sans Bold
(licence in `assets/fonts`).

## Status

This is a **test beta**. It has been run on an Android 16 emulator, not yet on
a physical phone. If something looks or feels wrong, please
[open an issue](https://github.com/jj611a/ornament-jar/issues) with your phone
model.

[macroquad]: https://macroquad.rs
[rapier2d]: https://rapier.rs
[ar-reshaper]: https://crates.io/crates/ar-reshaper
[unicode-bidi]: https://crates.io/crates/unicode-bidi
