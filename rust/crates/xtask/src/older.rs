//! `cargo xtask older <tag or commit>`: what this build writes, read by an older one. `kept.rs` asks whether this build reads
//! what a release stored; this asks the other way round, which matters when somebody goes back a version, and when two of their
//! devices are not on the same one.
//!
//! Every stored document is made from its own types' declarations, with every field set to something that is not its default and
//! every kind and choice in it somewhere (`neue_core::kotlinx::samples`), read and written by this build, and handed to the older
//! one, which reads it and writes it again. What came back is held against what was handed over: refused, dropped or changed.
//!
//! The older build answers for itself, in a worktree of its own under `target/older`. A Rust one does by this command's
//! `--answer`, so only a commit that has it can be asked; a Kotlin one by `OlderReadsTest`, which is put into its tests.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use neue_core::json::{self, Element};
use neue_core::kotlinx::Config;
use neue_core::kotlinx::samples::Maker;
use neue_store::files;
use serde_json::{Value, json};

use crate::older_kinds::{FILES, HELD, OTHERS, UNSET, written_by};
use crate::repository;

/// What the older build is asked, and what it answers.
const ASKED: &str = "asked.json";
const ANSWERED: &str = "answered.json";

/// The runner a Kotlin release is given, under `app/core/src/jvmTest/kotlin`.
const RUNNER: &str = "com/kaiharimoto/mastertool/core/compat/OlderReadsTest.kt";

/// Makes the samples of one kind of document.
pub struct Sampler {
    config: Config,
    words: usize,
    /// The types being made, the outermost first.
    open: Vec<&'static str>,
    met: BTreeSet<&'static str>,
    /// The types met that have no samples.
    without: BTreeSet<&'static str>,
}

impl Sampler {
    fn new(config: Config) -> Self {
        Self { config, words: 0, open: Vec::new(), met: BTreeSet::new(), without: BTreeSet::new() }
    }
}

impl Maker for Sampler {
    fn config(&self) -> Config {
        self.config
    }

    fn word(&mut self) -> String {
        self.words += 1;
        format!("w{}", self.words)
    }

    fn enter(&mut self, name: &'static str) -> Option<usize> {
        // Inside itself once, so that a list of its own kind holds something, and no deeper.
        if self.open.iter().filter(|open| **open == name).count() > 1 {
            return None;
        }
        self.open.push(name);
        Some(if self.met.insert(name) { usize::MAX } else { 1 })
    }

    fn leave(&mut self) {
        self.open.pop();
    }

    fn without(&mut self, name: &'static str) {
        self.without.insert(name);
    }
}

/// One kind's documents, as this build writes them.
struct Asked {
    name: &'static str,
    texts: Vec<String>,
}

/// Every leaf of `element` by the names of the keys down to it, a list's items together.
fn leaves(element: &Element, at: &str, out: &mut BTreeMap<String, Vec<String>>) {
    match element {
        Element::Object(object) => {
            for (key, value) in object.entries() {
                leaves(value, &if at.is_empty() { key.to_string() } else { format!("{at}.{key}") }, out);
            }
        }
        Element::Array(items) => items.iter().for_each(|item| leaves(item, at, out)),
        // A stored null and a key left out are one thing to every reader.
        Element::Null => {}
        Element::Primitive { .. } => out.entry(at.to_string()).or_default().push(json::to_text(element)),
    }
}

/// The leaves of every document in `texts`; a text may hold one a line.
fn leaves_of(texts: &[String]) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for text in texts {
        if let Ok(whole) = json::parse(text) {
            leaves(&whole, "", &mut out);
        } else {
            text.lines().filter_map(|line| json::parse(line).ok()).for_each(|line| leaves(&line, "", &mut out));
        }
    }
    out
}

/// Why a document was not written again.
enum Not {
    /// There is no such kind here.
    Known,
    /// It does not read.
    Read,
}

/// `text`, a document of the kind `name`, read and written again by this build.
fn again(name: &str, text: &str) -> Result<String, Not> {
    if FILES.iter().any(|(kind, _)| *kind == name) {
        return files::again(name, text).ok_or(Not::Read);
    }
    let (.., again) = OTHERS.iter().find(|(kind, ..)| *kind == name).ok_or(Not::Known)?;
    again(text).ok_or(Not::Read)
}

