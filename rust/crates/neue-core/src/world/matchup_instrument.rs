//! `core/world/MatchupInstrument.kt`: logged games as matchups: how often each opponent was beaten, how sure that is,
//! what is clear and what is noise, why games were lost, and the match win to expect against a field. One deck's games
//! unless asked for all.
//!
//! Parity lane: `world-games`.

use crate::json::{Element, Object};
use crate::kotlin;
use crate::model::deck::DeckEntry;
use crate::prep::event_odds::Room;
use crate::prep::prep_model::{DRAW, LOSS};
use crate::prep::test_stats::{Rate, Row, matrix};
use crate::stored::generated::TestGame;

use super::instruments::{Answer, counted, pct};
use super::match_math::{FieldDraws, Interval, best_of_three, field, shrunk};
use super::study::{Study, Tabled, obj, owned, real, said, whole};
use super::world::BoardKind;
use super::world_api::{WorldHost, str_of};
use super::world_show::{Heatmap, WorldChart, content};

/// `MatchupInstrument.FEW`: games that say too little.
pub const FEW: i32 = 10;

struct Line<'r> {
    row: &'r Row,
    shrunk: f64,
    bo3: Option<Interval>,
}

fn raw(r: Rate) -> f64 {
    if r.games == 0 { f64::NAN } else { f64::from(r.wins) / f64::from(r.games) }
}

