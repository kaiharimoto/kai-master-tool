//! `cargo xtask kept <tag or file>…`: everything a release stores in its settings documents, this tree reads as that release does. No
//! document, field or choice is gone, none is of another kind, none that could be left out is asked for now, and none left out is
//! read as another value. It reads the declarations themselves (`neue-core/src/stored/generated.rs`), at the tag and here.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::repository;

/// Where the documents are declared.
const DECLARED: &str = "rust/crates/neue-core/src/stored/generated.rs";

/// Defaults changed on purpose, by class and stored name, each with why: a person who never chose is given the new one.
const MEANT: &[(&str, &str)] = &[];

/// A stored field: its type, and its default when it may be left out.
type Field = (String, Option<String>);

/// The classes and the choices a source declares, by name.
#[derive(Debug, Default)]
struct Declared {
    classes: BTreeMap<String, BTreeMap<String, Field>>,
    choices: BTreeMap<String, Vec<String>>,
}

/// The word between the first two quotes of `line`, and what follows them.
fn quoted(line: &str) -> Option<(&str, &str)> {
    line.split_once('"')?.1.split_once('"')
}

/// What `source` declares by `kotlinx_class!` and `kotlinx_enum!`.
fn declared(source: &str) -> Result<Declared, String> {
    let mut out = Declared::default();
    let (mut class, mut choice) = (None, None);
    // A default may go on over several lines: a field ends where its line does with a comma.
    let mut open = String::new();
    let lines = source.lines().map(neue_core::kotlin::trim);
    for line in lines.filter(|line| !line.is_empty() && !line.starts_with("//")) {
        let named = |start: &str| line.strip_prefix(start)?.strip_suffix(" {").map(str::to_string);
        if let Some(name) = named("pub struct ") {
            out.classes.insert(name.clone(), BTreeMap::new());
            (class, choice) = (Some(name), None);
        } else if let Some(name) = named("pub enum ") {
            out.choices.insert(name.clone(), Vec::new());
            (class, choice) = (None, Some(name));
        } else if let Some(name) = &class {
            if open.is_empty() && !line.contains("\" => pub ") {
                continue;
            }
            if !open.is_empty() {
                open.push(' ');
            }
            open.push_str(line);
            let Some(whole) = open.strip_suffix(',') else { continue };
            let (key, rest) = quoted(whole).ok_or_else(|| format!("{name}: {whole}"))?;
            let of = rest.split_once(": ").ok_or_else(|| format!("{name}.{key} has no type"))?.1;
            let (kind, default) = match of.split_once(" = ") {
                Some((kind, default)) => (kind, Some(default.to_string())),
                None => (of, None),
            };
            out.classes.entry(name.clone()).or_default().insert(key.to_string(), (kind.to_string(), default));
            open.clear();
        } else if let Some((name, (entry, _))) = choice.as_ref().zip(quoted(line)) {
            out.choices.entry(name.clone()).or_default().push(entry.to_string());
        }
    }
    if out.classes.is_empty() || out.classes.values().all(BTreeMap::is_empty) {
        return Err("it declares no stored class".to_string());
    }
    Ok(out)
}

/// The document a default is written as, where it is one: `kotlinx::constant(r#"{…}"#)`.
fn document(default: &str) -> Option<Value> {
    let text = default.split_once("r#\"")?.1.rsplit_once("\"#")?.0;
    serde_json::from_str(text).ok()
}

/// Whether everything `was` says is said by `now`, which may say more.
fn holds(was: &Value, now: &Value) -> bool {
    match (was, now) {
        (Value::Object(was), Value::Object(now)) => {
            was.iter().all(|(key, value)| now.get(key).is_some_and(|now| holds(value, now)))
        }
        _ => was == now,
    }
}

/// What the release `was` stores that `now` does not read as it does, a line each.
fn lost(was: &Declared, now: &Declared) -> Vec<String> {
    let mut out = Vec::new();
    for (class, fields) in &was.classes {
        let Some(here) = now.classes.get(class) else {
            out.push(format!("{class} is gone"));
            continue;
        };
        for (key, (kind, default)) in fields {
            let Some((own, given)) = here.get(key) else {
                out.push(format!("{class}: {key} is gone"));
                continue;
            };
            if own != kind {
                out.push(format!("{class}.{key} was {kind}, and is {own}"));
            }
            match (default, given) {
                (Some(_), None) => out.push(format!("{class}.{key} could be left out, and is asked for")),
                (Some(was), Some(now)) if was != now && !MEANT.contains(&(class.as_str(), key.as_str())) => {
                    let same = document(was).zip(document(now)).is_some_and(|(was, now)| holds(&was, &now));
                    if !same {
                        out.push(format!("{class}.{key} left out was {was}, and is {now}"));
                    }
                }
                _ => {}
            }
        }
        // A new field nobody wrote yet has to be one that may be left out.
        for (key, _) in here.iter().filter(|(key, (_, given))| given.is_none() && !fields.contains_key(*key)) {
            out.push(format!("{class}: {key} is new and has no default: no older document has it"));
        }
    }
    for (choice, entries) in &was.choices {
        let here = now.choices.get(choice);
        let gone = entries.iter().filter(|entry| here.is_none_or(|here| !here.contains(entry)));
        out.extend(gone.map(|entry| format!("{choice}: the choice {entry} is gone")));
    }
    out
}

