//! The day (`DayTab`): what to bring and do, each ticked as it is done; the rounds as they are played, with what the odds
//! said before each; and how those calls have done (`PredictionsScored`).

use neue_core::companion::session::round_time;
use neue_core::kotlin;
use neue_core::prep::backtest::{self, Score};
use neue_core::prep::prep_model::{DRAW, LOSS, REASON_TIME, SOURCE_PERSON, WIN};
use neue_core::prep::{pct, policy, prep_plan, still_asks};
use neue_core::stored::generated::TestGame;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;

use super::{Foe, GOES, OPENS, PLAIN, Prep, Sheet, foes, game, played, practice, side, stands, typed_as};
use crate::library::fixed;
use crate::menus::Ask;
use crate::prep::{Prep as Kept, called};
use crate::shell::{App, Note};
use crate::webs::{Webs, Whom};

pub(super) const AGAINST: &str = "prep:in:round";
/// A deck of the field the round is against, and how it ended, by their places.
const FOE: &str = "prep:round-foe:";
const ENDED: &str = "prep:round:";
/// On a phone: the plan against that deck, and the round's clock, which the Duel Companion keeps.
const SIDING: &str = "prep:round-siding";
const CLOCK: &str = "prep:round-clock";
/// A round logged, by its game's id: pressed, it is mended below, and pressed again it is left as it was.
const ROUND: &str = "prep:mend:";
/// A thing to bring done (`on:`) or not (`off:`), by its id.
const DONE: &str = "prep:tick:";

const RESULTS: [(&str, &str); 6] = [
    ("2\u{2013}0", WIN),
    ("2\u{2013}1", WIN),
    ("1\u{2013}2", LOSS),
    ("0\u{2013}2", LOSS),
    ("Draw", DRAW),
    ("Time", LOSS),
];
/// What a round's opponent is called when nobody was named.
const UNKNOWN: &str = "Unknown";
/// Keeps the round being mended with who is written, ended as it was.
const KEEP: &str = "prep:mended";
/// How many matchups' calls are listed.
const MATCHUPS: usize = 8;

/// The event's rounds, in order.
fn rounds<'g>(games: &'g [TestGame], event: &str) -> Vec<&'g TestGame> {
    let mut rounds: Vec<&TestGame> =
        games.iter().filter(|g| g.event_id.as_deref() == Some(event) && g.round.is_some()).collect();
    rounds.sort_by_key(|g| g.round);
    rounds
}

/// The next round to write down: the first there is none of, so one taken out is written again in its place.
fn next(rounds: &[&TestGame]) -> i32 {
    let last = rounds.iter().filter_map(|g| g.round).max().unwrap_or(0).saturating_add(1);
    (1..last).find(|n| rounds.iter().all(|g| g.round != Some(*n))).unwrap_or(last)
}

/// The deck of the field the next round is against, where it is one.
fn foe(app: &App) -> Option<Foe> {
    let (prep, webs) = (app.held::<Kept>()?, app.held::<Webs>()?);
    let (_, web, mine) = stands(prep, webs)?;
    typed_as(foes(webs, web, mine.map(|d| d.entry.id.as_str())), prep.against())
}

