//! Plan (`PlanTab`): the event as it is written down; beside it the odds at it, what is due and when, what the policy asks
//! of its tier, and whether the deck is ready to register.

use neue_core::ai::code::code_reading;
use neue_core::deck::deck_rules::DeckRules;
use neue_core::deck::deck_validator::{self, DeckValidation};
use neue_core::kotlin;
use neue_core::model::card::Card;
use neue_core::model::deck::Deck;
use neue_core::prep::event_odds::{self, Reading};
use neue_core::prep::practice_plan::Kind;
use neue_core::prep::prep_model::{DECKLIST_NEURON, DECKLIST_ONLINE, DECKLIST_PAPER};
use neue_core::prep::prep_plan::Item;
use neue_core::prep::written_day::{self, Written};
use neue_core::prep::{dates, pct, policy, prep_plan, weak_spot};
use neue_core::siding::deck_siding::{Matchup, SidePlan};
use neue_core::stored::generated::PrepEvent;
use neue_core::ydk::ydk_codec::YdkDocument;
use neue_kit::kit::Role;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_store::decks::StoredDeck;
use skia_safe::textlayout::TextAlign;

use super::{BODY, PLAIN, Sheet, number};
use crate::pages::format;
use crate::parts;
use crate::prep::{self, ALL_VERSIONS, Prep as Kept};
use crate::rules;
use crate::shell::{App, Drawn, Menu, Note, Row};
use crate::webs::{self, Webs};

pub(super) const NAME: &str = "prep:in:name";
pub(super) const DATE: &str = "prep:in:date";
const PLAYERS: &str = "prep:in:players";
const REST: &str = "prep:in:rest";
const REST_WIN: &str = "prep:in:rest-win";
const DUE: &str = "prep:in:due";
const CHECK_IN: &str = "prep:in:check-in";
pub(super) const NOTES: &str = "prep:in:notes";
const TIER: &str = "prep:tier:";
const CLOCK: &str = "prep:clock:";
const METHOD: &str = "prep:method:";
const WEB: &str = "prep:field";
const DECK: &str = "prep:deck";
const REMOVE: &str = "prep:remove";
/// Down to the odds and the rounds on a phone, which has them under the form, and where they stand.
const DOWN: &str = "prep:down";
/// What nobody has said of the room is everyone else's.
const EVERYONE: &str = "prep:everyone";
const ODDS: &str = "prep:odds";
/// A deck of the field: the one being named, its Add, and by its id its share and its way out.
pub(super) const FOE: &str = "prep:in:foe";
const ADD: &str = "prep:foe:add";
const SHARE: &str = "prep:in:share:";
const OUT: &str = "prep:foe:out:";

const TIERS: [&str; 4] = ["1 \u{b7} Locals", "2 \u{b7} Regional", "3 \u{b7} YCS", "4 \u{b7} Worlds"];
const METHODS: [(&str, &str); 3] =
    [(DECKLIST_PAPER, "Paper"), (DECKLIST_NEURON, "NEURON"), (DECKLIST_ONLINE, "Online")];
/// Beside a date that is none.
const NO_DATE: &str = "not a date yet: as in 23 January 2027";
/// The same of two numbers either of which may be the month.
const EITHER: &str = "day or month first? Write the month's name";

/// A day as it is kept, once it is one, however it was written; what was typed until then, its spaces too.
fn day_of(said: &str) -> String {
    match written_day::written(said) {
        Written::Day(day) => day,
        _ => dates::parse_day(said).map_or_else(|| said.to_string(), |_| kotlin::trim(said).to_string()),
    }
}
/// Practising is worth naming from half a point of the range on.
const WORTH: f64 = 0.5;

// ---- what is changed --------------------------------------------------------------------------------------------------

/// The same for a choice: the one in force already, pressed again, is no change.
fn choose(app: &mut App, change: impl Fn(PrepEvent) -> PrepEvent) {
    let now = app.held::<Kept>().and_then(|prep| prep.active());
    if now.is_some_and(|event| change(event.clone()) != *event) {
        put(app, change);
    }
}

/// The event being prepared for made what `change` makes of it, written a moment after the last key.
fn put(app: &mut App, change: impl FnOnce(PrepEvent) -> PrepEvent) {
    app.with(|prep: &mut Kept, app| {
        let Some(event) = prep.active().cloned() else { return };
        prep.put_event(app, change(event), false, true);
    });
}

/// What the event says in the field called `name`.
pub(super) fn kept(event: &PrepEvent, name: &str) -> Option<String> {
    let above = |n: i32| if n > 0 { n.to_string() } else { String::new() };
    Some(match name {
        NAME => event.name.clone(),
        DATE => event.date.clone(),
        PLAYERS => above(event.attendance),
        REST => above(event.other_share),
        REST_WIN => event.other_win.to_string(),
        DUE => event.deadline.clone().unwrap_or_default(),
        CHECK_IN => event.check_in.clone().unwrap_or_default(),
        NOTES => event.notes.clone(),
        _ => return None,
    })
}

