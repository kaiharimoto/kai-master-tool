//! The day (`DayTab`): what to bring and do, each ticked as it is done; the rounds as they are played, with what the odds
//! said before each; and how those calls have done (`PredictionsScored`).

use neue_core::kotlin;
use neue_core::prep::backtest::{self, Score};
use neue_core::prep::prep_model::{DRAW, LOSS, REASON_TIME, SOURCE_PERSON, WIN};
use neue_core::prep::{pct, policy, prep_plan};
use neue_core::stored::generated::TestGame;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::{PLAIN, Sheet, foes, game, played, practice, stands};
use crate::prep::Prep as Kept;
use crate::shell::App;
use crate::webs::Webs;

pub(super) const AGAINST: &str = "prep:in:round";
/// A deck of the field the round is against, and how it ended, by their places.
const FOE: &str = "prep:round-foe:";
const ENDED: &str = "prep:round:";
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
/// How many matchups' calls are listed.
const MATCHUPS: usize = 8;

/// The event's rounds, in order.
fn rounds<'g>(games: &'g [TestGame], event: &str) -> Vec<&'g TestGame> {
    let mut rounds: Vec<&TestGame> =
        games.iter().filter(|g| g.event_id.as_deref() == Some(event) && g.round.is_some()).collect();
    rounds.sort_by_key(|g| g.round);
    rounds
}

fn next(rounds: &[&TestGame]) -> i32 {
    rounds.iter().filter_map(|g| g.round).max().unwrap_or(0) + 1
}

pub(super) fn chose(against: &mut String, app: &mut App, name: &str) -> bool {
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
        *against = if *against == foe.name { String::new() } else { foe.name };
    } else if let Some((label, result)) =
        name.strip_prefix(ENDED).and_then(|at| at.parse::<usize>().ok()).and_then(|at| RESULTS.get(at))
    {
        record(against, app, label, result);
    } else {
        return false;
    }
    true
}

/// The round kept as it ended, and what is to be done before the next.
fn record(against: &mut String, app: &mut App, label: &str, result: &str) {
    let round = app.with(|prep: &mut Kept, app| {
        let webs = app.held::<Webs>()?;
        let (event, web, mine) = stands(prep, webs)?;
        let round = next(&rounds(&prep.doc().games, &event.id));
        let who = kotlin::trim(against);
        let field = foes(webs, web, mine.map(|d| d.entry.id.as_str()));
        let game = TestGame {
            id: prep.new_id("r"),
            at: (prep.clock)(),
            deck_id: event.deck_id.clone(),
            opponent: field.into_iter().find(|f| f.name == *against).map_or_else(|| who.to_string(), |f| f.key),
            opponent_name: if who.is_empty() { "Unknown" } else { who }.to_string(),
            result: result.to_string(),
            reason: (label == "Time").then(|| REASON_TIME.to_string()),
            note: label.to_string(),
            event_id: Some(event.id.clone()),
            round: Some(round),
            deck_print: played(app, mine),
            source: Some(SOURCE_PERSON.to_string()),
            ..game()
        };
        prep.log(app, game);
        Some(round)
    });
    let Some(round) = round else { return };
    *against = String::new();
    app.note(format!("Round {round}: {label}. Restore the deck to its registered list before the next."));
}

// ---- how it is drawn -------------------------------------------------------------------------------------------------

pub(super) fn tab(sheet: &Sheet<'_>, width: i32) -> Node {
    sheet.two(width, list(sheet), log(sheet))
}

