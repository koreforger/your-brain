# Your Brain shortcuts · Proposal 2

**For review.** These are proposed changes. Your Brain 1.4 still uses the shortcuts shown under F1.

CTRL+A selects all immediately. CTRL+X, CTRL+C, CTRL+V, CTRL+Z, CTRL+Y, CTRL+S and CTRL+F also act on the first press. None of these waits for a second key.

In Thoughts, CTRL+↑ and CTRL+↓ select the previous or next thought. ALT+↑ and ALT+↓ move a pinned thought. When a text field has focus, text navigation wins.

CTRL+W closes one panel. ALT+← returns to Thoughts. ALT+F4 exits the app. CTRL+Backspace deletes the previous word.

The two existing date stamps are the only sequences. In raw Markdown, hold CTRL and tap D then D for the date, or D then T for date and time. Esc cancels the sequence.

Less frequent actions use the nearest menu or dialog. Tab moves between controls, arrows choose an item, Enter applies and Esc cancels. Deleting anything still requires confirmation.

## Proposed changes

| Keys | Action | Behaviour |
|---|---|---|
| `CTRL+↑ / CTRL+↓` | Thought selection | Jump to the previous or next thought from the list. Keep plain arrow navigation too. |
| `ALT+P` | Pin or unpin | Free CTRL+P for Print. This proposal adds no printing feature. |
| `ALT+S` | Thought status | Open the selected thought’s status picker. CTRL+S stays Save. |
| `ALT+←` | Return to Thoughts | Replace the current CTRL+Backspace binding so deleting a word never leaves the editor. |
| `CTRL+H` | Replace | Open the replacement field in the active Markdown note. |
| `F9` | Sync now | Sync only this linked workspace. CTRL+SHIFT+Y still opens the full sync panel. |

## Text editing

| Keys | Action | Behaviour |
|---|---|---|
| `CTRL+A` | Select all | Select immediately in the focused field. Keep CTRL held and press C to copy everything. |
| `CTRL+X` | Cut | Cut the selection. |
| `CTRL+C` | Copy | Copy the selection. |
| `CTRL+V` | Paste | Paste at the cursor. |
| `CTRL+Z` | Undo | Undo the last text edit. |
| `CTRL+Y / CTRL+SHIFT+Z` | Redo | Redo the last undone edit. |
| `CTRL+Backspace / CTRL+Delete` | Delete a word | Delete the previous or next word. Stay in the editor. |
| `CTRL+← / CTRL+→` | Move by word | Add SHIFT to extend the selection. |
| `CTRL+↑ / CTRL+↓` | Move within text | Keep the editor’s normal paragraph movement. Add SHIFT to select. |
| `Home / End` | Start or end of line | Use CTRL with Home or End for the entire document. SHIFT extends the selection. |
| `CTRL+S` | Save | Save pending changes in all open notes to this device. Autosave still runs. |
| `CTRL+F` | Find | Search the current document. On the Thoughts screen, search the workspace. |
| `CTRL+H` | Find and replace | Open the replacement field in the active Markdown editor. |
| `F3 / SHIFT+F3` | Next or previous match | Enter and SHIFT+Enter also work in the Find field. |
| `Esc` | Close Find | Return to the note without changing the text. |

## Thoughts

| Keys | Action | Behaviour |
|---|---|---|
| `CTRL+↑ / CTRL+↓` | Previous or next thought | Move the selection in the thought list. Plain ↑ and ↓ also work when the list has focus. Leave the order unchanged. |
| `Enter` | Open thought | Open the selected thought. On a focused control, activate that control instead. |
| `CTRL+N` | New thought | Create a thought in the current workspace, including while editing another thought. |
| `CTRL+K` | Switch thought | Type part of the title or note, use ↑ or ↓, then press Enter. |
| `CTRL+F` | Search thoughts | Search titles, descriptions, document names and Markdown. Esc clears the search and returns to the list. |
| `F2` | Edit thought | Change the title, description, status or flags. |
| `ALT+S` | Change status | Focus the selected row’s status picker. Choose Idea, In progress, On hold or Done with the arrows and Enter. |
| `ALT+P` | Pin or unpin | Toggle the selected thought’s pin. Leave CTRL+P available for Print. |
| `ALT+↑ / ALT+↓` | Move a pin | Reorder a pinned thought by one place. Only the pinned section changes. |
| `CTRL+M` | Set or edit reminder | Use the selected thought in the list or the open thought in the editor. |
| `CTRL+SHIFT+L` | Relevant thoughts | Manage the selected or open thought’s relevant links. |
| `CTRL+SHIFT+E` | Export thought | Review the thought, documents and direct links before choosing a folder. |
| `SHIFT+F10` | Thought actions | Open the selected thought’s context menu. The Menu key also works. |
| `CTRL+SHIFT+Delete` | Delete thought | Open confirmation for this thought and its owned documents. Related thoughts and dependencies survive. |

