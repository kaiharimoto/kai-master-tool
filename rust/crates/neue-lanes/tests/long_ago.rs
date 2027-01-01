//! Duels as releases of long ago wrote them, opened here: `NEUE_LONG_AGO` names a folder `tools/rewrite/long-ago.py` filled, and
//! what this app makes of each `<n>.duel` goes beside it as `<n>.rust`, in the words `tools/rewrite/long-ago/LongAgoTest.kt` uses.
//! A few of each release's are kept in `fixtures/old/duels`, with the print of what Kotlin makes of each.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use neue_core::duel::ai::combo_recorder::{self, Reader};
use neue_core::duel::ai::combos::{self, ComboBook, Playing};
use neue_core::duel::effects::script_book::ScriptBook;
use neue_core::duel::house_rulings::HouseRulingBook;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelRecord, DuelTimeline};
use neue_core::duel::mapper::puzzle::map_puzzle;
use neue_core::duel::record::{duel_results, duel_scores};
use neue_core::duel::state::DuelState;
use neue_core::duel::text::words;
use neue_core::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use neue_core::kotlinx;
use neue_core::sync::sha256;

/// The made-up pool the Kotlin half deals from.
struct Pool;

impl DuelCatalog for Pool {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        if code <= 0 {
            return None;
        }
        if code >= 900_000_900 {
            let mut c = DuelCardInfo::new(&format!("Example Boss {}", code - 900_000_900), CardKind::ExtraMonster);
            c.link = code % 5 == 0;
            return Some(c);
        }
        let kind = match code % 7 {
            2 => CardKind::Spell,
            4 => CardKind::Trap,
            5 => CardKind::FieldSpell,
            _ => CardKind::Monster,
        };
        let mut c = DuelCardInfo::new(&format!("Example Card {}", code - 900_000_000), kind);
        c.pendulum = code % 11 == 0;
        Some(c)
    }
}

fn table(s: &DuelState) -> String {
    kotlinx::encode(s, &DuelCodec::JSON).expect("a table is written")
}

/// Where the opening ends: the first entry a player made.
fn opened(r: &DuelRecord) -> usize {
    r.entries.iter().position(|e| e.seat.is_some()).unwrap_or(0)
}

/// The player whose line is kept as a combo: whoever made the first move.
fn maker(r: &DuelRecord) -> Option<i32> {
    r.entries.get(opened(r)).and_then(|e| e.seat)
}

fn told(r: &DuelRecord) -> String {
    let line = DuelTimeline::new(r.header.clone(), r.entries.clone());
    let at = |n: usize| line.at(i32::try_from(n).expect("a short log")).expect("the log folds");
    let book = ScriptBook::empty();
    let mut out = String::new();
    writeln!(out, "{}", DuelCodec::encode(r).expect("a duel is written")).expect("text");
    writeln!(out, "{}", table(&DuelGame::of(r).expect("the duel opens").state)).expect("text");
    let (mut before, _) = at(0);
    writeln!(out, "0\t\t{}", table(&before)).expect("text");
    for (i, e) in r.entries.iter().enumerate() {
        let (after, refused) = at(i + 1);
        let place = i32::try_from(i).expect("a short log");
        let says = [None, Some(0), Some(1)]
            .map(|v| words::say(&before, &after, e, v, &Pool, &book).expect("the entry has words").replace('\n', " "));
        let struck = if refused.contains(&place) { "refused" } else { "" };
        writeln!(out, "{}\t{struck}\t{}\t{}", i + 1, table(&after), says.join("\t")).expect("text");
        before = after;
    }
    let from = opened(r);
    let (start, _) = at(from);
    let span: Vec<_> = r.entries[from..].iter().filter(|e| e.seat == maker(r)).take(25).cloned().collect();
    let steps =
        combo_recorder::steps(&start, &span, Reader { catalog: &Pool, seat: None, secret: 0 }).expect("the line reads");
    writeln!(out, "combo\t{}", serde_json::to_string(&steps).expect("text")).expect("text");
    out
}

fn plays(r: &DuelRecord, steps: &[String]) -> String {
    let start: Rc<DuelState> = DuelTimeline::new(r.header.clone(), r.entries.clone())
        .at(i32::try_from(opened(r)).expect("a short log"))
        .expect("the log folds")
        .0;
    let with = Playing { catalog: &Pool, secret: 0, shortcuts: None, guess: None, over: false };
    let run = combos::plan(&start, maker(r).unwrap_or(0), steps, with).expect("the combo plays");
    let mut out = String::new();
    for (words, actions) in &run.steps {
        let made: Vec<String> =
            actions.iter().map(|a| kotlinx::encode(a, &DuelCodec::JSON).expect("a move is written")).collect();
        writeln!(out, "{words}\t{}", made.join(";")).expect("text");
    }
    let stopped = run.stopped_at.map_or_else(|| "null".to_string(), |i| i.to_string());
    writeln!(out, "stopped {stopped} {}", run.problem.as_deref().unwrap_or("null")).expect("text");
    out
}