/// The field called for a deck's share, and what it says.
pub(super) fn share_field(deck: &str) -> String {
    format!("{SHARE}{deck}")
}

pub(super) fn is_share(name: &str) -> bool {
    name.starts_with(SHARE)
}

pub(super) fn share_kept(app: &App, name: &str) -> Option<String> {
    let (deck, webs) = (name.strip_prefix(SHARE)?, app.held::<Webs>()?);
    let event = app.held::<Kept>()?.active()?;
    let share = webs.library().by_id(event.web_id.as_deref())?.entry(deck)?.share;
    Some(share.map(|n| n.to_string()).unwrap_or_default())
}

/// A deck expected at the event, by its name alone: one with no cards yet in the event's field, which is begun under the
/// event's name where it has none. Its id, or that of the one already there by that name.
pub(super) fn expect(app: &mut App, name: &str) -> Option<String> {
    let name = kotlin::trim(name).to_string();
    let event = app.held::<Kept>()?.active()?.clone();
    if name.is_empty() {
        return None;
    }
    let (web, added) = app.with(|webs: &mut Webs, app| {
        let there = webs.library().by_id(event.web_id.as_deref()).cloned();
        let same = |d: &&StoredDeck| kotlin::lowercase(&d.entry.name) == kotlin::lowercase(&name);
        if let Some(web) = &there
            && let Some(deck) = webs.decks_of(web).iter().find(|d| same(d))
        {
            return (web.id.clone(), Ok(deck.entry.id.clone()));
        }
        let web = there.map_or_else(|| webs.create(app, super::untitled(&event.name)), |w| w.id);
        let added = webs.add(app, &web, &name, &YdkDocument::default(), "");
        (web, added)
    });
    if event.web_id.as_ref() != Some(&web) {
        put(app, |e| PrepEvent { web_id: Some(web), ..e });
    }
    match added {
        Ok(id) => Some(id),
        Err(why) => {
            app.note(format!("The deck was not added: {why}"));
            None
        }
    }
}

/// Whether more than its name and its share would go with `deck`: a plan against it, a game logged, or a guide.
fn has_more(app: &App, deck: &str) -> bool {
    let (Some(prep), Some(webs)) = (app.held::<Kept>(), app.held::<Webs>()) else { return false };
    let planned = |d: &StoredDeck| {
        let theirs = |m: &&Matchup| m.deck_id.as_deref() == Some(deck);
        let empty = |p: &SidePlan| p.out.is_empty() && p.into.is_empty() && kotlin::is_blank(&p.note);
        webs::siding_of(app, d)
            .matchups
            .iter()
            .filter(theirs)
            .any(|m| !empty(&m.first) || !empty(&m.second) || !kotlin::is_blank(&m.note))
    };
    let guide = format!("ai/guides/{deck}.book.json");
    prep.doc().games.iter().any(|g| g.opponent == deck)
        || webs.saved().iter().any(planned)
        || app.folder.as_ref().is_some_and(|root| !root.is_none(&guide))
}

/// A deck that was only a name, out of the field again.
fn forget(app: &mut App, deck: &str) {
    let Some((event, web)) =
        app.held::<Kept>().and_then(|prep| prep.active()).and_then(|e| Some((e.id.clone(), e.web_id.clone()?)))
    else {
        return;
    };
    let named = app.held::<Webs>().and_then(|webs| webs.deck(deck)).filter(|d| d.entry.deck.total_cards() == 0);
    let Some(name) = named.map(|d| d.entry.name.clone()) else { return };
    if has_more(app, deck) {
        // An Undo writes its name again, and nothing of these: it is asked for as it is on Format.
        return format::ask_remove(app, deck);
    }
    let share = share_kept(app, &share_field(deck)).unwrap_or_default();
    if let Err(why) = app.with(|webs: &mut Webs, app| webs.remove(app, &web, deck)) {
        return app.note(format!("The deck was not taken out: {why}"));
    }
    // Its cross comes to stand where Add was, and a second press there took out what the first had put in, unsaid.
    app.notes.say(Note::new(format!("{name} is taken out of the field")).with("Undo", move |app| {
        if app.held::<Kept>().and_then(|prep| prep.active()).is_some_and(|e| e.id == event)
            && let Some(deck) = expect(app, &name)
        {
            wrote(app, &share_field(&deck), &share);
        }
    }));
}

pub(super) fn wrote(app: &mut App, name: &str, said: &str) {
    if let Some(deck) = name.strip_prefix(SHARE) {
        let Some(web) = app.held::<Kept>().and_then(|prep| prep.active()?.web_id.clone()) else { return };
        let share = number(said, 3).map(|n| n.clamp(0, 100));
        app.with(|webs: &mut Webs, app| webs.share(app, &web, deck, share));
        return;
    }
    let some = |words: &str| Some(words.to_string()).filter(|words| !kotlin::is_blank(words));
    let percent = |or: i32| number(said, 3).map_or(or, |n| n.clamp(0, 100));
    put(app, |e| match name {
        NAME => PrepEvent { name: said.to_string(), ..e },
        DATE => PrepEvent { date: day_of(said), ..e },
        PLAYERS => PrepEvent { attendance: number(said, 5).unwrap_or(0), ..e },
        REST => PrepEvent { other_share: percent(0), ..e },
        REST_WIN => PrepEvent { other_win: percent(50), ..e },
        DUE => PrepEvent { deadline: some(kotlin::trim_start(said)), ..e },
        CHECK_IN => PrepEvent { check_in: some(said), ..e },
        NOTES => PrepEvent { notes: said.to_string(), ..e },
        _ => e,
    });
}

