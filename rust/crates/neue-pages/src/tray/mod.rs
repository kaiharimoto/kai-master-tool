//! The question tray as the window keeps it: `ai/questions/<deck>.json`, read once and again when anything put another in its place, and
//! written whole (IMPROVEMENTS 126).
//!
//! **The file shows, and sets nothing going.** What a yes does is done where it was pressed, there and then, and undone there: by this device's own
//! record ([`doing`]), which never leaves it. One that came by a sync, whatever it says, does nothing here.
//!
//! **Only the person answers.** [`answer`], [`take_back`] and [`later`] are called by the controls of their own window, and for a paired phone
//! by what it signed ([`decided`]); `neue-pages --test tray` names the files that may.

pub(crate) mod deeds;
pub(crate) mod dialog;
pub(crate) mod drafts;
pub(crate) mod ruling;
pub(crate) mod siding;
pub(crate) mod taught;
#[cfg(test)]
mod tests;
pub(crate) mod writes;

use std::sync::Arc;

use neue_core::ai::questions::asking::{self, Ask, Became, Held, Here};
use neue_core::ai::questions::cards;
use neue_core::ai::questions::doing::{self, Doing};
use neue_core::ai::questions::reading;
use neue_core::ai::questions::telling;
use neue_core::ai::questions::tray::{self, Deed, Question, State, Tray};
use neue_core::ai::remote::remote_feed::Ask as Shown;
use neue_core::ai::remote::remote_messages::Decide;
use neue_core::kotlin;
use neue_core::operator::held_questions;
use neue_core::operator::operator_inbox::QUESTION;
use neue_store::decks;

use crate::ai::AiState;
use crate::library::now;
use crate::operator;
use crate::shell::{self, App};
use crate::tools::{known_file, unknown, write_file};

/// What the tray of what belongs to no deck is called.
const NO_DECK: &str = "No saved deck";

/// A deck's tray as it was last read.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Of {
    /// The deck; empty for what belongs to none.
    pub deck: String,
    /// What it is called.
    pub name: String,
    /// Its questions.
    pub tray: Tray,
}

/// Every deck's tray, as the window shows them.
#[derive(Debug, Default)]
pub(crate) struct Trays {
    /// Each that has questions.
    pub all: Vec<Of>,
    /// How many files are there that do not read: they are left as they are, and it is said.
    pub unread: usize,
    /// How many questions wait, over every deck.
    pub waiting: usize,
    /// What the answers given on this device do.
    pub doing: Doing,
    /// Several are being answered: they are read again after the last.
    still: bool,
    /// What waits, as a paired phone is shown it.
    pub asks: Arc<Vec<Shown>>,
}

impl shell::Held for Trays {
    fn make(app: &App) -> Self {
        read_all(app)
    }
}

/// The name of the deck `id`; none where the library has no such deck.
pub(crate) fn name_of(app: &App, id: &str) -> Option<String> {
    if app.builder.deck_id.as_deref() == Some(id) {
        return Some(app.builder.name.clone());
    }
    let library = app.library.as_deref()?;
    decks::by_id(library, id).ok().flatten().map(|deck| deck.entry.name)
}

/// The tray in the file of `deck`, with its deck's name; none for a deck that is gone.
///
/// # Errors
///
/// It does not read.
fn read(app: &App, deck: &str) -> Result<Option<Of>, String> {
    let tray = of(app, deck)?;
    // An answer goes by the deck's own id: one that says it is another's is not answered in that one's name.
    if tray::path(&tray.deck_id) != tray::path(deck) {
        return Err(unknown(&tray::path(deck)));
    }
    let name = if tray.deck_id.is_empty() { Some(NO_DECK.to_string()) } else { name_of(app, &tray.deck_id) };
    Ok(name.map(|name| Of { deck: tray.deck_id.clone(), name, tray }))
}

/// What of `of` waits for an answer on this device: not what only another can carry out.
pub(crate) fn mine<'a>(app: &App, of: &'a Of) -> Vec<&'a Question> {
    of.tray.open().into_iter().filter(|q| deeds::elsewhere(app, q).is_none()).collect()
}

