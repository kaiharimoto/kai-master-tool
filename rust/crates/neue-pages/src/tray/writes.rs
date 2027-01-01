//! What Ai wrote after reading outside the app (kai's second answer, IMPROVEMENTS 126): the app keeps by itself what it can prove whole
//! ([`proven_alone`]), and the rest of a write is one question. A yes keeps it, by the function the person's own Keep calls; a no takes it out again.
//!
//! A line is always a question today: it is proven only by effects that a test has looked at ([`own_line`]), and neither app runs a script's
//! tests. The question says what the engine found.
//!
//! Heavy Swarm's drafts are none of this: two advisors stand there.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::crew_review::{self, CrewWrite};
use neue_core::ai::crew::proven_alone::{self, Here};
use neue_core::ai::evidence::ledger::{self, Proof};
use neue_core::ai::memory::ai_memory;
use neue_core::ai::playbook::line_check;
use neue_core::ai::playbook::own_line::{self, Judged};
use neue_core::ai::playbook::playbook::{Kind as PlayKind, Play};
use neue_core::ai::questions::asking::{self, Ask, Held as Asked};
use neue_core::ai::questions::chapters;
use neue_core::ai::questions::reading::{self, Reading};
use neue_core::ai::questions::telling;
use neue_core::ai::questions::tray::{Asker, Deed, Question, State};
use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config};
use neue_core::kotlinx_class;
use neue_core::model::card::CardId;
use neue_core::sync::sha256;

use super::Trays;
use crate::ai::crews;
use crate::library::now;
use crate::shell::{App, Held};
use crate::tools::learn::{self, Lines};
use crate::tools::{odds, read_file};
use crate::work::{Asked as Stop, Came, Work};

pub(super) use neue_core::ai::crew::proven_alone::KIND;

