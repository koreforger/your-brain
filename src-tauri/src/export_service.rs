use crate::domain::{AppError, Result};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    id: String,
    title: String,
    status: crate::domain::ThoughtStatus,
    dependency: bool,
    relevant: bool,
    documents: usize,
}

#[derive(Serialize)]
pub struct Preview {
    pub token: String,
    folder: String,
    items: Vec<Entry>,
}

struct Document {
    id: String,
    title: String,
    file: String,
    body: String,
}
struct Link {
    id: String,
    title: String,
    relevant: bool,
    reason: Option<String>,
}
struct Thought {
    entry: Entry,
    folder: String,
    description: String,
    flags: Vec<String>,
    docs: Vec<Document>,
    links: Vec<Link>,
}
pub struct Snapshot {
    pub token: String,
    folder: String,
    items: Vec<Thought>,
}

// Only one path component is ever derived from a title. Keep space for IDs,
// extensions and the parent directories on Windows.
pub(crate) fn component(title: &str) -> String {
    let mut name: String = title
        .trim()
        .chars()
        .take(52)
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    name.truncate(name.trim_end_matches([' ', '.']).len());
    if name.is_empty() {
        return "Untitled".into();
    }
    let first = name
        .split('.')
        .next()
        .unwrap()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        first.as_str(),
        "CON" | "AUX" | "PRN" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|p| {
        first
            .strip_prefix(p)
            .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
    }) {
        name.insert(0, '_');
    }
    name
}

fn distinct(used: &mut HashSet<String>, title: &str, id: &str, ext: &str) -> String {
    let stem = component(title);
    let mut name = format!("{stem}{ext}");
    let mut number = 0;
    while !used.insert(name.to_uppercase()) {
        number += 1;
        let suffix = if number == 1 {
            String::new()
        } else {
            format!("-{number}")
        };
        name = format!("{stem} - {}{suffix}{ext}", short(id));
    }
    name
}

