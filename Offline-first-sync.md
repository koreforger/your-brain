# Your Brain 1.3 · Offline-first sync for Windows and Android

**Version 1.3 implementation notes** · Windows implements the scheduling and merge rules below with the existing [1.2 wire format](Firebase-sync-design.md). The [Android proof](android-proof/README.md) covers pairing, downloads, recent previews and quick capture. Phone testing, memory measurements, a complete mobile interface and the reminder redesign remain follow-up work.

## What the user can rely on

Open the app in flight mode after a month away. Every downloaded workspace opens immediately. Search, Markdown, edits, new thoughts, flags, relationships and reminders use local data. Pairing a new device or downloading a workspace for the first time requires a connection. Once downloaded, it stays usable even if the token expires or the device loses access to Firebase.

Every device owns a complete SQLite copy of each workspace it selects. The home computer can stay switched off. Android and a work laptop can exchange changes through Firestore independently. There is no fixed number of participating devices. Spark quotas and the size of each workspace set the practical limits.

### Confirmed timing

1. **Batch from the first unsynced edit.** At 09:00 the user writes a note. Another edit at 09:09 joins that batch. The first automatic sync is eligible at 09:10. If the phone is offline until 11:30, it can send then. It never starts a second ten-minute countdown just because connectivity returned.
2. **Check clean workspaces on open or resume.** Once the last sync attempt is at least ten minutes old, opening a linked workspace or returning to it in the foreground can check its cloud revision. A clean workspace left open all day makes no recurring requests. Switch back later or use **Sync now** to see other devices’ changes.

These are per device and per workspace. A change to Work never causes a scan of Personal. A single scheduler can batch work for eligible workspaces while keeping their decisions and failures independent.

### What appears on screen

| Situation | Windows and Android |
| --- | --- |
| Waiting for the local write | Saving… |
| SQLite committed, no pending work | Saved on device · Last checked 09:14 |
| Edits waiting | Saved on device · 3 changes · Sync after 09:10 |
| Due but disconnected | Saved on device · Waiting for connection |
| Background work delayed | Saved on device · Sync pending |
| User paused sync | Paused · 3 changes saved here |
| Credentials revoked | Sync needs attention · Reconnect |
| Simultaneous text edits | Both versions saved · Review copies |

Windows keeps **Ctrl+Shift+Y** and a keyboard-accessible **Sync now** action. Android offers the same action in the workspace header and pull-to-refresh from the thought list. Manual sync targets the current workspace by default. A separate **Sync all linked workspaces** action is explicit. Paused workspaces require Resume. Both platforms show the last successful check time, since a device cannot know about unseen changes while offline.

## The scheduler

| Event | Decision |
| --- | --- |
| Launch | Read local data first. Recover pending work for all linked workspaces. Only the visible workspace gets an open event. |
| First local content change | Record its time in the same SQLite transaction as the change. Schedule one wake-up at first edit plus ten minutes. |
| More edits, including continuous typing | Keep the deadline. Collapse changes to the same object. If the batch is entirely undone, cancel it locally. |
| Open or resume while dirty | Use the existing deadline. No early upload or separate revision check. |
| Open or resume while clean | If online and outside the ten-minute gate, read the workspace head. Fetch only changed blocks. Otherwise skip this event. No delayed poll just for a skipped open. |
| Connection restored | Wake eligible dirty work. Connectivity alone does not poll clean workspaces. |
| Sync now | Flush the active editor, then reconcile even when clean or inside the cooldown. If offline, keep one explicit pending request and run it on reconnect. Offer Cancel. |
| Pause, unlink or disconnect | Cancel queued network requests and prevent new ones. Keep the notes, pending differences and last common snapshot. A commit already sent may finish. Verify it before resuming. |
| Close, sleep or OS process termination | Save local work promptly. Persist scheduling state. Never hold the exit screen waiting for Firebase. |

**One automatic attempt per ten minutes.** Use the following decision for each linked workspace. An attempt is a single bounded session that can read, merge and commit. A session can involve several HTTP requests. Opening a document, moving the cursor or merely regaining connectivity never resets a timer.

```text
automatic_gate = max(last_network_attempt + 10 minutes, retry_after)
dirty_due      = max(first_pending_edit + 10 minutes, automatic_gate)

if local_only, paused, detached or needs_repair     stay local
if another session owns this workspace             coalesce requests
if a downloaded update is staged                   try local application first
if offline                                         keep intent, spend no attempt
if manual request pending                          run now
if dirty                                           run when now >= dirty_due
if opened or resumed and now >= automatic_gate      check remote revision
otherwise                                          sleep
```

An unset gate is immediately eligible. Count a manual network attempt toward the next automatic gate. A second explicit request may still bypass the time gate. Never run two sessions on the same workspace. A manual request during a session joins it and requests a follow-up only for work it could not cover. Persist attempts before network I/O to survive restarts. Use a monotonic clock in process and persisted UTC times across restarts. Clamp impossible future timestamps on clock changes. Device clocks never decide which edit wins.

