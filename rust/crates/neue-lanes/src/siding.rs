//! R7.2b's lanes, what the Format and Siding pages are worked out from, in the shapes `ParitySiding.kt` wrote Kotlin's
//! answers: `deck-web`, `siding-edits`, `side-coverage`, `side-chooser`, `siding-board`, `opponent-guess`,
//! `goal-count` and `days-typed`. A float or a double is its raw bits in hexadecimal.

use crate::sums::hex_text;
use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::deck::play_choice::{self, PlayChoice};
use neue_core::hand::goal_count::{self, Odds, Over};
use neue_core::hand::hand_goal::{Ask, DEFAULT_HAND, HandGoal};
use neue_core::json;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config};
use neue_core::layout::group_bands::GroupArrangement;
use neue_core::layout::group_pieces::PieceLayout;
use neue_core::model::card::{Card, CardId, Format};
use neue_core::model::deck::Deck;
use neue_core::prep::dates;
use neue_core::search::card_index::CardIndex;
use neue_core::siding::board_fit::{self, Board};
use neue_core::siding::deck_siding::{self, DeckSiding, Matchup, SidePlan, Turn};
use neue_core::siding::opponent_guess;
use neue_core::siding::side_chooser::{self, SideWorth};
use neue_core::siding::side_coverage::{self, Moved};
use neue_core::stored::generated::{DeckWeb, WebEntry, WebLibrary};
use neue_core::web::deck_web;
use neue_core::web::web_codec::{WebFile, WebFileDeck};
use neue_core::world::goals;
use neue_core::ydk::ydk_codec::YdkDocument;
use serde_json::{Value, json};

use crate::input::{field, text};
use crate::learn_proposals::games;

fn list<'a>(input: &'a Value, key: &str) -> &'a [Value] {
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"))
}

fn said(v: &Value) -> &str {
    v.as_str().unwrap_or_else(|| panic!("{v} is not text"))
}

fn texts<'a>(input: &'a Value, key: &str) -> Vec<&'a str> {
    list(input, key).iter().map(said).collect()
}

fn whole(v: &Value) -> i32 {
    v.as_i64().and_then(|n| i32::try_from(n).ok()).unwrap_or_else(|| panic!("{v} is not an Int"))
}

fn ids(v: &Value) -> Vec<CardId> {
    v.as_array().unwrap_or_else(|| panic!("{v} is not a list")).iter().map(|n| CardId(whole(n))).collect()
}

fn values(ids: &[CardId]) -> Vec<i32> {
    ids.iter().map(|id| id.0).collect()
}

fn deck(v: &Value) -> Deck {
    Deck { main: ids(field(v, "main")), extra: ids(field(v, "extra")), side: ids(field(v, "side")) }
}

fn float(v: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(v, 16).expect("a float's bits"))
}

fn double(v: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(v, 16).expect("a double's bits"))
}

fn bits(x: f64) -> String {
    format!("{:016x}", x.to_bits())
}

fn turn(t: Turn) -> &'static str {
    if t == Turn::First { "FIRST" } else { "SECOND" }
}

fn or_null(v: Option<impl ToString>) -> String {
    v.map_or_else(|| "null".to_string(), |v| v.to_string())
}

// -- webs ---------------------------------------------------------------------------------------------------------

/// Every field written, as the exporter's `Json { encodeDefaults = true }` does.
const WHOLE: Config = Config { encode_defaults: true, ..Config::DEFAULT };

fn web(v: &str) -> DeckWeb {
    kotlinx::decode(v, &Config::DEFAULT).expect("a web")
}

fn web_text(w: &DeckWeb) -> String {
    kotlinx::encode(w, &WHOLE).expect("it writes")
}

fn library_text(l: &WebLibrary) -> String {
    kotlinx::encode(l, &WHOLE).expect("it writes")
}

