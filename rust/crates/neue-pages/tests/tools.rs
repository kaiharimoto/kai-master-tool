//! Ai's tools asked what Kotlin's were (`fixtures/tools/`, written by `ToolsFixtureTest`): the same made-up app, the same calls
//! in the same order, and for each the same answer, line, failure, questions to the person, and changes to the app.

mod common;

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::ai::ai_settings;
use neue_core::ai::asked::{Asked, Said};
use neue_core::ai::chat::{AiSession, SESSION_JSON, ToolUse};
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::proposals::proposals;
use neue_core::ai::wire::unreachable::Fault;
use neue_core::cards::banlist_store;
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::deck::legality;
use neue_core::duel::mapper::train::hardware_plan::HardwareProbe;
use neue_core::duel::mapper::train::net_prior::PriorNet;
use neue_core::duel::mapper::train::train_loop::TrainHelper;
use neue_core::duel::mapper::train::trainer::{Found, Trainer};
use neue_core::json::{self, Element, Object};
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::model::card::{Attribute, BanStatus, Card, CardId, Format};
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
use neue_pages::tools::{Caller, Host, Law, Operator, Study, apply_proposal, read_by};
use neue_pages::webs::Webs;
use neue_profile::DataRoot;
use neue_store::decks::{self, StoredDeck};
use neue_store::prefs;
use serde_json::Value;

/// As the exporter writes what is given.
const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// Tools whose group is not here yet: each says so, and is held to Kotlin's answer from the day it is.
const NOT_YET: &[&str] = &[];

/// The folders a tool may write in, as the exporter watches them.
const WATCHED: [&str; 8] = ["ai", "duel", "effects", "shootout", "seminar-audio", "world", "present", "field"];

fn stored<T: Typed>(text: &str) -> T {
    kotlinx::decode(text, &JSON).unwrap_or_else(|why| panic!("{why:?} in {text}"))
}

fn text<'a>(of: &'a Value, key: &str) -> &'a str {
    of[key].as_str().unwrap_or_default()
}

fn string(of: &Value, key: &str) -> Option<String> {
    of[key].as_str().map(String::from)
}

fn number(of: &Value, key: &str) -> Option<i32> {
    of[key].as_i64().map(|n| i32::try_from(n).expect("a number"))
}

fn codes(of: &Value, key: &str) -> Vec<CardId> {
    let all = of[key].as_array().map(Vec::as_slice).unwrap_or_default();
    all.iter().map(|n| CardId(i32::try_from(n.as_i64().expect("a code")).expect("a code"))).collect()
}

/// `input` read again as the app reads it, its keys in their order.
fn object(value: &str) -> Object {
    match json::parse(value).expect("JSON") {
        Element::Object(o) => o,
        other => panic!("not an object: {other:?}"),
    }
}

/// The words of a list, none where there is no list.
fn strings(of: &Value, key: &str) -> Vec<String> {
    of[key].as_array().into_iter().flatten().filter_map(|w| Some(w.as_str()?.to_string())).collect()
}

