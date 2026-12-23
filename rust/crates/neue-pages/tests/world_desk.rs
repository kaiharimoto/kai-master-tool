//! The World's desk and Ai's avatar on it held to Kotlin's: the made-up steps of `fixtures/world/desk.json`, which
//! `WorldDeskFixtureTest` answered, taken here, and every line they say the same.

mod common;

use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use common::window::Window;
use neue_core::world::desk::app_ref::AppRef;
use neue_core::world::desk::avatar_pilot::AiDoes;
use neue_core::world::desk::avatar_target::Anchor;
use neue_core::world::desk::desk_codec;
use neue_core::world::desk::desk_model::Desk;
use neue_core::world::desk::focus_policy::FocusDecision;
use neue_core::world::desk::geometry::{DeskPoint, DeskRect};
use neue_core::world::world::{Board, BoardKind, YOU};
use neue_core::world::world_api::Shown;
use neue_pages::builder::Form;
use neue_pages::shell::PageId;
use neue_pages::world::desk::Avatar;
use neue_pages::world::{WorldDesk, Worlds, Written};
use serde_json::Value;

/// A length to a thousandth, as Kotlin's half writes it.
fn four(v: f64) -> String {
    let said = format!("{:.3}", (v * 1000.0 + 0.5).floor() / 1000.0);
    if said == "-0.000" { "0.000".to_string() } else { said }
}

/// One of an enumeration, as both languages can write it.
fn word(of: impl std::fmt::Debug) -> String {
    format!("{of:?}").to_lowercase()
}

fn numbers<const N: usize>(text: &str) -> [f64; N] {
    let all: Vec<f64> = text.split(',').map(|n| n.parse().expect("a number")).collect();
    all.try_into().expect("so many")
}

fn rect(text: &str) -> DeskRect {
    let [x, y, w, h] = numbers(text);
    DeskRect::new(x, y, w, h)
}

fn point(text: &str) -> DeskPoint {
    let [x, y] = numbers(text);
    DeskPoint::new(x, y)
}

fn anchor(name: &str) -> Anchor {
    match name {
        "HOME" => Anchor::Home,
        "ICON" => Anchor::Icon,
        "CELL" => Anchor::Cell,
        "TITLE" => Anchor::Title,
        "CARET" => Anchor::Caret,
        "LINE" => Anchor::Line,
        "BODY" => Anchor::Body,
        "WIDGET" => Anchor::Widget,
        _ => panic!("{name}"),
    }
}

fn does(what: &str, of: &str) -> AiDoes {
    let (of, odds) = (of.to_string(), "Odds".to_string());
    match what {
        "start" => AiDoes::TurnStart,
        "write" => AiDoes::Write(of),
        "run" => AiDoes::Run(of),
        "tool" => AiDoes::Tool(of, Some("few words".into())),
        "show" => AiDoes::Show(of, Some("A page".into())),
        "made" => AiDoes::MakeApp(of, odds),
        "app" => AiDoes::OpenApp(of, odds),
        "press" => AiDoes::Press(of, odds, "draw".into()),
        "read" => AiDoes::Read(AppRef::parse("editor").expect("an app"), of),
        "ask" => AiDoes::Question,
        "end" => AiDoes::TurnEnd,
        _ => panic!("{what}"),
    }
}

/// The avatar's loop as a window calls it, a look every 16 ms.
struct Walk {
    state: Avatar,
    now: i64,
    lines: Vec<String>,
}

impl Walk {
    fn say(&mut self, what: &str) {
        let s = &self.state;
        let stands: Vec<&str> =
            ["editor", "terminal", "browser", "app:odds"].into_iter().filter(|app| s.stands_at(app)).collect();
        let said = s.outcome.as_ref().map_or("-".into(), |o| format!("{} {}", word(o.kind), o.text()));
        let line = format!(
            "{what}: {} at {}{}{} doing {} stands {} said {said}",
            s.status(),
            s.at().unwrap_or("-"),
            if s.home() { " home" } else { "" },
            if s.asleep() { " asleep" } else { "" },
            s.doing.as_ref().map_or("-".into(), |d| d.text()),
            stands.join(","),
        );
        self.lines.push(line);
    }

