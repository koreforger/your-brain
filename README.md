# Your Brain

I got tired of having 10 000 notepad sessions open on my machine at any point in my. My brain works on "paper" but within hours, its a disconnected mess and I need to tab through multiple files to see where I put what. Also I didn't like needing to think about files, where I should save things etc. 

So this app tries to offer a way where you don't worry about files. You just have thoughts and thoughts can have multiple documents. But you will never see a save button. Things are saved as you type. Thoughts can be connected and displayed as a graph, or you can ignore that and just type away. 

Its keyboard-first - so anything can be done without your mouse, but if you love your little rodent - click away. 

This seems to work for me. I'm still refining it, so ideas are welcome. 

If you plug in your own firebase database (its free) - then you can sync between devices. And there is a small android app. 
I'm not building the iphone app - so if you want one - volunteer. 

An offline-first Markdown workspace for Windows with a native Android companion and optional Firebase sync.
[Product specification](Your_Brain_Product_and_Technical_Specification.md)

## Windows and Android release 2.0.0

Cloud notes and names are now encrypted before upload. Create an encrypted group in **Workspace sync & devices**, invite another installation using a QR code or one-time invitation, and share one OpenRouter key across the group. Any trusted device can invite others and create a group recovery kit. Local notes stay readable, with no app lock.

**Existing groups:** update every installation, choose **Devices → Upgrade cloud encryption** on one full-access device, then reinvite the others. Save a recovery kit before replacing or disconnecting your last device. See the [2.0.0 release notes](Release-2.0.0.md) and [encryption and recovery guide](docs/CLOUD-ENCRYPTION.md), including the limits of revocation and the fresh-group procedure after compromise.

