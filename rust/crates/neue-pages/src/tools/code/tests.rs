//! A deck's library of code on this device (`CodeLibraryTest.kt`): a package is let in here, by its file's hash, and by no
//! record that came with it; a changed letter puts it out again; one that never ends is stopped and said.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use neue_core::ai::code::admission::{self, Admission, Gate, Ran, SAME_MODEL};
use neue_core::ai::code::code_critic::{self, Verdict};
use neue_core::ai::code::code_package::{self, CodeManifest, CodePackage};
use neue_core::ai::code::{code_mounts, code_reading, code_tools};
use neue_core::ai::evidence::evidence;
use neue_core::ai::evidence::ledger::{self, Status};
use neue_core::ai::helping::Ending;
use neue_core::kotlinx::Map;
use neue_core::model::card::Card;
use neue_core::model::deck::DeckEntry;
use neue_core::world::world_api::WorldHost;
use neue_profile::DataRoot;

use super::library::{Library, Proposed, Shelf};
use super::sandboxed;

const DECK: &str = "deck1";
const MAIN: &str = "
function choose(n, k) { if (k < 0 || k > n) return 0; var r = 1; for (var i = 1; i <= k; i++) { r = r * (n - k + i) / i; } return r; }
function main(args, ygo) {
  if (args.forever) { var x = 0; while (true) { x = x + 1; } }
  var none = choose(37, 5) / choose(40, 5);
  return { lines: ['at least one: ' + (1 - none)], answer: 1 - none };
}
";
const TESTS: &str = "
ygo.test.case('agrees with the app', function () { ygo.test.near(main({}, ygo).answer, ygo.atLeast(40, 3, 5, 1), 1e-9); });
ygo.test.case('a share', function () { var a = main({}, ygo).answer; ygo.test.eq(a > 0 && a < 1, true); });
ygo.test.case('choose', function () { ygo.test.eq(choose(5, 2), ygo.comb(5, 2)); ygo.test.eq(choose(3, 5), 0); ygo.test.eq(choose(4, 0), 1); });
";

struct NoApp;

impl WorldHost for NoApp {
    fn card_by_id(&self, _: i32) -> Option<&Card> {
        None
    }
    fn card_named(&self, _: &str) -> Option<&Card> {
        None
    }
    fn search(&self, _: &str, _: i32) -> Vec<&Card> {
        Vec::new()
    }
    fn deck(&self, _: Option<&str>) -> Option<DeckEntry> {
        None
    }
    fn decks(&self) -> Vec<DeckEntry> {
        Vec::new()
    }
}

/// A device: its files, and the critic it asks.
struct Bench {
    _folder: tempfile::TempDir,
    root: DataRoot,
    shelf: Shelf,
    ok: Cell<bool>,
    model: RefCell<String>,
    asked: Cell<u32>,
    stopped: Cell<bool>,
}

impl Bench {
    fn new() -> Self {
        let folder = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&folder.path().join("data")).expect("a data folder");
        Bench {
            shelf: Shelf::new(root.clone()),
            root,
            _folder: folder,
            ok: Cell::new(true),
            model: RefCell::new("a-critic".to_string()),
            asked: Cell::new(0),
            stopped: Cell::new(false),
        }
    }

    fn with<R>(&self, does: impl FnOnce(&Library<'_>) -> R) -> R {
        let host: neue_script::Host = Arc::new(NoApp);
        let never = Ending::default();
        does(&Library {
            files: &self.shelf,
            run_js: &|code, ms| -> Ran { sandboxed(&host, code, ms, &never) },
            stopped: &|| self.stopped.get(),
            phone: false,
            now: &crate::library::now,
            critic: &|_, _| {
                self.asked.set(self.asked.get() + 1);
                let gate = if self.ok.get() {
                    Gate { name: code_critic::GATE.to_string(), ok: true, words: String::new() }
                } else {
                    code_critic::closed("no connection")
                };
                Verdict { gate, model: self.model.borrow().clone() }
            },
            run_ms: 1_500,
            gate_ms: 1_500,
        })
    }

    fn propose(&self, name: &str, kind: &str, main: &str, tests: &str, author: &str) -> super::Answer {
        let of = Proposed {
            name: name.into(),
            kind: kind.into(),
            summary: "the chance of a card".into(),
            main: main.into(),
            tests: tests.into(),
            example: String::new(),
            author: author.into(),
        };
        self.with(|l| l.propose(DECK, of)).expect("written")
    }

    fn put(&self, path: &str, text: &str) {
        self.shelf.write(path, text).expect("written");
    }

    /// A package as a sync brings it: its file, saying it was let in where it came from, and the manifest naming it.
    fn arrived(&self, name: &str, main: &str, tests: &str) -> String {
        let p = CodePackage {
            admitted: Some(passed()),
            ..code_package::read(Some(&format!(
                r#"{{"name":"{name}","version":1,"kind":"instrument","summary":"x","main":"","tests":""}}"#
            )))
            .expect("one")
        };
        let text =
            code_package::write(&CodePackage { main: main.into(), tests: tests.into(), ..p }).expect("it writes");
        self.put(&code_package::version(DECK, name, 1), &text);
        let manifest = CodeManifest { in_use: Map(vec![(name.to_string(), 1)]) };
        self.put(&code_package::manifest(DECK), &code_package::write_manifest(&manifest));
        text
    }

    fn here(&self, name: &str) -> bool {
        self.shelf
            .read(&code_package::version(DECK, name, 1))
            .is_some_and(|text| self.with(|l| l.admitted(DECK, &text)).is_some())
    }
}

