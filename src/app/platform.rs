//! What differs between desktop, Android and iOS: where saves live, logging,
//! vibration, and the app going to the background.

use std::path::PathBuf;

use macroquad::miniquad;

/// Writes a line to the log (logcat tag `SAPP` on Android, stdout elsewhere).
pub fn log(msg: &str) {
    #[cfg(target_os = "android")]
    {
        if let Ok(c) = std::ffi::CString::new(msg) {
            unsafe { miniquad::native::android::console_info(c.as_ptr()) };
        }
    }
    #[cfg(not(target_os = "android"))]
    println!("{msg}");
}

/// The folder for save files. `override_dir` comes from `--data`.
pub fn data_dir(override_dir: Option<PathBuf>) -> PathBuf {
    if let Some(d) = override_dir {
        return d;
    }
    #[cfg(target_os = "android")]
    {
        if let Some(d) = android::files_dir() {
            return d;
        }
        // Without it nothing can be saved; the game still runs.
        return PathBuf::from(".");
    }
    #[cfg(target_os = "ios")]
    {
        // The app's sandbox home; Library/Application Support is not backed
        // up to the user's files and is the place for app data.
        if let Some(h) = std::env::var_os("HOME") {
            return PathBuf::from(h).join("Library").join("Application Support").join("OrnamentJar");
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(a) = std::env::var_os("APPDATA") {
            return PathBuf::from(a).join("OrnamentJar");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(h) = std::env::var_os("HOME") {
            return PathBuf::from(h).join("Library").join("Application Support").join("OrnamentJar");
        }
    }
    #[cfg(all(unix, not(any(target_os = "android", target_os = "ios", target_os = "macos"))))]
    {
        if let Some(x) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(x).join("ornament-jar");
        }
        if let Some(h) = std::env::var_os("HOME") {
            return PathBuf::from(h).join(".local").join("share").join("ornament-jar");
        }
    }
    #[allow(unreachable_code)]
    PathBuf::from(".")
}

/// A short vibration. Does nothing where there is no vibrator (desktop) or
/// where it is not wired yet (iOS).
pub fn vibrate(ms: u32) {
    #[cfg(target_os = "android")]
    android::vibrate(ms);
    #[cfg(not(target_os = "android"))]
    let _ = ms;
}

/// Watches for the window being minimized / the app going to the
/// background, through macroquad's input-event forwarding.
pub struct Lifecycle {
    subscriber: usize,
    events: Events,
}

#[derive(Default)]
struct Events {
    backgrounded: bool,
    foregrounded: bool,
}

impl miniquad::EventHandler for Events {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    fn window_minimized_event(&mut self) {
        self.backgrounded = true;
    }
    fn window_restored_event(&mut self) {
        self.foregrounded = true;
    }
}

impl Lifecycle {
    pub fn new() -> Self {
        Self {
            subscriber: macroquad::input::utils::register_input_subscriber(),
            events: Events::default(),
        }
    }

    /// Returns (went to background, came back) since the last call.
    pub fn poll(&mut self) -> (bool, bool) {
        macroquad::input::utils::repeat_all_miniquad_input(&mut self.events, self.subscriber);
        let r = (self.events.backgrounded, self.events.foregrounded);
        self.events = Events::default();
        r
    }
}

#[cfg(target_os = "android")]
mod android {
    //! JNI calls into the running Activity. Both run on the game thread,
    //! which miniquad has attached to the JVM.

    use std::path::PathBuf;

    use macroquad::miniquad::native::android::{ACTIVITY, attach_jni_env, ndk_sys};
    use macroquad::miniquad::{call_object_method, call_void_method, get_utf_str};

    /// Clears a pending Java exception; returns true if there was one.
    unsafe fn clear_exception(env: *mut ndk_sys::JNIEnv) -> bool {
        unsafe {
            if (**env).ExceptionCheck.unwrap()(env) != 0 {
                (**env).ExceptionClear.unwrap()(env);
                return true;
            }
        }
        false
    }

    /// `activity.getFilesDir().getAbsolutePath()`: private app storage,
    /// kept until the app is uninstalled.
    pub fn files_dir() -> Option<PathBuf> {
        unsafe {
            if ACTIVITY.is_null() {
                return None;
            }
            let env = attach_jni_env();
            let file = call_object_method!(env, ACTIVITY, "getFilesDir", "()Ljava/io/File;");
            if clear_exception(env) || file.is_null() {
                return None;
            }
            let path = call_object_method!(env, file, "getAbsolutePath", "()Ljava/lang/String;");
            if clear_exception(env) || path.is_null() {
                return None;
            }
            let s = get_utf_str!(env, path);
            (**env).DeleteLocalRef.unwrap()(env, path);
            (**env).DeleteLocalRef.unwrap()(env, file);
            Some(PathBuf::from(s))
        }
    }

    /// `((Vibrator) activity.getSystemService("vibrator")).vibrate(ms)`.
    /// Needs the VIBRATE permission (declared in Cargo.toml). The plain
    /// `vibrate(long)` is deprecated but still works on current Android.
    pub fn vibrate(ms: u32) {
        unsafe {
            if ACTIVITY.is_null() {
                return;
            }
            let env = attach_jni_env();
            let name = (**env).NewStringUTF.unwrap()(env, c"vibrator".as_ptr());
            let vib = call_object_method!(
                env,
                ACTIVITY,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                name
            );
            (**env).DeleteLocalRef.unwrap()(env, name);
            if clear_exception(env) || vib.is_null() {
                return;
            }
            call_void_method!(env, vib, "vibrate", "(J)V", ms as ndk_sys::jlong);
            clear_exception(env);
            (**env).DeleteLocalRef.unwrap()(env, vib);
        }
    }
}
