# YOUR BRAIN

**Problem statement, product rationale and Rust technical specification**  
Prototype specification | 14 December 2026

## 1. The problem

The user thinks on paper: writing is part of discovering and refining an idea, not merely recording an already formed conclusion. A new question or technical idea often triggers another Notepad window. Many ideas remain unfinished while attention moves between subjects. Most notes eventually become prompts for AI discussion or implementation.

The current workflow creates dozens or hundreds of disconnected Notepad windows. Starting is fast, but finding an earlier train of thought, resuming it, seeing dependencies, or assembling relevant background is difficult. **The application must reduce clutter without introducing more friction than Notepad.**

## 2. Preferences and constraints

- Speed is the primary quality attribute. Capture, typing, switching and resuming must feel immediate.
- Minimal interface: no formatting toolbars, dashboard clutter or mandatory organisation before typing.
- Markdown only, with raw editing and read-only rendered preview.
- Frequent context switching must preserve unfinished text and the user's place without manual saving.
- A **thought** is a short, high-level topic or idea; detailed reasoning lives in documents owned by that thought.
- One default workspace named `your-brain`; additional workspaces are optional.
- This is a Notepad replacement prototype, not a collaboration, task-management or enterprise knowledge platform.
- Exported Markdown must be easy to give to AI tools; no AI integration is required.

## 3. Product concept and rationale

Your Brain separates **workspaces**, **thoughts** and **documents**:

- **Workspace:** A collection of thoughts, defaulting to `your-brain`.
- **Thought:** A high-level idea with a title, status, optional flags and relationships.
- **Document:** The Markdown text where the idea is developed. A thought owns one or more documents.

There are two primary screens: **Thought Management** and **Thought Development**. Dependencies belong to ideas and implementation order, while the writing surface remains an ordinary document editor. Reference documents can appear alongside the current document without copying them or changing their ownership. Panel layouts are presentation state, not document content.

## 4. Functional specification

### 4.1 Workspaces and thought lifecycle

- On first launch, create `your-brain`. Permit additional workspaces without requiring them.
- Creating a thought requires only a title, sets status to **In Progress**, creates `Notes.md`, and opens its editor.
- Exactly two V1 statuses: **In Progress** and **Done**. Flags are separate optional markers.
- Done thoughts disappear from the list unless **Show Completed** is enabled.
- Done thoughts remain in the dependency diagram when needed to preserve a visible dependency chain; otherwise they may be hidden. They remain clickable.
- Deletion is permanent after confirmation: delete the thought, its owned documents, all dependency and Relevant relationships referencing it, and stale panel-layout references. No recycle bin in V1.

### 4.2 Thought Management screen

Two adjacent areas:

1. **Dependency diagram:** Interactive graph of implementation dependencies, supporting pan, zoom and context menus. Single-click a node to open its detailed editor.
2. **Thought list:** Searchable, with title, status and flags; double-click an entry to open it. Make recently used thoughts easy to find.

The diagram shows **dependencies only**, not Relevants. Prefer a focused graph around the selected thought instead of rendering hundreds of nodes at once. Show Completed reveals otherwise hidden completed thoughts.

### 4.3 Two distinct relationships

| Relationship | Meaning | Managed on | Rules |
| --- | --- | --- | --- |
| **Dependency** | Thought A requires thought B to be successfully implemented. | Thought Management diagram | Directional; no self-reference or cycles. |
| **Relevant** | Thought B provides background necessary to understand or design A, without being an implementation prerequisite. | Thought Development context menu and thought metadata | Directional; cycles allowed; optional explanatory reason. |

Relevants are logically embedded in the current thought's metadata but may be stored in a relational table. Opening a document as a reference does **not** automatically create a Relevant relationship. Completed thoughts can be relevant.

### 4.4 Thought Development screen

Open the selected thought with its primary document filling the entire screen. The user may add up to three other documents as references. Each panel has a **permanently visible title and content**. No permanent buttons or formatting toolbar. All panels may be edited, but the primary document remains the current thought's context.

| Open panels | Default layout |
| --- | --- |
| 1 | One document, 100% of editor area. |
| 2 | Side-by-side vertical split, 50/50. |
| 3 | Primary document occupies the top 50%; two references split the bottom half equally. |
| 4 | Four equal quadrants; primary document top-left. |