fn list(sheet: &Sheet<'_>) -> Node {
    let kit = sheet.kit;
    let mut lines = vec![kit.label("Bring and do", false)];
    for (id, words) in prep_plan::checklist(sheet.event) {
        let done = sheet.event.checked.iter().any(|c| c == id);
        let ways =
            [(true, "On", "on", "Turn on"), (false, "Off", "off", "Turn off")].map(|(state, word, way, does)| {
                let chosen = state == done;
                let press = Press::new(format!("{DONE}{way}:{id}"));
                kit.chosen_word(word, chosen, chosen).pressing(if chosen { press } else { press.caption(does) })
            });
        let switch = Node::row(0, Bias::CENTER, ways.into()).outside(vec![
            Modifier::HeightIn(kit.line(), neue_kit::layout::INFINITY),
            Modifier::Describes(words.into()),
        ]);
        let row = vec![kit.words(words, false, done).weighted(1.0, true), switch];
        lines.push(Node::row(sheet.px(10.0), Bias::CENTER, row).with(Modifier::FillMaxWidth));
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
    let mut lines = vec![kit.label("Rounds", false), Node::row(sheet.px(32.0), Bias::START, figures)];
    lines.extend(swiss.map(|s| sheet.words(&format!("{}.", policy::cut_record(s, e.attendance)))));
    for r in &rounds {
        let round = r.round.unwrap_or(0);
        let who: Vec<&str> =
            [r.opponent_name.as_str(), r.note.as_str()].into_iter().filter(|w| !kotlin::is_blank(w)).collect();
        let mut cells = vec![
            kit.label(&format!("R{round}"), true).with(Modifier::Width(sheet.px(36.0))),
            practice::result(sheet, &r.result),
            sheet.words(&who.join(" \u{b7} ")).weighted(1.0, true),
        ];
        let call = scored.calls.iter().rev().find(|c| c.event == e.id && c.round == round);
        cells.extend(call.map(|call| {
            let games = if call.before == 1 { "game" } else { "games" };
            let tip = format!(
                "What the odds said before this round: the match win from the {} {games} logged against them by then",
                call.before
            );
            kit.label(&format!("said {}", pct(call.said)), true).pressing(Press::hold().tip(&tip, None))
        }));
        lines.push(practice::row(sheet, cells, &r.id));
    }
    let hint = format!("report it within {} minutes", policy::REPORT_MINUTES);
    lines.push(sheet.head(&format!("Round {}", next(&rounds)), Some(&hint)));
    let field = foes(sheet.webs, sheet.web, sheet.mine.map(|d| d.entry.id.as_str()));
    let against = &sheet.page.against;
    let picks = field.iter().enumerate().map(|(i, f)| {
        sheet.pick((&f.name, None), *against == f.name, Press::new(format!("{FOE}{i}")).caption("Against"))
    });
    lines.push(sheet.flow((0.0, 0.0), picks.collect()));
    lines.push(sheet.named_deck(AGAINST, "Their deck"));
    let results = RESULTS.iter().enumerate().map(|(i, (words, _))| sheet.act(words, PLAIN, &format!("{ENDED}{i}")));
    lines.push(sheet.flow((0.0, 0.0), results.collect()));
    let words = "After each round, take the side cards back out: the deck must match its registered list at the start of \
                 every match.";
    lines.push(sheet.quiet(words));
    lines.push(scores(sheet, &scored));
    sheet.column(10.0, lines)
}

/// `"%.3f".format(x)` of a score from 0 to 1: the number as it is written, cut after three places, a half and more up.
fn three(x: f64) -> String {
    let written = x.to_string();
    let (whole, places) = written.split_once('.').unwrap_or((&written, ""));
    let digits: Vec<i64> = places.bytes().map(|b| i64::from(b - b'0')).chain([0; 4]).collect();
    let thousandths = whole.parse::<i64>().unwrap_or(0) * 1_000 + digits[0] * 100 + digits[1] * 10 + digits[2];
    let thousandths = thousandths + i64::from(digits[3] >= 5);
    format!("{}.{:03}", thousandths / 1_000, thousandths % 1_000)
}

fn scores(sheet: &Sheet<'_>, s: &Score) -> Node {
    let kit = sheet.kit;
    let label = kit.label("What the odds said, scored", false);
    let n = s.calls.len();
    let said = if n == 0 {
        let words = "Once a round is logged, the match win the games before it said is scored against how it went.";
        vec![label, sheet.quiet(words)]
    } else {
        let figures = vec![
            kit.figure("Brier", &three(s.brier)),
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
                "{} {} \u{b7} said {} \u{b7} won {} \u{b7} Brier {}",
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
            rows.push(sheet.quiet(&format!("Calibration \u{2014} {}", filled.join(" \u{b7} "))));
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