/// `deck-web`: `DeckWeb`, `WebLibrary`, `PlayChoice`, and the most a deck and a web opened may hold.
pub fn deck_web(input: &Value) -> Value {
    match text(input, "op") {
        "web" => one_web(&web(text(input, "web")), &texts(input, "asked")),
        "library" => {
            let l: WebLibrary = kotlinx::decode(text(input, "library"), &Config::DEFAULT).expect("a library");
            let put = texts(input, "put");
            let name = |w: Option<&DeckWeb>| w.map(|w| w.name.clone());
            json!({
                "byId": ([Some("w1"), Some("w4"), Some("gone"), Some(""), None].map(|id| name(l.by_id(id)))),
                "webOf": ([Some("a"), Some("e"), Some("gone"), None].map(|id| name(l.web_of(id)))),
                "holds": (["a", "d", "gone"].map(|id| l.holds(id))),
                "put": put.iter().map(|w| library_text(&l.clone().with_web(web(w)))).collect::<Vec<_>>(),
                "removed": (["w1", "w3", "gone"].map(|id| library_text(&l.clone().remove(id)))),
            })
        }
        "limit" => {
            let n = |key: &str| usize::try_from(field(input, key).as_u64().expect("a count")).expect("a count");
            let deck = Deck { main: vec![CardId(1); n("cards")], side: vec![CardId(2)], ..Deck::default() };
            let one = |i| WebFileDeck {
                id: format!("d{i}"),
                name: "One".to_string(),
                document: YdkDocument { deck: deck.clone(), ..YdkDocument::default() },
                mine: false,
                share: None,
            };
            let web =
                WebFile { name: "One".to_string(), decks: (0..n("decks")).map(one).collect(), ..WebFile::default() };
            let most = [Deck::MOST.to_string(), WebFile::MOST.to_string()];
            json!({ "deck": deck.too_many(), "web": web.too_many(), "most": most })
        }
        "play" => json!({
            "choices": PlayChoice::ENTRIES
                .map(|c| format!("{} {} {} {}", c.label(), c.format().name(), c.genesys(), c.next().label())),
            "parsed": texts(input, "words").iter().map(|w| PlayChoice::parse(w).map(PlayChoice::label)).collect::<Vec<_>>(),
            "of": Format::ENTRIES
                .iter()
                .flat_map(|f| [false, true].map(|g| (*f, g)))
                .map(|(f, g)| {
                    let kept = play_choice::settled_format(f, g).map(Format::name);
                    format!("{} {}", PlayChoice::of(f, g).label(), or_null(kept))
                })
                .collect::<Vec<_>>(),
            "sources": [deck_web::SOURCE_TOPS, deck_web::SOURCE_ESTIMATE, deck_web::SOURCE_HAND],
        }),
        other => panic!("no op {other:?}"),
    }
}

fn one_web(w: &DeckWeb, asked: &[&str]) -> Value {
    let each = |f: &dyn Fn(&str) -> Vec<String>| asked.iter().flat_map(|d| f(d)).collect::<Vec<_>>();
    let shares = [
        (None, None),
        (None, Some("tops")),
        (Some(0), None),
        (Some(50), Some("hand")),
        (Some(100), Some("tops")),
        (Some(101), Some("x")),
        (Some(-1), Some("tops")),
    ];
    let next: Vec<Option<&str>> =
        asked.iter().flat_map(|d| [1, -1, 0, 2, 5, -7, i32::MAX].map(|by| w.neighbour(d, by))).collect();
    let sourced = WebEntry { share_source: Some("estimate".to_string()), ..deck_web::entry_of("", true, Some(9)) };
    json!({
        "decks": w.entries.iter().map(|e| e.deck_id.as_str()).collect::<Vec<_>>(),
        "mine": w.mine().map(|e| e.deck_id.as_str()).collect::<Vec<_>>(),
        "total": w.total_share(),
        "found": each(&|d| {
            let share = w.entry(d).and_then(|e| e.share);
            vec![format!("{} {} {}", w.has(d), or_null(w.position(d)), or_null(share))]
        }),
        "next": next,
        "with": each(&|d| vec![web_text(&w.clone().with(WebEntry { deck_id: d.to_string(), ..sourced.clone() }))]),
        "without": each(&|d| vec![web_text(&w.clone().without(d))]),
        "starred": each(&|d| [true, false].map(|on| web_text(&w.clone().starred(d, on))).to_vec()),
        "shared": asked
            .iter()
            .take(3)
            .flat_map(|d| shares.map(|(n, source)| web_text(&w.clone().shared(d, n, source))))
            .collect::<Vec<_>>(),
        "moved": each(&|d| [0, 1, 3, 4, 9, -2].map(|at| web_text(&w.clone().moved(d, at))).to_vec()),
    })
}