fn verdict(bo3: Option<&Interval>, games: i32) -> String {
    let few = if games < FEW { " (few games)" } else { "" };
    match bo3 {
        None => "no games going first or second".to_string(),
        Some(b) if b.low > 0.5 => format!("favoured{few}"),
        Some(b) if b.high < 0.5 => format!("unfavoured{few}"),
        Some(_) if games < FEW => "too few games to say".to_string(),
        Some(_) => "close: the games cannot tell".to_string(),
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn spread(b: &Interval) -> String {
    format!("{} ({}\u{2013}{})", pct(b.point), pct(b.low), pct(b.high))
}

/// The field: given, each deck by its key or its name, or the event's.
fn shares(args: &Object, rows: &[Row], host: &dyn WorldHost, deck: Option<&str>) -> Vec<(String, i32)> {
    let Some(Element::Object(given)) = args.get("shares") else { return host.field(deck) };
    let mut out: Vec<(String, i32)> = Vec::new();
    for (k, v) in given.entries() {
        let Some(n) = content(Some(v)).and_then(kotlin::to_double_or_null) else { continue };
        let is = |r: &&Row| kotlin::equals_ignore_case(&r.opponent, k) || kotlin::equals_ignore_case(&r.name, k);
        let key = rows.iter().find(is).map_or(k, |r| r.opponent.as_str());
        let n = crate::ai::double_to_int(n);
        match out.iter_mut().find(|(had, _)| had == key) {
            Some((_, had)) => *had = n,
            None => out.push((key.to_string(), n)),
        }
    }
    out
}

/// What is counted beside the decks of the field.
fn room_words(room: Room) -> String {
    let other = room.other.map(|o| format!(", and {} % of others at {}", o.share, pct(o.match_win)));
    let clock = if room.timed { ", a match too long for its round a loss" } else { "" };
    other.unwrap_or_default() + clock
}

/// The deck asked about, none for every deck's, and its games.
fn asked(args: &Object, host: &dyn WorldHost) -> Result<(Option<DeckEntry>, Vec<TestGame>), String> {
    let asked = str_of(args, "deck").map(kotlin::trim);
    let is = |word: &str| asked.is_some_and(|a| kotlin::equals_ignore_case(a, word));
    let all = is("all");
    let entry = match asked {
        _ if all => None,
        Some(a) if !is("open") => {
            let named = || host.decks().into_iter().find(|d| kotlin::equals_ignore_case(&d.name, a));
            Some(host.deck(Some(a)).or_else(named).ok_or_else(|| {
                format!(
                    "no deck \u{201c}{a}\u{201d}: give a deck's id or name, 'open', or 'all' for every deck's games"
                )
            })?)
        }
        _ => host.deck(None),
    };
    let mine = |g: &TestGame| entry.as_ref().is_none_or(|e| g.deck_id.as_deref() == Some(e.id.as_str()));
    let games: Vec<TestGame> = host.games(entry.as_ref().map(|e| e.id.as_str())).into_iter().filter(mine).collect();
    if games.is_empty() {
        return Err(entry.map_or_else(
            || "no practice games are logged yet (Prep, or log_game)".to_string(),
            |e| {
                format!(
                    "no practice games are logged with \u{201c}{}\u{201d} yet (Prep, or log_game); deck: 'all' reads every deck's",
                    e.name
                )
            },
        ));
    }
    Ok((entry, games))
}

/// `MatchupInstrument.matchups`.
///
/// # Errors
///
/// No such deck, or no game that says anything.
pub fn matchups(args: &Object, host: &dyn WorldHost) -> Result<Answer, String> {
    let (entry, games) = asked(args, host)?;
    let draws = games.iter().filter(|g| g.result == DRAW).count();
    let rows: Vec<Row> = matrix(&games, None).into_iter().filter(|r| r.all.games > 0).collect();
    if rows.is_empty() {
        return Err("only draws are logged: nothing to rate".to_string());
    }
    let mut s = Study::default();
    let who = entry.as_ref().map_or_else(|| "every deck".to_string(), |e| format!("\u{201c}{}\u{201d}", e.name));
    s.say(format!(
        "matchups: {who} \u{2014} {} game{} against {} opponent{}. Which matchups are won, and how sure is that?",
        games.len(),
        plural(games.len()),
        rows.len(),
        plural(rows.len())
    ));
    s.say("  method: each rate shrunk toward 50 % by four games' worth (Prep's own prior); best of three from going first and second, the loser choosing, with a 95 % interval over both rates");
    if draws > 0 {
        s.warn(&format!("{draws} draw{} counted in no rate", plural(draws)));
    }
    let line = |row| {
        let r: &Row = row;
        let played = r.first.games + r.second.games > 0;
        Line { row, shrunk: shrunk(r.all), bo3: played.then(|| best_of_three(r.first, r.second, 0.95, 100)) }
    };
    let lines: Vec<Line> = rows.iter().map(line).collect();
    for l in &lines {
        let r = l.row;
        let bo3 = l.bo3.as_ref().map(|b| format!(", best of three {}", spread(b))).unwrap_or_default();
        s.say(format!(
            "  {}: {}/{} ({}, shrunk {}){bo3} \u{2014} {}",
            r.name,
            r.all.wins,
            r.all.games,
            pct(raw(r.all)),
            pct(l.shrunk),
            verdict(l.bo3.as_ref(), r.all.games)
        ));
    }
    if rows.len() >= 5 {
        let clear = lines.iter().filter(|l| l.bo3.as_ref().is_some_and(|b| b.low > 0.5 || b.high < 0.5)).count();
        let luck = (crate::ai::count(rows.len()) * 0.05 * 10.0).round_ties_even() / 10.0;
        s.say(format!(
            "  with {} matchups, about {} would look clear by chance alone at 95 %: {clear} do",
            rows.len(),
            kotlin::double_to_string(luck)
        ));
    }
    // Why games were lost.
    let lost = games.iter().filter(|g| g.result == LOSS);
    let mut reasons =
        counted(&lost.map(|g| g.reason.clone().unwrap_or_else(|| "not said".to_string())).collect::<Vec<_>>());
    if !reasons.is_empty() {
        reasons.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let each: Vec<String> = reasons.iter().map(|(r, n)| format!("{n} {}", kotlin::lowercase(r))).collect();
        s.say(format!("  losses by reason: {}", each.join(", ")));
    }
    // The field.
    let shares = shares(args, &rows, host, entry.as_ref().map(|e| e.id.as_str()));
    // The event's own room, where the field is the event's and no other was given.
    let room = if matches!(args.get("shares"), Some(Element::Object(_))) { Room::default() } else { host.room() };
    let how = FieldDraws { other: room.other, timed: room.timed, ..FieldDraws::default() };
    let against = (!shares.is_empty()).then(|| field(&rows, &shares, how));
    if let Some(f) = &against {
        s.say(format!(
            "  against the field ({} decks{}): {} match win ({}\u{2013}{}, 4,000 seeded draws, seed 1); an opponent never played counts as 50 %",
            shares.len(),
            room_words(room),
            pct(f.point),
            pct(f.low),
            pct(f.high)
        ));
    }
    boards(&mut s, &rows, &lines, against.as_ref());
    let one = |l: &Line| {
        let bo3 = |of: fn(&Interval) -> f64| l.bo3.as_ref().map(of).and_then(real);
        obj([
            ("opponent", said(&l.row.name)),
            ("wins", whole(l.row.all.wins)),
            ("games", whole(l.row.all.games)),
            ("shrunk", real(l.shrunk)),
            ("bo3", bo3(|b| b.point)),
            ("low", bo3(|b| b.low)),
            ("high", bo3(|b| b.high)),
        ])
    };
    let of_field = |f: &Interval| obj([("point", real(f.point)), ("low", real(f.low)), ("high", real(f.high))]);
    Ok(s.done(obj([
        ("games", whole(games.len())),
        ("draws", whole(draws)),
        ("matchups", Some(Element::Array(lines.iter().map(one).collect()))),
        ("field", against.as_ref().map(of_field)),
    ])))
}

fn boards(s: &mut Study, rows: &[Row], lines: &[Line], against: Option<&Interval>) {
    let cell = |r: Rate| if r.games == 0 { f64::NAN } else { (raw(r) * 1000.0).round_ties_even() / 10.0 };
    let heat = Heatmap {
        title: String::new(),
        rows: rows.iter().map(|r| r.name.clone()).collect(),
        cols: owned(&["Going first", "Going second", "Before siding", "After siding", "All"]),
        values: rows.iter().map(|r| [r.first, r.second, r.pre_side, r.post_side, r.all].map(cell).to_vec()).collect(),
        unit: "%".to_string(),
    };
    s.board(
        "matchups-heat",
        "Matchups, win %",
        BoardKind::Chart,
        WorldChart::Heatmap(heat).encode(),
        "Raw rates from the games logged in Prep; an empty cell has no games.",
    );
    let cells = |l: &Line| {
        let all = l.row.all;
        vec![
            l.row.name.clone(),
            format!("{}/{}", all.wins, all.games),
            pct(raw(all)),
            pct(l.shrunk),
            l.bo3.as_ref().map_or_else(|| "\u{2014}".to_string(), spread),
            verdict(l.bo3.as_ref(), all.games),
        ]
    };
    s.table(
        &Tabled {
            id: "matchups-table",
            title: "Matchups, and how sure",
            note: "Shrunk toward 50 % by a Beta(2, 2) prior; best of three with the loser choosing, its 95 % interval integrated over both rates. A verdict needs the interval to leave 50 %.",
            cards: &[],
        },
        owned(&["Opponent", "Won", "Raw", "Shrunk", "Best of three (95%)", "Verdict"]),
        lines.iter().map(cells).collect(),
    );
    if let Some(f) = against {
        s.stat(
            "matchups-field",
            "Against the field",
            [&pct(f.point), "match win to expect", &format!("95 %: {}\u{2013}{}", pct(f.low), pct(f.high))],
            "TestStats.expected for the point; the interval from 4,000 seeded draws of every rate (seed 1).",
        );
    }
}