Download the [combined Windows and signed Android ZIP from GitHub Releases](https://github.com/koreforger/your-brain/releases/latest).

## Ordered AI fallback

AI rewriting now tries an ordered list of enabled models until one returns a complete rewrite. The five defaults are NVIDIA Lightning, OpenRouter Free Router, GLM 5.3 and both Gemma models. Reorder, disable, remove or add models under Application settings → AI rewriting. Each model is tried once; the review shows attempts and the actual answering model. Custom paid models require an explicit per-model charge opt-in. See [1.10.0 notes](Release-1.10.0.md).

Use **Convert…** in the editor toolbar, or hold Ctrl and press T then ↓, to move a thought's files into another thought in the same workspace. Review the destination before confirming. The original thought is removed; any thought-only properties and relationships are archived in an additional Markdown document and stop being active. Ctrl+T then ↑ promotes the focused document into a new thought. Pending edits save first and source changes block a stale review. See [1.9.0 release notes](Release-1.9.0.md) for details.

**Alt+F4** now saves and closes the focused document panel. After every panel is closed, press it again to return to the workspace. Files are retained. The window's X button still quits. Download the combined Windows/Android package from [GitHub Releases](https://github.com/koreforger/your-brain/releases/latest).

The **AI** button in the file toolbar rewrites the focused document through OpenRouter, with other open documents as context. Compare the proposal with the original before accepting. Configure the key, ordered model list and default prompt under **Application Settings → AI rewriting**.

The title bar shows every workspace between Your Brain and the current thought, highlighting the active workspace. There is no separate workspace row. Use Ctrl+1–9 to switch by number; Ctrl+Alt+1–4 now focuses editor panels. Workspace names share the title bar width, with long names shortened on screen and their full names in tooltips. The default maximum is five; change it in Application settings → Workspaces. Existing workspaces remain visible if the limit is lowered. Right-click a workspace or press Ctrl+Shift+K to manage workspaces. Switching saves pending note edits and restores the destination workspace.

The editor lists all files owned by the current thought above the panels. Press Ctrl+N or click + New file to create a file. Click a file to open it, use its download button to save an individual `.md` file, or choose **Export thought…** for the existing linked Markdown bundle. Individual exports preserve the saved Markdown exactly and use the Windows Save dialog.

Click **Today**, immediately after Application Settings in the title bar, or press Ctrl+Alt+P to toggle the daily checklist. Add a reminder with Enter, tick it off, or remove it. Change the date or use the arrows to revisit another day; **Today** returns to the current local date. Entries are saved immediately after each action and survive restarts in `daily-checklist.sqlite3` beside the main database. The checklist is shared by all workspaces on this PC and does not sync to other devices. Unsubmitted text stays in the popup while it is hidden.

Download the combined Windows/Android ZIP from GitHub Releases. Extract the Windows portable ZIP and run **Your Brain.exe**, or close the app and use the setup EXE for a per-user installation. Both use the same local database. The standalone executable requires Microsoft Edge WebView2. The installer can download WebView2 when it is missing. Windows builds are unsigned.

The app restores its window size, position and maximised state. Launching a second copy brings the running window forward.

**Update all linked devices to 1.6.0 before using workspace deletion or recovery.** Existing links carry forward. If you run your own Firebase project, publish the included Firestore rules before using these features.

## AI rewriting with OpenRouter

Click **AI** in the existing file toolbar to rewrite the focused document. Pending edits in all panels are saved first. The other open documents are sent as context; unopened files are excluded. An open reference can be the target, so check the document and owner shown in the review.

Add one OpenRouter API key under **Application Settings → AI rewriting**, or manage it on Android under **Sync → Devices → Shared OpenRouter key**. An encrypted group shares this single key with all its trusted installations; it is encrypted before storage in Firebase. Saving or removing it applies group-wide. Local-only installations use Windows Credential Manager. The prompt and ordered model list remain in local `ai-settings.json`. Enable models, move them up or down, and add models from the live text-chat catalog by name or ID. Free choices include `nvidia/nemotron-3.5-lightning:free`, `openrouter/free`, `z-ai/glm-5.3:free` and both existing Gemma variants. Paid models require an explicit per-model opt-in. Requests use the app's existing proxy choice, resolved for OpenRouter.

AI sends the focused document and all other open documents to OpenRouter and its model provider. The default prompt asks for professional wording, clear Markdown and preservation of every fact, number, date, link, code sample and qualification. Review the original and proposal side by side; this instruction cannot guarantee the model preserves every fact. You can inspect raw Markdown, discard the proposal, accept it, or change the prompt/model for one attempt and retry. Retries start from the original snapshot; one-time changes do not alter the saved default.

Accept replaces only the target and opens its preview. Switch to raw Markdown and press Ctrl+Z to undo the replacement as one edit while that editor session remains open. Rejection leaves the original unchanged. A changed original blocks acceptance rather than overwriting newer text. Empty, unchanged or incomplete responses advance to the next enabled model. Each model has a 90-second request timeout. If every model fails, the attempt history explains why. Discarding stops further attempts and ignores the pending result; it cannot retract text already submitted. Each provider tried receives the target and open context.

## Manage workspaces

On Windows press **CTRL+SHIFT+K**, select a workspace with the arrows and press **F2** to rename or **Delete** to review and confirm deletion. On Android tap the workspace name, then **•••**. Choose **Recently deleted → Restore** to bring a workspace back. To recover a workspace that is only in the cloud, open **Cloud** on Windows or **Sync → Open from cloud** on Android.

Renaming or deleting a linked workspace takes effect on other linked devices when they sync. A local workspace stays on its device. The cloud retains deleted content for 30 days from server acceptance under `Name.deleted.YYYY-MM-DD`. A later sync or cloud listing clears expired content and keeps a small ID and revision record to prevent stale uploads. No scheduled cleanup runs. Use a separate backup for long-term retention.

Your Brain takes a local SQLite snapshot before upgrading a previous database. With version 1.3.x, look for `before-schema-7-*.sqlite3` beside your database in `%LOCALAPPDATA%\app.yourbrain.desktop`. Protect the backup like your notes. Earlier builds cannot open the upgraded database.

## Thought statuses

New thoughts start as **Idea**. Choose the status under any title in the thought list, or use F2 to edit the selected thought. **In progress** means work has started, **On hold** means it is paused and **Done** means it is complete. Reopen changes Done to In progress. A reminder is independent of status.

The list remembers the status filter for each workspace on this device. **Open** includes every status except Done. Select **All statuses** or any single status. Combine the filter with search and flags. Changing a status can move a thought out of the current results. Switch to All statuses to see it again.

Press F1 for the shortcut list. Hold CTRL and press each letter in order, for example CTRL+T+P. In the editor, CTRL+Backspace saves pending edits and returns to the workspace. In search fields it deletes the previous word.

## Optional Firebase Spark sync

Press CTRL+, and choose Workspace sync & devices to create a group or join through an invitation from any trusted device. Android can scan the invitation QR. Publish a workspace once and choose Cloud → Download on additional computers, or Sync → Open from cloud on Android. Every workspace remains local until you opt in. Normal setup includes Firebase configuration and requires no administrator JSON or manually issued token. See the [encrypted-group setup guide](docs/CLOUD-ENCRYPTION.md); [legacy administrator utilities](Firebase-setup.md) remain available for advanced project administration.

A linked workspace becomes eligible ten minutes after its first unsynced edit. Each automatic check observes the ten-minute interval since the previous attempt. A clean workspace checks only on opening or foreground resume. **Sync now** targets the active workspace and **Sync all linked workspaces** covers unpaused links. Saved edits remain queued offline. Keep Windows running or minimised for background delivery.

The [Android app](android-proof/README.md) shares the Rust library in `src-tauri/core`. Existing full-access devices can invite new devices without an admin key on the phone.

## Windows proxy and offline use

Open **Workspace sync → Proxy settings** on the title bar, including before you pair. Choose **Use Windows settings** (default), **Manual proxy** (for example, `proxy.example.com:8080` or `https://proxy.example.com:8443`), or **No proxy**. Use **Test connection** to try a choice without saving. **Save** applies it to this PC and rechecks the connection. No Windows or browser setting changes. The choice stays in `sync-proxy.json` beside the local database.

Windows resolves a route for each service, including system automatic configuration and bypass rules. [Edge normally uses the same system settings](https://learn.microsoft.com/en-us/deployedge/edge-learnmore-cmdline-options-proxy-settings). Edge-only policies, extensions and browser login sessions do not transfer. The app uses the first supported HTTP or HTTPS proxy returned for each service. It does not switch to direct access if that proxy fails. Proxy passwords, NTLM and Kerberos negotiation are unsupported. Ask IT for an approved route if the proxy requires authentication.

Paired PCs check reachability in the background on startup. Unpaired PCs wait until you open Workspace sync. The check uses anonymous HTTPS requests to `identitytoolkit.googleapis.com`, `securetoken.googleapis.com` and `firestore.googleapis.com`. It sends no notes or tokens and does not test your workspace permissions.

If a check fails, keep writing. Remote actions remain disabled until the check succeeds. Open the offline indicator for **Retry** or **Proxy settings**. Paired PCs retry after 30 seconds, then every ten minutes while offline. Returning to the app or a network change can trigger another check. Saved changes stay local and retain their sync schedule.

## Using Your Brain

The shell creates `your-brain` on first launch. Click a workspace button in the title bar to switch. Right-click a workspace, or press Ctrl+Shift+K, to manage or add workspaces. A new thought opens directly in its own raw Markdown document, `Notes.md`. Each workspace remembers its open thought, selection, and scroll position.

Return to the workspace to see pinned thoughts followed by recently opened thoughts. Drag pinned rows to reorder them or use CTRL+↑ and CTRL+↓ with focus in the list. Use CTRL+SHIFT+A to assign a colour to the selection, clear an override, or choose the app default. Use the arrow keys and Enter in the colour grid. Click once to select a thought and double-click to write. Switch between Dependencies and Details for the graph or the rendered Markdown excerpt. Search looks for word prefixes in titles, descriptions, document names and Markdown. A partial title also works. Duplicate titles have short IDs. Both the list and the switcher search only the active workspace.

Right-click a thought and choose Edit thought, or use Edit in Details, to rename it, add a searchable description, change its status, or manage flags. Flag names can be reused within the workspace. Mark done hides a thought in the Open view. Choose All statuses or Done to see it and choose Reopen. The list remembers this preference per workspace. To delete permanently, choose the trash icon in Edit and confirm. This removes all owned documents and their references. Related thoughts and dependencies keep their own documents.

Click the bell beside a thought or press **CTRL+T+M** on the selected or open thought. Pick a local date and time, add an optional message and press Enter to save. Tomorrow and Next week select 09:00 one or seven days ahead. Each thought has one reminder. To change or remove it, reopen the bell.

A grey bell is ready to use. A filled bell means a reminder is set. Its ring shrinks during the final 24 hours. An amber bell means the reminder has arrived. **Ctrl+Shift+M** focuses the alert. Use the arrows on the alert to browse multiple reminders. You can open the thought, snooze for ten minutes, choose another date and time or dismiss the reminder.

Your Brain checks every workspace while running, including when minimised. Missed reminders appear on reopening. Windows notifications depend on installation and system settings. The in-app alert also works in the standalone build.

### Relationships

- **Dependencies** describe implementation order. Select a thought, choose Add dependency, and pick what it needs. An arrow from A to B means that A depends on B. The chooser lists both outgoing and incoming links. It disables choices that would close a cycle. Right-click a connection to remove it.
- **Graph navigation** uses drag to pan and the wheel to zoom. Click a node to write. Right-click it or use its menu to manage links or focus that branch. Fit graph displays the neighborhood. The percentage control centers the focus at 100%. Completed thoughts that link active thoughts stay visible. Show completed reveals other completed branches.
- **Relevant thoughts** provide background. Open Details → Relevant thoughts, or right-click the document title in the editor. Add a thought and optionally explain why it matters. Open the linked thought by clicking its title, use the pencil to change the reason, or unlink it. Each direction is independent. Background links may be reciprocal and never appear as dependency arrows. Shift+right-click in the editor retains the system context menu.

### Writing with references

In raw Markdown, Ctrl+F opens Find in the focused panel. Enter and Shift+Enter move between matches. Toggle Aa for case sensitivity. Expand the chevron to replace one match or all matches in that document. Esc closes the search bar. Ctrl+Z undoes a replacement.

- Click a document title to switch documents or right-click for the panel menu. The primary panel always shows a document owned by the current thought. **New document** creates a Markdown document in that thought. You can choose to open it beside the current document or replace the panel.
- **Add reference** opens an existing document in another panel, up to four panels total. The picker searches document and thought names within the workspace, including completed thoughts. The owning thought appears next to each reference title. Editing or renaming a reference updates the original. Opening a reference leaves relationships unchanged.
- **Switch document** (Ctrl+O) starts with the documents owned by the current thought. Type a name and press Enter to replace the current panel, even with four panels open. Selecting an open document focuses it.
- **Close panel** (Ctrl+W) keeps the document. Closing the last panel returns to the workspace. If only external references would remain, choose another primary document or return home.
- **Delete document** (Ctrl+Shift+Delete) requires confirmation. Delete from the owning thought, including from the document picker. If it was the last document, a blank Notes.md takes its place. Each document can appear once per layout.
- Two documents sit side by side. With three, the primary document spans the top. Four documents fill a grid. Drag a divider or focus it and press an arrow key. Double-click the divider or press Enter to centre it. Adding or closing a panel resets the proportions. Double-click a document title to maximise or restore the panel.
- **Preview** renders Markdown locally in a read-only view. Raw HTML displays as text. Links show their destination on hover and images display their alternative text. Each thought remembers its open documents, dividers, modes, selections and separate scroll positions for raw text and preview.

### Export for AI

Right-click a thought in the list, a dependency node, or a document title and choose **Export thought**. The editor exports the current thought even when a reference has focus. You can also use the Details view. The preview lists all included thoughts and their document counts. Choose a parent folder to create a folder named after the primary thought.

- Start with `_context.md`. It links to all included thoughts and their documents. Each thought has a separate `_thought.md` with its status, flags, outgoing relationships and reasons.
- The snapshot includes all documents owned by the primary thought, its direct dependencies and its direct relevant thoughts, including completed ones. A thought with both roles appears once. Deeper links are identified as outside the export. Opening a panel alone never adds it to the export.
- Markdown bodies are preserved exactly. The generated indexes use relative links and IDs. Exported names are made safe for Windows and duplicate names receive distinguishing suffixes. Existing links typed into a note are left as written.
- **Keep both** creates a numbered folder. **Replace** is offered only for an existing export of the same thought. It keeps the entire previous folder as a sibling backup. No files are sent to an AI service.

| Shortcut | Action |
| --- | --- |
| Ctrl+N | Create a thought in the workspace; create a file in the editor |
| Ctrl+K | Search and switch thoughts |
| Ctrl+F | Search thoughts in the workspace or find text in the active raw Markdown panel |
| F3 / Shift+F3 | Find the next or previous match in Markdown |
| Up / Down, Enter | Select a thought and open it |
| F2 | Edit the selected thought or rename the active document |
| CTRL+SHIFT+Y | Sync the current workspace now |
| Ctrl+Alt+Z | Bring the running app forward |
| Shift+F10 | Actions for the thought or document |
| CTRL+T+S | Change status of the selected or open thought |
| CTRL+T+P, CTRL+↑ / ↓ | Toggle pin, reorder pinned thoughts |
| CTRL+T+M, Ctrl+Shift+M | Set a reminder, focus a due reminder |
| Ctrl+O, Ctrl+W | Switch document, close panel |
| Ctrl+Alt+1–4, Ctrl+Tab / Ctrl+Shift+Tab | Focus by number, next or previous panel |
| Ctrl+Shift+Delete | Confirm deletion of the selected thought or document |
| CTRL+D+D | Insert local date, colon and newline |
| CTRL+D+T | Insert local date and time to the second, colon and newline |
| F11 | Maximise or restore panel |
| CTRL+Backspace | Return to the workspace from the editor |
| CTRL+SHIFT+B | Open beside or switch at four panels |
| Ctrl+Shift+D | Create a Markdown document |
| Ctrl+Shift+P | Toggle raw Markdown and preview for the active panel |
| Ctrl+Shift+E | Export the selected or open thought |
| Ctrl+Shift+L | Manage relevant thoughts in the editor |
| Ctrl+S | Flush pending edits immediately |
| Ctrl+Shift+N | New workspace |
| Ctrl+Shift+K | Switch workspace |
| Ctrl+1–9 | Switch to the numbered workspace |
| Ctrl+Alt+P | Show or hide the daily checklist |
| CTRL+, | Application settings and sync configuration |
| CTRL+SHIFT+A | Appearance |
| F1 | Show keyboard shortcuts |
| Esc | Dismiss a dialog or restore a maximised panel |

## Run on Windows

Requires Node.js 24, npm, stable Rust for MSVC, the Visual Studio C++ build tools with a Windows SDK, and WebView2. Run from the project directory in PowerShell.

```powershell
npm.cmd ci
npm.cmd run desktop
```

Use the desktop command for development. The frontend requires Tauri's native bridge. The Vite server alone does not provide database or window controls.

| Command | Purpose |
| --- | --- |
| `npm.cmd test` | Run Rust tests against temporary databases and Node tests for graph selection |
| `npm.cmd run build` | Type-check Vue and build the frontend |
| `npm.cmd run release` | Build the Windows executable at `src-tauri\target\release\your-brain.exe` |
| `npm.cmd run package:windows` | Build the executable and a current-user installer in `src-tauri\target\release\bundle\nsis` |

Close the running release executable before rebuilding it on Windows.

## GitHub builds and releases

Ongoing changes are committed and pushed to `develop`; `main` holds the stable code. Keep GitHub updated after each completed, validated change. The repository's `AGENTS.md` records this workflow for future coding sessions.

The **Build** GitHub Actions workflow runs tests and builds Windows x64 and Android ARM64 packages on every push to `develop` or `main`, and on pull requests targeting either branch. Download the `your-brain-package` artifact from the completed run; artifacts are retained for 14 days. It contains one versioned ZIP with Windows and Android folders, release notes, installation instructions and SHA-256 checksums. Windows includes an NSIS installer and portable ZIP. Both Windows binaries are unsigned. The portable executable requires WebView2; the installer can download it. Android branch builds contain a separate **Your Brain Test** debug app; they do not update the production app.

The **Release** workflow publishes a single `Your-Brain_VERSION_release.zip` asset when a version tag is pushed. Both platform builds must pass before publication. The ZIP contains the Windows installer and portable ZIP, plus a signed production Android APK that can update the existing app. GitHub also supplies its standard source archives automatically. The workflow checks the version in both npm files, both Cargo manifests and Tauri configuration, requires matching `Release-VERSION.md` notes, and requires the tagged commit to be on `main`. Android derives its version from package.json.

Android signing uses the existing key through encrypted repository secrets `ANDROID_KEYSTORE_BASE64` and `ANDROID_KEYSTORE_PASSWORD`; credentials never enter Git or the download. Release builds fail if signing is unavailable. Keep the original local key and password backup. To test the complete signed packaging path without publishing, manually run **Build** with `signed_android` enabled. The resulting ZIP is named as a candidate with its commit ID.

To release a validated commit on `main`, update all version files and release notes, commit and push, then run (replace the version as appropriate):

```powershell
git switch main
git pull --ff-only
git tag v1.8.0
git push origin v1.8.0
```

The workflow can also be run manually against an existing version tag. Selecting a branch fails validation to prevent an accidental release. An existing release is never overwritten; use a new version for new binaries. Check the Actions run before sharing a release.

## Data and architecture

The database lives at `%LOCALAPPDATA%\app.yourbrain.desktop\your-brain.sqlite3`. Development and release builds use the same database. Thought colours, reminder schedules and pins are stored in SQLite. The default colour preference is saved separately in WebView local storage.

- `src/` holds the Vue interface. `workspaces.ts` exposes a workspace snapshot. `WritingDesk.vue` coordinates panel changes and flushes. Each `NoteEditor.vue` owns a CodeMirror view and an independent preview. `autosave.ts` serializes writes and holds dirty state until the backend acknowledges the latest change.
- The editor saves after 400 ms of inactivity or after 3 seconds of continuous input, and flushes on blur, navigation, and normal window close. An interrupted process or power loss can lose unacknowledged input. SQLite checks the expected document revision before saving text. Position-only changes skip the Markdown and search indexes. In a conflict, copy the unsaved text before discarding the buffer.
- `editor_service.rs` creates the thought, document and primary panel together. Workspace resume records are removed when navigating home and cascade on thought deletion.
- `layout_service.rs` loads open documents and lists only metadata for the picker. It validates panel changes against the current ordered document IDs in a transaction. Each thought stores its own position and mode for each open document.
- `thought_service.rs` manages status, flags and permanent deletion. The list and picker share `list_thoughts.sql` for FTS5 prefix search and matching excerpts. The frontend discards stale responses and renders results in batches of 50.
- `relationship_service.rs` reads titles and links without document content. Each change and its resulting snapshot share a transaction. Vue Flow and Dagre load on demand. `dependencies.ts` walks in both directions from the focus, with up to two active hops and twelve neighboring nodes per direction to keep a busy workspace readable. The link manager and cycle detection still see the full workspace.
- `export_service.rs` takes a consistent SQLite snapshot after pending edits finish. `export_commands.rs` keeps the snapshot in Rust, opens the native folder picker, and stages the complete directory beside the destination before renaming it into place.
- `src-tauri/src/tauri_commands.rs` runs storage operations on the blocking pool with a shared, serialized SQLite connection. The workspace service owns transaction boundaries. The repository owns queries and schema initialization.
- `src-tauri/migrations/` contains ordered SQLite migrations. Append new migrations to the list in `repository.rs`. The schema version and schema changes commit together. Older builds reject newer schemas.
- UUIDs identify records. The internal integer keys on thoughts and documents keep FTS5 row IDs stable. SQLite updates the search indexes transactionally. Dependency cycles are rejected at insertion. Relevant links may form cycles.
- Layout geometry is JSON. Panel documents are foreign keys so deleting a document clears references even on other thoughts.

The app bundles Geist Variable and Lucide icons locally. Local workspaces require no online services. Linked workspaces use Firebase when connected.