/// What of `of` waits, as the person is asked it: each question by itself, and as one what one swarm wrote after reading outside the app, unless
/// they want those `singly` too. In the order of the first of each.
pub(crate) fn items<'a>(app: &App, of: &'a Of, singly: bool) -> Vec<Vec<&'a Question>> {
    let mut out: Vec<(Option<String>, Vec<&Question>)> = Vec::new();
    for q in mine(app, of) {
        let run = if singly { None } else { writes::run(q) };
        match out.iter_mut().find(|(had, _)| run.is_some() && *had == run) {
            Some((_, all)) => all.push(q),
            None => out.push((run, vec![q])),
        }
    }
    out.into_iter().map(|(_, all)| all).collect()
}

/// How many times the person is asked `questions` (a deck, and a question's id): what one swarm wrote is asked at once. One that no longer waits here
/// counts by itself.
pub(crate) fn turns(app: &App, questions: &[(&str, &str)]) -> usize {
    let trays = app.held::<Trays>().map_or(&[][..], |trays| &trays.all);
    let mut turns = questions.len();
    for of in trays {
        for all in items(app, of, false) {
            let among = all.iter().filter(|q| questions.contains(&(of.deck.as_str(), q.id.as_str()))).count();
            turns -= among.saturating_sub(1);
        }
    }
    turns
}

/// What is asked of at once, as this window and a phone show it: the question itself, or a list of them.
pub(crate) fn shown(app: &App, of: &Of, all: &[&Question]) -> Shown {
    // What the app proved of the same swarm's is said over it, and is no part of what is answered.
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let run = all.first().and_then(|q| writes::run(q));
    let proved = count(run.map_or(0, |run| writes::inside(app, &run, &of.deck)));
    let over = all.iter().map(|q| writes::over(q)).fold(0_i32, i32::saturating_add);
    let mixed = all.iter().any(|q| writes::run(q).is_some() && !writes::adds(app, q));
    if let [q] = all {
        return Shown { proved, over, mixed, ..ask(app, of, q) };
    }
    Shown {
        proved,
        over,
        mixed,
        deck: of.deck.clone(),
        deck_name: of.name.clone(),
        question: None,
        change: if mixed {
            "They are done already. Yes leaves them as they are. No undoes them.".to_string()
        } else {
            "They are in already. Yes keeps them. No takes them out again.".to_string()
        },
        earlier: Vec::new(),
        title: telling::several(all.len()),
        too_long: false,
        parts: all.iter().map(|q| ask(app, of, q)).collect(),
    }
}

fn read_all(app: &App) -> Trays {
    let folder = format!("ai/{}", tray::FOLDER);
    let names = app.folder.as_ref().and_then(|root| root.list(&folder).ok()).unwrap_or_default();
    let mut trays = Trays::default();
    for name in names.iter().filter_map(|name| name.strip_suffix(".json")) {
        match read(app, name) {
            Ok(of) => trays.all.extend(of),
            Err(_) => trays.unread += 1,
        }
    }
    trays.all.sort_by(|a, b| kotlin::compare(&a.deck, &b.deck));
    trays.doing = doings(app).unwrap_or_default();
    let of = |of: &Of| items(app, of, false).iter().map(|all| shown(app, of, all)).collect::<Vec<_>>();
    let asks: Vec<Shown> = trays.all.iter().flat_map(of).collect();
    (trays.waiting, trays.asks) = (asks.len(), Arc::new(asks));
    trays
}

/// `q` of `of` as a phone is shown it: all that this device's own window shows of it.
fn ask(app: &App, of: &Of, q: &Question) -> Shown {
    Shown {
        deck: of.deck.clone(),
        deck_name: of.name.clone(),
        question: Some(q.told()),
        change: deeds::says(app, q).unwrap_or_default(),
        earlier: q.like.iter().filter_map(|id| of.tray.get(id)).map(|o| earlier(&of.tray, o)).collect(),
        title: writes::called(app, q).unwrap_or_default(),
        too_long: false,
        parts: Vec::new(),
        proved: 0,
        over: 0,
        mixed: false,
    }
}