kotlinx_class! {
    /// The change as the question keeps it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Data {
        /// The id of the desk whose review it waits in: that one alone keeps it or takes it back.
        "desk" => desk: String,
        /// What that desk is called.
        "at" => at: String,
        /// The crew's conversation.
        "of" => of: String,
        /// The write's number in it.
        "n" => n: i32,
        /// What it wrote to.
        "resource" => resource: String,
        /// The entries it added, whole.
        "added" => added: Vec<String> = Vec::new(),
        /// What `hand_odds` was asked for them: a no holds for the same question in the app's own words.
        "asked" => asked: Vec<String> = Vec::new(),
        /// How many of the entries were proven and found no room.
        "over" => over: i32 = 0,
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

fn data(q: &Question) -> Option<Data> {
    kotlinx::decode(&q.does.as_ref()?.data, &JSON).ok()
}

/// The deck a write is about; empty for what belongs to none.
fn deck_of(resource: &str) -> &str {
    match resource.split_once(':') {
        // A deck's guide is written under the deck itself.
        Some(("deck" | "guide" | "playbook" | "notes" | "book" | "brain", deck)) => deck,
        _ => "",
    }
}

/// The writes that wait here as a question of the tray, each by its crew's conversation and its number there. It reads every such question: it is
/// asked for once where many are looked for.
pub(crate) fn asked(app: &App) -> HashSet<(String, i32)> {
    let Some(trays) = app.held::<super::Trays>() else { return HashSet::new() };
    let open = trays.all.iter().flat_map(|one| super::mine(app, one));
    let of = open.filter(|q| q.does.as_ref().is_some_and(|d| d.kind == KIND)).filter_map(data);
    of.map(|d| (d.of, d.n)).collect()
}

/// What a write is known by from now until it is decided.
fn key(w: &CrewWrite) -> String {
    sha256::hex_text(&kotlinx::encode(w, &JSON).unwrap_or_default())
}

/// The crews' writes, by their conversations.
type Known = HashMap<String, Rc<Vec<CrewWrite>>>;

/// What the app kept by itself, by the conversations whose crews wrote it.
type Proved = Rc<Vec<(String, Vec<CrewWrite>)>>;

/// A change read out, what it is called, and what it did.
type Read = (Reading, String, Did);

/// What the app found of a write that it asks about.
#[derive(Debug, Clone, Default)]
struct Found {
    /// What speaks against it, in words.
    con: Vec<String>,
    /// How many of its entries were proven and found no room.
    over: usize,
}

/// What is judged, and what was: held by the window.
#[derive(Default)]
pub(crate) struct Writes {
    /// The reviews' number when they were last looked at.
    seen: Option<u64>,
    /// The writes judged already, each as it was then.
    judged: HashSet<String>,
    /// The writes judged that found no room in their deck's tray, each as `judged` knows it, with what the app found of it: nothing is judged twice, nor
    /// followed twice by the engine.
    crowded: HashMap<String, Found>,
    /// The lines the engine follows now, for the write whose question waits for it.
    follows: Option<(String, CrewWrite, Work<Vec<String>>)>,
    /// The changes read out, and what each is called, by their questions, for one number of the reviews: they are asked for each time the window is
    /// laid out, and a review may hold a guide's chapters.
    read: RefCell<(u64, HashMap<String, Read>)>,
    /// The crews' writes for the same number, by their conversations.
    all: RefCell<(u64, Known)>,
    /// What the app kept by itself, for the same number.
    proved: RefCell<Option<(u64, Proved)>>,
}

impl Held for Writes {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

/// The window's tick: what waits in the crews' reviews judged, once each time they change. Whether any of what it changed is drawn.
pub(crate) fn settle(app: &mut App) -> bool {
    let Some(engine) = crews::engine(app).filter(|_| app.settings().ai.enabled && !app.android) else { return false };
    let followed = followed(app);
    let now = engine.reviewed();
    let changed = app.held::<Writes>().is_none_or(|w| w.seen != Some(now));
    // One line's run at a time: the others wait their turn, and so does everything written after them.
    let busy = app.held::<Writes>().is_some_and(|w| w.follows.is_some());
    if busy || !changed && !followed {
        return followed;
    }
    drops(app);
    let waits = engine.outside_waits();
    if app.held::<Writes>().is_some_and(|had| !had.crowded.is_empty()) {
        // What was decided meanwhile is asked of nobody.
        let still: HashSet<String> = waits.iter().flat_map(|(_, all)| all.iter().map(key)).collect();
        app.with(|writes: &mut Writes, _| writes.crowded.retain(|key, _| still.contains(key)));
    }
    for (of, w) in waits.iter().flat_map(|(of, all)| all.iter().map(move |w| (of, w))) {
        let known = app.held::<Writes>().is_some_and(|had| had.judged.contains(&key(w)));
        if known {
            finds_room(app, of, w);
        }
        if known || of.starts_with(crate::tools::SWARM) {
            continue;
        }
        if w.kind == crew_review::PLAYBOOK && begins(app, of, w) {
            return true;
        }
        if let Some((rest, over)) = goes_in(app, of, w) {
            asks(app, of, &rest, &Found { con: Vec::new(), over });
        }
    }
    // A write that was judged again and went in by half has a question of its own now, and the one before it is none.
    drops(app);
    // One carried out may be what another waited for. Each pass takes a write out, or is the last.
    loop {
        let before = engine.reviewed();
        noes(app);
        backs(app);
        if engine.reviewed() == before {
            break;
        }
    }
    // Read after what it did itself, which is no news to it.
    let now = engine.reviewed();
    app.with(|writes: &mut Writes, _| writes.seen = Some(now));
    true
}

/// A question of this desk's whose write is decided in the crew's own review, or is another by now, needs no answer any more. One of another desk's is
/// that desk's to say, and where the review does not read nothing is known of it.
fn drops(app: &mut App) {
    let Some(engine) = crews::engine(app) else { return };
    let mine = engine.desk();
    let gone = |q: &Question| {
        let deed = q.does.as_ref().filter(|d| d.kind == KIND);
        deed.zip(data(q)).filter(|(_, d)| Some(&d.desk) == mine.as_ref()).is_some_and(|(deed, d)| {
            let all = engine.review(&d.of);
            all.is_some_and(|all| !all.iter().any(|w| w.n == d.n && w.pending() && key(w) == deed.key))
        })
    };
    let all: Vec<(String, Vec<String>)> = app.held::<Trays>().map_or_else(Vec::new, |trays| {
        let of = |of: &super::Of| {
            (of.deck.clone(), of.tray.open().into_iter().filter(|q| gone(q)).map(|q| q.id.clone()).collect())
        };
        trays.all.iter().map(of).collect()
    });
    for (deck, ids) in all.into_iter().filter(|(_, ids)| !ids.is_empty()) {
        let Ok(was) = super::of(app, &deck) else { continue };
        let next = ids.iter().fold(was.clone(), |tray, id| {
            asking::drop(&tray, id, "It was decided in the swarm's review, or asked again as it is now.", now())
        });
        let _ = super::keep(app, &deck, &was, &next);
    }
}

/// Said of a no that waits ([`waits`]).
pub(super) const WAITS: &str =
    "It is taken out as soon as you have answered the later change to the same place, which waits too.";

/// Whether the person's word on `q` is still to be carried out, for a later change to the same place waits for their word too: a no, or a yes they
/// took back.
pub(super) fn waits(app: &App, q: &Question) -> bool {
    let stands = || waited(q) || q.state() == State::No && of_all(app, q, &known(app)).is_ok();
    q.state() != State::Yes && would_wait(app, q) && stands() && said_here(app, q)
}

/// Whether this device took the person's no to `q`, or their yes back, and has still to carry it out. What only the tray's file tells of is carried out
/// by nobody here.
fn said_here(app: &App, q: &Question) -> bool {
    let (Some(trays), Ok(doing)) = (app.held::<Trays>(), super::doings(app)) else { return false };
    trays.all.iter().any(|of| doing.undoes(&of.deck, &q.id) || doing.refuses(&of.deck, q))
}

/// Whether a no to `q`, or its yes taken back, would have to wait.
pub(super) fn would_wait(app: &App, q: &Question) -> bool {
    let of = || Some((crews::engine(app)?, data(q)?));
    is(q) && of().is_some_and(|(engine, d)| engine.waits_for_later(&d.of, d.n))
}

/// Whether the last thing tried for `q` was to take out what a yes had let in, and a later write stood on it.
fn waited(q: &Question) -> bool {
    q.became().is_some_and(|e| e.kind == super::tray::FAILED && e.words == crew_review::LATER)
}

fn is(q: &Question) -> bool {
    q.does.as_ref().is_some_and(|deed| deed.kind == KIND)
}

/// The noes given on this desk that were not carried out, for a later write had to be decided first or the app was closed under them: each once it
/// can be. One that then cannot be is asked again, and says why.
fn noes(app: &mut App) {
    let mine = crews::engine(app).and_then(|engine| engine.desk());
    let (Some(mine), Ok(doing)) = (mine, super::doings(app)) else { return };
    let mut due: Vec<(i64, String, String)> = Vec::new();
    for of in app.held::<Trays>().iter().flat_map(|trays| &trays.all) {
        for q in of.tray.all().filter(|q| q.state() == State::No && is(q)) {
            let here = of_all(app, q, &known(app)).ok().filter(|(_, d, _)| d.desk == mine);
            if let Some((_, _, w)) = here.filter(|_| doing.refuses(&of.deck, q) && !waits(app, q)) {
                due.push((w.at, of.deck.clone(), q.id.clone()));
            }
        }
    }
    // The newest first, so that nothing is taken out from under what was written on top of it.
    due.sort_by_key(|(at, ..)| std::cmp::Reverse(*at));
    for (_, deck, id) in due {
        // What came of it is written under the question, and said there.
        let _ = super::refuse(app, &deck, &id);
    }
}

/// The yeses taken back on this desk of which the write could not be taken out, for a later one waited: each once it can be. One that failed for
/// anything else is the person's to press.
fn backs(app: &mut App) {
    let Some(engine) = crews::engine(app) else { return };
    let may = |q: &Question| {
        // It is open again, or dropped since, for what the yes let in is no write that waits; or they have said no.
        let d = data(q).filter(|_| q.state() != State::Yes && is(q) && waited(q) && said_here(app, q))?;
        (!engine.waits_for_later(&d.of, d.n)).then(|| q.id.clone())
    };
    let due: Vec<(String, String)> = app.held::<Trays>().map_or_else(Vec::new, |trays| {
        trays.all.iter().flat_map(|of| of.tray.all().filter_map(may).map(|id| (of.deck.clone(), id))).collect()
    });
    for (deck, id) in due {
        // Nothing, where this device has nothing of it to undo.
        let _ = super::carry(app, &deck, &id);
    }
}

/// What the person has said no to in this place: the entries, and what was asked for their numbers. None where the tray or a review does not read: a no
/// may stand in it, so nothing goes in by itself.
fn refused(app: &App, deck: &str, resource: &str) -> Option<(Vec<String>, Vec<String>)> {
    let tray = super::of(app, deck).ok()?;
    let mut entries = crews::engine(app)?.taken_back(resource)?;
    let mut asked = Vec::new();
    let noes = tray.all().filter(|q| tray.refused(q)).filter_map(data);
    for d in noes.filter(|d| d.resource == resource) {
        entries.extend(d.added);
        asked.extend(d.asked);
    }
    Some((entries, asked))
}

/// What `hand_odds` was asked for `entry`, by the deck's ledger: the question alone, never what it is said to have come to.
fn asked_for(app: &App, deck: &str, entry: &str) -> Vec<Proof> {
    let all = ledger::read(read_file(app, &ledger::path(deck)).as_deref());
    all.into_iter().filter(|p| p.entry == entry).flat_map(|p| p.proofs).collect()
}

/// What of `w` is proven whole kept by the app. The rest of it, which is all of it where nothing is, and how much of that is proven and found no room;
/// none where nothing is left to ask.
fn goes_in(app: &mut App, of: &str, w: &CrewWrite) -> Option<(CrewWrite, usize)> {
    let deck = deck_of(&w.resource).to_string();
    let all = Some((w.clone(), 0));
    let Some(list) = learn::deck_of(app, &deck).ok().flatten().filter(|_| w.resource.starts_with("guide:")) else {
        return all;
    };
    let Some(engine) = crews::engine(app) else { return all };
    let writes = engine.writes(of);
    // The person took out what went in by itself: the rest of that run is theirs to say, and so is whatever it writes from now on.
    if writes.iter().any(|k| proven_alone::taken_back(k) && k.resource == w.resource) {
        return all;
    }
    let cards = app.builder.cards.clone();
    let card = |name: &str| cards.by_name(name).filter(|c| c.name == name);
    let counted = |names: &[String], at_least: i32| {
        let ids: Vec<CardId> = names.iter().filter_map(|n| card(n)).map(|c| c.id).collect();
        let odds = odds::of(&list.main, &[odds::Need { cards: &ids, at_least }], &cards).ok()?;
        Some((odds.first, odds.second))
    };
    let text = |name: &str| card(name).map(|c| c.description.clone());
    let held = |name: &str| card(name).is_some_and(|c| list.main.iter().any(|id| c.passcodes().contains(id)));
    let before = ai_memory::parse(&read_file(app, w.path.as_str()).unwrap_or_default()).entries;
    let stood: Vec<String> = before.iter().filter(|e| !w.added.contains(e)).cloned().collect();
    let Some((mut no, asked)) = refused(app, &deck, &w.resource) else { return all };
    let bare = Here { odds: &counted, text: &text, held: &held, refused: &[], stood: &[] };
    no.extend(asked.iter().filter_map(|i| json::parse_strict(i).ok()).flat_map(|input| match input {
        Element::Object(input) => proven_alone::odds_sentences(&input, &bare),
        _ => Vec::new(),
    }));
    let here = Here { refused: &no, stood: &stood, ..bare };
    // Guide and lines are one count, a deck in a run; a line has none today.
    let had: usize =
        writes.iter().filter(|k| proven_alone::proved(k) && k.resource == w.resource).map(|k| k.added.len()).sum();
    let room = proven_alone::MOST.saturating_sub(had);
    let proofs = |entry: &str| asked_for(app, &deck, entry);
    let parted = proven_alone::guide(w, &proofs, (room, !engine.knows(of)), &here);
    if parted.proven.is_empty() {
        return Some((w.clone(), parted.over));
    }
    let print = learn::deck_print(app, &deck);
    let words = "the app worked it out again on the deck as it is";
    // Judged and put in on the window's own thread, one after the other: the deck is the one that was read, and the review looks at the place again.
    let stands = |place: &str| {
        let there = ai_memory::parse(place).entries;
        parted.proven.iter().all(|e| there.contains(e))
    };
    if engine.proves(of, w, (&parted.proven, words), &stands).is_err() {
        return all;
    }
    records(app, &deck, &print, &|entry, proof| {
        parted.proven.iter().any(|e| e == entry) && proven_alone::stands_on(entry, proof, &here)
    });
    // The app is asked for the rest as the review has it now.
    let rest = engine.writes(of).into_iter().find(|k| k.n == w.n && k.pending());
    let rest = rest.filter(|k| !k.added.is_empty() || !k.removed.is_empty() || !k.entries.is_empty());
    rest.map(|rest| (rest, parted.over))
}

/// The proven entries' records in the deck's ledger, each resting on the one proof that was worked out again (`again`) and on no other: a deck that
/// changes afterwards marks them stale like any other. A card's text rests on none, and its record is left as it is.
fn records(app: &App, deck: &str, print: &str, again: &dyn Fn(&str, &Proof) -> bool) {
    let path = ledger::path(deck);
    let Some(mut all) = ledger::read_or_none(read_file(app, &path).as_deref()) else { return };
    let mut any = false;
    for p in &mut all {
        let Some(proof) = p.proofs.iter().find(|proof| again(&p.entry, proof)).cloned() else { continue };
        p.proofs = vec![Proof { deck: print.to_string(), at: now(), excerpt: p.entry.clone(), ..proof }];
        (p.status, p.checked_at, any) = (ledger::Status::Checked, now(), true);
    }
    if any && let Ok(text) = ledger::write(&all) {
        // One that is not kept leaves the record that was there, which goes stale with the deck too.
        let _ = crate::tools::write_file(app, &path, &text);
    }
}

/// A playbook's entry with every field that says anything: nothing of it is left for the person to find out later.
pub(super) fn whole(p: &Play) -> Reading {
    told(p, true)
}

/// The same; without its sentence where that was `said` already.
fn told(p: &Play, body: bool) -> Reading {
    let steps = p.steps.iter().map(|s| format!("{}: {} {}", s.card, s.action, s.result)).collect::<Vec<_>>().join("; ");
    let sources = p.sources.iter().map(|s| format!("{} {}", s.ref_, s.note)).collect::<Vec<_>>().join("; ");
    let fields = [
        (". It says: ", if body { p.body.clone() } else { String::new() }),
        (". Needs: ", p.needs.join(", ")),
        (". Steps: ", steps),
        (". Ends on: ", p.end_board.clone()),
        (". Through: ", p.through.join("; ")),
        (". Weak to: ", p.weak_to.join("; ")),
        (". When: ", p.situation.clone()),
        (". Do: ", p.choice.clone()),
        (". Why: ", p.why.clone()),
        (". Against: ", [p.against.as_str(), &p.against_id].join(" ")),
        (". Cards: ", p.cards.join(", ")),
        (". From: ", sources),
    ];
    let mut out = Reading::says("a ").and(p.kind.word()).and(" called ").quotes(&p.title);
    for (label, words) in fields.iter().filter(|(_, words)| !kotlin::is_blank(words)) {
        out = out.and(label).quotes(words);
    }
    out = out.and(". How sure: ").and(p.confidence.word());
    if p.kind == PlayKind::Line {
        out = out.and(". Going: ").and(p.going.word());
    }
    match &p.check {
        Some(run) => out.and(". A run is recorded with it, by ").quotes(&run.tool).and(": ").quotes(&run.note),
        None => out.and(". No run is recorded with it"),
    }
}

/// The write in words, whole, from the write itself.
pub(super) fn reads(w: &CrewWrite) -> Reading {
    let entry = |text: &str, body: bool| {
        kotlinx::decode::<Play>(text, &JSON).map_or_else(|_| Reading::says("").quotes(text), |play| told(&play, body))
    };
    // The sentence itself comes first, and what the app calls it after that.
    let says = |text: &str, words: &'static str, rest: Reading| {
        let body = kotlinx::decode::<Play>(text, &JSON).map(|play| play.body).unwrap_or_default();
        if kotlin::is_blank(&body) { rest } else { Reading::says(words).quotes(&body).line(&rest) }
    };
    let mut lines: Vec<Reading> = Vec::new();
    lines.extend(w.added.iter().map(|e| Reading::says("Added: ").quotes(e)));
    lines.extend(w.removed.iter().map(|e| Reading::says("Taken out: ").quotes(e)));
    for e in &w.entries {
        lines.push(match (&e.before, &e.after) {
            (None, Some(after)) => {
                let added = Reading::says("Added as ").quotes(&e.id).and(", ").with(&entry(after, false));
                says(after, "It says: ", added)
            }
            (Some(before), Some(after)) => {
                let (was, is) = (entry(before, true), entry(after, true));
                let changed = Reading::says("Changed ").quotes(&e.id).and(", which was ").with(&was);
                let changed = changed.line(&Reading::says("It is now ").with(&entry(after, false)));
                let changed = says(after, "It says now: ", changed);
                let hidden =
                    "Nothing that is read out here is another. Read it in the swarm's review before you say yes.";
                if was == is { changed.line(&Reading::says(hidden)) } else { changed }
            }
            (Some(before), None) => Reading::says("Taken out: ").quotes(&e.id).and(", ").with(&entry(before, true)),
            (None, None) => Reading::says("Taken out: ").quotes(&e.id),
        });
    }
    let book = chapters::reads(w);
    let mut lines = if book.is_empty() { lines } else { book }.into_iter();
    let Some(first) = lines.next() else {
        return Reading::says("")
            .quotes(&w.path)
            .and(" is written whole. Read it in the swarm's review before you say yes.");
    };
    lines.fold(first, |all, next| all.line(&next))
}

/// What a playbook's entry is called by: its title, or what it says where it has none. Its id is no name: it stands for one only where nothing else does.
fn name(id: &str, text: Option<&String>) -> String {
    let play = text.and_then(|text| kotlinx::decode::<Play>(text, &JSON).ok());
    let words = play.map(|play| [play.title, play.body]).into_iter().flatten();
    words.into_iter().find(|words| !kotlin::is_blank(words) && words != id).unwrap_or_else(|| id.to_string())
}

/// What the question is called by: the first of what was written, or its title.
pub(super) fn first(w: &CrewWrite) -> String {
    if let Some(called) = chapters::called(w) {
        return called;
    }
    let entry = || w.entries.first().map(|e| name(&e.id, e.after.as_ref().or(e.before.as_ref())));
    let said = w.added.first().or(w.removed.first()).cloned().or_else(entry).unwrap_or_else(|| w.path.clone());
    reading::quote(&said, 160)
}

/// Where a write went, as the person knows it.
fn place(w: &CrewWrite) -> &'static str {
    match w.resource.split_once(':') {
        Some(("guide" | "book", _)) => "the guide",
        _ if w.kind == crew_review::BOOK => "the guide",
        Some(("playbook", _)) => "the playbook",
        _ => "what it knows",
    }
}

