# Your Brain for Android

Install **Your Brain Android.apk** on an ARM64 phone running Android 8 or later. This signed app uses its own storage and installs separately from the old proof. Any saved proof notes stay with that installation. Keep it until any unsent work is backed up.

## Start offline

Choose **Capture a thought**. The first nonblank line supplies the title. **Save** writes to local SQLite. Search across thought titles, document names and Markdown. Tap any document to read it in full and select **Edit** to make changes. Switch between **Write** and **Preview**, then tap **Save**. Back preserves an unfinished draft per workspace. If a note changed while you were editing it, use **Save as new thought** to keep both versions.

Tap the workspace name and select **•••** to rename or delete a workspace. Linked devices receive the change on sync. Open **Recently deleted** in the workspace list to restore within 30 days. Use **Sync → Open from cloud** for workspaces you have not downloaded.

## Use the same workspace on three devices

For USB pairing on the issuing PC, unlock the Android phone, authorize USB debugging and open **Sync → Pair over USB**. Within 90 seconds, run `& '.\Copy-YourBrainToken.ps1' -Usb` from the Windows release folder. Connect just one phone. The helper uses ADB to read the temporary code and send the protected Android setup token directly to the app. Confirm the device name and group on the phone. Turn off USB debugging when finished.

1. On one Windows PC, go to **CTRL+, → Workspace sync & devices**. Pair with a token and publish the existing workspace once.
2. On the other PC use a separate token, then choose **Cloud → Download**.
3. On the phone, tap **Sync** and paste its own setup token or a single-use invitation. Choose **Connect device → Open from cloud**, then tap the published workspace to download it. Publishing a local workspace with a matching name creates a separate workspace.
4. To invite another device, use **Sync → Devices → Invite another device** and copy it privately. Each invitation works once within ten minutes and grants full group access, including the ability to invite others. The first device needs an admin-issued token. See the Firebase setup guide for recovery and revocation.

Local saves work offline. Changes batch for ten minutes from the first unsynced edit. Android can delay background work. Reopen the app after a force-stop. Use **Sync now** on the sending and receiving devices for an immediate check. Keep a backup before uninstalling, which removes local notes, pending edits and the encrypted credential.

The phone uses the shared Windows sync engine and Android Keystore. Use Windows to manage thought status, pins, dependencies, reminders, multiple panels and conflict resolution. Phone search uses literal text with SQLite case folding. Markdown rendering supports common formatting and leaves external images unloaded.

## Building updates

From the project root, set ANDROID_HOME and JAVA_HOME, then run `tools/Build-AndroidProof.ps1 -Release` with Gradle 8.9, JDK 21, SDK platform 35, build tools 36.0.0, NDK 27.2.12479018 and Rust target aarch64-linux-android. Use -Gradle and -Ndk for explicit paths. Keep the original signing key at %LOCALAPPDATA%\YourBrainAdmin\mobile-signing.p12 and its Windows-protected password mobile-signing.dpapi. Back up the key and password securely before moving or reinstalling the build PC. A different signing key cannot update the existing installation.

Android now takes its version name from the root package.json. The version code is major × 10000 + minor × 100 + patch (minor and patch must be below 100); 1.8.0 is 10800, above the previous 1.6.0 code 160. GitHub Actions builds ARM64 APKs with the same Rust core as Windows. Tagged releases use the original signing key stored in encrypted Actions secrets and include the APK alongside Windows files in one release ZIP. Ordinary branch builds use a separately installed debug app named Your Brain Test. For an installable production candidate, run the Build workflow manually with signed_android enabled; this does not publish a release.
