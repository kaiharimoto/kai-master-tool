//! What Ai wrote after reading outside the app (kai's second answer, IMPROVEMENTS 126): the app keeps by itself what it can prove whole
//! ([`proven_alone`]), and the rest of a write is one question. A yes keeps it, by the function the person's own Keep calls; a no takes it out again.
//!
//! A line is always a question today: it is proven only by effects that a test has looked at ([`own_line`]), and nothing in Rust runs a script's tests
//! yet. The question says what the engine found.
//!
//! Heavy Swarm's drafts are none of this: two advisors stand there.

use std::collections::HashSet;

use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::crew_review::{self, CrewWrite};
use neue_core::ai::crew::proven_alone::{self, Here};
use neue_core::ai::evidence::ledger::{self, Proof};
use neue_core::ai::memory::ai_memory;
use neue_core::ai::playbook::line_check;
use neue_core::ai::playbook::own_line::{self, Judged};
use neue_core::ai::playbook::playbook::{Kind as PlayKind, Play};
use neue_core::ai::questions::asking::{self, Ask};
use neue_core::ai::questions::tray::{Asker, Deed, Question, State};
use neue_core::ai::web::one_line;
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
use crate::tools::{odds, read_file, units};
use crate::work::{Asked as Stop, Came, Work};

/// The kind of change a question of these makes.
pub(super) const KIND: &str = "crew-write";