fn card(of: &Value) -> Card {
    let status = |key| BanStatus::value_of(text(of, key)).expect("a status");
    Card {
        id: CardId(number(of, "id").expect("an id")),
        name: text(of, "name").into(),
        type_name: text(of, "type").into(),
        frame_type: text(of, "frame").into(),
        description: text(of, "text").into(),
        race: string(of, "race"),
        attribute: Attribute::from_api(of["attribute"].as_str()),
        atk: number(of, "atk"),
        def: number(of, "def"),
        level: number(of, "level"),
        link_value: number(of, "link"),
        link_markers: strings(of, "arrows"),
        pendulum_scale: number(of, "scale"),
        archetype: string(of, "archetype"),
        tcg_ban_status: status("tcg"),
        ocg_ban_status: status("ocg"),
        alternate_ids: codes(of, "alternates"),
        konami_id: number(of, "konami"),
        tcg_date: string(of, "tcgDate"),
        ocg_date: string(of, "ocgDate"),
        formats: of["formats"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().into()).collect(),
        genesys_points: number(of, "points"),
        ..Card::default()
    }
}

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
    fn read(&mut self, crew: &str, task: &str, read: &Read) -> Result<(), String> {
        let Read::Outside(what) = read else { return Ok(()) };
        let kept = self.outside.entry(task.to_string()).or_default();
        if kept.contains(what) {
            return Ok(());
        }
        kept.push(what.clone());
        let dir = format!("ai/crews/{crew}");
        self.folder.create_dir(&dir).expect("made");
        let said = serde_json::to_string(&self.outside).expect("JSON");
        self.folder.write(&format!("{dir}/outside.json"), said.as_bytes()).expect("written");
        Ok(())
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

/// An id made as a call ran, a moment and today said the same whenever this runs, as the exporter says them.
struct Same {
    ids: Vec<String>,
    today: String,
    /// What a presentation, a slide and what is on it are called: a letter and eight more, as many a word is, so known by their
    /// files.
    own: std::collections::HashSet<String>,
    /// The days near today, by what each is said as; none for a scene whose days are its own.
    near: Vec<(String, String)>,
}

/// `text` with `<ago 5000>` as the moment that long ago, and `<fill 9>` as that many letters.
fn filled(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('<') {
        out += before;
        let token = after.split_once('>').and_then(|(token, left)| {
            let (word, n) = token.split_once(' ')?;
            let n: i64 = n.parse().ok()?;
            match word {
                "ago" => Some(((library::now() - n).to_string(), left)),
                "fill" => Some(("x".repeat(usize::try_from(n).ok()?), left)),
                _ => None,
            }
        });
        let (said, left) = token.unwrap_or_else(|| ("<".into(), after));
        out += &said;
        rest = left;
    }
    out + rest
}

/// The day `n` days from today.
fn in_days(n: i64) -> String {
    day(library::now() + n * 86_400_000)
}

/// The days about today as a scene near it says them, written and read.
fn near() -> Vec<(String, String)> {
    let one = |n: i64| {
        let iso = in_days(n);
        let read = legality::readable(&iso);
        [(iso, format!("<today{n:+}>")), (read, format!("<the day{n:+}>"))]
    };
    (-60..=60).filter(|n| *n != 0).flat_map(one).collect()
}

/// `text` with every `from` that does not end a longer number said as `to`.
fn said(text: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for (at, _) in text.match_indices(from) {
        if !text[..at].ends_with(|c: char| c.is_ascii_alphanumeric()) {
            out += &text[last..at];
            out += to;
            last = at + from.len();
        }
    }
    out + &text[last..]
}

/// A near scene's words as they are today.
fn today(text: &str) -> String {
    let filled = near()
        .iter()
        .filter(|(_, token)| text.contains(token))
        .fold(text.to_string(), |t, (day, token)| t.replace(token, day));
    filled.replace("<today>", &in_days(0))
}

impl Same {
    /// Every id the presentations kept in `state` hold.
    fn knows(&mut self, state: &BTreeMap<String, String>) {
        for text in state.iter().filter(|(key, _)| key.starts_with("file present/")).map(|(_, text)| text) {
            for (at, key) in ["\"id\":", "\"group\":"].iter().flat_map(|key| text.match_indices(key)) {
                let Some(id) =
                    neue_core::kotlin::trim_start(&text[at + key.len()..]).strip_prefix('"').and_then(|t| t.get(..10))
                else {
                    continue;
                };
                if id.ends_with('"') && owned(&id[..9]) {
                    self.own.insert(id[..9].to_string());
                }
            }
        }
    }

    fn text(&mut self, raw: &str) -> String {
        let mut out = String::new();
        let mut rest = raw;
        let mut before = ' ';
        while let Some(c) = rest.chars().next() {
            let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
            let own = rest.get(..9).is_some_and(|id| self.own.contains(id)).then_some((9, false));
            let made = if word(before) { None } else { made(rest).or(own) };
            if let Some((len, moment)) = made
                && !rest[len..].starts_with(word)
            {
                if moment {
                    out += "<ms>";
                } else {
                    let id = &rest[..len];
                    let at = self.ids.iter().position(|have| have == id).unwrap_or_else(|| {
                        self.ids.push(id.to_string());
                        self.ids.len() - 1
                    });
                    out += &format!("<id {}>", at + 1);
                }
                before = '>';
                rest = &rest[len..];
                continue;
            }
            out.push(c);
            before = c;
            rest = &rest[c.len_utf8()..];
        }
        let out = took(&out).replace(&self.today, "<today>").replace(&legality::readable(&self.today), "<the day>");
        self.near.iter().filter(|(day, _)| out.contains(day)).fold(out.clone(), |t, (day, token)| said(&t, day, token))
    }
}

/// `text` with how long a run took left out: a World's "in 12 ms", the Mapper's "engine moves in 0.6 s", `"ms":12`.
fn took(text: &str) -> String {
    let mut out = text.to_string();
    for (before, after) in [("in ", &[" ms"][..]), ("engine moves in ", &[" s"][..]), ("\"ms\":", &[",", "}"][..])] {
        let mut parts = out.split(before);
        let mut said = parts.next().unwrap_or_default().to_string();
        for part in parts {
            let number = |b: &u8| b.is_ascii_digit() || (*b == b'.' && before.starts_with("engine"));
            let digits = part.bytes().take_while(number).count();
            let took = digits > 0 && after.iter().any(|a| part[digits..].starts_with(a));
            said += before;
            said += if took { "<n>" } else { &part[..digits] };
            said += &part[digits..];
        }
        out = said;
    }
    out
}

/// Whether `id` is made as a presentation's are.
fn owned(id: &str) -> bool {
    let small = |b: u8| b.is_ascii_digit() || b.is_ascii_lowercase();
    id.len() == 9 && id.starts_with(|c: char| c.is_ascii_lowercase()) && id.bytes().all(small)
}

/// How long the made id or moment is that `text` begins with, and whether it is a moment.
fn made(text: &str) -> Option<(usize, bool)> {
    let b = text.as_bytes();
    let hex = |b: &u8| b.is_ascii_digit() || (b'a'..=b'f').contains(b);
    let small = |b: &u8| b.is_ascii_digit() || b.is_ascii_lowercase();
    if b.len() >= 36
        && b[..36].iter().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { *c == b'-' } else { hex(c) })
    {
        return Some((36, false));
    }
    for prefix in ["ev-", "g-"] {
        let Some(rest) = text.strip_prefix(prefix) else { continue };
        let r = rest.as_bytes();
        if r.len() > 9 && r[..8].iter().all(small) && r[8] == b'-' {
            let tail = r[9..].iter().take_while(|b| small(b)).count();
            if (1..=4).contains(&tail) {
                return Some((prefix.len() + 9 + tail, false));
            }
        }
    }
    if text.starts_with("p-") && b.len() >= 14 && b[2..10].iter().all(hex) && b[10] == b'-' && b[11..14].iter().all(hex)
    {
        return Some((14, false));
    }
    if text.starts_with("g-") && b.len() >= 10 && b[2..10].iter().all(hex) {
        return Some((10, false));
    }
    if text.starts_with("m-") {
        let tail = b[2..].iter().take_while(|b| small(b)).count();
        return (tail >= 7).then_some((2 + tail, false));
    }
    // A world's own, what a long run printed, and a board's: `b1-` and the end of the moment it was pinned.
    if text.starts_with("fxr-") && b.len() >= 12 && b[4..12].iter().all(small) {
        return Some((12, false));
    }
    if text.starts_with("wm") {
        let made = b.len() >= 9 && b[2..9].iter().all(small);
        let more = b.iter().skip(9).take_while(|b| **b == b'a').count();
        return made.then_some((9 + more, false));
    }
    if b.len() >= 12 && b[0] == b'm' && b[1..8].iter().all(small) && b[8..].starts_with(b".log") {
        return Some((8, false));
    }
    if text.starts_with('b') {
        let n = b[1..].iter().take_while(|b| b.is_ascii_digit()).count();
        let made = (1..=2).contains(&n) && b.len() >= n + 6 && b[n + 1] == b'-' && b[n + 2..n + 6].iter().all(small);
        return made.then_some((n + 6, false));
    }
    if text.starts_with("prop-") && b.len() > 14 && b[5..13].iter().all(small) && b[13] == b'-' {
        let tail = b[14..].iter().take_while(|b| small(b)).count();
        return (1..=3).contains(&tail).then_some((14 + tail, false));
    }
    if text.starts_with(['c', 'd', 'r'])
        && b.len() >= 14
        && b[1] == b'1'
        && (b'7'..=b'9').contains(&b[2])
        && b[3..14].iter().all(u8::is_ascii_digit)
    {
        return Some((14, false));
    }
    if text.starts_with("ai") && matches!(made(&text[2..]), Some((13, true))) {
        return Some((15, false));
    }
    let moment =
        b.len() >= 13 && b[0] == b'1' && (b'7'..=b'9').contains(&b[1]) && b[2..13].iter().all(u8::is_ascii_digit);
    moment.then_some((13, true))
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
        // Where a World's windows stand is held by its own fixture, and is written a while after they move.
        if file.ends_with("/desk.json") {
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

/// `value`'s texts said the same whenever this runs, a long one by its sum.
fn plain(same: &mut Same, value: &Value) -> Value {
    match value {
        Value::String(s) => {
            let said = same.text(s);
            let length = said.encode_utf16().count();
            if length <= 1_200 {
                return Value::String(said);
            }
            let sha256 = neue_specimen::picture::sha256(said.as_bytes());
            if let Ok(out) = std::env::var("NEUE_TOOLS_WHOLE") {
                std::fs::write(std::path::Path::new(&out).join(format!("ours-{sha256}")), &said).expect("written");
            }
            serde_json::json!({ "sha256": sha256, "length": length })
        }
        Value::Array(all) => Value::Array(all.iter().map(|v| plain(same, v)).collect()),
        other => other.clone(),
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
        if name == "training" {
            neue_pages::mapper::training::train_over(&mut w.hands.app, Arc::new(NoPython));
        }
        let mut same = Same {
            ids: Vec::new(),
            own: std::collections::HashSet::default(),
            today: day(library::now()),
            near: if near_it { near() } else { Vec::new() },
        };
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
            let waits = text(&ours, "content") == format!("{tool} is not in this version of the app yet.");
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