/// What a write did to the place it went to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Did {
    Added,
    TookOut,
    Changed,
}

pub(super) fn did(w: &CrewWrite) -> Did {
    let entries = chapters::written(w);
    let put = !w.added.is_empty() || w.after.is_some() || entries.iter().any(|e| e.after.is_some());
    let took = !w.removed.is_empty() || w.before.is_some() || entries.iter().any(|e| e.before.is_some());
    match (put, took) {
        (true, false) => Did::Added,
        (false, true) => Did::TookOut,
        _ => Did::Changed,
    }
}

/// Whether the write that `q` asks about put something in, and neither changed anything nor took it out.
pub(super) fn adds(app: &App, q: &Question) -> bool {
    read(app, q).2 == Did::Added
}

/// Where `w` stands now, and what each answer does.
fn answers(w: &CrewWrite, place: &str) -> String {
    match did(w) {
        Did::Added => format!("It is in {place} already. Yes keeps it. No takes it out again."),
        Did::TookOut => format!("It is out of {place} already. Yes leaves it out. No puts it back."),
        Did::Changed => {
            format!("It is changed in {place} already. Yes keeps the change. No puts back what stood before.")
        }
    }
}

/// What is left of `w` asked of the person, once, with what the app `found` of it.
fn asks(app: &mut App, of: &str, w: &CrewWrite, found: &Found) {
    app.with(|writes: &mut Writes, _| writes.judged.insert(key(w)));
    let deck = deck_of(&w.resource).to_string();
    // A deck that is gone has no tray: what was written of it waits in the review.
    if !deck.is_empty() && crate::tools::is_gone(app, &deck) {
        return;
    }
    let Some(here) = crews::engine(app).and_then(|engine| engine.names_desk()) else { return };
    let proofs = w.added.iter().flat_map(|e| asked_for(app, &deck, e));
    let mut asked: Vec<String> = proofs.filter(|p| p.tool == "hand_odds").map(|p| p.input).collect();
    asked.sort_unstable();
    asked.dedup();
    let change = Data {
        desk: here,
        at: crate::sync::device_name(app),
        of: of.to_string(),
        n: w.n,
        resource: w.resource.clone(),
        added: w.added.clone(),
        asked,
        over: i32::try_from(found.over).unwrap_or(i32::MAX),
    };
    let Ok(text) = kotlinx::encode(&change, &JSON) else { return };
    let place = place(w);
    let who = match agent_role::named(Some(&w.role)) {
        _ if w.task == crew_log::ROOT => "the orchestrator".to_string(),
        Some(role) => format!("a {}", role.name),
        None => "an agent".to_string(),
    };
    let ask = Ask {
        claim: format!("What {who} wrote in {place} after reading outside the app is right: {}", first(w)),
        why: if kotlin::is_blank(&w.words) { "It did not say.".into() } else { w.words.clone() },
        pro: Vec::new(),
        con: found
            .con
            .iter()
            .map(|f| super::tray::Point { text: f.clone(), from: "the app".into(), outside: false, at: 0 })
            .collect(),
        changes: answers(w, place),
        does: Some(Deed {
            kind: KIND.into(),
            of: proven_alone::asked_of(of, w.n),
            data: text,
            key: key(w),
            was: String::new(),
            deck: learn::deck_print(app, &deck),
        }),
        by: Asker { who: "crew".into(), run: of.to_string(), task: w.task.clone() },
        outside: w.outside.clone(),
        unlike: String::new(),
    };
    // One that is not held waits in the crew's review as it does today. Where that is for want of room it is asked about once there is some, and for
    // nothing else that stands in its way: that would be there the next time too.
    if let Ok((was, Asked::Refused(_))) = super::hold(app, &deck, &ask)
        && !asking::room(&was, true)
    {
        app.with(|writes: &mut Writes, _| writes.crowded.insert(key(w), found.clone()));
    }
}

