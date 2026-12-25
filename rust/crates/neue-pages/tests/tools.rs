//! Ai's tools asked what Kotlin's were (`fixtures/tools/`, written by `ToolsFixtureTest`): the same made-up app, the same calls
//! in the same order, and for each the same answer, line, failure, questions to the person, and changes to the app.

mod common;

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::said::*;
use common::window::Window;
use neue_core::ai::agent_loop::ToolRunner;
use neue_core::ai::ai_settings;
use neue_core::ai::asked::{Asked, Said};
use neue_core::ai::chat::{AiSession, SESSION_JSON, ToolUse};
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_critic::{self, Verdict};
use neue_core::ai::code::code_package::CodePackage;
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::helping::{Asker, Ending, Models, Question, Takes, Watched};
use neue_core::ai::proposals::proposals;
use neue_core::ai::wire::unreachable::Fault;
use neue_core::cards::banlist_store;
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::duel::mapper::train::hardware_plan::HardwareProbe;
use neue_core::duel::mapper::train::net_prior::PriorNet;
use neue_core::duel::mapper::train::train_loop::TrainHelper;
use neue_core::duel::mapper::train::trainer::{Found, Trainer};
use neue_core::json::{self, Element};
use neue_core::kotlinx::{self, Typed};
use neue_core::model::card::Format;
use neue_core::model::deck::{Deck, DeckEntry, DeckSection};
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, NeuePreferences, PrepDoc, WebLibrary};
use neue_pages::banlists::{Banlists, Fetch};
use neue_pages::builder::Form;
use neue_pages::library::{self, day};
use neue_pages::prep::Prep;
use neue_pages::present::holder::Presentations;
use neue_pages::shell::{App, PageId};
use neue_pages::shootout::Shootouts;
use neue_pages::tools::crews::{Agent, Before, BookWrite, Crews, NoCrews, Read, Waits, Wrote};
use neue_pages::tools::helpers::Helpers;
use neue_pages::tools::{Caller, Host, Law, Operator, Study, apply_proposal, read_by};
use neue_pages::webs::Webs;
use neue_pages::world::Worlds;
use neue_parity::hurt;
use neue_profile::DataRoot;
use neue_store::decks::{self, StoredDeck};
use neue_store::prefs;
use serde_json::Value;

/// Tools whose group is not here yet: each says so, and is held to Kotlin's answer from the day it is.
const NOT_YET: &[&str] = &[];

/// The folders a tool may write in, as the exporter watches them.
const WATCHED: [&str; 8] = ["ai", "duel", "effects", "shootout", "seminar-audio", "world", "present", "field"];

/// A crew's profile, and what its conversation read from outside the app, kept where Kotlin's reviews keep it.
struct Reviewed {
    profile: Option<(String, RunProfile)>,
    folder: DataRoot,
    outside: BTreeMap<String, Vec<String>>,
}

impl Crews for Reviewed {
    fn profile_of(&self, conversation: &str) -> Option<RunProfile> {
        self.profile.as_ref().filter(|(of, _)| of == conversation).map(|(_, profile)| profile.clone())
    }
    fn before_root_tool(&mut self, conversation: &str) -> Waits<Option<String>> {
        NoCrews.before_root_tool(conversation)
    }
    fn claims_of(&self, agent: &Agent) -> Vec<Claim> {
        NoCrews.claims_of(agent)
    }
    fn ask(&mut self, agent: &Agent, tool: &str, title: &str, detail: &str) -> Waits<Option<String>> {
        NoCrews.ask(agent, tool, title, detail)
    }
    fn snapshot(&self, app: &App, tool: &str, needs: &[String]) -> Result<Before, String> {
        NoCrews.snapshot(app, tool, needs)
    }
    fn read(&mut self, crew: &str, task: &str, read: &Read) -> Result<String, String> {
        let Read::Outside(what) = read else { return Ok(String::new()) };
        let kept = self.outside.entry(task.to_string()).or_default();
        if kept.contains(what) {
            return Ok(String::new());
        }
        kept.push(what.clone());
        let dir = format!("ai/crews/{crew}");
        self.folder.create_dir(&dir).expect("made");
        let said = serde_json::to_string(&self.outside).expect("JSON");
        self.folder.write(&format!("{dir}/outside.json"), said.as_bytes()).expect("written");
        Ok(String::new())
    }
    fn outside_of(&self, _: &App, _: &str, task: &str) -> Vec<String> {
        self.outside.get(task).cloned().unwrap_or_default()
    }
    fn wrote(
        &mut self,
        _: &App,
        _: Wrote<'_>,
        _: &str,
        _: &str,
        _: &Before,
        _: Option<&BookWrite>,
    ) -> Result<(), String> {
        Ok(())
    }

    fn wrote_unsure(
        &mut self,
        _: &App,
        _: Wrote<'_>,
        _: &str,
        _: &str,
        _: &Before,
        _: Option<&BookWrite>,
    ) -> Result<(), String> {
        Ok(())
    }
}