pub fn snapshot(db: &mut Connection, workspace: &str, id: &str) -> Result<Snapshot> {
    let tx = db.transaction()?;
    let title: String = tx
        .query_row(
            "SELECT title FROM thoughts WHERE workspace_id=?1 AND id=?2",
            [workspace, id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| {
            AppError::new("missing", "This thought is unavailable in this workspace.")
        })?;
    let mut folders = HashSet::from(["_CONTEXT.MD".to_owned()]);
    let mut items = Vec::new();
    {
        let mut thoughts = tx.prepare(
            "SELECT t.id,t.title,t.status,t.description,
                    d.thought_id IS NOT NULL,r.thought_id IS NOT NULL
             FROM thoughts t
             LEFT JOIN dependencies d ON d.thought_id=?2 AND d.depends_on_thought_id=t.id
             LEFT JOIN relevants r ON r.thought_id=?2 AND r.relevant_thought_id=t.id
             WHERE t.workspace_id=?1 AND (t.id=?2 OR d.thought_id IS NOT NULL OR r.thought_id IS NOT NULL)
             ORDER BY t.id=?2 DESC,d.thought_id IS NOT NULL DESC,t.title COLLATE NOCASE,t.id")?;
        let mut flags = tx.prepare(
            "SELECT f.name FROM thought_flags a JOIN flags f ON a.flag_id=f.id
             WHERE a.thought_id=?1 ORDER BY f.name COLLATE NOCASE",
        )?;
        let mut documents = tx.prepare(
            "SELECT id,title,markdown FROM documents WHERE thought_id=?1 ORDER BY created_at,search_id")?;
        let mut links = tx.prepare(
            "SELECT t.id,t.title,0,NULL FROM dependencies d JOIN thoughts t ON t.id=d.depends_on_thought_id
             WHERE d.thought_id=?1 UNION ALL
             SELECT t.id,t.title,1,r.reason FROM relevants r JOIN thoughts t ON t.id=r.relevant_thought_id
             WHERE r.thought_id=?1 ORDER BY 3,2,1")?;
        let mut rows = thoughts.query([workspace, id])?;
        while let Some(row) = rows.next()? {
            let owner: String = row.get(0)?;
            let name: String = row.get(1)?;
            let mut files = HashSet::from(["_THOUGHT.MD".to_owned()]);
            let docs = documents
                .query_map([&owner], |r| {
                    let id: String = r.get(0)?;
                    let title: String = r.get(1)?;
                    let stem = if title.to_ascii_lowercase().ends_with(".md") {
                        &title[..title.len() - 3]
                    } else {
                        &title
                    };
                    let file = distinct(&mut files, stem, &id, ".md");
                    Ok(Document {
                        id,
                        title,
                        file,
                        body: r.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let flags = flags
                .query_map([&owner], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let links = links
                .query_map([&owner], |r| {
                    Ok(Link {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        relevant: r.get(2)?,
                        reason: r.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            items.push(Thought {
                folder: distinct(&mut folders, &name, &owner, ""),
                entry: Entry {
                    id: owner,
                    title: name,
                    status: row.get(2)?,
                    dependency: row.get(4)?,
                    relevant: row.get(5)?,
                    documents: docs.len(),
                },
                description: row.get(3)?,
                flags,
                docs,
                links,
            });
        }
    }
    tx.commit()?;
    Ok(Snapshot {
        token: Uuid::new_v4().to_string(),
        folder: component(&title),
        items,
    })
}

fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}
fn text(input: &str) -> String {
    let mut s = String::new();
    for c in input.chars() {
        match c {
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '&' => s.push_str("&amp;"),
            c if c.is_control() => s.push(' '),
            c => {
                if "\\[]`*_~|".contains(c) {
                    s.push('\\')
                }
                s.push(c)
            }
        }
    }
    s
}
fn url(segment: &str) -> String {
    const ENCODE: &percent_encoding::AsciiSet =
        &NON_ALPHANUMERIC.remove(b'.').remove(b'-').remove(b'_');
    utf8_percent_encode(segment, ENCODE).to_string()
}
fn status(entry: &Entry) -> &'static str {
    entry.status.label()
}
fn role(entry: &Entry) -> &'static str {
    match (entry.dependency, entry.relevant) {
        (true, true) => "Dependency and relevant thought",
        (true, false) => "Dependency",
        (false, true) => "Relevant thought",
        _ => "Primary thought",
    }
}
fn marker(id: &str) -> String {
    format!("<!-- Your Brain export {id} -->\n")
}

impl Snapshot {
    pub fn preview(&self) -> Preview {
        Preview {
            token: self.token.clone(),
            folder: self.folder.clone(),
            items: self.items.iter().map(|t| t.entry.clone()).collect(),
        }
    }

    fn render(&self, root: &Path) -> io::Result<()> {
        let primary = &self.items[0];
        let mut context = marker(&primary.entry.id);
        context.push_str(&format!(
            "# {}\n\nStart with the [primary thought]({}/_thought.md) and its documents. Dependencies are implementation prerequisites. Relevant thoughts provide background. Only direct links from the primary thought are included. Each thought lists its outgoing links, including any outside this export.\n\n",
            text(&primary.entry.title),url(&primary.folder)));
        let paths: HashMap<_, _> = self
            .items
            .iter()
            .map(|t| (&t.entry.id, url(&t.folder)))
            .collect();
        for thought in &self.items {
            let e = &thought.entry;
            let folder = &paths[&e.id];
            let path = root.join(&thought.folder);
            fs::create_dir(&path)?;
            let title = text(&e.title);
            context.push_str(&format!(
                "## {} · [{title}]({folder}/_thought.md)\n\n{} · `{}`\n\n",
                role(e),
                status(e),
                e.id
            ));
            if let Some(reason) = primary
                .links
                .iter()
                .find(|l| l.id == e.id && l.relevant)
                .and_then(|l| l.reason.as_ref())
            {
                context.push_str(&format!("**Why it matters**  {}\n\n", text(reason)));
            }
            let flags = if thought.flags.is_empty() {
                "None".into()
            } else {
                thought
                    .flags
                    .iter()
                    .map(|f| text(f))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let mut info=format!("# {title}\n\n[Export overview](../_context.md)\n\n- **ID** `{}`\n- **Status** {}\n- **Flags** {flags}\n\n",e.id,status(e));
            if !thought.description.is_empty() {
                info.push_str(&format!("{}\n\n", text(&thought.description)));
            }
            info.push_str("## Documents\n\n");
            for d in &thought.docs {
                let label = text(&d.title);
                let file = url(&d.file);
                context.push_str(&format!(
                    "- [{label}]({folder}/{file}) · `{}`\n",
                    short(&d.id)
                ));
                info.push_str(&format!("- [{label}]({file}) · `{}`\n", d.id));
                fs::File::create_new(path.join(&d.file))
                    .and_then(|mut f| std::io::Write::write_all(&mut f, d.body.as_bytes()))?;
            }
            context.push('\n');
            for (relevant, label) in [(false, "Dependencies"), (true, "Relevant thoughts")] {
                info.push_str(&format!("\n## {label}\n\n"));
                let mut empty = true;
                for l in thought.links.iter().filter(|l| l.relevant == relevant) {
                    empty = false;
                    let name = text(&l.title);
                    let item = match paths.get(&l.id) {
                        Some(p) => format!("[{name}](../{p}/_thought.md)"),
                        None => format!("{name} (outside this export)"),
                    };
                    info.push_str(&format!("- {item} · `{}`", l.id));
                    if let Some(reason) = &l.reason {
                        info.push_str(&format!(" — {}", text(reason)));
                    }
                    info.push('\n');
                }
                if empty {
                    info.push_str("None\n");
                }
            }
            fs::write(path.join("_thought.md"), info)?;
        }
        fs::write(root.join("_context.md"), context)
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    path: PathBuf,
    pub exists: bool,
    copy: Option<PathBuf>,
    backup: Option<PathBuf>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    New,
    Copy,
    Replace,
}

#[derive(Serialize)]
pub struct Receipt {
    pub path: PathBuf,
    backup: Option<PathBuf>,
}

fn disk(e: io::Error) -> AppError {
    AppError::new("export", format!("Could not write the export. {e}"))
}
fn occupied(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(disk(e)),
    }
}
// Windows can briefly hold a file open inside a freshly written export.
// Only retry publishing our staged tree, never replacing an existing folder.
fn publish_stage(stage: &Path, path: &Path) -> io::Result<()> {
    #[cfg(windows)]
    for delay in [25, 50, 100, 200, 400] {
        match fs::rename(stage, path) {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                std::thread::sleep(std::time::Duration::from_millis(delay));
                if !matches!(path.symlink_metadata(), Err(ref why) if why.kind() == io::ErrorKind::NotFound) {
                    return Err(e);
                }
            }
            result => return result,
        }
    }
    fs::rename(stage, path)
}
fn available(parent: &Path, stem: &str) -> Result<PathBuf> {
    for i in 2..10002 {
        let p = parent.join(format!("{stem} ({i})"));
        if !occupied(&p)? {
            return Ok(p);
        }
    }
    Err(AppError::new(
        "folder",
        "Choose a different folder for this export.",
    ))
}
fn regular(path: &Path, dir: bool) -> bool {
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    if dir {
        meta.is_dir()
    } else {
        meta.is_file()
    }
}

impl Snapshot {
    fn previous(&self, path: &Path) -> bool {
        use std::io::Read;
        let index = path.join("_context.md");
        if !regular(path, true) || !regular(&index, false) {
            return false;
        }
        let expected = marker(&self.items[0].entry.id);
        let mut data = vec![0; expected.len()];
        fs::File::open(index)
            .and_then(|mut f| f.read_exact(&mut data))
            .is_ok()
            && data == expected.as_bytes()
    }

    pub fn destination(&self, parent: &Path) -> Result<Destination> {
        let path = parent.join(&self.folder);
        let exists = occupied(&path)?;
        let copy = if exists {
            Some(available(parent, &self.folder)?)
        } else {
            None
        };
        let backup = if exists && self.previous(&path) {
            Some(available(parent, &format!("{} - backup", self.folder))?)
        } else {
            None
        };
        Ok(Destination {
            path,
            exists,
            copy,
            backup,
        })
    }

    pub fn publish(&self, target: &Destination, mode: Mode) -> Result<Receipt> {
        let changed =
            || AppError::new("changed", "The destination changed. Choose a folder again.");
        let path = match mode {
            Mode::New if !target.exists => target.path.clone(),
            Mode::Copy => target.copy.clone().ok_or_else(changed)?,
            Mode::Replace if target.backup.is_some() => target.path.clone(),
            _ => return Err(changed()),
        };
        let stage = tempfile::Builder::new()
            .prefix(".your-brain-")
            .tempdir_in(path.parent().ok_or_else(changed)?)
            .map_err(disk)?;
        self.render(stage.path()).map_err(disk)?;
        // Keep the previous tree intact, including anything the user added to it.
        let backup = if let Mode::Replace = mode {
            let previous = target.backup.as_ref().ok_or_else(changed)?;
            if occupied(previous)? || !self.previous(&path) {
                return Err(changed());
            }
            fs::rename(&path, previous).map_err(disk)?;
            Some(previous.clone())
        } else {
            if occupied(&path)? {
                return Err(changed());
            }
            None
        };
        if let Err(e) = publish_stage(stage.path(), &path) {
            if let Some(old) = &backup {
                if occupied(&path).unwrap_or(true) || fs::rename(old, &path).is_err() {
                    return Err(AppError::new(
                        "restore",
                        format!(
                            "Export failed. Your previous folder is safe at {}. {e}",
                            old.display()
                        ),
                    ));
                }
            }
            return Err(disk(e));
        }
        let _ = stage.keep();
        Ok(Receipt { path, backup })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{editor_service, repository, workspace_service};
    use std::fs::read_to_string;

    #[test]
    fn direct_snapshot_preserves_bodies_and_resolves_all_generated_links() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = repository::open(dir.path()).unwrap();
        let ws = workspace_service::load(&mut db).unwrap().active_id;
        let mut create = |name| {
            editor_service::create(&mut db, &ws, name)
                .unwrap()
                .editor
                .unwrap()
                .thought_id
        };
        let a = create("Plan #1 [β]");
        let b = create("Source");
        let c = create("Source");
        let d = create("Deep");
        let inbound = create("Inbound");
        db.execute(
            "INSERT INTO dependencies VALUES (?1,?2,?3),(?1,?3,?4),(?1,?5,?2)",
            [&ws, &a, &b, &d, &inbound],
        )
        .unwrap();
        db.execute("INSERT INTO relevants VALUES (?1,?2,?3,'Useful detail'),(?1,?2,?4,'Other reason'),(?1,?3,?2,NULL)",[&ws,&a,&b,&c]).unwrap();
        db.execute("UPDATE thoughts SET status='DONE' WHERE id=?1", [&c])
            .unwrap();
        db.execute(
            "INSERT INTO flags(id,workspace_id,name) VALUES ('flag',?1,'Focus')",
            [&ws],
        )
        .unwrap();
        db.execute("INSERT INTO thought_flags VALUES (?1,?2,'flag')", [&ws, &a])
            .unwrap();
        let original = "  \r\n# β\n**Exact** [link](file)\n";
        db.execute(
            "UPDATE documents SET markdown=?1 WHERE thought_id=?2",
            [original, &a],
        )
        .unwrap();
        for title in [
            "notes.MD",
            "_thought.md",
            "../CON.md",
            "NUL.md",
            "a (1) & b.md",
        ] {
            db.execute(
                "INSERT INTO documents(id,thought_id,title) VALUES (?1,?2,?3)",
                [&Uuid::new_v4().to_string(), &a, title],
            )
            .unwrap();
        }
        assert!(snapshot(&mut db, "wrong", &a).is_err());
        let before = db.total_changes();
        let export = snapshot(&mut db, &ws, &a).unwrap();
        assert_eq!(before, db.total_changes());
        assert_eq!(export.items.len(), 3);
        assert_eq!(export.items[0].docs.len(), 6);
        assert!(export.items[1].entry.dependency && export.items[1].entry.relevant);
        assert_eq!(
            export.items[2].entry.status,
            crate::domain::ThoughtStatus::Done
        );
        db.execute("UPDATE documents SET markdown='later'", [])
            .unwrap();
        let dest = export.destination(dir.path()).unwrap();
        let root = export.publish(&dest, Mode::New).unwrap().path;
        assert_eq!(fs::read_dir(&root).unwrap().count(), 4);
        let index = root.join("_context.md");
        let context = read_to_string(&index).unwrap();
        for value in ["Useful detail", "Other reason", "Done", "%23", "%CE%B2", &c] {
            assert!(context.contains(value), "{value}");
        }
        for excluded in ["Deep", "Inbound", "later"] {
            assert!(!context.contains(excluded));
        }
        let mut generated = vec![index];
        for item in &export.items {
            let folder = root.join(&item.folder);
            generated.push(folder.join("_thought.md"));
            assert_eq!(fs::read_dir(&folder).unwrap().count(), item.docs.len() + 1);
            for doc in &item.docs {
                assert_eq!(read_to_string(folder.join(&doc.file)).unwrap(), doc.body);
            }
        }
        assert_eq!(
            read_to_string(root.join(&export.items[0].folder).join("Notes.md")).unwrap(),
            original
        );
        assert!(read_to_string(&generated[1]).unwrap().contains("Focus"));
        assert!(read_to_string(&generated[2])
            .unwrap()
            .contains("Deep (outside this export)"));
        for source in generated {
            let content = read_to_string(&source).unwrap();
            for piece in content.split("](").skip(1) {
                let href = piece.split(')').next().unwrap();
                let relative = percent_encoding::percent_decode_str(href)
                    .decode_utf8()
                    .unwrap();
                let target = source.parent().unwrap().join(relative.as_ref());
                assert!(target.is_file(), "{target:?}");
                assert!(target
                    .canonicalize()
                    .unwrap()
                    .starts_with(root.canonicalize().unwrap()));
            }
        }
    }

    #[test]
    fn conflicts_require_a_choice_and_preserve_existing_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = repository::open(dir.path()).unwrap();
        let ws = workspace_service::load(&mut db).unwrap().active_id;
        let id = editor_service::create(&mut db, &ws, "CON")
            .unwrap()
            .editor
            .unwrap()
            .thought_id;
        let export = snapshot(&mut db, &ws, &id).unwrap();
        let first = export.destination(dir.path()).unwrap();
        assert!(first.path.ends_with("_CON"));
        fs::create_dir(&first.path).unwrap();
        let file = first.path.join("my-file.txt");
        fs::write(&file, "keep").unwrap();
        assert!(export.publish(&first, Mode::New).is_err());
        let clash = export.destination(dir.path()).unwrap();
        assert!(export.publish(&clash, Mode::Replace).is_err());
        let copy = export.publish(&clash, Mode::Copy).unwrap();
        assert_ne!(copy.path, first.path);
        assert_eq!(read_to_string(&file).unwrap(), "keep");
        let other = tempfile::tempdir().unwrap();
        let target = export.destination(other.path()).unwrap();
        export.publish(&target, Mode::New).unwrap();
        fs::write(target.path.join("extra.txt"), "preserve").unwrap();
        let again = export.destination(other.path()).unwrap();
        assert!(export.publish(&again, Mode::New).is_err());
        let receipt = export.publish(&again, Mode::Replace).unwrap();
        assert_eq!(
            read_to_string(receipt.backup.unwrap().join("extra.txt")).unwrap(),
            "preserve"
        );
        assert!(!receipt.path.join("extra.txt").exists());
        assert!(receipt.path.join("_context.md").is_file());
    }
}