kotlinx_class! {
    /// The change as the question keeps it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Data {
        /// The crew's conversation.
        "of" => of: String,
        /// The write's number in it.
        "n" => n: i32,
        /// What it wrote to.
        "resource" => resource: String,
        /// The change in words, made by code from the write itself.
        "says" => says: String,
        /// The entries it added, whole.
        "added" => added: Vec<String> = Vec::new(),
        /// What `hand_odds` was asked for them: a no holds for the same question in the app's own words.
        "asked" => asked: Vec<String> = Vec::new(),
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

fn data(q: &Question) -> Option<Data> {
    kotlinx::decode(&q.does.as_ref()?.data, &JSON).ok()
}

/// The deck a write is about; empty for what belongs to none.
fn deck_of(resource: &str) -> &str {
    match resource.split_once(':') {
        Some(("guide" | "playbook" | "notes" | "book" | "brain", deck)) => deck,
        _ => "",
    }
}

/// What a write is known by from now until it is decided.
fn key(w: &CrewWrite) -> String {
    sha256::hex_text(&kotlinx::encode(w, &JSON).unwrap_or_default())
}

/// What is judged, and what was: held by the window.
#[derive(Default)]
pub(crate) struct Writes {
    /// The reviews' number when they were last looked at.
    seen: Option<u64>,
    /// The writes judged already, each as it was then.
    judged: HashSet<String>,
    /// The lines the engine follows now, for the write whose question waits for it.
    follows: Option<(String, CrewWrite, Work<Vec<String>>)>,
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
    let waits = engine.outside_waits();
    drops(app, &waits);
    for (of, w) in waits.iter().flat_map(|(of, all)| all.iter().map(move |w| (of, w))) {
        let known = app.held::<Writes>().is_some_and(|had| had.judged.contains(&key(w)));
        if known || of.starts_with(crate::tools::SWARM) {
            continue;
        }
        if w.kind == crew_review::PLAYBOOK && begins(app, of, w) {
            return true;
        }
        let rest = goes_in(app, of, w);
        asks(app, of, &rest.unwrap_or_else(|| w.clone()), &[]);
    }
    // Read after what it did itself, which is no news to it.
    let now = engine.reviewed();
    app.with(|writes: &mut Writes, _| writes.seen = Some(now));
    true
}

/// A question whose write was decided in the crew's own review needs no answer any more.
fn drops(app: &mut App, waits: &[(String, Vec<CrewWrite>)]) {
    let waiting = |d: &Data| waits.iter().any(|(of, all)| *of == d.of && all.iter().any(|w| w.n == d.n));
    let gone = |q: &&Question| q.does.as_ref().is_some_and(|d| d.kind == KIND) && data(q).is_some_and(|d| !waiting(&d));
    let all: Vec<(String, Vec<String>)> = app.held::<Trays>().map_or_else(Vec::new, |trays| {
        let of =
            |of: &super::Of| (of.deck.clone(), of.tray.open().into_iter().filter(gone).map(|q| q.id.clone()).collect());
        trays.all.iter().map(of).collect()
    });
    for (deck, ids) in all.into_iter().filter(|(_, ids)| !ids.is_empty()) {
        let Ok(was) = super::of(app, &deck) else { continue };
        let next = ids
            .iter()
            .fold(was.clone(), |tray, id| asking::drop(&tray, id, "It was decided in the swarm's review.", now()));
        let _ = super::keep(app, &deck, &was, &next);
    }
}

/// What the person has said no to in this place: the entries, and what was asked for their numbers.
fn refused(app: &App, resource: &str) -> (Vec<String>, Vec<String>) {
    let noes = app.held::<Trays>().into_iter().flat_map(|trays| &trays.all).flat_map(|of| {
        of.tray.all().filter(|q| of.tray.state(q) == State::No).filter_map(data).filter(|d| d.resource == resource)
    });
    let (mut entries, mut asked) = (Vec::new(), Vec::new());
    for d in noes {
        entries.extend(d.added);
        asked.extend(d.asked);
    }
    entries.extend(crews::engine(app).map(|engine| engine.taken_back(resource)).unwrap_or_default());
    (entries, asked)
}

/// What `hand_odds` was asked for `entry`, by the deck's ledger: the question alone, never what it is said to have come to.
fn asked_for(app: &App, deck: &str, entry: &str) -> Vec<Proof> {
    let all = ledger::read(read_file(app, &ledger::path(deck)).as_deref());
    all.into_iter().filter(|p| p.entry == entry).flat_map(|p| p.proofs).collect()
}

/// What of `w` is proven whole kept by the app. The rest of it, which is all of it where nothing is; none where nothing is left to ask.
fn goes_in(app: &mut App, of: &str, w: &CrewWrite) -> Option<CrewWrite> {
    let deck = deck_of(&w.resource).to_string();
    let all = Some(w.clone());
    let Some(list) = learn::deck_of(app, &deck).ok().flatten().filter(|_| w.resource.starts_with("guide:")) else {
        return all;
    };
    let engine = crews::engine(app)?;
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
    let (mut no, asked) = refused(app, &w.resource);
    let bare = Here { odds: &counted, text: &text, held: &held, refused: &[], stood: &[] };
    no.extend(asked.iter().filter_map(|i| json::parse_strict(i).ok()).flat_map(|input| match input {
        Element::Object(input) => proven_alone::odds_sentences(&input, &bare),
        _ => Vec::new(),
    }));
    let here = Here { refused: &no, stood: &stood, ..bare };
    // Guide and lines are one count, a deck in a run; a line has none today.
    let had: usize = engine
        .writes(of)
        .iter()
        .filter(|k| proven_alone::proved(k) && k.resource == w.resource)
        .map(|k| k.added.len())
        .sum();
    let room = proven_alone::MOST.saturating_sub(had);
    let proofs = |entry: &str| asked_for(app, &deck, entry);
    let parted = proven_alone::guide(w, &proofs, (room, !engine.knows(of)), &here);
    if parted.proven.is_empty() {
        return all;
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
    records(app, &deck, &print, &parted.proven);
    // The app is asked for the rest as the review has it now.
    let rest = engine.writes(of).into_iter().find(|k| k.n == w.n && k.pending());
    rest.filter(|k| !k.added.is_empty() || !k.removed.is_empty() || !k.entries.is_empty())
}

/// The proven entries' records in the deck's ledger, of the app's own making: a deck that changes afterwards marks them stale like any other.
fn records(app: &App, deck: &str, print: &str, entries: &[String]) {
    let path = ledger::path(deck);
    let Some(mut all) = ledger::read_or_none(read_file(app, &path).as_deref()) else { return };
    for p in all.iter_mut().filter(|p| entries.contains(&p.entry)) {
        for proof in &mut p.proofs {
            (proof.deck, proof.at) = (print.to_string(), now());
        }
        (p.status, p.checked_at) = (ledger::Status::Checked, now());
    }
    if let Ok(text) = ledger::write(&all) {
        // One that is not kept leaves the record that was there, which goes stale with the deck too.
        let _ = crate::tools::write_file(app, &path, &text);
    }
}

/// A playbook's entry with every field that says anything: nothing of it is left for the person to find out later.
fn whole(p: &Play) -> String {
    let steps = p.steps.iter().map(|s| format!("{}: {} {}", s.card, s.action, s.result)).collect::<Vec<_>>().join("; ");
    let sources = p.sources.iter().map(|s| format!("{} {}", s.ref_, s.note)).collect::<Vec<_>>().join("; ");
    let fields = [
        ("", format!("{} ({})", p.title, p.kind.word())),
        ("", p.body.clone()),
        ("Needs", p.needs.join(", ")),
        ("Steps", steps),
        ("Ends on", p.end_board.clone()),
        ("Through", p.through.join("; ")),
        ("Weak to", p.weak_to.join("; ")),
        ("When", p.situation.clone()),
        ("Do", p.choice.clone()),
        ("Why", p.why.clone()),
        ("Against", p.against.clone()),
        ("Going", if p.kind == PlayKind::Line { p.going.word().to_string() } else { String::new() }),
        ("From", sources),
    ];
    let said = fields.into_iter().filter(|(_, words)| !kotlin::is_blank(words));
    let said = said.map(|(label, words)| (label, kotlin::trim(&words).trim_end_matches('.').to_string()));
    said.map(|(label, words)| if label.is_empty() { words } else { format!("{label}: {words}") })
        .collect::<Vec<_>>()
        .join(". ")
}

/// The write in words, whole, from the write itself.
fn says(w: &CrewWrite) -> String {
    let line = |text: &str| one_line::flat(text, asking::DATA);
    let mut out: Vec<String> = Vec::new();
    out.extend(w.added.iter().map(|e| format!("Added: {}", line(e))));
    out.extend(w.removed.iter().map(|e| format!("Taken out: {}", line(e))));
    for e in &w.entries {
        let words = |text: &str| kotlinx::decode::<Play>(text, &JSON).map_or_else(|_| text.to_string(), |p| whole(&p));
        out.push(match (&e.before, &e.after) {
            (None, Some(after)) => format!("Added {}: {}", e.id, line(&words(after))),
            (Some(before), Some(after)) => {
                format!("Changed {}, from: {} To: {}", e.id, line(&words(before)), line(&words(after)))
            }
            (_, None) => format!("Taken out: {}", e.id),
        });
    }
    if out.is_empty() {
        out.push(format!("{} is written whole. Read it in the swarm's review before you say yes.", w.path));
    }
    out.join("\n")
}

/// What is left of `w` asked of the person, once, with what the app `found` of it.
fn asks(app: &mut App, of: &str, w: &CrewWrite, found: &[String]) {
    app.with(|writes: &mut Writes, _| writes.judged.insert(key(w)));
    let deck = deck_of(&w.resource).to_string();
    let proofs = w.added.iter().flat_map(|e| asked_for(app, &deck, e));
    let mut asked: Vec<String> = proofs.filter(|p| p.tool == "hand_odds").map(|p| p.input).collect();
    asked.sort_unstable();
    asked.dedup();
    let says = says(w);
    let change = Data {
        of: of.to_string(),
        n: w.n,
        resource: w.resource.clone(),
        says: says.clone(),
        added: w.added.clone(),
        asked,
    };
    let Ok(text) = kotlinx::encode(&change, &JSON) else { return };
    let place = match w.resource.split_once(':') {
        Some(("guide", _)) => "the guide",
        Some(("playbook", _)) => "the playbook",
        _ => "what it knows",
    };
    let first = units(kotlin::trim(says.lines().next().unwrap_or_default()), 160);
    let who = if w.task == crew_log::ROOT { "the orchestrator".to_string() } else { format!("a {}", w.role) };
    let ask = Ask {
        claim: format!("What {who} wrote in {place} after reading outside the app is right: {first}"),
        why: if kotlin::is_blank(&w.words) { "It did not say.".into() } else { w.words.clone() },
        pro: Vec::new(),
        con: found
            .iter()
            .map(|f| super::tray::Point { text: f.clone(), from: "the app".into(), outside: false, at: 0 })
            .collect(),
        changes: format!("It stays in {place}. A no takes it out again."),
        does: Some(Deed {
            kind: KIND.into(),
            of: format!("{of}/{}", w.n),
            data: text,
            key: key(w),
            was: String::new(),
            deck: learn::deck_print(app, &deck),
        }),
        by: Asker { who: "crew".into(), run: of.to_string(), task: w.task.clone() },
        outside: w.outside.clone(),
        unlike: String::new(),
    };
    // One that is not held, there being thirty already or its deck gone, waits in the crew's review as it does today.
    let _ = super::hold(app, &deck, &ask);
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
        let play = play.as_ref().filter(|p| p.kind == PlayKind::Line)?;
        Some(match own_line::judge(play, &here, &cancelled) {
            Judged::Asks(why) => format!("{id}: {why}"),
            Judged::Stands => format!("{id}: The same line stands in the playbook already."),
            Judged::Proven(_) => format!("{id}: The engine follows it to its board."),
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
    asks(app, &of, &w, &found);
    true
}

/// A yes: the write kept as the person's own Keep keeps it, as long as it is the one they were shown.
pub(super) fn does(app: &mut App, _: &str, q: &Question) -> Result<Vec<String>, String> {
    let (engine, d) = of(app, q)?;
    engine.keep(&d.of, d.n)?;
    Ok(vec![format!("{}/{}", d.of, d.n)])
}

/// Taken back after a yes: a Keep is for good, as it is in the review.
pub(super) fn undoes(_: &mut App, _: &str, _: &Question, _: &[String]) -> Result<(), String> {
    Err("What you kept is taken out where it stands now, in the guide or the playbook itself.".into())
}

/// A no: the write taken back.
pub(super) fn refuses(app: &mut App, _: &str, q: &Question) -> Result<(), String> {
    let (engine, d) = of(app, q)?;
    engine.undo(&d.of, d.n)
}

/// The change as the app reads it.
pub(super) fn shows(_: &App, q: &Question) -> String {
    data(q).map(|d| d.says).unwrap_or_default()
}

type Engine = std::sync::Arc<dyn crews::Engine>;

fn of(app: &App, q: &Question) -> Result<(Engine, Data), String> {
    let engine = crews::engine(app).ok_or("The swarm's review is on your desk: answer it there.")?;
    let d = data(q).ok_or("This question cannot be read by this version.")?;
    let asked = q.does.as_ref().map(|deed| deed.key.as_str()).unwrap_or_default();
    let w = engine.writes(&d.of).into_iter().find(|w| w.n == d.n);
    let w = w.ok_or("What it is about is not in the swarm's review any more.")?;
    if !w.pending() {
        return Err("It was decided in the swarm's review already.".into());
    }
    if key(&w) != asked || says(&w) != d.says {
        return Err("What was written is not as you were shown it any more.".into());
    }
    Ok((engine, d))
}