/// `w`, which found no room, asked about with what was found of it then, once its deck's tray has some.
fn finds_room(app: &mut App, of: &str, w: &CrewWrite) {
    let none = app.held::<Writes>().is_none_or(|had| had.crowded.is_empty());
    let key = key(w);
    if none || app.held::<Writes>().is_none_or(|had| !had.crowded.contains_key(&key)) {
        return;
    }
    if !super::of(app, deck_of(&w.resource)).is_ok_and(|tray| asking::room(&tray, true)) {
        return;
    }
    let found = app.with(|writes: &mut Writes, _| writes.crowded.remove(&key));
    asks(app, of, w, &found.unwrap_or_default());
}

/// The lines of `w` given to the engine, off the window's thread. Whether there are any it can be asked of.
fn begins(app: &mut App, of: &str, w: &CrewWrite) -> bool {
    let deck = deck_of(&w.resource).to_string();
    let ids: Vec<String> = w.entries.iter().filter(|e| e.after.is_some()).map(|e| e.id.clone()).collect();
    let Ok(Ok(lines)) = learn::lines(app, &deck, ids, None) else { return false };
    if !lines.plays.iter().any(|(_, p)| p.as_ref().is_some_and(|p| p.kind == PlayKind::Line)) {
        return false;
    }
    let mine = w.entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    let stood: Vec<Play> = crate::tools::files::playbook(app, &deck)
        .map(|b| b.entries.into_iter().filter(|p| !mine.contains(&p.id)).collect())
        .unwrap_or_default();
    let run = move |stop: &Stop| judged(&lines, &stood, stop);
    let begun = Work::begin("lines judged", app.waker.clone(), move |stop, tell| tell.say(run(stop)));
    let Ok(work) = begun else { return false };
    app.with(|writes: &mut Writes, _| writes.follows = Some((of.to_string(), w.clone(), work)));
    true
}

