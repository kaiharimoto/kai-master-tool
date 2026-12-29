//! The World's desk and Ai's avatar on it held to Kotlin's: the made-up steps of `fixtures/world/desk.json`, which
//! `WorldDeskFixtureTest` answered, taken here, and every line they say the same.

use neue_pages_common as common;

use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::json::{self, Element};
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::avatar_pilot::AiDoes;
use neue_core::world::desk::avatar_status::AvatarStatus;
use neue_core::world::desk::avatar_target::Anchor;
use neue_core::world::desk::desk_codec;
use neue_core::world::desk::desk_model::Desk;
use neue_core::world::desk::focus_policy::FocusDecision;
use neue_core::world::desk::geometry::{DeskPoint, DeskRect};
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::desk::world_notices;
use neue_core::world::terminal_command::{self, TerminalCommand, TerminalHistory};
use neue_core::world::world::{AI, Board, BoardKind, YOU};
use neue_core::world::world_api::Shown;
use neue_core::world::world_codec;
use neue_core::world::world_limits::MAX_FILE;
use neue_pages::builder::Form;
use neue_pages::shell::{App, PageId};
use neue_pages::world::desk::Avatar;
use neue_pages::world::{LineKind, TermLine, WorldDesk, Worlds, Written};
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
            "{what}:{} {} at {}{}{} doing {} stands {} said {said}",
            if s.wakes() == Some(i64::MIN) { " told," } else { "" },
            s.status(),
            s.at().unwrap_or("-"),
            if s.home() { " home" } else { "" },
            if s.asleep() { " asleep" } else { "" },
            s.doing.as_ref().map_or("-".into(), AvatarStatus::text),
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
            "pin" => {
                app.update_settings(|s| s.world.pinned = a[1].split(',').map(str::to_string).collect());
                x.desk.pin(&app.settings().world.pinned);
                x.desk.open(&to(a[2]));
            }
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
#[allow(clippy::too_many_lines)] // A step's every word, each a line or two.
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
        let mut opened = None;
        let mut limit = 200;
        let mut waits = false;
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
                "run" | "tool" => {
                    let some = |at: usize| Some(a[at]).filter(|t| !t.is_empty());
                    let begun = if a[0] == "run" {
                        limit = a[5].parse().expect("so many");
                        x.run(app, some(1), some(2), some(3), 20, a[4])
                    } else {
                        let Ok(Element::Object(args)) = json::parse(a[2]) else { panic!("{step}") };
                        x.tool(app, a[1], &args, a[3])
                    };
                    waits = begun.is_ok();
                    begun.map(|()| String::new())
                }
                "go" => {
                    x.run_editor(app);
                    quiet
                }
                "line" => {
                    // The other half says where it would go: here it goes there.
                    match terminal_command::parse(a[1]) {
                        TerminalCommand::Open(at) => {
                            opened = Some(format!("  opens {}", at.format()));
                            x.line(LineKind::Command, neue_core::kotlin::trim(a[1]));
                        }
                        _ => x.type_line(app, a[1]),
                    }
                    quiet
                }
                "again" | "turn to" => {
                    let id = x.list.iter().find(|w| w.title == a[1]).expect("it was kept").id.clone();
                    assert!(x.open_world(app, &id));
                    Ok(a[1].to_string())
                }
                _ => panic!("{step}"),
            }
        });
        let until = Instant::now() + Duration::from_secs(20);
        let mut outcome = None;
        while on(&mut w, |x, app| {
            x.hear(app);
            outcome = x.outcome.take().or(outcome.take());
            x.running().is_some()
        }) {
            assert!(Instant::now() < until, "{step} never ended");
            std::thread::sleep(Duration::from_millis(2));
        }
        let answer = if waits { outcome.expect("an end").map(|o| o.words(limit)) } else { answer };
        lines.extend(opened);
        lines.push(step.clone());
        lines.push(format!("  answer {}", answer.unwrap_or_else(|why| format!("no: {why}")).replace('\n', "\\n")));
        lines.extend(w.hands.app.with(|x: &mut Worlds, _| held(x)));
    }
    lines.iter().map(|line| untimed(line)).collect()
}

/// `line` with how long a thing took, and what is named after when it ended, left out of it.
fn untimed(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find(|c: char| c.is_ascii_digit() || c == '.' || c == 'o') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let number = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').len();
        let ends = |unit: &str| {
            rest[number..].strip_prefix(unit).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric()))
        };
        // Past a second it is said in seconds, which is how long it took again.
        let unit = [" ms", " s"].into_iter().find(|unit| ends(unit));
        if number > 0
            && let Some(unit) = unit
        {
            out.push_str("N ms");
            rest = &rest[number + unit.len()..];
        } else if let Some(name) = rest.strip_prefix("out/").and_then(|r| r.split([' ', '/']).next())
            && let Some(end) = name.find(".log")
        {
            out.push_str("out/N.log");
            rest = &rest["out/".len() + end + ".log".len()..];
        } else {
            let one = number.max(1);
            out.push_str(&rest[..one]);
            rest = &rest[one..];
        }
    }
    out + rest
}

