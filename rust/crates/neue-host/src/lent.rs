//! The data folder lent to Android's Files app, read only (`DataFolderProvider.kt` over `core/files/DataTree.kt`): what of it may
//! be seen, listed and opened. `DataFolderProvider.java` asks here for everything and decides nothing, so that what is held by
//! the tests of this file is what a phone does.
//!
//! - **Never lent**: what Kotlin's `DataTree` hides (the keys, a command-line app's working folder, the study browser's logins),
//!   and what the operator is refused as holding keys, wherever it stands ([`keys_in`]), which Kotlin's does not ask.
//! - **A link is never lent**, nor anything behind one, wherever it leads; nor a file with a second name.
//! - Nothing is made, written, renamed or deleted, and a folder this app has not made yet is not there.

use std::fs::{self, File, Metadata};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use neue_core::files::data_tree;
use neue_core::operator::operator_files;
use neue_profile::{DataRoot, FOLDER_LINUX, MARKER};
use neue_store::check::DATABASE;

/// A file or a folder, as the Files app lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Its document id: its path behind [`data_tree::ROOT`].
    pub id: String,
    /// Whether it is a folder.
    pub folder: bool,
    /// How long it is, in bytes; nought for a folder.
    pub size: u64,
    /// When it was last changed, in milliseconds since 1970.
    pub changed: u128,
}

impl std::fmt::Display for Row {
    /// `folder|file <size> <changed> <id>`: what crosses to Java. The id is last, for it may have spaces in it, and never has a
    /// line's end ([`may`]).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = if self.folder { "folder" } else { "file" };
        write!(f, "{kind} {} {} {}", self.size, self.changed, self.id)
    }
}

/// Whether what stands at `rel` holds keys, by its name or its place, in any case.
fn keys_in(rel: &str) -> bool {
    let rel = rel.to_lowercase();
    // A file under a folder named as a file of keys is hidden with it.
    let ends = rel.match_indices('/').map(|(at, _)| at).chain([rel.len()]);
    // The phones' pins are refused by what is inside their folder: the folder goes with it.
    ends.map(|end| &rel[..end]).any(|part| operator_files::keys(part) || operator_files::keys(&format!("{part}/")))
}

/// Whether the file at `rel`, a path under the data folder, may be seen.
pub fn may(rel: &str) -> bool {
    // One half written stands beside its own place (`DataRoot::write`), and is no file of anybody's yet.
    let whole = !rel.contains(".writing-");
    data_tree::visible(rel) && whole && !rel.chars().any(char::is_control) && (rel.is_empty() || !keys_in(rel))
}

/// Where the document `id` is, and what it is; none when it is not there or may not be seen.
fn found(root: &DataRoot, id: &str) -> Option<(PathBuf, Metadata)> {
    let rel = data_tree::rel_of(id).filter(|rel| may(rel))?;
    let base = fs::canonicalize(root.describe()).ok()?;
    if rel.is_empty() {
        let about = fs::metadata(&base).ok()?;
        return Some((base, about));
    }
    let path = root.file_path(rel).ok()?;
    // Its real place is the one it is asked by: no link stands on the way.
    let stands = fs::canonicalize(&path).ok()?;
    let own = rel.split('/').fold(base, |path, part| path.join(part));
    let about = fs::symlink_metadata(&stands).ok()?;
    (stands == own && (about.is_dir() || about.is_file())).then_some((stands, about))
}

fn row(id: &str, about: &Metadata) -> Row {
    let changed = about.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
    let folder = about.is_dir();
    Row { id: id.to_string(), folder, size: if folder { 0 } else { about.len() }, changed }
}

/// `queryDocument(id)`.
pub fn document(root: &DataRoot, id: &str) -> Option<Row> {
    found(root, id).map(|(_, about)| row(id, &about))
}