pub(super) fn chose(page: &mut Prep, app: &mut App, name: &str) -> bool {
    if let Some(item) = name.strip_prefix(DONE) {
        let (on, item) = match item.split_once(':') {
            Some(("on", item)) => (true, item),
            Some((_, item)) => (false, item),
            None => return false,
        };
        app.with(|prep: &mut Kept, app| {
            let Some(event) = prep.active().map(|e| e.id.clone()) else { return };
            prep.check(app, &event, item, on);
        });
    } else if let Some(at) = name.strip_prefix(FOE).and_then(|at| at.parse::<usize>().ok()) {
        let (Some(prep), Some(webs)) = (app.held::<Kept>(), app.held::<Webs>()) else { return true };
        let Some((_, web, mine)) = stands(prep, webs) else { return true };
        let Some(foe) = foes(webs, web, mine.map(|d| d.entry.id.as_str())).into_iter().nth(at) else { return true };
        app.with(|prep: &mut Kept, _| {
            let who = if called(&foe.name, prep.against()) { "" } else { &foe.name };
            prep.set_against(who);
        });
    } else if let Some(id) = name.strip_prefix(ROUND) {
        let again = page.mending.as_deref() == Some(id);
        page.mended(app);
        let game = app.held::<Kept>().and_then(|prep| prep.doc().games.iter().find(|g| g.id == id));
        let who = game.filter(|_| !again).map(|g| g.opponent_name.clone());
        if let Some(who) = who {
            page.mending = Some(id.to_string());
            app.with(|prep: &mut Kept, _| prep.mends(if who == UNKNOWN { "" } else { &who }));
        }
    } else if name == KEEP {
        mend(page, app, None);
    } else if let Some((label, result)) =
        name.strip_prefix(ENDED).and_then(|at| at.parse::<usize>().ok()).and_then(|at| RESULTS.get(at))
    {
        if page.mending.is_some() {
            mend(page, app, Some((label, result)));
        } else {
            record(app, label, result);
        }
    } else if name == SIDING {
        let typed = app.held::<Kept>().map(|prep| kotlin::trim(prep.against()).to_string()).unwrap_or_default();
        let (foe, named) = (foe(app), Some(typed.as_str()).filter(|name| !name.is_empty()));
        side(app, foe.as_ref().map(|foe| Whom::Deck(&foe.key)).or(named.map(Whom::Called)));
        app.with(|webs: &mut Webs, _| webs.asked.glance = true);
    } else if name == CLOCK {
        app.asked.push(Ask::Companion);
    } else {
        return false;
    }
    true
}

/// Who a round is against: a deck of the field by its id, or the name written; and what it is called.
fn opponent(against: &str, prep: &Kept, webs: &Webs) -> (String, String) {
    let who = kotlin::trim(against);
    let field = stands(prep, webs).map(|(_, web, mine)| foes(webs, web, mine.map(|d| d.entry.id.as_str())));
    let deck = field.and_then(|field| typed_as(field, who));
    let (key, name) = deck.map_or_else(|| (who.to_string(), who.to_string()), |deck| (deck.key, deck.name));
    (key, if kotlin::is_blank(&name) { UNKNOWN.to_string() } else { name })
}

/// The round being mended kept with who is written below, and ended as pressed, or as it was: every other thing said of it
/// stays, when it was played among them.
fn mend(page: &mut Prep, app: &mut App, ended: Option<(&str, &str)>) {
    let Some(id) = page.mending.clone() else { return };
    let was = app.with(|prep: &mut Kept, app| {
        let was = prep.doc().games.iter().find(|g| g.id == id)?.clone();
        let (key, name) = opponent(prep.against(), prep, app.held::<Webs>()?);
        let mut game = was.clone();
        let another = name != was.opponent_name;
        if another {
            (game.opponent, game.opponent_name, game.opponent_cards) = (key, name, None);
        }
        if let Some((label, result)) = ended {
            (game.result, game.note) = (result.to_string(), label.to_string());
            game.reason = (label == "Time").then(|| REASON_TIME.to_string());
        }
        if another {
            // Its list is taken as it is now, as a round's is when it is logged.
            prep.log(app, game);
        } else if game != was {
            prep.put_back(app, game);
        }
        Some(was)
    });
    page.mended(app);
    let Some(was) = was else { return };
    let words = format!("Round {} mended", was.round.unwrap_or(0));
    app.notes.say(Note::new(words).with("Undo", move |app| {
        app.with(|prep: &mut Kept, app| prep.put_back(app, was.clone()));
    }));
}

