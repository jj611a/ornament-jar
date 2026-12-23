# Builds the Android APK on Windows.
#
# Needs: the Android SDK with an NDK (Android Studio installs both), Python,
# the Rust target (`rustup target add aarch64-linux-android`), and
# cargo-quad-apk from GitHub with the one-line Windows patch in this folder
# (see docs/DEVELOPMENT.md, "Android APK").
#
# Output: target\android-artifacts\release\apk\ornament-jar.apk

$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot\..\.."
Set-Location $root

if (-not $env:ANDROID_HOME) { $env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk" }
if (-not $env:NDK_HOME) {
    $ndk = Get-ChildItem "$env:ANDROID_HOME\ndk" -Directory | Sort-Object Name | Select-Object -First 1
    if (-not $ndk) { throw "No NDK under $env:ANDROID_HOME\ndk" }
    $env:NDK_HOME = $ndk.FullName
}
if (-not $env:JAVA_HOME) {
    $jbr = "$env:ProgramFiles\Android\Android Studio\jbr"
    if (Test-Path $jbr) { $env:JAVA_HOME = $jbr }
}
if ($env:JAVA_HOME) { $env:PATH = "$env:JAVA_HOME\bin;$env:PATH" }

# cargo-quad-apk runs `zip`, which Windows lacks: build the stand-in once.
$shimDir = "$root\target\tools"
$shim = "$shimDir\zip.exe"
if (-not (Test-Path $shim)) {
    New-Item -ItemType Directory -Force $shimDir | Out-Null
    rustc -O -o $shim "$PSScriptRoot\zip_shim.rs"
    if ($LASTEXITCODE -ne 0) { throw "could not build the zip stand-in" }
}
$env:ZIPADD = "$PSScriptRoot\zipadd.py"
$env:PATH = "$shimDir;$env:PATH"

Write-Host "SDK: $env:ANDROID_HOME"
Write-Host "NDK: $env:NDK_HOME"
cargo quad-apk build --release
if ($LASTEXITCODE -ne 0) { throw "APK build failed" }
Get-Item "target\android-artifacts\release\apk\ornament-jar.apk" | Format-List FullName, Length