/// An earlier question with what the person said to it, in a line: its words are quoted, or a claim could go on to say what they said.
pub(crate) fn earlier(tray: &Tray, q: &Question) -> String {
    let word = match tray.state(q) {
        State::Yes => "you said yes",
        State::No => "you said no",
        State::Open => "it waits too",
        State::Dropped => "it needed no answer",
    };
    let why = tray.answer(q).map(|a| a.words.as_str()).filter(|w| !kotlin::is_blank(w));
    let why = why.map(|why| format!(": {}", reading::quote(why, usize::MAX))).unwrap_or_default();
    format!("{} \u{2014} {word}{why}", reading::quote(&q.claim, usize::MAX))
}

/// What waits, as a paired phone is shown it.
pub(crate) fn asks(app: &App) -> Arc<Vec<Shown>> {
    app.held::<Trays>().map(|trays| trays.asks.clone()).unwrap_or_default()
}

/// **A phone's signed yes or no**, once its desk has checked the signature: held to what stands now, all that the phone showed, then taken as the
/// person's press at this window is, and what it does is done here.
///
/// # Errors
///
/// Why it was not taken.
pub fn decided(app: &mut App, said: &Decide, device: &str) -> Result<String, String> {
    const OTHER: &str = "That question is not as your phone showed it any more: open your desk again.";
    let of = read(app, &said.deck)?.filter(|of| of.deck == said.deck).ok_or("That deck is not on your desk.")?;
    if said.id == telling::SEVERAL {
        let hand = Hand { on: device.to_string(), via: "phone" };
        let all: Option<Vec<(String, String)>> = said.parts.iter().map(|p| p.split_once('/')).map(owned).collect();
        return answer_all(app, &said.deck, &all.unwrap_or_default(), said.yes, &said.why, &hand)
            .map(|did| did.words());
    }
    let q = of.tray.get(&said.id).ok_or("That question is not on your desk any more.")?;
    // Why an answered one is not taken is said by what takes it.
    let waits = of.tray.state(q) == State::Open;
    if waits && telling::print_ask(&ask(app, &of, q)).as_deref() != Some(&said.print) {
        return Err(OTHER.to_string());
    }
    let hand = Hand { on: device.to_string(), via: "phone" };
    let did = answer(app, (&said.deck, &said.id, &q.print()), said.yes, &said.why, &hand);
    let stands = self::of(app, &said.deck)?.get(&said.id).and_then(Question::answer).is_some();
    match did {
        Err(why) if waits && stands => Ok(if said.yes {
            format!("Your yes is taken. It could not be carried out: {why}")
        } else {
            format!("Your no is taken. What it was about still stands, as it could not be undone: {why}")
        }),
        Err(why) if waits && !said.yes => Err(format!("Your no could not be carried out, so it is asked again: {why}")),
        Err(why) => Err(why),
        Ok(()) if said.yes => Ok("You said yes.".to_string()),
        Ok(()) => Ok(no(app, &said.deck, &said.id)),
    }
}

/// Said once the person has said no to `id`.
fn no(app: &App, deck: &str, id: &str) -> String {
    let waits = of(app, deck).is_ok_and(|tray| tray.get(id).is_some_and(|q| writes::waits(app, q)));
    if waits { format!("You said no. {}", writes::WAITS) } else { "You said no. It is not asked again.".to_string() }
}

/// What the answers given on this device do.
fn doings(app: &App) -> Result<Doing, String> {
    let text = known_file(app, doing::PATH)?;
    text.map_or_else(|| Ok(Doing::default()), |text| doing::read(&text).ok_or_else(|| unknown(doing::PATH)))
}

fn keep_doings(app: &App, doing: &Doing) -> Result<(), String> {
    write_file(app, doing::PATH, &doing::encode(doing).map_err(|why| why.to_string())?)
}

/// The trays read, where Ai is on and nothing has read them yet. Whether they were.
pub(crate) fn ready(app: &mut App) -> bool {
    let reads = app.folder.is_some() && app.settings().ai.enabled && app.held::<Trays>().is_none();
    if reads {
        app.with(|_: &mut Trays, _| ());
    }
    reads
}

/// Read again: a sync or a backup put others there, or a deck went or has another name.
pub(crate) fn read_again(app: &mut App) {
    if app.held::<Trays>().is_some_and(|trays| !trays.still) {
        app.with(|trays: &mut Trays, app| *trays = read_all(app));
    }
    // A no to a change is one on its card too.
    if app.held::<AiState>().is_some() {
        app.with(|ai: &mut AiState, _| ai.looks_again());
    }
}

