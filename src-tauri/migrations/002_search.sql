-- External-content indexes avoid storing a second copy of every document.
CREATE VIRTUAL TABLE thoughts_fts USING fts5(title, description, content='thoughts', content_rowid='rowid');
CREATE TRIGGER thought_index AFTER INSERT ON thoughts BEGIN
    INSERT INTO thoughts_fts(rowid,title,description) VALUES (new.rowid,new.title,new.description);
END;
CREATE TRIGGER thought_unindex AFTER DELETE ON thoughts BEGIN
    INSERT INTO thoughts_fts(thoughts_fts,rowid,title,description) VALUES ('delete',old.rowid,old.title,old.description);
END;
CREATE TRIGGER thought_reindex AFTER UPDATE OF title,description ON thoughts BEGIN
    INSERT INTO thoughts_fts(thoughts_fts,rowid,title,description) VALUES ('delete',old.rowid,old.title,old.description);
    INSERT INTO thoughts_fts(rowid,title,description) VALUES (new.rowid,new.title,new.description);
END;
INSERT INTO thoughts_fts(thoughts_fts) VALUES ('rebuild');

CREATE VIRTUAL TABLE documents_fts USING fts5(title, markdown, content='documents', content_rowid='rowid');
CREATE TRIGGER document_index AFTER INSERT ON documents BEGIN
    INSERT INTO documents_fts(rowid,title,markdown) VALUES (new.rowid,new.title,new.markdown);
END;
CREATE TRIGGER document_unindex AFTER DELETE ON documents BEGIN
    INSERT INTO documents_fts(documents_fts,rowid,title,markdown) VALUES ('delete',old.rowid,old.title,old.markdown);
END;
CREATE TRIGGER document_reindex AFTER UPDATE OF title,markdown ON documents BEGIN
    INSERT INTO documents_fts(documents_fts,rowid,title,markdown) VALUES ('delete',old.rowid,old.title,old.markdown);
    INSERT INTO documents_fts(rowid,title,markdown) VALUES (new.rowid,new.title,new.markdown);
END;
INSERT INTO documents_fts(documents_fts) VALUES ('rebuild');