// -- plans and matchups -------------------------------------------------------------------------------------------

fn siding_of(v: &str) -> DeckSiding {
    let Ok(json::Element::Object(extended)) = json::parse(v) else { panic!("an object: {v}") };
    deck_siding::read(Some(&extended))
}

/// The first matchup of a siding, or one with nothing in it where a broken case has none.
fn matchup(v: &str) -> Matchup {
    siding_of(v).matchups.into_iter().next().unwrap_or_default()
}

fn payload(siding: &DeckSiding) -> String {
    match deck_siding::write(None, siding) {
        Some(extended) => json::write(&json::Element::Object(extended)).expect("it writes"),
        // Kotlin's exporter writes the key even with nothing under it.
        None => "{\"siding\":{\"matchups\":[]}}".to_string(),
    }
}

fn plans(first: SidePlan, second: SidePlan) -> String {
    let one = Matchup { id: "m".to_string(), name: "n".to_string(), first, second, ..Matchup::default() };
    payload(&DeckSiding { matchups: vec![one] })
}

fn plan(p: SidePlan) -> String {
    plans(p, SidePlan::default())
}

/// 80 to 98 are Extra Deck cards, 99 a card nobody knows.
fn extra_of(id: CardId) -> Option<bool> {
    (id.0 != 99).then_some((80..=98).contains(&id.0))
}

/// `siding-edits`: `SidePlan`'s edits, `Matchup`, `DeckSiding`, `legalAfter` and `check`.
pub fn siding_edits(input: &Value) -> Value {
    match text(input, "op") {
        "moves" => {
            let p = matchup(text(input, "plan")).first;
            let at: Vec<Option<i32>> =
                list(input, "at").iter().map(|v| if v.is_null() { None } else { Some(whole(v)) }).collect();
            let asked: Vec<(CardId, Option<i32>)> =
                ids(field(input, "cards")).into_iter().flat_map(|c| at.iter().map(move |n| (c, *n))).collect();
            let each = |f: fn(SidePlan, CardId, Option<i32>) -> SidePlan| {
                asked.iter().map(|(c, n)| plan(f(p.clone(), *c, *n))).collect::<Vec<_>>()
            };
            json!({
                "plusOut": each(SidePlan::plus_out),
                "plusIn": each(SidePlan::plus_in),
                "minusOut": each(SidePlan::minus_out),
                "minusIn": each(SidePlan::minus_in),
                "counts": asked.iter().flat_map(|(c, _)| [p.out_count(*c), p.in_count(*c)]).collect::<Vec<_>>(),
            })
        }
        "siding" => one_siding(input),
        "turns" => {
            let mut out: Vec<String> = Turn::ENTRIES
                .iter()
                .flat_map(|t| [t.title(), t.words(), t.theirs().title()])
                .map(String::from)
                .collect();
            out.push(deck_siding::COVERS.to_string());
            json!(out)
        }
        "legal" => {
            let deck = deck(field(input, "deck"));
            let plans: Vec<SidePlan> = texts(input, "plans").iter().map(|p| matchup(p).first).collect();
            json!({
                "known": plans.iter().map(|p| deck_siding::legal_after(&deck, p, extra_of)).collect::<Vec<_>>(),
                "unknown": plans.iter().map(|p| deck_siding::legal_after(&deck, p, |_| None)).collect::<Vec<_>>(),
            })
        }
        "check" => {
            let kept = deck(field(input, "kept"));
            list(input, "proposed").iter().map(|d| json!(deck_siding::check(&kept, &deck(d), extra_of))).collect()
        }
        other => panic!("no op {other:?}"),
    }
}

