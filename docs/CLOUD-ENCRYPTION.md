# Cloud encryption and group operations

See [the 2.0.0 release instructions](../Release-2.0.0.md) for onboarding, migration and recovery.

## Format and trust boundary

The core encrypts compressed note partitions before constructing Firestore writes. A binary envelope is `YB3\0 || nonce[24] || ciphertext || tag[16]`. String envelopes use `yb3:` followed by URL-safe unpadded base64 of the binary envelope. The version is checked before decryption. The library is [RustCrypto chacha20poly1305 0.10.1](https://docs.rs/chacha20poly1305/0.10.1/chacha20poly1305/), using XChaCha20-Poly1305, OS randomness and 256-bit keys. Key buffers use zeroize on drop.

Associated data identifies the full Firestore project/group/workspace path and the record purpose. Titles and blocks have separate contexts. The workspace header has an authenticated proof covering revision, encrypted title, sorted ciphertext-hash manifest and deletion state. Unchanged blocks keep their ciphertext; changed blocks receive fresh random nonces. Hashes in the manifest refer to ciphertext, not plaintext. The 256-MiB expanded-data cap, 400-block cap, compare-and-swap revisions and nine-MiB encoded write cap remain enforced.

Every group currently has one shared encryption key and equal full-trust membership. This is an intentional first version of group key management, not a device-specific access-control encryption scheme. A Firebase member identity alone cannot decrypt content without the separately distributed group secret. Sharing a group grants its past and future content; scoped cryptographic workspaces and automatic key rotation are not implemented.

## Secret custody

The group secret, readiness marker and local group name use the existing native vault with separate slots under the installation identity. Windows uses Credential Manager; Android uses app-owned AES-GCM wrapping keys in Android Keystore and no-backup private storage. Firebase refresh credentials have their own slots and are never placed in invitations. No encryption key is stored in SQLite, build variables, source control or plaintext Firestore records. No app lock is introduced.

The Firebase Web API configuration checked into `src/firebase-config.json` is public client configuration, not an administrator credential. Firestore rules enforce authorization. Each installation independently obtains its anonymous Firebase identity; legacy custom identities can initiate an explicit upgrade. Server service-account JSON is confined to deployment tooling.

The shared OpenRouter inference credential is encrypted in `groups/{group}/settings/ai`. It is read fresh for Windows AI settings and rewrite requests, so revoked devices cannot rely on an app-maintained cached group credential. A group with an explicitly removed key does not fall back to a previous local key. Updating the shared field is last-write-wins; it does not create a new provider credential.

## Pairing and recovery

An invitation has a random unguessable 64-hex lookup ID and an independent random encryption secret. Its `yb3.` setup code includes public Firebase configuration, the group ID, lookup ID and invitation secret. The cloud invitation contains only an encrypted package with the group secret/name, issuer, server creation time and recovery flag. Rules allow one atomic claim plus creation of the claimant's membership. Only the claimant can retrieve that invitation document. Normal invitations can be claimed once within ten minutes. An existing member can invite onward without the first device being online.

The setup code must be handled like a password. Someone who obtains it before use can race the intended recipient; use the QR on a trusted screen or an already trusted communication channel. The invitation is the issuer's approval; there is no second approval dialog on the original device. Expiry prevents a later cloud claim, and cannot retract a group key already obtained. If a claim succeeds but setup cannot finish, generate a fresh invitation.

Recovery uses the same encrypted package with an explicitly reusable, non-expiring grant. Any trusted node can create it. It requires the Firebase service and account/project to remain available. Keep one kit in a password manager; it is not an offline backup of the notes. The app can delete that recovery grant. Device revocation also invalidates grants issued by that device. If all installations and kits are lost, there is no administrator decryption bypass.

## Migration and compromise

An immutable group checkpoint with format 3 and an encrypted key check is committed before migration starts. Rules reject plaintext heads after this checkpoint. Migration reads legacy data only inside the explicit upgrade path, authenticates existing encrypted records, rewrites active/deleted heads with compare-and-swap conditions, removes obsolete referenced blocks, and marks readiness only after finishing all pages. Retries reuse the vault key and skip authenticated encrypted heads. A different installation without that key must join through a new invitation. Local baselines are retained and reconcile the migration's revision increments normally.

Group revocation denies future Firebase access for that identity, including refreshed/cached Firebase sessions and its outstanding invitations. It cannot remove previously learned secrets or notes. Rotation after compromise currently means creating a fresh group and republishing under its fresh random key, revoking/replacing any compromised provider credential separately. The old group and provider backups require their own retention/deletion decisions.

Encryption does not hide routing IDs, lengths, membership or timing. It does not protect plaintext SQLite, exports, AI provider requests, screenshots or a compromised authorized installation. Authenticated records detect modification and wrong keys; the service can still delete/withhold data, and a fresh installation has no independent history with which to detect a complete rollback to an older valid snapshot.

## Verification

Run `npm test` and `npm run build`. Run Firebase Auth/Firestore emulators for `demo-your-brain`, then:

```text
cargo test --manifest-path src-tauri/Cargo.toml -p your-brain-core emulator_encr -- --ignored --test-threads=1
```

The Windows packaging workflow performs the same emulator checks using the checked-in rules. All fixtures and provider keys in these tests are synthetic. Native Android and Windows builds share the encryption implementation.