/// `value` in place of what stands at `keys` in `element`, wherever something does.
fn put(element: &mut Element, keys: &[&str], value: &str) {
    match (element, keys) {
        // A list whole, and else what stands in each of its items.
        (at @ Element::Array(_), []) if value.starts_with('[') => *at = json::parse(value).unwrap_or(Element::Null),
        (Element::Array(items), _) => items.iter_mut().for_each(|item| put(item, keys, value)),
        (at, []) => *at = json::parse(value).unwrap_or(Element::Null),
        // Whatever it is called: the entries of a map.
        (Element::Object(object), ["*", rest @ ..]) => {
            let all: Vec<(String, Element)> = object.entries().map(|(k, v)| (k.to_string(), v.clone())).collect();
            for (key, mut inner) in all {
                put(&mut inner, rest, value);
                object.put(key, inner);
            }
        }
        (Element::Object(object), [key, rest @ ..]) => {
            if let Some(mut inner) = object.get(key).cloned() {
                put(&mut inner, rest, value);
                object.put(*key, inner);
            }
        }
        _ => {}
    }
}

/// Every kind's documents, made and settled: read and written by this build until it writes the same again.
fn asked() -> Result<Vec<Asked>, String> {
    let kinds = FILES.iter().map(|(name, make)| (*name, *make)).chain(OTHERS.iter().map(|(n, make, _)| (*n, *make)));
    let all: Vec<Result<Asked, String>> = kinds
        .map(|(name, make)| {
            let mut sampler = Sampler::new(written_by(name));
            let first = make(&mut sampler);
            let own = HELD.iter().filter(|(kind, ..)| *kind == name);
            let most = own.clone().map(|(_, _, values)| values.len()).fold(first.len(), usize::max);
            let held = |(n, sample): (usize, &Element)| {
                let mut made = sample.clone();
                own.clone().for_each(|(_, keys, values)| put(&mut made, keys, values[n % values.len()]));
                json::to_text(&made)
            };
            let made: Vec<String> = first.iter().cycle().take(most).enumerate().map(held).collect();
            if !sampler.without.is_empty() {
                return Err(format!("{name}: nothing makes a sample of {:?}", sampler.without));
            }
            let settled = |text: &String| again(name, &again(name, text).ok()?).ok();
            let mut texts: Vec<String> = made.iter().filter_map(settled).collect();
            texts.dedup();
            if texts.is_empty() {
                return Err(format!("{name}: this build reads none of the {} documents made of it", made.len()));
            }
            let there = leaves_of(&texts);
            let kept = |key: &str, values: &[String]| {
                there.get(key).is_some_and(|there| values.iter().any(|value| there.contains(value)))
            };
            let allowed = |key: &str| UNSET.iter().any(|(kind, start)| *kind == name && key.starts_with(start));
            let unset: Vec<String> = leaves_of(&made)
                .into_iter()
                .filter(|(key, values)| !kept(key, values) && !allowed(key))
                .map(|(key, _)| key)
                .collect();
            if !unset.is_empty() {
                return Err(format!(
                    "{name}: this build's own reader takes the samples away of {}. Give each a line in HELD, with a value \
                     that stands, or in UNSET, with why there is none (older_kinds.rs)",
                    unset.join(", ")
                ));
            }
            Ok(Asked { name, texts })
        })
        .collect();
    let wrong: Vec<&str> = all.iter().filter_map(|kind| kind.as_ref().err()).map(String::as_str).collect();
    if wrong.is_empty() { all.into_iter().collect() } else { Err(wrong.join("\n")) }
}

/// What an older build made of a kind.
#[derive(Debug, Default, PartialEq, Eq)]
struct Told {
    /// How many of its documents it does not read at all.
    refused: usize,
    /// What the refused hold and those that were read do not: where to look for why.
    alone: Vec<String>,
    /// Keys that came back nowhere: the older build does not have them.
    dropped: Vec<String>,
    /// Keys it has, of which some values did not come back: an item or a choice it does not know.
    lost: Vec<String>,
    /// Keys that came back with another value than was there.
    changed: Vec<String>,
}