/// Nothing is the person's alone.
struct NoLaw;

impl Law for NoLaw {
    fn change(&self, _: &App, _: Option<&str>, _: (&Deck, &Deck)) -> Option<String> {
        None
    }
    fn deleting(&self, _: &App, _: &str) -> Option<String> {
        None
    }
    fn settings(&self, _: &App, _: &[(String, Option<String>, String)]) -> Option<String> {
        None
    }
    fn kept(&self, _: &App, _: &[(String, Option<String>, String)]) {}
}

/// A page by its Kotlin name.
fn page_of(name: &str) -> PageId {
    PageId::ALL.into_iter().find(|p| p.title().to_uppercase() == name).expect("a page")
}

fn cards(d: &Deck) -> String {
    let section = |s: DeckSection| d.section(s).iter().map(|c| c.0.to_string()).collect::<Vec<_>>().join(" ");
    DeckSection::ENTRIES.map(section).join("/")
}

fn groups(g: &DeckGroups) -> String {
    let group = |of: &neue_core::deck::deck_groups::DeckGroup| {
        let mut ids: Vec<i32> = g.assignments.iter().filter(|(_, id)| *id == of.id).map(|(c, _)| c.0).collect();
        ids.sort_unstable();
        let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
        format!("{} {} ({}): {}", of.id, of.name, of.color, ids.join(" "))
    };
    g.ordered().into_iter().map(group).collect::<Vec<_>>().join("; ")
}

fn encoded<T: Typed>(value: &T) -> String {
    kotlinx::encode(value, &JSON).expect("written")
}

/// Everything a tool may change, as the exporter names it.
fn state(w: &mut Window) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let page = w.hands.shell.page();
    let app = &mut w.hands.app;
    for d in decks::all(app.library.as_ref().expect("a library")).expect("the decks") {
        let extended = d.extended.as_ref().map(|o| json::to_text(&Element::Object(o.clone()))).unwrap_or_default();
        out.insert(format!("deck {}", d.entry.id), format!("{} | {} | {extended}", d.entry.name, cards(&d.entry.deck)));
    }
    out.insert("page".into(), page.title().to_uppercase());
    let b = &app.builder;
    let id = b.deck_id.as_deref().unwrap_or("unsaved");
    let unsaved = if b.dirty { " | unsaved changes" } else { "" };
    out.insert("builder".into(), format!("{id} | {} | {}{unsaved}", b.name, cards(&b.deck)));
    out.insert("groups".into(), groups(&b.groups.groups) + if b.groups_on { " | out" } else { "" });
    out.insert("search".into(), b.query.clone());
    out.insert("note".into(), b.said().unwrap_or_default().to_string());
    out.insert("format".into(), b.format.name().into());
    out.insert("searchEffects".into(), b.prefs.search_effects.to_string());
    // Which World is open is kept by its page in Kotlin, which is not there.
    for (key, value) in ai_settings::flatten(app.settings()).into_iter().filter(|(key, _)| key != "world") {
        out.insert(format!("setting {key}"), json::to_text(&value));
    }
    if let Some((present, open)) = app.held::<Presentations>().and_then(|p| Some((p, p.open()?))) {
        let (slide, undo) = (present.slide().map_or("null", |s| &s.id), present.steps().0.unwrap_or("null"));
        out.insert("present".into(), format!("{} | {slide} | {undo}", open.id));
    }
    out.insert("webs".into(), app.with(|webs: &mut Webs, _| encoded(webs.library())));
    out.insert("prep".into(), app.with(|prep: &mut Prep, _| encoded(prep.doc())));
    let root = app.folder.as_ref().expect("a folder");
    for file in WATCHED.iter().flat_map(|dir| root.files(dir).expect("listed")) {
        // Where a World's windows stand is held by its own fixture, and is written a while after they move; so is an app's state,
        // which a tool of its own reads.
        if file.ends_with("/desk.json") || file.ends_with("/state.json") {
            continue;
        }
        let said = String::from_utf8(root.read(&file).expect("read")).expect("text");
        out.insert(format!("file {file}"), said);
    }
    out
}

