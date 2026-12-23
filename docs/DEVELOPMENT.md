# Ornament Jar: developer notes

The player-facing overview is in the [README](../README.md). This page is
for building, testing and changing the game.

A 2D physics merge puzzle in Rust. You drop ornaments into a jar, two
ornaments of the same level that touch merge into the next level, and the run
ends when the jar overflows.

- **Rendering, input, audio:** [macroquad] 0.4 (it builds for Android and iOS, starts fast and has few dependencies)
- **Physics:** [rapier2d] 0.36 (circle colliders with CCD)
- **Theme table:** `assets/ornaments.toml`. It is the one file that holds the names, radii, points, colours, patterns and spawn odds, and it is embedded at build time.
- **Text:** DejaVu Sans Bold (`assets/fonts`, free licence included), with Arabic joined by [ar-reshaper] and ordered right-to-left by [unicode-bidi].

Milestone 1 covered the jar, dropping, merging, overflow and score.
Milestone 2 adds:

- **Screens:** Home, Game, Pause, Game Over and Settings, plus a one-gesture tutorial on the first run.
- **Saving:** best score and settings, and the run in progress. You can quit and choose Continue later.
- **Settings:** sound effects, music, vibration and language (English or Arabic, with the layout mirrored for Arabic).
- **Background:** the game pauses and saves when the app goes to the background or the window is minimised.
- **Feel:** squash on landing, particles, a merge sound that rises in pitch with each level, vibration on big merges, a bumping score that counts up, and a golden-star moment (flash, banner, star burst, brief slow motion, chord, vibration).
- **Analytics:** `run_start`, `run_end` (score, max level, duration and a reason), `revive_shown` and `revive_used`.

Milestone 3 adds:

- **Art:** every ornament is drawn from code, with its own pattern: plain bauble with a cap, bell, stripes, dots, zigzag, candy stripes, glass facets, snow globe, star. A shine that does not rotate sits on top, so the light stays put while ornaments roll. There is also a gradient backdrop with slow snow, and glass highlights and a shadow on the jar. Nothing is copied from another game.
- **Ads, behind a stub** (`src/ads.rs`), **switched off**: the beta has no ads. Build with `--features ads` to turn the stub on. The rules from the brief are enforced and tested (in both builds), and no real ad network is connected.
  - one rewarded "continue" per run: the top half of the jar is cleared and play goes on
  - an interstitial at most every third game over, only when leaving the game-over screen, and not after a run where the player already watched the rewarded ad
  - nothing ever waits for an ad: while one loads, the button is dimmed; with no network or no ad, a short note appears and the other buttons work as usual
- **Consent** (only with `--features ads`): on first launch the game asks for personalized or non-personalized ads. Both buttons look the same, and no ad is requested before an answer. Change it any time in Settings › Ads.
- **Audio:** landing thuds get lower for bigger ornaments, the continue has its own sound, and music pauses during ads and while the app is in the background.
- **Store assets** (`store/`): app icons at every size, the feature graphic, five screenshots, the listing text in English and Arabic, Play Console answers and a privacy policy draft, all written for the ad-free version.

## Run it (Windows, macOS, Linux)

You need a recent stable Rust (the project uses the 2024 edition). From this folder:

```powershell
cargo run --release
```

| Action | Mouse / touch | Keyboard |
|---|---|---|
| Aim | press and drag | ← → |
| Drop | release | Space |
| Pause | the ❚❚ button at the top | Esc (Android: Back) |
| Back out of a menu | | Esc (Android: Back) |
| Debug overlay (fps, bodies, particles) | | F3 |
| Fill the jar with 80 non-merging ornaments (frame-rate check) | | B |

Saves go to `%APPDATA%\OrnamentJar` on Windows. On Android they go to the
app's private files folder, and on iOS to `Library/Application Support`. Pass
`--data <folder>` to use another folder.

### Self-play (checks without a person)

`--shot <file.png>` plays by itself, saves a screenshot and exits. It uses a
temporary save folder unless you pass `--data`, so your own saves are never
touched.

```powershell
cargo run --release -- --shot out.png --screen over --speed 4 --lang ar --size 450x800
```

