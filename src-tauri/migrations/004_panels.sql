-- Existing raw offsets are preserved separately from rendered scroll state.
ALTER TABLE layout_panels ADD COLUMN preview_top REAL NOT NULL DEFAULT 0;
ALTER TABLE layout_panels ADD COLUMN preview_left REAL NOT NULL DEFAULT 0;

-- A document has one live buffer within any one thought's layout.
CREATE UNIQUE INDEX one_panel_per_document ON layout_panels(thought_id, document_id);

-- Removing an owner also removes references from other thoughts by FK cascade.
-- Stale geometry cannot be reused after the number of panels changes.
CREATE TRIGGER reset_panel_geometry AFTER DELETE ON layout_panels BEGIN
    UPDATE thought_layouts SET layout_json='{}' WHERE thought_id=old.thought_id;
END;