/// The scene's app.
fn window(all: &CardIndex, given: &Value, asked: &Arc<Mutex<Vec<String>>>) -> Window {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    let app = &mut w.hands.app;
    app.builder.cards = Arc::new(CardIndex::build(all.cards().to_vec()));
    app.builder.new_deck();
    app.builder.toast = None;
    app.builder.history = neue_pages::edits::History::default();
    app.builder.dirty = false;
    app.builder.groups_on = false;
    app.version = "0.0.0-dev".into();
    app.builder.query.clear();
    app.builder.selection = None;
    app.builder.hovered = None;
    app.builder.today = day(library::now());
    app.builder.format = Format::ENTRIES.iter().copied().find(|f| f.name() == text(given, "format")).expect("a format");
    let db = app.library.as_ref().expect("a library");
    for d in given["decks"].as_array().expect("decks") {
        let at = d["at"].as_i64().expect("a moment");
        let deck = Deck { main: codes(d, "main"), extra: codes(d, "extra"), side: codes(d, "side") };
        let (id, name) = (text(d, "id").into(), text(d, "name").into());
        let entry = DeckEntry { id, name, deck, created_at: at, updated_at: at, notes: String::new() };
        decks::put(db, &StoredDeck { entry, extended: d["extended"].as_str().map(object) }).expect("kept");
    }
    prefs::save_webs(db, &stored::<WebLibrary>(text(given, "webs"))).expect("kept");
    prefs::save_prep(db, &stored::<PrepDoc>(text(given, "prep"))).expect("kept");
    let root = app.folder.clone().expect("a folder");
    for (path, said) in given["files"].as_object().into_iter().flatten() {
        root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
        root.write(path, filled(said.as_str().expect("text")).as_bytes()).expect("written");
    }
    let settings: NeuePreferences = stored(text(given, "settings"));
    app.update_settings(|s| *s = settings);
    // Made again from what was just kept: the window read the library while it was empty.
    app.with(|webs: &mut Webs, app| *webs = neue_pages::shell::Held::make(app));
    app.with(|prep: &mut Prep, app| *prep = neue_pages::shell::Held::make(app));
    if let Some(id) = given["open"].as_str() {
        assert!(library::load(app, id));
    }
    app.with(|lists: &mut Banlists, _| {
        for region in Format::ENTRIES {
            let none = format!(r#"{{"region":"{}","checked":4000000000000}}"#, region.name());
            lists.hold(*region, banlist_store::decode(&none).expect("a list"));
        }
        for doc in given["banlists"].as_array().into_iter().flatten() {
            let doc = banlist_store::decode(doc.as_str().expect("text")).expect("a list");
            lists.hold(doc.region, doc);
        }
    });
    let session = given["session"].as_str().map(|s| kotlinx::decode::<AiSession>(s, &SESSION_JSON).expect("one"));
    let connection = given["connection"].as_str().map(stored::<AiConnection>);
    let served = given["served"].as_array().map(|s| (s[0].as_str().unwrap().into(), s[1].as_str().unwrap().into()));
    let start = given["guideStart"].as_array().map(|r| room(r));
    let profile = given["profile"].as_str().map(|p| run_profile::decode(Some(p)));
    app.with(|host: &mut Host, _| {
        let profile = profile.map(|p| (session.as_ref().expect("a conversation").id.clone(), p));
        host.crews = Box::new(Reviewed { profile, folder: root, outside: BTreeMap::new() });
        host.talk.session = session;
        host.talk.run_connection = connection;
        host.talk.guide_start = start;
        host.talk.served = served;
    });
    let busy = |url: &str| {
        let host = url.split('/').nth(2).expect("a host");
        Err(answered(&format!("{host} answered 503 Service Unavailable")))
    };
    let web = given["web"].as_object().map(|pages| web(pages.clone(), asked.clone()));
    let web = web.unwrap_or_else(|| Arc::new(busy));
    neue_pages::field::paced_by(&mut w.hands.app, web.clone(), Duration::ZERO);
    read_by(&mut w.hands.app, web);
    w.go(page_of(text(given, "page")));
    if let Some(on) = given["shootout"].as_array() {
        let app = &mut w.hands.app;
        app.with(|s: &mut Shootouts, app| {
            s.choose_deck(app, on[0].as_str().map(String::from));
            if let Some(opponent) = on[1].as_str() {
                s.choose_opponent(app, Some(opponent.into()));
            }
        });
        let begun = Instant::now();
        while app_reads(&mut w) {
            assert!(begun.elapsed() < Duration::from_mins(1), "Shootout never read its deck");
            std::thread::yield_now();
        }
        if given["results"] == true {
            w.hands.app.with(|s: &mut Shootouts, _| s.show_results());
            while w.hands.app.held::<Shootouts>().is_some_and(|s| s.results.is_none()) {
                assert!(begun.elapsed() < Duration::from_mins(2), "Shootout never read its results");
                w.settled();
                std::thread::yield_now();
            }
        }
    }
    w
}

/// Whether Shootout's deck is still being read.
fn app_reads(w: &mut Window) -> bool {
    w.settled();
    w.hands.app.held::<Shootouts>().is_some_and(|s| s.stand.is_none() && s.problem.is_none())
}

/// The models as the exporter has them: no connection is set up, so what the gates let by the critic refuses.
struct NoModel;

impl Models for NoModel {
    fn delegate(
        &self,
        _: &Asker,
        _: (&str, usize),
        _: &mut dyn ToolRunner,
        _: &Ending,
    ) -> Option<Result<String, String>> {
        unreachable!("no scene asks a helper")
    }

    fn consult(
        &self,
        _: &Asker,
        _: (&str, &[String]),
        _: &mut i32,
        _: &mut dyn ToolRunner,
        _: &Ending,
    ) -> Option<Result<String, String>> {
        unreachable!("no scene asks an advisor")
    }

    fn critic(&self, _: &Asker, _: (&CodePackage, &Admission), _: &Ending) -> Option<Verdict> {
        Some(Verdict { gate: code_critic::closed("no connection is set up"), model: String::new() })
    }

    fn question(&self, _: &Asker, _: &Question, _: Takes, _: &Ending) -> Option<Result<(), String>> {
        unreachable!("no tool asks one")
    }

    fn watch(&self, _: &Asker, _: &str, _: Option<&str>, _: &Ending) -> Option<Watched> {
        unreachable!("no scene watches one")
    }
}

/// An address without its escapes, as the exporter writes it.
fn plainly(url: &str) -> String {
    let mut out = Vec::new();
    let mut rest = url.as_bytes();
    while let Some((first, more)) = rest.split_first() {
        let hex = more.get(..2).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (first, hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                rest = &more[2..];
                continue;
            }
            (b'+', _) => out.push(b' '),
            _ => out.push(*first),
        }
        rest = more;
    }
    String::from_utf8(out).expect("text")
}

