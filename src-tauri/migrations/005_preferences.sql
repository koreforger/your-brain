ALTER TABLE thoughts ADD COLUMN pin_position INTEGER;
ALTER TABLE thoughts ADD COLUMN colour TEXT;
ALTER TABLE thoughts ADD COLUMN remind_at INTEGER;
ALTER TABLE thoughts ADD COLUMN reminder TEXT NOT NULL DEFAULT '';
CREATE INDEX due_reminders ON thoughts(remind_at) WHERE remind_at IS NOT NULL;
CREATE INDEX pinned_thoughts ON thoughts(workspace_id,pin_position) WHERE pin_position IS NOT NULL;