/// `there`, the documents handed over, against `back`, each as it came back or none.
fn told(there: &[String], back: &[Option<String>]) -> Told {
    // Most readers answer a file they cannot read with an empty one: a document of which nothing came back was refused too.
    let read = |(there, back): (&String, &Option<String>)| {
        let back = back.clone()?;
        let empty = |text: &String| leaves_of(std::slice::from_ref(text)).is_empty();
        (!empty(&back) || empty(there)).then(|| (there.clone(), back))
    };
    let refused: Vec<String> =
        there.iter().zip(back).filter(|pair| read(*pair).is_none()).map(|(there, _)| there.clone()).collect();
    let (there, back): (Vec<String>, Vec<String>) = there.iter().zip(back).filter_map(read).unzip();
    let mut out = Told { refused: refused.len(), ..Told::default() };
    // What was refused is not said again a key at a time.
    let (there, back) = (leaves_of(&there), leaves_of(&back));
    for (key, values) in leaves_of(&refused) {
        let elsewhere = |value: &String| there.get(&key).is_some_and(|there| there.contains(value));
        // A sample's own word is in no other, and says nothing.
        let own =
            |value: &str| value.strip_prefix("\"w").is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
        let told: BTreeSet<&String> = values.iter().filter(|value| !elsewhere(value) && !own(value)).collect();
        out.alone.extend(told.into_iter().map(|value| format!("{key}: {value}")));
    }
    for (key, values) in &there {
        let Some(mut left) = back.get(key).cloned() else {
            out.dropped.push(key.clone());
            continue;
        };
        let mut gone = Vec::new();
        for value in values {
            match left.iter().position(|v| v == value) {
                Some(at) => drop(left.swap_remove(at)),
                None => gone.push(value.as_str()),
            }
        }
        if let (Some(was), Some(is)) = (gone.first(), left.first()) {
            out.changed.push(format!("{key}: {was} is {is}"));
        } else if !gone.is_empty() {
            out.lost.push(format!("{key}: {}", gone.iter().take(4).copied().collect::<Vec<_>>().join(", ")));
        }
    }
    out.changed.extend(back.keys().filter(|key| !there.contains_key(*key)).map(|key| format!("{key}: was not there")));
    out
}

fn written(path: &Path, value: &Value) -> Result<(), String> {
    fs::write(path, value.to_string()).map_err(|e| format!("{}: {e}", path.display()))
}

fn list(path: &Path) -> Result<Vec<Value>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// `--ask <folder>`.
fn ask(folder: &Path) -> Result<Vec<Asked>, String> {
    let all = asked()?;
    let each =
        |kind: &Asked| kind.texts.iter().map(|text| json!({ "name": kind.name, "text": text })).collect::<Vec<_>>();
    written(&folder.join(ASKED), &all.iter().flat_map(each).collect())?;
    Ok(all)
}

/// `--answer <folder>`: this build, asked by a newer one.
fn answer(folder: &Path) -> Result<(), String> {
    let one = |asked: &Value| {
        let words = |key: &str| asked[key].as_str().unwrap_or_default();
        match again(words("name"), words("text")) {
            Err(Not::Known) => json!({ "unknown": true }),
            Err(Not::Read) => json!({ "refused": true }),
            Ok(text) => json!({ "text": text }),
        }
    };
    written(&folder.join(ANSWERED), &list(&folder.join(ASKED))?.iter().map(one).collect())
}

/// The report on `answers`, one for each of `asked`'s documents, and whether nothing was refused, lost or changed.
fn report(asked: &[Asked], answers: &[Value]) -> Result<(String, bool), String> {
    let count: usize = asked.iter().map(|kind| kind.texts.len()).sum();
    if answers.len() != count {
        return Err(format!("{count} documents were handed over and {} answered", answers.len()));
    }
    let (mut out, mut good, mut left, mut whole) = (String::new(), true, answers, 0);
    for kind in asked {
        let (mine, rest) = left.split_at(kind.texts.len());
        left = rest;
        if mine.iter().any(|answer| answer["unknown"] == true) {
            out.push_str(&format!("{}: not asked: the older app has nothing under this name\n", kind.name));
            continue;
        }
        let back: Vec<Option<String>> = mine.iter().map(|a| a["text"].as_str().map(str::to_string)).collect();
        let told = told(&kind.texts, &back);
        if told == Told::default() {
            whole += 1;
            continue;
        }
        if told.refused > 0 {
            out.push_str(&format!("{}: REFUSED, {} of {}\n", kind.name, told.refused, back.len()));
            if told.refused < back.len() {
                out.extend(told.alone.iter().map(|what| format!("    only in what was refused: {what}\n")));
            }
        }
        for (what, keys) in [("CHANGED", &told.changed), ("LOST some of", &told.lost), ("drops", &told.dropped)] {
            out.extend(keys.iter().map(|key| format!("{}: {what} {key}\n", kind.name)));
        }
        good &= told.refused == 0 && told.changed.is_empty() && told.lost.is_empty();
    }
    out.push_str(&format!("{} kinds, {count} documents: {whole} kinds came back whole.\n", asked.len()));
    Ok((out, good))
}

