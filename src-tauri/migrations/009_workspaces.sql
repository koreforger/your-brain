-- Keep deleted workspaces intact until the server confirms permanent removal.
ALTER TABLE workspaces ADD COLUMN archived INTEGER;
ALTER TABLE workspaces ADD COLUMN original TEXT;
ALTER TABLE workspaces ADD COLUMN pending TEXT CHECK(pending IN ('rename','delete','restore'));
ALTER TABLE workspaces ADD COLUMN deleted_rev INTEGER;
ALTER TABLE workspaces ADD COLUMN observed TEXT;
ALTER TABLE workspaces ADD COLUMN remote TEXT;
ALTER TABLE workspaces ADD COLUMN catalog_rev INTEGER NOT NULL DEFAULT 0;
UPDATE workspaces SET observed=name WHERE id IN (SELECT workspace FROM cloud_links);
