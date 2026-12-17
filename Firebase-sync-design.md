# Firebase sync in Your Brain 1.2

[PowerShell pairing and Firebase setup](Firebase-setup.md) · [Firestore rules](firestore.rules) · [Token issuer](tools/New-YourBrainToken.ps1)

## Decisions

- Every workspace starts local. A desktop user explicitly publishes a workspace or downloads it from Firebase. Connecting, launching or switching workspaces never publishes new data by itself.
- Each PC is an independent replica. The [Spark plan supports custom authentication and Firestore](https://firebase.google.com/docs/projects/billing/firebase-pricing-plans). There are no Cloud Functions, recurring jobs on a server, or billing changes. The issuer is a PowerShell script run only on a trusted admin machine.
- Each custom token authorises a unique device UID and a group. Optional workspace IDs narrow the grant. Default grants cover all published workspaces in the group. The script signs an RS256 JWT valid for 55 minutes using the [custom-token specification](https://firebase.google.com/docs/auth/admin/create-custom-tokens). It wraps the token, project ID and Web API key together in a single `yb1.` value. Tokens can be reused during their validity window. Issue a separate one per machine.
- Rust uses the [Firebase Auth REST API](https://firebase.google.com/docs/reference/rest/auth) to exchange and renew credentials. The app holds the ID token in memory and persists the refresh token through Windows Credential Manager. Local SQLite holds non-secret project configuration and sync metadata. The web interface only handles the original paste. Credentials are excluded from workspace exports.
- [Firestore rules](https://firebase.google.com/docs/firestore/security/rules-conditions) check the authenticated device, group, optional workspace scope and a server-controlled block list. The existence of `blocked/{uid}` prevents that UID from reading or writing. The cloud operator can read notes. No end-to-end encryption or remote wipe is implemented.

## Reconciliation

The cloud head at `groups/{group}/spaces/{workspaceUUID}` contains the title, revision and block hashes. Each device stores the last acknowledged snapshot in SQLite alongside the current notes. Their difference represents durable pending changes across restarts. This design coalesces repeated edits without maintaining a separate operation log. The snapshot excludes local cursor and layout data. Pins, thought colours, reminder schedules, assigned flags and relationships follow the workspace.

Every normal check reads the remote revision. If it matches the local baseline, a writer conditionally updates any changed compressed blocks and the revision in a single [atomic commit](https://firebase.google.com/docs/firestore/reference/rest/v1/projects.databases.documents/commit) using a [last-update precondition](https://firebase.google.com/docs/firestore/reference/rest/v1/Precondition). Concurrent writers retry against the newer revision. The desktop holds no SQLite write lock during network requests.

If the remote revision is ahead, the client fetches the missing blocks, verifies SHA-256 and stages the snapshot locally. Before applying it, the UI waits for a typing break and flushes the open editor. A transaction compares the last common snapshot, current SQLite rows and the downloaded version. Only after success does it advance the baseline. Any remaining local difference is ready to publish. A computer that has missed many revisions still compares against its own common version.

Changes to separate documents combine. Concurrent changes to a document name and its text can combine independently. Divergent text is retained as a labelled conflict document. A deleted item is identified by its absence relative to the last shared snapshot. Concurrent edits to deleted notes become recovery copies. A dependency that would close a cycle becomes a conflict note. SQLite maintains search indexes and repairs primary panels after deletions.

The workspace UUID is its identity. Downloading a duplicate name adds a local suffix. Existing independently created workspaces are never automatically combined by name. Pause, local unlink and disconnect keep local notes. The last common version remains locally available for safe reconnection.

## Limits and verification

- Normal foreground polling is about once a minute. The app retries after failures, and Sync now requests an immediate check. WebView timer throttling and sleep can delay background checks.
- The [Spark free quotas](https://firebase.google.com/docs/firestore/quotas) are shared. Every active device consumes reads per workspace, including [access checks](https://firebase.google.com/docs/firestore/pricing). This is N-way sync with no fixed two-device or three-device limit. Practical capacity depends on activity, workspace size and available quota.
- Data is partitioned by stable IDs, compressed and split into blocks of at most 384 KiB. A sync batch is limited to 9 MiB of encoded request data, 400 workspace blocks and a 256 MiB expanded snapshot. Oversized uploads need smaller workspaces. The service retains the latest version. Keep independent backups.
- The test suite uses disposable SQLite databases and the local Auth and Firestore emulators. It covers three-device offline divergence and convergence, an independently signed PowerShell token bundle, concurrent writes, large content, credential refresh, scope restrictions and revocation. A separate opt-in test targets a provisioned live Spark group. See the setup guide.