/// What the app finds of each line, in words.
fn judged(lines: &Lines, stood: &[Play], stop: &Stop) -> Vec<String> {
    let kit = crate::effects::kit(lines.root.as_ref(), &lines.cards);
    let by_name = |name: &str| lines.cards.by_name(name).map(|c| c.id.0);
    let until =
        std::time::Instant::now() + std::time::Duration::from_secs(u64::try_from(line_check::SECONDS).unwrap_or(0));
    let cancelled = || stop.stopped() || std::time::Instant::now() > until;
    let here = own_line::Here {
        deck: &lines.deck,
        print: &lines.deck.fingerprint,
        kit: &kit,
        by_name: &by_name,
        refused: &[],
        stood,
        at: now(),
    };
    let one = |(id, play): &(String, Option<Play>)| {
        // Its words stand in the playbook's file, and that comes by a sync too.
        let title = play.as_ref().map(|p| p.title.as_str()).filter(|title| !kotlin::is_blank(title));
        let called = reading::quote(title.unwrap_or(id), 160);
        let play = play.as_ref().filter(|p| p.kind == PlayKind::Line)?;
        Some(match own_line::judge(play, &here, &cancelled) {
            Judged::Asks(why) => format!("{called}: {why}"),
            Judged::Stands => format!("{called}: The same line stands in the playbook already."),
            Judged::Proven(_) => format!("{called}: The engine follows it to its board."),
        })
    };
    lines.plays.iter().filter_map(one).collect()
}

