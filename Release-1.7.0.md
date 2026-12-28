# Your Brain 1.7.0

Windows release with workspace navigation, visible thought files, a daily checklist and single-file Markdown export.

- A compact strip shows all workspaces and highlights the active one. Ctrl+1–9 switches workspaces, saving pending edits first. Long lists scroll horizontally. Workspaces… opens rename, deletion, recovery and creation.
- The editor lists every document owned by the thought, including files without an open panel. Click a filename to open it. An already open file receives focus; other files replace the primary panel after saving.
- Use the download icon beside a file to save its exact Markdown through the Windows Save dialog. Export thought… retains the existing export of the thought and direct relationships. Exported files can be attached to email or uploaded to ChatGPT.
- Today opens one floating daily checklist shared across workspaces on this PC. Press Ctrl+Alt+P to show or hide it. Enter adds a reminder; tick to complete, or use the trash button. Date controls retain and revisit individual days. Entries are saved after each action in daily-checklist.sqlite3 beside the app database; this scratchpad stays local.
- Ctrl+Alt+1–4 now focuses editor panels. Ctrl+Tab and Ctrl+Shift+Tab still cycle panels. F1 lists the updated shortcuts.

## Install

Close Your Brain, then run Your Brain Setup.exe, or run the standalone Your Brain.exe. Both use your existing local database. Builds are unsigned and require WebView2; the installer can download it if missing. No workspace schema migration is introduced by this release. Android is unchanged.

## GPT integration: available routes and limitations

Integration was deliberately deferred in this release.

1. Your Brain to GPT: export individual Markdown files and upload them into a ChatGPT project's Sources area, or paste a prompt into a project chat. For a whole thought bundle, upload the relevant .md files from its export folder; uploading the folder itself is not a project-sync mechanism.
2. GPT to Your Brain: copy responses or conversations into a thought today. A future importer can turn ChatGPT data-export conversations into Markdown thoughts. Data exports are snapshots, with account/workspace availability restrictions, rather than a live feed.
3. The desktop app now distinguishes ChatGPT projects from local projects with access to computer folders. An exported Markdown folder can serve as context for a local project where supported. An ordinary ChatGPT project does not directly monitor a local folder. Files require uploading or a supported connected source.
4. I found no documented public API for a third-party app to read/write the user's personal ChatGPT project chats directly. The OpenAI developer API can power separate conversations inside Your Brain; that alone would not synchronize the ChatGPT Windows app's existing projects or history. Avoid designing a release around undocumented internal endpoints.

Recommended next step: clipboard actions plus a Markdown/ChatGPT export importer, with explicit choice of destination workspace and preview before import. Consider a connector separately if ongoing search of notes from ChatGPT is needed.

Sources checked December 23, 2026:
- https://help.openai.com/en/articles/10169521-projects-in-chatgpt
- https://help.openai.com/en/articles/7260999-exporting-your-chatgpt-history-and-data
- https://learn.chatgpt.com/docs/projects?surface=app

## Validation

Frontend TypeScript and production builds passed. Rust and Node tests cover the existing workspace/editor behavior, independent checklist days and completion, and exact single-document Markdown export including replacement and neighboring-file preservation. Environment-dependent cloud/emulator tests remain skipped by the existing suite.