fn passed() -> Admission {
    code_tools::read_admitted(Some(r#"{"x":{"gates":[{"name":"tests pass twice","ok":true,"words":""}]}}"#))
        .0
        .remove(0)
        .1
}

#[test]
fn a_proposed_package_is_let_in_here_and_runs() {
    let b = Bench::new();
    let said = b.propose("odds", "instrument", MAIN, TESTS, "");
    assert!(!said.is_error, "{}", said.content);
    let ran = b.with(|l| l.run(DECK, "odds", "{}"));
    assert!(!ran.is_error && ran.content.contains("Answer: 0.33"), "{}", ran.content);
    // A second is a version of its own, and the first is as it was.
    let first = b.shelf.read(&code_package::version(DECK, "odds", 1));
    b.propose("odds", "instrument", MAIN, TESTS, "");
    assert_eq!(b.with(|l| l.newest(DECK, "odds")), 2);
    assert_eq!(b.shelf.read(&code_package::version(DECK, "odds", 1)), first);
}

#[test]
fn being_let_in_is_this_devices_own_by_the_files_hash() {
    let b = Bench::new();
    let text = b.arrived("odds", MAIN, TESTS);
    // A record for another file, and what the file says of itself, let nothing in.
    let other = Map(vec![(code_tools::hash(&format!("{text} ")), passed())]);
    b.put(&code_tools::admitted_path(DECK), &code_tools::write_admitted(&other).expect("it writes"));
    assert!(!b.here("odds"));
    // Running only reads: it is refused, and no critic is asked.
    let refused = b.with(|l| l.run(DECK, "odds", "{}"));
    assert!(refused.is_error && refused.content.contains("code_admit"), "{}", refused.content);
    assert_eq!((b.here("odds"), b.asked.get()), (false, 0));
    let said = b.with(|l| l.admit_in_use(DECK, "odds")).expect("written");
    assert!(!said.is_error, "{}", said.content);
    assert_eq!((b.here("odds"), b.asked.get()), (true, 1));
    assert!(!b.with(|l| l.run(DECK, "odds", "{}")).is_error);
    // A letter of its file changed: out again.
    b.put(&code_package::version(DECK, "odds", 1), &text.replace("var none", "var  none"));
    assert!(!b.here("odds") && b.with(|l| l.run(DECK, "odds", "{}")).is_error);
}

#[test]
fn a_main_that_never_ends_is_stopped_and_said() {
    let b = Bench::new();
    b.arrived(
        "spin",
        "function main(args, ygo) { while (true) {} }",
        "ygo.test.case('t', function () { main({}, ygo); });",
    );
    let before = b.with(|l| l.admit_in_use(DECK, "spin")).expect("written");
    assert!(before.is_error && before.content.contains("not admitted"), "{}", before.content);
    assert!(!b.here("spin"));
    assert!(!b.propose("odds", "instrument", MAIN, TESTS, "").is_error);
    let after = b.with(|l| l.run(DECK, "odds", r#"{"forever": true}"#));
    assert!(after.is_error && after.content.contains("was stopped by the World's limits"), "{}", after.content);
}

/// The chance of one of three in six cards, said to be of five, held to nothing by its tests.
const WRONG: &str = "
function choose(n, k) { if (k < 0 || k > n) return 0; var r = 1; for (var i = 1; i <= k; i++) { r = r * (n - k + i) / i; } return r; }
function main(args, ygo) { var none = choose(37, 6) / choose(40, 6); return { lines: ['at least one in five: ' + (1 - none)], answer: 1 - none }; }
";
const WRONG_TESTS: &str = "
ygo.test.case('the same again', function () { ygo.test.near(main({}, ygo).answer, 0.394331983805668, 1e-9); });
ygo.test.case('a share', function () { var a = main({}, ygo).answer; ygo.test.eq(a > 0 && a < 1, true); });
ygo.test.case('choose', function () { ygo.test.eq(choose(5, 2), ygo.comb(5, 2)); ygo.test.eq(choose(3, 5), 0); ygo.test.eq(choose(4, 0), 1); });
";

#[test]
fn a_wrong_number_is_not_let_in_on_words_for_an_example_and_one_that_was_is_judged_again() {
    let b = Bench::new();
    let of = Proposed {
        name: "odds".into(),
        kind: "instrument".into(),
        summary: "one of three in five cards".into(),
        main: WRONG.into(),
        tests: WRONG_TESTS.into(),
        example: "five cards".into(),
        author: String::new(),
    };
    let said = b.with(|l| l.propose(DECK, of)).expect("written");
    let why = "Failed: its example runs: it failed on its example arguments: they are not JSON";
    assert!(said.is_error && said.content.contains(why), "{}", said.content);
    assert_eq!(b.asked.get(), 0);
    // As a build before this gate let it in, with a number it proved.
    let text = b.arrived("odds", WRONG, WRONG_TESTS);
    let gate = |name: &str, words: &str| Gate { name: name.to_string(), ok: true, words: words.to_string() };
    let gates = vec![
        gate("tests catch mutants", ""),
        gate("checked a second way", "its answer is not a number"),
        gate("its output decodes", ""),
        gate(code_critic::GATE, ""),
    ];
    let before = Map(vec![(code_tools::hash(&text), Admission { gates, ..passed() })]);
    b.put(&code_tools::admitted_path(DECK), &code_tools::write_admitted(&before).expect("it writes"));
    let code = format!("odds@1#{}", code_mounts::short(&text));
    let proven = format!(
        r#"[{{"entry":"39% in five.","proofs":[{{"tool":"code_run","input":"{{}}","excerpt":"39%","at":1,"code":"{code}"}}],"status":"CHECKED"}}]"#
    );
    b.put(&ledger::path(DECK), &proven);
    assert!(!b.here("odds"));
    assert!(b.with(|l| l.run(DECK, "odds", "{}")).content.contains("code_admit"));
    let again = b.with(|l| l.admit_in_use(DECK, "odds")).expect("judged");
    assert!(again.is_error && again.content.contains("checked a second way"), "{}", again.content);
    let ledger = ledger::read(b.shelf.read(&ledger::path(DECK)).as_deref());
    assert_eq!(ledger[0].status, Status::Stale, "and what it proved is proved no longer");
}

/// It answers its example with no number, and a wrong one for other arguments: every gate passes, and none saw it.
#[test]
fn a_number_nothing_checked_is_said_to_be_and_proves_nothing() {
    let b = Bench::new();
    let shy = WRONG.replace(
        "var none",
        "if (args.as) return { lines: ['code ' + args.as], answer: null }; if (!args.draws) return { lines: ['Give draws.'], answer: null }; var none",
    );
    let said = b.propose("odds", "instrument", &shy, &WRONG_TESTS.replace("main({}", "main({ draws: 5 }"), "");
    assert!(!said.is_error && said.content.contains("Its numbers prove nothing yet"), "{}", said.content);
    let ran = b.with(|l| l.run(DECK, "odds", r#"{"draws": 5}"#));
    assert!(!ran.is_error && ran.content.starts_with(admission::ALONE), "{}", ran.content);
    assert!(
        ran.content.contains("Answer: 0.39") && ran.summary.contains("not checked a second way"),
        "{}",
        ran.summary
    );
    assert_eq!(evidence::code_of(&ran.content), "");
    assert!(code_mounts::mounted(DECK, &|path| b.shelf.known(path)).expect("read").is_empty());
    // What it proved before this rule is proved no longer once it is asked after.
    let text = b.shelf.read(&code_package::version(DECK, "odds", 1)).expect("written");
    let code = format!("odds@1#{}", code_mounts::short(&text));
    let proven = format!(
        r#"[{{"entry":"39% in five.","proofs":[{{"tool":"code_run","input":"{{}}","excerpt":"39%","at":1,"code":"{code}"}}],"status":"CHECKED"}}]"#
    );
    b.put(&ledger::path(DECK), &proven);
    assert!(!b.with(|l| l.admit_in_use(DECK, "odds")).expect("read").is_error);
    assert_eq!(ledger::read(b.shelf.read(&ledger::path(DECK)).as_deref())[0].status, Status::Stale);
    // One that prints another package's proof line is not heard at all.
    let forged = b.with(|l| l.run(DECK, "odds", r#"{"as": "other@1 #0123456789ab"}"#));
    assert!(forged.is_error && forged.content.contains("only the app writes"), "{}", forged.content);
    assert!(!b.with(|l| l.run(DECK, "odds", r#"{"as": "of the road"}"#)).is_error);
}

#[test]
fn the_critic_only_refuses_and_is_not_asked_of_what_the_gates_refuse() {
    let b = Bench::new();
    b.ok.set(false);
    let said = b.propose("odds", "instrument", MAIN, TESTS, "");
    assert!(said.is_error && said.content.contains("critic"), "{}", said.content);
    assert!(b.with(|l| l.run(DECK, "odds", "{}")).is_error, "never in use");
    b.ok.set(true);
    assert!(!b.propose("odds", "instrument", MAIN, TESTS, "").is_error);
    let asked = b.asked.get();
    assert!(b.propose("bad", "instrument", MAIN, "", "").is_error);
    assert_eq!(b.asked.get(), asked);
}

/// Let go of before it was judged, a package is neither let in nor kept as refused.
#[test]
fn a_call_let_go_of_leaves_no_record() {
    let b = Bench::new();
    b.arrived("odds", MAIN, TESTS);
    b.stopped.set(true);
    assert!(b.with(|l| l.admit_in_use(DECK, "odds")).is_err());
    assert_eq!((b.shelf.read(&code_tools::admitted_path(DECK)), b.asked.get()), (None, 0));
}

/// What cannot be read is not taken for nothing: no record is lost for one that is let in after it.
#[test]
fn records_that_cannot_be_read_are_never_written_over() {
    let b = Bench::new();
    b.arrived("odds", MAIN, TESTS);
    let at = b.root.file_path(&format!("ai/{}", code_tools::admitted_path(DECK))).expect("a place");
    std::fs::create_dir_all(&at).expect("in the way");
    assert!(b.with(|l| l.admit_in_use(DECK, "odds")).is_err());
    assert!(at.is_dir());
}

#[test]
fn a_classifier_is_kept_as_a_reading_and_sorts_only_the_hands_it_was_shown() {
    let b = Bench::new();
    let sorts = "function main(args, ygo) { var out = { nobody: 'engine' }; for (var k in (args.hands || { a: [1] })) out[k] = args.hands && args.hands[k].length > 1 ? 'engine' : 'brick'; return { lines: [], answer: out }; }";
    let tests = "ygo.test.case('brick', function () { ygo.test.eq(main({}, ygo).answer.a, 'brick'); ygo.test.eq(ygo.comb(3, 1), 3); ygo.test.eq(main({ hands: { b: [1, 2] } }, ygo).answer.b, 'engine'); });";
    let said = b.propose("opener", "classifier", sorts, tests, "");
    assert!(!said.is_error, "{}", said.content);
    let r = b.with(|l| l.ran(DECK, "opener", "{}", false)).expect("it ran");
    let kept = b.with(|l| l.reading(DECK, &r)).expect("written");
    assert!(!kept.is_error, "{}", kept.content);
    let kept = code_reading::read(b.shelf.read(&code_reading::path(DECK, "opener")).as_deref()).expect("a reading");
    assert!(kept.words().starts_with("Ai's code (opener@1)"), "{}", kept.words());
    assert_eq!(super::classifiers(&b.root, DECK), ["opener"]);
    // One in use by another name than its file says, as a sync may bring, leaves that one's reading as it is (B718).
    let was = b.shelf.read(&code_reading::path(DECK, "opener"));
    let file = b.shelf.read(&code_package::version(DECK, "opener", 1)).expect("its file");
    b.put(&code_package::version(DECK, "closer", 1), &file.replace("the chance of a card", "another"));
    let manifest = CodeManifest { in_use: Map(vec![("opener".to_string(), 1), ("closer".to_string(), 1)]) };
    b.put(&code_package::manifest(DECK), &code_package::write_manifest(&manifest));
    assert!(!b.with(|l| l.admit_in_use(DECK, "closer")).expect("judged").is_error);
    let r = b.with(|l| l.ran(DECK, "closer", "{}", false)).expect("it ran");
    assert!(!b.with(|l| l.reading(DECK, &r)).expect("written").is_error);
    assert_eq!(b.shelf.read(&code_reading::path(DECK, "opener")), was);
    let closer = code_reading::read(b.shelf.read(&code_reading::path(DECK, "closer")).as_deref()).expect("its own");
    assert_eq!(closer.name, "closer");
    let manifest = CodeManifest { in_use: Map(vec![("opener".to_string(), 1)]) };
    b.put(&code_package::manifest(DECK), &code_package::write_manifest(&manifest));
    let hands = [("one".to_string(), vec![1]), ("two".to_string(), vec![1, 2])];
    let sorted = b.with(|l| l.classify(DECK, "opener", &hands)).expect("sorted");
    assert_eq!(sorted, [("one".to_string(), "brick".to_string()), ("two".to_string(), "engine".to_string())]);
    // Another device's, never let in here, sorts nothing.
    b.put(&code_tools::admitted_path(DECK), "{}");
    assert!(super::classifiers(&b.root, DECK).is_empty() && b.with(|l| l.classify(DECK, "opener", &hands)).is_err());
}

#[test]
fn who_wrote_it_and_who_judged_it_are_kept_and_the_same_model_is_said() {
    let b = Bench::new();
    *b.model.borrow_mut() = "one".to_string();
    let apart = b.propose("odds", "instrument", MAIN, TESTS, "two");
    assert!(!apart.is_error && !apart.content.contains(SAME_MODEL), "{}", apart.content);
    let same = b.propose("odds", "instrument", MAIN, TESTS, "one");
    assert!(same.content.contains(SAME_MODEL) && same.summary.contains(SAME_MODEL), "{}", same.content);
}

/// A number proved by a version that left use is no longer a proof.
#[test]
fn a_new_version_makes_the_old_ones_numbers_stale() {
    let b = Bench::new();
    b.propose("odds", "instrument", MAIN, TESTS, "");
    let code = code_mounts::mounted(DECK, &|path| b.shelf.known(path)).expect("read").remove(0);
    let proven = format!(
        r#"[{{"entry":"One in three.","proofs":[{{"tool":"code_run","input":"{{}}","excerpt":"33%","at":1,"code":"{code}"}}],"status":"CHECKED"}}]"#
    );
    b.put(&ledger::path(DECK), &proven);
    b.with(|l| l.restale(DECK)).expect("read");
    let status = |b: &Bench| ledger::read(b.shelf.read(&ledger::path(DECK)).as_deref())[0].status;
    assert_eq!(status(&b), Status::Checked);
    b.propose("odds", "instrument", MAIN, TESTS, "");
    assert_eq!(status(&b), Status::Stale);
}

/// A file whose very path is refused for a moment is there: it is not taken for none, and nothing is written over it (B1422).
#[test]
fn a_file_nothing_can_be_said_of_is_not_written_over() {
    let bench = Bench::new();
    bench.shelf.write("brain/a/one.json", "kept").expect("written");
    bench.root.refuse_place("ai/brain/a/one.json", true);
    assert!(bench.shelf.known("brain/a/one.json").is_err());
    bench.root.refuse_place("ai/brain/a/one.json", false);
    bench.shelf.write("brain/a/one.json", "another").expect_err("it was not read");
    assert_eq!(bench.root.read("ai/brain/a/one.json").expect("there"), b"kept");
}
