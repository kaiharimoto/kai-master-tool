//! The learning tools (`ai/AiLearn.kt`): a deck's playbook searched, read, written and its gaps counted, the courses studied
//! for it searched and opened, and the library of replays kept. The deck is a study's own, else the one named, else the one
//! Ai plays at the table, else the builder's. A replay held out for an exam is never shown. `playbook_check`, which follows a
//! line on the written effects, comes with the effects (R7.5).

use neue_core::ai::chat::ChatTurn;
use neue_core::ai::course::chapters::{self, part};
use neue_core::ai::course::course::{self as courses, ChapterState, Course};
use neue_core::ai::course::course_reading::{self as reading, Doc, replay_held};
use neue_core::ai::course::db_replay;
use neue_core::ai::course::replay_library::{self as library, Entry};
use neue_core::ai::evidence::evidence::{self, Verdict};
use neue_core::ai::evidence::ledger;
use neue_core::ai::playbook::playbook::{self, Confidence, Going, Kind, Play, Playbook, Source, Step};
use neue_core::ai::playbook::playbook_edits::{self as edits, Draft};
use neue_core::ai::playbook::playbook_names::{self as names, Read};
use neue_core::ai::playbook::playbook_search::{self as looks, Asked, norm};
use neue_core::ai::tool_spec::{int, string, strings};
use neue_core::ai::web::untrusted;
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::model::deck::Deck;
use neue_profile::DataRoot;
use neue_store::decks;

use super::{Answer, Desk, Group, Reply, away, files, learning_deck, units};
use crate::library::now;
use crate::shell::App;

/// The tools a deck is learned with.
pub(super) struct Learn;

/// `AiLearn.UNREADABLE`.
const UNREADABLE: &str =
    "The playbook file could not be read: it is left as it is, never written over. Tell the person.";

/// `Swarms.ORPHAN`: a unit of Heavy Swarm asks and no campaign runs here.
const ORPHAN: &str = "This Heavy Swarm unit's campaign is not running here: nothing is written.";

/// `Swarms.PREFIX`: what a unit's crew's conversation begins with.
const SWARM: &str = "swarm-";

const TOOLS: [&str; 7] = [
    "playbook_search",
    "playbook_read",
    "playbook_write",
    "playbook_gaps",
    "course_search",
    "course_open",
    "replay_library",
];

/// How many entries are read at once.
const AT_ONCE: usize = 20;

/// How many replays are listed at once.
const LISTED: usize = 60;

impl Group for Learn {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        if !TOOLS.contains(&name) {
            return None;
        }
        let root = desk.app.folder.clone();
        if name == "replay_library" {
            let i = i.clone();
            return Some(away(desk.app, "replays", move || replays(&Shelf(root), &i)));
        }
        if desk.caller.agent.as_ref().is_some_and(|agent| agent.crew.starts_with(SWARM)) {
            return Some(Answer::fail(ORPHAN).into());
        }
        let named = || string(i, "deck_id").map(|id| kotlin::trim(id).to_string());
        let own = desk.caller.study.as_ref().map(|s| s.deck.clone()).or_else(named).or_else(|| learning_deck(desk));
        let Some(own) = own else {
            return Some(Answer::fail("No deck in view: open one, or name it with deck_id.").into());
        };
        let called = deck_name(desk.app, &own);
        Some(match name {
            "playbook_search" => search(desk.app, &own, &called, i).into(),
            "playbook_read" => read(desk.app, &own, &called, &strings(i, "ids")).into(),
            "playbook_write" => write(desk, &own, i).into(),
            "playbook_gaps" => gaps(desk.app, &own, &called).into(),
            "course_search" => {
                let (query, limit) =
                    (string(i, "query").unwrap_or_default().to_string(), int(i, "limit").unwrap_or(20));
                away(desk.app, "courses", move || course_search(&Shelf(root), &own, &called, &query, limit))
            }
            _ => {
                let i = i.clone();
                away(desk.app, "courses", move || course_open(&Shelf(root), &own, &called, &i))
            }
        })
    }
}

// ---- the playbook -----------------------------------------------------------------------------------------------------

/// `playbookStored(deck)`: as it is kept, every check with it: what a write starts from. None when its file cannot be read.
fn kept(app: &App, deck: &str) -> Option<Playbook> {
    playbook::read(files::known(app, &playbook::path(deck)).ok()?.as_deref(), deck)
}

