//! A deck's library of Ai's own code (`CodeLibrary`, `AiCodeTools.kt`): versions never written over, run only where this device
//! admitted that exact file, by its hash. What came with the file, or was kept for another, never admits it here. The gates run
//! before it is let in, then a critic that can only refuse.
//!
//! All of it is on a thread of the call's own: a package runs up to its whole time.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};

use neue_core::ai::code::admission::{self, Admission, Ran};
use neue_core::ai::code::code_critic::{self, Verdict};
use neue_core::ai::code::code_package::{self, CodeManifest, CodePackage};
use neue_core::ai::code::{code_mounts, code_reading, code_tools, package_harness};
use neue_core::ai::evidence::{evidence, ledger};
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::kotlinx::Map;
use neue_profile::DataRoot;

use super::super::{Answer, files, units};

/// `RUN_MS`: one run of a package, the World's own limit.
pub(super) const RUN_MS: u64 = 30_000;
/// `GATE_MS`: one run of the gates'; the whole admission's budget is [`admission`]'s.
pub(super) const GATE_MS: u64 = 10_000;
/// `MAX_LINES`.
const MOST_LINES: usize = 60;
/// How much of an answer is shown.
const SHOWN: usize = 2_000;

/// `ADMITTING`: one writer of the admissions at a time: of two at once, neither loses the other's record.
static ADMITTING: Mutex<()> = Mutex::new(());

/// Ai's files (`AiFiles`), from a thread that is not the window's.
pub(super) struct Shelf {
    root: DataRoot,
    /// Those that were there and could not be read when they were last asked for.
    unread: RefCell<HashSet<String>>,
}

impl Shelf {
    pub fn new(root: DataRoot) -> Self {
        Self { root, unread: RefCell::default() }
    }

    fn at(path: &str) -> String {
        format!("{}/{path}", files::FOLDER)
    }

    /// `read(path)`: none where it is not there, and where it could not be read, which [`Self::write`] remembers.
    pub fn read(&self, path: &str) -> Option<String> {
        let text = self.root.read(&Self::at(path)).ok().map(|bytes| kotlin::decode_to_string(&bytes));
        let mut unread = self.unread.borrow_mut();
        if text.is_none() && self.root.size(&Self::at(path)).is_ok() {
            unread.insert(path.to_string());
        } else {
            unread.remove(path);
        }
        text
    }

    /// The same, and why where it is there and could not be read.
    pub fn known(&self, path: &str) -> Result<Option<String>, String> {
        let text = self.read(path);
        if self.unread.borrow().contains(path) { Err(files::unread(path)) } else { Ok(text) }
    }

    /// The files of a folder of the app's, by their names.
    pub fn names(&self, folder: &str) -> Vec<String> {
        self.root.list(folder).unwrap_or_default()
    }

    /// `write(path, text)`: never over one that was there and could not be read.
    pub fn write(&self, path: &str, text: &str) -> Result<(), String> {
        if self.unread.borrow().contains(path) {
            return Err(files::unread(path));
        }
        let at = Self::at(path);
        let folder = at.rsplit_once('/').map_or(files::FOLDER, |(folder, _)| folder);
        let written = self.root.create_dir(folder).and_then(|()| self.root.write(&at, text.as_bytes()));
        written.map_err(|why| why.to_string())
    }
}

/// `CodeLibrary`.
pub(super) struct Library<'l> {
    pub files: &'l Shelf,
    /// Runs code shut in, for at most so many milliseconds.
    pub run_js: &'l dyn Fn(&str, u64) -> Ran,
    /// Whether the call was let go of: what was not done then is not written.
    pub stopped: &'l dyn Fn() -> bool,
    pub phone: bool,
    pub now: &'l dyn Fn() -> i64,
    /// Asked once the gates have passed: it refuses, or lets stand what they let through.
    pub critic: &'l dyn Fn(&CodePackage, &Admission) -> Verdict,
    pub run_ms: u64,
    pub gate_ms: u64,
}

