-- The last agreed snapshot and the live rows together form a durable change queue.
CREATE TABLE cloud_links(
    workspace TEXT PRIMARY KEY REFERENCES workspaces(id) ON DELETE CASCADE,
    project TEXT NOT NULL, group_id TEXT NOT NULL,
    paused INTEGER NOT NULL DEFAULT 0,
    rev INTEGER NOT NULL DEFAULT 0,
    base BLOB NOT NULL DEFAULT X'',
    incoming BLOB, incoming_rev INTEGER, checked INTEGER, issue TEXT,
    conflicts INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE TABLE cloud_device(
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    project TEXT NOT NULL, api_key TEXT NOT NULL, group_id TEXT NOT NULL,
    uid TEXT NOT NULL, label TEXT NOT NULL, scope TEXT NOT NULL
) STRICT;