/// `AiState.playbook(deck)`: as it is read. A check made on another version of the deck, as saved, proves nothing now, and is
/// read as none; it is never written so.
pub(crate) fn view(app: &App, deck: &str) -> Option<Playbook> {
    let book = kept(app, deck)?;
    let state = &app.builder;
    let as_saved = state.deck_id.as_deref() == Some(deck) && !state.dirty && !state.deck.main.is_empty();
    if !as_saved || book.entries.iter().all(|e| e.check.is_none()) {
        return Some(book);
    }
    let by_id = |id| state.cards.by_id(id);
    Some(edits::unprove_stale(&book, &ledger::prints(&state.deck, Some(&by_id))))
}

/// The playbook kept, and beside it in words: what the Library shows and `recall` looks through.
fn save(app: &App, book: &Playbook) -> Result<(), String> {
    let path = playbook::path(&book.deck_id);
    files::write(app, &path, &playbook::write(book).map_err(|why| why.what)?)?;
    files::write(app, &format!("{}.md", path.strip_suffix(".json").unwrap_or(&path)), &in_words(app, book))
}

fn in_words(app: &App, book: &Playbook) -> String {
    let mut out = format!("# Playbook \u{b7} {}\n", deck_name(app, &book.deck_id));
    for kind in Kind::ENTRIES {
        let of: Vec<&Play> = book.entries.iter().filter(|e| e.kind == *kind).collect();
        if of.is_empty() {
            continue;
        }
        let title = match kind {
            Kind::Line => "Lines",
            Kind::Decision => "Decisions",
            Kind::Card => "Cards",
            Kind::Matchup => "Matchups",
            Kind::Principle => "Principles",
            Kind::Ruling => "Rulings",
        };
        out += &format!("\n## {title}\n");
        for entry in of {
            out += &format!("\n{}\n", looks::render(entry, false));
        }
    }
    out
}

fn search(app: &App, deck: &str, called: &str, i: &Object) -> Answer {
    let Some(book) = view(app, deck) else { return Answer::fail(UNREADABLE) };
    if book.entries.is_empty() {
        let none = format!("The playbook for {called} is empty: nothing has been learned into it yet.");
        return Answer::ok(none, "Searched the playbook");
    }
    let page = looks::page(
        &book,
        &Asked {
            query: string(i, "query").unwrap_or_default(),
            kind: Kind::of(string(i, "kind")),
            cards: &strings(i, "cards"),
            source: string(i, "source"),
            from: int(i, "from").unwrap_or(0),
            limit: int(i, "limit").unwrap_or(20),
        },
    );
    if page.hits.is_empty() {
        let said = if page.total > 0 {
            format!("No more: the {} matches end before {}.", page.total, page.from + 1)
        } else {
            format!(
                "Nothing in the playbook ({} entries) matches. playbook_search with no query lists them.",
                book.size()
            )
        };
        return Answer::ok(said, "Searched the playbook");
    }
    let of = |kind: &Kind| book.entries.iter().filter(|e| e.kind == *kind).count();
    let counts = Kind::ENTRIES.iter().map(|k| (of(k), k.word())).filter(|(n, _)| *n > 0);
    let counts = counts.map(|(n, word)| format!("{n} {word}s")).collect::<Vec<_>>().join(", ");
    let end = page.from + page.hits.len();
    let more = if end < page.total {
        format!("\n({} more: playbook_search again with from = {end}.)", page.total - end)
    } else {
        String::new()
    };
    let lines = page.hits.iter().map(|h| looks::line(&h.play)).collect::<Vec<_>>().join("\n");
    // Learned from courses and replays: somebody else's words, in the envelope of any from outside.
    let lines = untrusted::wrap(&format!("the playbook for {called}"), &lines);
    Answer::ok(
        format!(
            "Playbook for {called} \u{2014} {counts}. Matches {}\u{2013}{end} of {}:\n{lines}{more}",
            page.from + 1,
            page.total
        ),
        format!("Searched the playbook: {} found", page.total),
    )
}