/// What a proposal says of a package.
#[derive(Debug, Clone, Default)]
pub(super) struct Proposed {
    pub name: String,
    pub kind: String,
    pub summary: String,
    pub main: String,
    pub tests: String,
    pub example: String,
    /// The model that wrote it.
    pub author: String,
}

/// `Ran`: a package's run.
#[derive(Debug)]
pub(super) struct Played {
    pub p: CodePackage,
    /// Its file, as proofs name it: "name@v#hash".
    pub code: String,
    pub answer: Option<Element>,
    pub words: String,
    /// Whether a number of it may prove anything.
    pub vouches: bool,
}

/// Said of a call that was let go of; nobody hears it.
const STOPPED: &str = "it was stopped";

/// `: why`, where there is a why.
fn because(words: &str) -> String {
    if kotlin::is_blank(words) { String::new() } else { format!(": {words}") }
}

/// Why a package was not let in on this device.
fn refused(named: &str, a: &Admission) -> String {
    let failed = a.gates.iter().find(|gate| !gate.ok);
    let (gate, words) = failed.map_or(("null", ""), |gate| (gate.name.as_str(), gate.words.as_str()));
    format!("{named} is not admitted on this device: {gate}{}.", because(words))
}

fn show(e: &Element) -> String {
    let text = json::to_text(e);
    if kotlin::length(&text) > SHOWN { format!("{}\u{2026}", units(&text, SHOWN)) } else { text }
}

