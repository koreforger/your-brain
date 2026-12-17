use super::{
    repository::open,
    workspace_service::{create, load, switch},
};
use rusqlite::Connection;
use tempfile::tempdir;

fn count(db: &Connection, sql: &str) -> i64 {
    db.query_row(sql, [], |row| row.get(0)).unwrap()
}

#[test]
fn first_launch_and_restart() {
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let initial = load(&mut db).unwrap();
    assert_eq!(initial.workspaces.len(), 1);
    assert_eq!(initial.workspaces[0].name, "your-brain");
    assert_eq!(initial.active_id, initial.workspaces[0].id);
    assert_eq!(count(&db, "PRAGMA foreign_keys"), 1);
    assert_eq!(
        db.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "wal"
    );
    let other = create(&mut db, "  Ideas  ").unwrap();
    assert_eq!(other.workspaces[0].name, "Ideas");
    assert_ne!(initial.active_id, other.active_id);
    assert_eq!(create(&mut db, "ideas").unwrap_err().code, "duplicate");
    assert_eq!(create(&mut db, "  ").unwrap_err().code, "invalid_name");
    assert_eq!(switch(&mut db, "unknown").unwrap_err().code, "missing");
    drop(db);
    let mut db = open(dir.path()).unwrap();
    let reopened = load(&mut db).unwrap();
    assert_eq!(reopened.active_id, other.active_id);
    assert_eq!(reopened.workspaces.len(), 2);
    assert_eq!(
        switch(&mut db, &initial.active_id).unwrap().active_id,
        initial.active_id
    );
}

#[test]
fn protects_newer_schema() {
    let dir = tempdir().unwrap();
    let db = open(dir.path()).unwrap();
    db.pragma_update(None, "user_version", 1000).unwrap();
    drop(db);
    assert_eq!(open(dir.path()).unwrap_err().code, "newer_schema");
}