## Notes and panels

| Keys | Action | Behaviour |
|---|---|---|
| `CTRL+SHIFT+D` | New note | Create a Markdown document in the open thought. |
| `CTRL+O` | Open or switch note | Replace the note in the active panel, even with four panels open. |
| `CTRL+SHIFT+A` | Open beside | Add a reference panel. With all four panels occupied, choose a replacement. |
| `CTRL+W` | Close panel | Keep the note. Closing the last panel returns to Thoughts. |
| `ALT+←` | Back to Thoughts | Save pending edits and leave the editor. Keep the panel layout for next time. |
| `F2` | Rename note | Rename the active document. |
| `CTRL+SHIFT+P` | Markdown preview | Toggle between raw Markdown and the rendered preview. |
| `CTRL+1 … CTRL+4` | Focus a panel | Choose an open panel by position. |
| `CTRL+Tab / CTRL+SHIFT+Tab` | Next or previous panel | Cycle through the open panels. |
| `F11` | Maximise or restore panel | Esc also restores a maximised panel after any open dialog or Find panel is closed. |
| `SHIFT+F10` | Note actions | Open the active document’s menu, including Copy Markdown. |
| `CTRL+SHIFT+Delete` | Delete note | Confirm deletion of the active or highlighted owned document. A reference must be deleted from its own thought. |
| `CTRL+D+D` | Insert date | Insert yyyy-MM-dd followed by a colon and a new line in raw Markdown. |
| `CTRL+D+T` | Insert date and time | Insert yyyy-MM-dd HH:mm:ss followed by a colon and a new line in raw Markdown. |

## App and workspaces

| Keys | Action | Behaviour |
|---|---|---|
| `F1` | Keyboard shortcuts | Show the app’s shortcut reference. |
| `CTRL+,` | Appearance | Choose colours for this thought or the app default. |
| `CTRL+SHIFT+N` | New workspace | Create a local workspace. |
| `CTRL+SHIFT+K` | Switch workspace | Choose the workspace to open. |
| `F9` | Sync now | Sync only the current linked workspace. If offline, queue one request. If unlinked, open settings without publishing. |
| `CTRL+SHIFT+Y` | Workspace sync | Manage connections, linked workspaces, queued requests and conflict copies. |
| `CTRL+SHIFT+M` | Focus a due reminder | Move focus to the current reminder alert. |
| `CTRL+ALT+Z` | Bring Your Brain forward | Keep the current Windows shortcut. One press restores and focuses the running app. It never launches a closed app. |
| `ALT+Space` | Window menu | Use the Windows window menu for minimise, maximise or restore where available. |
| `ALT+F4` | Quit Your Brain | Save local changes and exit. Stay open if saving fails. |

## Dialogs and menus

| Keys | Action | Behaviour |
|---|---|---|
| `Tab / SHIFT+Tab` | Next or previous control | Move between fields, options and buttons. A dialog keeps focus until closed. |
| `↑ / ↓ / ← / →` | Choose an option | Navigate menus, lists, palette swatches or a focused control. |
| `Space` | Toggle or activate | Toggle a checkbox or activate a focused button. In text, type a space. |
| `Enter` | Open, save or apply | Use the highlighted choice. A multiline field still accepts a new line. Destructive confirmations start on Cancel. |
| `Esc` | Cancel or go back | Dismiss the topmost menu or dialog and return focus to its owner. |

## Thoughts and filters · actions