- `--screen`: `home`, `play` (the default), `pause`, `over`, `settings`, `tutorial`, `star` (two snow globes merge into the golden star), `consent`, `revive` (the continue offer), `ad` (the rewarded ad playing), `revived` (after the continue), `interstitial`, or `feature` (the store's feature graphic; use `--size 1024x500`)
- `--ads online|offline|nofill|hang` (with `--features ads`): how the stub ad service behaves (`hang` never loads and must time out)
- `--consent ask|personal|general`: the consent answer to start with
- `--frames N`: how many frames to run before the screenshot
- `--continue`: continue the saved run instead of starting a new one
- `--lang en|ar`
- `--size WxH`: for example `450x800` (16:9) or `420x980` (21:9)
- `--autoplay`: self-play in a normal window that stays open

## Tests

```powershell
cargo test --release
```

There are 60 tests, all headless: Milestone 1's 20 in `tests/core.rs`, then
22 for Milestone 2 and 18 for Milestone 3.

Milestone 2:

- **Save and restore (`tests/m2.rs`):**
  - a played run saved to text and restored matches the original: score, ornaments, positions, velocities, spin, ages, overflow timer and spawner
  - the restored run deals the same next ornaments
  - the restored run keeps playing stably
  - the same round trip through files on disk
- **Corrupt saves:** 12 kinds of damaged file are each rejected for the right reason:
  - empty, garbage, truncated, one flipped byte
  - wrong version, wrong kind of file
  - NaN position, level 99, an ornament far outside the jar, an impossible spawner level
  - saved with a different ornament table, a wrong value type
  - Also: too many ornaments is rejected; a damaged file on disk gives a clean game and is deleted; a damaged profile gives default settings; a failed restore leaves the current game untouched.
- **Screens and analytics:** every allowed screen transition and the ones that must not happen; the analytics event lines and their bounded memory; the game-over event's fields.
- **Text (`tests/m2_feel.rs`):** every English and Arabic string has glyphs in the bundled font; Arabic is fully joined and reordered, and numbers stay left to right.
- **Contrast:** every text and background colour pair meets WCAG AA.
- **Sound:** merge pitch rises level by level, which is also measured on the synthesized audio; every sound is a valid WAV; the music loops without a click; all sounds synthesize in under 150 ms in the release build.
- **Feel:** particles stay in a fixed pool that never reallocates; the squash settles; a fall registers one landing and a resting pile none.

Milestone 3 (`tests/m3.rs`, plus a bracket check added to the Arabic test in `tests/m2_feel.rs`):

- **Ad pacing:** over 10 game overs the interstitial comes after the 3rd, 6th and 9th only, and never during play; if no ad was ready it waits for the next game over; it is skipped after a rewarded ad; the revive is offered once per run.
- **Stub ad service:**
  - a rewarded ad watched to the end grants the reward, once; closed early, it grants nothing
  - an ad is shown only once; asking again while one is ready keeps it
  - offline fails at once; no fill fails after loading; a hang times out; a failed load can be retried
  - no ad is requested before consent
- **Revive:** it clears exactly the ornaments in the top half, keeps the rest, gives no points, resets the overflow timer and plays on. A second overflow ends the run. It is refused while playing. A used revive survives save and restore, so quitting does not earn a second one.
- **Old saves:** Milestone 2 run and profile files still load, and an old profile triggers the consent question.
- **Screens:** consent from first launch and from Settings, and the revive transition.
- **Art:**
  - every level names a pattern, and an unknown pattern name is rejected
  - painted all in the same grey, every pair of levels still differs, so levels never rely on colour
  - sprites have clean transparent edges and a solid middle
  - all ornament art at phone size draws in about 50 ms (desktop, release build)
- **Audio:** landing thuds are measured falling in pitch as ornaments get heavier.
- **Arabic:** brackets inside Arabic text are mirrored, so "(2)" stays "(2)".

## Code map

| File | Role |
|---|---|
| `src/ornaments.rs` | loads and validates the theme table |
| `src/config.rs` | tuning (gravity, cooldown, danger line, merge pop, …) |
| `src/jar.rs` | Rapier world, jar walls, the pool of ornament bodies |
| `src/spawner.rs` | current and next ornament, odds, cooldown |
| `src/merge.rs` | merge resolver: plans disjoint pairs and locks both bodies |
| `src/overflow.rs` | overflow monitor |
| `src/score.rs` | score, max level, the count-up display |
| `src/state.rs` | state machines: the run (Playing, GameOver) and the screens |
| `src/game.rs` | one run: fixed 60 Hz steps, deferred merges, events, snapshot and restore |
| `src/save.rs` | profile and run save files: versioned, checksummed, validated, written atomically |
| `src/analytics.rs` | analytics events, a log sink, bounded memory, no network |
| `src/audio.rs` | sound synthesis (no audio files) |
| `src/feel.rs` | particle pool and the squash effect |
| `src/i18n.rs` | English and Arabic text, and Arabic shaping |
| `src/theme.rs` | brand colours and the contrast check |
| `src/ads.rs` | ad pacing rules, the `AdService` interface, the stub, consent |
| `src/art.rs` | ornament art from distance functions: patterns and shine |
| `examples/store_assets.rs` | draws the app icons |
| `store/` | listing text, privacy policy draft, icons, feature graphic, screenshots |
| `src/app/` | macroquad front end: screens, menus, ads and consent screens (`mod.rs`), drawing and the art upload (`render.rs`), buttons (`ui.rs`), text with wrapping (`text.rs`), sound playback (`sound.rs`), platform code for save folder, vibration and background events (`platform.rs`) |

How the physics follows the brief:

- Bodies are never scaled. A size change replaces the ball shape's radius, and the mass is recomputed straight away.
- Merges are planned after the Rapier step has finished and applied outside it. Both bodies are locked before anything else happens.
- A merged ornament starts at its parents' size and grows to its own size over 0.1 s. That way it never appears at full size overlapping its neighbours, which is what causes explosive separation.
- CCD is on for every ornament, restitution is 0.05, the solver runs 6 iterations, and resting bodies go to sleep.

How saving works:

- **Two files:** `profile.sav` holds best score and settings; `run.sav` holds the run in progress. A damaged run never costs the best score.
- **Format:** each file starts with a header line giving the kind, the version and an FNV-1a checksum of the body. The body is TOML.
- **Loading:** checks the header, version and checksum, parses the body, then range-checks every value. Anything wrong starts a clean game, and a damaged run file is deleted.
- **Writing:** goes to a temporary file that is then renamed over the old one, so a crash mid-write keeps the previous save.
- **When the run is saved:** on pause, on going to the background, on Home, on quit, and every 4 s of play. It is cleared at game over.

Decisions I made where the brief was open:

- **Danger line:** it sits 8% of the **jar height** below the top.
- **Accumulated overflow:** the timer fills while anything is overflowing and drains at the same rate while nothing is.
- **Safe areas:** fixed margins (3.5% at the top, 3% at the bottom) rather than the phone's real insets. Reading real insets needs Android's WindowInsets API, which I have not wired up.
- **Sound:** every sound, including a 40 s music-box loop, is synthesized when the game starts, so there are no audio files and nothing is copied. Milestone 3 can swap in recorded sounds under the same names. The music is built on a background thread so it never delays the first frame.
- **Haptics:** Android uses the Vibrator service through JNI, which needs the VIBRATE permission (declared in `Cargo.toml`; Android grants it at install). iOS has no vibration yet.
- **Abandoned runs:** "New game" over a saved run, and Restart from Pause, both send `run_end` with the reason `abandoned` or `restart`. Going Home keeps the run for Continue, so it sends nothing.
- **Numbers in Arabic:** scores use Western digits.
- **What the continue does:** it removes every ornament whose top is above half the jar height (`revive_clear_from` in `src/config.rs`). No points are given for them.
- **When a run "ends" for analytics:** at a game over with the continue on offer, `run_end` is sent only once the player turns it down (Play again, Home or quitting). If they take it, the run goes on and ends later. The best score is saved at the game over either way.
- **Art size:** sprites are drawn for the actual screen size on a worker thread, and redrawn after a resize. Flat circles stand in for the first few frames.

## Ads: swapping the stub for a real SDK

Ads are off unless the game is built with `--features ads`
(`cargo run --release --features ads`). Without it there is no consent
question, no continue offer, no interstitial and no Ads row in Settings. The
ad tests run in both builds.

The game only talks to the `AdService` trait in `src/ads.rs`. Everything
returns at once, and the game checks `load_state` and `update` every frame.
To connect a real network (for example AdMob):

1. Write a type that implements `AdService` and forwards to the SDK through
   JNI on Android (the same way `src/app/platform.rs` calls the Vibrator):
   `request` → load, `load_state` → loaded / failed, `show` → show,
   `update` → report the SDK's "reward earned" and "dismissed" callbacks.
   The SDK draws its own ad screen, so `draw_ad` is only for the stub.
2. Map `Consent::NonPersonalized` to the SDK's non-personalized ads setting.
   For players in the EEA and UK, use the network's own consent form (for
   AdMob, Google's User Messaging Platform) in place of the stub's question,
   and store its answer in `Profile::consent`.
3. Create it in `run()` in place of `StubAdService::new`.
4. Fill in the data-safety answers and privacy policy in `store/`.

## Store assets

All images are drawn by the game's code. To redraw them after an art change:

```powershell
cargo run --release --example store_assets
```
```powershell
cargo run --release -- --screen feature --shot store/feature-graphic.png --size 1024x500 --frames 30
```

Screenshots: `--shot store/screenshots/<name>.png --size 540x960` with
`--screen play`, `star --frames 42`, `revive --speed 4`, `settings`, and
`--lang ar`. The launcher icons in `android/res` are packed into the APK
(`res` and `icon` in `Cargo.toml`).

## Android APK export guide

The tool is `cargo-quad-apk`. The settings are already in `Cargo.toml` under
`[package.metadata.android]`: portrait, fullscreen, arm64.

### Windows (the way the beta APK was built)

What you need:

- Android Studio, or the SDK command-line tools, with an NDK installed
  (built with NDK 27.0 and build-tools 36.1)
- Python (used by the `zip` stand-in)
- the Rust target: `rustup target add aarch64-linux-android`
- `cargo-quad-apk` from GitHub, with one patch. The crates.io release
  (0.1.4) cannot read the 2024 edition, and the GitHub version calls `d8`
  where Windows has `d8.bat`. `tools/apk/cargo-quad-apk-windows.patch` is
  that one-line fix:
  ```powershell
  git clone https://github.com/not-fl3/cargo-quad-apk $env:TEMP\cargo-quad-apk
  ```
  ```powershell
  git -C $env:TEMP\cargo-quad-apk apply "$PWD\tools\apk\cargo-quad-apk-windows.patch"
  ```
  ```powershell
  cargo install --path $env:TEMP\cargo-quad-apk
  ```

Then build:

```powershell
.\tools\apk\build-apk.ps1
```

The script finds the SDK, NDK and Android Studio's Java, builds a small
`zip.exe` stand-in (cargo-quad-apk shells out to `zip`, which Windows
lacks), and writes `target\android-artifacts\release\apk\ornament-jar.apk`,
signed with the debug key in `%USERPROFILE%\.android`.

Two things learned getting it to run:

- **No multisampling on Android.** miniquad aborts with `cfg_count > 0` when
  the phone has no graphics mode with the requested sample count, so
  `src/main.rs` asks for 4x only on desktop.
- **Keep the default app ID** (`rust.ornament_jar`). Setting
  `package_name` makes this cargo-quad-apk look for a native library of the
  wrong name, and the app crashes at start.

### Docker (not tried)

```powershell
docker run --rm -v ${PWD}:/root/src -w /root/src notfl3/cargo-apk cargo quad-apk build --release
```

The image's cargo may be older than the 2024 edition this project uses.

### Quick check without the SDK

This only checks that the Android code compiles. It builds no APK.

```powershell
rustup target add aarch64-linux-android
```
```powershell
cargo check --release --target aarch64-linux-android
```

### Install on a phone

Turn on USB debugging on the phone, plug it in, then:

```powershell
adb install -r target\android-artifacts\release\apk\ornament-jar.apk
```

To see logs (start-up time, screen changes, saves, analytics events):
`adb logcat -v brief SAPP:V "*:S"`

### Store builds

The beta is signed with this PC's debug key. Phones accept updates only from
the same key, so before wider testing, make a real keystore, keep it safe,
and sign every build with it.

- Add the other `build_targets` (armv7, x86, x86_64) and increase `version_code`.
- Build with `cargo quad-apk build --release --nosign`, then sign with your own
  keystore: `keytool -genkey …`, then `apksigner sign --ks my.keystore …`.
- Google Play wants an `.aab`. The macroquad guide converts the APK with
  `aapt2 convert` and `bundletool build-bundle`.

[macroquad]: https://macroquad.rs
[rapier2d]: https://rapier.rs
[ar-reshaper]: https://crates.io/crates/ar-reshaper
[unicode-bidi]: https://crates.io/crates/unicode-bidi
