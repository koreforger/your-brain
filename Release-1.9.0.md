# Your Brain 1.9.0

## Convert thoughts and documents on Windows

- Hold Ctrl, press T, then Down to move the selected or open thought into another thought in the same workspace. You can also use the thought's right-click menu or **Convert…** in the editor file toolbar.
- Choose an existing destination and review before confirming. Every owned file is preserved, including files that are not open. A single file takes the original thought's name; multiple files keep their names. The original thought is removed after the files are safely transferred. Duplicate filenames remain separate documents.
- Thought-only properties cannot remain active on a document. If present, the original description, status, colour, pin, reminder, flags and incoming/outgoing relationships are recorded in an additional `thought details.md` document. Their former relationships and reminder stop being active. The review explains this; conversion has no one-step Undo.
- Hold Ctrl, press T, then Up to promote the focused document into a new thought. Review or change the title and confirm. Other documents stay in their original thought. A blank Notes.md replaces the file if it was the last owned document. A focused reference is promoted from its actual owner, shown in the review.
- Pending edits save before the review. A changed source blocks confirmation rather than applying a stale conversion. Markdown is preserved exactly. Local open references follow the transferred file; other devices may need to reopen their reference panels after syncing. Existing sync clients understand the operation, and concurrent edits are retained by the existing recovery mechanism.

## Close documents with Alt+F4

On the document screen, Alt+F4 saves pending edits and closes only the focused panel. It does not delete a document and does not open an unwanted replacement panel. Repeat to close each open document, including references. With every panel closed, the thought stays open with an empty-editor message. Press Alt+F4 again to return to the workspace.

The file toolbar can reopen saved files or create a new one. Opening the thought again after returning to the workspace opens an owned document. A save failure keeps the panel open. Active operations block closing. The window's **X** button still saves and quits the app. Alt+F4 on the workspace screen retains normal window closing. Ctrl+W retains its previous behaviour.

## Package and compatibility

The GitHub Release includes one ZIP with the Windows x64 installer, portable Windows package, signed Android ARM64 APK, instructions and checksums. Windows binaries remain unsigned and require WebView2. Android uses the shared 1.9.0 version and core; the conversion menus and desktop shortcuts are Windows features. No database schema migration is introduced. Close the app before installing an update and keep backups of important notes.

Validation covers exact text, local references, metadata preservation, stale-review rejection, workspace boundaries, sync merge/apply with concurrent edits, and closing/reopening all panels, in addition to the existing application tests. Browser checks use synthetic data and a mocked native bridge; they do not exercise live Firebase or an OS-level Alt+F4 event.