| Action | Keyboard path |
|---|---|
| Filter by status | Press CTRL+F, then Tab to the status filter. Choose Open, All statuses, Idea, In progress, On hold or Done. Open excludes Done. |
| Filter by flag | Press CTRL+F, then Tab twice. Select a flag or All flags. Combine it with search and status. |
| Clear filters | Clear the search, choose All statuses and All flags. With no matches, use the Clear filters button. |
| Complete or reopen | Use ALT+S and choose Done or In progress. To find a completed thought, filter by Done. |
| Edit flags | Press F2. Tab to the flag field, type a name and press Enter to add it. Activate a flag’s remove button to remove it. |
| Details or Dependencies | Tab to the view buttons and activate Details or Dependencies. |
| Select a reminder | From the thought list, → focuses the selected row’s bell. Enter opens it. ← returns to the list. |

## Notes and search · actions

| Action | Keyboard path |
|---|---|
| This thought or other thoughts | Press CTRL+O. Choose the source, search, then use ↑ or ↓ and Enter. Opening a reference keeps its original owner. |
| Where to create a note | Press CTRL+SHIFT+D. Toggle Open in a new panel with Space when a slot is available. |
| Copy whole Markdown | Press SHIFT+F10, choose Copy Markdown and press Enter. CTRL+C always copies the selection. |
| Adjust panel sizes | Tab to a divider. Use ← or → for width and ↑ or ↓ for height. Enter resets that divider. |
| Match case and replace | Press CTRL+H. Tab to Match case, Replace or Replace all. Use Space or Enter on the focused control. |

## Graph and links · actions

| Action | Keyboard path |
|---|---|
| Manage dependencies | Press SHIFT+F10 on a thought and choose Manage dependencies. In the graph, use Add dependency for the focused node. |
| Add a link | Search in Dependencies or Relevant thoughts, select a thought and confirm. Add an optional reason for a relevant link. |
| Review or remove a link | Tab to the linked thought to open it, the pencil to edit its reason or Remove link to confirm removal. Keep both thoughts. |
| Open or focus a node | Tab to a graph node and press Enter to open it. Use its menu to focus that branch, manage dependencies or export. |
| Return or reveal | Choose Back to selection or Show completed on the graph when available. |
| Zoom or fit | Tab to Zoom out, Zoom in, the percentage for 100% or Fit graph. Press Enter. |
| Pan the graph | With the graph canvas focused, use the arrow keys. Esc returns focus to the list. |

## Reminders and appearance · actions

| Action | Keyboard path |
|---|---|
| Schedule or reschedule | Press CTRL+M. Tab through date, time, presets and message. Choose ten minutes, an hour, tomorrow or next week, or enter your own date and time. Save with Enter. |
| Remove a reminder | Press CTRL+M on a scheduled thought. Tab to Remove and activate it. |
| Review due alerts | Press CTRL+SHIFT+M. Tab to Previous or Next when several alerts are due. |
| Act on a reminder | Choose Open thought, snooze for ten minutes, reschedule or dismiss. Only the focused alert changes. |
| Choose a colour | Press CTRL+, to open Appearance. Choose This thought or App default. Use arrows, Home or End to select a swatch, Enter to apply or Esc to cancel. Use app default clears an override. |

## Sync and export · actions

| Action | Keyboard path |
|---|---|
| Pair or disconnect | Press CTRL+SHIFT+Y. Paste the device token and choose Connect, or select Disconnect this PC and confirm. |
| Sync every workspace | Open Workspace sync and choose Sync all linked workspaces. Paused links stay paused. |
| Publish or download | Choose Publish on a local workspace and confirm, or use Open from cloud and select Download. Select a workspace name to open its local copy. |
| Manage a link | Select Pause, Resume, Reconnect or Cancel queued sync on that workspace. Pause before choosing Remove link and confirming. |
| Copy an ID | Focus Copy device ID or Copy workspace ID and press Enter. |
| Resolve conflict copies | Choose Compare. Review the texts and choose Keep both, Keep recovery, Use original or Use copy text. Acknowledge older notices with Got it. |
| Export a thought | Press CTRL+SHIFT+E. Review the included thoughts, choose a folder and select Keep both or Replace if needed. Use Back to reconsider. |
| After export | Choose Open folder, Copy folder path or Done. If an operation fails, Tab to Retry and press Enter. |