- Splitters may be resized; standard proportions are restored when panel count changes, with custom positions optionally remembered per arrangement.
- Remember open documents, raw/preview mode, cursor, scroll positions and layout per thought.
- Closing a panel never deletes its document. Double-clicking a panel title temporarily maximises it and restores the previous layout.
- Right-click menus: Add Reference, New Document, Replace Document, Close Panel, Raw/Preview, Rename, Copy Markdown, Maximise/Restore.
- Clicking a panel title can open the document selector.
- **Raw Markdown is the default**; rendered preview is read-only. Modes and scrolling are independent per panel.

### 4.5 Keyboard and navigation

| Input | Behaviour |
| --- | --- |
| `Ctrl+N` | Create a thought and open its `Notes.md`. |
| `Ctrl+K` | Search and switch thoughts. |
| `Ctrl+Backspace` | Return from Thought Development to Thought Management; intentionally overrides delete-previous-word. |
| Single-click diagram node | Open selected thought's detailed editor. |
| Double-click thought list entry | Open selected thought's detailed editor. |

Menus and dialogs take precedence over global shortcuts. Navigation must flush unsaved edits or report a persistence failure without discarding the buffer.

### 4.6 Export for AI

**Export Thought** from a context menu asks for a destination folder and writes:

1. The selected thought and all its Markdown documents.
2. Its **direct** dependencies and their documents.
3. Its **direct** Relevants and their documents, including completed thoughts.
4. A root `_context.md` explaining the primary thought, included thoughts, document inventory and relationships.
5. One `_thought.md` per included thought with title, status, flags, dependencies, Relevants and their reasons.

Every document remains a separate `.md` file. Use relative Markdown links and stable identifiers to distinguish duplicate titles. Export is a consistent snapshot, never modifies the source, and warns before overwriting a destination. Recursive traversal and selective export are deferred.

Example:

```text
Event Flag Storage/
  _context.md
  Event Flag Storage/
    _thought.md
    Notes.md
    Requirements.md
  Event Processing/
    _thought.md
    Architecture.md
  Fraud Scoring/
    _thought.md
    Requirements.md
```

## 5. Rust technical architecture

### 5.1 Recommended stack

| Layer | Technology | Responsibility |
| --- | --- | --- |
| Desktop shell | **Tauri 2** | Native window, file dialogs, commands and packaging. |
| Backend | **Rust** | Thought/document operations, relationships, export and persistence. |
| Frontend | **Vue 3 + TypeScript** | Two screens, panels, context menus and local editor state. |
| Markdown editor | **CodeMirror 6** | Raw editing, selection, undo/redo and cursor state. |
| Markdown preview | **markdown-it** with sanitisation | Read-only rendered Markdown. |
| Dependency diagram | **Vue Flow** | Interactive directed graph and focused navigation. |
| Database | **SQLite + rusqlite** | Durable local storage and transactions. |
| Search | **SQLite FTS5** | Indexed thought and document text search. |

Tauri is preferred to a VS Code extension because the application needs its own low-chrome interface and progressive editor layout. It is preferred to a purely native Rust UI for the prototype because CodeMirror supplies mature editing behaviour without building editor primitives from scratch.

### 5.2 Proposed Rust modules

- `domain`: Workspace, Thought, Document, Dependency, Relevant, Flag and Layout types plus invariants.
- `repository`: SQLite queries, migrations and transactions; no UI logic.
- `thought_service`: Create, update status, list, search and permanently delete thoughts.
- `relationship_service`: Validate dependencies, detect cycles, add/remove Relevants and reasons.
- `document_service`: Create, load, update and version documents.
- `layout_service`: Save and restore panel arrangements and per-panel state.
- `export_service`: Compute export set and write safe, consistent Markdown snapshots.
- `tauri_commands`: Thin IPC adapters that validate requests and delegate to services.

### 5.3 Logical data model