pub(super) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    let at = |prefix: &str| name.strip_prefix(prefix).and_then(|at| at.parse::<usize>().ok());
    if let Some(tier) = at(TIER).and_then(|at| i32::try_from(at).ok()) {
        choose(app, |e| PrepEvent { tier: tier + 1, ..e });
    } else if let Some(deck) = name.strip_prefix(OUT) {
        forget(app, deck);
    } else if let Some(at) = at(CLOCK) {
        choose(app, |e| PrepEvent { count_time: at == 1, ..e });
    } else if let Some((method, _)) = at(METHOD).and_then(|at| METHODS.get(at)) {
        choose(app, |e| PrepEvent { decklist: (*method).to_string(), ..e });
    } else {
        match name {
            WEB => app.menu = web_menu(app, drawn.under_choice(WEB)),
            DECK => app.menu = deck_menu(app, drawn.under_choice(DECK)),
            DOWN => down(app, drawn),
            EVERYONE => everyone(app),
            REMOVE => app.with(|prep: &mut Kept, app| {
                let Some(id) = prep.active().map(|e| e.id.clone()) else { return };
                prep.remove_event(app, &id);
            }),
            _ => return false,
        }
    }
    true
}

/// The page drawn up until the odds stand at its top, or as far as it goes.
fn down(app: &mut App, drawn: &Drawn<'_>) {
    let (Some(odds), Some(page)) = (drawn.placed.whole(ODDS), drawn.placed.whole(BODY)) else { return };
    let Some((_, most)) = drawn.placed.scroll(BODY) else { return };
    let to = app.scrolled(BODY) as f32 + odds[1] - page[1];
    app.scrolls.insert(BODY.to_string(), to.clamp(0.0, most.max(0) as f32));
}

/// The web made the event's field, and its starred deck the event's (`chooseField`). That one is a copy of the person's own,
/// called the same: the event moved to it unsaid, and a deck mended in the library was not the one on the judge's list
/// (B984). So it is said, with a way back to the deck there was.
fn choose_field(app: &mut App, web: Option<&str>, mine: Option<&str>) {
    let Some(was) = app.held::<Kept>().and_then(|prep| prep.active()).cloned() else { return };
    let deck = mine.map(str::to_string).or(was.deck_id.clone());
    put(app, |e| PrepEvent { web_id: web.map(str::to_string), deck_id: deck.clone(), ..e });
    let Some(webs) = app.held::<Webs>() else { return };
    let named = |id: &Option<String>| webs.deck(id.as_deref()?).map(|d| d.entry.name.clone());
    let there = webs.library().by_id(web).filter(|_| deck != was.deck_id && named(&was.deck_id).is_some());
    let Some((web, now)) = there.zip(named(&deck)) else { return };
    let words = format!("The event now goes by {now} in {}, a deck of its own", web.name);
    let back = move |app: &mut App| {
        app.with(|prep: &mut Kept, app| {
            let event = prep.doc().events.iter().find(|e| e.id == was.id).cloned();
            if let Some(event) = event {
                prep.put_event(app, PrepEvent { deck_id: was.deck_id.clone(), ..event }, false, false);
            }
        });
    };
    app.notes.say(Note::new(words).with("Keep the one I had", back).lasting(12_000));
}

/// The webs an event's field can be; the web's own starred deck comes with it.
fn web_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let (prep, webs) = (app.held::<Kept>()?, app.held::<Webs>()?);
    let event = prep.active()?;
    let now = webs.library().by_id(event.web_id.as_deref()).map(|w| w.id.as_str());
    let row = |key: &str, words: &str, web: Option<String>, mine: Option<String>| {
        let chosen = now == web.as_deref();
        Row::new(key, words, move |app: &mut App| {
            choose_field(app, web.as_deref(), mine.as_deref());
        })
        .chosen(chosen)
    };
    let mut rows = vec![row("none", "None", None, None)];
    rows.extend(webs.library().webs.iter().map(|w| {
        let mine = w.entries.iter().find(|e| e.mine).map(|e| e.deck_id.clone());
        row(&w.id, &w.name, Some(w.id.clone()), mine)
    }));
    Some(Menu::new("prepfield", at, rows))
}