/// The round kept as it ended, and what is to be done before the next.
fn record(app: &mut App, label: &str, result: &str) {
    let kept = app.with(|prep: &mut Kept, app| {
        let webs = app.held::<Webs>()?;
        let (event, _, mine) = stands(prep, webs)?;
        let round = next(&rounds(&prep.doc().games, &event.id));
        let against = prep.against().to_string();
        let (opponent, opponent_name) = opponent(&against, prep, webs);
        let game = TestGame {
            id: prep.new_id("r"),
            at: (prep.clock)(),
            deck_id: event.deck_id.clone(),
            opponent,
            opponent_name,
            result: result.to_string(),
            reason: (label == "Time").then(|| REASON_TIME.to_string()),
            note: label.to_string(),
            event_id: Some(event.id.clone()),
            round: Some(round),
            deck_print: played(app, mine),
            source: Some(SOURCE_PERSON.to_string()),
            ..game()
        };
        let id = game.id.clone();
        prep.log(app, game);
        prep.set_against("");
        Some((round, id, against))
    });
    let Some((round, id, against)) = kept else { return };
    let note = Note::new(format!("Round {round}: {label}. Restore the deck to its registered list before the next."));
    app.notes.say(note.with("Undo", move |app| {
        app.with(|prep: &mut Kept, app| {
            prep.remove_game(app, &id);
            prep.next_against(&against);
        });
    }));
}

// ---- how it is drawn -------------------------------------------------------------------------------------------------

pub(super) fn tab(sheet: &Sheet<'_>, width: i32) -> Node {
    // Once the day has come a phone has the rounds first: they stood two screens under what to bring.
    let begun = sheet.today >= sheet.event.date && !sheet.event.date.is_empty();
    if sheet.phone && (begun || !rounds(&sheet.prep.doc().games, &sheet.event.id).is_empty()) {
        return sheet.two(width, log(sheet), list(sheet));
    }
    sheet.two(width, list(sheet), log(sheet))
}

fn list(sheet: &Sheet<'_>) -> Node {
    let kit = sheet.kit;
    let mut lines = vec![kit.section("Bring and do")];
    for (id, words) in prep_plan::checklist(sheet.event) {
        let done = sheet.event.checked.iter().any(|c| c == id);
        let ways = [(true, "Done", "on", "It is done"), (false, "To do", "off", "It is still to do")].map(
            |(state, word, way, does)| {
                let chosen = state == done;
                let press = Press::new(format!("{DONE}{way}:{id}"));
                kit.chosen_word(word, chosen, chosen).pressing(if chosen { press } else { press.caption(does) })
            },
        );
        let switch = kit.across(0, ways.into()).outside(vec![
            Modifier::HeightIn(kit.line(), neue_kit::layout::INFINITY),
            Modifier::Describes(words.into()),
        ]);
        // To a reader the line is one list, called by its words, with the two ways in it.
        let said = kit.words(words, false, done).is(Is::a(What::Words).called(""));
        let row = Node::row(sheet.px(10.0), Bias::CENTER, vec![said.weighted(1.0, true), switch]);
        lines.push(row.with(Modifier::FillMaxWidth).is(Is::a(What::List).called(words)));
    }
    sheet.column(6.0, lines)
}

