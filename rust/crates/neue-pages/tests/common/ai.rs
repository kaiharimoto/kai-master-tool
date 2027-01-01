//! A made-up conversation and what stands round it, from the file the studio reads it from (`StudioTalk.kt`,
//! `fixtures/ui/ai/*.talk.json`).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use neue_core::ai::chat::{
    Activity, AiSession, ChatTurn, MODE_COURSE, MODE_PRINCIPLES, MODE_REFACTOR, MODE_SEMINAR, MODE_STUDY, MODE_TUNE,
    MODE_WRITE, Part, Role, SESSION_JSON, ToolResult, ToolUse,
};
use neue_core::ai::eval::eval_sets;
use neue_core::ai::providers::setup_steps::SetupStep;
use neue_core::ai::remote::remote_feed;
use neue_core::ai::remote::remote_messages::RemoteMessage;
use neue_core::model::card::CardId;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_core::{json, kotlinx};
use neue_pages::ai::course::{Studies, monitor, notes, replays};
use neue_pages::ai::crew::start::{self, Proposal};
use neue_pages::ai::run::{Answer, Asked, Begin, Problem, Run, Told};
use neue_pages::ai::seminar::{self, list as seminars};
use neue_pages::ai::swarm::{journal, start as campaign};
use neue_pages::ai::{AiState, Standing, demo, hands, hearing, lab};
use neue_pages::builder::Form;
use neue_pages::remote::{self, Letters, Live, Phone};
use neue_pages::shell::{App, Held};
use serde_json::Value;

use super::decks::Shot;
use super::window::Window;

/// A run of nobody's: what it is begun with and answered is kept, and it tells what it is given to tell.
#[derive(Clone, Default)]
pub struct Made(pub Rc<RefCell<Kept>>);

#[derive(Default)]
pub struct Kept {
    pub begun: Vec<Begin>,
    pub tells: VecDeque<Told>,
    pub answers: Vec<(u64, Answer)>,
    /// What a stop gives back.
    pub left: Option<AiSession>,
    pub stops: usize,
    /// How many times what waits to be kept was let go, and how many times it had been stopped by then.
    pub forgets: Vec<usize>,
    /// Before which turns the results were cleared while it ran.
    pub cleared: Vec<i32>,
    /// Why it will not begin.
    pub refuses: Option<String>,
    /// A conversation that could not be saved: its title, and why.
    pub unkept: Option<(String, String)>,
    /// Whether it leaves the queue until its end.
    pub reads_late: bool,
}

impl Run for Made {
    fn begin(&mut self, begin: Begin) -> Result<(), String> {
        let mut kept = self.0.borrow_mut();
        if let Some(why) = &kept.refuses {
            return Err(why.clone());
        }
        kept.begun.push(begin);
        Ok(())
    }

    fn next(&mut self) -> Option<Told> {
        self.0.borrow_mut().tells.pop_front()
    }

    fn answer(&mut self, id: u64, answer: Answer) {
        self.0.borrow_mut().answers.push((id, answer));
    }

    fn stop(&mut self) -> Option<AiSession> {
        let mut kept = self.0.borrow_mut();
        kept.stops += 1;
        kept.tells.clear();
        kept.left.take()
    }

    fn forget(&mut self) {
        let mut kept = self.0.borrow_mut();
        let stops = kept.stops;
        kept.forgets.push(stops);
    }

    fn clear_results(&mut self, turn: i32) -> bool {
        self.0.borrow_mut().cleared.push(turn);
        true
    }

    fn unkept(&mut self) -> Option<(String, String)> {
        self.0.borrow_mut().unkept.take()
    }

    fn reads_queue(&self) -> bool {
        !self.0.borrow().reads_late
    }
}

fn word(of: &Value, key: &str) -> Option<String> {
    of.get(key).and_then(Value::as_str).map(str::to_string)
}

fn words(of: &Value, key: &str) -> Vec<String> {
    let all = of.get(key).and_then(Value::as_array).into_iter().flatten();
    all.filter_map(Value::as_str).map(str::to_string).collect()
}

