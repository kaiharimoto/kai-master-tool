//! What tells a field another app does not know from one its person emptied (`docs/rust/BUGS.md`, B117): this app writes every field it
//! knows of the settings, a web and Prep, at its default too. What it leaves out has to be empty, and has to read as empty again, or a
//! sync beside an app that does not know the field brings back what somebody cleared.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
struct Field {
    /// What stands before its `=>`: its name, and `always` or `never`.
    key: String,
    kind: String,
    default: Option<String>,
}

/// The classes kotlinx writes that `text` declares, with their fields.
fn classes(text: &str, into: &mut BTreeMap<String, Vec<Field>>) {
    for class in text.split("kotlinx_class! {").skip(1) {
        let class = class.split("\n}\n").next().unwrap_or_default();
        let lines = class
            .lines()
            .map(neue_core::kotlin::trim)
            .filter(|line| !line.starts_with("//") && !line.starts_with("#["));
        let code = lines.collect::<Vec<_>>().join(" ");
        let Some((name, rest)) = code.split_once("pub struct ").and_then(|(_, rest)| rest.split_once('{')) else {
            continue;
        };
        if name.starts_with('$') {
            continue; // A macro that declares classes of its own.
        }
        // Each field begins with its name in quotes, and that with `=> pub`.
        let marks: Vec<usize> = rest.match_indices("=> pub ").map(|(at, _)| at).collect();
        let starts: Vec<usize> = marks
            .iter()
            .map(|&at| {
                let before = &rest[..at];
                let closes = before.rfind('"').expect("a name in quotes");
                before[..closes].rfind('"').expect("a name in quotes")
            })
            .collect();
        let fields = marks.iter().enumerate().map(|(n, &at)| {
            let end = starts.get(n + 1).copied().unwrap_or(rest.len());
            let (_, said) = rest[at..end].split_once(':').expect("its type");
            let said = said.trim_matches([' ', ',', '}']);
            let (kind, default) = match said.split_once(" = ") {
                Some((kind, default)) => (kind, Some(default.trim_matches([' ', ',']).to_string())),
                None => (said, None),
            };
            Field { key: rest[starts[n]..at].trim_matches(' ').to_string(), kind: kind.to_string(), default }
        });
        into.insert(name.trim_matches(' ').to_string(), fields.collect());
    }
}

/// The classes of `all` that `from` is made of, itself with them.
fn within<'a>(all: &'a BTreeMap<String, Vec<Field>>, from: &'a str, out: &mut BTreeSet<&'a str>) {
    let Some(fields) = all.get(from) else { return };
    if out.insert(from) {
        for name in fields.iter().flat_map(|f| f.kind.split(|c: char| !c.is_alphanumeric())) {
            within(all, name, out);
        }
    }
}

/// What is wrong with the fields of `root`, and how many were asked. `nulls`: an empty one is written, as null.
fn faults(all: &BTreeMap<String, Vec<Field>>, root: &str, nulls: bool) -> (Vec<String>, usize) {
    let mut names = BTreeSet::new();
    within(all, root, &mut names);
    let fields: Vec<(&str, &Field)> = names.iter().flat_map(|n| all[*n].iter().map(move |f| (*n, f))).collect();
    let wrong = fields.iter().filter_map(|(name, f)| {
        if f.key.ends_with(" never") {
            return Some(format!("{name}'s {} is left out at its default", f.key));
        }
        let full = f.kind.starts_with("Option<") && f.default.as_deref().is_some_and(|d| d != "None");
        (full && !nulls)
            .then(|| format!("{name}'s {} is not written when it is empty, and reads as {:?}", f.key, f.default))
    });
    (wrong.collect(), fields.len())
}

fn read(folder: &Path, into: &mut BTreeMap<String, Vec<Field>>) {
    for entry in fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            read(&path, into);
        } else if path.extension().is_some_and(|end| end == "rs") {
            classes(&fs::read_to_string(path).expect("read"), into);
        }
    }
}

#[test]
fn every_field_of_what_syncs_by_its_fields_is_written_or_empty() {
    let mut all = BTreeMap::new();
    read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
    // The settings and a web are written with no nulls (`sync.rs`), Prep with them. The least is what each has today, or near it.
    for (root, nulls, least) in [("NeuePreferences", false, 150), ("DeckWeb", false, 9), ("PrepDoc", true, 45)] {
        let (wrong, asked) = faults(&all, root, nulls);
        assert!(asked >= least, "only {asked} fields of {root} were found");
        assert!(wrong.is_empty(), "{root}, beside an app that does not know the field: {wrong:#?}");
    }
}

#[test]
fn it_finds_what_it_is_for() {
    let mut all = BTreeMap::new();
    let text = r#"
kotlinx_class! {
    /// Made up.
    #[derive(Debug)]
    pub struct Outer {
        /// `a`.
        "a" => pub a: Vec<Inner> = Vec::new(),
        "b" => pub b: Option<i32> = None,
    }
}

kotlinx_class! {
    pub struct Inner {
        "c" never => pub c: bool = false,
        "d" => pub d: Option<String> =
            Some("x".into()),
        "e" => pub e: String,
    }
}
"#;
    classes(text, &mut all);
    let (wrong, asked) = faults(&all, "Outer", false);
    assert_eq!((wrong.len(), asked), (2, 5), "{wrong:?} {all:?}");
    assert_eq!(faults(&all, "Outer", true).0.len(), 1);
}