    fn pose(&self) -> String {
        let p = self.state.pose;
        // The other half keeps where it is in single numbers.
        let at = |v: f64| four(f64::from(v as f32));
        let more = |v: f32| four(f64::from(v));
        let (lean, squash, shows) = (more(p.lean), more(p.squash), more(p.alpha));
        format!("{},{} lean {lean} squash {squash} shows {shows}", at(p.at.x), at(p.at.y))
    }

    fn go(&mut self, ms: i64, every: usize) {
        let end = self.now + ms;
        let mut frames = 0;
        while self.now < end {
            if self.state.wakes().is_some_and(|due| due <= self.now) {
                self.state.tick(self.now, 0);
                let then = self.state.wakes().map(|due| due - self.now);
                if then != Some(16) || frames % every == 0 {
                    let after = then.map_or("-".into(), |ms| ms.to_string());
                    let line = format!("  {} {} then {after} {}", self.now, self.pose(), self.state.status());
                    self.lines.push(line);
                }
                frames += 1;
            }
            self.now += 16;
        }
        self.lines.push(format!("  {frames} frames"));
    }
}

fn walk(steps: &[String]) -> Vec<String> {
    let mut state = Avatar::default();
    state.shown = true;
    let mut w = Walk { state, now: 1_000, lines: Vec::new() };
    let mut desk = Desk::default();
    for step in steps {
        let a: Vec<&str> = step.split('|').collect();
        match a[0] {
            "rect" => {
                w.state.report(Some(a[1]).filter(|a| !a.is_empty()), anchor(a[2]), rect(a[3]), a.get(4).copied());
            }
            "open" => {
                let windows: Vec<String> = a[1].split(',').map(|app| format!(r#"{{"app":"{app}"}}"#)).collect();
                let front = a[1].rsplit(',').next().expect("one");
                desk = desk_codec::decode(Some(&format!(r#"{{"windows":[{}],"front":"{front}"}}"#, windows.join(","))));
                assert_eq!(desk.windows.len(), windows.len());
            }
            "on" => {
                let decision = match a.get(3) {
                    Some(&"BEHIND") => FocusDecision::Behind,
                    Some(&"MARK") => FocusDecision::Mark,
                    _ => FocusDecision::Raise,
                };
                w.state.on(&does(a[1], a.get(2).unwrap_or(&"")), &desk, decision, 0);
            }
            "go" => w.go(a[1].parse().expect("so long"), a[2].parse().expect("every")),
            "skip" => w.state.skip(),
            "bounds" => w.state.bounds = Some(rect(a[1])),
            "less" => w.state.reduced = a[1] == "true",
            "hold" => w.state.hold(point(a[1])),
            "drop" => w.state.let_go(),
            "forget" => w.state.targets.forget(a[1]),
            "ran" => w.state.ran(a[1], if a[2] == "true" { Ok(()) } else { Err(a[3]) }, 0),
            "pose" => {
                w.state.freeze(point(a[1]), point(a[2]), a[3].parse().expect("a share"), (a[4], Some(a[5])), None);
                w.lines.push(format!("  posed {}", w.pose()));
            }
            _ => panic!("{step}"),
        }
        w.say(step);
    }
    w.lines
}

fn desk(steps: &[String]) -> Vec<String> {
    let mut w = Window::bare(Form::Desk, (1366, 768), 1.0);
    w.hands.app.update_settings(|s| {
        s.world.typing = 0;
        s.world.follow = true;
        s.world.pinned = vec!["files".into(), "editor".into()];
    });
    w.hands.app.with(|x: &mut Worlds, app| x.create(app, "Lamps", None, YOU));
    let id = w.hands.app.with(|x: &mut Worlds, _| x.open.as_ref().expect("a world").id.clone());
    let to = |key: &str| AppRef::parse(key).expect("an app");
    let mut lines = Vec::new();
    for step in steps {
        std::thread::sleep(Duration::from_millis(2));
        let a: Vec<&str> = step.split('|').collect();
        w.hands.app.go(PageId::Builder, None);
        if a[0] == "follow" {
            w.hands.app.update_settings(|s| s.world.follow = a[1] == "true");
        }
        if a[0] == "app" {
            let root = w.hands.app.folder.as_ref().expect("a folder");
            let at = format!("world/{id}/apps/{}", a[1]);
            root.create_dir(&at).expect("made");
            root.write(&format!("{at}/app.json"), a[2].as_bytes()).expect("written");
            root.write(&format!("{at}/main.js"), b"app.view = function () { return []; };").expect("written");
        }
        w.hands.app.with(|x: &mut Worlds, app| match a[0] {
            "ai" => x.arrive_now(app, &to(a[1]), &does(a[2], a[3])),
            "open" => x.desk.open(&to(a[1])),
            "toggle" => x.desk.toggle(&to(a[1])),
            "focus" => x.desk.focus(a[1]),
            "close" => x.desk.close(a[1]),
            "cycle" => x.desk.cycle(a[1] == "on", a[2] == "held"),
            "let go" => x.desk.commit_switch(),
            "launcher" => x.desk.launcher_open = true,
            "idle" => {
                x.desk.touched();
                x.desk.last_input = x.now() - 60_000;
            }
            "follow" => {}
            "app" => x.desk.refresh_apps(),
            "made" => x.desk.ai_made_app(a[1], a[2], a[3] == "true"),
            "ran" => {
                let ok = if a[2] == "true" { Ok(()) } else { Err(a[3]) };
                let (ms, pages) = (a[4].parse().expect("so long"), a[5].parse().expect("so many"));
                x.desk.ran(a[1], ok, ms, pages, x.now(), a[6]);
            }
            "show" => {
                let payload = r#"{"value":"1","label":"x"}"#.to_string();
                let one = |id: &str| Shown {
                    id: Some(id.to_string()),
                    title: format!("Page {id}"),
                    kind: BoardKind::Stat,
                    payload: payload.clone(),
                    note: String::new(),
                };
                let shown: Vec<Shown> = a[1].split(',').map(one).collect();
                x.pin(app, &shown, Some("a.js"), a[2], true);
            }
            "ask" => x.waiting(app),
            "end" => x.leave(),
            "read" => x.desk.notices = x.desk.notices.read_all(),
            "hush" => x.desk.notices = x.desk.notices.dismiss(),
            _ => panic!("{step}"),
        });
        lines.push(step.clone());
        let forward = w.hands.app.going() == Some(PageId::World);
        lines.extend(w.hands.app.with(|x: &mut Worlds, _| said(&x.desk, forward)));
    }
    lines
}

/// The world's files, its editor and its boards, by the calls the pages and Ai's tools make.
fn holder(steps: &[String]) -> Vec<String> {
    let mut w = Window::bare(Form::Desk, (1366, 768), 1.0);
    w.hands.app.update_settings(|s| {
        s.world.typing = 0;
        s.world.follow = false;
    });
    let mut lines = Vec::new();
    for step in steps {
        let text = step.replace("\\n", "\n");
        let a: Vec<&str> = text.split('|').collect();
        if a[0] == "again" {
            let mut next = Window::bare(Form::Desk, (1366, 768), 1.0);
            next.hands.app.update_settings(|s| {
                s.world.typing = 0;
                s.world.follow = false;
            });
            next.hands.app.folder.clone_from(&w.hands.app.folder);
            // The folder it stands in goes with the last window over it.
            std::mem::swap(&mut next.dir, &mut w.dir);
            w = next;
        }
        std::thread::sleep(Duration::from_millis(2));
        let answer = w.hands.app.with(|x: &mut Worlds, app| {
            let quiet = Ok(String::new());
            let none = || "nothing".to_string();
            let wrote = |done: Result<Written, String>| {
                done.map(|w| match w {
                    Written::Done(said) => said,
                    Written::Typing => "typing".into(),
                })
            };
            match a[0] {
                "new" => {
                    x.create(app, a[1], Some(a[2].to_string()).filter(|s| !s.is_empty()), a[3]);
                    Ok(x.open.as_ref().expect("a world").title.clone())
                }
                "write" => wrote(x.write(app, a[1], a[3], a[2])),
                "big" => wrote(x.write(app, a[1], &"x".repeat(a[2].parse().expect("so many")), YOU)),
                "rename" => x.rename(app, a[1], a[2]),
                "delete" => x.delete(app, a[1], a[2]),
                "file" => {
                    x.show_file(Some(a[1].to_string()).filter(|p| !p.is_empty()));
                    quiet
                }
                "edit" => {
                    x.person_edited(a[1].to_string());
                    quiet
                }
                "save" => {
                    x.save_editor(app);
                    quiet
                }
                "look" => Ok(x.read(a[1]).unwrap_or_else(none)),
                "peek" => Ok(x.peek(a[1]).unwrap_or_else(none)),
                "size" => Ok(x.size_of(a[1]).map_or_else(none, |n| n.to_string())),
                "board" => {
                    let asked = Shown {
                        id: Some(a[1].to_string()).filter(|id| !id.is_empty()),
                        title: a[3].to_string(),
                        kind: BoardKind::Stat,
                        payload: a[6].to_string(),
                        note: a[4].to_string(),
                    };
                    x.put_board(app, &asked, a[2], a[5], false).map(|b| b.title)
                }
                "down" => x.remove_board(app, a[1], a[2]),
                "leave" => {
                    x.leave();
                    quiet
                }
                "again" => {
                    let id = x.list.iter().find(|w| w.title == a[1]).expect("it was kept").id.clone();
                    assert!(x.open_world(app, &id));
                    Ok(a[1].to_string())
                }
                _ => panic!("{step}"),
            }
        });
        lines.push(step.clone());
        lines.push(format!("  answer {}", answer.unwrap_or_else(|why| format!("no: {why}")).replace('\n', "\\n")));
        lines.extend(w.hands.app.with(|x: &mut Worlds, _| held(x)));
    }
    lines
}

fn held(x: &Worlds) -> Vec<String> {
    let open = x.open.as_ref();
    let list = |all: &[String]| format!("[{}]", all.join(", "));
    let short = |id: &str| id.split('-').next().unwrap_or(id).to_string();
    let words = |text: &str| text.chars().take(200).collect::<String>().replace('\n', "\\n");
    let worlds: Vec<String> = x.list.iter().map(|w| format!("{} of {}", w.title, or_dash(w.scope.as_ref()))).collect();
    let board = |b: &Board| {
        let place = format!("{:?},{:?} {:?}x{:?}", b.x, b.y, b.w, b.h);
        let from = or_dash(b.source.as_ref());
        format!("[{} {} {} {place} from {from} {} {}]", short(&b.id), b.kind, b.title, b.note, b.payload.len())
    };
    let boards: Vec<String> = open.map_or(Vec::new(), |w| w.boards.iter().map(board).collect());
    let last = x.activity.last().map_or("null".into(), |e| {
        let board = e.board.as_deref().map_or("-".into(), short);
        format!("{} by {} {} {board} {}", word(e.kind), e.by, or_dash(e.path.as_ref()), e.text)
    });
    let terminal: Vec<String> = x.terminal.iter().map(|l| format!("{} {}", word(l.kind), l.text)).collect();
    vec![
        format!(
            "  files {} open {} editor {} edited {} runs {}",
            list(&x.files),
            or_dash(open.and_then(|w| w.open.as_ref())),
            or_dash(x.editor_path.as_ref()),
            x.edited,
            x.run_blocked().unwrap_or("yes")
        ),
        format!("  text {}", words(&x.editor_text)),
        format!("  worlds {} picked {}", list(&worlds), x.selected_board.as_deref().map_or("none".into(), short)),
        format!("  boards {}", boards.join(" ")),
        format!("  told {}: {last}", x.activity.len()),
        format!("  terminal {}", terminal.join(" / ")),
    ]
}

fn or_dash(text: Option<&String>) -> &str {
    text.map_or("-", String::as_str)
}

fn said(d: &WorldDesk, forward: bool) -> Vec<String> {
    let k = &d.desk;
    let flag = |on: bool, words: &'static str| if on { words } else { "" };
    let list = |all: &[String]| format!("[{}]", all.join(", "));
    let sorted = |all: &[String]| {
        let mut all = all.to_vec();
        all.sort();
        list(&all)
    };
    let windows: Vec<String> = k
        .windows
        .iter()
        .map(|w| {
            let r = w.rect(&d.area).expect("a place");
            let at = |v: f64| four(f64::from(v as f32));
            let (down, touched) = (flag(w.minimised, " down"), flag(w.touched, " touched"));
            let place = format!("{},{} {}x{}", at(r.x), at(r.y), at(r.w), at(r.h));
            format!("{}[{place} by {} turn {}{down}{touched}]", w.app, w.by, w.turn)
        })
        .collect();
    let last = k.tabs.tabs.last().and_then(|t| t.group.clone());
    let tabs: Vec<String> = k
        .tabs
        .tabs
        .iter()
        .map(|t| {
            let mut said = format!("{}={} by {} turn {}{}", t.id, t.address, t.by, t.turn, flag(t.mark, " marked"));
            if t.group.is_some() {
                write!(said, " grouped {}", t.group == last).expect("written");
            }
            said
        })
        .collect();
    let tray: Vec<String> = d
        .notices
        .tray
        .iter()
        .map(|n| {
            let address = or_dash(n.address.as_ref());
            // Named after the moment it began.
            let address = if address.starts_with("world://runs/") { "a run" } else { address };
            let read = flag(n.read, " read");
            format!("[{} {} / {} / {address} x{}{read}]", word(n.kind), n.title, n.text, n.count)
        })
        .collect();
    let apps: Vec<String> = d.apps.iter().map(|a| format!("{}{}", a.slug, flag(d.is_new(a), "*"))).collect();
    let walked = d.switching.as_ref().map_or("-".into(), |s| format!("{} at {}", list(&s.order), s.at));
    vec![
        format!(
            "  front {} ai {} working {} turn {} pages {} apps {} last {} closed {}",
            or_dash(k.front.as_ref()),
            or_dash(k.ai.as_ref()),
            k.working,
            k.turn,
            k.facts.pages,
            sorted(&k.facts.apps),
            or_dash(k.facts.last.as_ref()),
            sorted(&k.closed_this_turn)
        ),
        format!("  windows {}", windows.join(" ")),
        format!("  tabs {} of {}", or_dash(k.tabs.selected.as_ref()), tabs.join(" ")),
        format!("  cells {} apps {}", list(&d.opening), list(&apps)),
        format!(
            "  notices {} toast {} unread {}",
            tray.join(" "),
            d.notices.toast.as_ref().map_or("-", |n| n.title.as_str()),
            d.notices.unread()
        ),
        format!(
            "  forward {forward} broken {} turn {} launcher {} walked {walked}",
            d.recede_broken,
            d.turn_since > 0,
            d.launcher_open
        ),
        format!(
            "  avatar {} at {} doing {} said {}",
            d.avatar.status(),
            d.avatar.at().unwrap_or("-"),
            d.avatar.doing.as_ref().map_or("-".into(), |d| d.text()),
            d.avatar.outcome.as_ref().map_or("-".into(), |o| o.text())
        ),
    ]
}

/// Every trace of a kind whose lines are not Kotlin's, with the first that differs.
fn wrong(kind: &str, take: fn(&[String]) -> Vec<String>) -> Vec<String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/world/desk.json");
    let all: Value = serde_json::from_str(&std::fs::read_to_string(file).expect("the traces")).expect("JSON");
    let texts = |v: &Value| -> Vec<String> {
        v.as_array().expect("a list").iter().map(|t| t.as_str().expect("text").to_string()).collect()
    };
    let mut wrong = Vec::new();
    let mut seen = 0;
    for trace in all.as_array().expect("a list") {
        let name = trace["name"].as_str().expect("a name");
        if !name.starts_with(kind) {
            continue;
        }
        seen += 1;
        let (kotlin, here) = (texts(&trace["lines"]), take(&texts(&trace["steps"])));
        let first = (0..kotlin.len().max(here.len())).find(|i| kotlin.get(*i) != here.get(*i));
        if let Some(i) = first {
            let before = kotlin[..i].iter().rfind(|l| !l.starts_with(' ')).map_or("", String::as_str);
            let (theirs, ours) = (or_dash(kotlin.get(i)), or_dash(here.get(i)));
            wrong.push(format!("{name}, line {i} after \u{201c}{before}\u{201d}\n  kotlin {theirs}\n  here   {ours}"));
        }
    }
    assert!(seen > 0, "no {kind} in the fixture");
    wrong
}

#[test]
fn ai_s_avatar_goes_where_kotlin_s_goes() {
    let wrong = wrong("walk: ", walk);
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_desk_does_as_kotlin_s_does() {
    let wrong = wrong("desk: ", desk);
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_world_s_files_and_boards_are_kept_as_kotlin_keeps_them() {
    let wrong = wrong("holder: ", holder);
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