fn held(x: &Worlds) -> Vec<String> {
    let open = x.open.as_ref();
    let list = |all: &[String]| format!("[{}]", all.join(", "));
    let short = |id: &str| id.split('-').next().unwrap_or(id).to_string();
    let words = |text: &str| text.chars().take(200).collect::<String>().replace('\n', "\\n");
    let every: Vec<String> = x.list.iter().map(|w| format!("{} of {}", w.title, or_dash(w.scope.as_ref()))).collect();
    let board = |b: &Board| {
        let place = format!("{:?},{:?} {:?}x{:?}", b.x, b.y, b.w, b.h);
        let from = or_dash(b.source.as_ref());
        format!("[{} {} {} {place} from {from} {} {}]", short(&b.id), b.kind, b.title, b.note, b.payload.len())
    };
    let boards: Vec<String> = open.map_or(Vec::new(), |w| w.boards.iter().map(board).collect());
    let newest = x.activity.last().map_or("null".into(), |e| {
        let board = e.board.as_deref().map_or("-".into(), short);
        format!("{} by {} {} {board} {}", word(e.kind), e.by, or_dash(e.path.as_ref()), e.text)
    });
    let from = x.terminal.len().saturating_sub(12);
    let line = |l: &TermLine| format!("{} {}", word(l.kind), l.text.replace('\n', "\\n"));
    let terminal: Vec<String> = x.terminal[from..].iter().map(line).collect();
    let apps: Vec<String> = x.desk.desk.windows.iter().map(|w| w.app.clone()).collect();
    let pages: Vec<String> = x.desk.desk.tabs.tabs.iter().map(|t| t.address.clone()).collect();
    let toast = x.desk.notices.toast.as_ref().map_or("-".into(), |n| format!("{} / {}", n.title, n.text));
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
        format!("  worlds {} picked {}", list(&every), x.selected_board.as_deref().map_or("none".into(), short)),
        format!("  boards {}", boards.join(" ")),
        format!("  told {}: {newest}", x.activity.len()),
        format!("  terminal {}: {}", x.terminal.len(), terminal.join(" / ")),
        format!(
            "  windows {} toast {toast} said {} pages {}",
            list(&apps),
            x.desk.avatar.outcome.as_ref().map_or("-".into(), AvatarStatus::text),
            list(&pages)
        ),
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
    let latest = k.tabs.tabs.last().and_then(|t| t.group.clone());
    let tabs: Vec<String> = k
        .tabs
        .tabs
        .iter()
        .map(|t| {
            let mut said = format!("{}={} by {} turn {}{}", t.id, t.address, t.by, t.turn, flag(t.mark, " marked"));
            if t.group.is_some() {
                write!(said, " grouped {}", t.group == latest).expect("written");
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
            d.avatar.doing.as_ref().map_or("-".into(), AvatarStatus::text),
            d.avatar.outcome.as_ref().map_or("-".into(), AvatarStatus::text)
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

// ---- What only a clock shows ----

/// What a world remembers of what was done in it, while it is open.
const MAX_TOLD: usize = 500;

thread_local! {
    /// The wall's clock, set by a test on its own thread.
    static CLOCK: std::cell::Cell<i64> = const { std::cell::Cell::new(1_000_000) };
}

fn clock() -> i64 {
    CLOCK.get()
}

/// A desktop with a world of its own on that clock, Ai's avatar off.
fn clocked() -> Window {
    CLOCK.set(1_000_000);
    let mut w = Window::bare(Form::Desk, (1366, 768), 1.0);
    w.hands.app.update_settings(|s| {
        s.world.typing = 0;
        s.world.pinned = vec!["files".into()];
    });
    on(&mut w, |x, app| {
        (x.clock, x.desk.clock) = (clock, clock);
        x.create(app, "Lamps", None, YOU);
        x.desk.flush();
    });
    w
}

fn on<R>(w: &mut Window, does: impl FnOnce(&mut Worlds, &mut App) -> R) -> R {
    w.hands.app.with(does)
}

fn app_of(key: &str) -> AppRef {
    AppRef::parse(key).expect("an app")
}

fn file_of(w: &Window, at: &str) -> Option<String> {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.read(at).ok().map(|b| String::from_utf8(b).expect("text"))
}

#[test]
fn a_desk_is_written_a_moment_after_it_changed_and_before_another_world_s_is_read() {
    let mut w = clocked();
    let first = on(&mut w, |x, _| {
        assert_eq!(x.desk.wakes(), None);
        x.desk.focus("editor");
        assert_eq!(x.desk.wakes(), None, "nothing changed");
        x.desk.open(&app_of("editor"));
        assert_eq!(x.desk.wakes(), Some(1_000_400));
        CLOCK.set(1_000_100);
        x.desk.open(&app_of("terminal"));
        assert_eq!(x.desk.wakes(), Some(1_000_500), "from the last change");
        x.desk.touched();
        x.open.as_ref().expect("a world").id.clone()
    });
    let at = format!("world/{first}/desk.json");
    let kept = |w: &Window| file_of(w, &at).is_some_and(|t| t.contains("terminal"));
    assert!(!kept(&w));
    on(&mut w, |x, app| x.create(app, "Lakes", None, YOU));
    assert!(kept(&w));
    on(&mut w, |x, app| {
        assert!(x.desk.desk.windows.is_empty());
        assert!(x.open_world(app, &first));
        assert_eq!(x.desk.opening, ["editor", "terminal"]);
        assert_eq!(x.desk.wakes(), None);
    });
}

#[test]
fn another_world_s_desk_begins_with_nothing_of_this_one_s() {
    let mut w = clocked();
    let first = on(&mut w, |x, _| x.open.as_ref().expect("a world").id.clone());
    on(&mut w, |x, app| {
        for app in ["files", "editor", "terminal"] {
            x.desk.open(&app_of(app));
        }
        x.desk.cycle(true, true);
        x.desk.notify(Some(world_notices::waiting()));
        (x.desk.launcher_open, x.desk.tray_open, x.desk.selected_icon) = (true, true, Some("files".into()));
        x.desk.history = TerminalHistory::new(&["ls".to_string()]);
        x.desk.avatar.shown = true;
        CLOCK.set(clock() + 600_000);
        x.arrive(app, BuiltInApp::Library, &AiDoes::Write("a.js".into()));
        assert!(!x.desk.desk.is_open("library"));
        x.create(app, "Lakes", None, YOU);
        assert!(!x.desk.launcher_open && !x.desk.tray_open);
        assert!(x.desk.selected_icon.is_none() && x.desk.switching.is_none());
        assert_eq!((x.desk.notices.unread(), x.desk.opening.len()), (0, 0));
        assert_eq!(x.desk.history.up(), None);
        assert_eq!(x.desk.wakes(), None);
        assert!(x.open_world(app, &first));
        assert_eq!(x.desk.opening, ["editor", "terminal"], "the pinned one has a cell of its own");
    });
}

#[test]
fn the_desk_wakes_for_the_first_of_what_it_waits_for() {
    let mut w = clocked();
    on(&mut w, |x, _| {
        for app in ["files", "editor", "terminal"] {
            CLOCK.set(clock() + 10);
            x.desk.open(&app_of(app));
        }
        x.desk.flush();
        assert_eq!(x.desk.wakes(), None);
        CLOCK.set(2_000_000);
        x.desk.notify(Some(world_notices::waiting()));
        assert_eq!(x.desk.wakes(), Some(2_005_000), "a toast goes in its time");
        x.desk.cycle(true, true);
        assert_eq!(x.desk.wakes(), Some(2_000_200), "the strip comes first");
        CLOCK.set(2_000_200);
        assert_eq!(x.desk.wakes(), Some(2_005_000), "it is there");
        x.desk.notices = x.desk.notices.hold(true, clock());
        assert_eq!(x.desk.wakes(), None, "a toast under the pointer stays");
    });
}

#[test]
fn a_window_waits_for_ai_to_get_to_its_icon_and_no_longer_than_that() {
    let mut w = clocked();
    let write = |x: &mut Worlds, app: &mut App, to: BuiltInApp| x.arrive(app, to, &AiDoes::Write("a.js".into()));
    on(&mut w, |x, app| {
        CLOCK.set(2_000_000);
        // With nobody to see it get there, it opens at once.
        write(x, app, BuiltInApp::Editor);
        assert!(x.desk.desk.is_open("editor"));
        x.desk.avatar.shown = true;
        write(x, app, BuiltInApp::Editor);
        write(x, app, BuiltInApp::Terminal);
        assert!(!x.desk.desk.is_open("terminal"));
        x.desk.flush();
        assert_eq!(x.desk.wakes(), Some(2_000_700));
        // The next thing it does finds the last one's window there.
        write(x, app, BuiltInApp::Library);
        assert!(x.desk.desk.is_open("terminal") && !x.desk.desk.is_open("library"));
        // So does its turn's end.
        x.leave();
        assert!(!x.desk.desk.working);
        assert!(x.desk.desk.is_open("library"), "the last place it worked in is its answer");
        x.desk.flush();
        assert_eq!(x.desk.wakes(), None);
        app.update_settings(|s| s.world.avatar = false);
        write(x, app, BuiltInApp::Browser);
        assert!(x.desk.desk.is_open("browser"), "with its avatar off there is nothing to wait for");
    });
}

#[test]
fn a_cell_goes_to_the_pinned_as_soon_as_it_is_one() {
    let mut w = clocked();
    on(&mut w, |x, _| {
        x.desk.open(&app_of("editor"));
        x.desk.open(&app_of("files"));
        x.desk.open(&app_of("library"));
        assert_eq!(x.desk.opening, ["editor", "library"]);
        x.desk.pin(&["editor".to_string()]);
        assert_eq!(x.desk.opening, ["library", "files"]);
        x.desk.pin(&["editor".to_string()]);
        assert_eq!(x.desk.opening, ["library", "files"]);
    });
}

#[test]
fn ai_s_avatar_is_told_of_what_its_desk_is() {
    let mut w = clocked();
    let walked = |x: &mut Worlds, from: i64| {
        (0..400).for_each(|i| {
            x.desk.avatar.tick(from + i * 16, clock());
        });
        (x.desk.avatar.status().to_string(), x.desk.avatar.doing.as_ref().map(AvatarStatus::text))
    };
    on(&mut w, |x, app| {
        app.update_settings(|s| s.world.follow = false);
        x.desk.avatar.shown = true;
        let shown = Shown {
            id: Some("b1".into()),
            title: "One page".into(),
            kind: BoardKind::Stat,
            payload: r#"{"value":"1","label":"x"}"#.into(),
            note: String::new(),
        };
        x.pin(app, &[shown], None, AI, true);
        let (status, doing) = walked(x, 0);
        assert!(doing.as_deref().is_some_and(|d| d.contains("One page")), "{status} {doing:?}");
        x.waiting(app);
        assert_eq!(walked(x, 10_000).0, "Waiting on you");
        x.leave();
        assert_eq!(walked(x, 20_000), ("Asleep".to_string(), None));
        assert!(x.desk.avatar.asleep() && x.desk.avatar.wakes().is_none());
    });
}

#[test]
fn a_file_typed_in_the_editor_keeps_ai_s_windows_behind_it() {
    let mut w = clocked();
    on(&mut w, |x, app| {
        x.write(app, "a.js", "1", YOU).expect("a file");
        x.open_in_editor(app, "a.js");
        x.person_edited("12".into());
        CLOCK.set(clock() + 600_000);
        x.arrive_now(app, &app_of("terminal"), &AiDoes::Run("a.js".into()));
        assert_eq!(x.desk.desk.front.as_deref(), Some("editor"), "typing in it");
        x.desk.open(&app_of("files"));
        CLOCK.set(clock() + 600_000);
        x.arrive_now(app, &app_of("browser"), &AiDoes::Show("t1".into(), None));
        assert_eq!(x.desk.desk.front.as_deref(), Some("browser"), "not in the editor any more");
        x.desk.open(&app_of("editor"));
        x.save_editor(app);
        CLOCK.set(clock() + 600_000);
        x.arrive_now(app, &app_of("terminal"), &AiDoes::Run("a.js".into()));
        assert_eq!(x.desk.desk.front.as_deref(), Some("terminal"), "nothing of the person's waits in it");
    });
}

#[test]
fn a_run_of_ai_s_that_never_began_is_said_beside_it_while_it_works() {
    let mut w = clocked();
    let python = |x: &mut Worlds, app: &mut App, by: &str| {
        x.run(app, None, Some("print(1)"), Some("py"), 5, by).expect_err("it is off");
        x.desk.avatar.outcome.take().map(|o| (o.text(), x.desk.avatar.outcome_at))
    };
    on(&mut w, |x, app| {
        app.update_settings(|s| s.world.python = false);
        assert_eq!(python(x, app, YOU), None);
        CLOCK.set(3_000_000);
        x.arrive_now(app, &app_of("terminal"), &AiDoes::Run("a.py".into()));
        let (said, at) = python(x, app, AI).expect("it says so");
        assert_eq!((said.as_str(), at), ("Needs Python allowed", 3_000_000));
    });
}

#[test]
fn what_ai_does_is_said_from_when_it_began() {
    let mut avatar = Avatar::default();
    let desk = Desk::default();
    avatar.on(&AiDoes::TurnStart, &desk, FocusDecision::Raise, 10);
    assert_eq!(avatar.wakes(), None, "off the page it does not walk");
    avatar.shown = true;
    assert_eq!(avatar.wakes(), Some(i64::MIN));
    avatar.tick(0, 20);
    avatar.on(&AiDoes::Write("a.js".into()), &desk, FocusDecision::Raise, 30);
    (0..200).for_each(|i| {
        avatar.tick(i * 16, 1_000 + i * 16);
    });
    let since = avatar.doing_since;
    assert!(avatar.doing.is_some() && since > 1_000, "{since}");
    avatar.tick(100_000, 100_000);
    assert_eq!(avatar.doing_since, since, "it does the same still");
    let there = DeskPoint::new(1.0, 1.0);
    avatar.on(&AiDoes::TurnEnd, &desk, FocusDecision::Raise, 100_001);
    avatar.freeze(there, there, 1.0, ("Done", None), None);
    assert_eq!((avatar.wakes(), avatar.doing_since), (None, 0), "a picture's stands still");
}

#[test]
fn what_was_typed_goes_with_a_file_that_is_renamed() {
    let mut w = clocked();
    on(&mut w, |x, app| {
        x.write(app, "a.js", "1", YOU).expect("a file");
        x.show_file(Some("a.js".into()));
        x.person_edited("12".into());
        // Kotlin reads the file again, and what was typed is gone.
        x.rename(app, "a.js", "b.js").expect("renamed");
        assert_eq!((x.editor_path.as_deref(), x.editor_text.as_str(), x.edited), (Some("b.js"), "12", true));
        x.save_editor(app);
        assert_eq!(x.peek("b.js").as_deref(), Some("12"));
        x.rename(app, "b.js", "c.js").expect("renamed");
        assert!(!x.edited);
    });
}

#[test]
fn a_desk_with_something_this_build_does_not_read_is_kept_beside_itself() {
    let mut w = clocked();
    let id = on(&mut w, |x, _| x.open.as_ref().expect("a world").id.clone());
    let at = format!("world/{id}/desk.json");
    let root = w.hands.app.folder.clone().expect("a folder");
    let whole = r#"{"windows":[{"app":"editor"}],"icons":[{"app":"files","col":2,"row":1}]}"#;
    for (text, aside) in [
        (whole.to_string(), false),
        ("  ".to_string(), false),
        (whole.replace(r#"{"app":"files","col":2,"row":1}"#, "[7]"), true),
        (whole.replace(r#"{"app":"editor"}"#, "[7]"), true),
    ] {
        root.write(&at, text.as_bytes()).expect("written");
        on(&mut w, |x, app| assert!(x.open_world(app, &id)));
        let beside: Vec<String> = root
            .list(&format!("world/{id}"))
            .expect("the folder")
            .into_iter()
            .filter(|n| n.starts_with("desk.unread"))
            .collect();
        assert_eq!(!beside.is_empty(), aside, "{text}: {beside:?}");
        for name in beside {
            root.remove_file(&format!("world/{id}/{name}")).expect("removed");
        }
        on(&mut w, |x, _| {
            x.desk.open(&app_of("terminal"));
            x.desk.flush();
        });
        assert!(file_of(&w, &at).is_some_and(|t| t.contains("terminal")), "{text}");
    }
}

#[test]
fn worlds_stand_the_last_changed_first_and_are_read_again() {
    let mut w = clocked();
    let ids = on(&mut w, |x, app| {
        app.update_settings(|s| s.world.follow = false);
        CLOCK.set(clock() + 1_000);
        // Two made in one moment are two.
        x.create(app, "Lakes", None, YOU);
        x.create(app, "Rivers", None, YOU);
        x.list.iter().map(|w| w.id.clone()).collect::<Vec<_>>()
    });
    assert_ne!(ids[0], ids[1]);
    let titles = |x: &Worlds| x.list.iter().map(|w| w.title.clone()).collect::<Vec<_>>();
    // Changed from elsewhere, as a sync brings it: its words, a file of its own and its desk.
    let root = w.hands.app.folder.clone().expect("a folder");
    let mut other = on(&mut w, |x, _| {
        assert_eq!(titles(x), ["Rivers", "Lakes", "Lamps"]);
        x.open.clone().expect("a world")
    });
    (other.title, other.updated) = ("Streams".into(), 5);
    let write = |at: &str, text: &str| root.write(at, text.as_bytes()).expect("written");
    write(&format!("world/{}/world.json", other.id), &world_codec::encode(&other).expect("written"));
    write(&format!("world/{}/files/new.js", other.id), "1");
    write(&format!("world/{}/desk.json", other.id), r#"{"windows":[{"app":"library"}],"front":"library"}"#);
    root.create_dir("world/empty").expect("made");
    root.create_dir("world/w9").expect("made");
    write("world/w9/world.json", "nothing of the kind");
    on(&mut w, |x, app| {
        x.reload(app);
        assert_eq!(titles(x), ["Lakes", "Lamps", "Streams"]);
        assert_eq!(x.open.as_ref().map(|w| w.title.as_str()), Some("Streams"));
        assert_eq!(x.files, ["README.md", "new.js"]);
        assert_eq!(x.desk.desk.front.as_deref(), Some("library"));
        assert_eq!(x.unsaid, ["The world in world/w9 cannot be read by this version, and is left as it is."]);
        x.unsaid.clear();
        assert!(!x.open_world(app, "none"));
    });
    // The one open last is the one open next time, and what was not said is said.
    write("world/w8.txt", "no world");
    on(&mut w, |x, app| {
        x.unsaid.push("One thing.".into());
        assert!(x.open_world(app, &ids[1]));
    });
    neue_pages::world::keep(&mut w.hands.app);
    let settings = w.hands.app.settings().clone();
    assert_eq!(settings.world.open.as_deref(), Some(ids[1].as_str()));
    assert_eq!(w.hands.app.notes.said().map(neue_pages::shell::Note::words), Some("One thing."));
    let mut next = Window::bare(Form::Desk, (1366, 768), 1.0);
    next.hands.app.folder.clone_from(&w.hands.app.folder);
    next.hands.app.update_settings(|s| *s = settings);
    assert_eq!(on(&mut next, |x, _| x.open.as_ref().map(|w| w.title.clone())).as_deref(), Some("Lakes"));
}

#[test]
fn ai_s_typing_is_taken_over_or_skipped_and_goes_on_by_its_own_clock() {
    let mut w = clocked();
    on(&mut w, |x, app| {
        app.update_settings(|s| s.world.typing = 0);
        x.write(app, "o.js", "old", YOU).expect("a file");
        x.show_file(Some("o.js".into()));
        assert!(!x.type_on(app, 5), "nothing is typed");
        app.update_settings(|s| s.world.typing = 1);
        assert_eq!(x.types_at(), None);
        // As slow as it goes, a letter a frame; what stood in the editor makes way.
        assert_eq!(x.write(app, "t.js", "abcdef", AI), Ok(Written::Typing));
        assert_eq!((x.editor_path.as_deref(), x.editor_text.as_str()), (Some("t.js"), ""));
        assert!(x.type_on(app, 100));
        assert_eq!((x.editor_text.as_str(), x.types_at()), ("a", Some(116)));
        assert!(!x.type_on(app, 115));
        assert!(x.type_on(app, 116));
        assert_eq!((x.editor_text.as_str(), x.types_at()), ("ab", Some(132)));
        // A window that slept catches up, and does not hurry after.
        assert!(x.type_on(app, 132 + 16));
        assert_eq!((x.editor_text.as_str(), x.types_at()), ("abcd", Some(164)));
        assert!(x.type_on(app, 164));
        assert_eq!(x.editor_text, "abcde");
        x.desk.avatar.shown = true;
        x.desk.avatar.tick(0, 0);
        x.desk.avatar.tick(100_000, 0);
        let rested = x.desk.avatar.wakes();
        x.skip(app);
        assert_eq!((x.peek("t.js").as_deref(), x.is_typing()), (Some("abcdef"), false));
        assert!(rested != Some(i64::MIN) && x.desk.avatar.wakes() == Some(i64::MIN), "its way is cut short with it");
        // Skipped, it is Ai's still; taken over, it is not until Ai reads it.
        assert_eq!(x.write(app, "t.js", "123456", AI), Ok(Written::Typing));
        assert!(!x.taken_over);
        x.take_over(app);
        assert!(x.taken_over);
        assert_eq!(x.peek("t.js").as_deref(), Some("123456"));
        let theirs = "The person is editing t.js: read it again with world_read and send edits.";
        assert_eq!(x.write(app, "t.js", "7", AI), Err(theirs.to_string()));
        x.read("t.js");
        assert_eq!(x.write(app, "t.js", "", AI), Ok(Written::Done("Wrote t.js: 1 lines.".into())), "nothing to type");
        assert!(!x.taken_over, "a new thing is Ai's to type");
        x.write(app, "t.js", "89", AI).expect("begun");
        x.take_over(app);
        x.leave();
        assert!(!x.taken_over);
        x.write(app, "u.js", "1", AI).expect("begun");
        x.skip(app);
        x.show_file(Some("o.js".into()));
        x.write(app, "u.js", "22", AI).expect("begun");
        assert!(!x.edited);
        x.person_edited("no".into());
        x.save_editor(app);
        assert_eq!((x.edited, x.is_typing()), (false, true));
    });
}

#[test]
fn what_cannot_be_saved_says_so_in_the_terminal() {
    let mut w = clocked();
    on(&mut w, |x, app| {
        x.show_file(Some("../no.js".into()));
        x.save_editor(app);
        assert!(x.terminal.is_empty(), "nothing was typed");
        x.person_edited("1".into());
        x.save_editor(app);
        let last = x.terminal.last().expect("a line");
        assert!(last.kind == neue_pages::world::LineKind::Err && last.text.contains("is not a path inside the world"));
        x.open = None;
        for said in [x.delete(app, "a.js", YOU), x.rename(app, "a.js", "b.js"), x.remove_board(app, "b1", YOU)] {
            assert_eq!(said, Err("No world is open.".to_string()));
        }
        x.refresh(app);
        assert!(x.files.is_empty());
    });
}

#[test]
fn a_file_opens_where_it_belongs_and_what_was_typed_in_the_last_is_saved() {
    let mut w = clocked();
    on(&mut w, |x, app| {
        for (path, text) in [("a.js", "1"), ("b.js", "2"), ("notes.MD", "# Notes")] {
            x.write(app, path, text, YOU).expect("a file");
        }
        x.open_file(app, "a.js");
        x.person_edited("one".into());
        x.open_file(app, "a.js");
        assert_eq!((x.editor_text.as_str(), x.edited), ("one", true), "it is open already");
        x.open_file(app, "b.js");
        assert_eq!((x.editor_text.as_str(), x.edited, x.peek("a.js").as_deref()), ("2", false, Some("one")));
        assert_eq!(x.desk.desk.front.as_deref(), Some("editor"));
        let tabs = |x: &Worlds| {
            let t = &x.desk.desk.tabs;
            (t.current().map(|t| t.address.clone()).unwrap_or_default(), t.tabs.len())
        };
        CLOCK.set(7_000_000);
        x.open_file(app, "notes.MD");
        assert_eq!(x.editor_path.as_deref(), Some("b.js"), "a page is read in the Browser");
        assert_eq!(x.desk.desk.front.as_deref(), Some("browser"));
        let (notes, one) = tabs(x);
        assert!(notes.contains("notes.MD") && one == 1, "{notes}");
        assert_eq!(x.desk.desk.tabs.current().map(|t| t.opened), Some(7_000_000));
        x.open_address(&WorldAddress::Board("b1".into()));
        assert_eq!((tabs(x), x.selected_board.as_deref()), (("world://boards/b1".to_string(), 2), Some("b1")));
        x.open_file(app, "notes.MD");
        assert_eq!(tabs(x), (notes, 2), "the tab that has it");
        x.open_address(&WorldAddress::App("odds".into()));
        assert_eq!(x.desk.desk.front.as_deref(), Some("app:odds"));
        // Ai's typing is not taken away from it.
        app.update_settings(|s| s.world.typing = 1);
        x.write(app, "c.js", "123", AI).expect("begun");
        x.open_in_editor(app, "a.js");
        assert_eq!(x.editor_path.as_deref(), Some("c.js"));
        x.create(app, "Lakes", None, YOU);
        assert!(!x.is_typing() && x.editor_path.as_deref() == Some("README.md"));
    });
}

#[test]
fn a_world_says_whose_it_is() {
    let mut w = clocked();
    w.keep("d2", "Second Deck", &[0], None);
    on(&mut w, |x, app| {
        app.builder.deck_id = Some("d1".into());
        app.builder.name = "Lamp deck".into();
        let mut whose = |scope: &str| {
            x.create(app, "Of", Some(scope.to_string()).filter(|s| !s.is_empty()), YOU);
            x.scope_words(app)
        };
        assert_eq!(whose(""), None);
        assert_eq!(whose("deck:d1").as_deref(), Some("deck: Lamp deck"));
        assert_eq!(whose("deck:d2").as_deref(), Some("deck: a deck"));
        assert_eq!(whose("web:w1").as_deref(), Some("web"));
        assert_eq!(whose("other"), None);
    });
}

#[test]
fn closing_writes_what_waits_and_a_long_history_is_cut_from_its_start() {
    let mut w = clocked();
    on(&mut w, |x, app| {
        x.write(app, "a.js", "1", YOU).expect("a file");
        x.show_file(Some("a.js".into()));
        x.person_edited("2".into());
        x.desk.open(&app_of("terminal"));
    });
    neue_pages::world::keep(&mut w.hands.app);
    let id = on(&mut w, |x, _| x.open.as_ref().expect("a world").id.clone());
    assert_eq!(file_of(&w, &format!("world/{id}/files/a.js")).as_deref(), Some("2"));
    assert!(file_of(&w, &format!("world/{id}/desk.json")).is_some_and(|t| t.contains("terminal")));
    on(&mut w, |x, app| {
        for n in 0..MAX_TOLD + 20 {
            x.write(app, "n.txt", &n.to_string(), YOU).expect("a file");
        }
        assert_eq!(x.activity.len(), MAX_TOLD);
        let last = x.activity.last().map(|e| e.t);
        assert!(x.open_world(app, &id));
        assert_eq!((x.activity.len(), x.activity.last().map(|e| e.t)), (MAX_TOLD, last));
        x.reload(app);
        assert_eq!(x.list.len(), 1);
    });
}

fn shown(id: Option<&str>, title: &str, payload: &str) -> Shown {
    let (id, title) = (id.map(str::to_string), title.to_string());
    Shown { id, title, kind: BoardKind::Stat, payload: payload.into(), note: String::new() }
}

#[test]
fn a_world_opens_on_the_first_of_its_files_that_runs_else_the_first() {
    let mut w = clocked();
    let (runs, reads) = on(&mut w, |x, app| {
        let id = |x: &Worlds| x.open.as_ref().expect("a world").id.clone();
        let runs = id(x);
        CLOCK.set(2_000_000);
        x.create(app, "Lakes", None, YOU);
        (runs, id(x))
    });
    let root = w.hands.app.folder.clone().expect("a folder");
    for (id, path) in [(&runs, "b.js"), (&runs, "c.js"), (&reads, "a.txt")] {
        root.write(&format!("world/{id}/files/{path}"), b"1").expect("written");
    }
    on(&mut w, |x, app| {
        // Neither has been written in since it was made, so neither says which it was at.
        for (id, first) in [(&runs, "b.js"), (&reads, "README.md")] {
            x.picked = Some("c.js".into());
            assert!(x.open_world(app, id));
            assert_eq!((x.editor_path.as_deref(), x.picked.as_deref()), (Some(first), None));
        }
        assert!(!x.open_world(app, "none"));
    });
}

#[test]
fn two_worlds_made_in_one_millisecond_are_two() {
    let mut w = clocked();
    on(&mut w, |x, app| {
        x.create(app, "Lakes", None, YOU);
        x.create(app, "Ponds", None, YOU);
        let ids: Vec<&str> = x.list.iter().map(|w| w.id.as_str()).collect();
        assert_eq!(ids, ["wlfls".to_string() + "aa", "wlflsa".into(), "wlfls".into()]);
        assert!(x.list.iter().all(|w| (w.created, w.updated) == (1_000_000, 1_000_000)));
    });
}

#[test]
fn a_file_is_as_long_as_a_world_holds_and_no_longer() {
    let mut w = clocked();
    on(&mut w, |x, app| {
        let most = "x".repeat(MAX_FILE);
        x.write(app, "a.txt", &most, YOU).expect("as long as it may be");
        x.write(app, "b.txt", &format!("{most}x"), YOU).expect_err("a letter more");
    });
    // One that another program wrote is read as far as that, by its letters.
    let id = on(&mut w, |x, _| x.open.as_ref().expect("a world").id.clone());
    let root = w.hands.app.folder.clone().expect("a folder");
    root.write(&format!("world/{id}/files/c.txt"), "\u{e9}".repeat(MAX_FILE + 2).as_bytes()).expect("written");
    on(&mut w, |x, _| assert_eq!(x.peek("c.txt").map(|t| t.chars().count()), Some(MAX_FILE)));
}

#[test]
fn what_could_not_be_kept_is_said_once() {
    let mut w = clocked();
    let id = on(&mut w, |x, _| x.open.as_ref().expect("a world").id.clone());
    let root = w.hands.app.folder.clone().expect("a folder");
    root.remove_file(&format!("world/{id}/world.json")).expect("taken away");
    root.create_dir(&format!("world/{id}/world.json/there")).expect("a folder in its place");
    let said = |w: &mut Window| {
        on(w, |x, app| {
            for name in ["One", "Two"] {
                let one = shown(None, name, r#"{"value":"1"}"#);
                x.put_board(app, &one, "stat", YOU, false).expect("it is up all the same");
            }
        });
        w.go(PageId::World);
        let words = w.hands.app.notes.said().map(|n| n.words().to_string());
        words.unwrap_or_default()
    };
    let first = said(&mut w);
    assert!(first.starts_with("The world was not kept: ") && first.len() > 25, "{first}");
}

#[test]
fn a_board_is_put_up_by_its_name_and_only_in_a_world() {
    let mut w = clocked();
    on(&mut w, |x, app| {
        let mut up = |x: &mut Worlds, id: Option<&str>, payload: &str| {
            let shown = shown(id, "", payload);
            x.put_board(app, &shown, "stat", YOU, false).map(|b| b.id)
        };
        let good = r#"{"value":"1"}"#;
        assert_eq!(up(x, Some("a-b_c d!"), good).as_deref(), Ok("a-b_cd"));
        let unnamed = up(x, Some("!!"), good).expect("one of the app's own names");
        assert!(unnamed.starts_with("b2-"), "{unnamed}");
        assert_eq!(up(x, None, "{"), Err("the board is not JSON".to_string()));
        x.open = None;
        assert_eq!(up(x, None, good), Err("No world is open: world_new makes one.".to_string()));
    });
}

#[test]
fn an_app_opens_at_its_own_size_and_is_new_until_the_person_has_seen_it() {
    let mut w = clocked();
    let id = on(&mut w, |x, _| x.open.as_ref().expect("a world").id.clone());
    let root = w.hands.app.folder.clone().expect("a folder");
    for (slug, by) in [("lamp", "ai"), ("tide", "you")] {
        let manifest = format!(
            r#"{{"slug":"{slug}","name":"{slug}","by":"{by}","version":2,"created":1,"size":{{"w":420,"h":300}}}}"#
        );
        root.create_dir(&format!("world/{id}/apps/{slug}")).expect("made");
        root.write(&format!("world/{id}/apps/{slug}/app.json"), manifest.as_bytes()).expect("written");
        root.write(&format!("world/{id}/apps/{slug}/main.js"), b"1").expect("written");
    }
    on(&mut w, |x, app| {
        x.desk.refresh_apps();
        let new =
            |x: &Worlds| x.desk.apps.iter().filter(|a| x.desk.is_new(a)).map(|a| a.slug.clone()).collect::<Vec<_>>();
        assert_eq!(new(x), ["lamp"], "never the person's own");
        let size = |x: &Worlds, app: &str| {
            let r = x.desk.desk.window(app).expect("open").rect(&x.desk.area).expect("a place");
            (r.w, r.h)
        };
        x.desk.open(&app_of("app:lamp"));
        assert!(new(x).is_empty());
        assert_eq!(size(x, "app:lamp"), (420.0, 300.0));
        x.arrive_now(app, &app_of("app:tide"), &AiDoes::Run("tide".into()));
        assert_eq!(size(x, "app:tide"), (420.0, 300.0));
        // A new version of it is new again.
        x.desk.apps.iter_mut().for_each(|a| a.version = 3);
        assert_eq!(new(x), ["lamp"]);
    });
}

#[test]
fn a_window_that_is_open_already_waits_for_nobody() {
    let mut w = clocked();
    on(&mut w, |x, app| {
        app.update_settings(|s| s.world.avatar = true);
        x.desk.avatar.shown = true;
        CLOCK.set(clock() + 600_000);
        x.arrive_now(app, &app_of("editor"), &AiDoes::Write("a.js".into()));
        CLOCK.set(clock() + 10);
        x.arrive_now(app, &app_of("terminal"), &AiDoes::Run("a.js".into()));
        CLOCK.set(clock() + 10);
        assert_eq!(x.desk.desk.front.as_deref(), Some("terminal"));
        x.arrive(app, BuiltInApp::Editor, &AiDoes::Write("a.js".into()));
        assert_eq!(x.desk.desk.front.as_deref(), Some("editor"));
        x.arrive(app, BuiltInApp::Files, &AiDoes::Write("b.js".into()));
        assert!(!x.desk.desk.is_open("files"), "one that is not is opened as Ai gets there");
    });
}