fn log(sheet: &Sheet<'_>) -> Node {
    let (kit, e) = (sheet.kit, sheet.event);
    let rounds = rounds(&sheet.prep.doc().games, &e.id);
    let scored = sheet.prep.scored();
    let ended = |how: &str| rounds.iter().filter(|g| g.result == how).count();
    let draws = Some(ended(DRAW)).filter(|n| *n > 0).map(|n| format!("-{n}")).unwrap_or_default();
    let mut figures = vec![kit.figure("Record", &format!("{}-{}{draws}", ended(WIN), ended(LOSS)))];
    let swiss = (e.attendance > 0).then(|| policy::swiss(e.tier, e.attendance));
    figures.extend(swiss.map(|s| kit.figure("Rounds", &format!("{} of {}", rounds.len(), s.rounds))));
    let apart = sheet.px(32.0);
    let figures =
        if kit.large() { Node::flow_plain(apart, 0, figures) } else { Node::row(apart, Bias::START, figures) };
    let mut lines = vec![kit.section("Rounds"), figures];
    let asks = swiss.and_then(|s| {
        let won = i32::try_from(ended(WIN)).ok()?;
        still_asks::of(s, e.attendance, won, i32::try_from(rounds.len()).ok()? - won)
    });
    // One answer: what the cut takes before the first round, and after it what this record still asks for it.
    let cut = asks.map_or_else(
        || swiss.map(|s| super::plan::cut_record(&policy::cut_record(s, e.attendance))),
        |asks| Some(format!("{asks}{}", if ended(DRAW) > 0 { ", a draw counted as a loss" } else { "" })),
    );
    let mut written: Vec<Node> = cut.map(|cut| sheet.words(&format!("{cut}."))).into_iter().collect();
    let mending = sheet.page.mending.as_deref();
    for r in &rounds {
        let round = r.round.unwrap_or(0);
        let who: Vec<&str> =
            [r.opponent_name.as_str(), r.note.as_str()].into_iter().filter(|w| !kotlin::is_blank(w)).collect();
        let who = kit.words(&who.join(" \u{b7} "), mending == Some(&*r.id), false).weighted(1.0, true);
        let named = vec![
            kit.label(&format!("R{round}"), mending != Some(&*r.id)).with(Modifier::Width(sheet.px(36.0))),
            practice::result(sheet, &r.result),
            who,
        ];
        let press =
            Press::labelled(format!("{ROUND}{}", r.id), format!("Mend round {round}")).caption("Mend this round");
        let tall =
            if kit.touch { vec![Modifier::HeightIn(kit.line(), neue_kit::layout::INFINITY)] } else { Vec::new() };
        let named = Node::row(0, Bias::CENTER, named).pressing(press).outside(tall);
        let call = scored.calls.iter().rev().find(|c| c.event == e.id && c.round == round);
        let said = call.map(|call| {
            let games = if call.before == 1 { "game" } else { "games" };
            let tip = format!(
                "What the odds said before this round: the match win from the {} {games} logged against them by then",
                call.before
            );
            kit.label(&format!("odds said {}", pct(call.said)), true).pressing(Press::hold().tip(&tip, None))
        });
        // What the odds said is under the name where large letters left the name a word's half.
        let cells = if kit.large() {
            let named = named.with(Modifier::FillMaxWidth);
            vec![Node::column(0, Bias::START, std::iter::once(named).chain(said).collect()).weighted(1.0, true)]
        } else {
            std::iter::once(named.weighted(1.0, true)).chain(said).collect()
        };
        written.push(practice::row(sheet, cells, &r.id, &format!("round {round}")));
    }
    // On a phone the next round stands where it did an hour ago, however many are written.
    if !sheet.phone {
        lines.append(&mut written);
    }
    let mended = rounds.iter().find(|r| Some(&*r.id) == mending);
    // Nothing of a row says it can be pressed but the words under a pointer, and a finger has none.
    if mended.is_none() && !rounds.is_empty() {
        lines.push(sheet.quiet("Press a round to mend it."));
    }
    let hint = format!("report it within {} minutes", policy::REPORT_MINUTES);
    lines.push(match mended {
        Some(r) => sheet.head(&format!("Round {}", r.round.unwrap_or(0)), Some("mend who it was, or how it ended")),
        None => sheet.head(&format!("Round {}{}", next(&rounds), left(sheet.app)), Some(&hint)),
    });
    let field = foes(sheet.webs, sheet.web, sheet.mine.map(|d| d.entry.id.as_str()));
    let against = sheet.prep.against();
    let picks = field.iter().enumerate().map(|(i, f)| {
        sheet.pick((&f.name, None), called(&f.name, against), Press::new(format!("{FOE}{i}")).caption("Against"))
    });
    lines.push(sheet.flow((0.0, 0.0), picks.collect()));
    lines.push(sheet.named_deck(AGAINST, "Their deck"));
    let results = RESULTS.iter().enumerate().map(|(i, (words, _))| sheet.act(words, PLAIN, &format!("{ENDED}{i}")));
    lines.push(sheet.flow((0.0, 0.0), results.collect()));
    if let Some(r) = mended {
        let keep = format!("Keep it at {}", if kotlin::is_blank(&r.note) { &r.result } else { &r.note });
        lines.push(sheet.act(&keep, super::PRIMARY, KEEP));
    }
    if sheet.phone {
        let mut ways = Vec::new();
        ways.extend(sheet.mine.map(|_| sheet.act("Siding plan", GOES, SIDING)));
        ways.push(sheet.act("Round clock", OPENS, CLOCK));
        lines.push(sheet.flow((0.0, 0.0), ways));
        lines.append(&mut written);
    }
    let words = "After each round, take the side cards back out: the deck must match its registered list at the start of \
                 every match.";
    lines.push(sheet.quiet(words));
    lines.push(scores(sheet, &scored));
    sheet.column(10.0, lines)
}

