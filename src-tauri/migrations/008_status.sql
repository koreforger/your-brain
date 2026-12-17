-- Keep rowids, foreign keys and the FTS index intact. The upgrade is not a local edit.
DROP TRIGGER track_thoughts_update;
ALTER TABLE thoughts RENAME COLUMN status TO previous_status;
ALTER TABLE thoughts ADD COLUMN status TEXT NOT NULL DEFAULT 'IDEA'
    CHECK (status IN ('IDEA','IN_PROGRESS','ON_HOLD','DONE'));
UPDATE thoughts SET status=previous_status;
ALTER TABLE thoughts DROP COLUMN previous_status;

CREATE TRIGGER track_thoughts_update AFTER UPDATE OF title,description,status,colour,pin_position,remind_at,reminder ON thoughts
WHEN OLD.title IS NOT NEW.title OR OLD.description IS NOT NEW.description OR OLD.status IS NOT NEW.status OR OLD.colour IS NOT NEW.colour OR OLD.pin_position IS NOT NEW.pin_position OR OLD.remind_at IS NOT NEW.remind_at OR OLD.reminder IS NOT NEW.reminder
BEGIN
  INSERT INTO local_edit VALUES(NEW.workspace_id,'t:'||NEW.id,0);
END;