/// The engine's word heard, and its write asked about.
fn followed(app: &mut App) -> bool {
    let came = app.with(|writes: &mut Writes, _| {
        let came = writes.follows.as_ref()?.2.next()?;
        let (of, w, _) = writes.follows.take()?;
        Some((of, w, came))
    });
    let Some((of, w, came)) = came else { return false };
    let found = if let Came::Found(found) = came { found } else { Vec::new() };
    asks(app, &of, &w, &Found { con: found, over: 0 });
    true
}

/// A yes: the write kept as the person's own Keep keeps it, as long as it is the one they were shown.
pub(super) fn does(app: &mut App, _: &str, q: &Question) -> Result<Vec<String>, String> {
    let (engine, d, _) = of(app, q)?;
    engine.keep(&d.of, d.n)?;
    Ok(vec![format!("{}/{}", d.of, d.n)])
}

/// The yes taken back: what it let in is taken out again, as long as it stands as it was written and is the write they were shown.
pub(super) fn undoes(app: &mut App, _: &str, q: &Question, _: &[String]) -> Result<(), String> {
    let engine = crews::engine(app).ok_or(AT_THE_DESK)?;
    let d = data(q).ok_or(UNREAD)?;
    let w = engine.writes(&d.of).into_iter().find(|w| w.n == d.n).ok_or(NOT_THERE)?;
    let was = CrewWrite { state: crew_review::PENDING.to_string(), why: String::new(), ..w };
    if q.does.as_ref().is_none_or(|deed| deed.key != key(&was)) {
        return Err(ANOTHER.into());
    }
    engine.takes_out(&d.of, d.n)
}