impl Library<'_> {
    /// `newest(deck, name)`: the newest version written, 0 for none.
    pub fn newest(&self, deck: &str, name: &str) -> i32 {
        let mut version = 0;
        while self.files.read(&code_package::version(deck, name, version + 1)).is_some() {
            version += 1;
        }
        version
    }

    fn admissions(&self, deck: &str) -> Map<String, Admission> {
        code_tools::read_admitted(self.files.read(&code_tools::admitted_path(deck)).as_deref())
    }

    /// `admittedHere(deck, text)`: this device's own record for this exact file.
    pub fn admitted(&self, deck: &str, text: &str) -> Option<Admission> {
        code_tools::admitted_here(&self.admissions(deck), text).cloned()
    }

    fn manifest(&self, deck: &str) -> Option<CodeManifest> {
        code_package::read_manifest(self.files.read(&code_package::manifest(deck)).as_deref())
    }

    /// The gates here, then the critic when they passed; the record kept by the file's hash.
    fn admit(&self, deck: &str, p: &CodePackage, text: &str) -> Result<Admission, String> {
        let run = |code: &str| (self.run_js)(code, self.gate_ms);
        let gates = admission::admit(p, run, self.phone, (self.now)(), || (self.now)());
        if (self.stopped)() {
            return Err(STOPPED.to_string());
        }
        let a = if gates.passed() {
            code_critic::judged(&gates, &(self.critic)(p, &gates), &p.model)
        } else {
            Admission { author: p.model.clone(), ..gates }
        };
        if (self.stopped)() {
            return Err(STOPPED.to_string());
        }
        let _one = ADMITTING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut all = self.admissions(deck);
        let hash = code_tools::hash(text);
        match all.0.iter_mut().find(|(of, _)| *of == hash) {
            Some((_, record)) => *record = a.clone(),
            None => all.0.push((hash, a.clone())),
        }
        self.files.write(&code_tools::admitted_path(deck), &code_tools::write_admitted(&all)?)?;
        Ok(a)
    }

    /// `propose(…)`: a new version written, judged, and in use once it is let in.
    pub fn propose(&self, deck: &str, of: Proposed) -> Result<Answer, String> {
        if kotlin::is_blank(&of.main) {
            return Ok(Answer::fail("The file is empty: main(args, ygo) is what a package is."));
        }
        let example = if kotlin::is_blank(&of.example) { "{}".to_string() } else { of.example };
        let mut p = CodePackage {
            name: of.name,
            version: 0,
            kind: of.kind,
            summary: of.summary,
            main: of.main,
            tests: of.tests,
            example,
            deck_print: String::new(),
            library: String::new(),
            admitted: None,
            parent: None,
            why: String::new(),
            by: "ai".to_string(),
            model: of.author,
            at: 0,
        };
        // Never let in past a critic that read only part of it.
        if let Some(why) = code_critic::too_long(&p) {
            return Ok(Answer::fail(format!("Not written: {why}. Split it into packages.")));
        }
        p.version = self.newest(deck, &p.name) + 1;
        p.parent = Some(p.version - 1).filter(|before| *before > 0);
        p.at = (self.now)();
        if let Some(why) = code_package::refusal(&p, |path| self.files.read(path).is_some(), deck) {
            return Ok(Answer::fail(why));
        }
        let text = code_package::write(&p)?;
        self.files.write(&code_package::version(deck, &p.name, p.version), &text)?;
        let a = self.admit(deck, &p, &text)?;
        let named = format!("{}@{}", p.name, p.version);
        let said = judged(&a);
        if !a.passed() {
            let words = format!("{named} written, not admitted:\n{said}\nFix it and propose again (a new version).");
            return Ok(Answer { is_error: true, ..Answer::ok(words, format!("{named} not admitted")) });
        }
        let Some(mut manifest) = self.manifest(deck) else {
            let why = format!("The library's manifest could not be read; {named} was admitted but is not in use.");
            return Ok(Answer::fail(why));
        };
        match manifest.in_use.0.iter_mut().find(|(name, _)| *name == p.name) {
            Some((_, version)) => *version = p.version,
            None => manifest.in_use.0.push((p.name.clone(), p.version)),
        }
        self.files.write(&code_package::manifest(deck), &code_package::write_manifest(&manifest))?;
        self.restale(deck)?;
        let same = a.same_model_words();
        let alone = if admission::vouches(&a) {
            ""
        } else {
            "\nIts numbers prove nothing yet: that takes an example it answers with a number, and a test that holds that \
             number to the app's own maths."
        };
        Ok(Answer::ok(format!("{named} admitted and in use{same}:\n{said}{alone}"), format!("{named} admitted{same}")))
    }

    /// `inUse(deck, name)`: its version, its file and what is in it.
    fn in_use(&self, deck: &str, name: &str) -> Result<(String, CodePackage), String> {
        let manifest = self.manifest(deck).ok_or("The library's manifest could not be read.")?;
        let version = manifest.in_use.0.iter().find(|(of, _)| of == name).map(|(_, version)| *version);
        let version =
            version.ok_or_else(|| format!("No package {name} is in use for this deck: code_list lists them."))?;
        let text = self.files.read(&code_package::version(deck, name, version)).ok_or_else(|| {
            format!("{name}@{version} is named in use but its file is missing here (not synced yet?).")
        })?;
        let p = code_package::read(Some(&text)).ok_or_else(|| format!("{name}@{version} could not be read."))?;
        // What is in use is said by the manifest and the file's own name, whatever the file says of itself.
        Ok((text, CodePackage { version, name: name.to_string(), ..p }))
    }

    /// `admitInUse(deck, name)`: the gates and the critic here, once for a file.
    pub fn admit_in_use(&self, deck: &str, name: &str) -> Result<Answer, String> {
        let (text, p) = match self.in_use(deck, name) {
            Ok(found) => found,
            Err(why) => return Ok(Answer::fail(why)),
        };
        let named = format!("{name}@{}", p.version);
        let short = format!("{named} admitted");
        if let Some(a) = self.admitted(deck, &text) {
            // What a package proved that vouches for nothing now (`admission::vouches`) is proved no longer.
            self.restale(deck)?;
            let words = format!("{named} is already admitted on this device{}.", a.same_model_words());
            return Ok(Answer::ok(words, short));
        }
        let a = self.admit(deck, &p, &text)?;
        if !a.passed() {
            // One let in before may be refused now (`admission::on_nothing`): what it proved is proved no longer.
            self.restale(deck)?;
            return Ok(Answer::fail(refused(&named, &a)));
        }
        Ok(Answer::ok(format!("{named} admitted on this device{}.", a.same_model_words()), short))
    }

    /// `ran(deck, name, args, admitting)`: the package in use run on `args`, only where it is admitted here. Running is a
    /// reading call, so it never runs the gates or spends a critic's turn, but for `admitting`: a crew starting an agent
    /// package, which is itself a write.
    pub fn ran(&self, deck: &str, name: &str, args: &str, admitting: bool) -> Result<Played, String> {
        let (text, p) = self.in_use(deck, name)?;
        let named = format!("{name}@{}", p.version);
        if self.admitted(deck, &text).is_none() {
            if !admitting {
                return Err(format!(
                    "{named} is not admitted on this device: code_admit admits it (the gates here, then a critic)."
                ));
            }
            let a = self.admit(deck, &p, &text)?;
            if !a.passed() {
                return Err(refused(&named, &a));
            }
        }
        let args = if kotlin::is_blank(args) { "{}" } else { args };
        let out = (self.run_js)(&package_harness::run(&p.main, args, package_harness::SEED), self.run_ms);
        if out.timed_out {
            let why = out.err.strip_prefix("Stopped: ").unwrap_or(&out.err);
            let why =
                if kotlin::is_blank(why) { format!("past {} seconds", self.run_ms / 1000) } else { why.to_string() };
            return Err(format!(
                "{named} was stopped by the World's limits \u{2014} {why} Nothing it computed is kept."
            ));
        }
        if !out.err.is_empty() {
            return Err(format!("{named} failed: {}", units(&out.err, 800)));
        }
        let o = out.data.as_ref().and_then(Element::as_object);
        let lines: Vec<&str> = match o.and_then(|o| o.get("lines")) {
            Some(Element::Array(all)) => all.iter().filter_map(Element::content).collect(),
            _ => Vec::new(),
        };
        let answer = o.and_then(|o| o.get("answer")).cloned();
        // The package as it ran, by its file's hash: what a number written from this answer is proved by. No such line where
        // nothing checked its number, which is said instead.
        let vouches = code_tools::vouches_here(&self.admissions(deck), &text);
        let proof = if vouches {
            evidence::code_line(name, p.version, &code_tools::hash(&text))
        } else {
            admission::ALONE.to_string()
        };
        let mut words = format!("{proof}\n{named}");
        if !lines.is_empty() {
            words += ":\n";
            words += &lines[..lines.len().min(MOST_LINES)].join("\n");
        }
        if lines.len() > MOST_LINES {
            words += &format!("\n({} more lines)", lines.len() - MOST_LINES);
        }
        words += "\nAnswer: ";
        words += &answer.as_ref().map_or_else(|| "none".to_string(), show);
        // Its lines are its own: one that reads as the app's proof line would vouch in another package's name.
        if !vouches && !evidence::code_of(&words).is_empty() {
            return Err(format!(
                "{named} printed a line only the app writes, one that names a package as proof. Nothing it computed is kept."
            ));
        }
        Ok(Played { code: format!("{named}#{}", code_mounts::short(&text)), p, answer, words, vouches })
    }

    /// `run(deck, name, args)`.
    pub fn run(&self, deck: &str, name: &str, args: &str) -> Answer {
        match self.ran(deck, name, args, false) {
            Ok(r) => {
                let alone = if r.vouches { "" } else { ": not checked a second way" };
                Answer::ok(r.words, format!("Ran {}@{}{alone}", r.p.name, r.p.version))
            }
            Err(why) => Answer::fail(why),
        }
    }

    /// `reading(deck, name, args)`: a classifier's run kept as a reading of its own, which the event's odds never read.
    pub fn reading(&self, deck: &str, r: &Played) -> Result<Answer, String> {
        let kept = r.answer.as_ref().and_then(Element::as_object);
        let Some(reading) = kept.and_then(|classes| code_reading::of(&r.p, &r.code, classes, (self.now)())) else {
            return Ok(Answer::fail(format!("{}'s answer is not hands to class names.", r.p.name)));
        };
        self.files.write(&code_reading::path(deck, &r.p.name), &code_reading::write(&reading))?;
        let words = format!(
            "Kept as a reading of its own, shown on Prep: {} It is never part of the event's odds.",
            reading.words()
        );
        Ok(Answer::ok(words, format!("Kept {}'s reading", r.p.name)))
    }

    /// `restale(deck)`: the numbers of packages no longer in use made stale in the deck's ledger.
    pub fn restale(&self, deck: &str) -> Result<(), String> {
        restale(self.files, deck)
    }

    /// `classify(deck, name, hands)`: each hand's class by its key; one it did not answer has none.
    pub fn classify(&self, deck: &str, name: &str, hands: &[(String, Vec<i32>)]) -> Result<Classes, String> {
        let mut shown = Object::default();
        for (key, cards) in hands {
            shown.put(key, Element::Array(cards.iter().map(|card| Element::literal(card.to_string())).collect()));
        }
        let mut args = Object::default();
        args.put("hands", Element::Object(shown));
        let r = self.ran(deck, name, &json::to_text(&Element::Object(args)), false)?;
        if r.p.kind != "classifier" {
            return Err(format!("{} is a {}, not a classifier.", r.p.name, r.p.kind));
        }
        let Some(answer) = r.answer.as_ref().and_then(Element::as_object) else {
            return Err(format!("{}'s answer is not hands to class names.", r.p.name));
        };
        let class = |(key, value): (&str, &Element)| {
            let Element::Primitive { content, is_string: true } = value else { return None };
            hands.iter().any(|(of, _)| of == key).then(|| (key.to_string(), units(content, 40)))
        };
        Ok(answer.entries().filter_map(class).collect())
    }
}