fn one_siding(input: &Value) -> Value {
    let siding = siding_of(text(input, "siding"));
    let new = SidePlan { out: vec![CardId(5)], into: vec![CardId(6)], note: "new".to_string(), ..SidePlan::default() };
    let put = |id: &str| {
        let one = Matchup {
            id: id.to_string(),
            name: "Put".to_string(),
            deck_id: Some("d9".to_string()),
            ..Matchup::default()
        };
        payload(&siding.clone().with_matchup(one))
    };
    json!({
        "byId": ([Some("m1"), Some("m4"), Some("gone"), None].map(|id| siding.by_id(id).map(|m| m.name.clone()))),
        "against": list(input, "wanted")
            .iter()
            .map(|w| siding.against(w[0].as_str(), w[1].as_str()).map(|m| m.id.clone()))
            .collect::<Vec<_>>(),
        "put": (["m2", "m9"].map(put)),
        "removed": (["m2", "gone"].map(|id| payload(&siding.clone().remove(id)))),
        "planned": siding
            .matchups
            .iter()
            .flat_map(|m| Turn::ENTRIES.map(|t| (m, t)))
            .map(|(m, t)| {
                let one = DeckSiding { matchups: vec![m.clone().with_plan(t, new.clone())] };
                format!("{} {}", m.plan(t).out.len(), payload(&one))
            })
            .collect::<Vec<_>>(),
    })
}

// -- coverage -----------------------------------------------------------------------------------------------------

fn card_name(id: i32) -> String {
    format!("Card {id}")
}