/// The deck `deck` was deleted, here or elsewhere: what this device did for its questions is nobody's to undo any more.
pub(crate) fn deck_gone(app: &mut App, deck: &str) {
    if let Ok(doing) = doings(app)
        && doing.without(deck) != doing
    {
        // One that stays says what was done for a deck that is not there, and nothing reads it.
        let _ = keep_doings(app, &doing.without(deck));
    }
}

/// What waits for the person: how many, over every deck.
pub(crate) fn waiting(app: &App) -> usize {
    app.held::<Trays>().map_or(0, |trays| trays.waiting)
}

/// Whether anything was ever asked that the person can still read.
pub(crate) fn any(app: &App) -> bool {
    // What went in by itself is told there too, where nothing was ever asked.
    !writes::went_in(app).is_empty() || app.held::<Trays>().is_some_and(|trays| !trays.all.is_empty())
}

/// What there is to read where nothing waits.
pub(crate) fn to_read(app: &App) -> &'static str {
    if writes::went_in(app).is_empty() { "What you answered" } else { "What went in by itself, and what you answered" }
}

/// The tray of `deck`, an empty one where it has none; of what belongs to no deck, for an empty id.
///
/// # Errors
///
/// It is there and does not read: it is never taken for an empty one.
pub(crate) fn of(app: &App, deck: &str) -> Result<Tray, String> {
    let path = tray::path(deck);
    known_file(app, &path)?.map_or_else(|| Ok(Tray::of(deck)), |text| tray::read(&text).ok_or_else(|| unknown(&path)))
}

/// `next` in place of `was`, where it says anything else, and on show.
fn keep(app: &mut App, deck: &str, was: &Tray, next: &Tray) -> Result<(), String> {
    if was == next {
        return Ok(());
    }
    write_file(app, &tray::path(deck), &tray::encode(next).map_err(|why| why.to_string())?)?;
    if let Some(claude) = operator::desk(app) {
        let name = if deck.is_empty() { None } else { name_of(app, deck) };
        let told = held_questions::told(name.as_deref().unwrap_or(NO_DECK), was, next);
        claude.tells(QUESTION, told);
    }
    read_again(app);
    Ok(())
}

/// `ask` held in the tray of `deck`, and what became of it, with the tray it was asked in.
///
/// # Errors
///
/// The tray does not read, or was not written: nothing is held then.
pub(crate) fn hold(app: &mut App, deck: &str, ask: &Ask) -> Result<(Tray, Held), String> {
    let was = of(app, deck)?;
    let beside: Vec<String> =
        cards::noes(&was, &ask.claim, ask.does.as_ref(), &app.builder.cards).iter().map(|q| q.id.clone()).collect();
    let held = asking::hold_beside(&was, ask, &beside, now());
    if let Held::New(next, _) | Held::Waits(next, ..) = &held {
        keep(app, deck, &was, next)?;
    }
    Ok((was, held))
}

/// Whose hand it was: this device's own window, or a phone that signed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hand {
    /// The device.
    pub on: String,
    /// "desk" or "phone".
    pub via: &'static str,
}

impl Hand {
    /// The person at this window.
    pub fn here(app: &App) -> Self {
        Hand { on: crate::sync::device_name(app), via: if app.android { "phone" } else { "desk" } }
    }

    fn now(&self) -> Here<'_> {
        Here { now: now(), on: &self.on, via: self.via }
    }
}

/// **The person's answer** to the question `id` of `deck`, as they were shown it. What a yes does is done at once, here.
///
/// # Errors
///
/// Why it was not taken, or why what it does could not be done: the answer stands then.
pub(crate) fn answer(
    app: &mut App,
    (deck, id, print): (&str, &str, &str),
    yes: bool,
    why: &str,
    hand: &Hand,
) -> Result<(), String> {
    let was = of(app, deck)?;
    if let Some(there) = was.get(id).and_then(|q| deeds::elsewhere(app, q)) {
        return Err(there);
    }
    let next = asking::answer(&was, id, print, yes, why, &hand.now())?;
    // Known here before it is said anywhere: an app that closes between the two still knows what it was told to do.
    let before = doings(app)?;
    let does = next.get(id).filter(|q| !deeds::is_word(q));
    let taken = does.map_or_else(
        || before.clone(),
        |q| {
            // A no to what stands already is to be carried out, perhaps later: that is known here, and never read out of the tray's file.
            let taken = before.took(deck, q);
            if deeds::of(q).is_some_and(|kind| kind.refuses.is_some()) { taken.refused(deck, q) } else { taken }
        },
    );
    if taken != before {
        keep_doings(app, &taken)?;
    }
    if let Err(why) = keep(app, deck, &was, &next) {
        let _ = keep_doings(app, &before);
        return Err(why);
    }
    match carry(app, deck, id) {
        // What an earlier yes let in is taken out with this no, once a later write is decided.
        Err(_) if !yes && of(app, deck)?.get(id).is_some_and(|q| writes::waits(app, q)) => return Ok(()),
        did => did?,
    }
    if yes { Ok(()) } else { refuse(app, deck, id) }
}