/// The library's decks, the web's starred ones first and said to be the person's.
fn deck_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let (prep, webs) = (app.held::<Kept>()?, app.held::<Webs>()?);
    let event = prep.active()?;
    let web = webs.library().by_id(event.web_id.as_deref());
    let starred = |id: &str| web.is_some_and(|w| w.entry(id).is_some_and(|e| e.mine));
    let now = event.deck_id.as_deref().and_then(|id| webs.deck(id)).map(|d| d.entry.id.as_str());
    let mut decks: Vec<&StoredDeck> = webs.saved().iter().collect();
    decks.sort_by(|a, b| {
        let first = |d: &StoredDeck| !starred(&d.entry.id);
        let name = |d: &StoredDeck| kotlin::lowercase(&d.entry.name);
        first(a).cmp(&first(b)).then_with(|| kotlin::compare(&name(a), &name(b)))
    });
    let row = |key: &str, words: String, deck: Option<String>| {
        let chosen = now == deck.as_deref();
        Row::new(key, words, move |app: &mut App| put(app, |e| PrepEvent { deck_id: deck.clone(), ..e })).chosen(chosen)
    };
    let mut rows = vec![row("none", "None".to_string(), None)];
    rows.extend(decks.into_iter().map(|d| {
        let words = named(d, starred(&d.entry.id));
        row(&d.entry.id, words, Some(d.entry.id.clone()))
    }));
    Some(Menu::new("prepdeck", at, rows))
}

fn named(deck: &StoredDeck, starred: bool) -> String {
    format!("{}{}", deck.entry.name, if starred { " \u{b7} yours" } else { "" })
}

/// The lists of the event's day asked for, while the deck is checked against them.
pub(super) fn ask(app: &mut App) {
    let day = app.held::<Kept>().and_then(|prep| prep.active()).map(|e| e.date.clone());
    if let Some(day) = day.filter(|day| prep_plan::epoch_day(Some(day)).is_some()) {
        rules::ask_day(app, &day);
    }
}

// ---- how it is drawn -------------------------------------------------------------------------------------------------

pub(super) fn tab(sheet: &Sheet<'_>, width: i32) -> Node {
    let odds = sheet.prep.odds(sheet.app, sheet.mine, sheet.web, sheet.event, ALL_VERSIONS);
    // Side by side the answers stand beside the questions. One over the other they would stand two screens under them, so the
    // rounds are said over the players there, and whole under the field with the odds.
    let beside = sheet.beside(width);
    let mut side: Vec<Node> = beside.then(|| odds_box(sheet, &odds)).into_iter().collect();
    side.extend(readings(sheet));
    side.extend([countdown(sheet), policy_box(sheet), ready(sheet)]);
    // A phone goes down to them by a press at the top, which says the odds; elsewhere they stand where they are asked about.
    let narrow = !beside && sheet.app.builder.form.phone();
    let side = if narrow {
        let mut all = vec![odds_box(sheet, &odds)];
        all.append(&mut side);
        sheet.column(20.0, all).named(ODDS)
    } else {
        sheet.column(20.0, side)
    };
    if !narrow {
        let between = (!beside).then(|| odds_box(sheet, &odds));
        return sheet.two(width, form(sheet, beside, between), side);
    }
    // They stood two screens under the form, and nothing at its top said so (B182).
    let words =
        odds.interval.map_or_else(|| "Odds and rounds".to_string(), |i| format!("Odds {} and rounds", pct(i.point)));
    let press = Press::new(DOWN).caption("Further down this page");
    let down = sheet.kit.action(&words, PLAIN).pressing(press).outside(vec![sheet.kit.flush_start()]);
    sheet.two(width, sheet.column(10.0, vec![down, form(sheet, false, None)]), side)
}

/// The field, a deck a line: its name, what is known of it, its share; and the next one to be named.
fn expected(sheet: &Sheet<'_>) -> Vec<Node> {
    let field = super::foes(sheet.webs, sheet.web, sheet.mine.map(|d| d.entry.id.as_str()));
    let said: i32 = field.iter().filter_map(|f| f.share).sum::<i32>() + sheet.event.other_share;
    let left = match 100 - said {
        _ if field.is_empty() => "each deck you expect, and its share of the room".to_string(),
        0 => "the whole room".to_string(),
        left if left < 0 => format!("{}% more than the room", -left),
        left => format!("{left}% of the room not said yet"),
    };
    let mut lines = vec![sheet.head("The field", Some(&left))];
    lines.extend(field.iter().map(|foe| {
        let cards = sheet.webs.deck(&foe.key).map_or(0, |d| d.entry.deck.total_cards());
        let name = sheet.kit.words_line(&foe.name, false, TextAlign::Left);
        let known = sheet.kit.label(if cards == 0 { "name only" } else { "with its list" }, true);
        let share = sheet.dense(&share_field(&foe.key), "Its share of the room, percent", "0");
        // On a phone what is known of it stands under its name, and three figures need no more than they take.
        let mut row = if sheet.phone {
            let named = Node::column(0, Bias::START, vec![name, known]);
            vec![named.weighted(1.0, true), share.outside(vec![Modifier::Width(sheet.px(48.0))])]
        } else {
            vec![name.weighted(1.0, true), known, share]
        };
        row.push(sheet.words("%"));
        if cards == 0 {
            let press = Press::labelled(format!("{OUT}{}", foe.key), "Take it out of the field");
            row.push(sheet.kit.glyph("\u{d7}", false, false).pressing(press));
        }
        Node::row(sheet.px(12.0), Bias::CENTER, row).with(Modifier::FillMaxWidth)
    }));
    let mut next = vec![sheet.field(FOE, "A deck you expect", "A deck you expect, by its name").weighted(1.0, true)];
    if !kotlin::is_blank(&sheet.page.expected) {
        next.push(sheet.act("Add", super::PRIMARY, ADD));
    }
    lines.push(Node::row(sheet.px(12.0), Bias::CENTER, next).with(Modifier::FillMaxWidth));
    lines
}