fn read(app: &App, deck: &str, called: &str, ids: &[String]) -> Answer {
    let Some(book) = view(app, deck) else { return Answer::fail(UNREADABLE) };
    if ids.is_empty() {
        return Answer::fail("Name the entries to read (ids from playbook_search).");
    }
    let one = |id: &String| book.entry(id).map_or_else(|| format!("No entry {id}."), |play| looks::render(play, false));
    let found = ids.iter().take(AT_ONCE).map(one).collect::<Vec<_>>().join("\n\n");
    let entries = if ids.len() == 1 { "entry" } else { "entries" };
    let content = untrusted::wrap(&format!("the playbook for {called}"), &found);
    Answer::ok(content, format!("Read {} playbook {entries}", ids.len()))
}

fn write(desk: &Desk<'_>, of: &str, i: &Object) -> Result<Answer, String> {
    let app = &*desk.app;
    let Some(book) = kept(app, of) else { return Ok(Answer::fail(UNREADABLE)) };
    let at = now();
    // Each entry as the model may write it: its names read as the cards they mean, "verified" left to a run, the deck it is
    // against tied to the library's, and what that changed said in the answer.
    let mut notes: Vec<String> = Vec::new();
    let mut note = |said: String| {
        if !notes.contains(&said) {
            notes.push(said);
        }
    };
    let near = near(desk, of, &book);
    let cards = &app.builder.cards;
    let exact = |name: &str| cards.by_name(name).map(|c| c.name.clone());
    let every = || cards.cards().iter().map(|c| c.name.clone()).collect::<Vec<_>>();
    let reads = |written: &str| -> Read { names::read(written, &exact, &near, &every) };
    let library = library_decks(app);
    let mut prepared = |o: &Object| {
        let (first, said) = edits::from_model(&draft(o));
        said.into_iter().for_each(&mut note);
        let (mut draft, read) = names::apply(&first, &reads);
        let said = names::words(&read);
        if !kotlin::is_blank(&said) {
            note(kotlin::trim(&said).to_string());
        }
        if draft.against_id.is_none() {
            draft.against_id = against(desk, draft.against.as_deref(), &library);
        }
        draft
    };
    let no = |why: &str| Ok(Answer::fail(why));
    let op = string(i, "op");
    let out = match op {
        Some("add") => {
            let all: Vec<&Object> = match (i.get("entries"), i.get("entry")) {
                (Some(Element::Array(all)), _) => all.iter().filter_map(Element::as_object).collect(),
                (_, Some(Element::Object(one))) => vec![one],
                _ => return no("op add needs entries: [{kind, title, \u{2026}}]."),
            };
            let drafts: Vec<Draft> = all.into_iter().map(&mut prepared).collect();
            edits::add(&book, &drafts, at, true)
        }
        Some("update") => {
            let Some(id) = string(i, "id") else { return no("op update needs the id.") };
            let Some(Element::Object(entry)) = i.get("entry") else {
                return no("op update needs entry: the fields to change.");
            };
            edits::update(&book, id, &prepared(entry), at, true)
        }
        Some("merge") => {
            let Some(keep) = string(i, "keep") else { return no("op merge needs keep.") };
            edits::merge(&book, keep, &strings(i, "fold"), at)
        }
        Some("remove") => {
            let Some(id) = string(i, "id") else { return no("op remove needs the id.") };
            edits::remove(&book, id)
        }
        _ => return no("op is add, update, merge or remove."),
    };
    if out.changed.is_empty() {
        return Ok(Answer::fail(out.message()));
    }
    // A number in an entry carries its proof, as in the guide: one nobody computed or said is refused. Only words that are new
    // are judged: an update that adds a source, and a merge, keep what was proven already.
    let refused =
        if op == Some("merge") { Vec::new() } else { unproven(desk.proof(), (&book, &out.book), &out.changed, at) };
    if !refused.is_empty() {
        return Ok(Answer::fail(format!("Not written \u{2014} {}", refused.join("; "))));
    }
    save(app, &out.book)?;
    let said = [out.message()].into_iter().chain(notes).collect::<Vec<_>>().join("\n");
    let summary = match out.said.as_slice() {
        [] => "Wrote the playbook".to_string(),
        [one] => one.clone(),
        _ => format!("Playbook: {} entries written", out.changed.len()),
    };
    Ok(Answer::ok(said, summary))
}