/// Runs `command`, whose words go where this command's do.
fn run_in(command: &mut Command) -> Result<(), String> {
    let status = command.status().map_err(|e| format!("{command:?}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{command:?}: {status}")) }
}

/// What `git` says in `root`, asked `args`; none when it fails.
fn git(root: &Path, args: &[&str]) -> Result<Option<String>, String> {
    let out = Command::new("git").arg("-C").arg(root).args(args).output().map_err(|e| format!("git: {e}"))?;
    let said = || neue_core::kotlin::trim(&String::from_utf8_lossy(&out.stdout)).to_string();
    Ok(out.status.success().then(said))
}

/// The tree of the commit `release` names in the repository at `root`, under `folder`: made the first time it is asked, and
/// again when the making was cut short.
fn tree_of(root: &Path, release: &str, folder: &Path) -> Result<PathBuf, String> {
    let named = format!("{release}^{{commit}}");
    let commit = git(root, &["rev-parse", "--verify", "--end-of-options", &named])?
        .ok_or_else(|| format!("{release} is no tag or commit here"))?;
    // Beside the tree once all of it is there: a folder alone may be what a full disk left.
    let (tree, whole) = (folder.join(&commit), folder.join(format!("{commit}.whole")));
    if !(tree.is_dir() && whole.is_file()) {
        let io = |e: std::io::Error| format!("{}: {e}", tree.display());
        if tree.exists() {
            fs::remove_dir_all(&tree).map_err(io)?;
        }
        // Forced twice: the place may still be a tree's of git's, and locked, though nothing is there.
        let add = ["worktree", "add", "--detach", "--force", "--force"];
        run_in(Command::new("git").arg("-C").arg(root).args(add).arg(&tree).arg(&commit))?;
        fs::write(&whole, "").map_err(io)?;
    }
    Ok(tree)
}

/// Has `tree` hold the Kotlin runner at `at`: its own when its commit has one, since `mine` may know kinds of document it does
/// not, and else `mine` as it is now, whatever an earlier run left there.
fn lend(tree: &Path, at: &Path, mine: &Path) -> Result<(), String> {
    let its = tree.join(at);
    let words = at.to_string_lossy();
    if git(tree, &["ls-files", "--error-unmatch", "--", &words])?.is_some() {
        return Ok(());
    }
    let made = its.parent().map_or(Ok(()), fs::create_dir_all);
    made.and_then(|()| fs::copy(mine, &its)).map(|_| ()).map_err(|e| format!("{}: {e}", its.display()))
}

/// The apps in `tree` that can answer, each with what has it answer what is in `folder`.
fn apps(tree: &Path, folder: &Path) -> Result<Vec<(&'static str, Command)>, String> {
    let mut out = Vec::new();
    if tree.join("rust/crates/xtask/src/older.rs").is_file() {
        let mut cargo = Command::new("cargo");
        cargo
            .current_dir(tree.join("rust"))
            .args(["run", "--locked", "-q", "-p", "xtask", "--", "older", "--answer"])
            .arg(folder)
            .env("CARGO_TARGET_DIR", folder.join("target"));
        out.push(("Rust", cargo));
    }
    let tests = "app/core/src/jvmTest/kotlin";
    if tree.join(tests).is_dir() {
        let at = Path::new(tests).join(RUNNER);
        lend(tree, &at, &repository().join(&at))?;
        let mut gradle = Command::new("./gradlew");
        gradle
            .current_dir(tree.join("app"))
            .args(["-q", ":core:jvmTest", "--tests", "*OlderReadsTest", "--rerun"])
            .env("NEUE_OLDER", folder);
        out.push(("Kotlin", gradle));
    }
    Ok(out)
}