/// Whether `name` is the press that adds the deck being named.
pub(super) fn adds(name: &str) -> bool {
    name == ADD
}

/// The same in a few words, for the line over the players' box, which stands there from the start: what comes as a number is typed
/// pushes nothing from under a finger.
fn rounds_short(sheet: &Sheet<'_>) -> Option<String> {
    let e = sheet.event;
    let swiss = (e.attendance > 0).then(|| policy::swiss(e.tier, e.attendance))?;
    let cut = if swiss.top_cut > 0 { format!(", then Top {}", swiss.top_cut) } else { String::new() };
    Some(format!("{} rounds{cut}", swiss.rounds))
}

/// The rounds and the record the cut takes, once the players are said: "8 rounds of Swiss, then Top 8."
fn rounds(sheet: &Sheet<'_>) -> Option<[Node; 2]> {
    let e = sheet.event;
    let swiss = (e.attendance > 0).then(|| policy::swiss(e.tier, e.attendance))?;
    let days =
        if swiss.two_days() { format!(" ({} on Day 1, {} on Day 2)", swiss.day1, swiss.day2) } else { String::new() };
    let cut = if swiss.top_cut > 0 { format!(", then Top {}", swiss.top_cut) } else { String::new() };
    let rounds = sheet.kit.words(&format!("{} rounds of Swiss{days}{cut}.", swiss.rounds), true, false);
    Some([rounds, sheet.words(&format!("{}.", cut_record(&policy::cut_record(swiss, e.attendance))))])
}

/// The event's fields, with what they say of the rounds among them where nothing stands `beside` them, and `odds` where they are
/// given.
fn form(sheet: &Sheet<'_>, beside: bool, odds: Option<Node>) -> Node {
    let (kit, e) = (sheet.kit, sheet.event);
    let days = prep_plan::days_between(Some(&sheet.today), Some(&e.date)).map(prep_plan::days_words);
    // What follows a date is not read, and so was never said: "2027-01-062027-01-23" counted down to the sixth.
    let dated = kotlin::is_blank(&e.date) || (days.is_some() && kotlin::trim(&e.date).len() <= 10);
    let date = match written_day::written(&e.date) {
        _ if dated => days.as_deref().unwrap_or("the day it is on"),
        Written::Either => EITHER,
        _ => NO_DATE,
    };
    let menu = |value: &str, name: &str, what: &str| {
        let press = Press::new(name).caption(format!("Choose the {what}"));
        let says = Modifier::Describes(what.to_string());
        kit.choice_menu(value).outside(vec![Modifier::FillMaxWidth, says, Modifier::Press(press)])
    };
    let web = sheet.web.map_or("None", |w| w.name.as_str());
    let starred = |id: &str| sheet.web.is_some_and(|w| w.entry(id).is_some_and(|e| e.mine));
    let mine = sheet.mine.map_or_else(|| "None".to_string(), |d| named(d, starred(&d.entry.id)));
    let rest = vec![
        sheet.dense(REST, "The rest of the room, percent", "0"),
        sheet.words("% of the room, at"),
        sheet.dense(REST_WIN, "Match win against the rest, percent", "50"),
        sheet.words("% match win"),
    ];
    let method = METHODS.iter().position(|(method, _)| *method == e.decklist).unwrap_or(0);
    let required = if policy::decklist_required(e.tier) { "required" } else { "not required at Tier 1" };
    let notes = parts::written(sheet.page.writing.as_ref(), NOTES, &e.notes);
    let tier = usize::try_from(e.tier - 1).ok();
    let gap = sheet.px(8.0);
    let short = rounds_short(sheet).filter(|_| !beside);
    let mut lines = vec![
        sheet.head("Event", None),
        sheet.field(NAME, "Event", "Regional, YCS, locals\u{2026}"),
        sheet.head("Date", Some(date)),
        sheet.field(DATE, "Date", "Such as 23 January 2027"),
        sheet.head("Tier", Some("Konami's")),
        sheet.sideways("scroll:across:prep:tier", sheet.choice(tier, &TIERS, TIER)),
        sheet.head("Players", Some(short.as_deref().unwrap_or("expected"))),
        sheet.field(PLAYERS, "Players", "How many are expected"),
    ];
    lines.extend(expected(sheet));
    if !beside {
        lines.extend(rounds(sheet).into_iter().flatten());
    }
    lines.extend(odds);
    // Only someone who keeps fields on Format has one to choose.
    if !sheet.webs.library().webs.is_empty() {
        lines.extend([sheet.head("Kept on Format as", None), menu(web, WEB, "field")]);
    }
    lines.extend([
        sheet.head("Everyone else", Some("their share of the room, and your match win against them")),
        Node::flow(gap, neue_kit::layout::Along::Start, gap, rest),
        sheet.head("The clock", Some("\u{a7}V.B: an unfinished match is a loss for both")),
        // Both ways are read whole: on a narrow phone one stands under the other.
        Node::flow_across(
            0,
            Bias::CENTER,
            0,
            (0..)
                .zip(["Leave the clock out", "Count long matches as losses"])
                .map(|(i, words)| sheet.one_of(usize::from(e.count_time) == i, words, &format!("{CLOCK}{i}")))
                .collect(),
        ),
        sheet.head("Your deck", None),
        menu(&mine, DECK, "deck"),
        sheet.head("Decklist", Some(required)),
        sheet.choice(Some(method), &METHODS.map(|(_, words)| words), METHOD),
        sheet.head("Decklist due", Some("as the organiser wrote it")),
        sheet.field(DUE, "Decklist due", "Friday at midnight"),
        sheet.head("Check-in", None),
        sheet.field(CHECK_IN, "Check-in", "Saturday 9:00, closes 9:45"),
        sheet.head("Notes", None),
        parts::called(
            parts::notes(kit, sheet.app, NOTES, notes, "The venue, the prize support, who you are going with."),
            "Notes",
        ),
        Node::row(
            sheet.unit(3),
            Bias::CENTER,
            vec![sheet.act("Remove this event", PLAIN, REMOVE), sheet.quiet("Its games stay in the log.")],
        )
        .with(Modifier::Padding(0, sheet.unit(2), 0, 0)),
    ]);
    sheet.column(10.0, lines)
}