/// The scene's web, which writes down what it is asked for, and says of a page it has not what `neue-ai` would.
fn web(pages: serde_json::Map<String, Value>, asked: Arc<Mutex<Vec<String>>>) -> Fetch {
    Arc::new(move |url| {
        let url = plainly(url);
        asked.lock().expect("whole").push(url.clone());
        let status = pages.get(&url).map_or(404, |p| p[0].as_i64().expect("a status"));
        if status == 200 {
            return Ok(pages[&url][1].as_str().expect("a page").to_string());
        }
        let host = url.split('/').nth(2).expect("a host");
        let said = if status == 404 { "Not Found" } else { "Internal Server Error" };
        Err(answered(&format!("{host} answered {status} {said}")))
    })
}

/// A page that did not come.
fn answered(why: &str) -> Fault {
    let kind = Some("IllegalStateException".into());
    Fault { kind, message: Some(why.into()), illegal_state: true, cause: None }
}

/// Whose call it is, by what the fixture says.
fn agent(of: &Value) -> Agent {
    Agent {
        crew: text(of, "crew").into(),
        task: "t1".into(),
        role: match of["agent"].as_str() {
            Some(agent_role::STUDENT) => agent_role::student(),
            name => agent_role::named(name).expect("a role"),
        },
        mode: text(of, "mode").into(),
        connection: of["connection"].as_str().map(stored::<AiConnection>),
        turns: Vec::new(),
        unit: None,
    }
}

/// A run's room in the guide.
fn room(r: &[Value]) -> (i32, i32, String) {
    let n = |at: usize| i32::try_from(r[at].as_i64().expect("a number")).expect("a number");
    (n(0), n(1), r[2].as_str().expect("a name").to_string())
}

fn caller(by: &Value) -> Caller {
    if by["study"].is_string() {
        let room = by["room"].as_array().map(|r| room(r));
        let (course, deck_name) = ("course-1".into(), "The study's deck".into());
        let unit = by["unit"].as_str().map(String::from);
        let study = Study { course, deck: text(by, "study").into(), deck_name, room, unit, ..Study::default() };
        return Caller {
            lab: false,
            study: Some(study),
            agent: by["crew"].is_object().then(|| agent(&by["crew"])),
            ..Caller::default()
        };
    }
    if let Some(own) = by["operator"].as_bool() {
        let operator = Operator { own, turns: Vec::new(), law: Rc::new(NoLaw) };
        return Caller { operator: Some(operator), ..Caller::default() };
    }
    Caller { agent: by["agent"].is_string().then(|| agent(by)), ..Caller::default() }
}

/// What the person is asked, as the fixture writes it, and what they say.
fn asked(asked: &Asked, says: Option<&Value>) -> (Value, Said) {
    match asked {
        Asked::Confirm { title, detail, action } => {
            let yes = says.and_then(Value::as_bool).unwrap_or_else(|| panic!("it asks whether it may: {title}"));
            (serde_json::json!({ "title": title, "detail": detail, "action": action }), Said::Confirmed(yes))
        }
        Asked::Question { question, options, multiple, cards, heard } => {
            let words = says.and_then(Value::as_str).unwrap_or_else(|| panic!("it asks: {question}"));
            let cards: Vec<i32> = cards.iter().map(|c| c.0).collect();
            let said = serde_json::json!({ "question": question, "options": options, "multiple": multiple, "cards": cards, "heard": heard });
            (said, Said::Words(words.into()))
        }
    }
}

/// One call made as a run makes it, from a queue, and answered as the window ticks.
/// `applyProposal`: the person's Apply on the card of a proposal kept, which no tool of Ai's reaches.
const APPLY: &str = "the person applies";