/// `queryChildDocuments(id)`: what is in a folder, by name; none when it is no folder that may be seen.
pub fn children(root: &DataRoot, id: &str) -> Option<Vec<Row>> {
    let (path, _) = found(root, id).filter(|(_, about)| about.is_dir())?;
    let names = fs::read_dir(path).ok()?.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
    let mut rows: Vec<Row> = names.filter_map(|name| document(root, &format!("{id}/{name}"))).collect();
    rows.sort_by_cached_key(|row| (row.id.to_lowercase(), row.id.clone()));
    Some(rows)
}

/// Whether the app has made its data folder yet, in the `files` that Android gave it: it is lent once it has, and is not made for the
/// asking. The app itself, `switched`, keeps its data in `files`, as the Kotlin APK does, and its library beside it; the preview has a
/// folder of its own there, which it marks.
pub fn is_made(files: &Path, switched: bool) -> bool {
    if switched {
        files.parent().is_some_and(|own| own.join("databases").join(DATABASE).is_file())
    } else {
        files.join(FOLDER_LINUX).join(MARKER).is_file()
    }
}

/// The document `id`, or what is `inside` it, a line each. An app never opened has made no folder yet: it is lent as an empty one,
/// since the system asks for what is lent as the app is installed, and need not ask again.
pub fn said(root: Option<&DataRoot>, id: &str, inside: bool) -> Option<String> {
    let rows = match root {
        Some(root) if inside => children(root, id)?,
        Some(root) => vec![document(root, id)?],
        None if id != data_tree::ROOT => return None,
        None if inside => Vec::new(),
        None => vec![Row { id: id.to_string(), folder: true, size: 0, changed: 0 }],
    };
    Some(rows.iter().flat_map(|row| [row.to_string(), "\n".to_string()]).collect())
}

/// `openDocument(id, mode)`: a file opened to be read; none for any other `mode`, a folder, or what may not be seen.
pub fn open(root: &DataRoot, id: &str, mode: &str) -> Option<File> {
    let (path, _) = found(root, id).filter(|(_, about)| mode == "r" && about.is_file())?;
    File::open(path).ok()
}

