-- UTC milliseconds. Identifiers are UUIDs generated in Rust.
CREATE TABLE workspaces (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(name)) > 0),
    created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
) STRICT;

CREATE TABLE session (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    workspace_id TEXT NOT NULL REFERENCES workspaces(id)
) STRICT;

CREATE TABLE thoughts (
    search_id INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    description TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'IN_PROGRESS' CHECK (status IN ('IN_PROGRESS', 'DONE')),
    created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
    updated_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
    last_opened_at INTEGER,
    UNIQUE (workspace_id, id)
) STRICT;
CREATE INDEX thoughts_recent ON thoughts(workspace_id, last_opened_at DESC);

CREATE TABLE documents (
    search_id INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    thought_id TEXT NOT NULL REFERENCES thoughts(id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    markdown TEXT NOT NULL DEFAULT '',
    revision INTEGER NOT NULL DEFAULT 0 CHECK (revision >= 0),
    created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
    updated_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
) STRICT;
CREATE INDEX documents_owner ON documents(thought_id);

-- Both endpoints must belong to the same workspace.
CREATE TABLE dependencies (
    workspace_id TEXT NOT NULL,
    thought_id TEXT NOT NULL,
    depends_on_thought_id TEXT NOT NULL,
    PRIMARY KEY (thought_id, depends_on_thought_id),
    CHECK (thought_id <> depends_on_thought_id),
    FOREIGN KEY (workspace_id, thought_id) REFERENCES thoughts(workspace_id, id) ON DELETE CASCADE,
    FOREIGN KEY (workspace_id, depends_on_thought_id) REFERENCES thoughts(workspace_id, id) ON DELETE CASCADE
) STRICT;
CREATE INDEX dependencies_inbound ON dependencies(workspace_id, depends_on_thought_id);

CREATE TRIGGER check_dependency BEFORE INSERT ON dependencies BEGIN
    SELECT RAISE(ABORT, 'dependency cycle') WHERE EXISTS (
        WITH RECURSIVE ancestors(id) AS (
            SELECT NEW.depends_on_thought_id
            UNION
            SELECT d.depends_on_thought_id FROM dependencies d JOIN ancestors a ON d.thought_id = a.id
        )
        SELECT 1 FROM ancestors WHERE id = NEW.thought_id
    );
END;
-- Changing endpoints requires delete + insert so the cycle check always runs.
CREATE TRIGGER immutable_dependency BEFORE UPDATE ON dependencies BEGIN
    SELECT RAISE(ABORT, 'replace the dependency instead');
END;

CREATE TABLE relevants (
    workspace_id TEXT NOT NULL,
    thought_id TEXT NOT NULL,
    relevant_thought_id TEXT NOT NULL,
    reason TEXT,
    PRIMARY KEY (thought_id, relevant_thought_id),
    CHECK (thought_id <> relevant_thought_id),
    FOREIGN KEY (workspace_id, thought_id) REFERENCES thoughts(workspace_id, id) ON DELETE CASCADE,
    FOREIGN KEY (workspace_id, relevant_thought_id) REFERENCES thoughts(workspace_id, id) ON DELETE CASCADE
) STRICT;
CREATE INDEX relevants_inbound ON relevants(workspace_id, relevant_thought_id);

CREATE TABLE flags (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    UNIQUE (workspace_id, name),
    UNIQUE (workspace_id, id)
) STRICT;
CREATE TABLE thought_flags (
    workspace_id TEXT NOT NULL,
    thought_id TEXT NOT NULL,
    flag_id TEXT NOT NULL,
    PRIMARY KEY (thought_id, flag_id),
    FOREIGN KEY (workspace_id, thought_id) REFERENCES thoughts(workspace_id, id) ON DELETE CASCADE,
    FOREIGN KEY (workspace_id, flag_id) REFERENCES flags(workspace_id, id) ON DELETE CASCADE
) STRICT;
CREATE INDEX flags_assigned ON thought_flags(workspace_id, flag_id);

-- Geometry only. Keep document references outside JSON for reliable cascading deletion.
CREATE TABLE thought_layouts (
    thought_id TEXT PRIMARY KEY REFERENCES thoughts(id) ON DELETE CASCADE,
    layout_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(layout_json)),
    updated_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
) STRICT;
CREATE TABLE layout_panels (
    thought_id TEXT NOT NULL REFERENCES thought_layouts(thought_id) ON DELETE CASCADE,
    slot INTEGER NOT NULL CHECK (slot BETWEEN 0 AND 3),
    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    mode TEXT NOT NULL DEFAULT 'raw' CHECK (mode IN ('raw','preview')),
    cursor INTEGER NOT NULL DEFAULT 0 CHECK (cursor >= 0),
    scroll_top REAL NOT NULL DEFAULT 0,
    scroll_left REAL NOT NULL DEFAULT 0,
    PRIMARY KEY (thought_id, slot)
) STRICT;
CREATE INDEX panels_by_document ON layout_panels(document_id);