fn owned(two: Option<(&str, &str)>) -> Option<(String, String)> {
    two.map(|(a, b)| (a.to_string(), b.to_string()))
}

/// What came of one answer to several.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Did {
    /// Whether it was a yes.
    pub yes: bool,
    /// The questions it answered.
    pub ids: Vec<String>,
    /// How many of the list it does not count for: they were settled meanwhile, or say another thing now and are asked again.
    pub others: usize,
    /// Whether it was taken back again.
    pub back: bool,
    /// How many of its noes wait for a later change to be decided.
    pub later: usize,
    /// What could not be done, by its name, and why.
    pub failed: Vec<String>,
}

impl Did {
    /// It in words, for whoever gave it.
    pub fn words(&self) -> String {
        let mut said = match (self.yes, self.ids.len()) {
            _ if self.back => "Taken back: what your yes let in is out again.".to_string(),
            (yes, 0) => format!("Your {} was not taken.", if yes { "yes" } else { "no" }),
            (yes, 1) => format!("You said {} to one.", if yes { "yes" } else { "no" }),
            (true, n) => format!("You said yes to all {n}."),
            (false, n) => format!("You said no to all {n}. They are not asked again."),
        };
        if self.others > 0 {
            let (n, is) = (self.others, if self.others == 1 { "is" } else { "are" });
            said += &format!(" {n} of the list {is} not as you were shown any more, and {is} not part of it.");
        }
        if self.later > 0 {
            let (n, is) = (self.later, if self.later == 1 { "is" } else { "are" });
            said += &format!(
                " {n} {is} taken out as soon as you have answered a later change to the same place, which waits too."
            );
        }
        for why in &self.failed {
            said += &format!("\nNot done: {why}");
        }
        said
    }
}

/// **The person's one answer to several questions** of `deck`, each named by its id and the print of what they were shown of it. It counts for those
/// and for nothing else: one that is not as it was shown is left as it is, and asked again.
///
/// # Errors
///
/// None of them is as it was shown, or the tray does not read.
pub(crate) fn answer_all(
    app: &mut App,
    deck: &str,
    all: &[(String, String)],
    yes: bool,
    why: &str,
    hand: &Hand,
) -> Result<Did, String> {
    let of = read(app, deck)?.filter(|of| of.deck == deck).ok_or("That deck is not here.")?;
    let as_shown = |(id, print): &&(String, String)| {
        let q = of.tray.get(id).filter(|q| of.tray.state(q) == State::Open);
        q.is_some_and(|q| telling::print_ask(&ask(app, &of, q)).as_ref() == Some(print))
    };
    let mut those: Vec<&Question> = Vec::new();
    for q in all.iter().filter(as_shown).filter_map(|(id, _)| of.tray.get(id)) {
        if !those.contains(&q) {
            those.push(q);
        }
    }
    if those.is_empty() {
        return Err("None of these is as you were shown it any more. Read them once more.".to_string());
    }
    let others = all.len() - those.len();
    // The newest first, so that nothing is taken out from under what was written on top of it.
    those.sort_by_key(|q| std::cmp::Reverse(writes::order(q)));
    let those: Vec<(&Question, String)> = those
        .into_iter()
        .map(|q| (q, writes::called(app, q).unwrap_or_else(|| reading::quote(&q.claim, 160))))
        .collect();
    let mut did = Did { yes, others, ..Did::default() };
    at_once(app, |app| {
        for (q, name) in those {
            let answered = answer(app, (deck, &q.id, &q.print()), yes, why, hand);
            let tray = self::of(app, deck).ok();
            if let Some(q) = tray.as_ref().and_then(|tray| tray.get(&q.id)).filter(|q| q.answer().is_some()) {
                did.ids.push(q.id.clone());
                did.later += usize::from(writes::waits(app, q));
            }
            did.failed.extend(answered.err().map(|why| format!("{name}. {why}")));
        }
    });
    Ok(did)
}