| Table | Core fields / notes |
| --- | --- |
| `workspaces` | `id`, `name`, `created_at`; initial record named `your-brain`. |
| `thoughts` | `id`, `workspace_id`, `title`, `description`, `status` (`IN_PROGRESS`/`DONE`), `created_at`, `updated_at`, `last_opened_at`. |
| `documents` | `id`, `thought_id`, `title`, `markdown`, `created_at`, `updated_at`, `revision`. |
| `dependencies` | `thought_id`, `depends_on_thought_id`; unique pair, no self-edge or cycle. |
| `relevants` | `thought_id`, `relevant_thought_id`, `reason`; unique pair, no self-edge. |
| `flags`, `thought_flags` | Optional named markers and assignments. |
| `thought_layouts` | `thought_id`, `layout_json`, `updated_at`; document IDs, modes, scroll/cursor and split ratios. |
| `document_revisions` | Optional coarse recovery snapshots, not one per keystroke. |
| FTS5 index | Searchable titles, descriptions and Markdown, updated transactionally. |

Use stable UUID identifiers, never titles, for relationships and layout references. Enforce foreign keys and `ON DELETE CASCADE` for owned records and inbound/outbound relationships. Deleting a thought also cleans layouts in other thoughts referencing its documents.

### 5.4 Persistence and responsiveness

- Keep active CodeMirror document state in frontend memory; **no backend call per keystroke**.
- Debounce autosave (initial proposal: 300–500 ms after typing pauses), flushing on navigation, blur and shutdown where feasible.
- Run database operations off the UI thread. Use SQLite WAL and short transactions.
- Use monotonic revisions/write sequences to prevent older autosaves overwriting newer content.
- Retain dirty text until persistence is acknowledged. On failure, show a clear error and offer retry.
- Load reference documents on demand. Recalculate graph layout only when graph data changes.
- Sanitise rendered Markdown and disable untrusted executable content.

### 5.5 Suggested Tauri commands

`list_thoughts`, `create_thought`, `update_thought`, `delete_thought`, `get_thought`, `search`, `add_dependency`, `remove_dependency`, `add_relevant`, `remove_relevant`, `list_documents`, `create_document`, `load_document`, `save_document`, `save_layout`, `load_layout`, `export_thought`.

Commands return structured success/error information; multi-record mutations use transactions.

## 6. Prototype performance targets

These are proposed engineering targets to **measure on the intended Windows workstation**, not guaranteed framework benchmarks.

| Operation | Initial target |
| --- | --- |
| Cold start to usable editor | Under 1 second, subject to measurement. |
| Switch thought / open ordinary document | Under 50 ms perceived UI response. |
| Add/remove panel | Under 50 ms perceived UI response. |
| Search 1,000 thoughts | Under 100 ms for indexed queries. |
| Typing | No noticeable pauses during autosave or graph activity. |
| Graph interaction | Smooth pan/zoom at typical focused graph sizes. |

## 7. Prototype delivery and acceptance

Build in two short vertical slices:

1. **Slice A:** Launch, default workspace, create thought, edit `Notes.md`, autosave, switch, restart and restore. Prove the Notepad replacement first.
2. **Slice B:** Thought list and focused dependency graph, both relationship types, progressive 1–4 panel layouts, status filtering, permanent deletion and Markdown export.

Test with approximately 1,000 thoughts, 2,000+ documents, 100+ dependencies, large Markdown notes and duplicate titles. These are test fixtures, not capacity limits.

**Acceptance:** Capture and write immediately; switch away and back without losing text, caret, panel positions or modes; mark Done and observe list/graph behaviour; delete and verify all references disappear; export and verify complete, navigable Markdown files.

## 8. Explicit non-goals and deferred choices

- No AI API, VS Code integration, cloud sync, collaboration, project scheduling or task automation.
- No rich-text editor, formatting toolbar, arbitrary panel nesting or more than four simultaneous documents.
- No elaborate taxonomy or statuses beyond In Progress and Done.
- No recursive export, selective export wizard or advanced revision-diff UI in V1.
- Defer whether flags are user-defined, how much revision history to retain, and whether a workspace-wide dependency overview is the default.

## 9. Reference documentation

- Tauri 2 architecture: https://v2.tauri.app/concept/architecture/
- VS Code Webview API (comparison): https://code.visualstudio.com/api/extension-guides/webview
- VS Code Custom Editor API (comparison): https://code.visualstudio.com/api/extension-guides/custom-editors
- egui documentation (alternative considered): https://docs.rs/egui/latest/

The functional requirements originate from the design discussion. Technology choices and performance targets are recommendations for the prototype.