/// Why each of the entries `changed` between two playbooks is refused, for a number in its new words that nothing proves.
fn unproven(turns: &[ChatTurn], (was, is): (&Playbook, &Playbook), changed: &[String], at: i64) -> Vec<String> {
    let said = |play: &Play| {
        let steps: Vec<String> = play.steps.iter().map(|s| format!("{} {}", s.action, s.result)).collect();
        let own =
            [&play.title, &play.body, &play.situation, &play.choice, &play.why, &play.end_board].map(String::as_str);
        let rest = [play.through.join(" "), play.weak_to.join(" "), steps.join(" ")];
        own.into_iter().chain(rest.iter().map(String::as_str)).collect::<Vec<_>>().join("\n")
    };
    let sources = evidence::sources(turns);
    let new = changed.iter().filter_map(|id| is.entry(id)).map(|play| (play, said(play)));
    let new = new.filter(|(play, words)| was.entry(&play.id).map(said).as_ref() != Some(words));
    new.filter_map(|(play, words)| match evidence::judge(&words, &sources, "", at, &[], &|_| false) {
        Verdict::Refused(why) => Some(format!("{}: {why}", play.id)),
        Verdict::Words | Verdict::Proved(_) => None,
    })
    .collect()
}

/// The cards a short name in a deck's playbook most likely means: the deck's own, those of the deck a Fine Tuning run is
/// against, and those the playbook names already.
fn near(desk: &Desk<'_>, of: &str, book: &Playbook) -> Vec<String> {
    let app = &*desk.app;
    let mut near = deck_cards(app, of);
    let run = desk.talk.session.as_ref().filter(|s| s.deck_id.as_deref() == Some(of));
    if let Some(against) = run.and_then(|s| s.against_id.as_deref()) {
        near.extend(deck_cards(app, against));
    }
    let named = book.entries.iter().flat_map(Play::all_cards);
    near.extend(named.filter(|name| app.builder.cards.by_name(name).is_some()));
    once(near)
}

/// The library deck an entry's `against` means: the one a Fine Tuning run is about when it names that, else one of the library
/// by its name; none when it means none, or more than one.
fn against(desk: &Desk<'_>, said: Option<&str>, library: &[(String, String)]) -> Option<String> {
    let said = kotlin::trim(said?);
    if said.is_empty() {
        return None;
    }
    let n = norm(said);
    let session = desk.talk.session.as_ref();
    if let Some(id) = session.and_then(|s| s.against_id.as_ref()) {
        let named = library.iter().find(|(deck, _)| deck == id).map(|(_, name)| name.clone());
        let name = session.and_then(|s| s.against_name.clone()).or(named).unwrap_or_default();
        let own = norm(&name);
        if !kotlin::is_blank(&name) && (own == n || own.contains(&n) || n.contains(&own)) {
            return Some(id.clone());
        }
    }
    let mut named = library.iter().filter(|(_, name)| norm(name) == n);
    named.next().filter(|_| named.next().is_none()).map(|(id, _)| id.clone())
}

/// An entry as the model wrote it, each field as leniently as Kotlin reads it.
fn draft(o: &Object) -> Draft {
    let text = |key: &str| string(o, key).map(String::from);
    let list = |key: &str| o.get(key).map(|_| strings(o, key));
    let of = |e: &Object, key: &str| string(e, key).unwrap_or_default().to_string();
    let plain = |e: &Element| Some(e).filter(|e| **e != Element::Null).and_then(Element::content).map(String::from);
    let step = |e: &Element| match e {
        Element::Object(e) => Some(Step { card: of(e, "card"), action: of(e, "action"), result: of(e, "result") }),
        Element::Array(_) => None,
        other => plain(other).map(|t| {
            let (card, rest) = t.split_once(':').unwrap_or((&t, &t));
            let (action, result) = rest.split_once('\u{2192}').unwrap_or((rest, ""));
            let [card, action, result] = [card, action, result].map(|s| kotlin::trim(s).to_string());
            Step { card, action, result }
        }),
    };
    let source = |e: &Element| match e {
        Element::Object(e) => Some(Source { ref_: of(e, "ref"), note: of(e, "note") }),
        Element::Array(_) => None,
        other => plain(other).map(|t| Source { ref_: t, note: String::new() }),
    };
    let steps = match o.get("steps") {
        Some(Element::Array(all)) => Some(all.iter().filter_map(step).collect()),
        _ => None,
    };
    let sources = match o.get("sources") {
        Some(Element::Array(all)) => Some(all.iter().filter_map(source).collect()),
        _ => text("source").map(|t| vec![Source { ref_: t, note: String::new() }]),
    };
    Draft {
        kind: Kind::of(string(o, "kind")),
        title: text("title"),
        body: text("body"),
        cards: list("cards"),
        needs: list("needs"),
        steps,
        end_board: text("end_board").or_else(|| text("endBoard")),
        through: list("through"),
        weak_to: list("weak_to").or_else(|| list("weakTo")),
        situation: text("situation"),
        choice: text("choice"),
        why: text("why"),
        against: text("against"),
        going: string(o, "going").map(|w| Going::of(Some(w))),
        sources,
        confidence: string(o, "confidence").map(|w| Confidence::of(Some(w))),
        against_id: None,
    }
}

