-- No row means the user returned to the workspace instead of leaving a note open.
CREATE TABLE workspace_resume (
    workspace_id TEXT PRIMARY KEY,
    thought_id TEXT NOT NULL,
    FOREIGN KEY (workspace_id, thought_id) REFERENCES thoughts(workspace_id, id) ON DELETE CASCADE
) STRICT;

ALTER TABLE layout_panels ADD COLUMN anchor INTEGER NOT NULL DEFAULT 0 CHECK (anchor >= 0);
UPDATE layout_panels SET anchor = cursor;
ALTER TABLE layout_panels ADD COLUMN scroll_from INTEGER NOT NULL DEFAULT 0 CHECK (scroll_from >= 0);
ALTER TABLE layout_panels ADD COLUMN scroll_offset REAL NOT NULL DEFAULT 0;