#[test]
fn duels_of_long_ago_are_read() {
    let Some(folder) = std::env::var_os("NEUE_LONG_AGO") else { return };
    let folder = Path::new(&folder);
    for f in fs::read_dir(folder).expect("the folder").map(|f| f.expect("a file").path()) {
        if f.extension().is_none_or(|e| e != "duel") {
            continue;
        }
        let text = fs::read_to_string(&f).expect("a duel");
        let Some(r) = DuelCodec::decode(&text) else {
            fs::write(f.with_extension("rust"), "unread\n").expect("written");
            fs::write(f.with_extension("plays-rust"), "unread\n").expect("written");
            continue;
        };
        fs::write(f.with_extension("rust"), told(&r)).expect("written");
        let steps: Vec<String> =
            serde_json::from_str(&fs::read_to_string(f.with_extension("combo")).expect("a combo")).expect("its words");
        fs::write(f.with_extension("plays-rust"), plays(&r, &steps)).expect("written");
    }
}

/// The files of a folder a release keeps under `duel/`, by name.
fn kept(folder: &Path, of: &str) -> Vec<(String, String)> {
    let Ok(files) = fs::read_dir(folder.join("kept/duel").join(of)) else { return Vec::new() };
    let mut all: Vec<_> = files
        .map(|f| f.expect("a file"))
        .map(|f| (f.file_name().into_string().expect("a name"), fs::read_to_string(f.path()).expect("its text")))
        .collect();
    all.sort();
    all
}

/// A document written over several lines, on one.
fn on_one_line(text: &str) -> String {
    text.lines().map(neue_core::kotlin::trim).collect::<Vec<_>>().join(" ")
}

#[test]
fn what_was_kept_beside_them_is_read() {
    let Some(folder) = std::env::var_os("NEUE_LONG_AGO") else { return };
    let folder = Path::new(&folder);
    let results: Vec<_> =
        kept(folder, "records").into_iter().map(|(name, text)| (name, duel_results::decode(&text))).collect();
    let mut out = String::new();
    for (name, r) in &results {
        writeln!(out, "{name}\t{}", r.as_ref().map_or("unread".to_string(), |r| on_one_line(&duel_results::encode(r))))
            .expect("text");
    }
    let read: Vec<_> = results.into_iter().filter_map(|(_, r)| r).collect();
    writeln!(out, "{}", duel_scores::summary(&read, None, "Ai", true)).expect("text");
    fs::write(folder.join("results.rust"), out).expect("written");

    let mut out = String::new();
    for (name, text) in kept(folder, "puzzles") {
        let said = map_puzzle::decode(&text).map_or("unread".to_string(), |p| {
            format!("{}\t{}", map_puzzle::position(&p), map_puzzle::encode(&p).expect("a puzzle is written"))
        });
        writeln!(out, "{name}\t{said}").expect("text");
    }
    fs::write(folder.join("puzzles.rust"), out).expect("written");

    // A book read and written again is the book it was, to the letter.
    for (name, text) in kept(folder, "combos") {
        assert_eq!(ComboBook::read(&text).expect("the combos are read").encode(), text, "{name}");
    }
    if let Ok(text) = fs::read_to_string(folder.join("kept/duel/rulings.json")) {
        assert_eq!(HouseRulingBook::read(&text).expect("the rulings are read").encode(), text);
    }
}

/// Two duels of each release, with everything in them it knew, are what the app has always made of them: `told.txt` holds the print of each.
/// A line of the log that is worded anew on purpose is written with `NEUE_ANSWERS_WRITE=1`, once what changed was read and is no more.
#[test]
fn the_duels_kept_here_are_what_kotlin_makes_of_them() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/old/duels");
    let prints = fs::read_to_string(folder.join("told.txt")).expect("the prints");
    let (mut held, mut now) = (0, String::new());
    let writes = std::env::var_os("NEUE_ANSWERS_WRITE").is_some();
    for (name, print) in prints.lines().filter_map(|l| l.split_once(' ')) {
        let r = DuelCodec::decode(&fs::read_to_string(folder.join(name)).expect("a duel")).expect("a duel");
        let print_now = sha256::hex_text(&told(&r));
        writeln!(now, "{name} {print_now}").expect("text");
        assert!(writes || print_now == print, "{name}: {print_now}, and {print} is kept");
        held += 1;
    }
    assert_eq!(held, 14);
    if writes && now != prints {
        fs::write(folder.join("told.txt"), now).expect("written");
    }
}