/// Those of `all` that `is` holds of.
fn among<'a>(all: &[&'a Play], is: &dyn Fn(&Play) -> bool) -> Vec<&'a Play> {
    all.iter().copied().filter(|e| is(e)).collect()
}

fn gaps(app: &App, deck: &str, called: &str) -> Answer {
    let Some(book) = view(app, deck) else { return Answer::fail(UNREADABLE) };
    let cards = deck_cards(app, deck);
    let of = |kind: Kind| book.entries.iter().filter(move |e| e.kind == kind);
    let known: Vec<String> = of(Kind::Card).flat_map(|e| e.cards.iter().chain([&e.title])).map(|c| norm(c)).collect();
    let without: Vec<&str> = cards.iter().filter(|c| !known.contains(&norm(c))).map(String::as_str).collect();
    let (lines, decisions): (Vec<&Play>, Vec<&Play>) = (of(Kind::Line).collect(), of(Kind::Decision).collect());
    let counts = Kind::ENTRIES.iter().map(|k| format!("{} {}s", of(*k).count(), k.word())).collect::<Vec<_>>();
    let mut out = vec![format!("The playbook for {called}: {}.", counts.join(", "))];
    if !cards.is_empty() {
        let list = if without.is_empty() { "none".to_string() } else { without.join(", ") };
        out.push(format!("Cards in the deck with no card entry ({} of {}): {list}", without.len(), cards.len()));
    }
    let mut ids = |about: &str, of: Vec<&Play>| {
        if !of.is_empty() {
            out.push(format!("{about}: {}", of.iter().map(|e| e.id.as_str()).collect::<Vec<_>>().join(", ")));
        }
    };
    let every: Vec<&Play> = book.entries.iter().collect();
    ids("Lines saying nothing on what they play through", among(&lines, &|e| e.through.is_empty()));
    ids("Lines saying nothing on what stops them", among(&lines, &|e| e.weak_to.is_empty()));
    ids("Decisions resting on one source", among(&decisions, &|e| e.sources.len() <= 1));
    let inferred = among(&every, &|e| e.trust() == Confidence::Inferred && e.sources.len() <= 1);
    ids("Inferred and confirmed by nothing yet", inferred);
    ids("Marked verified, but no run checked them (read as inferred)", among(&every, &Play::unchecked));
    let is_card = |name: &str| app.builder.cards.by_name(name).is_some();
    let bad: Vec<String> = book
        .entries
        .iter()
        .map(|e| (e, names::unknown(e, &is_card)))
        .filter(|(_, bad)| !bad.is_empty())
        .map(|(e, bad)| {
            let bad = bad.iter().map(|n| format!("\u{201c}{n}\u{201d}")).collect::<Vec<_>>();
            format!("{} ({})", e.id, bad.join(", "))
        })
        .collect();
    if !bad.is_empty() {
        out.push(format!(
            "Names that are no card's, so the table never finds these entries by them \u{2014} update each with the card's \
             printed name: {}",
            bad.join("; ")
        ));
    }
    let loose = |e: &Play| {
        matches!(e.kind, Kind::Matchup | Kind::Decision)
            && !kotlin::is_blank(&e.against)
            && kotlin::is_blank(&e.against_id)
    };
    let loose: Vec<String> = among(&every, &loose).iter().map(|e| format!("{} ({})", e.id, e.against)).collect();
    if !loose.is_empty() {
        out.push(format!(
            "Matchup notes not tied to a deck of the library (the table matches by the deck): {}",
            loose.join(", ")
        ));
    }
    if of(Kind::Matchup).next().is_none() {
        out.push("No matchup entries yet.".into());
    }
    if lines.iter().chain(&decisions).all(|e| e.going != Going::Second) {
        out.push("Nothing yet on playing going second.".into());
    }
    Answer::ok(kotlin::trim(&out.join("\n")), "Counted the playbook's gaps")
}