/// `does` with the trays read again once it is through, and not after each thing it does.
fn at_once(app: &mut App, does: impl FnOnce(&mut App)) {
    let still = |app: &mut App, is: bool| {
        if app.held::<Trays>().is_some() {
            app.with(|trays: &mut Trays, _| trays.still = is);
        }
    };
    still(app, true);
    does(app);
    still(app, false);
    read_again(app);
}

/// **The person takes one answer to several back**, and with it what it did, the newest first. What could not be undone, by its name, and why.
pub(crate) fn take_all_back(app: &mut App, deck: &str, ids: &[String], hand: &Hand) -> Vec<String> {
    let mut failed = Vec::new();
    at_once(app, |app| {
        for id in ids {
            let name = of(app, deck).ok().and_then(|tray| tray.get(id).map(|q| reading::quote(&q.claim, 160)));
            if let Err(why) = take_back(app, deck, id, hand) {
                failed.push(format!("{}. {why}", name.unwrap_or_default()));
            }
        }
    });
    failed
}

/// What a no does by itself, where the change stands already and waits for the person: it is taken back, and what came of that written under it. Where a
/// later change has to be decided first it waits for that ([`writes::waits`]), and where what a swarm wrote cannot be taken out it is asked again.
fn refuse(app: &mut App, deck: &str, id: &str) -> Result<(), String> {
    let was = of(app, deck)?;
    let Some(q) = was.get(id).cloned() else { return Ok(()) };
    let Some(refuses) = deeds::of(&q).and_then(|kind| kind.refuses) else { return Ok(()) };
    if writes::waits(app, &q) {
        return Ok(());
    }
    let did = refuses(app, deck, &q);
    let became = did.clone().map_or_else(Became::Failed, |()| Became::Undone);
    let (was, hand) = (of(app, deck)?, Hand::here(app));
    let asks = did.is_err() && q.does.as_ref().is_some_and(|deed| deed.kind == writes::KIND);
    let next = if asks { asking::reopen(&was, id, hand.now().now) } else { was.clone() };
    keep(app, deck, &was, &asking::became(&next, id, &became, &hand.now()))?;
    let doing = doings(app)?;
    let carried = doing.carried(deck, id);
    if carried != doing {
        keep_doings(app, &carried)?;
    }
    did
}

/// **The person takes their answer back**, and with it what this device did for it.
///
/// # Errors
///
/// It has none, was not written, or what it did could not be undone.
pub(crate) fn take_back(app: &mut App, deck: &str, id: &str, hand: &Hand) -> Result<(), String> {
    let was = of(app, deck)?;
    if let Some(there) = was.get(id).and_then(|q| deeds::elsewhere(app, q)) {
        return Err(there);
    }
    if was.get(id).is_some_and(deeds::lasts) {
        return Err("That was done for good: change it where it stands now.".into());
    }
    let next = asking::take_back(&was, id, &hand.now())?;
    let q = was.get(id).ok_or("That question is not here any more.")?;
    let all: Vec<String> = std::iter::once(q).chain(was.twins(q)).map(|q| q.id.clone()).collect();
    let before = doings(app)?;
    let back = all.iter().fold(before.clone(), |doing, id| doing.back(deck, id));
    if back != before {
        keep_doings(app, &back)?;
    }
    if let Err(why) = keep(app, deck, &was, &next) {
        let _ = keep_doings(app, &before);
        return Err(why);
    }
    // Each is tried, whatever becomes of another.
    let undone: Vec<Result<(), String>> = all.iter().map(|id| carry(app, deck, id)).collect();
    let tray = of(app, deck)?;
    let waits = |id: &String| tray.get(id).is_some_and(|q| writes::waits(app, q));
    // One under a later write is taken out once that is decided.
    undone.into_iter().zip(&all).filter(|(_, id)| !waits(id)).try_for_each(|(did, _)| did)
}

