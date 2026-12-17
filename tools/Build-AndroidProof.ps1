[CmdletBinding()]
param(
    [string]$Ndk = (Join-Path $PSScriptRoot '..\output\android-sdk\ndk\27.2.12479018'),
    [string]$Gradle = 'gradle.bat',
    [switch]$Release
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$bin = (Resolve-Path (Join-Path $Ndk 'toolchains\llvm\prebuilt\windows-x86_64\bin')).Path
$settings = @{
    CC_aarch64_linux_android = (Join-Path $bin 'aarch64-linux-android26-clang.cmd')
    AR_aarch64_linux_android = (Join-Path $bin 'llvm-ar.exe')
    CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = (Join-Path $bin 'aarch64-linux-android26-clang.cmd')
    CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS = '-C link-arg=-Wl,-z,max-page-size=16384'
    CARGO_TARGET_DIR = (Join-Path $root 'output\android-target')
}
$old = @{}
foreach ($key in $settings.Keys) { $old[$key] = [Environment]::GetEnvironmentVariable($key) }
Push-Location $root
try {
    foreach ($key in $settings.Keys) { [Environment]::SetEnvironmentVariable($key,$settings[$key]) }
    cargo build --release --manifest-path src-tauri/core/Cargo.toml --target aarch64-linux-android
    if ($LASTEXITCODE -ne 0) { throw 'Rust ARM64 build failed.' }
    $lib = 'android-proof\src\main\jniLibs\arm64-v8a'
    New-Item -ItemType Directory -Force -Path $lib | Out-Null
    Copy-Item -LiteralPath 'output\android-target\aarch64-linux-android\release\libyour_brain_core.so' -Destination $lib
    $variant = if ($Release) { 'Release' } else { 'Debug' }
    if ($Release) {
        $admin = Join-Path $env:LOCALAPPDATA 'YourBrainAdmin'
        [void][IO.Directory]::CreateDirectory($admin)
        $store = Join-Path $admin 'mobile-signing.p12'
        $pass = Join-Path $admin 'mobile-signing.dpapi'
        if (!(Test-Path -LiteralPath $pass) -and !(Test-Path -LiteralPath $store)) {
            $random = New-Object byte[] 32
            $rng = [Security.Cryptography.RandomNumberGenerator]::Create()
            try { $rng.GetBytes($random) } finally { $rng.Dispose() }
            $secure = ConvertTo-SecureString -String ([Convert]::ToBase64String($random)) -AsPlainText -Force
            [IO.File]::WriteAllText($pass,(ConvertFrom-SecureString -SecureString $secure))
        }
        $env:YB_SIGN_STORE = $store
        $secure = ConvertTo-SecureString -String ([IO.File]::ReadAllText($pass))
        $env:YB_SIGN_PASS = [Net.NetworkCredential]::new('', $secure).Password
        if (!(Test-Path -LiteralPath $store)) {
            & (Join-Path $env:JAVA_HOME 'bin\keytool.exe') -genkeypair -alias your-brain -keyalg RSA -keysize 3072 -validity 12000 -storetype PKCS12 -keystore $store -storepass:env YB_SIGN_PASS -dname 'CN=Your Brain Android'
            if ($LASTEXITCODE -ne 0) { throw 'Mobile signing failed.' }
        }
    }
    & $Gradle -p android-proof "assemble$variant" --console plain
    if ($LASTEXITCODE -ne 0) { throw 'APK build failed.' }
    $apk = "android-proof\build\outputs\apk\$variant\BrainProof-$variant.apk".ToLowerInvariant()
    & (Join-Path $env:ANDROID_HOME 'build-tools\36.0.0\apksigner.bat') verify $apk
    if ($LASTEXITCODE -ne 0) { throw 'APK verification failed.' }
    Get-Item -LiteralPath $apk
} finally {
    if ($Release) { $env:YB_SIGN_PASS=$null; $env:YB_SIGN_STORE=$null }
    foreach ($key in $old.Keys) { [Environment]::SetEnvironmentVariable($key,$old[$key]) }
    Pop-Location
}