fn yes(of: &Value, key: &str) -> bool {
    of.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// The shot's conversation put in the panel, when it has one.
pub fn talk(shot: &Shot, app: &mut App) {
    if let Some(mode @ ("setup" | "wizard")) = shot.arg("ai") {
        set_up(mode, shot.arg("ai-step"), app);
        return;
    }
    let Some(file) = shot.arg("ai-step") else { return };
    let name = file.rsplit('/').next().expect("a name");
    let text = std::fs::read_to_string(super::folder().join("../ai").join(name)).expect("the talk");
    let talk: Value = serde_json::from_str(&text).expect("json");
    // A brain's file says the deck's id, which the studio makes anew each time: the one its picture has.
    if word(&talk, "open").is_some_and(|open| open.starts_with("brain:")) {
        let said = super::semantics_at(&super::folder().join(format!("../ai/{}.semantics.jsonl", shot.name)));
        let id = said.iter().find_map(|r| Some(r.1.strip_prefix("guides/")?.split_once(".md")?.0.to_string()));
        app.builder.deck_id = id.or(app.builder.deck_id.take());
    }
    put(&talk, app);
}

/// The setup on a step (`--ai-step=KEY:anthropic`): the first, or in the panel of one who has a connection.
fn set_up(mode: &str, step: Option<&str>, app: &mut App) {
    app.update_settings(|s| {
        s.ai.enabled = true;
        s.ai.panel_open = true;
        s.ai.connections = if mode == "wizard" { vec![connection("one")] } else { Vec::new() };
        s.ai.active = s.ai.connections.first().map(|c| c.id.clone());
    });
    hands::set_up(app, false);
    let Some(step) = step else { return };
    let (step, provider) = step.split_once(':').map_or((step, None), |(step, of)| (step, Some(of)));
    let step = SetupStep::ENTRIES.into_iter().find(|of| of.name() == step).expect("a step");
    app.with(|ai: &mut AiState, _| ai.stand_at(step, provider));
}

/// The same from the file as it is read.
pub fn put(talk: &Value, app: &mut App) {
    if word(talk, "open").is_some_and(|open| open.starts_with("seminars")) {
        // The studio's computer writes sound out.
        super::mouth::Mouth::with_seminars(app);
    }
    let connection: Option<AiConnection> =
        talk.get("connection").map(|c| kotlinx::decode(&c.to_string(), &SESSION_JSON).expect("a connection"));
    let on = connection.as_ref().map(|c| (c.id.clone(), c.model.clone()));
    app.update_settings(|s| {
        s.ai.enabled = true;
        s.ai.panel_open = true;
        s.ai.active = connection.as_ref().map(|c| c.id.clone());
        s.ai.connections = connection.into_iter().collect();
    });
    if let Some(more) = talk["ai"].as_object() {
        let text = kotlinx::encode(&app.settings().ai, &SESSION_JSON).expect("the settings");
        let mut kept: Value = serde_json::from_str(&text).expect("json");
        kept.as_object_mut().expect("an object").extend(more.clone());
        let ai: AiPrefs = kotlinx::decode(&kept.to_string(), &SESSION_JSON).expect("the settings");
        app.update_settings(|s| s.ai = ai);
    }
    let standing = standing(talk, on);
    let mut session: Option<AiSession> =
        talk.get("session").map(|s| kotlinx::decode(&s.to_string(), &SESSION_JSON).expect("a conversation"));
    // Held since the app was opened, which its panel counts from a moment after this, or one that ends on a tool's card would be said to
    // have broken off.
    if let Some(last) = session.as_mut().and_then(|s| s.turns.last_mut()) {
        last.at = neue_pages::library::now() + 60_000;
    }
    app.with(|ai: &mut AiState, _| {
        ai.runs_on(Box::new(Made::default()));
        ai.show(session);
        ai.stand(standing);
    });
    if let Some(heard) = talk.get("heard") {
        let level = heard["level"].as_f64().unwrap_or_default() as f32;
        hearing::stand(app, yes(heard, "listening"), level, yes(heard, "talk"), yes(heard, "aloud"));
    }
    let files = talk.get("files").and_then(Value::as_object);
    if let Some((files, root)) = files.zip(app.folder.as_ref()) {
        let deck = app.builder.deck_id.clone().unwrap_or_default();
        for (path, text) in files {
            let (path, text) = (path.replace("<deck>", &deck), text.as_str().expect("a text").replace("<deck>", &deck));
            root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
            root.write(&path, text.as_bytes()).expect("kept");
        }
    }
    if talk["files"].as_object().is_some_and(|files| files.keys().any(|path| path.starts_with("ai/courses/"))) {
        courses(app);
    }
    study(talk, app);
    opens(talk, app);
}

/// What stands round the conversation: `on`, its connection and that one's model.
fn standing(talk: &Value, on: Option<(String, String)>) -> Standing {
    let question = talk.get("question").map(|q| Asked::Question {
        question: word(q, "question").unwrap_or_default(),
        options: words(q, "options"),
        multiple: yes(q, "multiple"),
        cards: q["cards"].as_array().into_iter().flatten().filter_map(|c| Some(CardId(c.as_i64()? as i32))).collect(),
        heard: words(q, "heard"),
    });
    let confirm = talk.get("confirm").map(|c| Asked::Confirm {
        title: word(c, "title").unwrap_or_default(),
        detail: word(c, "detail").unwrap_or_default(),
        action: word(c, "action").unwrap_or_default(),
        whole: String::new(),
    });
    let steps = talk["activity"].as_array().into_iter().flatten();
    let steps = steps.map(|a| Activity {
        name: word(a, "name").unwrap_or_default(),
        summary: word(a, "summary").unwrap_or_default(),
        is_error: yes(a, "isError"),
    });
    Standing {
        draft: word(talk, "draft").unwrap_or_default(),
        todos: words(talk, "todos"),
        working: word(talk, "working"),
        streaming: word(talk, "streaming").unwrap_or_default(),
        reasoning: word(talk, "reasoning").unwrap_or_default(),
        activity: steps.collect(),
        queued: words(talk, "queued").into_iter().map(|words| (words, Vec::new())).collect(),
        attached: Vec::new(),
        served: word(talk, "served").zip(on).map(|(served, (id, model))| (id, model, served)),
        asked: question.or(confirm),
        problem: talk
            .get("problem")
            .map(|p| Problem { message: word(p, "message").unwrap_or_default(), auth: yes(p, "connection") }),
        notice: word(talk, "notice"),
    }
}

/// What a study has read and written.
fn study(talk: &Value, app: &mut App) {
    if let Some(study) = talk.get("study") {
        app.with(|studies: &mut Studies, _| {
            for call in study["calls"].as_array().into_iter().flatten() {
                let name = word(call, "name").unwrap_or_default();
                let input = json::parse_strict(&call["input"].to_string()).expect("an input");
                let input = input.as_object().cloned().unwrap_or_default();
                let made =
                    ToolUse { id: "c".into(), name: name.clone(), input, extra: None, extra_from: String::new() };
                let mut result = ToolResult::new("c", &name, &word(call, "content").unwrap_or_default());
                result.is_error = yes(call, "isError");
                result.summary = word(call, "summary").unwrap_or_default();
                studies.monitor.saw(&made, &result, 0);
            }
            studies.monitor.thinks(&word(study, "thinking").unwrap_or_default());
        });
    }
}

/// A phone whose line to its desk is open, and which signs and sends nothing: what it shows is the talk's (`StudioTalk.paired`).
struct Paired(Live);

fn live(desk: &Value) -> Live {
    Live {
        connected: word(desk, "connected").as_deref() != Some("false"),
        busy: false,
        note: word(desk, "note"),
        feed: desk.get("feed").map(|feed| remote_feed::decode(&feed.to_string()).expect("a feed")),
    }
}

impl Phone for Paired {
    fn called(&self, _: &str) {}
    fn desk(&self) -> Option<(String, i64)> {
        Some(("192.168.1.20".into(), 0))
    }
    fn refusal(&self) -> Option<String> {
        None
    }
    fn scan(&self, _: bool) {}
    fn pair(&self, _: &str, _: &str, _: i64) -> Result<(), String> {
        Err("It is paired.".into())
    }
    fn unpair(&self) {}
    fn live(&self) -> Live {
        self.0.clone()
    }
    fn watched(&self) {}
    fn closed(&self) {}
    fn connect(&self) {}
    fn send(&self, _: &RemoteMessage, _: i64, _: &str) {}
    fn send_by_sync(&self, _: &RemoteMessage, _: i64, _: &str) -> bool {
        false
    }
    fn letters(&self) -> Letters {
        Letters::default()
    }
}

/// Time for what is read on a thread of its own.
fn read_away() {
    std::thread::sleep(std::time::Duration::from_millis(150));
}

/// Until something was heard of what is read on a thread of its own, however long the machine takes to come to it.
fn hears(app: &mut App, hear: impl Fn(&mut App) -> bool) {
    let given_up = Instant::now() + Duration::from_mins(3);
    while !hear(app) {
        assert!(Instant::now() < given_up, "nothing was heard of it");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// What is open over it all.
fn opens(talk: &Value, app: &mut App) {
    let open = word(talk, "open");
    if let Some((what, of)) = open.as_deref().and_then(|open| open.split_once(':')) {
        match what {
            "teach" => {
                let ways =
                    [MODE_TUNE, MODE_STUDY, MODE_PRINCIPLES, MODE_WRITE, MODE_REFACTOR, MODE_SEMINAR, MODE_COURSE];
                hands::teach(app, Some(ways.into_iter().find(|way| *way == of).expect("a way")));
            }
            "brain" => {
                let deck = app.builder.deck_id.clone().unwrap_or_default();
                hands::open_brain(app, &of.replace("<deck>", &deck));
                read_away();
            }
            "trust" => {
                let sets = eval_sets::all();
                let at = |id: &str| sets.iter().position(|set| set.id == id).expect("a set");
                hands::open_scores_on(app, &of.split(',').map(at).collect::<Vec<_>>());
            }
            "seminars" => seminars::read(app, of),
            "lab" => {
                lab::reread(app);
                hears(app, lab::hear);
                lab::pick::open(app, of);
            }
            _ => demo::show(app, Some(of.parse().expect("a scene"))),
        }
    }
    match open.as_deref() {
        Some("about") => hands::learn_about(app),
        Some("notes") => {
            hands::open_notes(app, None);
            read_away();
        }
        Some("profile") => {
            hands::open_profile(app);
            read_away();
        }
        Some("forget") => hands::ask_to_forget(app),
        Some("voice") => hands::open_voice(app),
        Some("watch") => monitor::open(app),
        Some("crew") => {
            let of = |p: &Value| Proposal {
                brief: word(p, "brief").unwrap_or_default(),
                preset: word(p, "preset").unwrap_or_default(),
                minutes: p["minutes"].as_i64().map(|n| n as i32),
                dollars: p["dollars"].as_f64(),
            };
            start::open(app, talk.get("proposal").map(of));
        }
        Some("replays") => replays::open(app),
        Some("course-notes") => {
            // They say when they were last written, which is the same day in every picture.
            let root = app.folder.clone().expect("a folder");
            for path in root.files("ai/courses").expect("its files").iter().filter(|path| path.contains("/notes/")) {
                let file =
                    std::fs::File::options().write(true).open(root.file_path(path).expect("inside")).expect("there");
                file.set_modified(UNIX_EPOCH + Duration::from_millis(super::demo::PICTURED as u64)).expect("dated");
            }
            notes::open(app, None);
        }
        Some("campaign") => campaign::open(app),
        Some("seminar") => seminar::start::open(app),
        Some("seminars") => seminars::open(app),
        Some("journal") => journal::open(app),
        Some("context") => {
            // The studio's deck has been saved by the time it is asked what is remembered of it.
            app.builder.deck_id = Some("made-up".to_string());
            hands::open_context(app);
        }
        Some("quick") => hands::open_settings(app),
        Some("desk") => {
            remote::phone_by(app, Arc::new(Paired(live(&talk["desk"]))));
            remote::open_desk(app);
        }
        _ => {}
    }
    if word(talk, "open").as_deref() == Some("history") {
        hands::open_more(app);
        // They are read on a thread of their own.
        hears(app, hands::hear);
    }
}

/// The courses read again as the files have them, as they are when the app opens.
pub fn courses(app: &mut App) {
    super::studies::given_to(app);
    app.with(neue_pages::study::Studies::reopen);
    app.with(|studies: &mut Studies, app| *studies = Studies::make(app));
    Studies::hear(app);
    // They are read on a thread of their own.
    while app.held::<Studies>().is_some_and(Studies::being_read) {
        std::thread::sleep(std::time::Duration::from_millis(2));
        Studies::hear(app);
    }
}

pub const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);

pub fn connection(id: &str) -> AiConnection {
    let text = format!(r#"{{"id":"{id}","provider":"compatible","label":"Paper Lamp","model":"paper-lamp-2"}}"#);
    kotlinx::constant(&text)
}

/// A window with a connection made, Ai put away, and what answers it.
pub fn window((form, size, density): (Form, (i32, i32), f32)) -> (Window, Made) {
    let mut w = Window::bare(form, size, density);
    let made = connected(&mut w.hands.app);
    w.settled();
    (w, made)
}

/// A connection, and a run of nobody's to answer on it.
pub fn connected(app: &mut App) -> Made {
    let made = Made::default();
    app.update_settings(|s| {
        s.ai.connections = vec![connection("one")];
        s.ai.active = Some("one".into());
    });
    let run = made.clone();
    app.with(|ai: &mut AiState, _| ai.runs_on(Box::new(run)));
    made
}

/// The same with the panel open and its box ready.
pub fn open(at: (Form, (i32, i32), f32)) -> (Window, Made) {
    let (mut w, made) = window(at);
    hands::set_open(&mut w.hands.app, true);
    w.settled();
    (w, made)
}

pub fn ai(w: &Window) -> &AiState {
    w.hands.app.held().expect("Ai's")
}

/// What the message box says.
pub fn draft(w: &Window) -> String {
    let named = |r: &neue_kit::layout::Reading| r.property == neue_kit::layout::Property::EditableText;
    w.hands.page.readings().into_iter().rev().find(named).map(|r| r.value).expect("the box")
}

pub fn send(w: &mut Window, words: &str) {
    w.click("ai:box");
    w.typed(words);
    w.key("enter");
}

pub fn queued(w: &Window) -> Vec<String> {
    ai(w).waiting().into_iter().map(|m| m.text).collect()
}

/// The run tells `tells`, and the window hears it.
pub fn tell(w: &mut Window, made: &Made, tells: impl IntoIterator<Item = Told>) {
    made.0.borrow_mut().tells.extend(tells);
    w.settled();
}

/// What can be pressed whose name begins with `lead`, in order.
pub fn called(w: &Window, lead: &str) -> Vec<String> {
    let all = w.hands.page.presses().into_iter().map(|(press, _)| press.name.clone());
    all.filter(|name| name.starts_with(lead)).collect()
}

/// The open notes read: a thread of their own reads them, and what stands under them moves down as they come.
pub fn notes_read(w: &mut Window) {
    for _ in 0..12_000 {
        w.settled();
        if !w.mentions("Reading the notes\u{2026}") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("they are still being read: {:?}", w.said());
}

/// A turn of a tool's result, the person's `words` read with it.
pub fn results(words: &[&str]) -> ChatTurn {
    let mut result = ToolResult::new("c1", "calculate", "2");
    result.summary = "Worked it out".into();
    result.queued = words.iter().map(ToString::to_string).collect();
    ChatTurn::new(Role::User, vec![Part::ToolResult(result)], 0)
}

/// A conversation of `turns` messages and as many answers.
pub fn long(turns: usize) -> AiSession {
    let mut s = AiSession::new("long");
    s.connection = Some("one".into());
    for i in 0..turns {
        s.turns.push(ChatTurn::user(&format!("Question {i}"), None, 0, Vec::new()));
        s.turns.push(ChatTurn::assistant(&format!("Answer {i}: bring in [[Made-up Heron]], and keep two back."), 0));
    }
    s
}

pub fn show(w: &mut Window, s: AiSession) {
    w.hands.app.with(|ai: &mut AiState, _| ai.show(Some(s)));
    w.settled();
}

/// The made-up conversation in `name`'s file, put in the panel.
pub fn put_on(w: &mut Window, name: &str) {
    let file = super::folder().join(format!("../ai/{name}.talk.json"));
    let talk = serde_json::from_slice(&std::fs::read(file).expect("the talk")).expect("json");
    put(&talk, &mut w.hands.app);
    w.settled();
}

/// The conversations looked through on their own thread, waited for.
pub fn found(w: &mut Window, words: &str) {
    w.until(words, |w| w.mentions(words));
}

pub fn kept(w: &Window, id: &str, title: &str, words: &str) {
    let mut s = AiSession::new(id);
    s.title = title.into();
    s.connection = Some("one".into());
    s.turns = vec![ChatTurn::user(words, None, 0, Vec::new()), ChatTurn::assistant("So it is.", 0)];
    keep(w, &s);
}

/// `s` among the conversations kept.
pub fn keep(w: &Window, s: &AiSession) {
    let id = &s.id;
    let text = kotlinx::encode(s, &SESSION_JSON).expect("written");
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.create_dir("ai/sessions").expect("a folder");
    root.write(&format!("ai/sessions/{id}.json"), text.as_bytes()).expect("kept");
}
