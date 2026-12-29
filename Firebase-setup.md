# Your Brain 1.6 · Firebase Spark setup

**Version 2:** use [encrypted-group onboarding and recovery](docs/CLOUD-ENCRYPTION.md) and the [2.0.0 upgrade instructions](Release-2.0.0.md). Normal setup now creates or joins groups in the app with QR invitations, one shared OpenRouter key and a recovery kit. The administrator-issued tokens and procedures below describe legacy setup; they do not distribute encrypted-group keys.

Your Brain starts local. Open **CTRL+, → Workspace sync & devices** on Windows, or **Sync** on Android. Use CTRL+SHIFT+Y on Windows to sync the active linked workspace. Pairing alone uploads nothing.

## Initial setup and invitations

On the administrator PC, run the command below to copy an already issued setup token for Windows 1, Windows 2 or the Android phone. It uses Windows data protection under the original Windows account. If the setup token has expired, the helper issues a fresh identity using the original admin JSON. Reissuing a token leaves earlier paired devices active. Use -Check to list the device IDs without copying credentials.

```powershell
& 'C:\My\your-brain\release\1.6.1\Copy-YourBrainToken.ps1'
```

Paste each device's own token into **Connect** on that device. Transfer tokens privately and clear clipboard history. Publish your existing workspace on one device only. On the others choose **Cloud** on Windows or **Sync → Open from cloud** on Android and download it.

To pair the Android phone directly by USB, open **Sync → Pair over USB** on the phone and run the command above with `-Usb` on the issuing PC. This requires ADB and one authorized phone. The helper reads the temporary code itself and skips the clipboard.