/// A no: the write taken back.
pub(super) fn refuses(app: &mut App, _: &str, q: &Question) -> Result<(), String> {
    let (engine, d, _) = of(app, q)?;
    engine.undo(&d.of, d.n)
}

/// The change as the app reads it: from the write as it waits in the review of this desk, which is what a yes keeps, and never from the
/// question's own file.
pub(super) fn shows(app: &App, q: &Question) -> Reading {
    read(app, q).0
}

/// What the change of `q` is called in a list, by the write itself: none for a question of anything else.
pub(super) fn called(app: &App, q: &Question) -> Option<String> {
    q.does.as_ref().filter(|deed| deed.kind == KIND).map(|_| read(app, q).1)
}

fn read(app: &App, q: &Question) -> Read {
    let read = || match of_all(app, q, &known(app)) {
        Ok((_, _, w)) => {
            let (does, place, first) = (did(&w), place(&w), first(&w));
            let called = match does {
                Did::Added => format!("In {place}: {first}"),
                Did::TookOut => format!("Taken out of {place}: {first}"),
                Did::Changed => format!("Changed in {place}: {first}"),
            };
            (reads(&w), called, does)
        }
        Err(why) => (Reading::says(why), reading::quote(&q.claim, 160), Did::Changed),
    };
    let (Some(engine), Some(held)) = (crews::engine(app), app.held::<Writes>()) else { return read() };
    let now = engine.reviewed();
    let kept = Some(held.read.borrow()).filter(|had| had.0 == now).and_then(|had| had.1.get(&q.id).cloned());
    kept.unwrap_or_else(|| {
        let said = read();
        let mut had = held.read.borrow_mut();
        if had.0 != now {
            *had = (now, HashMap::new());
        }
        had.1.insert(q.id.clone(), said.clone());
        said
    })
}

/// The run a question is one of several of: what one swarm wrote after reading outside the app. None for one that is asked by itself.
pub(super) fn run(q: &Question) -> Option<String> {
    data(q).filter(|_| !q.outside.is_empty() && q.does.as_ref().is_some_and(|deed| deed.kind == KIND)).map(|d| d.of)
}

/// How many entries of `q` were proven and wait for want of room.
pub(super) fn over(q: &Question) -> i32 {
    // A tray may come by a sync: no more of it can be proven than it has.
    data(q).map_or(0, |d| d.over.clamp(0, i32::try_from(d.added.len()).unwrap_or(i32::MAX)))
}

/// What the app kept by itself, read once for as long as the reviews are the same.
fn proved(app: &App) -> Proved {
    let (Some(engine), Some(held)) = (crews::engine(app).filter(|_| !app.android), app.held::<Writes>()) else {
        return Rc::default();
    };
    let now = engine.reviewed();
    let mut had = held.proved.borrow_mut();
    if had.as_ref().is_none_or(|(at, _)| *at != now) {
        *had = Some((now, Rc::new(engine.proved())));
    }
    had.as_ref().map(|(_, all)| all.clone()).unwrap_or_default()
}

/// How many entries the crew of `run` wrote of `deck` that the app proved, so that they are in.
pub(super) fn inside(app: &App, run: &str, deck: &str) -> usize {
    let all = proved(app);
    let of_run = all.iter().filter(|(of, _)| of == run).flat_map(|(_, all)| all);
    of_run.filter(|w| deck_of(&w.resource) == deck).map(|w| w.added.len()).sum()
}