/// Each hand's class, by its key.
pub(crate) type Classes = Vec<(String, String)>;

/// The numbers of packages no longer in use made stale in the deck's ledger.
pub(super) fn restale(files: &Shelf, deck: &str) -> Result<(), String> {
    let next = code_mounts::restaled(deck, &|path| files.known(path))?;
    next.map_or(Ok(()), |next| files.write(&ledger::path(deck), &next))
}

/// `classifiers(deck)`: those in use and admitted here, by name.
pub(super) fn classifiers(files: &Shelf, deck: &str) -> Vec<String> {
    let manifest = code_package::read_manifest(files.read(&code_package::manifest(deck)).as_deref());
    let Some(manifest) = manifest else { return Vec::new() };
    let here = code_tools::read_admitted(files.read(&code_tools::admitted_path(deck)).as_deref());
    let is = |(name, version): &(String, i32)| {
        let text = files.read(&code_package::version(deck, name, *version))?;
        let classifies = code_package::read(Some(&text)).is_some_and(|p| p.kind == "classifier");
        (classifies && code_tools::admitted_here(&here, &text).is_some()).then(|| name.clone())
    };
    let mut all: Vec<String> = manifest.in_use.0.iter().filter_map(is).collect();
    all.sort_by(|a, b| kotlin::compare(a, b));
    all
}

/// What the gates and the critic came to, a line each.
fn judged(a: &Admission) -> String {
    let gate =
        |g: &admission::Gate| format!("{}{}{}", if g.ok { "Passed: " } else { "Failed: " }, g.name, because(&g.words));
    let mut said = a.gates.iter().map(gate).collect::<Vec<_>>().join("\n");
    if a.mutants > 0 {
        said += &format!("\nMutants caught: {} of {}", a.killed, a.mutants);
        if !a.survivors.is_empty() {
            said += "; missed: ";
            said += &a.survivors.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
        }
    }
    if !a.flags.is_empty() {
        said += "\nNoticed: ";
        said += &a.flags.join(", ");
    }
    said
}