/// The declarations at `release`: a tag of this repository, or a file.
fn at(root: &Path, release: &str) -> Result<String, String> {
    if Path::new(release).is_file() {
        return fs::read_to_string(release).map_err(|e| format!("{release}: {e}"));
    }
    let place = format!("refs/tags/{release}:{DECLARED}");
    let shown =
        Command::new("git").arg("-C").arg(root).args(["show", &place]).output().map_err(|e| format!("git: {e}"))?;
    if !shown.status.success() {
        return Err(format!("{release}: {}", String::from_utf8_lossy(&shown.stderr)));
    }
    String::from_utf8(shown.stdout).map_err(|e| format!("{release}: {e}"))
}

/// Holds this tree to each release named.
///
/// # Errors
///
/// None is named, one does not read, or something one stores would be lost or read as something else.
pub fn run(releases: &[String]) -> Result<(), String> {
    if releases.is_empty() {
        return Err("kept: name the releases, by their tags".to_string());
    }
    let root = repository();
    let here = fs::read_to_string(root.join(DECLARED)).map_err(|e| format!("{DECLARED}: {e}"))?;
    let here = declared(&here).map_err(|why| format!("{DECLARED}: {why}"))?;
    for release in releases {
        let was = declared(&at(&root, release)?).map_err(|why| format!("{release}: {why}"))?;
        let lost = lost(&was, &here);
        if !lost.is_empty() {
            return Err(format!(
                "what {release} stores would be lost or read as something else. A stored field is only ever added, with a \
                 default (docs/areas/storage.md):\n  {}",
                lost.join("\n  ")
            ));
        }
        let fields: usize = was.classes.values().map(BTreeMap::len).sum();
        println!("kept: all {fields} fields {release} stores are read as it reads them");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAS: &str = r##"
kotlinx_enum! {
    /// Which.
    pub enum Look {
        /// `INK`.
        Ink = "INK",
        Paper = "PAPER",
    }
}
kotlinx_class! {
    pub struct Prefs {
        /// `look`.
        "look" => pub look: Look = Look::Ink,
        "id" => pub id: String,
        "ai" => pub ai: Ai = kotlinx::constant(r#"{"on":true,"at":{"x":1}}"#),
        "wide" => pub wide: f32 =
            400.0,
    }
}
"##;

    fn told(change: &[(&str, &str)]) -> Vec<String> {
        let now = change.iter().fold(WAS.to_string(), |text, (from, to)| {
            assert_eq!(text.matches(from).count(), 1, "{from}");
            text.replace(from, to)
        });
        lost(&declared(WAS).expect("read"), &declared(&now).expect("read"))
    }

    #[test]
    fn what_is_added_with_a_default_is_no_loss() {
        assert!(told(&[]).is_empty());
        assert!(
            told(&[("        \"id\" =>", "        \"ages\" => pub ages: bool = false,\n        \"id\" =>")]).is_empty()
        );
        assert!(told(&[(r#""on":true,"#, r#""on":true,"new":[],"#)]).is_empty(), "nor in a document inside it");
        assert!(told(&[("Paper = ", "Tide = \"TIDE\",\n        Paper = ")]).is_empty());
    }

    #[test]
    fn everything_else_is_told() {
        assert_eq!(told(&[("\"id\" => pub id: String,", "")]), ["Prefs: id is gone"]);
        assert_eq!(told(&[("\"id\" => pub", "\"key\" => pub")]).len(), 2, "renamed: gone, and new without a default");
        assert_eq!(told(&[("id: String", "id: i32")]), ["Prefs.id was String, and is i32"]);
        assert_eq!(told(&[(" = Look::Ink", "")]), ["Prefs.look could be left out, and is asked for"]);
        assert_eq!(told(&[("400.0", "420.0")]), ["Prefs.wide left out was 400.0, and is 420.0"]);
        assert_eq!(told(&[("\"x\":1", "\"x\":2")]).len(), 1);
        assert_eq!(told(&[("        Ink = \"INK\",\n", "")]), ["Look: the choice INK is gone"]);
        assert_eq!(told(&[("pub struct Prefs", "pub struct Settings")]), ["Prefs is gone"]);
        assert!(declared("nothing").is_err());
    }

    #[test]
    fn this_tree_reads_what_it_stores() {
        let text = fs::read_to_string(repository().join(DECLARED)).expect("the declarations");
        let here = declared(&text).expect("read");
        let code = text.lines().filter(|line| !neue_core::kotlin::trim_start(line).starts_with("//"));
        let fields = code.filter(|line| line.contains("\" => pub ")).count();
        assert_eq!(here.classes.values().map(BTreeMap::len).sum::<usize>(), fields);
        assert!(lost(&here, &here).is_empty());
    }
}