fn applied(w: &mut Window, call: &Value, same: &mut Same, before: &mut BTreeMap<String, String>) -> Value {
    let app = &mut w.hands.app;
    let (deck, id) = (text(&call["input"], "deck_id"), text(&call["input"], "id"));
    let path = format!("ai/{}", proposals::path(deck));
    let kept = app.folder.as_ref().expect("a folder").read(&path).expect("proposals");
    let kept = proposals::decode(Some(&String::from_utf8(kept).expect("text")));
    let p = kept.proposals.iter().find(|p| p.id == id).expect("the proposal").clone();
    let said = apply_proposal(app, &p);
    w.settled();
    let mut line = serde_json::Map::new();
    for key in ["tool", "input"] {
        line.insert(key.into(), call[key].clone());
    }
    line.insert("content".into(), plain(same, &Value::String(said)));
    line.insert("summary".into(), "".into());
    moved(w, line, same, before)
}

/// `line` with everything that moved in the app since `before`, which is now.
fn moved(
    w: &mut Window,
    mut line: serde_json::Map<String, Value>,
    same: &mut Same,
    before: &mut BTreeMap<String, String>,
) -> Value {
    let after = state(w);
    let mut changed = serde_json::Map::new();
    let mut keys: Vec<&String> = before.keys().chain(after.keys()).collect();
    keys.sort();
    keys.dedup();
    for key in keys.into_iter().filter(|k| before.get(*k) != after.get(*k)) {
        let name = same.text(key);
        if line["tool"] == "duel_setup" && key == "file duel/current.json" {
            let record = neue_core::json::parse(&after[key]).expect("a duel");
            let header = record.as_object().and_then(|r| r.get("header")?.as_object()).expect("its header");
            let kept = |key: &str| match header.get(key) {
                Some(value) => format!("{key} {}", neue_core::json::to_text(value)),
                None => format!("{key} null"),
            };
            let dealt = ["seats", "solo", "openingRoll"].map(kept).join("; ");
            changed.insert(name, plain(same, &Value::String(format!("<dealt> {dealt}"))));
            continue;
        }
        let value = after.get(key).map_or(Value::Null, |v| plain(same, &Value::String(v.clone())));
        changed.insert(name, value);
    }
    if !changed.is_empty() {
        line.insert("changed".into(), Value::Object(changed));
    }
    *before = after;
    Value::Object(line)
}

fn called(w: &mut Window, call: &Value, raw: &str, same: &mut Same, before: &mut BTreeMap<String, String>) -> Value {
    if text(call, "tool") == APPLY {
        return applied(w, call, same, before);
    }
    let calls = w.hands.app.with(|host: &mut Host, _| host.calls());
    let input = object(raw);
    let whose = call["by"].clone();
    let made =
        ToolUse { id: "call".into(), name: text(call, "tool").into(), input, extra: None, extra_from: String::new() };
    let waiting = calls.ask(made, move || caller(&whose));
    let mut says = call["says"].as_array().cloned().unwrap_or_default().into_iter();
    let mut asks = Vec::new();
    let begun = Instant::now();
    let result = loop {
        w.settled();
        std::thread::yield_now();
        if let Some(result) = waiting.now() {
            break result;
        }
        w.hands.app.with(|host: &mut Host, app| {
            let Some((id, question)) = host.asking().map(|(id, q)| (id, q.clone())) else { return };
            let (said, answer) = asked(&question, says.next().as_ref());
            asks.push(said);
            host.say(app, id, answer);
        });
        assert!(begun.elapsed() < Duration::from_mins(3), "{call} never came back");
    };
    assert_eq!(says.next(), None, "it did not ask");
    w.settled();
    // An app whose window came up has begun by the next call.
    while w
        .hands
        .app
        .held::<Worlds>()
        .is_some_and(|x| x.desk.apps.iter().any(|m| x.apps.live(&m.slug).is_some_and(|h| !h.idle())))
    {
        assert!(begun.elapsed() < Duration::from_mins(1), "an app never drew");
        std::thread::yield_now();
        w.settled();
    }
    // A presentation is written a while after its last edit.
    if text(call, "tool").starts_with("present_") {
        w.hands.app.with(|present: &mut Presentations, _| present.flush_now());
    }
    same.knows(&state(w));
    let mut line = serde_json::Map::new();
    line.insert("tool".into(), call["tool"].clone());
    for key in ["by", "input", "says"] {
        if !call[key].is_null() {
            line.insert(key.into(), call[key].clone());
        }
    }
    line.insert("content".into(), plain(same, &Value::String(result.content)));
    line.insert("summary".into(), plain(same, &Value::String(result.summary)));
    if result.is_error {
        line.insert("error".into(), true.into());
    }
    if !asks.is_empty() {
        let one = |same: &mut Same, a: &Value| {
            let fields = a.as_object().expect("a question");
            Value::Object(fields.iter().map(|(k, v)| (k.clone(), plain(same, v))).collect())
        };
        line.insert("asked".into(), Value::Array(asks.iter().map(|a| one(same, a)).collect()));
    }
    moved(w, line, same, before)
}