/// "Your odds at this event" (`OddsBox`): the match win, the cut, and the next games.
fn odds_box(sheet: &Sheet<'_>, r: &Reading) -> Node {
    let kit = sheet.kit;
    let mut lines = vec![kit.section("Your odds at this event")];
    let Some(i) = r.interval else {
        let words = "Give each deck of the field its share, and the match win to expect against it stands here \
                     with its range.";
        lines.push(sheet.quiet(words));
        return sheet.column(6.0, lines);
    };
    let range = sheet.words(&format!("to win a match \u{b7} {}", range_words(r))).with(Modifier::Padding(
        0,
        0,
        0,
        sheet.px(2.0),
    ));
    lines.push(Node::row(sheet.unit(3), Bias::END, vec![kit.title(&pct(i.point), false), range]));
    if let Some(cut) = cut_words(r) {
        lines.push(sheet.words(&cut));
    } else if sheet.event.attendance == 0 {
        lines.push(sheet.quiet("Give the expected players for the chance of making the cut."));
    }
    lines.extend(practise(r, sheet.webs).iter().map(|words| sheet.words(words)));
    if let Some(o) = &r.other {
        let words = format!("{}% of the room is decks you have not named, at {}.", o.share, pct(o.match_win));
        lines.push(sheet.quiet(&words));
    }
    if let Some(said) = accounted(sheet).filter(|said| *said < 100) {
        // With half the room named, these were read as the whole's.
        lines.push(sheet.quiet(&format!("{}% of the room is not said yet, and is not counted.", 100 - said)));
        let all = sheet.act("Count it as everyone else", PLAIN, EVERYONE);
        lines.push(all.outside(vec![kit.flush_start()]));
    }
    if sheet.event.count_time {
        lines.push(sheet.quiet("A match too long for the round counts as the loss it is."));
    }
    let words = "Rounds are read as independent at one rate, which pairing by record is not quite: a planning number.";
    lines.push(sheet.quiet(words));
    sheet.column(6.0, lines)
}

/// What is not said yet of the room put with everyone else's share.
fn everyone(app: &mut App) {
    let (Some(prep), Some(webs)) = (app.held::<Kept>(), app.held::<Webs>()) else { return };
    let Some((_, web, mine)) = super::stands(prep, webs) else { return };
    let named: i32 = super::foes(webs, web, mine.map(|d| d.entry.id.as_str())).iter().filter_map(|f| f.share).sum();
    choose(app, |e| PrepEvent { other_share: (100 - named).clamp(0, 100), ..e });
}

/// How much of the room is said to play something, in a hundred; none where nobody said any of it.
fn accounted(sheet: &Sheet<'_>) -> Option<i32> {
    let field = super::foes(sheet.webs, sheet.web, sheet.mine.map(|d| d.entry.id.as_str()));
    let said: i32 = field.iter().filter_map(|f| f.share).sum::<i32>() + sheet.event.other_share;
    (said > 0).then_some(said)
}

/// The games behind a reading: "1 game", "37 games".
pub(in crate::pages) fn games_words(r: &Reading) -> String {
    event_odds::games_words(i32::try_from(r.games).unwrap_or(i32::MAX))
}

