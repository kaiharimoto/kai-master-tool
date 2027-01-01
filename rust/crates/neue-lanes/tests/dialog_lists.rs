//! While a dialog is open only its own lists are moved by the wheel and by a finger, and they are known by their name
//! (`neue_pages::shell`'s `lists_at`). One of another name stands still under both, and what is under its first rows is never come to:
//! so stood a match in the Lounge between two games (B1829).

use std::fs;
use std::path::{Path, PathBuf};

#[path = "../../../shipped.rs"]
mod shipped;

/// What the lists of what is open over the page begin with.
const OPEN: [&str; 2] = ["scroll:dialog:", "scroll:menu"];

/// The lists of a page that stand in one file with a dialog, and where each is drawn.
const PAGES: &[(&str, &str, &str)] = &[
    ("pages/mapper/stress.rs", "scroll:across:mapper:suite", "on the Gameplay Mapper's page"),
    ("pages/world/launcher.rs", "scroll:world:launcher", "over the World, where no dialog is open"),
    ("pages/world/launcher.rs", "scroll:world:tray", "over the World, where no dialog is open"),
];

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder of sources").map(|e| e.expect("an entry").path()) {
        if entry.is_dir() {
            sources(&entry, out);
        } else if entry.extension().is_some_and(|e| e == "rs") {
            out.push(entry);
        }
    }
}

/// The lists a source names.
fn lists(source: &str) -> Vec<String> {
    let named = source.split("\"scroll:").skip(1).filter_map(|rest| rest.split('"').next());
    named.map(|name| format!("scroll:{name}")).collect()
}

/// Those of a dialog's file that the hands do not reach.
fn stuck(source: &str) -> Vec<String> {
    if !source.contains("Dialog for ") {
        return Vec::new();
    }
    lists(source).into_iter().filter(|list| !OPEN.iter().any(|open| list.starts_with(open))).collect()
}

#[test]
fn a_dialogs_lists_are_named_so_that_the_hands_reach_them() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../neue-pages/src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let (mut wrong, mut met) = (Vec::new(), Vec::new());
    for file in files {
        let at = file.strip_prefix(&root).expect("under it").to_string_lossy().replace('\\', "/");
        let source = shipped::own(&fs::read_to_string(&file).expect("a source"));
        for list in stuck(&source) {
            match PAGES.iter().find(|(of, name, _)| *of == at && *name == list) {
                Some(page) => met.push(page),
                None => wrong.push(format!("{at}: {list}")),
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "in a dialog a list is called scroll:dialog:…, or nobody can scroll it:\n{}",
        wrong.join("\n")
    );
    let gone: Vec<_> = PAGES.iter().filter(|page| !met.contains(page)).collect();
    assert!(gone.is_empty(), "no longer there, so no longer to be listed: {gone:?}");
}

#[test]
fn one_of_another_name_is_seen() {
    let dialog = "impl Dialog for Desk { let l = scrolled(kit, app, \"scroll:lobby:desk\", b); const O: &str = \"scroll:dialog:x\"; }";
    assert_eq!(stuck(dialog), ["scroll:lobby:desk"]);
    assert!(stuck(&dialog.replace("Dialog for", "Page for")).is_empty());
}
