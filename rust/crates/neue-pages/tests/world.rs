//! `WorldsTest.kt` and `WorldDeskTest.kt`, by their names, over a folder of the test's own; and what the plan asks of the
//! World's holder: one run at a time and off the window's thread, nothing left running, and a world or a desk this version
//! cannot read left as it is.

use neue_pages_common as common;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::quick::quick;
use common::window::Window;
use neue_core::cards::banlist_store::BanlistDoc;
use neue_core::cards::banlists::LimitationList;
use neue_core::deck::deck_groups_codec;
use neue_core::duel::action::DuelAction;
use neue_core::duel::log::{DuelCodec, DuelHeader, SeatSetup};
use neue_core::json::{self, Element, Object};
use neue_core::model::card::{BanStatus, Format};
use neue_core::stored::generated::TestGame;
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::desk_codec;
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::desk::world_notices::NoticeKind;
use neue_core::world::world::{AI, BoardKind, EventKind, World, YOU};
use neue_core::world::world_codec;
use neue_pages::banlists::Banlists;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::first_look;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::prep::Prep;
use neue_pages::shell::{App, PageId};
use neue_pages::world::{LineKind, RunOutcome, WorldMount, Worlds, Written};
use neue_parity::hurt::{self, Dice};
use neue_script::python;

const EDITOR: &str = "editor";
const TERMINAL: &str = "terminal";

fn window() -> Window {
    let mut w = Window::bare(Form::Desk, (1366, 768), 1.0);
    w.hands.app.update_settings(|s| s.world.typing = 0);
    w
}

fn world<R>(w: &mut Window, does: impl FnOnce(&mut Worlds, &mut App) -> R) -> R {
    w.hands.app.with(does)
}

fn made(title: &str) -> Window {
    let mut w = window();
    world(&mut w, |x, app| x.create(app, title, None, AI));
    w
}

/// The page opens while its worlds are still read from a slow disk: it says so, holds nothing up, and has them once they come. A new one asked
/// for meanwhile is made then, beside those there were (LATER 45).
#[test]
fn the_page_stands_while_its_worlds_are_read() {
    let words = "Reading your worlds\u{2026}";
    let disk = Arc::new(Mutex::new(()));
    // The disk reads nothing until what it gives is let go of.
    let opened = |before: &Window| {
        let held = disk.lock().expect("the disk");
        let mut w = again(before);
        first_look::slow(&mut w.hands.app, &disk);
        w.go(PageId::World);
        assert!(w.says(words) && w.hands.app.held::<Worlds>().is_none(), "{:?}", w.said());
        (w, held)
    };
    let titles = |w: &mut Window| {
        w.until("its worlds", |w| w.hands.app.held::<Worlds>().is_some());
        assert!(!w.says(words));
        world(w, |x, _| x.list.iter().map(|w| w.title.clone()).collect::<Vec<_>>())
    };
    let kept = made("Kept one");
    let (mut w, held) = opened(&kept);
    drop(held);
    assert_eq!(titles(&mut w), ["Kept one"]);
    // Left before they came, and opened again.
    let (mut w, held) = opened(&kept);
    w.go(PageId::Decks);
    w.go(PageId::World);
    drop(held);
    assert_eq!(titles(&mut w), ["Kept one"]);
    let (mut w, held) = opened(&kept);
    w.click("world:bar:new");
    assert!(w.hands.app.held::<Worlds>().is_none(), "nothing is read on the window's own thread");
    drop(held);
    let there = titles(&mut w);
    assert!(there.len() == 2 && there.contains(&"Kept one".to_string()), "{there:?}");
}