/// "41%–58% · 37 practice games".
fn range_words(r: &Reading) -> String {
    let Some(i) = r.interval else { return String::new() };
    // The event's own rounds are not among them, and three just logged beside "0 games" read as lost.
    let games = if r.games == 1 { "practice game" } else { "practice games" };
    format!("{}\u{2013}{} \u{b7} {} {games}", pct(i.low), pct(i.high), r.games)
}

/// What the cut takes, in Kotlin's words but where it takes every round: nothing is better than that.
pub(super) fn cut_record(words: &str) -> String {
    words.replacen("-0 or better makes", "-0 makes", 1)
}

/// The chance of the cut and the record it takes, when the event has one.
pub(in crate::pages) fn cut_words(r: &Reading) -> Option<String> {
    let (cut, swiss, record) = (r.cut?, r.swiss?, r.cut_record.as_deref().map(cut_record)?);
    let top = swiss.top_cut;
    Some(if r.games == 0 {
        format!("Top {top}: too early to say, with no practice games logged. {record}.")
    } else if cut < 0.01 {
        // Never a flat nought: the chance is small, and the field is a guess.
        format!("Top {top}: under 1% at this rate. {record}.")
    } else {
        format!("Top {top}: {} at this rate. {record}.", pct(cut))
    })
}

/// What to practise, for the two reasons there are: the turn lost most, and the games that narrow the range most, while they
/// narrow it by anything. Said as one, the second was taken for the first, by a player who had lost twice on the other turn.
pub(in crate::pages) fn practise(r: &Reading, webs: &Webs) -> Vec<String> {
    // A deck no practice game has named is known to the games by its id alone.
    let name = |key: &str, kept: &str| {
        let deck = webs.deck(key).filter(|_| kept == key);
        deck.map_or_else(|| kept.to_string(), |d| d.entry.name.clone())
    };
    let weak = weak_spot::of(&r.rows, &r.shares)
        .map(|spot| format!("Practise to get better: {}.", spot.words(&name(&spot.opponent, &spot.name))));
    let step = r.next.as_ref().filter(|step| step.gain() >= WORTH).map(|step| {
        let kind = match step.kind {
            Kind::G1First => "Game 1s going first",
            Kind::G1Second => "Game 1s going second",
            Kind::SidedFirst => "games after siding, going first,",
            Kind::SidedSecond => "games after siding, going second,",
        };
        let against = name(&step.opponent, &step.name);
        format!("Practise to know your chances. These tell you the most: {} {kind} against {against}.", step.games)
    });
    weak.into_iter().chain(step).collect()
}

/// Readings of Ai's code for the event's deck (`CodeReadingsBox`), beside the odds and never part of them.
fn readings(sheet: &Sheet<'_>) -> Option<Node> {
    let deck = sheet.event.deck_id.as_ref().filter(|_| sheet.mine.is_some())?;
    let files = prep::files(sheet.app, &format!("ai/{}", code_reading::dir(deck)));
    let mut read: Vec<_> = files.iter().filter_map(|(_, text)| code_reading::read(Some(text))).collect();
    if read.is_empty() {
        return None;
    }
    read.sort_by(|a, b| kotlin::compare(&a.name, &b.name));
    let mut lines = vec![sheet.kit.section("Readings of Ai's code \u{b7} not part of your odds")];
    lines.extend(read.iter().map(|r| sheet.words(&r.words())));
    Some(sheet.column(4.0, lines))
}

fn countdown(sheet: &Sheet<'_>) -> Node {
    let kit = sheet.kit;
    let mut lines = vec![kit.section("Countdown")];
    let milestones = prep_plan::milestones(sheet.event, &sheet.today);
    if milestones.is_empty() {
        lines.push(sheet.quiet("Give the event a date to count down to."));
    }
    for m in milestones {
        let past = m.days.unwrap_or(0) < 0;
        let days = m.days.map(prep_plan::days_words).unwrap_or_default();
        let ink = if past { kit.colors.quiet } else { kit.colors.ink };
        if sheet.phone {
            // On a phone what is to be done was cut, and with large letters its day stood against the days left: said whole, over them.
            let when = Node::flow_plain(
                sheet.px(12.0),
                0,
                vec![kit.label(&m.date, true), kit.nu_text(&days, Role::Label, ink, Some(1), TextAlign::Left)],
            );
            lines.push(Node::column(0, Bias::START, vec![kit.words(&m.label, false, past), when]));
            continue;
        }
        let row = vec![
            kit.words_line(&m.label, past, TextAlign::Left).weighted(1.0, true),
            kit.label(&m.date, true),
            kit.nu_text(&days, Role::Label, ink, Some(1), TextAlign::Right)
                .with(Modifier::Width(sheet.px(tokens().grid.module as f32))),
        ];
        lines.push(Node::row(0, Bias::CENTER, row).with(Modifier::FillMaxWidth));
    }
    sheet.column(6.0, lines)
}

fn policy_box(sheet: &Sheet<'_>) -> Node {
    let kit = sheet.kit;
    let mut lines = vec![kit.section("What the policy means for it")];
    if let Some(rounds) = rounds(sheet) {
        lines.extend(rounds);
    } else {
        let words = "Say how many players to expect, and the rounds and the record the cut needs follow.";
        lines.push(sheet.quiet(words));
    }
    lines.extend(policy::RULES.iter().map(|rule| sheet.words(rule)));
    lines.push(sheet.quiet("KDE-US Tournament Policy v2.5. The event's own documents outrank it."));
    sheet.column(6.0, lines)
}

