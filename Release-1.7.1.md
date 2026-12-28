# Your Brain 1.7.1

- Removed the extra workspace row. The existing title bar now reads Your Brain > (workspace) (workspace) > thought. Every workspace has a button; the active one is highlighted. Long names share the available width and show their full names in tooltips. Click the active workspace while editing to return to its overview. Ctrl+1–9 still switches workspaces.
- Removed the far-right Workspaces… button. Right-click any workspace, press Ctrl+Shift+K, or use Application settings → Workspaces → Manage workspaces.
- Moved Today immediately after the Application Settings button in the title bar. Ctrl+Alt+P still toggles the daily checklist.
- The default workspace maximum is five. Change the limit (1–100) in Application settings → Workspaces. The setting is saved on this PC. Creation, downloads and manual restores enforce it. Existing workspaces stay visible and accessible even if you lower the limit below their count; incoming sync updates retain existing data.
- Ctrl+N now opens New file when a thought is open. In the workspace overview it continues to create a thought. Ctrl+Shift+D remains available for creating a document.
- Retained the file-screen layout and individual Markdown export from 1.7.0.

Close Your Brain before running Your Brain Setup.exe. The standalone Your Brain.exe uses the same database. Windows builds are unsigned. No workspace database schema upgrade is needed. Android is unchanged.

GPT integration remains deferred; see Release-1.7.0.md in the repository for the researched options.

Validation: Vue type-check and production build, Rust and Node tests including workspace limit persistence/enforcement and the 1.7.0 checklist/export tests. Existing environment-dependent tests remain skipped.
