//! A stand-in for `zip.exe` on Windows, where cargo-quad-apk shells out to
//! `zip -u <apk> <file>`. It forwards to `zipadd.py` next to this file's
//! build output (the build script passes its path in ZIPADD).
use std::process::{Command, exit};

fn main() {
    let script = std::env::var("ZIPADD").expect("ZIPADD must point at zipadd.py");
    let status = Command::new("python")
        .arg("-I")
        .arg(script)
        .args(std::env::args().skip(1))
        .status()
        .expect("python not found on PATH");
    exit(status.code().unwrap_or(1));
}
