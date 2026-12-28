Your Brain - Windows and Android

Windows/: Use the setup EXE for a per-user installation, or extract the
portable ZIP and run Your Brain.exe. Close the app before upgrading.
Windows x64 and Microsoft Edge WebView2 are required. Windows builds are
unsigned; the installer can download WebView2 when needed.

Android/: Install the APK on an ARM64 phone running Android 8 or later.
Release APKs use the original Your Brain signing key and update the existing
app while retaining its data. Back up your notes before upgrading; do not
uninstall the app to upgrade it.

Development packages contain a TEST APK with a separate application ID and
storage. It does not update the production app. Its debug signing key can
change between CI runs; replacing a previous test installation may require
uninstalling that test app and losing its test data.

RELEASE-NOTES.md describes this version. SHA256SUMS.txt lists the binary
checksums. No credentials, workspace data or signing keys are included.