For future devices choose **Devices → Invite another device** on any full-access PC or phone. Paste the resulting `yb2.` invitation into the new device within ten minutes. It is single-use. The [Firebase anonymous authentication API](https://firebase.google.com/docs/reference/rest/auth) provides a separate identity behind the scenes. No login screen appears. A [single Firestore commit](https://firebase.google.com/docs/firestore/security/rules-conditions) both consumes the invitation and grants membership. The invitation gives access to every present and future published workspace in the group, including the ability to issue further invitations. Restricted devices cannot invite. To limit a device to specific workspaces, issue a scoped admin token instead.

Each device is independently revocable. Blocking an issuer invalidates its outstanding invitations. Already paired descendants retain access until separately revoked. To bootstrap a fresh group or recover after losing all devices, use the admin PC command in section 3. Do not distribute the service account JSON.

## 1 · Prepare the project once

1. Create or select **your-brain** in the [Firebase console](https://console.firebase.google.com/). Stay on the **Spark** plan. Firebase may add a suffix to the project ID. The script reads the actual ID from the downloaded key.
2. Open **Authentication** and choose **Get started** if prompted. Enable the Anonymous provider for device invitations. No Google or email/password provider is necessary. Register a Web app under **Project settings → General → Your apps** if necessary. Skip Hosting. Find the `apiKey` value in the app’s [SDK configuration](https://firebase.google.com/docs/projects/api-keys). You will paste this Web API key into PowerShell.
3. Create the default **Cloud Firestore** database, Standard edition, in production mode. Choose the region where you want notes stored. Under **Firestore Database → Rules**, publish the contents of the supplied `firestore.rules` file. Use a dedicated project. Replacing rules on a shared project can affect other apps. Never make the database public. [Firestore setup](https://firebase.google.com/docs/firestore/quickstart)
4. Open **Project settings → Service accounts → Firebase Admin SDK → Generate new private key**. Save the JSON only on the trusted admin PC, outside the source tree and cloud-synced folders. Protect this file. It can grant administrative access. Never send the JSON to another computer, paste it into Your Brain or put it in chat. [Firebase service account setup](https://firebase.google.com/docs/admin/setup)

The PowerShell script needs neither Node nor Python. It signs a custom token locally. It never uploads the key. The Web API key and the JSON must belong to the same project. If restricting the Web API key, allow the Identity Toolkit and Secure Token APIs for this desktop client.

## 2 · Optional live three-device check

Run in **Windows PowerShell 5.1 or PowerShell 7** on the admin computer. Use the path where you saved your own JSON.

```powershell
$serviceAccount = 'C:\Private\your-brain-admin.json'
& 'C:\My\your-brain\tools\New-YourBrainToken.ps1' -ServiceAccount $serviceAccount -TestDevices 3
```

Paste the Web API key when prompted. The script creates a random test group and three fresh UIDs. Windows protects the local file `%LOCALAPPDATA%\YourBrainAdmin\test-devices.dpapi` for your Windows user. No token is displayed. The tokens are valid for pairing for 55 minutes. Run the command again if they expire. A new run replaces only the test bundle.

The developer check uses three temporary databases and an isolated test group. It creates three test identities and writes sample notes in the specified Firebase project. It leaves the test workspace empty on success. It never reads your actual SQLite database. It exercises the live service only when explicitly run. From the source directory with Rust and the Windows development dependencies installed, the command is

```powershell
$env:CARGO_TARGET_DIR = 'C:\My\your-brain\src-tauri\target\v1'
cargo test --manifest-path 'C:\My\your-brain\src-tauri\Cargo.toml' cloud::tests::live_spark_group -- --ignored
```

To clean up afterwards, delete just the three test UIDs from Firebase Authentication and the matching test group’s workspace documents from Firestore. Firebase does not automatically delete subcollections when a parent is deleted. No real workspace should ever be published to a test group.

## 3 · Issue a first or recovery token

Run the script on the **admin PC** each time. The following command creates the first device. Save the UID that it prints for later revocation.

```powershell
$serviceAccount = 'C:\Private\your-brain-admin.json'
& 'C:\My\your-brain\tools\New-YourBrainToken.ps1' -ServiceAccount $serviceAccount -Device 'Home PC' -Copy
```

Paste the copied `yb1.` token into **CTRL+, → Workspace sync & devices → Connect**. Clear the clipboard and any clipboard history. Choose **Publish** beside a local workspace, review the project and group, and confirm. Only publish data that is permitted in that Firebase project. Pairing alone uploads nothing.

Generate another token for each additional computer. Transfer only the pairing token through a private channel and use it within 55 minutes. Keep the service account file on the admin PC.

```powershell
& 'C:\My\your-brain\tools\New-YourBrainToken.ps1' -ServiceAccount $serviceAccount -Device 'Laptop' -Copy
```

On the laptop, connect and choose **Cloud → Download**. Open the downloaded workspace. Do this on every additional computer. Publishing two independently created workspaces with the same name will create two different cloud workspaces. Downloading into a PC with a matching local name adds a numeric suffix.

**Limit a work laptop to selected workspaces.** By default, a normal token has read and write access to every published workspace in its group, including future ones. On the first computer, click Copy workspace ID beside a published workspace. On the admin PC run

```powershell
$workspace = Read-Host 'Paste the workspace ID'
& 'C:\My\your-brain\tools\New-YourBrainToken.ps1' -ServiceAccount $serviceAccount -Device 'Work laptop' -WorkspaceId $workspace -Copy
```

Supply a comma-separated PowerShell array of UUIDs for more than one grant. A restricted device cannot publish new workspaces. Use `-Group` consistently on the issuing commands to isolate independent sets of devices. The default group is `personal`. Issuing the same label again creates a new identity. Keep the old UID until you revoke it.

**Update all linked devices to 1.6.0 before using workspace deletion or recovery.** Existing links carry forward. If you run your own Firebase project, publish the included Firestore rules before using these features.

## Manage workspaces

On Windows press **CTRL+SHIFT+K**, select a workspace with the arrows and press **F2** to rename or **Delete** to review and confirm deletion. On Android tap the workspace name, then **•••**. Choose **Recently deleted → Restore** to bring a workspace back. To recover a workspace that is only in the cloud, open **Cloud** on Windows or **Sync → Open from cloud** on Android.

Renaming or deleting a linked workspace takes effect on other linked devices when they sync. A local workspace stays on its device. The cloud retains deleted content for 30 days from server acceptance under `Name.deleted.YYYY-MM-DD`. A later sync or cloud listing clears expired content and keeps a small ID and revision record to prevent stale uploads. No scheduled cleanup runs. Use a separate backup for long-term retention.

## Windows proxy and offline use

Open **Workspace sync → Proxy settings** on the title bar, including before you pair. Choose **Use Windows settings** (default), **Manual proxy** (for example, `proxy.example.com:8080` or `https://proxy.example.com:8443`), or **No proxy**. Use **Test connection** to try a choice without saving. **Save** applies it to this PC and rechecks the connection. No Windows or browser setting changes. The choice stays in `sync-proxy.json` beside the local database.

Windows resolves a route for each service, including system automatic configuration and bypass rules. [Edge normally uses the same system settings](https://learn.microsoft.com/en-us/deployedge/edge-learnmore-cmdline-options-proxy-settings). Edge-only policies, extensions and browser login sessions do not transfer. The app uses the first supported HTTP or HTTPS proxy returned for each service. It does not switch to direct access if that proxy fails. Proxy passwords, NTLM and Kerberos negotiation are unsupported. Ask IT for an approved route if the proxy requires authentication.

Paired PCs check reachability in the background on startup. Unpaired PCs wait until you open Workspace sync. The check uses anonymous HTTPS requests to `identitytoolkit.googleapis.com`, `securetoken.googleapis.com` and `firestore.googleapis.com`. It sends no notes or tokens and does not test your workspace permissions.

If a check fails, keep writing. Remote actions remain disabled until the check succeeds. Open the offline indicator for **Retry** or **Proxy settings**. Paired PCs retry after 30 seconds, then every ten minutes while offline. Returning to the app or a network change can trigger another check. Saved changes stay local and retain their sync schedule.

## Everyday use

- Each linked workspace waits ten minutes from the first unsynced edit. Additional edits join the batch. If the device is offline when due, it can sync when connectivity returns. Leave Windows running or minimised for background sync.
- A clean workspace checks on open or foreground resume if the previous attempt was at least ten minutes ago. Use **Sync now** on the receiving device for an immediate check. Windows disables remote actions while the service is unreachable. Saved edits stay on the device. **Sync all linked workspaces** skips paused links.
- Use **Compare** to review competing versions. **Keep both** retains two documents. **Use original** removes the copy. **Use copy text** keeps the original name and replaces its text with the copy. Back up important notes separately.
- Changes to different documents merge. Concurrent edits to the same Markdown text preserve a separate document with “conflict” in its name. Search for `conflict` and review both versions. Edit-versus-delete conflicts may appear under a recovered thought. Show completed thoughts if needed.
- Pause leaves local notes editable. Removing a link stops sync and keeps the last common version locally for reconnection. Disconnect removes the Windows credential and pauses links. Use a fresh token for the same group to reconnect, then resume each workspace.
- **Revocation** — In the Firebase console create a document in the top-level `blocked` collection with the exact device UID as the document ID and a Boolean field `disabled` set to true. The deployed rules deny access based on the document’s existence. Also disable that UID in Authentication → Users. Keep the block in place. Previously downloaded data remains on the device.
- Pairing is once per PC in normal use. Treat the token as reusable until it expires. This applies to admin-issued yb1. tokens. In-app yb2. invitations expire after ten minutes or one redemption. The script also leaves a Windows-protected copy in `%LOCALAPPDATA%\YourBrainAdmin` named for the UID. After pairing, Windows Credential Manager holds the renewable credential. If the original token is exposed, revoke its UID and issue a new one.
- The Firebase project operator can read uploaded content. This release provides no end-to-end encryption. Keep independent backups. Workspace deletions and edits to notes can propagate between devices.
- Each workspace syncs thought metadata, Markdown documents, relationships, assigned flags, pins, colours and reminder schedules. Alerts can appear on multiple offline devices. Layouts, cursor positions and app defaults remain local.

## Capacity

The [Spark quotas](https://firebase.google.com/docs/firestore/quotas) are shared across all devices and workspaces. More active computers mean more reads. Quota errors leave local notes editable. The app retries with backoff. It has no mechanism for enabling billing.

The app compresses and divides workspace content into blocks of up to 384 KiB, verifies SHA-256 hashes and sends changed blocks together in one conditional Firestore commit. One encoded commit is limited to 9 MiB. A large first upload or a large batch of edits can exceed that limit. Split the workspace into smaller ones in that case. Sync uses up to 400 blocks per workspace and a 256 MiB expanded snapshot limit.
