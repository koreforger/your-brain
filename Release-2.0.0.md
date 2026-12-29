# Your Brain 2.0.0

## Encrypted cloud groups on Windows and Android

Notes, thought details, document titles, workspace names, links, flags and reminders are encrypted on the device before sync. Firebase stores ciphertext, carried over HTTPS. Local notes remain in readable SQLite; there is no app password, lock screen or extra unlock step.

The app uses RustCrypto XChaCha20-Poly1305 authenticated encryption with random operating-system nonces. Encryption contexts bind records to their project, group, workspace and purpose. An authenticated workspace header binds the revision, encrypted title and block manifest. Corrupted data or a wrong key stops sync without replacing local notes. Encryption keys use Windows Credential Manager or Android Keystore, separate from the notes database.

Create a named group in **Application settings → Workspace sync & devices**, or **Sync** on Android. Firebase configuration is included; ordinary setup does not need an administrator JSON file or a manually issued Firebase token. Devices sign in with separate Firebase identities and retain their own login credentials.

## Invite devices without emailing keys

Any trusted, full-access device can create a one-time invitation, valid for ten minutes. Scan its QR code with Android's **Scan invitation QR** button, or copy and paste it into another installation. The new device receives the group encryption setup through an encrypted invitation package. The invitation grants access to every current and future workspace in the group, the shared OpenRouter key, and the ability to invite more devices. There is no permanently privileged or required master installation.

Choose **Open from cloud** to download workspaces. Local-only workspaces are uploaded when you choose **Publish**.

Any trusted device can create a **Group recovery kit**. Save this single kit in your password manager. It can reconnect a fresh installation if every other device is lost, and remains usable until revoked. A kit is a sensitive bearer credential: anyone holding it can join. Invitations and recovery kits can be revoked in the app. Revoking their issuing device also disables its outstanding invitations and kits.

## One shared OpenRouter key

An encrypted group has one OpenRouter inference key, used by every configured model. Save or replace it once in Windows AI settings or Android's shared-key screen. It is encrypted before storage in Firebase. Trusted Windows installations read the current shared key when opening AI settings or making a rewrite request; removing it applies group-wide. An existing Windows key is moved into the group when creating or upgrading a group, without creating extra provider keys.

Provider keys still originate at OpenRouter. The app cannot manufacture or revoke a provider-issued inference key. Model order and rewrite prompts remain local preferences. Android can manage and share the key; AI rewriting itself remains a Windows feature. AI requests still send the selected note and open context to OpenRouter and its provider, as explained in the rewrite screen.

## Upgrading an existing group

1. Update every installation to 2.0.0. Keep existing local notes and export important work as usual.
2. On one existing full-access installation, open **Devices → Upgrade cloud encryption**. This explicitly rewrites existing cloud workspaces, including recoverable deleted workspaces. Their IDs and content are preserved.
3. The upgrade first blocks plaintext writes. Interrupted upgrades can be resumed on that installation with the same button. Until completion, affected workspaces stop syncing safely.
4. Create encrypted invitations for the other installations. Disconnect and rejoin them using those invitations. Existing local copies keep their merge baselines and can resume their links.
5. Create and save a group recovery kit.

Version 2 does not continue plaintext sync for a legacy group. Old clients cannot write the encrypted format after the upgrade. Workspace-limited legacy tokens cannot access encrypted groups; invite those installations with the new full-access setup instead.

The upgrade replaces live legacy content with ciphertext. It cannot erase historical provider backups or copies already downloaded. Very large workspaces retain the existing nine-MiB encoded batch limit; a failed upgrade retains local notes and keeps the group protected against plaintext writes. Keep the upgrading installation until the upgrade completes.

## Device access and limits

The trusted-device list includes the original installation after a legacy upgrade. Device labels are encrypted in Firebase and displayed alongside their IDs so you can identify the installation to remove.

Use **Trusted devices** to revoke another joined installation. This blocks its future Firebase access and invitations; it cannot erase downloaded notes or encryption keys. This release does not automatically rotate a group's encryption key when revoking a device. If a device or key was compromised, create a fresh group, invite only trusted installations, replace the OpenRouter key at its provider, and publish the local notes to the fresh group. **Release old group link** lets you republish a local workspace under the new group's fresh keys; old cloud data is retained separately.

Firebase still sees routing IDs, memberships, ciphertext sizes, revisions and sync/deletion times. Local notes, exports and operating-system account access remain outside cloud encryption. Service-account administrator keys are never included in group sharing.

## Validation and package

Automated emulator checks cover group creation, encrypted content, cross-device sync, equal peer invitations, one-use claims, recovery, shared-key changes/removal, device revocation, tampered headers, plaintext rejection, interrupted upgrades, archived-workspace recovery and wrong keys. Windows CI now runs these checks against the actual Firebase rules before packaging.

One GitHub release ZIP contains the Windows x64 installer and portable package, the signed Android ARM64 APK, instructions and checksums. The original Android signing key is preserved. Windows binaries remain unsigned. Local database schema is unchanged.
