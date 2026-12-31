//! The one way a skill of Ai's is written (improvement 133): what it said is kept before it says anything else, and what is done to it is
//! written down with when, by whom and why ([`skill_versions`] has the rules).
//!
//! The version is written before the skill: were the app to end between the two, a text is kept that was never in force, and none is
//! lost. Where a version cannot be written the skill is not either, and it is said why.
//!
//! Which versions this device wrote is written down with them, in a file that never leaves it: all else in the folder came from elsewhere.
//!
//! What changes a skill without coming through here (a sync, a restore, an older app) finds what it writes over kept already: a sync and a
//! restore begin with [`settle`], and so does the app.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};

use neue_core::ai::better::skill_versions::{self as versions, Back, Change, Here, History, LONGEST, MOST};
use neue_core::ai::skills::{built_in_skills, skills};
use neue_profile::DataRoot;

use super::memory::{on_disk, place, to_disk};

/// What the app's own skill of that name says today; none where it has none.
pub(crate) fn of_the_app(name: &str) -> Option<String> {
    built_in_skills::all().into_iter().find(|s| s.name == name).map(|s| s.render())
}

/// The skill whose file is at `path`, under Ai's folder, by its folder's name; none for any other file.
pub(crate) fn named(path: &str) -> Option<&str> {
    let name = path.strip_prefix("skills/")?.strip_suffix("/SKILL.md")?;
    (skills::is_path(path) && !name.contains('/')).then_some(name)
}

fn path_of(name: &str) -> String {
    format!("skills/{name}/SKILL.md")
}

/// Every version kept of `name`, and how many of its files do not read.
///
/// # Errors
///
/// The folder is there and does not list, or a file of it cannot be read just now.
pub(crate) fn kept(root: &DataRoot, name: &str) -> Result<(History, usize), String> {
    let folder = place(&versions::folder(name));
    let (wrote, _) = here(root)?;
    let of = |file: &String| Some(versions::id_of(file.strip_prefix(&folder)?.strip_prefix('/')?)?.to_string());
    let files = root.files(&folder).map_err(|why| why.to_string())?;
    let mut files: Vec<(bool, String, String)> =
        files.into_iter().filter_map(|file| of(&file).map(|id| (wrote.names(name, &id), id, file))).collect();
    // This device's own first, and the newest: what is too much is another's, and the oldest of it.
    let at = |id: &str| id.split('-').next().and_then(|at| at.parse::<i64>().ok());
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| at(&b.1).cmp(&at(&a.1))));
    let (mut all, mut own, mut unread, mut much) = (Vec::new(), BTreeSet::new(), 0, 0);
    for (named, id, file) in files {
        if !named {
            let (long, _) = root.stamp(&file).map_err(|why| why.to_string())?;
            much = u64::saturating_add(much, long);
            if long > LONGEST || much > MOST {
                unread += 1;
                continue;
            }
        }
        let bytes = root.read(&file).map_err(|why| why.to_string())?;
        let text = std::str::from_utf8(&bytes).ok().filter(|text| versions::fits(&id, text));
        let Some((text, version)) = text.and_then(|text| Some((text, versions::read(text)?))) else {
            unread += 1;
            continue;
        };
        if wrote.wrote(name, &id, text) {
            own.insert(id.clone());
        }
        all.push((id, version));
    }
    Ok((History::of(all, own), unread))
}

/// Which versions this device wrote, and what stands in the file of it where that does not read: then it is said of none.
///
/// # Errors
///
/// The file is there and cannot be read just now.
fn here(root: &DataRoot) -> Result<(Here, Option<Vec<u8>>), String> {
    let at = place(versions::HERE);
    if root.is_none(&at) {
        return Ok((Here::default(), None));
    }
    let bytes = root.read(&at).map_err(|why| why.to_string())?;
    Ok(match std::str::from_utf8(&bytes).ok().and_then(Here::read) {
        Some(wrote) => (wrote, None),
        None => (Here::default(), Some(bytes)),
    })
}

/// What `next` has and `was` had not, written, a file each. One whose name is taken by a file that does not read is that file's.
fn keep(root: &DataRoot, name: &str, was: &History, next: &History) -> Result<(), String> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (mut wrote, damaged) = here(root)?;
    let mut files = Vec::new();
    for (id, version) in next.since(was) {
        let text = versions::write(&version).map_err(|why| why.what)?;
        wrote = wrote.and(name, &id, &text);
        files.push((versions::path(name, &id), text));
    }
    if files.is_empty() {
        return Ok(());
    }
    if let Some(bytes) = damaged {
        root.write(&place(versions::UNREAD), &bytes).map_err(|why| why.to_string())?;
    }
    // First that they are this device's: closed between the two, it knows of one that is not there, which says nothing of any other.
    to_disk(root, versions::HERE, &wrote.write().map_err(|why| why.what)?)?;
    files.iter().try_for_each(|(path, text)| to_disk(root, path, text))
}