// ---- the decks --------------------------------------------------------------------------------------------------------

/// The names of the cards of a deck, each once: the builder's as it stands while it is open there, else the library's.
fn deck_cards(app: &App, deck: &str) -> Vec<String> {
    let kept: Deck = if app.builder.deck_id.as_deref() == Some(deck) {
        app.builder.deck.clone()
    } else {
        let read = app.library.as_ref().and_then(|library| decks::by_id(library, deck).ok().flatten());
        let Some(read) = read else { return Vec::new() };
        read.entry.deck
    };
    let codes = kept.main.iter().chain(&kept.extra).chain(&kept.side);
    once(codes.filter_map(|id| app.builder.cards.by_id(*id)).map(|card| card.name.clone()).collect())
}

/// The library's decks, by id and name; none when it cannot be read.
fn library_decks(app: &App) -> Vec<(String, String)> {
    let all = app.library.as_ref().and_then(|library| decks::all(library).ok()).unwrap_or_default();
    all.into_iter().map(|d| (d.entry.id, d.entry.name)).collect()
}

fn once(all: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    all.into_iter().filter(|name| seen.insert(name.clone())).collect()
}

/// What a deck is called: the builder's own name, else what a course that teaches it calls it.
fn deck_name(app: &App, deck: &str) -> String {
    let name = if app.builder.deck_id.as_deref() == Some(deck) {
        Some(app.builder.name.clone())
    } else {
        Shelf(app.folder.clone()).courses().into_iter().find(|c| c.deck_id == deck).map(|c| c.deck_name)
    };
    name.filter(|name| !kotlin::is_blank(name)).unwrap_or_else(|| "this deck".into())
}

// ---- the courses and the replays --------------------------------------------------------------------------------------

/// Ai's folder as a thread of its own reads it.
pub(crate) struct Shelf(pub(crate) Option<DataRoot>);

impl Shelf {
    pub(crate) fn read(&self, path: &str) -> Option<String> {
        String::from_utf8(self.0.as_ref()?.read(&format!("ai/{path}")).ok()?).ok()
    }

    /// `CourseStudies.courses()`: every course studied or begun, the one that changed last first.
    pub(crate) fn courses(&self) -> Vec<Course> {
        let dirs =
            self.0.as_ref().and_then(|root| root.list(&format!("ai/{}", courses::ROOT)).ok()).unwrap_or_default();
        let one = |dir: &String| courses::read(self.read(&format!("{}/{dir}/course.json", courses::ROOT)).as_deref());
        let mut all: Vec<Course> = dirs.iter().filter_map(one).collect();
        all.sort_by_key(|c| std::cmp::Reverse(c.updated_at));
        all
    }

    pub(crate) fn courses_for(&self, deck: &str) -> Vec<Course> {
        self.courses().into_iter().filter(|c| c.deck_id == deck && c.listed).collect()
    }

    pub(crate) fn raw(&self, e: &Entry) -> Option<String> {
        self.read(&if e.added() { library::raw(&e.id) } else { courses::replay_raw_path(&e.course, e.n) })
    }

    /// `ReplayShelf.words(e)`: as the study reads it, made of what was kept when its words were not.
    pub(crate) fn words(&self, e: &Entry) -> Option<String> {
        let path = if e.added() { library::text(&e.id) } else { courses::replay_text_path(&e.course, e.n) };
        let made = || {
            let replay = db_replay::parse(&self.raw(e)?)?;
            Some(db_replay::render(&replay, &format!("Replay {} ({})", e.id, e.url)))
        };
        self.read(&path).or_else(made)
    }

    pub(crate) fn notes(&self, e: &Entry) -> Option<String> {
        let path = (!e.added()).then(|| courses::replay_notes_path(&e.course, e.n))?;
        self.read(&path).filter(|text| !kotlin::is_blank(text))
    }
}

/// The replays any course holds out for its exam, never read through another that links to the same duel. Kotlin asks this of
/// the deck's own courses alone, so one that a course of another deck holds out can be read there (`AiLearn.heldOut`): here,
/// as in the library and `ReplayExam.heldFor`, a duel held out is held out everywhere.
fn held_out(courses: &[Course]) -> Vec<String> {
    let exams = courses.iter().flat_map(|c| &c.replays).filter(|r| r.exam);
    exams.filter_map(|r| db_replay::id(&r.url)).collect()
}