/// What the Duel Companion's clock shows of the round, after its number; nothing before it is begun.
fn left(app: &App) -> String {
    let Some(round) = app.round else { return String::new() };
    let paused = if round.running { "" } else { " paused" };
    format!(" \u{b7} {}{paused}", round_time(round.seconds))
}

/// `"%.3f".format(x)`.
fn three(x: f64) -> String {
    fixed(x, 3)
}

fn scores(sheet: &Sheet<'_>, s: &Score) -> Node {
    let kit = sheet.kit;
    let label = kit.section("What the odds said, scored");
    let n = s.calls.len();
    let said = if n == 0 {
        let words = "Once a round is logged, the match win the games before it said is scored against how it went.";
        vec![label, sheet.quiet(words)]
    } else {
        let figures = vec![
            kit.figure("Score", &three(s.brier)),
            kit.figure("A coin's", "0.25"),
            kit.figure("Rounds", &n.to_string()),
        ];
        let better = if n < backtest::ENOUGH {
            "Too few rounds yet to say whether the odds beat a coin.".to_string()
        } else if s.skill > 0.0 {
            format!("Better than a coin by {}: lower is better, 0 is never wrong.", pct(s.skill))
        } else {
            "No better than a coin yet: more games against the field sharpen it.".to_string()
        };
        let rounds = |n: usize| if n == 1 { "round" } else { "rounds" };
        let mut rows = vec![Node::row(sheet.px(32.0), Bias::START, figures), sheet.words(&better)];
        rows.extend(s.matchups.iter().take(MATCHUPS).map(|m| {
            let words = format!(
                "{} {} \u{b7} said {} \u{b7} won {} \u{b7} score {}",
                m.calls,
                rounds(m.calls),
                pct(m.said),
                pct(m.won),
                three(m.brier)
            );
            let row =
                vec![kit.words_line(&m.name, false, TextAlign::Left).weighted(1.0, true), kit.label(&words, true)];
            Node::row(0, Bias::CENTER, row).with(Modifier::FillMaxWidth)
        }));
        let filled: Vec<String> = s
            .bins
            .iter()
            .filter(|b| b.n > 0)
            .map(|b| format!("said {}\u{2013}{}: won {} of {}", pct(b.from), pct(b.to), pct(b.won), b.n))
            .collect();
        if filled.len() > 1 {
            rows.push(sheet.quiet(&format!("When it said so, how often it was so: {}", filled.join(" \u{b7} "))));
        }
        if s.undecided > 0 {
            rows.push(sheet.quiet(&format!("{} {} drawn and not counted.", s.undecided, rounds(s.undecided))));
        }
        vec![label, sheet.column(6.0, rows)]
    };
    sheet.column(6.0, said).with(Modifier::Padding(0, sheet.px(8.0), 0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_score_is_said_to_three_places_a_half_going_up() {
        for (x, said) in [
            (0.0, "0.000"),
            (0.25, "0.250"),
            (0.1005, "0.101"),
            (0.100_499_9, "0.100"),
            (0.9995, "1.000"),
            (1.0, "1.000"),
            (1.0 / 3.0, "0.333"),
            (0.000_04, "0.000"),
        ] {
            assert_eq!(three(x), said);
        }
    }
}