fn unkept(why: &str) -> String {
    format!("what the skill said could not be kept, so it was not changed: {why}")
}

/// The skill's file made to say `text`, or taken away.
fn put(root: &DataRoot, name: &str, was: Option<&str>, text: Option<&str>) -> Result<(), String> {
    match text {
        _ if text == was => Ok(()),
        Some(text) => to_disk(root, &path_of(name), text),
        None => root.remove_file(&place(&path_of(name))).map_err(|why| why.to_string()),
    }
}

/// `change` made to the skill `name`.
///
/// # Errors
///
/// What it said or what was done could not be written down, or the skill itself could not: then it is as it was.
pub(crate) fn change(root: &DataRoot, name: &str, change: &Change<'_>) -> Result<(), String> {
    let was = on_disk(root, &path_of(name))?;
    let (before, _) = kept(root, name).map_err(|why| unkept(&why))?;
    keep(root, name, &before, &before.changed(was.as_deref(), of_the_app(name).as_deref(), change))
        .map_err(|why| unkept(&why))?;
    put(root, name, was.as_deref(), change.text)
}

/// `change` written down once it was made elsewhere to a file that said `was`: a crew's write that was undone.
///
/// # Errors
///
/// It could not be. The skill stands as it is.
pub(crate) fn changed(root: &DataRoot, name: &str, was: Option<&str>, change: &Change<'_>) -> Result<(), String> {
    let (before, _) = kept(root, name)?;
    keep(root, name, &before, &before.changed(was, of_the_app(name).as_deref(), change))
}

/// The skill `name` put back to its version `id`. Whether there is one.
///
/// # Errors
///
/// As [`change`].
pub(crate) fn back(root: &DataRoot, name: &str, id: &str, change: &Change<'_>) -> Result<bool, String> {
    let was = on_disk(root, &path_of(name))?;
    let (before, _) = kept(root, name).map_err(|why| unkept(&why))?;
    let Some((next, done)) = before.back(id, was.as_deref(), of_the_app(name).as_deref(), change) else {
        return Ok(false);
    };
    keep(root, name, &before, &next).map_err(|why| unkept(&why))?;
    let text = match &done {
        Back::Write(text) => Some(text.as_str()),
        Back::Remove => None,
    };
    put(root, name, was.as_deref(), text).map(|()| true)
}

/// Ai's skill `name` left as it is over the app's own of today.
///
/// # Errors
///
/// It could not be written down, or there is no such skill.
pub(crate) fn stays(root: &DataRoot, name: &str, change: &Change<'_>) -> Result<(), String> {
    let text = on_disk(root, &path_of(name))?.ok_or("there is no such skill any more")?;
    let (before, _) = kept(root, name)?;
    keep(root, name, &before, &before.kept(&text, of_the_app(name).as_deref(), change))
}

/// A skill as it stood: the print of what it said, and its versions' names.
type Stood = (String, Vec<String>);

/// Each skill as [`settle`] last left it, by its data folder and its name.
static SETTLED: Mutex<BTreeMap<(String, String), Stood>> = Mutex::new(BTreeMap::new());

/// Every skill there is written down as it stands, where nobody has. One that cannot be is passed by, and is met again when it is changed or
/// at the next of these.
///
/// A sync asks this at each look, so the versions themselves are read only where the skill or the names of its versions are others than they
/// were left: a version is written once, and says for good what it said.
pub(crate) fn settle(root: &DataRoot, now: i64) {
    for name in root.list(&place("skills")).unwrap_or_default() {
        let Ok(Some(text)) = on_disk(root, &path_of(&name)) else { continue };
        let folder = place(&versions::folder(&name));
        let as_it_is = || {
            let mut names = root.list(&folder).unwrap_or_default();
            names.sort_unstable();
            (versions::print(&text), names)
        };
        let whose = (root.describe(), name.clone());
        if SETTLED.lock().unwrap_or_else(PoisonError::into_inner).get(&whose) == Some(&as_it_is()) {
            continue;
        }
        let Ok((before, _)) = kept(root, &name) else { continue };
        if keep(root, &name, &before, &before.found(&text, of_the_app(&name).as_deref(), now)).is_ok() {
            SETTLED.lock().unwrap_or_else(PoisonError::into_inner).insert(whose, as_it_is());
        }
    }
}