/// What differs between two lines, a field a line.
fn differs(theirs: &Value, ours: &Value) -> Vec<String> {
    let (Some(a), Some(b)) = (theirs.as_object(), ours.as_object()) else {
        return if theirs == ours { Vec::new() } else { vec![format!("  kotlin {theirs}\n  rust   {ours}")] };
    };
    let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
    keys.sort();
    keys.dedup();
    let none = Value::Null;
    let one = |k: &String| {
        let (x, y) = (a.get(k).unwrap_or(&none), b.get(k).unwrap_or(&none));
        let found = if k == "changed" { differs(x, y) } else { differs(&x.clone(), y) };
        found.into_iter().map(move |d| format!("  {k}:\n{d}")).collect::<Vec<_>>()
    };
    keys.into_iter().flat_map(one).collect()
}

/// A desk that trains and has no Python: Kotlin's is told of one that is nowhere.
struct NoPython;

impl Trainer for NoPython {
    fn python(&self, _: &str) -> Option<Found> {
        None
    }
    fn missing(&self, _: &Found) -> Result<Vec<&'static str>, String> {
        unreachable!("there is no Python")
    }
    fn probe(&self, _: &Found, _: &std::path::Path) -> Result<HardwareProbe, String> {
        unreachable!("there is no Python")
    }
    fn helper(&self, _: &Found, _: &std::path::Path) -> Result<Box<dyn TrainHelper>, String> {
        unreachable!("there is no Python")
    }
    fn load(&self, _: &std::path::Path, _: i32) -> Result<Rc<dyn PriorNet>, String> {
        unreachable!("no network is in use")
    }
    fn close(&self) {}
}

fn held(name: &str) {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../../fixtures/tools/{name}.json"));
    let whole = std::fs::read_to_string(file).expect("the fixture");
    let fixture: Value = serde_json::from_str(&whole).expect("JSON");
    let index = CardIndex::build(fixture["cards"].as_array().expect("cards").iter().map(card).collect());
    // A call's input as it is written there: serde_json keeps a map's keys in an order of its own.
    let mut inputs = whole.lines().filter(|l| l.starts_with("{\"tool\":")).map(input_of);
    let mut wrong = Vec::new();
    let mut asked = 0;
    let mut waiting = std::collections::BTreeSet::new();
    for scene in fixture["scenes"].as_array().expect("scenes") {
        let web = Arc::<Mutex<Vec<String>>>::default();
        let near_it = scene["given"]["near"] == true;
        let given = scene["given"].to_string();
        let given: Value = serde_json::from_str(&if near_it { today(&given) } else { given }).expect("JSON");
        let mut w = window(&index, &given, &web);
        common::studies::given(&mut w);
        if name == "training" {
            neue_pages::mapper::training::train_over(&mut w.hands.app, Arc::new(NoPython));
        }
        if name == "code" {
            w.hands.app.with(|host: &mut Host, _| {
                let calls = host.calls();
                host.join(Box::new(Helpers::new(Arc::new(NoModel), calls)));
            });
        }
        let mut same = Same::new(day(library::now()), if near_it { near() } else { Vec::new() });
        let mut before = state(&mut w);
        same.knows(&before);
        for (n, call) in scene["calls"].as_array().expect("calls").iter().enumerate() {
            web.lock().expect("whole").clear();
            let raw = inputs.next().expect("a line a call");
            let raw = if near_it { today(&raw) } else { raw };
            let mut ours = called(&mut w, call, &raw, &mut same, &mut before);
            let asked_for: Vec<String> = web.lock().expect("whole").clone();
            if !asked_for.is_empty() {
                ours["web"] = asked_for.into();
            }
            let tool = text(call, "tool");
            let waits = text(&ours, "content") == format!("Nothing here answers {tool}.");
            if waits && NOT_YET.contains(&tool) {
                waiting.insert(tool.to_string());
                continue;
            }
            let found = differs(call, &ours);
            if !found.is_empty() {
                let (scene, tool, input) = (text(scene, "name"), &call["tool"], &call["input"]);
                wrong.push(format!("{scene}, call {}: {tool} {input}\n{}", n + 1, found.join("\n")));
            }
            asked += 1;
        }
    }
    assert!(asked > 0);
    assert!(
        name != "decks" || waiting.iter().eq(NOT_YET),
        "a tool that is here now is asked with the rest: {waiting:?}"
    );
    assert!(wrong.is_empty(), "{} of {asked} calls differ:\n{}", wrong.len(), wrong.join("\n\n"));
}

/// The text of the `input` object of a call's line.
/// What a number is said to be by a model that says anything, and how many of a list or a text it says.
const TOLD: [i64; 6] = [-1, 100_000, 10_000_000, 2_147_483_647, -2_147_483_648, i64::MAX];
const MANY: usize = 100_000;