- **Offline for a week** — Keep one pending batch per workspace, without replaying missed timer ticks. If the network is known unavailable, wait for availability. A network signal is only a hint. Captive portals, DNS failures and timeouts can still occur.
- **Network failure or concurrent write** — Keep all changes. Retry dirty work after 10, 20, 40 and then 60 minutes with small positive jitter. Honour a longer server delay. An unsuccessful clean check waits for another eligible open or manual request. No background retry loop for a clean workspace.
- **Expired access token** — Renew inside an eligible session when necessary. Never wake solely to refresh credentials. Failed renewal due to connectivity follows network handling. A definitively revoked credential stops automatic attempts until repaired.
- **Quota or validation errors** — Delay quota retries and explain the limit. Stop automatic retries for invalid permissions, incompatible formats or an oversized batch until repaired. Local saving always continues. An offline manual request survives restarts, expires on cancellation or unlink, and reports a failure if it runs and the server rejects it.

## A single sync engine

Keep the existing Rust merge and Firestore code behind a small shared library. Give each platform an adapter for the clock, connectivity, scheduling, secure credentials and notifications. Windows can call the library from Tauri. Android can call it from a Kotlin worker through a native bridge even with no WebView. This design leaves the Android user interface toolkit open.

| Layer | Windows | Android |
| --- | --- | --- |
| Local data | SQLite through Rust | Same schema and transaction code in app-private storage |
| Foreground | Rust timer while the app is running | Foreground lifecycle and due-time check |
| Background | Native worker while minimised. Recheck on next launch after exit | Unique one-time WorkManager request with a connected-network constraint |
| Device secret | Windows Credential Manager | Refresh token encrypted with a key held in Android Keystore |
| Interaction | Keyboard and mouse | Touch, quick capture and pull-to-refresh |