/// The skills that were taken away and have a text to go back to, by name.
pub(crate) fn taken_away(root: &DataRoot) -> Vec<String> {
    // By the folder its versions are in, which is not its name where that was made by hand: with a space, or in capitals.
    let here = root.list(&place("skills")).unwrap_or_default();
    let here: Vec<String> =
        here.iter().filter(|name| !root.is_none(&place(&path_of(name)))).map(|name| versions::folder(name)).collect();
    let mut names = root.list(&place(versions::FOLDER)).unwrap_or_default();
    names.retain(|name| {
        !here.contains(&versions::folder(name))
            && kept(root, name).is_ok_and(|(of, _)| of.versions().iter().any(|(_, v)| v.by != versions::APP))
    });
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: &str = "ai/skills/Pond Folding/SKILL.md";
    const VERSIONS: &str = "ai/better/skills/pond-folding";

    fn put(root: &DataRoot, path: &str, text: &str) {
        root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
        root.write(path, text.as_bytes()).expect("written");
    }

    /// The versions are read where the skill or the names of them are others, and not at each look; and nothing is missed for it.
    #[test]
    fn a_skill_that_stands_as_it_was_left_is_not_read_again() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let versions = || root.files(VERSIONS).expect("listed");
        put(&root, AT, "Fold once.");
        settle(&root, 1);
        let first = versions();
        assert_eq!(first.len(), 1);
        // Read again it would not read, and would be written down once more.
        put(&root, &first[0], "torn");
        settle(&root, 2);
        assert_eq!(versions(), first);
        put(&root, AT, "Fold twice.");
        settle(&root, 3);
        assert_eq!(versions().len(), 2);
        // What was forgotten is written down anew, though the skill says what it said.
        for file in versions() {
            root.remove_file(&file).expect("gone");
        }
        settle(&root, 4);
        assert_eq!(versions().len(), 1);
    }

    /// What came from elsewhere is read up to a bound, and what this device wrote whatever its length.
    #[test]
    fn a_version_from_elsewhere_that_is_too_long_is_not_read() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let long = "x".repeat(usize::try_from(LONGEST).expect("short"));
        put(&root, AT, &long);
        settle(&root, 1);
        let read = || {
            let (of, unread) = kept(&root, "Pond Folding").expect("read");
            (of.versions().len(), unread)
        };
        assert_eq!(read(), (1, 0));
        root.remove_file(&place(versions::HERE)).expect("gone");
        assert_eq!(read(), (0, 1));
    }

    /// Which versions are this device's is never begun anew over a file that says it: damaged it is kept beside, and one that cannot be read
    /// now stops the change, and says so.
    #[test]
    fn what_says_which_versions_are_this_devices_is_not_written_over() {
        fn to(text: &str) -> Change<'_> {
            Change { at: 2, by: "ai", how: "edit", why: "", mode: "", session: "", text: Some(text) }
        }
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        put(&root, AT, "Fold once.");
        settle(&root, 1);
        for torn in [&b"{\"wrote\":{\"a"[..], &[0xff, 0xfe]] {
            root.write(&place(versions::HERE), torn).expect("written");
            let text = format!("Fold {} times.", torn.len());
            change(&root, "Pond Folding", &to(&text)).expect("made");
            assert_eq!(root.read(&place(versions::UNREAD)).expect("kept"), torn);
            assert!(here(&root).is_ok_and(|(wrote, damaged)| wrote != Here::default() && damaged.is_none()));
        }
        root.remove_file(&place(versions::HERE)).expect("gone");
        root.create_dir(&place(versions::HERE)).expect("in its way");
        let (was, files) = (root.read(AT).expect("there"), root.files(VERSIONS).expect("listed"));
        assert!(change(&root, "Pond Folding", &to("Fold no more.")).is_err_and(|why| why.contains("not changed")));
        assert_eq!((root.read(AT).expect("there"), root.files(VERSIONS).expect("listed")), (was, files));
    }

    /// One whose folder is no name the app would give is still in place, and stands under none taken away until it is.
    #[test]
    fn a_skill_named_by_hand_is_not_taken_away() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        put(&root, AT, "Fold once.");
        settle(&root, 1);
        assert_eq!(taken_away(&root), Vec::<String>::new());
        root.remove_file(AT).expect("gone");
        assert_eq!(taken_away(&root), ["pond-folding"]);
    }
}