/// `input` with one thing in it as nobody would say it, by the tool's own `schema`: each number told as another, and each text
/// and list of a hundred thousand. Each with the way to it.
fn too_far(schema: &Value, input: &Value) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    let kind = schema["type"].as_str().unwrap_or_default();
    match kind {
        "integer" | "number" => out.extend(TOLD.iter().map(|n| (format!(" = {n}"), Value::from(*n)))),
        "string" if schema["enum"].is_null() => {
            let word = input.as_str().filter(|s| !s.is_empty() && s.len() < 60).unwrap_or("Lantern Warden");
            out.push((" long".into(), format!("{word}\n").repeat(MANY).into()));
            out.push((" one word".into(), "a".repeat(MANY).into()));
        }
        "array" => {
            let first = input.get(0).cloned().unwrap_or_else(|| made(&schema["items"]));
            for (at, one) in too_far(&schema["items"], &first) {
                let mut all = input.as_array().cloned().unwrap_or_default();
                if all.is_empty() {
                    all.push(one)
                } else {
                    all[0] = one
                }
                out.push((format!("/{at}"), all.into()));
            }
            out.push((" many".into(), vec![first; MANY].into()));
        }
        "object" => {
            for (key, of) in schema["properties"].as_object().into_iter().flatten() {
                for (at, one) in too_far(of, &input[key]) {
                    let mut whole = input.as_object().cloned().unwrap_or_default();
                    whole.insert(key.clone(), one);
                    out.push((format!("/{key}{at}"), whole.into()));
                }
            }
        }
        _ => {}
    }
    out
}

/// The least a schema takes.
fn made(schema: &Value) -> Value {
    match schema["type"].as_str().unwrap_or_default() {
        "integer" | "number" => 1.into(),
        "boolean" => true.into(),
        "array" => Value::Array(Vec::new()),
        "object" => {
            let of = schema["properties"].as_object().into_iter().flatten();
            Value::Object(of.map(|(key, of)| (key.clone(), made(of))).collect())
        }
        _ => schema["enum"][0].as_str().unwrap_or("Lantern Warden").into(),
    }
}

/// `call` asked with `raw`, everything it asks said yes to: whether it was done, and how long the window was held at once.
fn asked_too_far(w: &mut Window, call: &Value, raw: &str) -> (bool, Duration) {
    let calls = w.hands.app.with(|host: &mut Host, _| host.calls());
    let whose = call["by"].clone();
    let (id, name) = ("call".into(), text(call, "tool").into());
    let made = ToolUse { id, name, input: object(raw), extra: None, extra_from: String::new() };
    let waiting = calls.ask(made, move || caller(&whose));
    let mut longest = Duration::ZERO;
    loop {
        let begun = Instant::now();
        w.settled();
        longest = longest.max(begun.elapsed());
        if let Some(result) = waiting.now() {
            let begun = Instant::now();
            w.settled();
            return (!result.is_error, longest.max(begun.elapsed()));
        }
        w.hands.app.with(|host: &mut Host, app| {
            let Some((id, question)) = host.asking().map(|(id, q)| (id, q.clone())) else { return };
            let confirms = matches!(question, Asked::Confirm { .. });
            host.say(app, id, if confirms { Said::Confirmed(true) } else { Said::Words("yes".into()) });
        });
        std::thread::yield_now();
    }
}

/// Every tool of the scenes `name` asked what no model should: what is wrong with how each went.
fn hunted(name: &str) -> Vec<String> {
    static KNOWN: Mutex<std::collections::BTreeSet<String>> = Mutex::new(std::collections::BTreeSet::new());
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../../fixtures/tools/{name}.json"));
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(file).expect("the fixture")).expect("JSON");
    let index = CardIndex::build(fixture["cards"].as_array().expect("cards").iter().map(card).collect());
    let schemas: BTreeMap<String, Value> = neue_core::ai::ai_tools::all()
        .iter()
        .map(|spec| {
            let schema = json::to_text(&Element::Object(spec.schema.clone()));
            (spec.name.clone(), serde_json::from_str(&schema).expect("JSON"))
        })
        .collect();
    let says = std::env::var("NEUE_HURT_NOW").ok();
    let skip = std::env::var("NEUE_HURT_SKIP").unwrap_or_default();
    let mut wrong = Vec::new();
    for scene in fixture["scenes"].as_array().expect("scenes") {
        let web = Arc::<Mutex<Vec<String>>>::default();
        let given: Value = serde_json::from_str(&today(&scene["given"].to_string())).expect("JSON");
        let calls: Vec<&Value> = scene["calls"].as_array().expect("calls").iter().collect();
        let open = |upto: usize| {
            let mut w = window(&index, &given, &web);
            common::studies::given(&mut w);
            for call in calls[..upto].iter().rev().take(20).rev().filter(|c| text(c, "tool") != APPLY) {
                asked_too_far(&mut w, call, &today(&call["input"].to_string()));
            }
            w
        };
        let mut w = open(0);
        for (n, call) in calls.iter().enumerate() {
            let tool = text(call, "tool");
            let Some(schema) = schemas.get(tool) else { continue };
            let input: Value = serde_json::from_str(&today(&call["input"].to_string())).expect("JSON");
            asked_too_far(&mut w, call, &input.to_string());
            let which: Vec<&str> = schema["properties"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(_, of)| of["enum"].is_array())
                .filter_map(|(key, _)| input[key].as_str())
                .collect();
            for (at, input) in too_far(schema, &input) {
                let kind = format!("{tool} {} {at}", which.join(" "));
                if !KNOWN.lock().expect("whole").insert(kind.clone())
                    || skip.split(';').any(|s| !s.is_empty() && kind.contains(s))
                {
                    continue;
                }
                if let Some(says) = &says {
                    std::fs::write(says, format!("{name} {kind}")).expect("written");
                }
                let raw = input.to_string();
                let ((done, longest), took, more) = hurt::weighed(|| asked_too_far(&mut w, call, &raw));
                if longest > Duration::from_secs(3) || took > Duration::from_secs(20) || more > 400 {
                    let line = format!("{name} {kind}: done {done}, held {longest:.1?}, took {took:.1?}, {more} MB");
                    println!("{line}");
                    wrong.push(line);
                }
                if done {
                    w = open(n + 1);
                }
            }
        }
    }
    wrong
}