/// What is running heard to its end, as the window hears it each time it is woken.
fn over(w: &mut Window) -> Result<RunOutcome, String> {
    let until = Instant::now() + Duration::from_mins(1);
    loop {
        if let Some(outcome) = world(w, |x, app| {
            x.hear(app);
            x.outcome.take()
        }) {
            return outcome;
        }
        assert!(Instant::now() < until, "the run never ended");
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn js(w: &mut Window, code: &str) -> Result<RunOutcome, String> {
    world(w, |x, app| x.run(app, None, Some(code), Some("js"), 30, AI))?;
    over(w)
}

fn write(w: &mut Window, path: &str, text: &str, by: &str) -> Result<Written, String> {
    world(w, |x, app| x.write(app, path, text, by))
}

fn terminal(w: &mut Window) -> Vec<(LineKind, String)> {
    world(w, |x, _| x.terminal.iter().map(|l| (l.kind, l.text.clone())).collect())
}

fn says(w: &mut Window, kind: LineKind, words: &str) -> bool {
    terminal(w).iter().any(|(k, text)| *k == kind && text.contains(words))
}

fn id(w: &mut Window) -> String {
    world(w, |x, _| x.open.as_ref().expect("a world").id.clone())
}

fn file(w: &Window, at: &str) -> Option<String> {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.read(at).ok().map(|b| String::from_utf8(b).expect("text"))
}

fn put(w: &Window, at: &str, text: &str) {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.create_dir(at.rsplit_once('/').expect("a folder").0).expect("made");
    root.write(at, text.as_bytes()).expect("written");
}

/// The app opened again over the same folder.
fn again(w: &Window) -> Window {
    let mut next = window();
    next.hands.app.folder.clone_from(&w.hands.app.folder);
    next
}

#[test]
fn a_script_table_that_ends_is_a_sandbox_and_no_duel_record() {
    let mut w = made("Sandbox");
    let code = "var t = ygo.duel.start({a: ygo.deck().id, b: ygo.deck().id, seed: 4}); t.do('draw', 0); t.do('end', 0); t.do('draw', 1);\nvar e = t.do('concede', 1).ended; e.winner + ' ' + e.kind";
    let run = js(&mut w, code).expect("it ran");
    assert!(run.record.ok, "{}", run.record.err);
    assert_eq!(run.value.as_deref(), Some("0 scripted"));
    assert!(says(&mut w, LineKind::Out, "\u{2192} 0 scripted"));
    assert!(w.hands.app.folder.as_ref().expect("a folder").files("duel").expect("files").is_empty());
}

#[test]
fn a_script_is_written_run_and_pinned() {
    let mut w = made("Openings");
    let code = "var d = ygo.deck();\nprint('cards', d.main.length);\nygo.show.stat({value: '74%', label: 'Opens a starter'}, {id: 'starter', note: '5,000 hands, seed 1'});\nd.main.length > 0";
    assert_eq!(write(&mut w, "openings.js", code, AI), Ok(Written::Done("Wrote openings.js: 4 lines.".to_string())));
    assert_eq!(world(&mut w, |x, _| x.editor_text.clone()), code);
    world(&mut w, |x, app| x.run(app, Some("openings.js"), None, None, 30, AI)).expect("begun");
    assert_eq!(world(&mut w, |x, _| x.running().map(str::to_string)).as_deref(), Some("openings.js"));
    let run = over(&mut w).expect("it ran");
    assert!(run.record.ok, "{}", run.record.err);
    assert_eq!(run.value.as_deref(), Some("true"));
    assert_eq!(run.boards.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["starter"]);
    assert_eq!(run.boards[0].draws(), Some(BoardKind::Stat));
    assert_eq!(
        (run.boards[0].source.as_deref(), run.boards[0].note.as_str()),
        (Some("openings.js"), "5,000 hands, seed 1")
    );
    let main = w.hands.app.builder.deck.main.len();
    let said = terminal(&mut w);
    assert_eq!(said[0], (LineKind::Command, "js openings.js".to_string()));
    assert_eq!(said[1], (LineKind::Out, format!("cards {main}")));
    assert_eq!(said[2], (LineKind::Out, "\u{2192} true".to_string()));
    assert!(said[3].1.starts_with("\u{2014} done in ") && said[3].1.ends_with(" ms, 1 board(s)"), "{said:?}");
    let words = run.words(8_000);
    assert!(
        words.starts_with("Ran openings.js in ") && words.contains("\nValue: true\nPinned: starter (stat: "),
        "{words}"
    );
    // A second run with the same id replaces the board where it stands.
    let before = world(&mut w, |x, _| x.open.clone().expect("a world").boards[0].clone());
    js(&mut w, "ygo.show.stat({value: '1', label: 'x'}, {id: 'starter', title: 'Again'}); ygo.show.stat({value: '2', label: 'y'})").expect("it ran");
    let boards = world(&mut w, |x, _| x.open.clone().expect("a world").boards);
    assert_eq!((boards.len(), boards[0].title.as_str(), boards[0].x), (2, "Again", before.x));
    assert!(boards[1].id.starts_with("b2-") && boards[1].x > boards[0].x, "{boards:?}");

    // Kept as the next start reads it.
    let id = id(&mut w);
    let back = world_codec::decode(file(&w, &format!("world/{id}/world.json")).as_deref()).expect("a world");
    assert_eq!((back.boards.len(), back.open.as_deref()), (2, Some("openings.js")));
    let log = world_codec::events(file(&w, &format!("world/{id}/log.jsonl")).as_deref());
    let kinds: Vec<EventKind> = log.iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        [
            EventKind::New,
            EventKind::Write,
            EventKind::Show,
            EventKind::Run,
            EventKind::Show,
            EventKind::Show,
            EventKind::Run
        ]
    );
    assert!(log[3].run.as_ref().is_some_and(|r| r.ok && r.boards == ["starter"]));
    assert_eq!((log[1].path.as_deref(), log[1].text.as_str()), (Some("openings.js"), "Wrote openings.js (4 lines)"));
    let mut next = again(&w);
    next.hands.app.update_settings(|s| s.world.open = Some(id.clone()));
    world(&mut next, |x, _| {
        assert_eq!(x.open.as_ref().map(|w| w.id.as_str()), Some(id.as_str()));
        assert_eq!((x.activity.len(), x.editor_path.as_deref()), (7, Some("openings.js")));
        assert_eq!(x.files, ["README.md", "openings.js"]);
    });
}

#[test]
fn a_failure_says_where_and_paths_stay_inside() {
    let mut w = made("Errors");
    let run = js(&mut w, "var a = 1;\nnope();").expect("it ran");
    assert!(!run.record.ok);
    assert_eq!(run.record.err, "ReferenceError: nope is not defined (snippet.js, line 2)");
    assert!(says(&mut w, LineKind::Err, "snippet.js, line 2"));
    for path in ["../escape.js", "/etc/x.js", "C:/x.js", "a/../../b.js", "", ".hidden.js", "caf\u{e9}.js"] {
        assert!(write(&mut w, path, "x", AI).is_err(), "{path}");
        assert!(world(&mut w, |x, app| x.delete(app, path, YOU)).is_err(), "{path}");
        assert!(world(&mut w, |x, app| x.rename(app, "README.md", path)).is_err(), "{path}");
        assert_eq!(world(&mut w, |x, _| x.peek(path)), None, "{path}");
    }
    let missing = world(&mut w, |x, app| x.run(app, Some("missing.js"), None, None, 30, AI));
    assert_eq!(missing, Err("There is no missing.js. world_state lists the files.".to_string()));
    let words = world(&mut w, |x, app| x.run(app, Some("README.md"), None, None, 30, AI));
    assert_eq!(words, Err("README.md is not code: .js or .py".to_string()));
    let nothing = world(&mut w, |x, app| x.run(app, None, Some("  "), None, 30, AI));
    assert_eq!(nothing, Err("Give a path to run, or code.".to_string()));
}

#[test]
fn an_instrument_runs_in_one_step() {
    let mut w = made("Tools");
    let mut args = Object::default();
    let first = w.hands.app.builder.deck.main[0];
    let name = w.hands.app.builder.cards.by_id(first).expect("a card").name.clone();
    args.put("conditions", Element::Array(vec![Element::string(format!("{name}>=1"))]));
    args.put("trials", Element::literal("2000"));
    world(&mut w, |x, app| x.tool(app, "openings", &args, AI)).expect("begun");
    let o = over(&mut w).expect("it ran");
    assert!(!o.boards.is_empty() && o.words(8_000).contains("Pinned"));
    assert!(terminal(&mut w)[0].1.starts_with("instrument openings {\"conditions\":["));
    let lines: Vec<String> =
        terminal(&mut w).into_iter().filter(|(k, _)| *k == LineKind::Out).map(|(_, text)| text).collect();
    assert_eq!((o.record.lang.as_str(), o.record.out), ("instrument", lines.join("\n")));
    assert!(o.value.as_ref().is_some_and(|v| v.starts_with('{')));
    assert_eq!(world(&mut w, |x, _| x.activity.last().map(|e| e.text.clone())).as_deref(), Some("Instrument openings"));
    assert!(says(&mut w, LineKind::Out, "openings:"));
    world(&mut w, |x, app| x.tool(app, "nonsense", &args, AI)).expect("begun");
    let why = over(&mut w).expect_err("there is none");
    assert!(says(&mut w, LineKind::Err, &why));
}

#[test]
fn ai_is_seen_where_it_works() {
    let mut w = made("Watch");
    write(&mut w, "a.js", "1", AI).expect("written");
    assert_eq!(world(&mut w, |x, _| x.desk.desk.ai.clone()).as_deref(), Some(EDITOR));
    world(&mut w, |x, _| x.leave());
    assert_eq!(world(&mut w, |x, _| x.desk.desk.ai.clone()), None);
}

#[test]
fn python_runs_only_when_allowed_and_where_there_is_one() {
    let mut w = made("Py");
    let refused = world(&mut w, |x, app| x.run(app, None, Some("print(1)"), Some("py"), 30, AI));
    assert!(refused.expect_err("off").starts_with("Python is off on this computer"));
    assert!(world(&mut w, |x, _| x.running().is_none()));
    w.hands.app.update_settings(|s| s.world.python = true);
    w.hands.app.update_settings(|s| s.world.python_path = "/nowhere/python3".to_string());
    world(&mut w, |x, app| x.run(app, None, Some("print(1)"), Some("py"), 30, AI)).expect("begun");
    assert_eq!(over(&mut w), Err("No Python 3 was found at /nowhere/python3.".to_string()));
    if python::find("").is_none() {
        eprintln!("no Python 3 on this machine: nothing more run");
        return;
    }
    w.hands.app.update_settings(|s| s.world.python_path = String::new());
    let code = "import ygo, sys\nd = ygo.deck()\nprint('cards', len(d['main']))\np = ygo.at_least(40, 9, 5, 1)\nygo.show('stat', {'value': f'{p:.1%}', 'label': 'Opens a starter'}, id='py-starter')\nygo.show('pie', {})\nprint('oops', file=sys.stderr)";
    write(&mut w, "study.py", code, AI).expect("written");
    world(&mut w, |x, app| x.run(app, Some("study.py"), None, None, 30, AI)).expect("begun");
    let run = over(&mut w).expect("it ran");
    assert!(run.record.ok, "{}", run.record.err);
    let main = w.hands.app.builder.deck.main.len();
    assert_eq!(run.record.out, format!("cards {main}\n"));
    assert_eq!(run.boards.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["py-starter"]);
    assert!(run.boards[0].payload.contains("74.2%"), "{}", run.boards[0].payload);
    assert!(says(&mut w, LineKind::Err, "oops") && says(&mut w, LineKind::Err, "show: "));
    assert_eq!(terminal(&mut w).iter().rfind(|(k, _)| *k == LineKind::Command).expect("one").1, "python study.py");
    // What it raises is said as Python says it, and its time is its time.
    world(&mut w, |x, app| x.run(app, None, Some("def f():\n    raise ValueError('no')\nf()"), Some("py"), 30, AI))
        .expect("begun");
    let wrong = over(&mut w).expect("it ran").record;
    assert!(!wrong.ok && wrong.err.ends_with("ValueError: no"), "{}", wrong.err);
    world(&mut w, |x, app| x.run(app, None, Some("while True: pass"), Some("py"), 1, AI)).expect("begun");
    assert_eq!(over(&mut w).expect("it ran").record.err, "Stopped: past 1 seconds.");
    // A long one is cut in the Terminal and whole in its file, which has nothing of what it says went wrong.
    let mut run = |code: &str| {
        world(&mut w, |x, app| x.run(app, None, Some(code), Some("py"), 30, YOU)).expect("begun");
        over(&mut w).expect("it ran").record
    };
    let long = run("import sys\nprint('wrong', file=sys.stderr)\nfor i in range(9000): print('line', i)");
    assert!(long.ok && long.cut && long.out.len() <= 64_200, "{}", long.out.len());
    assert_eq!(long.lang, "py");
    let more = run("import sys\nfor i in range(20): print('line', i, file=sys.stderr)\nsys.exit(3)");
    let last: Vec<String> = (8..20).map(|i| format!("line {i}")).collect();
    assert_eq!((more.ok, more.out.as_str(), more.err), (false, "", last.join("\n")));
    assert_eq!(run("import sys\nsys.exit(3)").err, "Python ended with code 3.");
    // What a run saves goes in a folder that is there.
    assert!(run("open('out/kept.txt', 'w').write('1')").ok);
    let code = "import ygo\nygo.show('stat', {'value': '1', 'label': 'x'}, title='Named', id='t1', note='Why')";
    assert!(run(code).ok);
    world(&mut w, |x, app| {
        x.refresh(app);
        assert!(x.files.iter().any(|f| f == "out/kept.txt") && x.files.iter().all(|f| !f.starts_with(".py")));
        let kept = x.files.iter().find(|f| f.rsplit_once('.').is_some_and(|(_, e)| e == "log"));
        let kept = kept.expect("the whole of it").clone();
        let whole = x.peek(&kept).expect("the log");
        assert!(whole.lines().count() == 9_000 && !whole.contains("wrong"));
        let board = x.open.as_ref().and_then(|o| o.board("t1").cloned()).expect("a page");
        assert_eq!((board.title.as_str(), board.note.as_str()), ("Named", "Why"));
    });
    // Another run of the same reads its own snippet, not the last's.
    let id = id(&mut w);
    assert!(file(&w, &format!("world/{id}/.py/snippet.py")).expect("the last").contains("Named"));
}

#[test]
fn a_script_forks_the_duel_on_the_table_and_never_two_people_s() {
    let mut w = made("Fork");
    let fork = "try { var t = ygo.duel.fork(); print(t.forkOf ? 'a fork' : 'none', t.forkOf); } catch (e) { print(e.message); }";
    let said = |w: &mut Window| js(w, fork).expect("it ran").record;
    let none = said(&mut w).out;
    assert!(!none.starts_with("a fork"), "{none}");
    let main: Vec<i32> = w.hands.app.builder.deck.main.iter().map(|c| c.0).collect();
    let seat = |name: &str| SeatSetup { name: name.into(), main: main.clone(), ..SeatSetup::default() };
    let header = |solo| DuelHeader {
        id: "d".into(),
        seed: 7,
        seats: vec![seat("You"), seat("Rival")],
        solo,
        ..DuelHeader::default()
    };
    w.hands.app.with(|d: &mut Duels, app| d.start(app, &header(false)));
    let two = said(&mut w);
    assert!(two.out.starts_with("a fork"), "{} {}", two.out, two.err);
    w.hands.app.with(|d: &mut Duels, app| d.start(app, &header(true)));
    let alone = said(&mut w);
    assert!(alone.out.starts_with("a fork"), "{} {}", alone.out, alone.err);
    // The one an app closed on, before its table is looked at again: a networked one is two people's on disk too.
    let record = w.hands.app.with(|d: &mut Duels, app| {
        d.start(app, &header(false));
        assert!(d.act(app, &[DuelAction::EndTurn], Some(0)));
        d.game.as_ref().map(|g| g.record("", None, None, 0)).expect("a duel")
    });
    let text = DuelCodec::encode(&record).expect("its text");
    assert!(text.contains(r#""by":{"#), "{text}");
    for (kept, forks) in [(text.clone(), true), (text.replacen(r#""by":{"#, r#""by":{"net":true,"#, 1), false)] {
        let mut left = made("Left");
        put(&left, "duel/current.json", &kept);
        let out = said(&mut left).out;
        assert_eq!(out.starts_with("a fork"), forks, "{out}");
    }
}

#[test]
fn a_run_says_what_it_printed_as_far_as_it_is_asked_to() {
    let mut w = made("Words");
    let words = |w: &mut Window, code: &str, limit: usize| js(w, code).expect("it ran").words(limit);
    let whole = words(&mut w, "print('0123456789')", 11);
    assert!(whole.contains("\nOutput:\n0123456789\n") && !whole.contains('\u{2026}'), "{whole}");
    let cut = words(&mut w, "print('0123456789')", 8);
    assert!(cut.contains("\nOutput:\n012345\n\u{2026}\n9\n"), "{cut}");
    let blank = words(&mut w, "print('  ')", 100);
    assert!(!blank.contains("Output") && !blank.contains("Error"), "{blank}");
}

#[test]
fn a_run_that_cannot_begin_says_why_in_the_terminal() {
    let mut w = made("Refused");
    let last = |x: &Worlds| x.terminal.last().map(|l| (l.kind, l.text.clone())).expect("a line");
    world(&mut w, |x, app| {
        x.editor_path = Some("gone.js".into());
        x.run_editor(app);
        assert_eq!(last(x), (LineKind::Err, "There is no gone.js. world_state lists the files.".to_string()));
        x.editor_path = Some("../no.js".into());
        x.person_edited("1".into());
        x.run_editor(app);
        assert!(last(x).0 == LineKind::Err && last(x).1.contains("is not a path inside the world"));
        assert!(x.running().is_none());
        app.update_settings(|s| s.world.python = true);
        x.open = None;
        let none = Err("No world is open: world_new makes one.".to_string());
        assert_eq!(x.tool(app, "ratios", &Object::default(), YOU), none);
        assert_eq!(x.run(app, None, Some("1"), None, 1, YOU), none);
    });
}

/// Python allowed no longer while it runs: that run ends, and a script of the app's own goes on (B1336).
#[test]
fn python_forbidden_stops_what_runs_of_it() {
    let mut w = made("Py off");
    w.hands.app.update_settings(|s| s.world.python = true);
    let forbids = |w: &mut Window| {
        w.hands.dispatch(Input::Tick);
        w.hands.app.update_settings(|s| s.world.python = false);
        w.hands.dispatch(Input::Tick);
    };
    world(&mut w, |x, app| {
        x.run(app, None, Some("let n = 0; for (let i = 0; i < 300000; i++) n += i; n"), None, 30, AI)
    })
    .expect("begun");
    forbids(&mut w);
    assert!(over(&mut w).expect("it ran").record.ok);
    if python::find("").is_none() {
        return;
    }
    w.hands.app.update_settings(|s| s.world.python = true);
    world(&mut w, |x, app| x.run(app, None, Some("import time\nwhile True: time.sleep(0.05)"), Some("py"), 30, AI))
        .expect("begun");
    let at = std::time::Instant::now();
    forbids(&mut w);
    assert!(!over(&mut w).is_ok_and(|run| run.record.ok));
    assert!(at.elapsed().as_secs() < 10, "it ran to its time");
}

#[test]
fn a_python_run_s_pages_and_its_output_are_held_as_a_script_s_are() {
    if python::find("").is_none() {
        eprintln!("no Python 3 on this machine: nothing run");
        return;
    }
    let mut w = made("Py pages");
    w.hands.app.update_settings(|s| s.world.python = true);
    let mut run = |code: &str| {
        world(&mut w, |x, app| {
            x.terminal.clear();
            x.run(app, None, Some(code), Some("py"), 30, YOU)
        })
        .expect("begun");
        let record = over(&mut w).expect("it ran").record;
        (record, terminal(&mut w))
    };
    let (_, said) = run("print('@@ygo-show {')\nprint('after')");
    assert!(said.iter().any(|(k, l)| *k == LineKind::Err && l.contains("the board is not JSON")), "{said:?}");
    assert!(said.contains(&(LineKind::Out, "after".to_string())), "{said:?}");
    let (most, _) = run("print('x' * 64000)");
    assert!(!most.cut && most.out.starts_with(&"x".repeat(64_000)));
    let (over, _) = run("print('x' * 64001)");
    assert!(over.cut);
    let (two, _) = run("print('x' * 63998)\nprint('y')");
    assert!(!two.cut, "a line and its end are counted: 63,999, and one more");
    let (two, _) = run("print('x' * 63999)\nprint('y')");
    assert!(two.cut);
}

#[test]
fn one_run_at_a_time_off_the_window_s_thread_and_stopped_within_a_second() {
    quick(Duration::from_secs(1), || {
        let (waited, stopped) = one_at_a_time();
        // The window is not kept for half of that by a run's beginning.
        stopped.max(waited * 2)
    });
}

/// How long the window waited for a run to begin, and how long it took to stop.
fn one_at_a_time() -> (Duration, Duration) {
    let mut w = made("One");
    let began = Instant::now();
    world(&mut w, |x, app| x.run(app, None, Some("while (true) {}"), None, 30, YOU)).expect("begun");
    let waited = began.elapsed();
    let busy = Err("Something is running already: wait for it, or stop it.".to_string());
    assert_eq!(world(&mut w, |x, app| x.run(app, None, Some("1"), None, 30, YOU)), busy);
    assert_eq!(world(&mut w, |x, app| x.tool(app, "ratios", &Object::default(), YOU)), busy);
    assert_eq!(world(&mut w, |x, _| x.run_blocked()), Some("Something is running"));
    let stopped = Instant::now();
    world(&mut w, |x, _| x.stop());
    assert_eq!(over(&mut w).expect("it ran").record.err, "Stopped.");
    let took = stopped.elapsed();
    assert!(js(&mut w, "1 + 1").expect("it ran").record.ok, "the next begins afresh");
    (waited, took)
}

/// Until the script that runs has said so: its thread begins when the machine comes to it.
fn begun(w: &mut Window) {
    let given_up = Instant::now() + Duration::from_mins(3);
    while !says(w, LineKind::Out, "begun") {
        assert!(Instant::now() < given_up, "it never began");
        world(w, Worlds::hear);
        std::thread::sleep(Duration::from_millis(3));
    }
}

/// A run holds the library it reads for as long as it lives: nothing holds it once its world, or the app, is gone.
#[test]
fn nothing_is_left_running_when_another_world_is_opened_or_the_app_goes() {
    let library: neue_script::Host = Arc::new(common::nobody::Nobody);
    let gone = |library: &neue_script::Host| {
        let until = Instant::now() + Duration::from_secs(2);
        while Arc::strong_count(library) > 2 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        Arc::strong_count(library)
    };
    let mut w = made("First");
    world(&mut w, |x, app| {
        x.host = Some(Arc::clone(&library));
        x.run(app, None, Some("print('begun'); while (true) {}"), None, 30, YOU)
    })
    .expect("begun");
    begun(&mut w);
    assert!(Arc::strong_count(&library) > 2);
    world(&mut w, |x, app| x.create(app, "Second", None, YOU));
    assert_eq!(gone(&library), 2, "the first world's run went on");
    assert!(world(&mut w, |x, _| x.running().is_none() && x.terminal.is_empty()));
    world(&mut w, |x, app| x.run(app, None, Some("print('begun'); while (true) {}"), None, 30, YOU)).expect("begun");
    begun(&mut w);
    drop(w);
    let until = Instant::now() + Duration::from_secs(2);
    while Arc::strong_count(&library) > 1 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(Arc::strong_count(&library), 1, "the app's run went on");
}

/// Where the folder will not say of any name whether it is free, one is looked for no longer than it takes to see that (B1422).
#[cfg(unix)]
#[test]
fn a_world_where_nothing_can_be_looked_at_is_refused_and_not_looked_for_without_end() {
    let mut w = window();
    let elsewhere = tempfile::tempdir().expect("another folder");
    let folder = w.dir.path().join("data/world");
    std::os::unix::fs::symlink(elsewhere.path(), folder).expect("linked");
    let said = world(&mut w, |x, app| {
        x.create(app, "Lamps", None, YOU);
        x.unsaid.clone()
    });
    assert!(said.iter().any(|said| said.starts_with("The world was not kept: ")), "{said:?}");
    assert_eq!(std::fs::read_dir(elsewhere.path()).expect("listed").count(), 0);
}

#[test]
fn a_long_output_is_kept_whole_in_a_file_of_its_own() {
    let mut w = made("Long");
    let run = js(&mut w, "for (var i = 0; i < 9000; i++) print('line ' + i);").expect("it ran");
    assert!(run.record.ok && run.record.cut);
    let log = world(&mut w, |x, _| x.files.iter().find(|f| f.starts_with("out/")).cloned()).expect("a log");
    assert!(run.record.out.ends_with(&format!("\n\u{2026} the whole output is in {log}")));
    assert!(says(&mut w, LineKind::Note, &log));
    let whole = world(&mut w, |x, _| x.peek(&log)).expect("the log");
    assert_eq!(whole.lines().count(), 9_000);
    let shown = terminal(&mut w).len();
    assert!(shown <= 2_000, "{shown}");
    let short = js(&mut w, "print('short')").expect("it ran");
    assert_eq!(short.record.out, "short\n");
    assert_eq!(world(&mut w, |x, _| x.files.iter().filter(|f| f.starts_with("out/")).count()), 1);
}

#[test]
fn a_script_reads_the_app_as_it_stands() {
    let mut w = made("App");
    let card = w.hands.app.builder.cards.cards()[0].id.0;
    let groups = format!(
        "{{\"groups\":{{\"cards\":{{\"{card}\":\"g\"}},\"defs\":[{{\"color\":0,\"id\":\"g\",\"name\":\"Starters\",\"order\":0}}]}}}}"
    );
    w.keep("d2", "Second Deck", &[0, 0, 1], Some(&groups));
    w.hands.app.builder.name = "Unsaved Name".to_string();
    write(&mut w, "lib/twice.js", "({ twice: function (x) { return x * 2; } })", YOU).expect("written");
    let code = "print(ygo.deck().name, ygo.decks().length, ygo.deck('d2').name, ygo.deck('d2').main.length);\nprint(ygo.use('lib/twice.js').twice(21));\nprint(JSON.stringify(ygo.deck('d2').groups));\nprint(ygo.read('lib/twice.js').total > 10);";
    let run = js(&mut w, code).expect("it ran");
    assert!(run.record.ok, "{}", run.record.err);
    let said: Vec<&str> = run.record.out.lines().collect();
    assert_eq!(said[..2], ["Unsaved Name 1 Second Deck 3", "42"]);
    assert_eq!(said[3], "true");
    assert!(said[2].contains("Starters"), "{}", said[2]);
}

#[test]
fn a_script_reads_the_games_the_field_and_the_combos_the_person_keeps() {
    let mut w = made("Kept");
    w.keep("d2", "Second Deck", &[0, 0, 1], None);
    w.keep("d3", "Third Deck", &[1, 1], None);
    put(
        &w,
        "duel/combos/d2.json",
        r#"{"combos":[{"id":"c1","name":"Lantern line","needs":["Lantern"],"steps":["ns lantern"]}]}"#,
    );
    let app = &mut w.hands.app;
    app.builder.deck_id = Some("d2".to_string());
    app.builder.format = Format::Ocg;
    app.builder.today = "2026-03-04".to_string();
    let group = |id: &str, name: &str, order: i32, card: i32| {
        (format!(r#"{{"color":0,"id":"{id}","name":"{name}","order":{order}}}"#), format!(r#""{card}":"{id}""#))
    };
    let of = |i: usize| app.builder.cards.cards()[i].id.0;
    let (g, h, i) =
        (group("g", "Starters", 0, of(0)), group("h", "Bricks", 1, of(1)), group("i", "Starters", 2, of(2)));
    let text = format!(r#"{{"groups":{{"cards":{{{},{},{}}},"defs":[{},{},{}]}}}}"#, g.1, h.1, i.1, g.0, h.0, i.0);
    let Ok(Element::Object(extended)) = json::parse(&text) else { panic!("{text}") };
    app.builder.groups = deck_groups_codec::read(Some(&extended));
    let game = |id: &str, deck: &str, round: Option<i32>, won: bool| TestGame {
        id: id.to_string(),
        deck_id: Some(deck.to_string()),
        opponent: "Tide".to_string(),
        opponent_name: "Tide".to_string(),
        turn: "FIRST".to_string(),
        result: if won { "W" } else { "L" }.to_string(),
        round,
        ..common::demo::bare()
    };
    app.with(|prep: &mut Prep, app| {
        prep.log(app, game("a", "d2", None, true));
        prep.log(app, game("b", "d2", None, false));
        prep.log(app, game("c", "d2", Some(1), true));
        prep.log(app, game("d", "d3", None, true));
        // With both seats the person's own: beside the others, and counted by none (B1803).
        prep.log(app, TestGame { source: Some("self".to_string()), ..game("e", "d2", None, true) });
    });
    // One in the Lounge, which is in no list of Prep's.
    let lounge = r#"{"id":"l1","ended":5,"kind":"lounge","winner":0,
        "seats":[{"name":"Nia","deckId":"d2","player":"person"},{"name":"Mira","deckName":"Tide","player":"guest"}]}"#;
    let root = app.folder.clone().expect("a folder");
    root.create_dir("duel/records").expect("made");
    root.write("duel/records/l1.json", lounge.as_bytes()).expect("written");
    let mut study = |deck: &str| {
        let mut args = Object::default();
        args.put("deck", Element::string(deck));
        world(&mut w, |x, app| x.tool(app, "matchups", &args, YOU)).expect("begun");
        over(&mut w).map(|o| o.record.out)
    };
    let mine = study("d2").expect("its games");
    assert!(mine.contains("3 games against 1 opponent"), "a real round's is no practice: {mine}");
    assert!(study("all").expect("every game").contains("4 games against"));
    let code = "print(JSON.stringify(ygo.deck().groups)); print(ygo.combos('d2').length, ygo.combos('d3').length);\n\
                print(ygo.deck().id, ygo.decks().length);\ntry { ygo.banlist(); } catch (e) { print(e.message); }";
    let said = js(&mut w, code).expect("it ran").record;
    let lines: Vec<&str> = said.out.lines().collect();
    let groups = r#"{"Starters":["Made-up Kettle"],"Bricks":["Made-up Heron"]}"#;
    assert_eq!(lines[..3], [groups, "1 0", "d2 2"], "{}", said.err);
    assert!(lines[3].contains("no OCG banlists are kept yet"), "{}", lines[3]);
}

/// What the app plays by is what a script's `ygo.legal` and a study's sweep go by, unless a day or a region is asked.
#[test]
fn a_script_and_a_sweep_go_by_the_rules_in_force() {
    let mut w = made("Rules");
    w.hands.app.builder.today = "2030-01-02".to_string();
    let name = w.hands.app.builder.cards.cards()[0].name.clone();
    let listed = |title: &str, start: &str, all| LimitationList::new(Format::Tcg, title, start, None, all);
    let doc = BanlistDoc {
        lists: vec![
            listed("June 2025 Lists (TCG)", "2025-06-01", vec![(name.clone(), BanStatus::Limited)]),
            listed("June 2026 Lists (TCG)", "2026-06-01", Vec::new()),
        ],
        ..BanlistDoc::default()
    };
    w.hands.app.with(|lists: &mut Banlists, _| lists.hold(Format::Tcg, doc));
    w.keep("d2", "Second Deck", &[0, 0, 1, 1, 1], None);
    w.hands.app.follow_rules();
    let legal = |w: &mut Window, asks: &str| {
        let code = format!(
            "var l = ygo.legal({asks}); print(l.list, l.date, JSON.stringify(l.issues).indexOf({name:?}) >= 0, 'source' in l);"
        );
        let run = js(w, &code).expect("it ran").record;
        assert!(run.ok, "{}", run.err);
        neue_core::kotlin::trim(&run.out).to_string()
    };
    let swept = |w: &mut Window| {
        let mut args = Object::default();
        args.put("deck", Element::string("d2"));
        args.put("card", Element::string(name.as_str()));
        args.put("condition", Element::string(format!("{name}>=1")));
        world(w, |x, app| x.tool(app, "ratios", &args, YOU)).expect("begun");
        over(w).map(|o| o.record.out).expect("swept")
    };
    assert_eq!(legal(&mut w, "'d2'"), "June 2026 Lists (TCG) 2030-01-02 false true", "today's");
    let free = swept(&mut w);
    assert!(!free.contains("its limit"), "{free}");
    w.hands.app.update_settings(|s| s.legal_as_of = "2025-07-01".into());
    w.hands.app.follow_rules();
    assert_eq!(legal(&mut w, "'d2'"), "June 2025 Lists (TCG) 2025-07-01 true true", "the day chosen");
    assert_eq!(legal(&mut w, "'d2', '2026-07-01'"), "June 2026 Lists (TCG) 2026-07-01 false true", "the day asked");
    assert_eq!(legal(&mut w, "'d2', null, 'tcg'"), "June 2026 Lists (TCG) 2030-01-02 false true", "the region asked");
    let held = swept(&mut w);
    let limit =
        format!("{name} is limited in the TCG on 1 Jul 2025, by the June 2025 Lists (TCG): swept to 1, its limit");
    assert!(held.contains(&limit), "{held}");
    w.hands.app.update_settings(|s| (s.legal_as_of, s.genesys) = (String::new(), true));
    w.hands.app.follow_rules();
    assert!(legal(&mut w, "'d2'").starts_with("Genesys, 100 points 2030-01-02 "), "{}", legal(&mut w, "'d2'"));
    assert!(legal(&mut w, "'d2'").ends_with(" false"), "no list, and so nobody's");
    assert!(!swept(&mut w).contains("its limit"));
}

// ---- The desk ----

#[test]
fn ai_writing_opens_the_editor_in_front_and_its_turn_s_end_puts_away_what_nobody_touched() {
    let mut w = made("Desk");
    write(&mut w, "a.js", "1", AI).expect("written");
    let desk = world(&mut w, |x, _| x.desk.desk.clone());
    assert!(desk.working);
    assert_eq!((desk.front.as_deref(), desk.ai.as_deref()), (Some(EDITOR), Some(EDITOR)));
    assert_eq!(desk.window(EDITOR).map(|e| e.by.as_str()), Some(AI));
    world(&mut w, |x, app| x.run(app, Some("a.js"), None, None, 30, AI)).expect("begun");
    over(&mut w).expect("it ran");
    assert_eq!(world(&mut w, |x, _| x.desk.desk.front.clone()).as_deref(), Some(TERMINAL));
    world(&mut w, |x, _| x.leave());
    let after = world(&mut w, |x, _| x.desk.desk.clone());
    assert!(!after.working && after.ai.is_none());
    assert!(after.is_open(TERMINAL) && !after.is_open(EDITOR), "{:?}", after.windows);
}

#[test]
fn while_the_person_is_at_work_ai_opens_behind_and_says_where() {
    let mut w = made("Quiet");
    // Files opened just now: the person's hands are on the page.
    world(&mut w, |x, _| x.desk.open(&BuiltInApp::Files.app()));
    write(&mut w, "b.js", "2", AI).expect("written");
    let desk = world(&mut w, |x, _| x.desk.desk.clone());
    assert_eq!(desk.front.as_deref(), Some("files"), "the window the person is in stays in front");
    assert!(desk.is_open(EDITOR));
    let tray = world(&mut w, |x, _| x.desk.notices.tray.clone());
    assert!(tray.iter().any(|n| n.kind == NoticeKind::AiIsIn), "{tray:?}");
}

#[test]
fn with_follow_off_nothing_is_raised() {
    let mut w = made("Marked");
    w.hands.app.update_settings(|s| s.world.follow = false);
    write(&mut w, "c.js", "3", AI).expect("written");
    let desk = world(&mut w, |x, _| x.desk.desk.clone());
    assert!(!desk.is_open(EDITOR));
    assert_eq!(desk.ai.as_deref(), Some(EDITOR));
    w.settled();
    assert_ne!(w.hands.shell.page(), neue_pages::shell::PageId::World);
}

#[test]
fn the_desk_is_kept_and_read_back() {
    let mut w = made("Kept");
    let id = id(&mut w);
    let at = format!("world/{id}/desk.json");
    world(&mut w, |x, _| {
        x.desk.open(&BuiltInApp::Terminal.app());
        x.desk.open(&BuiltInApp::Files.app());
        x.desk.apply(&DeskOp::Keep { app: TERMINAL.to_string(), kept: true });
        assert!(x.desk.wakes().is_some(), "it is written a moment after");
    });
    assert_eq!(file(&w, &at), None);
    world(&mut w, |x, _| x.desk.flush());
    let back = desk_codec::decode(file(&w, &at).as_deref());
    assert_eq!(back.windows.iter().map(|x| x.app.as_str()).collect::<Vec<_>>(), [TERMINAL, "files"]);
    assert_eq!(back.front.as_deref(), Some("files"));
    assert!(back.window(TERMINAL).is_some_and(|t| t.kept));
    let mut next = again(&w);
    assert!(world(&mut next, |x, app| x.open_world(app, &id)));
    assert_eq!(world(&mut next, |x, _| x.desk.desk.front.clone()).as_deref(), Some("files"));
}

#[test]
fn the_person_s_edit_is_never_overwritten() {
    let mut w = made("Mine");
    write(&mut w, "d.js", "ai", AI).expect("written");
    world(&mut w, |x, app| {
        x.leave();
        x.show_file(Some("d.js".to_string()));
        x.person_edited("mine".to_string());
        assert!(x.write(app, "d.js", "ai, over what is typed", AI).is_err());
        x.save_editor(app);
        assert!(!x.edited);
    });
    let refused = write(&mut w, "d.js", "ai again", AI).expect_err("it is the person's");
    assert!(refused.contains("read it again"), "{refused}");
    assert_eq!(world(&mut w, |x, _| x.peek("d.js")).as_deref(), Some("mine"));
    world(&mut w, |x, _| x.read("d.js"));
    write(&mut w, "d.js", "mine, and Ai's", AI).expect("read again, its edit is welcome");
}

#[test]
fn the_terminal_runs_what_is_typed_as_the_person() {
    let mut w = made("Typed");
    write(&mut w, "e.js", "print('hi')", AI).expect("written");
    world(&mut w, |x, app| {
        x.leave();
        x.terminal.clear();
        for line in ["ls", "ls nowhere", "cat e.js", "cat none.js", "nonsense", "  ", "js 40 - 1"] {
            x.type_line(app, line);
        }
    });
    over(&mut w).expect("it ran");
    let said = terminal(&mut w);
    let line = |kind, text: &str| said.contains(&(kind, text.to_string()));
    assert!(
        line(LineKind::Command, "ls") && line(LineKind::Out, "e.js") && line(LineKind::Out, "README.md"),
        "{said:?}"
    );
    assert!(line(LineKind::Note, "Nothing under nowhere/") && line(LineKind::Out, "print('hi')"), "{said:?}");
    assert!(line(LineKind::Err, "There is no none.js.") && line(LineKind::Out, "\u{2192} 39"), "{said:?}");
    assert!(said.iter().any(|(k, t)| *k == LineKind::Err && t.contains("nonsense")), "{said:?}");
    assert!(world(&mut w, |x, _| !x.desk.desk.working), "Ai was nowhere");
    let lines = world(&mut w, |x, _| x.desk.history.all().to_vec());
    assert_eq!(lines.len(), 6, "{lines:?}");
    let last = world(&mut w, |x, _| x.activity.last().cloned()).expect("an event");
    assert_eq!((last.by.as_str(), last.text.as_str()), (YOU, "Ran snippet.js"));
    world(&mut w, |x, app| {
        x.type_line(app, "open world://files/README.md");
        assert_eq!(x.desk.desk.front.as_deref(), Some("browser"));
        x.type_line(app, "help");
        assert!(x.terminal.iter().filter(|l| l.kind == LineKind::Note).count() > 5);
        x.type_line(app, "clear");
        assert_eq!(x.terminal.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["clear"]);
    });
}

#[test]
fn an_app_s_key_opens_brings_forward_then_puts_down() {
    let mut w = made("Keys");
    let library = BuiltInApp::Library.app();
    let front = |w: &mut Window| world(w, |x, _| x.desk.desk.front.clone());
    world(&mut w, |x, _| x.desk.toggle(&library));
    assert_eq!(front(&mut w).as_deref(), Some("library"));
    world(&mut w, |x, _| x.desk.toggle(&library));
    assert!(world(&mut w, |x, _| x.desk.desk.window("library").is_some_and(|l| l.minimised)));
    assert_eq!(front(&mut w), None);
    world(&mut w, |x, _| x.desk.toggle(&library));
    assert_eq!(front(&mut w).as_deref(), Some("library"));
}

// ---- Ai's typing ----

static CLOCK: AtomicI64 = AtomicI64::new(0);

#[test]
fn ai_types_at_the_person_s_pace_and_the_person_may_take_over_or_skip() {
    let mut w = made("Typing");
    w.hands.app.update_settings(|s| s.world.typing = 600);
    CLOCK.store(1_000, Ordering::Relaxed);
    let on = |w: &mut Window, ms: i64| {
        let now = CLOCK.fetch_add(ms, Ordering::Relaxed) + ms;
        world(w, |x, app| x.type_on(app, now));
        world(w, |x, _| x.editor_text.chars().count())
    };
    // 600 letters a second: about nine each sixtieth of a second.
    let text = "caf\u{e9} ".repeat(100);
    assert_eq!(write(&mut w, "t.md", &text, AI), Ok(Written::Typing));
    assert_eq!(world(&mut w, |x, _| x.editor_text.clone()), "");
    assert_eq!(on(&mut w, 0), 9);
    assert_eq!(on(&mut w, 1), 9, "not before its time");
    assert_eq!(on(&mut w, 15), 18);
    assert_eq!(on(&mut w, 160), 108);
    assert_eq!(world(&mut w, |x, _| x.peek("t.md")), None, "written when it is all there");
    assert_eq!(world(&mut w, |x, _| x.run_blocked()), Some("Ai is still typing"));
    world(&mut w, |x, _| x.person_edited("mine".to_string()));
    assert!(world(&mut w, |x, _| !x.edited), "read only meanwhile");
    on(&mut w, 2_000);
    assert_eq!(
        world(&mut w, |x, _| (x.is_typing(), x.typed.take())),
        (false, Some(Ok("Wrote t.md: 1 lines.".to_string())))
    );
    assert_eq!(world(&mut w, |x, _| x.peek("t.md")), Some(text));
    // However long it is, it is typed in six seconds.
    write(&mut w, "long.md", &"x".repeat(600_000), AI).expect("begun");
    on(&mut w, 0);
    on(&mut w, 6_100);
    assert!(world(&mut w, |x, _| !x.is_typing()));
    // Skipped, it is there at once, and Ai may write on.
    write(&mut w, "s.md", &"y".repeat(5_000), AI).expect("begun");
    world(&mut w, Worlds::skip);
    assert_eq!(world(&mut w, |x, _| x.peek("s.md").map(|t| t.len())), Some(5_000));
    write(&mut w, "s.md", "", AI).expect("still Ai's");
    // Taken over, it is there at once, and the file is the person's until Ai reads it again.
    write(&mut w, "o.md", &"z".repeat(5_000), AI).expect("begun");
    on(&mut w, 0);
    world(&mut w, Worlds::take_over);
    assert_eq!(world(&mut w, |x, _| (x.is_typing(), x.peek("o.md").map(|t| t.len()))), (false, Some(5_000)));
    world(&mut w, |x, _| x.person_edited("mine".to_string()));
    assert!(world(&mut w, |x, _| x.edited));
    world(&mut w, Worlds::save_editor);
    assert!(write(&mut w, "o.md", "ai", AI).is_err());
}

// ---- What is there and cannot be read ----

#[test]
fn a_world_that_cannot_be_read_is_left_as_it_is_and_said() {
    let w = window();
    put(&w, "world/wbroken/world.json", "{ this is no JSON");
    put(&w, "world/wempty/files/a.js", "1");
    put(&w, "world/wgood/world.json", "{\"id\":\"wgood\",\"title\":\"Good\",\"updated\":5}");
    put(&w, "world/wmoved/world.json", "{\"id\":\"wgood\",\"title\":\"Copied by hand\",\"updated\":9}");
    let mut w = again(&w);
    let (list, unsaid) = world(&mut w, |x, _| (x.list.clone(), x.unsaid.clone()));
    let listed: Vec<(&str, &str)> = list.iter().map(|w| (w.id.as_str(), w.title.as_str())).collect();
    assert_eq!(listed, [("wmoved", "Copied by hand"), ("wgood", "Good")], "each is its folder's");
    assert_eq!(unsaid.len(), 1);
    assert!(unsaid[0].contains("world/wbroken"), "{unsaid:?}");
    assert_eq!(file(&w, "world/wbroken/world.json").as_deref(), Some("{ this is no JSON"));
}

#[test]
fn a_world_read_only_in_part_is_kept_beside_itself_before_it_is_written_over() {
    let w = window();
    let there = "{\"id\":\"w1\",\"title\":\"Part\",\"newer\":1,\"boards\":[{\"id\":\"b1\",\"title\":\"One\"},{\"title\":5,\"no\":\"id\"}]}";
    put(&w, "world/w1/world.json", there);
    let mut w = again(&w);
    assert!(world(&mut w, |x, app| x.open_world(app, "w1")));
    write(&mut w, "a.js", "1", YOU).expect("written");
    write(&mut w, "b.js", "1", YOU).expect("written");
    assert_eq!(file(&w, "world/w1/world.unread.json").as_deref(), Some(there));
    let kept = world_codec::decode(file(&w, "world/w1/world.json").as_deref()).expect("a world");
    assert_eq!(kept.boards.len(), 1);
    // One that reads whole leaves nothing beside it.
    let mut w = made("Whole");
    write(&mut w, "a.js", "1", YOU).expect("written");
    let id = id(&mut w);
    assert_eq!(file(&w, &format!("world/{id}/world.unread.json")), None);
}

#[test]
fn a_desk_that_cannot_be_read_is_left_as_it_is_and_said() {
    let w = window();
    put(&w, "world/w1/world.json", "{\"id\":\"w1\",\"title\":\"One\"}");
    put(&w, "world/w1/desk.json", "[not a desk");
    let mut w = again(&w);
    world(&mut w, |x, app| {
        x.open_world(app, "w1");
        let said = "The desk in world/w1/desk.json cannot be read by this version: it is left as it is, and this one is not kept.";
        assert!(x.unsaid.iter().any(|s| s == said), "{:?}", x.unsaid);
        x.desk.open(&BuiltInApp::Files.app());
        x.desk.flush();
    });
    assert_eq!(file(&w, "world/w1/desk.json").as_deref(), Some("[not a desk"));
    // One with a window of a newer version's keeps it beside itself.
    let newer = "{\"windows\":[{\"app\":\"files\"},{\"app\":\"painter\"}],\"front\":\"files\"}";
    put(&w, "world/w1/desk.json", newer);
    let mut w = again(&w);
    world(&mut w, |x, app| {
        x.open_world(app, "w1");
        assert_eq!(x.desk.desk.windows.len(), 1);
        x.desk.open(&BuiltInApp::Terminal.app());
        x.desk.flush();
    });
    assert_eq!(file(&w, "world/w1/desk.unread.json").as_deref(), Some(newer));
    assert!(file(&w, "world/w1/desk.json").expect("a desk").contains("terminal"));
}

/// One that is there and gives no word as its world opens is no empty desk: it stands as it was, and is read once it can be (B1103).
#[cfg(unix)]
#[test]
fn a_desk_that_gives_no_word_as_its_world_opens_is_not_written_over() {
    let w = window();
    put(&w, "world/w1/world.json", "{\"id\":\"w1\",\"title\":\"One\"}");
    put(&w, "world/w1/desk.json", "{\"windows\":[{\"app\":\"files\"}],\"front\":\"files\"}");
    let at = w.hands.app.folder.as_ref().expect("a folder").file_path("world/w1/desk.json").expect("its place");
    let (away, link) = (at.with_extension("away"), std::path::Path::new("nowhere"));
    std::fs::rename(&at, &away).expect("away");
    std::os::unix::fs::symlink(link, &at).expect("a link to nothing");
    let mut w = again(&w);
    world(&mut w, |x, app| {
        x.open_world(app, "w1");
        assert!(x.unsaid.iter().any(|s| s.contains("could not be read just now")), "{:?}", x.unsaid);
        x.desk.open(&BuiltInApp::Terminal.app());
        x.desk.flush();
    });
    assert_eq!(std::fs::read_link(&at).expect("it stands"), link);
    std::fs::rename(&away, &at).expect("back");
    let mut w = again(&w);
    world(&mut w, |x, app| {
        x.open_world(app, "w1");
        assert_eq!(x.desk.desk.windows.len(), 1);
    });
}

/// Every file this version reads only in part is kept, not the first alone: a newer version writes one after each sync.
#[test]
fn each_world_read_only_in_part_is_kept_once() {
    let w = window();
    let there = |n: i32| {
        format!(
            "{{\"id\":\"w1\",\"title\":\"Part {n}\",\"boards\":[{{\"id\":\"b1\",\"title\":\"One\"}},{{\"title\":5}}]}}"
        )
    };
    let mut kept = Vec::new();
    for n in [1, 2, 2, 1, 3] {
        put(&w, "world/w1/world.json", &there(n));
        let mut again = again(&w);
        assert!(world(&mut again, |x, app| x.open_world(app, "w1")));
        write(&mut again, "a.js", "1", YOU).expect("written");
        let root = w.hands.app.folder.as_ref().expect("a folder");
        let beside = root.list("world/w1").expect("listed").into_iter().filter(|f| f.contains("unread"));
        kept = beside.map(|f| file(&w, &format!("world/w1/{f}")).expect("text")).collect();
    }
    kept.sort();
    assert_eq!(kept, [there(1), there(2), there(3)]);
}

/// The log is read whole, however long: what is read of it is its end, and not its first sixteen megabytes.
#[test]
fn a_long_log_is_read_to_its_end() {
    let w = window();
    put(&w, "world/w1/world.json", "{\"id\":\"w1\",\"title\":\"One\"}");
    let line =
        |n: usize| format!("{{\"t\":{n},\"kind\":\"write\",\"by\":\"you\",\"text\":\"{}\"}}\n", "x".repeat(1_000));
    let log: String = (1..=18_000).map(line).collect();
    assert!(log.len() > 16 * 1024 * 1024);
    put(&w, "world/w1/log.jsonl", &log);
    let mut w = again(&w);
    let last = world(&mut w, |x, app| {
        x.open_world(app, "w1");
        x.activity.iter().map(|e| e.t).max()
    });
    assert_eq!(last, Some(18_000));
}

/// A pool read again is another one to a script, though it is as large and may stand where the last did.
#[test]
fn a_script_reads_the_pool_as_it_was_read_last() {
    let mut w = made("Pool");
    let first = w.hands.app.builder.cards.cards()[0].clone();
    for name in ["Paper Lantern", "Quiet Spring", "Jar of Wishes"] {
        let mut cards = w.hands.app.builder.cards.cards().to_vec();
        cards[0].name = name.into();
        let loads = w.hands.app.builder.loads;
        w.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(cards));
        assert_eq!(w.hands.app.builder.loads, loads + 1);
        js(&mut w, &format!("print(ygo.card({}).name)", first.id.0)).expect("it runs");
        assert!(says(&mut w, LineKind::Out, name), "{name}: {:?}", terminal(&mut w));
    }
}

/// A picture a run saved is the same picture under another name, and a file past what the editor reads is all there.
#[test]
fn a_file_that_is_not_text_is_renamed_byte_for_byte() {
    let mut w = made("Files");
    let id = id(&mut w);
    let folder = format!("world/{id}/files");
    let picture: Vec<u8> = (0..=255).chain([0xC3, 0x28, 0xFF]).collect();
    let long = "y".repeat(16 * 1024 * 1024 + 10);
    let root = w.hands.app.folder.clone().expect("a folder");
    root.write(&format!("{folder}/hands.png"), &picture).expect("written");
    root.write(&format!("{folder}/long.txt"), long.as_bytes()).expect("written");
    world(&mut w, |x, app| {
        x.refresh(app);
        assert_eq!(x.rename(app, "hands.png", "out/hands.png"), Ok("Renamed hands.png to out/hands.png.".to_string()));
        assert!(x.rename(app, "long.txt", "longer.txt").is_ok());
        assert_eq!(x.files, ["README.md", "longer.txt", "out/hands.png"]);
    });
    assert_eq!(root.read(&format!("{folder}/out/hands.png")).expect("there"), picture);
    assert_eq!(root.size(&format!("{folder}/longer.txt")).expect("there"), 16 * 1024 * 1024 + 10);
    assert!(root.read(&format!("{folder}/hands.png")).is_err());
}

/// Written on a Mac, such a file could not come to the same world on a PC (B572).
#[test]
fn a_name_windows_has_no_files_of_is_refused_on_every_system() {
    let mut w = made("Files");
    for path in ["con.js", "sub/AUX/a.js", "a."] {
        let said = Err(format!(
            "Windows has no files named \u{201c}{path}\u{201d}, and this world may be opened there: choose another name."
        ));
        assert_eq!(write(&mut w, path, "1", YOU).map(|_| String::new()), said);
        assert_eq!(world(&mut w, |x, app| x.rename(app, "README.md", path)), said);
    }
    write(&mut w, "console.js", "1", YOU).expect("written");
}

// ---- Files ----

#[test]
fn a_file_is_renamed_deleted_and_shown() {
    let mut w = made("Files");
    write(&mut w, "a.js", "1", YOU).expect("written");
    write(&mut w, "sub/b.js", "2", YOU).expect("written");
    world(&mut w, |x, app| {
        assert_eq!(x.files, ["README.md", "a.js", "sub/b.js"]);
        assert_eq!(x.size_of("a.js"), Some(1));
        assert_eq!(x.rename(app, "a.js", "sub/b.js"), Err("There is a sub/b.js already.".to_string()));
        assert_eq!(x.rename(app, "none.js", "c.js"), Err("There is no none.js.".to_string()));
        x.show_file(Some("a.js".to_string()));
        x.person_edited("typed and not saved".to_string());
        assert_eq!(x.rename(app, "a.js", "c.js"), Ok("Renamed a.js to c.js.".to_string()));
        assert_eq!(
            (x.editor_path.as_deref(), x.editor_text.as_str(), x.edited),
            (Some("c.js"), "typed and not saved", true)
        );
        x.save_editor(app);
        assert_eq!(x.peek("c.js").as_deref(), Some("typed and not saved"));
        assert_eq!(x.delete(app, "c.js", YOU), Ok("Deleted c.js.".to_string()));
        assert_eq!(x.editor_path.as_deref(), Some("README.md"));
        assert_eq!(x.delete(app, "c.js", YOU), Err("There is no c.js.".to_string()));
        assert_eq!(x.files, ["README.md", "sub/b.js"]);
        let texts: Vec<String> = x.activity.iter().rev().take(3).map(|e| e.text.clone()).collect();
        assert_eq!(texts, ["Deleted c.js", "Wrote c.js (1 lines)", "Renamed a.js to c.js"]);
    });
}

#[test]
fn the_app_s_own_folder_is_read_and_written_where_it_lives() {
    struct Shelf;
    impl WorldMount for Shelf {
        fn prefix(&self) -> &'static str {
            "lib/shelf/"
        }
        fn dir(&self) -> String {
            "shelf".into()
        }
        fn readable(&self, rel: &str) -> bool {
            rel != "secret.js"
        }
        fn writable(&self, rel: &str) -> bool {
            rel.rsplit_once('.').is_some_and(|(_, ending)| ending == "js")
        }
        fn refuse(&self, rel: &str, by: &str) -> Option<String> {
            (by == AI && rel == "kept.js").then(|| "Nobody asked for it.".to_string())
        }
        fn listed(&self, _: &App) -> Vec<String> {
            vec!["kept.js".to_string(), "more.js".to_string()]
        }
        fn changed(&self, _: &mut App, rel: &str, _: &str, deleted: bool) -> Option<String> {
            Some(format!("{} {rel}", if deleted { "Dropped" } else { "Compiled" }))
        }
    }
    let mut w = made("Mounts");
    put(&w, "shelf/kept.js", "'from the shelf'");
    put(&w, "shelf/secret.js", "'hidden'");
    let id = id(&mut w);
    put(&w, &format!("world/{id}/files/lib/shelf/shadow.js"), "1");
    world(&mut w, |x, app| {
        x.mounts.push(Box::new(Shelf));
        x.refresh(app);
        assert_eq!(
            x.files,
            ["README.md", "lib/shelf/kept.js", "lib/shelf/more.js"],
            "a copy of its own never stands before it"
        );
        assert_eq!(x.peek("lib/shelf/kept.js").as_deref(), Some("'from the shelf'"));
        assert_eq!((x.peek("lib/shelf/secret.js"), x.size_of("lib/shelf/secret.js")), (None, None));
        assert_eq!(x.write(app, "lib/shelf/kept.js", "1", AI), Err("Nobody asked for it.".to_string()));
        let own = "lib/shelf/ holds the app's own files: ";
        let why = "write lib/shelf/a.txt as one of them, or somewhere else in the world.";
        assert_eq!(x.write(app, "lib/shelf/a.txt", "1", YOU), Err(format!("{own}{why}")));
        let why = "lib/shelf/a.txt is not one a world deletes.";
        assert_eq!(x.delete(app, "lib/shelf/a.txt", YOU), Err(format!("{own}{why}")));
        let wrote = x.write(app, "lib/shelf/new.js", "1", YOU);
        assert_eq!(wrote, Ok(Written::Done("Wrote lib/shelf/new.js: 1 lines.\nCompiled new.js".to_string())));
        assert_eq!(x.delete(app, "lib/shelf/new.js", YOU), Ok("Deleted lib/shelf/new.js.\nDropped new.js".to_string()));
        let last = x.terminal.last().expect("a line");
        assert_eq!((last.kind, last.text.as_str()), (LineKind::Note, "Compiled new.js"));
        let kept = Err("The app's own files keep their names.".to_string());
        assert_eq!(x.rename(app, "lib/shelf/kept.js", "mine.js"), kept);
        assert_eq!(x.rename(app, "README.md", "lib/shelf/read.js"), kept);
    });
    let run = js(&mut w, "print(ygo.use('lib/shelf/kept.js')); ygo.use('lib/shelf/secret.js')").expect("it ran");
    assert_eq!(run.record.out, "from the shelf\n");
    assert!(run.record.err.contains("there is no lib/shelf/secret.js"), "{}", run.record.err);
}

#[test]
fn an_app_s_code_saved_from_the_editor_is_its_next_version() {
    let mut w = made("Apps");
    let root = w.hands.app.folder.clone().expect("a folder");
    let folder = format!("world/{}", id(&mut w));
    let store = neue_script::store::AppStore::new(&root, &folder);
    store
        .make(&AppManifest { name: "Hand odds".to_string(), ..AppManifest::new("hand-odds") }, "// v1", 1)
        .expect("made");
    world(&mut w, |x, app| {
        x.desk.refresh_apps();
        assert!(x.desk.is_new(&x.desk.apps[0]));
        x.show_file(Some("apps/hand-odds/main.js".to_string()));
        assert_eq!(x.editor_text, "// v1");
        x.person_edited("// v2".to_string());
        x.save_editor(app);
        assert_eq!((x.desk.apps[0].version, x.edited), (2, false));
        assert!(x.write(app, "apps/hand-odds/main.js", "// v3", AI).is_err());
        x.show_file(Some("README.md".to_string()));
        let saved = x.write(app, "apps/hand-odds/main.js", "// v3", YOU);
        assert_eq!(saved, Ok(Written::Done("Saved Hand odds as v3.".to_string())));
        assert_eq!((x.editor_path.as_deref(), x.editor_text.as_str()), (Some("apps/hand-odds/main.js"), "// v3"));
        assert_eq!(x.activity.last().and_then(|e| e.app.as_deref()), Some("hand-odds"));
        x.desk.open(&x.desk.apps[0].app_ref());
        assert!(!x.desk.is_new(&x.desk.apps[0]));
    });
    assert_eq!(store.versions("hand-odds"), [2, 1]);
}

#[test]
fn boards_are_taken_down_and_only_so_many_are_kept() {
    let mut w = made("Boards");
    let run = js(&mut w, "for (var i = 0; i < 24; i++) ygo.show.stat({value: String(i), label: 'n'}, {id: 'b' + i});")
        .expect("it ran");
    assert_eq!(run.boards.len(), 24);
    js(&mut w, "for (var i = 24; i < 48; i++) ygo.show.stat({value: String(i), label: 'n'}, {id: 'b' + i});")
        .expect("it ran");
    js(&mut w, "for (var i = 48; i < 72; i++) ygo.show.stat({value: String(i), label: 'n'}, {id: 'b' + i});")
        .expect("it ran");
    world(&mut w, |x, app| {
        let ids =
            |x: &Worlds| x.open.as_ref().map(|w: &World| w.boards.iter().map(|b| b.id.clone()).collect::<Vec<_>>());
        let there = ids(x).expect("a world");
        assert_eq!((there.len(), there[0].as_str(), x.selected_board.as_deref()), (60, "b12", Some("b71")));
        assert_eq!(x.remove_board(app, "b12", YOU), Ok("Took down b12.".to_string()));
        assert_eq!(x.remove_board(app, "b12", YOU), Err("There is no board b12.".to_string()));
        assert_eq!(ids(x).expect("a world").len(), 59);
    });
}

/// A World somebody else wrote, its files made bad: each is opened and drawn, or left and said, within a moment.
#[test]
fn a_world_of_broken_files_is_drawn_or_left() {
    let mut w = window();
    common::worlds::seed(&mut w.hands.app, false);
    let id = id(&mut w);
    world(&mut w, |x, _| {
        x.desk.open(&BuiltInApp::Terminal.app());
        x.desk.open(&BuiltInApp::Files.app());
        x.desk.flush();
    });
    let [kept, desk] = ["world.json", "desk.json"].map(|name| format!("world/{id}/{name}"));
    let good = [&kept, &desk].map(|at| file(&w, at).expect("written"));
    let mut dice = Dice(hurt::seed());
    for n in 0..hurt::cases(40) {
        for (at, good) in [&kept, &desk].into_iter().zip(&good) {
            let bad = hurt::spoilt(&mut dice, std::slice::from_ref(good));
            put(&w, at, if dice.of(3) == 0 { good } else { &bad });
        }
        let begun = Instant::now();
        let mut next = again(&w);
        world(&mut next, |x, app| x.open_world(app, &id));
        next.hands.app.go(neue_pages::shell::PageId::World, None);
        next.settled();
        assert!(begun.elapsed() < Duration::from_secs(10), "{n} took {:?}", begun.elapsed());
    }
}