/// `cargo xtask older <tag or commit> | --answer <folder>`.
pub fn run(args: &[String]) -> Result<(), String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let release = match args[..] {
        ["--answer", folder] => return answer(Path::new(folder)),
        [release] if !release.starts_with('-') => release,
        _ => return Err("cargo xtask older <tag or commit>".to_string()),
    };
    let folder = repository().join("rust/target/older");
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let folder: PathBuf = fs::canonicalize(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let asked = ask(&folder)?;
    let tree = tree_of(&repository(), release, &folder)?;
    let apps = apps(&tree, &folder)?;
    if apps.is_empty() {
        return Err(format!("{release} holds no app that can be asked: a Rust one has to have this command itself"));
    }
    let answered = folder.join(ANSWERED);
    let mut wrong = Vec::new();
    for (app, mut command) in apps {
        // What another app answered is not this one's answer.
        if answered.exists() {
            fs::remove_file(&answered).map_err(|e| format!("{}: {e}", answered.display()))?;
        }
        run_in(&mut command)?;
        let (said, good) = report(&asked, &list(&answered)?)?;
        println!("The {app} app of {release}\n{said}");
        if !good {
            wrong.push(app);
        }
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("not everything this build writes is taken by {release}: its {} app", wrong.join(" app and its ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A kind of file added to `files` has to be asked about here.
    #[test]
    fn every_kind_of_file_is_asked_about() {
        let here: Vec<&str> = FILES.iter().map(|(name, _)| *name).collect();
        assert_eq!(files::kinds().collect::<Vec<_>>(), here);
    }

    /// Every field of every document is set to something this build reads and writes again, but for those that say why not.
    #[test]
    fn every_field_is_set_to_something() {
        let kinds = asked().expect("the documents");
        assert_eq!(kinds.len(), FILES.len() + OTHERS.len());
    }

    #[test]
    fn what_came_back_is_told_from_what_was_there() {
        let there = [r#"{"a":1,"b":"x","c":[{"k":"p"},{"k":"q"}]}"#, r#"{"a":2}"#].map(str::to_string);
        assert_eq!(told(&there, &there.clone().map(Some)), Told::default());
        assert_eq!(told(&there, &[Some("[]".to_string()), Some("{}".to_string())]).refused, 2, "an empty one is none");
        let back = [Some(r#"{"a":3,"c":[{"k":"p"}]}"#.to_string()), None];
        let found = told(&there, &back);
        assert_eq!(found.refused, 1);
        assert_eq!(found.alone, ["a: 2"]);
        assert_eq!(found.changed, ["a: 1 is 3"]);
        assert_eq!(found.lost, [r#"c.k: "q""#]);
        assert_eq!(found.dropped, ["b"]);
    }

    /// A repository of two files, and its one commit.
    fn small(folder: &Path) -> PathBuf {
        let root = folder.join("root");
        fs::create_dir_all(&root).expect("a folder");
        for name in ["a", "own"] {
            fs::write(root.join(name), "the commit's").expect("written");
        }
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
        for args in [&["init", "-q"][..], &["add", "."], &[&who[..], &["commit", "-qm", "one"]].concat()] {
            git(&root, args).expect("git runs").expect("git does it");
        }
        root
    }

    #[test]
    fn a_tree_cut_short_is_made_again_and_a_whole_one_is_kept() {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let root = small(folder.path());
        let tree = tree_of(&root, "HEAD", folder.path()).expect("a tree");
        fs::write(tree.join("built"), "").expect("written");
        assert_eq!(tree_of(&root, "HEAD", folder.path()).expect("the same"), tree);
        assert!(tree.join("built").is_file(), "a whole tree is not made twice");
        // What a full disk leaves: the folder, some of its files, and nobody to say it was finished.
        fs::remove_file(tree.join("a")).expect("gone");
        fs::remove_file(folder.path().join(format!("{}.whole", tree.file_name().expect("a name").display())))
            .expect("gone");
        tree_of(&root, "HEAD", folder.path()).expect("made again");
        assert!(tree.join("a").is_file(), "all of it is there");
        assert!(tree_of(&root, "nothing", folder.path()).is_err());
    }

    #[test]
    fn the_runner_lent_is_the_one_of_today_and_a_commit_s_own_is_left() {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let root = small(folder.path());
        let mine = folder.path().join("mine");
        for today in ["first", "second"] {
            fs::write(&mine, today).expect("written");
            lend(&root, Path::new("in/lent"), &mine).expect("lent");
            assert_eq!(fs::read_to_string(root.join("in/lent")).expect("read"), today);
            lend(&root, Path::new("own"), &mine).expect("its own");
            assert_eq!(fs::read_to_string(root.join("own")).expect("read"), "the commit's");
        }
    }
}
