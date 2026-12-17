-- All times are UTC milliseconds. Only local content transactions enqueue changes.
ALTER TABLE cloud_links ADD COLUMN first_pending INTEGER;
ALTER TABLE cloud_links ADD COLUMN last_attempt INTEGER;
ALTER TABLE cloud_links ADD COLUMN retry_after INTEGER;
ALTER TABLE cloud_links ADD COLUMN failures INTEGER NOT NULL DEFAULT 0;
ALTER TABLE cloud_links ADD COLUMN manual INTEGER NOT NULL DEFAULT 0;
ALTER TABLE cloud_links ADD COLUMN blocked INTEGER NOT NULL DEFAULT 0;
ALTER TABLE cloud_links ADD COLUMN generation INTEGER NOT NULL DEFAULT 0;
ALTER TABLE cloud_links ADD COLUMN applying INTEGER NOT NULL DEFAULT 0;
ALTER TABLE cloud_links ADD COLUMN lease TEXT;
ALTER TABLE cloud_links ADD COLUMN lease_until INTEGER;
ALTER TABLE cloud_links ADD COLUMN capture_gen INTEGER;
ALTER TABLE cloud_links ADD COLUMN after_capture INTEGER;
ALTER TABLE cloud_links ADD COLUMN started_gen INTEGER;
ALTER TABLE cloud_links ADD COLUMN after_start INTEGER;
ALTER TABLE cloud_links ADD COLUMN outgoing BLOB;
ALTER TABLE cloud_links ADD COLUMN outgoing_hash TEXT;
ALTER TABLE cloud_links ADD COLUMN sent_rev INTEGER;
ALTER TABLE cloud_links ADD COLUMN continuation INTEGER;
ALTER TABLE cloud_links ADD COLUMN rebuild INTEGER NOT NULL DEFAULT 0;
UPDATE cloud_links SET rebuild=1, last_attempt=checked;

CREATE TABLE sync_changes (
    workspace TEXT NOT NULL REFERENCES cloud_links(workspace) ON DELETE CASCADE,
    entity TEXT NOT NULL, generation INTEGER NOT NULL,
    first_at INTEGER NOT NULL, deleted INTEGER NOT NULL,
    PRIMARY KEY (workspace,entity)
) STRICT;
CREATE TABLE sync_conflicts (
    workspace TEXT NOT NULL REFERENCES cloud_links(workspace) ON DELETE CASCADE,
    document TEXT PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
    original TEXT REFERENCES documents(id) ON DELETE SET NULL
) STRICT;

-- View centralises journalling for the full set of content triggers.
CREATE VIEW local_edit AS SELECT workspace, entity, deleted FROM sync_changes;
CREATE TRIGGER record_local_edit INSTEAD OF INSERT ON local_edit BEGIN
  UPDATE cloud_links SET generation=generation+1,
    first_pending=coalesce(first_pending,CAST(unixepoch('subsec')*1000 AS INTEGER)),
    after_start=CASE WHEN lease IS NOT NULL THEN coalesce(after_start,CAST(unixepoch('subsec')*1000 AS INTEGER)) END,
    after_capture=CASE WHEN capture_gen IS NOT NULL THEN coalesce(after_capture,CAST(unixepoch('subsec')*1000 AS INTEGER)) END
    WHERE workspace=NEW.workspace AND applying=0;
  INSERT INTO sync_changes(workspace,entity,generation,first_at,deleted)
    SELECT workspace,NEW.entity,generation,CAST(unixepoch('subsec')*1000 AS INTEGER),NEW.deleted
    FROM cloud_links WHERE workspace=NEW.workspace AND applying=0
    ON CONFLICT(workspace,entity) DO UPDATE SET
      generation=excluded.generation, deleted=excluded.deleted;
END;

CREATE TRIGGER track_thoughts_insert AFTER INSERT ON thoughts
BEGIN
  INSERT INTO local_edit VALUES(NEW.workspace_id,'t:'||NEW.id,0);
END;
CREATE TRIGGER track_thoughts_update AFTER UPDATE OF title,description,status,colour,pin_position,remind_at,reminder ON thoughts
WHEN OLD.title IS NOT NEW.title OR OLD.description IS NOT NEW.description OR OLD.status IS NOT NEW.status OR OLD.colour IS NOT NEW.colour OR OLD.pin_position IS NOT NEW.pin_position OR OLD.remind_at IS NOT NEW.remind_at OR OLD.reminder IS NOT NEW.reminder
BEGIN
  INSERT INTO local_edit VALUES(NEW.workspace_id,'t:'||NEW.id,0);
END;
CREATE TRIGGER track_thoughts_delete AFTER DELETE ON thoughts
BEGIN
  INSERT INTO local_edit VALUES(OLD.workspace_id,'t:'||OLD.id,1);
END;
CREATE TRIGGER track_documents_insert AFTER INSERT ON documents
BEGIN
  INSERT INTO local_edit VALUES((SELECT workspace_id FROM thoughts WHERE id=NEW.thought_id),'d:'||NEW.id,0);
END;
CREATE TRIGGER track_documents_update AFTER UPDATE OF title,markdown ON documents
WHEN OLD.title IS NOT NEW.title OR OLD.markdown IS NOT NEW.markdown
BEGIN
  INSERT INTO local_edit VALUES((SELECT workspace_id FROM thoughts WHERE id=NEW.thought_id),'d:'||NEW.id,0);
END;
CREATE TRIGGER track_documents_delete AFTER DELETE ON documents
BEGIN
  INSERT INTO local_edit VALUES((SELECT workspace_id FROM thoughts WHERE id=OLD.thought_id),'d:'||OLD.id,1);
END;
CREATE TRIGGER track_thought_flags_insert AFTER INSERT ON thought_flags
BEGIN
  INSERT INTO local_edit VALUES(NEW.workspace_id,'t:'||NEW.thought_id,0);
END;
CREATE TRIGGER track_thought_flags_delete AFTER DELETE ON thought_flags
BEGIN
  INSERT INTO local_edit VALUES(OLD.workspace_id,'t:'||OLD.thought_id,0);
END;
CREATE TRIGGER track_relevants_insert AFTER INSERT ON relevants
BEGIN
  INSERT INTO local_edit VALUES(NEW.workspace_id,'r:'||NEW.thought_id||':'||NEW.relevant_thought_id,0);
END;
CREATE TRIGGER track_relevants_update AFTER UPDATE OF reason ON relevants
WHEN OLD.reason IS NOT NEW.reason
BEGIN
  INSERT INTO local_edit VALUES(NEW.workspace_id,'r:'||NEW.thought_id||':'||NEW.relevant_thought_id,0);
END;
CREATE TRIGGER track_relevants_delete AFTER DELETE ON relevants
BEGIN
  INSERT INTO local_edit VALUES(OLD.workspace_id,'r:'||OLD.thought_id||':'||OLD.relevant_thought_id,1);
END;
CREATE TRIGGER track_dependencies_insert AFTER INSERT ON dependencies
BEGIN
  INSERT INTO local_edit VALUES(NEW.workspace_id,'p:'||NEW.thought_id||':'||NEW.depends_on_thought_id,0);
END;
CREATE TRIGGER track_dependencies_delete AFTER DELETE ON dependencies
BEGIN
  INSERT INTO local_edit VALUES(OLD.workspace_id,'p:'||OLD.thought_id||':'||OLD.depends_on_thought_id,1);
END;