Use [unique one-time work](https://developer.android.com/develop/background-work/background-tasks/persistent/how-to/manage-work) named by device and workspace. Schedule only the earliest eligible operation. Later edits must not replace it with a later deadline. Android’s [periodic work has a 15-minute minimum](https://developer.android.com/develop/background-work/background-tasks/persistent/getting-started/define-work) and actual execution depends on system constraints. Ten minutes is the earliest automatic start. Android may run it later. Recheck SQLite when the worker starts and whenever the app resumes. No permanent service, exact alarm or dependence on a live screen.

Android quick capture commits the draft locally before showing “Saved”. Persist during editing and on background transition. A worker applies incoming changes only after a safe save boundary. If the editor is unavailable or actively composing, stage the update and retry locally. The interface must remain responsive during slow transfers. Search and display always read SQLite, consistent with [Android’s offline-first guidance](https://developer.android.com/topic/architecture/data-layer/offline-first).

### Local bookkeeping

Retain `cloud_links.rev`, `base`, `incoming` and the existing workspace UUID. Add the following in a local-only migration. Keep independent rows per workspace and use the project, group and workspace identity to isolate them.

- **Schedule** — First pending timestamp, last network attempt, last successful check, retry deadline, failure count, manual request flag and connection state. Recover expired worker leases on startup.
- **Changed items** — Entity kind, stable ID, first change time, latest local generation and a deletion marker. Upsert these within the original local write transaction. Repeated edits coalesce. Compare final content to the base before spending a read. Deletes must survive the removal of their source rows.
- **In-flight work** — Persist the outgoing revision, exact sent snapshot or immutable reference, manifest digest and captured generation before attempting a commit. Preserve the time of the first edit made after capture. Clear only the changes included in a confirmed commit.
- **Incoming work** — Persist verified blocks and a target revision. Applying an incoming record never marks it as a new user edit. A genuine new local merge or recovery copy does count as pending. Write the new baseline and remaining differences in the same transaction.
- **Recovery** — Rebuild pending entries by comparing the baseline to current rows at migration or after interrupted bookkeeping. On upgrade, treat old unsent edits with unknown ages as already due. Never assume a missing or damaged baseline means the user deleted everything.

Changes include Markdown, document names, shared thought metadata, assigned flags, relationships, pin order, thought colours, reminder schedules and explicit shared reminder actions. Panel layout, focus, recently opened time, search indexes, theme defaults, notification delivery history and OS permission state stay on the device.

## N-way reconciliation

1. Acquire the workspace lease and capture a consistent local revision. Release all SQLite write locks before networking. Unlinked workspaces never enter this path.
2. Fetch the Firestore head under `groups/{group}/spaces/{workspaceUUID}`. If its revision matches the baseline and there is no local difference, record a successful check and stop. A previously linked workspace missing remotely requires recovery, never automatic deletion or recreation.
3. If remote data changed, fetch and verify the required blocks. Do a three-way comparison of the last common snapshot, the latest local data and the verified remote version. Recheck the live editor generation before applying. An update that cannot safely apply stays staged.
4. If the merge contains unsent changes, upload only changed blocks and the new head together in one [atomic commit](https://firebase.google.com/docs/firestore/reference/rest/v1/projects.databases.documents/commit) using the [update-time precondition](https://firebase.google.com/docs/firestore/reference/rest/v1/Precondition) on the head. A stale writer cannot replace the new head. Retry later after a fresh read and merge.
5. If the reply is lost, compare the observed head and digest with the recorded outgoing version before retrying. Recognise an exact match as acknowledged. If the cloud advanced again, reconcile conservatively using the saved evidence. Never assume success from the revision number alone. Use stable conflict identifiers derived from the original document and conflicting versions so replay does not keep producing copies.
6. Commit the acknowledged baseline, clear captured generations and retain newer edits in SQLite. Release the lease. An edit made during upload starts the next window from its own first change.

| Concurrent events | Resolution |
| --- | --- |
| Different documents, or independent title and text edits | Combine automatically. |
| Same Markdown body changed differently | Keep the cloud version and a labelled local conflict document. Offer Compare, Keep both and Resolve. |
| Delete versus unchanged | Apply the deletion, preserve unrelated thoughts and repair open panels. |
| Delete versus edit | Preserve the edited content in a recovery copy. Keep an intentional deletion from being silently reversed. |
| Conflicting metadata or an edge introducing a dependency cycle | Keep a valid graph, preserve the competing details and flag them for review. |
| Same reminder on disconnected devices | Deliver locally. Reconcile dismiss or snooze by occurrence ID during the reminder redesign. Duplicate offline alerts remain possible. |

**The Android app may show fewer controls than Windows.** It must still retain every synced field and every document, including ones it cannot edit. A filtered mobile view must never be serialised as the full workspace. Unknown data requires lossless preservation or a write block until upgrade. Maintain the 1.2 wire format for the first release. Before adding fields that older clients could erase, introduce a versioned format and enforce compatible writers.

## Boundaries and rollout

Keep [Spark](https://firebase.google.com/docs/projects/billing/firebase-pricing-plans), custom device tokens, group isolation, restricted workspace grants and no desktop or Android login screen. Reuse the existing PowerShell issuer. Keep the signing key on the admin PC. On Android, protect credentials with [Keystore](https://developer.android.com/privacy-and-security/keystore) and [exclude private notes, credentials and sync metadata from automatic backup and transfer](https://developer.android.com/identity/data/autobackup). Device replacement requires deliberate pairing and restore. Revocation prevents future cloud access. It cannot erase offline copies. The project operator can read uploaded data.

Preserve the existing compressed, hash-verified block format for interoperability. The 1.2 engine limits an encoded commit to 9 MiB and a workspace to 400 blocks. Budget memory separately on Android. Stream and stage large downloads, and test peak memory on a low-memory phone before release. If a full download cannot be safely completed, retain the previous local version. Do not publish a partial copy. Measure actual Spark requests and bytes per device and workspace. Maintain independent backups.

### Order of delivery

1. **Windows scheduler** — Replace the polling and focus timers in `src/cloud.ts` with the durable Rust decisions. Keep manual sync and the current Firestore rules. Prove the traffic limits with a controlled clock and counted network calls.
2. **Shared engine** — Separate Windows credential handling in `src-tauri/src/cloud/auth.rs`, keep merge semantics in `notes.rs`, and make `mod.rs` run independently of Tauri. Test legacy 1.2 interoperability and crash recovery before enabling automatic uploads.
3. **Android proof** — Pair one phone, download one workspace, capture offline, terminate the app and reconnect. Run the same fixture across two Windows devices and the phone. Prove background operation, data preservation and bounded memory before expanding the mobile UI.
4. **Reminder follow-up** — Decide occurrence identity, snoozing, dismissal and which devices ring. Keep notification delivery independent of when sync runs.

### Acceptance checks

- A clean workspace left open for 24 hours makes zero recurring requests. Returning after nine minutes makes none. Returning after ten can make one check. An unlinked workspace makes zero sync requests in every case.
- Edit at 09:00 and 09:09. No automatic request before 09:10. Disable connectivity until noon. Reconnect and run one eligible session, including after a restart. No missed-tick burst.
- Manual sync during the first minute starts immediately if online. Offline, it records a visible cancellable intent. A concurrent worker cannot double-send.
- Edit during an upload, lose the acknowledgement, kill the process and resume. The second edit remains pending. Repeated recovery never drops data or multiplies identical conflict copies.
- Three independent clients change the same document offline. After each device has a successful sync after the final write, every version survives and all clients converge. A fourth client joins late and gets the same result.
- Simulate revoked credentials, quota exhaustion, a corrupt block, an interrupted first download, unsafe editor state and a stale revision. Every local workspace remains readable. Healthy linked workspaces continue independently.
- Android reads a workspace containing Windows-only controls, updates one note and syncs. Verify every hidden document, link, pin and reminder remains intact, and that an OS-delayed job respects the same timing gate as foreground sync.