fn is_held(url: &str, held: &[String]) -> bool {
    db_replay::id(url).is_some_and(|id| held.contains(&id))
}

/// Every document of a course a reader may see: its chapters and their notes, its replays and theirs, never the exam's.
fn docs(shelf: &Shelf, c: &Course, prefix: &str, held: &[String]) -> Vec<Doc> {
    let mut out = Vec::new();
    let mut add = |path: String, reference: String, title: &str| {
        if let Some(text) = shelf.read(&path) {
            out.push(Doc { reference, title: title.to_string(), text });
        }
    };
    for ch in &c.chapters {
        add(courses::page_path(&c.id, ch.n), format!("{prefix}ch. {}", ch.n), &ch.title);
        add(courses::notes_path(&c.id, ch.n), format!("{prefix}ch. {} notes", ch.n), &ch.title);
    }
    for r in c.replays.iter().filter(|r| !r.exam && !is_held(&r.url, held)) {
        add(courses::replay_text_path(&c.id, r.n), format!("{prefix}replay {}", r.n), &r.players);
        add(courses::replay_notes_path(&c.id, r.n), format!("{prefix}replay {} notes", r.n), &r.players);
    }
    out
}

fn course_search(shelf: &Shelf, deck: &str, called: &str, query: &str, limit: i32) -> Answer {
    if kotlin::is_blank(query) {
        return Answer::fail("Say what to find.");
    }
    let all = shelf.courses_for(deck);
    let Some(first) = all.first() else {
        return Answer::ok(format!("No course has been studied for {called}."), "Searched the courses");
    };
    let held = held_out(&shelf.courses());
    let prefix = |c: &Course| if all.len() > 1 { format!("{}: ", c.id) } else { String::new() };
    let docs: Vec<Doc> = all.iter().flat_map(|c| docs(shelf, c, &prefix(c), &held)).collect();
    let hits = reading::search(&docs, query, usize::try_from(limit).unwrap_or(0));
    if hits.is_empty() {
        let labels = all.iter().map(Course::label).collect::<Vec<_>>().join(", ");
        return Answer::ok(format!("Nothing in {labels} matches \u{201c}{query}\u{201d}."), "Searched the course");
    }
    let mut lines: Vec<String> = Vec::new();
    for hit in &hits {
        let title = if kotlin::is_blank(&hit.title) { String::new() } else { format!(" ({})", units(&hit.title, 60)) };
        lines.push(format!("{}{title}, line {}: {}", hit.reference, hit.line, hit.excerpt));
    }
    lines.push("(course_open with the ref reads it whole.)".into());
    Answer::ok(untrusted::wrap(first.label(), &lines.join("\n")), format!("Searched the course: {} found", hits.len()))
}

fn course_open(shelf: &Shelf, deck: &str, called: &str, i: &Object) -> Answer {
    let reference = string(i, "ref").unwrap_or_default();
    let all = shelf.courses_for(deck);
    let named = string(i, "course").and_then(|id| all.iter().find(|c| c.id == id));
    let named = named.or_else(|| all.iter().find(|c| reference.starts_with(&format!("{}:", c.id))));
    let Some(c) = named.or(all.first()) else {
        return Answer::fail(format!("No course has been studied for {called}."));
    };
    let r = reference.split_once(&format!("{}:", c.id)).map_or(reference, |(_, rest)| rest);
    let r = kotlin::lowercase(kotlin::trim(r));
    if r == "contents" || kotlin::is_blank(&r) {
        return Answer::ok(contents(c), "Read the course's contents");
    }
    let notes = r.ends_with("notes");
    let digits: String = r.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    let Ok(n) = digits.parse::<i32>() else {
        return Answer::fail("Name a chapter (ch. 4) or a replay (replay 12), or contents.");
    };
    let (path, label) = if r.starts_with("replay") {
        let Some(replay) = c.replay(n) else { return Answer::fail(format!("No replay {n}.")) };
        if replay.exam || is_held(&replay.url, &held_out(&shelf.courses())) {
            return Answer::fail(format!("Replay {n} is held out: it is the exam, and is never read before it."));
        }
        let path = if notes { courses::replay_notes_path(&c.id, n) } else { courses::replay_text_path(&c.id, n) };
        (path, format!("replay {n}"))
    } else {
        if c.chapter(n).is_none() {
            return Answer::fail(format!("No chapter {n}."));
        }
        let path = if notes { courses::notes_path(&c.id, n) } else { courses::page_path(&c.id, n) };
        (path, format!("ch. {n}"))
    };
    let Some(text) = shelf.read(&path) else {
        return Answer::fail(format!("Nothing kept for {label}{} yet.", if notes { " notes" } else { "" }));
    };
    let shown = part(&if notes { text } else { reading::numbered(&text) }, int(i, "from").unwrap_or(0), chapters::PART);
    let from = format!("{}, {label}{}", c.label(), if notes { " (notes)" } else { "" });
    Answer::ok(untrusted::wrap(&from, &shown), format!("Read {}, {label}", c.label()))
}