/// The deck checked by the rules of the event's own day (`checkedOn`), and those rules once they are known.
fn checked(app: &App, e: &PrepEvent, deck: &Deck) -> (DeckValidation, Option<DeckRules>) {
    let state = &app.builder;
    let find = |id| state.cards.by_id(id);
    let day = Some(e.date.as_str()).filter(|day| prep_plan::epoch_day(Some(day)).is_some());
    let rules = day.and_then(|day| rules::on_day(app, day));
    let validation = match &rules {
        Some(rules) => rules.validate(deck, find, day.unwrap_or(&state.today)),
        None => deck_validator::validate(deck, find, state.format, day, None),
    };
    (validation, rules)
}

/// What stops the event's deck from being legal on its day (`NotLegal`), for the page its list is handed in from.
pub(super) fn not_legal(app: &App, e: &PrepEvent, mine: &StoredDeck) -> Option<Item> {
    let deck = webs::deck_of(app, mine);
    if app.builder.unjudged_of(deck).is_some() {
        return None;
    }
    let (validation, _) = checked(app, e, deck);
    let items = prep_plan::check(deck, &validation, &webs::in_use(app, mine), e.tier, None);
    items.into_iter().next().filter(|legal| !legal.ok)
}

/// What the page a list is handed in from says of a deck nothing stops: legal on the day only where that day's list was read, and
/// every card of the deck is known.
pub(super) fn legal_words(app: &App, e: &PrepEvent, mine: &StoredDeck) -> String {
    let deck = webs::deck_of(app, mine);
    if app.builder.unjudged_of(deck).is_some() {
        return "Whether the deck is legal cannot be said: the app does not know all of its cards.".into();
    }
    if prep_plan::epoch_day(Some(&e.date)).is_none() {
        return "The deck is legal today. Give the event its date, and it is checked for that day.".into();
    }
    match checked(app, e, deck).1 {
        Some(rules) if rules.note.is_none() => "The deck is legal on the day.".into(),
        _ => "The deck is legal by the list this app has. The list for the day of the event could not be read: look again \
              before you hand this in."
            .into(),
    }
}

/// Whether the deck is ready to register (`ReadyBox`), by the rules of the event's own day.
fn ready(sheet: &Sheet<'_>) -> Node {
    let (kit, app, e) = (sheet.kit, sheet.app, sheet.event);
    let mut lines = vec![kit.section("Ready to register")];
    let Some(mine) = sheet.mine else {
        let words = "Choose your deck, and it is checked here: its legality on the day and every siding plan.";
        lines.push(sheet.quiet(words));
        return sheet.column(8.0, lines);
    };
    let find = |id| app.builder.cards.by_id(id);
    let deck = webs::deck_of(app, mine);
    let (validation, rules) = checked(app, e, deck);
    let extra = |id| find(id).map(Card::is_extra_deck);
    let items = prep_plan::check(deck, &validation, &webs::in_use(app, mine), e.tier, Some(&extra));
    let mut items = prep::waiting(items, app.builder.unjudged_of(deck));
    let name = |id: neue_core::model::card::CardId| find(id).map_or_else(|| format!("#{}", id.0), |c| c.name.clone());
    // Its shares are of the decks named, which here may be less than the room.
    items.extend(
        prep_plan::coverage(&sheet.webs.coverage(app, mine), name)
            .map(|item| Item { detail: item.detail.replace("of the field", "of the decks you expect"), ..item }),
    );
    for item in items {
        let word = match (item.ok, item.warning) {
            (false, _) => "Not yet",
            (true, true) => "To do",
            (true, false) => "Done",
        };
        let word = kit.label(word, false).with(Modifier::Width(sheet.unit(16))).with(Modifier::Padding(
            0,
            sheet.px(2.0),
            0,
            0,
        ));
        let mut said = vec![kit.words(&item.title, !item.ok, false)];
        if !kotlin::is_blank(&item.detail) {
            said.push(sheet.quiet(&item.detail));
        }
        let row = vec![word, Node::column(0, Bias::START, said).weighted(1.0, true)];
        lines.push(Node::row(sheet.unit(3), Bias::START, row).with(Modifier::FillMaxWidth));
    }
    lines.push(sheet.quiet(&rules.map_or_else(
        || {
            "Checked against the Forbidden & Limited List the card pool knows today; the list in force on the event's \
             date may differ."
                .to_string()
        },
        |rules| format!("Checked in {}.", rules.words()),
    )));
    sheet.column(8.0, lines)
}

/// What the roll is worth: "go second (83% sure, 14 games)".
pub(in crate::pages) fn call_words(r: &Reading, opponent: &str) -> Option<String> {
    r.calls.iter().rev().find(|(id, _)| id == opponent).map(|(_, call)| event_odds::call_words(*call))
}