#[test]
#[ignore = "by hand: it is long, and says what it finds"]
fn hunt() {
    for name in std::env::var("NEUE_HURT_SCENES").expect("which scenes").split(',') {
        hunted(name);
        println!("done {name}");
    }
}

fn input_of(line: &str) -> String {
    let from = line.find("\"input\":").expect("an input") + 8;
    let (mut depth, mut quoted, mut escaped) = (0, false, false);
    for (at, c) in line[from..].char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '{' if !quoted => depth += 1,
            '}' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    return line[from..=from + at].to_string();
                }
            }
            _ => {}
        }
    }
    panic!("an input without an end: {line}")
}

#[test]
fn the_decks_the_cards_and_the_app_answer_as_kotlins_do() {
    held("decks");
}

#[test]
fn the_webs_and_siding_answer_as_kotlins_do() {
    held("webs");
}

/// Memory, skills, past conversations, the report, the guide book and how full the conversation is.
#[test]
fn memory_and_the_guide() {
    held("memory");
}

/// Exact numbers, plans and faces, the web, rulings and banlists.
#[test]
fn numbers_the_web_and_the_rules() {
    held("harness");
}

/// Tournament lists, players, the field and a past day's format.
#[test]
fn the_meta() {
    held("meta");
}

/// The Prep page's event, games, odds and drills, and the chances Ai has said.
#[test]
fn preparation_and_predictions() {
    held("prep");
}

/// The Shootout page in words, what a change does to its results, and the rubric Ai judges by.
#[test]
fn the_shootout() {
    held("shootout");
}

/// The duel table: read, moved, solved, searched, and what is kept of duels.
#[test]
fn the_duel() {
    held("duel");
}

/// The app's own search on its ladder, and the weights proposed for it.
#[test]
fn the_searchs_ladder() {
    held("ladder");
}

/// What Ai learned of a deck: its playbook read, written and checked, its courses as a reference, and the replays kept.
#[test]
fn what_ai_learned() {
    held("learn");
}

/// A deck's brain: how each thing in it is known, checked by running it, its measures, and what counting finds.
#[test]
fn the_brain() {
    held("brain");
}

/// A course's record as the step that studies it reads and writes it, the seminars kept, and what the runs used.
#[test]
fn courses_seminars_and_usage() {
    held("study");
}

/// Every way a deck is changed, a call an edit; changes proposed, applied by the person, and held to the games since.
#[test]
fn the_deck_edited_and_proposed_to() {
    held("edits");
}

/// Decks and cards read over a larger pool: each facet of a search alone, a legal deck, and a deck's versions.
#[test]
fn the_decks_and_the_cards_read() {
    held("looks");
}

/// The meta at its limits: a trend with lists on both sides, more than is shown, and a day's list naming cards the pool lacks.
#[test]
fn the_meta_at_its_limits() {
    held("limits");
}

/// A turn solved, moves put into the past, what may not be reached, and long logs and records.
#[test]
fn more_of_the_duel() {
    held("table");
}

/// What the other scenes let by: a deck deleted or copied with everything kept of it, long memories, and the book dressed.
#[test]
fn what_the_others_let_by() {
    held("closers");
}

/// Ai's World: its worlds, their files, what is run in them and what is shown.
/// `AiMapper.kt`: the board library, the starters, runs, versions, stress tests, the ratios and the puzzles.
#[test]
fn the_mapper() {
    held("mapper");
}

/// `AiDuel.kt`'s simulated matches: a comparison offered on the Mapper's page, and the ones kept read back.
#[test]
fn the_matches() {
    held("matches");
}

/// `AiEffects.kt`: the library read, scripts written in a World and checked, cards offered and targets named.
#[test]
fn the_presentations() {
    held("present");
}

#[test]
fn the_effects() {
    held("effects");
}

/// `AiTrain.kt`: a deck's rounds read, begun, paused and tuned, the gate and the held-out hands.
#[test]
fn the_training() {
    held("training");
}

#[test]
fn the_world() {
    held("world");
}

/// `AiCodeTools.kt`: Ai's own packages, let in and run.
#[test]
fn ais_own_code() {
    held("code");
}