#[test]
fn graph_constraints_and_cascades() {
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let id = load(&mut db).unwrap().active_id;
    let second = create(&mut db, "Other").unwrap().active_id;
    for thought in ["a", "b", "c", "d"] {
        db.execute(
            "INSERT INTO thoughts (id,workspace_id,title) VALUES (?1,?2,'Same title')",
            [thought, if thought == "d" { &second } else { &id }],
        )
        .unwrap();
    }
    let link = "INSERT INTO dependencies VALUES (?1,?2,?3)";
    db.execute(link, [&id, "a", "b"]).unwrap();
    db.execute(link, [&id, "b", "c"]).unwrap();
    for pair in [["a", "a"], ["c", "a"], ["c", "d"], ["a", "b"]] {
        assert!(db.execute(link, [&id, pair[0], pair[1]]).is_err());
    }
    db.execute(
        "INSERT INTO relevants VALUES (?1,'a','b',NULL),(?1,'b','a','Useful')",
        [&id],
    )
    .unwrap();
    db.execute_batch("INSERT INTO documents(id, thought_id,title,markdown) VALUES ('doc','b','Notes.md','test');
        INSERT INTO thought_layouts (thought_id) VALUES ('a'),('b');
        INSERT INTO layout_panels (thought_id,slot,document_id) VALUES ('a',1,'doc'),('b',0,'doc');").unwrap();
    assert_eq!(load(&mut db).unwrap().documents, 0);
    let result = switch(&mut db, &id).unwrap();
    assert_eq!(
        (result.thoughts, result.documents, result.dependencies),
        (3, 1, 2)
    );
    assert!(crate::thought_service::delete(&mut db, &second, "b").is_err());
    let after = crate::thought_service::delete(&mut db, &id, "b").unwrap();
    assert_eq!(
        (after.thoughts, after.documents, after.dependencies),
        (2, 0, 0)
    );
    for table in ["documents", "layout_panels", "relevants", "dependencies"] {
        assert_eq!(count(&db, &format!("SELECT count(*) FROM {table}")), 0);
    }
    assert_eq!(count(&db, "SELECT count(*) FROM thought_layouts"), 1);
    assert_eq!(count(&db, "SELECT count(*) FROM documents_fts('test')"), 0);
    assert_eq!(count(&db, "SELECT count(*) FROM thoughts_fts('same')"), 3);
}

#[test]
fn search_tracks_edits_and_rollbacks() {
    let dir = tempdir().unwrap();
    let db = open(dir.path()).unwrap();
    db.execute_batch("INSERT INTO thoughts (id, workspace_id, title) SELECT 'a',workspace_id,'Alpine' FROM session;
        INSERT INTO documents (id,thought_id,title,markdown) VALUES ('d','a','Notes.md','Pine');
        UPDATE thoughts SET description = 'Summit';
        UPDATE documents SET markdown = 'River';
        BEGIN;
        UPDATE documents SET markdown = 'Mist';
        ROLLBACK;").unwrap();
    assert_eq!(count(&db, "SELECT count(*) FROM thoughts_fts('summit')"), 1);
    assert_eq!(
        count(&db, "SELECT count(*) FROM documents_fts('pine OR mist')"),
        0
    );
    assert_eq!(count(&db, "SELECT count(*) FROM documents_fts('river')"), 1);
}

use crate::{
    domain::{DocumentSave, EditorNote},
    editor_service as editor,
};

fn edit(note: EditorNote, content: &str) -> DocumentSave {
    DocumentSave {
        thought_id: note.thought_id,
        mode: note.mode,
        preview_top: 0.,
        preview_left: 0.,
        document_id: note.document_id,
        revision: note.revision,
        markdown: Some(content.to_owned()),
        cursor: 12,
        anchor: 5,
        scroll_top: 104.5,
        scroll_from: 19,
        scroll_offset: 7.5,
        scroll_left: 0.,
    }
}

#[test]
fn editor_reopens_per_workspace_and_remembers_explicit_exit() {
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let workspace = load(&mut db).unwrap().active_id;
    assert!(editor::create(&mut db, &workspace, "  ").is_err());
    let a = editor::create(&mut db, &workspace, "  Plan ")
        .unwrap()
        .editor
        .unwrap()
        .panels
        .remove(0);
    assert_eq!(a.title, "Plan");
    assert_eq!(a.document_title, "Notes.md");
    assert_eq!(a.markdown, "");
    let text = "# Plan\n\nA new idea 🧠".repeat(10000);
    let mut data = edit(a, &text);
    data.revision = editor::save(&mut db, &data).unwrap();
    data.markdown = None;
    data.cursor = 25;
    assert_eq!(editor::save(&mut db, &data).unwrap(), 1);
    let b = editor::create(&mut db, &workspace, "Plan")
        .unwrap()
        .editor
        .unwrap()
        .panels
        .remove(0);
    assert_ne!(b.document_id, data.document_id);
    assert_eq!(
        crate::thought_service::list(&mut db, &workspace, "", false)
            .unwrap()
            .items[0]
            .id,
        b.thought_id
    );
    editor::open(&mut db, &workspace, Some(&data.thought_id)).unwrap();
    let other = create(&mut db, "Elsewhere").unwrap();
    assert!(other.editor.is_none());
    assert!(editor::open(&mut db, &other.active_id, Some(&data.thought_id)).is_err());
    assert!(
        crate::thought_service::list(&mut db, &other.active_id, "", false)
            .unwrap()
            .items
            .is_empty()
    );
    switch(&mut db, &workspace).unwrap();
    drop(db);
    let mut db = open(dir.path()).unwrap();
    let note = load(&mut db).unwrap().editor.unwrap().panels.remove(0);
    assert_eq!(note.markdown, text);
    assert_eq!((note.cursor, note.anchor, note.scroll_top), (25, 5, 104.5));
    assert_eq!((note.scroll_from, note.scroll_offset), (19, 7.5));
    editor::open(&mut db, &workspace, None).unwrap();
    drop(db);
    assert!(load(&mut open(dir.path()).unwrap())
        .unwrap()
        .editor
        .is_none());
}

#[test]
fn stale_saves_and_failed_position_updates_never_overwrite_the_note() {
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let workspace = load(&mut db).unwrap().active_id;
    let note = editor::create(&mut db, &workspace, "First")
        .unwrap()
        .editor
        .unwrap()
        .panels
        .remove(0);
    let mut data = edit(note, "Latest words");
    assert_eq!(editor::save(&mut db, &data).unwrap(), 1);
    data.markdown = Some("Old words".into());
    assert_eq!(editor::save(&mut db, &data).unwrap_err().code, "conflict");
    data.revision = 1;
    data.cursor = -1;
    assert!(editor::save(&mut db, &data).is_err());
    let note = load(&mut db).unwrap().editor.unwrap().panels.remove(0);
    assert_eq!(note.markdown, "Latest words");
    assert_eq!(note.revision, 1);
    assert_eq!(
        count(&db, "SELECT count(*) FROM documents_fts('latest')"),
        1
    );
}

use crate::{
    domain::ThoughtUpdate,
    thought_service::{list, update},
};

#[test]
fn manage_flags_completion_and_search_across_restart() {
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let ws = load(&mut db).unwrap().active_id;
    let a = editor::create(&mut db, &ws, "First")
        .unwrap()
        .editor
        .unwrap()
        .panels
        .remove(0);
    let id = a.thought_id.clone();
    editor::save(&mut db, &edit(a, "Markdown with a café and multiple words")).unwrap();
    db.execute("INSERT INTO documents(id,thought_id,title,markdown) VALUES ('d2',?1,'Ideas.md','Northern lights and café')",[&id]).unwrap();
    let b = editor::create(&mut db, &ws, "First")
        .unwrap()
        .editor
        .unwrap()
        .panels
        .remove(0);
    let other = create(&mut db, "Other").unwrap().active_id;
    let change = |done| ThoughtUpdate {
        id: id.clone(),
        title: "Echo".into(),
        description: "A description with auroras".into(),
        status: if done {
            crate::domain::ThoughtStatus::Done
        } else {
            crate::domain::ThoughtStatus::InProgress
        },
        flags: vec!["Review".into(), "review".into(), "Important".into()],
    };
    assert!(update(&mut db, &other, change(true)).is_err());
    assert!(list(&mut db, &other, "cafe", true)
        .unwrap()
        .items
        .is_empty());
    assert_eq!(list(&mut db, &ws, "cafe", false).unwrap().items.len(), 1);
    let result = list(&mut db, &ws, "nort lig", false).unwrap();
    assert_eq!(result.items[0].document, "Ideas.md");
    assert!(result.items[0].excerpt.contains("Northern"));
    assert_eq!(list(&mut db, &ws, "First", false).unwrap().items.len(), 2);
    update(&mut db, &ws, change(true)).unwrap();
    drop(db);
    let mut db = open(dir.path()).unwrap();
    let result = list(&mut db, &ws, "", false).unwrap();
    assert_eq!(result.items.len(), 1);
    assert_eq!(result.items[0].id, b.thought_id);
    assert!(list(&mut db, &ws, "cafe", false).unwrap().items.is_empty());
    let result = list(&mut db, &ws, "ech", true).unwrap();
    assert_eq!(result.items[0].status, crate::domain::ThoughtStatus::Done);
    assert_eq!(result.items[0].flags, ["Important", "Review"]);
    assert_eq!(
        list(&mut db, &ws, "auror", true).unwrap().items[0].description,
        "A description with auroras"
    );
    assert_eq!(result.flags, ["Important", "Review"]);
    assert!(list(&mut db, &other, "", true).unwrap().flags.is_empty());
    update(
        &mut db,
        &ws,
        ThoughtUpdate {
            flags: vec![],
            ..change(false)
        },
    )
    .unwrap();
    assert!(list(&mut db, &ws, "cho", false).unwrap().items[0]
        .flags
        .is_empty());
    for q in ["--", "NEAR( * ", "x: OR \" AND", "😀"] {
        list(&mut db, &ws, q, false).unwrap();
    }
    editor::open(&mut db, &ws, Some(&id)).unwrap();
    drop(db);
    assert_eq!(
        list(&mut open(dir.path()).unwrap(), &ws, "", false)
            .unwrap()
            .items[0]
            .id,
        id
    );
}

#[test]
fn indexed_workspace_fixture() {
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let ws = load(&mut db).unwrap().active_id;
    db.execute_batch("BEGIN;
        WITH RECURSIVE n(i) AS (VALUES (1) UNION ALL SELECT i+1 FROM n WHERE i<1000)
        INSERT INTO thoughts(id,workspace_id,title) SELECT 't'||i,workspace_id,'Idea '||i FROM n,session;
        INSERT INTO documents(id,thought_id,title,markdown)
        SELECT 'a'||id,id,'Notes.md','First note '||id FROM thoughts;
        INSERT INTO documents(id,thought_id,title,markdown)
        SELECT 'b'||id,id,'Ideas.md','Second note '||id FROM thoughts;
          INSERT INTO dependencies(workspace_id,thought_id,depends_on_thought_id)
          SELECT workspace_id,'t1',id FROM thoughts WHERE search_id BETWEEN 2 AND 126;
          UPDATE thoughts SET title='Shared title' WHERE id IN ('t2','t3');
        COMMIT;").unwrap();
    for (q, expected) in [("", 1000), ("note", 1000), ("second t713", 1)] {
        let start = std::time::Instant::now();
        let result = list(&mut db, &ws, q, false).unwrap();
        println!("Search {q:?} took {:?}", start.elapsed());
        assert_eq!(result.items.len(), expected);
    }
    let large = "# Sample\n\nA large Markdown document.\n".repeat(60_000);
    db.execute("UPDATE documents SET markdown=?1 WHERE id='at1'", [&large])
        .unwrap();
    let snapshot = crate::export_service::snapshot(&mut db, &ws, "t1").unwrap();
    let dest = snapshot.destination(dir.path()).unwrap();
    let root = snapshot
        .publish(&dest, crate::export_service::Mode::New)
        .unwrap()
        .path;
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 127);
    let index = std::fs::read_to_string(root.join("_context.md")).unwrap();
    assert_eq!(index.matches("## Dependency").count(), 125);
    assert_eq!(index.matches("- [").count(), 252);
    assert_eq!(
        std::fs::read_to_string(root.join("Idea 1/Notes.md")).unwrap(),
        large
    );
}

#[test]
fn relationships_are_directional_scoped_and_survive_restart() {
    use crate::relationship_service::{change, load as links, Change::*};
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let ws = load(&mut db).unwrap().active_id;
    let mut thought = |title| {
        editor::create(&mut db, &ws, title)
            .unwrap()
            .editor
            .unwrap()
            .thought_id
    };
    let a = thought("Same");
    let b = thought("Same");
    let c = thought("Third");
    update(
        &mut db,
        &ws,
        ThoughtUpdate {
            id: b.clone(),
            title: "Same".into(),
            description: String::new(),
            flags: vec![],
            status: crate::domain::ThoughtStatus::Done,
        },
    )
    .unwrap();
    let other = create(&mut db, "Other").unwrap().active_id;
    let d = editor::create(&mut db, &other, "Private")
        .unwrap()
        .editor
        .unwrap()
        .thought_id;
    for action in [AddDependency, SetRelevant { reason: None }] {
        assert_eq!(
            change(&mut db, &ws, &a, &d, action).unwrap_err().code,
            "missing"
        );
    }
    for action in [AddDependency, SetRelevant { reason: None }] {
        assert_eq!(
            change(&mut db, &ws, &a, &a, action).unwrap_err().code,
            "self_link"
        );
    }
    change(&mut db, &ws, &a, &b, AddDependency).unwrap();
    assert_eq!(
        change(&mut db, &ws, &a, &b, AddDependency)
            .unwrap_err()
            .code,
        "duplicate"
    );
    change(&mut db, &ws, &b, &c, AddDependency).unwrap();
    assert_eq!(
        change(&mut db, &ws, &c, &a, AddDependency)
            .unwrap_err()
            .code,
        "cycle"
    );
    change(&mut db, &ws, &a, &b, SetRelevant { reason: None }).unwrap();
    change(
        &mut db,
        &ws,
        &a,
        &b,
        SetRelevant {
            reason: Some("  Design notes  ".into()),
        },
    )
    .unwrap();
    change(
        &mut db,
        &ws,
        &b,
        &a,
        SetRelevant {
            reason: Some(" ".into()),
        },
    )
    .unwrap();
    drop(db);
    let mut db = open(dir.path()).unwrap();
    let graph = links(&mut db, &ws).unwrap();
    assert_eq!(graph.thoughts.len(), 3);
    assert!(graph.thoughts.iter().any(|t| t.id == b && t.done));
    assert_eq!(graph.dependencies.len(), 2);
    assert_eq!(graph.dependencies[0].source, a);
    assert_eq!(graph.dependencies[0].target, b);
    assert_eq!(graph.relevants.len(), 2);
    assert_eq!(graph.relevants[0].reason.as_deref(), Some("Design notes"));
    assert!(graph.relevants[1].reason.is_none());
    assert!(links(&mut db, &other).unwrap().dependencies.is_empty());
    let after = change(&mut db, &ws, &a, &b, RemoveRelevant).unwrap();
    assert_eq!(after.dependencies.len(), 2);
    assert_eq!(after.relevants[0].source, b);
    assert_eq!(after.relevants[0].target, a);
    let after = change(&mut db, &ws, &a, &b, RemoveDependency).unwrap();
    assert_eq!(after.dependencies.len(), 1);
    assert_eq!(after.relevants.len(), 1);
    change(&mut db, &ws, &c, &a, AddDependency).unwrap();
    crate::thought_service::delete(&mut db, &ws, &b).unwrap();
    let after = links(&mut db, &ws).unwrap();
    assert_eq!(after.dependencies.len(), 1);
    assert!(after.relevants.is_empty());
}

use crate::layout_service::{self as layout, PanelChange::*};

fn open_ids(db: &Connection) -> Vec<String> {
    layout::resume(db)
        .unwrap()
        .unwrap()
        .panels
        .into_iter()
        .map(|p| p.document_id)
        .collect()
}

#[test]
fn panels_keep_ownership_positions_and_layout_across_restart() {
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let ws = load(&mut db).unwrap().active_id;
    let original = editor::create(&mut db, &ws, "Source")
        .unwrap()
        .editor
        .unwrap();
    let src = original.panels[0].document_id.clone();
    let ctx = editor::create(&mut db, &ws, "Current")
        .unwrap()
        .editor
        .unwrap()
        .thought_id;
    let mut ids = open_ids(&db);
    for item in [
        Show { id: src.clone() },
        Create {
            title: "Research".into(),
        },
        Create {
            title: "Tasks.MD".into(),
        },
    ] {
        layout::change(&mut db, &ctx, &ids, ids.len(), item).unwrap();
        ids = open_ids(&db);
    }
    assert_eq!(ids.len(), 4);
    assert_eq!(
        layout::change(
            &mut db,
            &ctx,
            &ids,
            4,
            Create {
                title: "Fifth".into()
            }
        )
        .unwrap_err()
        .code,
        "limit"
    );
    assert_eq!(count(&db, "SELECT count(*) FROM documents"), 4);
    assert_eq!(count(&db, "SELECT count(*) FROM relevants"), 0);
    layout::save_splits(&mut db, &ctx, &ids, 0.61, 0.42).unwrap();
    let reference = layout::resume(&db).unwrap().unwrap().panels.remove(1);
    let mut update = edit(reference, "Reference changes");
    update.mode = "preview".into();
    update.preview_top = 29.;
    update.revision = editor::save(&mut db, &update).unwrap();
    layout::change(
        &mut db,
        &ctx,
        &ids,
        1,
        Rename {
            title: "Source notes".into(),
        },
    )
    .unwrap();
    drop(db);
    let mut db = open(dir.path()).unwrap();
    let restored = load(&mut db).unwrap().editor.unwrap();
    assert_eq!((restored.split_x, restored.split_y), (0.61, 0.42));
    assert_eq!(restored.panels[3].document_title, "Tasks.md");
    let p = &restored.panels[1];
    assert_eq!(
        (p.mode.as_str(), p.preview_top, p.scroll_top),
        ("preview", 29., 104.5)
    );
    assert_eq!(p.owner_id, original.thought_id);
    assert_eq!(restored.panels[0].mode, "raw");
    let own = editor::open(&mut db, &ws, Some(&original.thought_id))
        .unwrap()
        .editor
        .unwrap();
    assert_eq!(own.panels[0].markdown, "Reference changes");
    assert_eq!(own.panels[0].document_title, "Source notes.md");
    assert_eq!(own.panels[0].mode, "raw");
    assert_eq!(own.panels[0].cursor, 0);
    editor::open(&mut db, &ws, Some(&ctx)).unwrap();
    layout::change(&mut db, &ctx, &ids, 1, Close).unwrap();
    assert_eq!(layout::choices(&db, &ctx).unwrap().len(), 4);
    assert!(editor::save(&mut db, &update).is_err());
    assert!(layout::save_splits(&mut db, &ctx, &ids, 0.6, 0.5).is_err());
    let remaining = open_ids(&db);
    assert_eq!(remaining, [ids[0].clone(), ids[2].clone(), ids[3].clone()]);
    layout::change(&mut db, &ctx, &remaining, 3, Show { id: src }).unwrap();
    let ids = open_ids(&db);
    layout::save_splits(&mut db, &ctx, &ids, 0.35, 0.65).unwrap();
    crate::thought_service::delete(&mut db, &ws, &original.thought_id).unwrap();
    let after = layout::resume(&db).unwrap().unwrap();
    assert_eq!(
        (after.panels.len(), after.split_x, after.split_y),
        (3, 0.5, 0.5)
    );
}

#[test]
fn panel_changes_reject_invalid_targets_and_stale_writes() {
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let ws = load(&mut db).unwrap().active_id;
    let other = create(&mut db, "Other").unwrap().active_id;
    let private = editor::create(&mut db, &other, "Private")
        .unwrap()
        .editor
        .unwrap()
        .panels
        .remove(0);
    let foreign = editor::create(&mut db, &ws, "Second")
        .unwrap()
        .editor
        .unwrap()
        .panels
        .remove(0);
    let primary = editor::create(&mut db, &ws, "Main")
        .unwrap()
        .editor
        .unwrap()
        .panels
        .remove(0);
    let ctx = primary.thought_id.clone();
    let ids = open_ids(&db);
    assert_eq!(layout::choices(&db, &ctx).unwrap().len(), 2);
    for (slot, action) in [
        (0, Close),
        (
            1,
            Show {
                id: private.document_id,
            },
        ),
        (
            0,
            Show {
                id: foreign.document_id,
            },
        ),
        (1, Show { id: ids[0].clone() }),
        (
            1,
            Create {
                title: " .md".into(),
            },
        ),
    ] {
        assert!(layout::change(&mut db, &ctx, &ids, slot, action).is_err());
    }
    layout::change(
        &mut db,
        &ctx,
        &ids,
        0,
        Create {
            title: "New".into(),
        },
    )
    .unwrap();
    assert!(editor::save(&mut db, &edit(primary, "Late write")).is_err());
    let newer = open_ids(&db);
    let old = layout::change(&mut db, &ctx, &newer, 0, Show { id: ids[0].clone() })
        .unwrap()
        .editor
        .unwrap();
    assert_eq!(old.panels[0].markdown, "");
    assert_eq!(layout::choices(&db, &ctx).unwrap().len(), 3);
}

#[test]
fn delete_document_promotes_own_sibling_and_cleans_references() {
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let ws = load(&mut db).unwrap().active_id;
    let a = editor::create(&mut db, &ws, "Production")
        .unwrap()
        .editor
        .unwrap()
        .thought_id;
    let initial = open_ids(&db);
    let first = initial[0].clone();
    for i in 1..=4 {
        let ids = open_ids(&db);
        layout::change(
            &mut db,
            &a,
            &ids,
            i.min(3),
            Create {
                title: format!("Plan {i}"),
            },
        )
        .unwrap();
    }
    let ids = open_ids(&db);
    let choices = layout::choices(&db, &a).unwrap();
    assert_eq!(choices.len(), 5);
    let other = choices
        .iter()
        .find(|c| !ids.contains(&c.id))
        .unwrap()
        .id
        .clone();
    layout::change(&mut db, &a, &ids, 2, Show { id: other }).unwrap();
    let ids = open_ids(&db);
    assert_eq!(ids.len(), 4);
    let b = editor::create(&mut db, &ws, "Related")
        .unwrap()
        .editor
        .unwrap()
        .thought_id;
    let own = open_ids(&db);
    layout::change(&mut db, &b, &own, 1, Show { id: first.clone() }).unwrap();
    let both = open_ids(&db);
    assert!(layout::change(&mut db, &b, &both, 1, Delete { id: first.clone() }).is_err());
    editor::open(&mut db, &ws, Some(&a)).unwrap();
    layout::change(&mut db, &a, &ids, 0, Delete { id: first }).unwrap();
    assert_eq!(open_ids(&db), ids[1..]);
    let ids = open_ids(&db);
    layout::change(&mut db, &a, &ids, 0, Close).unwrap();
    assert_eq!(open_ids(&db), ids[1..]);
    assert_eq!(layout::choices(&db, &a).unwrap().len(), 5);
    editor::open(&mut db, &ws, Some(&b)).unwrap();
    assert_eq!(open_ids(&db), own);
    layout::change(&mut db, &b, &own, 0, Delete { id: own[0].clone() }).unwrap();
    let blank = layout::resume(&db).unwrap().unwrap().panels.remove(0);
    assert_ne!(blank.document_id, own[0]);
    assert_eq!(blank.document_title, "Notes.md");
    assert_eq!(blank.markdown, "");
    crate::thought_service::delete(&mut db, &ws, &a).unwrap();
    assert_eq!(layout::choices(&db, &b).unwrap().len(), 1);
}

#[test]
fn pin_order_colours_and_reminders_survive_restart() {
    use crate::preferences::{due, read, update, Edit::*};
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let ws = load(&mut db).unwrap().active_id;
    let mut add = |s| {
        editor::create(&mut db, &ws, s)
            .unwrap()
            .editor
            .unwrap()
            .thought_id
    };
    let a = add("A");
    let b = add("B");
    let c = add("C");
    for id in [&b, &c, &a] {
        update(&mut db, &ws, id, Pin { pinned: true }).unwrap();
    }
    update(
        &mut db,
        &ws,
        &a,
        Move {
            target: b.clone(),
            after: false,
        },
    )
    .unwrap();
    update(
        &mut db,
        &ws,
        &c,
        Move {
            target: a.clone(),
            after: true,
        },
    )
    .unwrap();
    update(
        &mut db,
        &ws,
        &a,
        Colour {
            colour: Some("Crimson".into()),
        },
    )
    .unwrap();
    assert!(update(&mut db, "other", &b, Pin { pinned: false }).is_err());
    update(
        &mut db,
        &ws,
        &b,
        Reminder {
            at: Some(2200),
            note: "Check".into(),
            expected_at: None,
            expected_note: String::new(),
        },
    )
    .unwrap();
    drop(db);
    let mut db = open(dir.path()).unwrap();
    let items = list(&mut db, &ws, "", false).unwrap().items;
    assert_eq!(
        items.iter().map(|t| &t.id).collect::<Vec<_>>(),
        [&a, &c, &b]
    );
    assert!(due(&db, 2199).unwrap().is_empty());
    assert_eq!(due(&db, 2200).unwrap()[0].3, "Check");
    assert_eq!(
        read(&db)
            .unwrap()
            .iter()
            .find(|p| p.id == a)
            .unwrap()
            .colour
            .as_deref(),
        Some("Crimson")
    );
    update(
        &mut db,
        &ws,
        &b,
        Reminder {
            at: None,
            note: "".into(),
            expected_at: Some(2200),
            expected_note: "Check".into(),
        },
    )
    .unwrap();
    assert!(due(&db, 4400).unwrap().is_empty());
    crate::thought_service::delete(&mut db, &ws, &a).unwrap();
    assert!(read(&db).unwrap().iter().all(|p| p.id != a));
}

#[test]
fn reminder_reschedule_rejects_stale_dismissal_across_restart() {
    use crate::preferences::{due, update, Edit::Reminder};
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let ws = load(&mut db).unwrap().active_id;
    let t = editor::create(&mut db, &ws, "Maintenance")
        .unwrap()
        .editor
        .unwrap()
        .thought_id;
    let time = 1_900_000_000_000_i64;
    let later = time + 7 * 86_400_000;
    let change = |at, expected_at, note: &str, expected_note: &str| Reminder {
        at,
        expected_at,
        note: note.into(),
        expected_note: expected_note.into(),
    };
    update(&mut db, &ws, &t, change(Some(time), None, "First", "")).unwrap();
    update(
        &mut db,
        &ws,
        &t,
        change(Some(later), Some(time), "Later", "First"),
    )
    .unwrap();
    drop(db);
    let mut db = open(dir.path()).unwrap();
    for stale in [
        change(None, Some(time), "", "First"),
        change(None, Some(later), "", "First"),
    ] {
        assert_eq!(
            update(&mut db, &ws, &t, stale).unwrap_err().code,
            "reminder_changed"
        );
    }
    assert!(due(&db, later - 1).unwrap().is_empty());
    assert_eq!(due(&db, later).unwrap()[0].3, "Later");
    update(
        &mut db,
        &ws,
        &t,
        change(Some(later + 600_000), Some(later), "Later", "Later"),
    )
    .unwrap();
    assert!(due(&db, later).unwrap().is_empty());
    update(
        &mut db,
        &ws,
        &t,
        change(None, Some(later + 600_000), "", "Later"),
    )
    .unwrap();
    assert!(due(&db, i64::MAX).unwrap().is_empty());
}

#[test]
fn inline_status_is_scoped_and_preserves_other_edits() {
    use crate::domain::ThoughtStatus::*;
    use crate::thought_service::{list, set_status};
    let dir = tempdir().unwrap();
    let mut db = open(dir.path()).unwrap();
    let w = load(&mut db).unwrap().active_id;
    let t = editor::create(&mut db, &w, "Scheduled review")
        .unwrap()
        .editor
        .unwrap()
        .thought_id;
    assert_eq!(list(&mut db, &w, "", false).unwrap().items[0].status, Idea);
    db.execute(
        "UPDATE thoughts SET title='New name',remind_at=512345 WHERE id=?1",
        [&t],
    )
    .unwrap();
    assert!(set_status(&db, "wrong", &t, Idea, Done).is_err());
    set_status(&db, &w, &t, Idea, OnHold).unwrap();
    assert!(set_status(&db, &w, &t, Idea, Done).is_err());
    assert_eq!(
        list(&mut db, &w, "New name", false).unwrap().items[0].status,
        OnHold
    );
    set_status(&db, &w, &t, OnHold, Done).unwrap();
    assert!(list(&mut db, &w, "", false).unwrap().items.is_empty());
    drop(db);
    let mut db = open(dir.path()).unwrap();
    assert_eq!(list(&mut db, &w, "", true).unwrap().items[0].status, Done);
    set_status(&db, &w, &t, Done, InProgress).unwrap();
    assert_eq!(
        list(&mut db, &w, "", false).unwrap().items[0].status,
        InProgress
    );
    assert_eq!(
        count(&db, "SELECT count(*) FROM thoughts WHERE remind_at=512345"),
        1
    );
}