/// The runs of which something went in by itself, each with its deck, the newest first.
pub(super) fn went_in(app: &App) -> Vec<(String, String)> {
    let all = proved(app);
    let mut out: Vec<(i64, String, String)> = Vec::new();
    for (of, w) in all.iter().flat_map(|(of, all)| all.iter().map(move |w| (of, w))) {
        let deck = deck_of(&w.resource);
        match out.iter_mut().find(|(_, run, had)| run == of && had == deck) {
            Some((at, ..)) => *at = w.at.max(*at),
            None => out.push((w.at, of.clone(), deck.to_string())),
        }
    }
    out.sort_by_key(|(at, ..)| std::cmp::Reverse(*at));
    out.into_iter().map(|(_, run, deck)| (run, deck)).collect()
}

/// **What went in by itself of `run`, taken out again** by the person: those entries and no others, the newest write first. What somebody changed since
/// stands as it is and is named.
pub(super) fn takes_out(app: &mut App, run: &str, deck: &str) -> String {
    let Some(engine) = crews::engine(app).filter(|_| !app.android) else { return AT_THE_DESK.to_string() };
    let mut all: Vec<CrewWrite> = engine.writes(run);
    all.retain(|w| proven_alone::proved(w) && deck_of(&w.resource) == deck);
    all.sort_by_key(|w| std::cmp::Reverse(w.n));
    let (mut out, mut another, mut failed) = (0, Vec::new(), Vec::new());
    for w in &all {
        let there = ai_memory::parse(&read_file(app, w.path.as_str()).unwrap_or_default()).entries;
        let (stood, gone): (Vec<&String>, Vec<&String>) = w.added.iter().partition(|entry| there.contains(entry));
        match engine.undo(run, w.n) {
            Ok(()) => {
                out += stood.len();
                another.extend(gone.into_iter().cloned());
            }
            Err(why) => failed.push(format!("{}. {why}", first(w))),
        }
    }
    super::read_again(app);
    telling::went_out(out, &another, &failed)
}

/// Whether any crew has a task at work now.
pub(super) fn at_work(app: &App) -> bool {
    crews::engine(app).is_some_and(|engine| !engine.working().is_empty())
}

/// In what order several are answered: the newest write first, for one that rests on another is taken out before it.
pub(super) fn order(q: &Question) -> i32 {
    data(q).map_or(0, |d| d.n)
}

const UNREAD: &str = "This question cannot be read by this version.";
const AT_THE_DESK: &str = "The swarm's review is on your desk: answer it there.";
const NOT_THERE: &str = "What it is about is not in the swarm's review any more.";
const ANOTHER: &str = "What was written is not as you were shown it any more.";

/// Where its answer is given, where that is not here. One that does not read is answered nowhere here.
pub(super) fn elsewhere(app: &App, q: &Question) -> Option<Reading> {
    let Some(d) = data(q) else { return Some(Reading::says(UNREAD)) };
    let here = crews::engine(app).filter(|_| !app.android).and_then(|engine| engine.desk());
    (here.as_ref() != Some(&d.desk)).then(|| there(&d.at))
}

pub(super) fn there(desk: &str) -> Reading {
    Reading::says("Answer it on ").quotes(desk).and(", where it was written.")
}

type Engine = std::sync::Arc<dyn crews::Engine>;

/// A crew's writes, read once for as long as the reviews are the same: a question for each would read all of them each time.
fn known(app: &App) -> impl Fn(&Engine, &str) -> Rc<Vec<CrewWrite>> {
    move |engine, of| {
        let read = || Rc::new(engine.writes(of));
        let Some(held) = app.held::<Writes>() else { return read() };
        let now = engine.reviewed();
        let mut all = held.all.borrow_mut();
        if all.0 != now {
            *all = (now, HashMap::new());
        }
        all.1.entry(of.to_string()).or_insert_with(read).clone()
    }
}

/// The review it waits in, what the question says of it, and the write as it stands there; or why it cannot be answered.
fn of(app: &App, q: &Question) -> Result<(Engine, Data, CrewWrite), &'static str> {
    of_all(app, q, &|engine, of| Rc::new(engine.writes(of)))
}

fn of_all(
    app: &App,
    q: &Question,
    all: &dyn Fn(&Engine, &str) -> Rc<Vec<CrewWrite>>,
) -> Result<(Engine, Data, CrewWrite), &'static str> {
    let engine = crews::engine(app).ok_or(AT_THE_DESK)?;
    let d = data(q).ok_or(UNREAD)?;
    let asked = q.does.as_ref().map(|deed| deed.key.as_str()).unwrap_or_default();
    let w = all(&engine, &d.of).iter().find(|w| w.n == d.n).cloned();
    let w = w.ok_or(NOT_THERE)?;
    if !w.pending() {
        return Err("It was decided in the swarm's review already.");
    }
    if key(&w) != asked {
        return Err(ANOTHER);
    }
    Ok((engine, d, w))
}