/// `isChildDocument(parent, child)`: whether the one is somewhere under the other, and both may be seen.
pub fn under(parent: &str, child: &str) -> bool {
    let rel = |id| data_tree::rel_of(id).filter(|rel| may(rel));
    let (Some(parent), Some(child)) = (rel(parent), rel(child)) else { return false };
    parent.is_empty() || child.strip_prefix(parent).is_some_and(|rest| rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use neue_core::files::data_tree::ROOT;
    use neue_profile::DataRoot;
    use neue_store::secrets::Secrets;

    use super::*;

    /// What must never be read out of the folder: it stands in every place that holds a key.
    const KEY: &str = "made-up-key-0123456789";

    /// The app itself has its data where the Kotlin APK had it, and the preview in a folder of its own: each is lent by its own mark,
    /// and neither before it was opened once.
    #[test]
    fn each_app_lends_the_folder_it_made() {
        let dir = tempfile::tempdir().expect("a folder");
        let files = dir.path().join("files");
        let made = || [is_made(&files, true), is_made(&files, false)];
        fs::create_dir_all(files.join(FOLDER_LINUX)).expect("a folder");
        fs::create_dir_all(dir.path().join("databases")).expect("a folder");
        assert_eq!(made(), [false, false]);
        fs::write(dir.path().join("databases").join(DATABASE), "a library").expect("written");
        assert_eq!(made(), [true, false]);
        fs::write(files.join(FOLDER_LINUX).join(MARKER), "{}").expect("written");
        assert_eq!(made(), [true, true]);
    }

    fn puts(root: &DataRoot, path: &str, words: &str) {
        root.create_dir(path.rsplit_once('/').map_or("ai", |(dir, _)| dir)).expect("a folder");
        root.write(path, words.as_bytes()).expect("written");
    }

    /// Everything the Files app can come to from the root, each with its words.
    fn walked(root: &DataRoot, id: &str, out: &mut Vec<(String, String)>) {
        for row in children(root, id).expect("a folder") {
            assert_eq!(document(root, &row.id).as_ref(), Some(&row));
            assert!(under(id, &row.id) && under(ROOT, &row.id));
            if row.folder {
                assert!(open(root, &row.id, "r").is_none(), "a folder is not opened");
                walked(root, &row.id, out);
            } else {
                let mut words = String::new();
                open(root, &row.id, "r").expect("opened").read_to_string(&mut words).expect("read");
                assert_eq!(row.size, words.len() as u64);
                out.push((row.id, words));
            }
        }
    }

    const PLAIN: [&str; 6] = [
        "ai/SOUL.md",
        "ai/guides/d.md",
        "decks/A deck of two words.ydk",
        "duel/replays/r1.json",
        "neue-keys.txt",
        "present/remote/talk.json",
    ];

    const KEYS: [&str; 18] = [
        "secrets/credentials.bin",
        "secrets/anything/else.txt",
        "cli-run/one/mcp.json",
        "browser/Default/Cookies",
        "ai/credentials.json",
        "ai/credentials.bin",
        "ai/run/token",
        "ai/remote/phones.json",
        "lounge/members.json",
        "lounge/credentials.old",
        "lounge/rooms/r1-made-up.room",
        "backups/old/site.pem",
        "backups/upload.JKS",
        "Secrets/copy.txt",
        "AI/Credentials.json",
        "Browser/x",
        "a/credentials.d/inside.txt",
        "b/keys.keystore/inside.txt",
    ];

    fn folder() -> neue_profile::Scratch {
        let scratch = DataRoot::scratch().expect("a folder");
        let root = scratch.root();
        for path in PLAIN {
            puts(root, path, "plain");
        }
        for path in KEYS {
            puts(root, path, KEY);
        }
        scratch
    }

    /// The operator's token, a provider's key and the site's as the app keeps them, and every other place that holds one.
    #[test]
    fn no_key_is_ever_lent() {
        let scratch = folder();
        let root = scratch.root();
        let secrets = Secrets::new(root.clone(), None);
        for name in ["operator:token", "site:token", "one"] {
            secrets.put(name, KEY).expect("kept");
        }
        for temp in ["ai/.credentials.tmp", "operator/.log.jsonl.tmp"] {
            puts(root, temp, KEY);
        }
        let mut all = Vec::new();
        walked(root, ROOT, &mut all);
        let seen: Vec<&str> = all.iter().filter_map(|(id, _)| id.strip_prefix("data/")).collect();
        for path in PLAIN {
            assert!(seen.contains(&path), "{path} is not in {seen:?}");
        }
        assert!(all.iter().all(|(_, words)| !words.contains(KEY)), "{seen:?}");
        // Nor by whoever knows what to ask for.
        for path in KEYS.iter().chain(&["ai/.credentials.tmp", "secrets", "browser", "cli-run", "ai/run", "ai/remote"])
        {
            let id = data_tree::id_of(path);
            assert!(document(root, &id).is_none() && children(root, &id).is_none(), "{path}");
            assert!(open(root, &id, "r").is_none() && !under(ROOT, &id), "{path}");
        }
    }

    /// As every other list of the folder leaves it out.
    #[test]
    fn a_file_half_written_is_not_lent() {
        let scratch = folder();
        let root = scratch.root();
        puts(root, "decks/two.ydk", "whole");
        puts(root, "decks/two.ydk.writing-7-0", "ha");
        let ids: Vec<String> = children(root, "data/decks").expect("a folder").into_iter().map(|row| row.id).collect();
        assert_eq!(ids, ["data/decks/A deck of two words.ydk", "data/decks/two.ydk"]);
        assert!(open(root, "data/decks/two.ydk.writing-7-0", "r").is_none());
    }

    #[test]
    fn nothing_outside_the_folder_is_lent() {
        let scratch = folder();
        let root = scratch.root();
        for id in [
            "",
            "dat",
            "datax",
            "data/..",
            "data/../x",
            "data/ai/../secrets/credentials.bin",
            "/etc/passwd",
            "data//etc/passwd",
            "data/./ai",
            "data/ai/",
            "data/ai\\SOUL.md",
            "data/a\nb",
            "data/not-there",
        ] {
            assert!(
                document(root, id).is_none() && children(root, id).is_none() && open(root, id, "r").is_none(),
                "{id:?}"
            );
        }
        assert!(!under("data/ai", "data/ai") && !under("data/ai", "data/aid/x") && !under("data/a", "data/ai/SOUL.md"));
        assert!(under("data/ai", "data/ai/guides/d.md") && !under("elsewhere", "data/ai/SOUL.md"));
    }

    #[test]
    fn it_is_lent_to_be_read_and_never_written() {
        let scratch = folder();
        for mode in ["w", "rw", "wa", "rwt", "wt", "", "R"] {
            assert!(open(scratch.root(), "data/ai/SOUL.md", mode).is_none(), "{mode}");
        }
        let mut file = open(scratch.root(), "data/ai/SOUL.md", "r").expect("opened");
        assert!(std::io::Write::write_all(&mut file, b"x").is_err());
    }

    /// By any name that is allowed to be seen: to the keys, to a place outside, to another file of the folder.
    #[cfg(unix)]
    #[test]
    fn a_link_is_never_lent_wherever_it_leads() {
        let scratch = folder();
        let root = scratch.root();
        let outside = tempfile::tempdir().expect("a folder");
        std::fs::write(outside.path().join("key.txt"), KEY).expect("written");
        let at = |path: &str| PathBuf::from(root.describe()).join(path);
        for (to, link) in [
            (at("secrets"), "decks/kept"),
            (at("secrets/credentials.bin"), "decks/kept.txt"),
            (outside.path().to_path_buf(), "decks/out"),
            (outside.path().join("key.txt"), "decks/out.txt"),
            (at("ai/SOUL.md"), "decks/soul.md"),
            (at("ai"), "decks/ai"),
        ] {
            std::os::unix::fs::symlink(to, at(link)).expect("a link");
        }
        // A name with a line's end in it would be two lines to Java.
        std::fs::write(at("decks/a\nb.txt"), "plain").expect("written");
        std::fs::hard_link(at("secrets/credentials.bin"), at("decks/second.txt")).expect("a second name");
        let ids: Vec<String> = children(root, "data/decks").expect("a folder").into_iter().map(|row| row.id).collect();
        assert_eq!(ids, ["data/decks/A deck of two words.ydk"]);
        for id in [
            "data/decks/kept/credentials.bin",
            "data/decks/out/key.txt",
            "data/decks/ai/SOUL.md",
            "data/decks/second.txt",
        ] {
            assert!(open(root, id, "r").is_none(), "{id}");
        }
    }

    #[test]
    fn an_app_never_opened_lends_an_empty_folder_and_nothing_else() {
        assert_eq!(said(None, ROOT, false).as_deref(), Some("folder 0 0 data\n"));
        assert_eq!(said(None, ROOT, true).as_deref(), Some(""));
        assert!(said(None, "data/ai", false).is_none() && said(None, "data/ai", true).is_none());
        let scratch = folder();
        let root = Some(scratch.root());
        assert_eq!(said(root, "data/ai", true).expect("listed").lines().count(), 2);
        assert_eq!(said(root, "data/ai", false).expect("there").lines().count(), 1);
        assert!(said(root, "data/secrets", true).is_none());
    }

    #[test]
    fn what_crosses_to_java_is_a_line_each_with_the_id_last() {
        let scratch = folder();
        let rows = children(scratch.root(), "data/decks").expect("a folder");
        let line = rows[0].to_string();
        let parts: Vec<&str> = line.splitn(4, ' ').collect();
        assert_eq!((parts[0], parts[1], parts[3]), ("file", "5", "data/decks/A deck of two words.ydk"));
        assert!(parts[2].parse::<i64>().expect("a time") > 1_600_000_000_000);
        let names: Vec<String> =
            children(scratch.root(), ROOT).expect("the root").iter().map(ToString::to_string).collect();
        assert!(names.iter().any(|line| line.starts_with("folder 0 ") && line.ends_with(" data/ai")), "{names:?}");
    }
}