/// `side-coverage`: `SideCoverage`.
pub fn side_coverage(input: &Value) -> Value {
    match text(input, "op") {
        "pct" => texts(input, "shares").iter().map(|s| json!(side_coverage::pct(double(s)))).collect(),
        "field" => {
            let field_of = |o: &Value| side_coverage::Opponent {
                name: text(o, "name").to_string(),
                share: whole(field(o, "share")),
                matchup: field(o, "siding").as_str().map(matchup),
            };
            let opponents: Vec<_> = list(input, "field").iter().map(field_of).collect();
            let c = side_coverage::of(&deck(field(input, "deck")), &opponents, extra_of);
            let moved = |all: &[Moved]| {
                all.iter().map(|m| format!("{} {} {}", m.card.0, turn(m.turn), bits(m.share))).collect::<Vec<_>>()
            };
            let name = |id: CardId| card_name(id.0);
            let mut unplanned = vec![bits(c.unplanned_first), bits(c.unplanned_second)];
            unplanned.extend(c.unplanned.iter().cloned());
            json!({
                "cards": c
                    .cards
                    .iter()
                    .map(|s| {
                        let (first, second) = (bits(s.first), bits(s.second));
                        let (dead, short) = (s.dead(), s.short());
                        let against = s.against.join("|");
                        format!("{} {} {} {first} {second} {dead} {short} {against}", s.card.0, s.held, s.needed)
                    })
                    .collect::<Vec<_>>(),
                "dead": c.dead_copies,
                "deadWords": c.dead_words(),
                "out": moved(&c.out_against_most),
                "in": moved(&c.in_against_most),
                "unplanned": unplanned,
                "illegal": c
                    .illegal
                    .iter()
                    .map(|p| format!("{} {} {}", p.opponent, turn(p.turn), p.words))
                    .collect::<Vec<_>>(),
                "equal": c.equal_weights,
                "size": c.side_size,
                "guide": c.guide_lines(name),
                "words": c.words(name),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

// -- the chooser --------------------------------------------------------------------------------------------------

fn worth_text(w: &SideWorth) -> String {
    let (points, low, high) = (bits(w.points), bits(w.low), bits(w.high));
    format!("{} {} {points} {low} {high} {} {} {}", w.card, w.opponent, w.source, w.n, or_null(w.first))
}

fn worth(v: &str) -> SideWorth {
    let parts: Vec<&str> = v.split(' ').collect();
    SideWorth {
        card: parts[0].parse().expect("a card"),
        opponent: parts[1].to_string(),
        points: double(parts[2]),
        low: double(parts[3]),
        high: double(parts[4]),
        source: parts[5].to_string(),
        n: parts[6].parse().expect("a count"),
        first: parts[7].parse().ok(),
    }
}

/// `side-chooser`: `SideWorth.fromGames` and `SideChooser`.
pub fn side_chooser(input: &Value) -> Value {
    match text(input, "op") {
        "games" => {
            let games = games(input);
            let of = |canonical: fn(i32) -> i32| {
                side_chooser::from_games(&games, "o", canonical).iter().map(worth_text).collect::<Vec<_>>()
            };
            json!({ "plain": of(|c| c), "canonical": of(|c| if c == 2 { 1 } else { c }) })
        }
        "choose" => {
            let field: Vec<side_chooser::Opponent> = list(input, "field")
                .iter()
                .map(|o| side_chooser::Opponent {
                    id: said(&o[0]).to_string(),
                    name: said(&o[1]).to_string(),
                    share: double(said(&o[2])),
                })
                .collect();
            let worths: Vec<SideWorth> = texts(input, "worth").into_iter().map(worth).collect();
            let allowed = |c: i32| match c {
                5 => 1,
                6 => 2,
                4 => 0,
                _ => 3,
            };
            let s = side_chooser::choose(
                &deck(crate::input::field(input, "deck")),
                &field,
                &worths,
                &values(&ids(crate::input::field(input, "candidates"))),
                allowed,
                |id| (80..=98).contains(&id.0),
                |c| if c == 109 { 9 } else { c },
            );
            json!({
                "side": s
                    .side
                    .iter()
                    .map(|c| format!("{} {} {} {} {}", c.card, c.copies, c.kept, bits(c.value), c.worth.len()))
                    .collect::<Vec<_>>(),
                "cards": values(&s.cards()),
                "plans": s
                    .plans
                    .iter()
                    .map(|p| {
                        format!("{} {} {} {}", p.opponent, p.name, p.why, plans(p.first.clone(), p.second.clone()))
                    })
                    .collect::<Vec<_>>(),
                "unrated": s.unrated,
                "problems": s.problems,
                "words": side_chooser::words(&s, card_name, |o| format!("the {o}")),
            })
        }
        "constants" => json!([
            side_chooser::SIZE.to_string(),
            side_chooser::PLAN_MAX.to_string(),
            side_chooser::MIN_GAMES.to_string(),
            side_chooser::GAMES,
            side_chooser::SHOOTOUT,
            side_chooser::SHOOTOUT_G1,
        ]),
        other => panic!("no op {other:?}"),
    }
}

// -- the board ----------------------------------------------------------------------------------------------------

fn groups(v: &Value) -> DeckGroups {
    DeckGroups {
        groups: list(v, "groups")
            .iter()
            .map(|g| DeckGroup {
                id: said(&g[0]).to_string(),
                name: said(&g[1]).to_string(),
                color: said(&g[2]).parse().expect("a colour"),
                order: said(&g[3]).parse().expect("an order"),
            })
            .collect(),
        assignments: list(v, "cards")
            .iter()
            .map(|c| (CardId(said(&c[0]).parse().expect("a card")), said(&c[1]).to_string()))
            .collect(),
        fitted: ids(field(v, "fitted")),
    }
}

fn layout(p: &PieceLayout) -> Value {
    json!({
        "columns": p.columns, "piece": p.piece, "shiftX": p.shift_x, "shiftY": p.shift_y, "column": p.column,
        "rows": p.row_of,
    })
}

/// `siding-board`: `BoardFit`, `SidingLayout`, `DeckGroups.groupOf` and `projectedOnto`.
pub fn siding_board(input: &Value) -> Value {
    match text(input, "op") {
        "fit" => {
            let room: Vec<f32> = texts(input, "room").into_iter().map(float).collect();
            let counts: Vec<i32> = list(input, "counts").iter().map(whole).collect();
            let x = board_fit::fit(&Board {
                room: (room[0], room[1]),
                columns: counts[0],
                main_rows: counts[1],
                extra: counts[2],
                side: counts[3],
                gap: room[5],
                section_gap: room[6],
                header: room[7],
                ratio: room[8],
                max_card: room[2],
                span: (counts[4], counts[5]),
                piece_gap: room[3],
                tab: room[4],
            });
            let card = format!("{:08x}", x.card.to_bits());
            json!([
                card,
                x.main_rows.to_string(),
                x.extra_rows.to_string(),
                x.side_columns.to_string(),
                x.rows().to_string(),
            ])
        }
        "layout" => {
            let cards = ids(field(input, "cards"));
            let groups = groups(field(input, "groups"));
            let panes: Vec<(f32, f32)> =
                list(input, "panes").iter().map(|p| (float(said(&p[0])), float(said(&p[1])))).collect();
            let main = |how: Option<GroupArrangement>, pane: (f32, f32)| {
                layout(&board_fit::main(&cards, &groups, how, pane, 1.457, 12.0).expect("it lays out"))
            };
            let arrangements = [GroupArrangement::AsIs, GroupArrangement::Fitted, GroupArrangement::Separate];
            json!({
                "keys": board_fit::keys(&cards, &groups),
                "off": main(None, panes[0]),
                "on": arrangements.iter().flat_map(|a| panes.iter().map(|p| main(Some(*a), *p))).collect::<Vec<_>>(),
            })
        }
        "spread" => {
            let groups = groups(field(input, "groups"));
            let canonical = |id: CardId| if id.0 > 100 { CardId(id.0 % 100) } else { id };
            list(input, "asked")
                .iter()
                .map(|asked| {
                    let spread = groups.projected_onto(&ids(asked), canonical);
                    let pairs: Vec<String> = spread.assignments.iter().map(|(c, id)| format!("{}={id}", c.0)).collect();
                    json!(pairs.join(", "))
                })
                .collect()
        }
        other => panic!("no op {other:?}"),
    }
}

// -- the guess ----------------------------------------------------------------------------------------------------

/// `opponent-guess`: `OpponentGuess`.
pub fn opponent_guess(input: &Value) -> Value {
    let names = texts(input, "names");
    match text(input, "op") {
        "archetypes" => {
            let known: Vec<String> = texts(input, "archetypes").into_iter().map(String::from).collect();
            names.iter().map(|n| json!(opponent_guess::archetypes_in(n, &known))).collect()
        }
        "suggest" => {
            let card = |c: &Value| Card {
                id: CardId(said(&c[0]).parse().expect("a card")),
                name: said(&c[1]).to_string(),
                type_name: said(&c[2]).to_string(),
                frame_type: said(&c[3]).to_string(),
                archetype: c[4].as_str().map(String::from),
                description: said(&c[5]).to_string(),
                ..Card::default()
            };
            let index = CardIndex::build(list(input, "pool").iter().map(card).collect());
            let limit = usize::try_from(whole(field(input, "limit"))).expect("a limit");
            names
                .iter()
                .map(|n| {
                    let found = opponent_guess::suggest(n, &index, limit);
                    json!(found.iter().map(|c| c.id.0).collect::<Vec<_>>())
                })
                .collect()
        }
        other => panic!("no op {other:?}"),
    }
}

// -- the questions ------------------------------------------------------------------------------------------------

/// What a call refused in: by hash and length where its words name a printed card.
fn refused(words: &str) -> Value {
    if words.contains("Joyous") {
        json!({ "sha256": hex_text(words), "units": kotlin::length(words) })
    } else {
        json!({ "throws": words })
    }
}

fn odds(o: Odds) -> Value {
    json!([bits(o.first), bits(o.second)])
}

fn goal(v: &Value) -> HandGoal {
    let asks = list(v, "asks").iter().map(|a| {
        let named = match said(&a[1]) {
            "ANY" => Ask::Any,
            "AT_LEAST_1" => Ask::AtLeast1,
            "AT_LEAST_2" => Ask::AtLeast2,
            "AT_MOST_1" => Ask::AtMost1,
            "NONE" => Ask::None,
            other => panic!("no ask {other:?}"),
        };
        (said(&a[0]).to_string(), named)
    });
    HandGoal {
        id: "g".to_string(),
        name: String::new(),
        hand_size: DEFAULT_HAND,
        asks: asks.collect(),
        condition: text(v, "condition").to_string(),
    }
}

/// `goal-count`: `Goals.parse` and `GoalCount`.
pub fn goal_count(input: &Value) -> Value {
    if text(input, "op") == "read" {
        let read = |c: &str| match goals::parse(c) {
            Ok(g) => {
                let said = |c: &goals::Clause| format!("{}~{}~{}", c.word, c.min, c.max);
                let any: Vec<Vec<String>> = g.any.iter().map(|all| all.iter().map(said).collect()).collect();
                json!({ "text": g.text, "any": any })
            }
            Err(e) => refused(&e),
        };
        return texts(input, "conditions").into_iter().map(read).collect();
    }
    let main = ids(field(input, "main"));
    let groups = groups(field(input, "groups"));
    let names = texts(input, "names");
    let name = |id: CardId| names.chunks(2).find(|pair| pair[0] == id.0.to_string()).map(|pair| pair[1].to_string());
    let searches: Vec<Vec<CardId>> = list(input, "searches").iter().map(ids).collect();
    let find = |targets: &[CardId]| {
        let hits = searches.iter().filter(|s| !targets.contains(&s[0]) && s[1..].iter().any(|t| targets.contains(t)));
        hits.map(|s| s[0]).collect::<Vec<_>>()
    };
    let over = Over { main: &main, groups: &groups, name: &name, searchers: None, known: None };
    let stated: Vec<HandGoal> = list(input, "goals").iter().map(goal).collect();
    match text(input, "op") {
        "odds" => {
            let over = Over { searchers: Some(&find), ..over };
            stated.iter().map(|g| goal_count::odds(g, over).map_or_else(|e| refused(&e), odds)).collect()
        }
        "known" => {
            let known = |said: &str| names.chunks(2).any(|pair| neue_core::kotlin::equals_ignore_case(pair[1], said));
            let over = Over { searchers: Some(&find), known: Some(&known), ..over };
            let both = |g: &HandGoal| {
                let odds = goal_count::odds(g, over).map_or_else(|e| refused(&e), odds);
                [odds, json!(goal_count::absent(g, over))]
            };
            stated.iter().flat_map(both).collect()
        }
        "problem" => stated.iter().map(|g| goal_count::problem(g, over).map_or(Value::Null, |e| refused(&e))).collect(),
        "steps" => {
            let cards = ids(field(input, "cards"));
            let step = |g: &HandGoal, card: CardId| match goal_count::steps(g, card, over) {
                Ok(s) => json!([s.less.map_or(Value::Null, odds), odds(s.now), odds(s.more)]),
                Err(e) => refused(&e),
            };
            stated.iter().flat_map(|g| cards.iter().map(move |c| (g, *c))).map(|(g, c)| step(g, c)).collect()
        }
        other => panic!("no op {other:?}"),
    }
}

/// `days-typed`: `Dates.parseDay`.
pub fn days_typed(input: &Value) -> Value {
    texts(input, "typed").into_iter().map(|t| json!(dates::parse_day(t))).collect()
}