fn contents(c: &Course) -> String {
    let studied = c.studied();
    let by = if kotlin::is_blank(&c.author) { String::new() } else { format!(" by {}", c.author) };
    let mut out = vec![format!("{}{by} \u{2014} {} chapters, {} replays.", c.label(), c.chapters.len(), studied.len())];
    for ch in &c.chapters {
        let noted = if ch.state == ChapterState::Noted { " (noted)" } else { "" };
        out.push(format!("ch. {} {}{noted}", ch.n, ch.title));
    }
    out.extend(studied.iter().map(|r| format!("replay {} (ch. {}) {}", r.n, r.chapter, r.players)));
    kotlin::trim(&out.join("\n")).to_string()
}

fn replays(shelf: &Shelf, i: &Object) -> Answer {
    let added = library::read_index(shelf.read(&library::index()).as_deref());
    // Never one held out for an exam, nor one the person added that a course would hold out if it found it.
    let mut all = library::entries(&shelf.courses(), &added);
    all.retain(|e| !(e.held_out || e.added() && replay_held(&e.url)));
    let Some(open) = string(i, "open") else { return listed(shelf, &all, string(i, "query").unwrap_or_default()) };
    let asked = kotlin::trim(open);
    let id = asked.strip_prefix('[').unwrap_or(asked);
    let id = id.strip_suffix(']').unwrap_or(id);
    let Some(e) = all.iter().find(|e| e.id == id) else {
        return Answer::fail(format!("No replay {asked} in the library (or it is held out for an exam)."));
    };
    let notes = string(i, "what") == Some("notes");
    let Some(text) = (if notes { shelf.notes(e) } else { shelf.words(e) }) else {
        return Answer::fail(if notes {
            "No notes were taken on that replay."
        } else {
            "That replay could not be read."
        });
    };
    let from = format!("DuelingBook replay {} ({}){}", e.id, e.url, if notes { " (notes)" } else { "" });
    let shown = part(&text, int(i, "from").unwrap_or(0), chapters::PART);
    Answer::ok(untrusted::wrap(&from, &shown), format!("Read replay {}", e.label()))
}

fn listed(shelf: &Shelf, all: &[Entry], query: &str) -> Answer {
    let cards = |e: &Entry| {
        let replay = shelf.raw(e).and_then(|raw| db_replay::parse(&raw));
        replay.map(|r| library::cards(&r).into_iter().map(String::from).collect()).unwrap_or_default()
    };
    let found = library::search(all, query, &cards);
    if found.is_empty() {
        let none = if all.is_empty() {
            "No replay is kept yet.".to_string()
        } else {
            format!("No kept replay matches \u{201c}{query}\u{201d}.")
        };
        return Answer::ok(none, "Searched the replay library");
    }
    let line = |e: &Entry| {
        let games = match e.games {
            n if n <= 0 => String::new(),
            1 => ", 1 game".into(),
            n => format!(", {n} games"),
        };
        let note = if kotlin::is_blank(&e.note) { String::new() } else { format!(": {}", e.note) };
        let whence = if e.added() {
            format!("added by the person{note}")
        } else {
            format!("{}, replay {} (ch. {}), {}", e.course_label, e.n, e.chapter, e.state)
        };
        format!("[{}] {}{games} \u{2014} {whence}", e.id, e.label())
    };
    let mut lines: Vec<String> = found.iter().take(LISTED).map(line).collect();
    if found.len() > LISTED {
        lines.push(format!("({} more: narrow the query.)", found.len() - LISTED));
    }
    lines.push("(replay_library with open = the id reads one.)".into());
    let text = untrusted::wrap("the replay library", &lines.join("\n"));
    Answer::ok(text, format!("Searched the replay library: {} found", found.len()))
}