/// **The person applied the change `deed` themselves**: their no to it is taken back, and a question of it needs no answer any more. Their newer
/// word goes before their older one.
///
/// # Errors
///
/// The tray does not read, or was not written.
pub(crate) fn applied(app: &mut App, deck: &str, deed: &Deed) -> Result<(), String> {
    let no = cards::asked(&of(app, deck)?, deed).filter(|(_, state)| *state == State::No).map(|(q, _)| q.id.clone());
    if let Some(id) = no {
        let hand = Hand::here(app);
        take_back(app, deck, &id, &hand)?;
    }
    settled(app, deck, deed, "You applied that change.")
}

/// **The person said on its card what becomes of the change `deed`**: a question of it needs no answer any more, for `why`. What they have answered
/// stands.
///
/// # Errors
///
/// The tray does not read, or was not written.
pub(crate) fn settled(app: &mut App, deck: &str, deed: &Deed, why: &str) -> Result<(), String> {
    let was = of(app, deck)?;
    let same: Vec<String> = was.all().filter(|q| q.changes_as(deed)).map(|q| q.id.clone()).collect();
    let next = same.iter().fold(was.clone(), |tray, id| asking::drop(&tray, id, why, now()));
    keep(app, deck, &was, &next)
}

/// **The person puts it off** until after the others.
///
/// # Errors
///
/// It does not wait, or was not written.
pub(crate) fn later(app: &mut App, deck: &str, id: &str, hand: &Hand) -> Result<(), String> {
    let was = of(app, deck)?;
    keep(app, deck, &was, &asking::later(&was, id, &hand.now())?)
}

/// What this device still has to do about `q`, for the person to press: a yes that could not be carried out, or was given as the app closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Left {
    /// What the yes was for.
    ToDo,
    /// The undoing of it.
    ToUndo,
}

/// [`Left`], of a question of `of`. What this device did for a yes is to be undone once the person has said no to it, here or on another device.
pub(crate) fn left(doing: &Doing, of: &Tray, deck: &str, q: &Question) -> Option<Left> {
    if doing.undoes(deck, &q.id) || doing.did(deck, &q.id) && of.state(q) == State::No {
        Some(Left::ToUndo)
    } else if doing.does(deck, q) && of.state(q) == State::Yes {
        Some(Left::ToDo)
    } else {
        None
    }
}

/// What this device is to do or undo about `id`, done, and what came of it written here and under the question.
///
/// # Errors
///
/// It could not be done. It is not tried again until the person presses it.
pub(crate) fn carry(app: &mut App, deck: &str, id: &str) -> Result<(), String> {
    let (doing, was) = (doings(app)?, of(app, deck)?);
    let Some(q) = was.get(id).cloned() else { return Ok(()) };
    let Some(left) = left(&doing, &was, deck, &q) else { return Ok(()) };
    let did = match (left, deeds::of(&q)) {
        (_, None) => Err(deeds::UNKNOWN.to_string()),
        (Left::ToDo, Some(deed)) => (deed.does)(app, deck, &q).map(Became::Done),
        (Left::ToUndo, Some(deed)) => {
            let made = doing.of(deck, id).map(|t| t.made.clone()).unwrap_or_default();
            (deed.undoes)(app, deck, &q, &made).map(|()| Became::Undone)
        }
    };
    let became = did.unwrap_or_else(Became::Failed);
    let next = match &became {
        Became::Done(made) => doing.done(deck, id, made),
        Became::Failed(why) => doing.failed(deck, id, why),
        Became::Undone => doing.over(deck, id),
    };
    keep_doings(app, &next)?;
    let was = of(app, deck)?;
    let hand = Hand::here(app);
    keep(app, deck, &was, &asking::became(&was, id, &became, &hand.now()))?;
    if let Became::Failed(why) = became { Err(why) } else { Ok(()) }
}

/// The answered ones of `tray`, the newest answer first.
pub(crate) fn answered(tray: &Tray) -> Vec<&Question> {
    let mut all: Vec<&Question> = tray.all().filter(|q| q.answer().is_some()).collect();
    all.sort_by_key(|q| std::cmp::Reverse(q.answer().map(|a| a.at)));
    all
}
