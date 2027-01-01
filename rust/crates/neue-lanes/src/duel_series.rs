//! Versions measured in matches the app plays by itself (R6.6b): one best of three, two versions over a field, two
//! players on one deck, and the lines a search is handed of its own playbook. The shapes are `ParityDuelSeries.kt`'s.
//! The decks are the ladder's bench, and a match is played whole here as Kotlin played it.

use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
use std::rc::Rc;

use neue_core::duel::Thrown;
use neue_core::duel::ai::brief;
use neue_core::duel::effects::fx_engine::{self, FxMove};
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::fx_state::FxTable;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::log::{DuelCodec, DuelGame, SeatSetup};
use neue_core::duel::mapper::compare::version_compare::DeckChange;
use neue_core::duel::mapper::map_search::MovePrior;
use neue_core::duel::mapper::train::train_gate;
use neue_core::duel::matches::match_door::MatchDoor;
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::{MatchTable, Reaches};
use neue_core::duel::matches::series::match_series::{self, Lines, Rig, SeriesDeck, SeriesGame};
use neue_core::duel::matches::series::playbook_series_record::{self as record, PlaybookSeriesRecord};
use neue_core::duel::matches::series::player_series::{self, Deal, Opponent, Paired, Plan, Seats, Verdict};
use neue_core::duel::matches::series::series_compare::{self, SeriesOpponent};
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::ladder::greedy_player::GreedyPlayer;
use neue_core::duel::search::playbook_order::{self, Canonical, LineHint};
use neue_core::duel::search::search_player::{SearchPlayer, Strength};
use neue_core::duel::search::search_version;
use neue_core::duel::search::seat_door::{CueKind, DoorPlayer, SeatDoor};
use neue_core::duel::search::seen::Seen;
use neue_core::duel::search::worlds::Prior;
use neue_core::kotlinx::{self, Config};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::siding::deck_siding::SidePlan;
use serde_json::{Map, Value, json};

use crate::duel::{field, int, sha, text};
use crate::duel_search::root;
use crate::duel_tables::{or, words};
use crate::prep::bits;

const WHOLE: Config = Config { encode_defaults: true, ..Config::DEFAULT };

thread_local! {
    static KIT: GoldfishKit = bench::kit();
}

fn kit() -> GoldfishKit {
    KIT.with(Clone::clone)
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    field(v, key).as_array().expect("a list")
}

fn small(v: &Value) -> i32 {
    i32::try_from(v.as_i64().expect("a number")).expect("an Int")
}

fn ints(v: &Value) -> Vec<i32> {
    v.as_array().expect("numbers").iter().map(small).collect()
}

fn ids(v: &Value) -> Vec<CardId> {
    ints(v).into_iter().map(CardId).collect()
}

fn codes(xs: &[CardId]) -> Vec<i32> {
    xs.iter().map(|c| c.0).collect()
}

fn deck_of(v: &Value) -> Deck {
    Deck { main: ids(field(v, "main")), extra: ids(field(v, "extra")), side: ids(field(v, "side")) }
}

fn deck_json(d: &Deck) -> Value {
    json!({ "main": codes(&d.main), "extra": codes(&d.extra), "side": codes(&d.side) })
}

fn plan_of(v: &Value) -> SidePlan {
    SidePlan { out: ids(field(v, "out")), into: ids(field(v, "in")), ..SidePlan::default() }
}

fn series_deck(v: &Value) -> SeriesDeck {
    SeriesDeck {
        id: text(v, "id").to_string(),
        name: text(v, "name").to_string(),
        deck: deck_of(field(v, "deck")),
        first: plan_of(field(v, "first")),
        second: plan_of(field(v, "second")),
    }
}

fn hints(v: &Value) -> Vec<LineHint> {
    v.as_array()
        .expect("lines")
        .iter()
        .map(|h| LineHint {
            needs: ints(field(h, "needs")),
            cards: ints(field(h, "cards")),
            sure: field(h, "sure").as_bool().expect("a flag"),
        })
        .collect()
}

/// A double written as its bits.
fn double(v: &Value) -> f64 {
    f64::from_bits(u64::from_str_radix(text(v, "bits"), 16).expect("bits"))
}

/// A list of numbers as Kotlin says one.
fn said(xs: &[i32]) -> String {
    format!("[{}]", xs.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))
}

fn hint_text(h: &LineHint) -> String {
    format!("{} {} {}", said(&h.needs), said(&h.cards), h.sure)
}

fn or_null<T: ToString>(v: Option<T>) -> String {
    v.map_or_else(|| "null".to_string(), |x| x.to_string())
}

fn is_extra(c: CardId) -> bool {
    fx_ref::facts().get(c.0).is_some_and(|c| c.extra_deck())
}

type Heard = Rc<RefCell<Vec<String>>>;

/// `ParityDuelSeries.Told`: a player, and what its door handed it.
struct Told {
    inner: Box<dyn DoorPlayer>,
    heard: Heard,
}

impl DoorPlayer for Told {
    fn engine(&self) -> String {
        self.inner.engine()
    }

    fn cue(&mut self, door: &mut dyn SeatDoor) {
        let seen = door.seen();
        let lines: Vec<String> = seen.lines.iter().map(hint_text).collect();
        let line =
            format!("{} {} {} {} [{}]", door.seat(), door.kind().name(), seen.view().turn, seen.seed, lines.join(", "));
        let mut heard = self.heard.borrow_mut();
        let sat = format!("sat {} ", door.seat());
        if !heard.iter().any(|h| h.starts_with(&sat)) {
            let h = &seen.source.header;
            let one = |s: &SeatSetup| format!("{} {} {}", s.name, or_null(s.deck_id.as_ref()), s.deck_name);
            let seats: Vec<String> = h.seats.iter().map(one).collect();
            let seats = seats.join(", ");
            heard.push(format!("{sat}{} {} {} {} [{seats}]", h.id, h.created, h.first, h.opening_roll));
        }
        heard.push(line);
        drop(heard);
        self.inner.cue(door);
    }
}

fn player(name: &str) -> Box<dyn DoorPlayer> {
    if name == "greedy" {
        return Box::new(GreedyPlayer);
    }
    let search = SearchPlayer::new(
        Rc::new(|_: &Seen| Prior::Blank),
        Strength::Fast,
        Rc::new(|| false),
        search_version::v0(),
        Box::new(|_, _| ()),
    );
    Box::new(if name == "search" { search } else { search.reading_lines() })
}

// ---- match-series ---------------------------------------------------------------------------------------------------

fn play(input: &Value) -> Result<Value, Thrown> {
    let (a, b) = (series_deck(field(input, "a")), series_deck(field(input, "b")));
    let names = words(input, "players");
    let heard: Heard = Rc::default();
    let own = hints(field(input, "lines"));
    let lines: Lines = Rc::new(move |seat| if seat == 0 { own.clone() } else { Vec::new() });
    let kit = kit();
    let rig = Rig { kit: &kit, is_extra: &is_extra, turns: int(input, "turns") };
    let m = match_series::play(
        [&a, &b],
        (field(input, "seed").as_i64().expect("a seed"), int(input, "opener")),
        &rig,
        &mut |seat, against| {
            heard.borrow_mut().push(format!(
                "{seat} against {} {} {}",
                said(&codes(&against.main)),
                said(&codes(&against.extra)),
                against.side.len()
            ));
            let name = &names[usize::try_from(seat).expect("a seat")];
            Box::new(Told { inner: player(name), heard: heard.clone() })
        },
        Some(&lines),
    )?;
    let told = heard.borrow().clone();
    Ok(json!({ "match": kotlinx::encode(&m, &WHOLE).expect("writes"), "told": told }))
}

fn seeds() -> Value {
    let seeds = |n, base| match_series::seeds(n, base);
    let all = [seeds(5, match_series::SEED), seeds(2, -7), seeds(0, match_series::SEED)].concat();
    let first = seeds(4, match_series::SEED)[0].0;
    json!({
        "seeds": all.iter().map(|(s, o)| format!("{s} {o}")).collect::<Vec<_>>(),
        "games": Vec::from([1, 2, 3].map(|n| match_series::game_seed(first, n).to_string())),
        "numbers": [
            match_series::BEST_OF.to_string(),
            match_series::MOST.to_string(),
            match_series::TURNS.to_string(),
            match_series::SEED.to_string(),
            player_series::SEEDS.to_string(),
            series_compare::FOLDER.to_string(),
        ],
        "floor": bits(series_compare::FLOOR),
    })
}

fn winners(input: &Value) -> Value {
    let one = |text: &Value| {
        let games: Vec<SeriesGame> = serde_json::from_str::<Vec<Value>>(text.as_str().expect("games"))
            .expect("a list")
            .iter()
            .map(|g| kotlinx::decode(&g.to_string(), &WHOLE).expect("a game"))
            .collect();
        let mut out = vec![or_null(match_series::winner(&games)), match_series::over(&games).to_string()];
        out.extend((1..=games.len()).map(|n| match_series::next_first(&games[..n], 7).to_string()));
        out.extend((1..=games.len()).map(|n| match_series::next_first(&games[..n], 8).to_string()));
        out
    };
    json!(list(input, "games").iter().map(one).collect::<Vec<_>>())
}

fn decks(input: &Value) -> Value {
    let d = series_deck(field(input, "deck"));
    let scouts = deck_of(field(input, "scouts"));
    let facts = fx_ref::facts();
    let mut changed = Vec::new();
    for c in list(input, "changes") {
        let c = ints(c);
        let some = |x: i32| (x != 0).then_some(x);
        let change = DeckChange::new(some(c[0]), some(c[1]), c[2]).expect("a change");
        let made = [
            match_series::changed(&d.deck, &change, &is_extra, &|x| x),
            match_series::changed(&scouts, &change, &is_extra, &|x| facts.canonical(x)),
        ];
        changed.extend(made.map(|m| m.map_or(Value::Null, |m| deck_json(&m))));
    }
    let kit = kit();
    let covered = [
        d.deck.clone(),
        Deck { main: vec![CardId(900_000_006), CardId(900_000_777)], ..d.deck.clone() },
        Deck::default(),
        Deck { main: vec![CardId(900_000_101), CardId(900_000_006), CardId(900_000_777)], ..d.deck.clone() },
    ]
    .map(|deck| series_compare::SeriesCoverage::of("i", "n", &deck, &kit))
    .map(|c| format!("{} {} {} {}", c.deck, c.name, c.written, c.copies));
    let sided: Vec<Value> = [1, 2, 3]
        .into_iter()
        .flat_map(|g| [true, false].map(|f| deck_json(&match_series::deck_for(&d, g, f, &is_extra))))
        .collect();
    json!({
        "sided": sided,
        "known": Vec::from([1, 2, 3].map(|g| deck_json(&match_series::known(&d.deck, g, &is_extra)))),
        "changed": changed,
        "coverage": Vec::from(covered),
    })
}

fn runner(input: &Value) -> Result<Value, Thrown> {
    let versions: Vec<SeriesDeck> = list(input, "versions").iter().map(series_deck).collect();
    let field_decks: Vec<SeriesOpponent> = list(input, "field").iter().map(series_opponent).collect();
    let begun = series_compare::decode(text(input, "run")).expect("a run");
    let most = usize::try_from(int(input, "most")).expect("a count");
    let kit = kit();
    let rig = Rig { kit: &kit, is_extra: &is_extra, turns: match_series::TURNS };
    let go = |run: &series_compare::SeriesRun, most: usize| {
        let kept: Heard = Rc::default();
        let out = series_compare::run(
            run,
            [&versions[0], &versions[1]],
            &field_decks,
            &rig,
            &mut |_, _| Box::new(GreedyPlayer),
            &|| kept.borrow().len() >= most,
            &mut |r| kept.borrow_mut().push(format!("{} {}", r.played(), r.complete)),
        )?;
        let kept = kept.borrow().clone();
        Ok::<_, Thrown>((out, kept))
    };
    let (part, first) = go(&begun, most)?;
    let (whole, rest) = go(&part, 99)?;
    Ok(json!({
        "part": series_compare::encode(&part).expect("it writes"),
        "whole": series_compare::encode(&whole).expect("it writes"),
        "kept": first.into_iter().chain(rest).collect::<Vec<_>>(),
    }))
}

/// A comparison told to stop at the nth time it asks.
fn stopped(input: &Value) -> Result<Value, Thrown> {
    let versions: Vec<SeriesDeck> = list(input, "versions").iter().map(series_deck).collect();
    let field_decks: Vec<SeriesOpponent> = list(input, "field").iter().map(series_opponent).collect();
    let run = series_compare::decode(text(input, "run")).expect("a run");
    let calls = int(input, "calls");
    let kit = kit();
    let rig = Rig { kit: &kit, is_extra: &is_extra, turns: match_series::TURNS };
    let asked = Cell::new(0);
    let stop = || {
        asked.set(asked.get() + 1);
        asked.get() >= calls
    };
    let out = series_compare::run(
        &run,
        [&versions[0], &versions[1]],
        &field_decks,
        &rig,
        &mut |_, _| Box::new(GreedyPlayer),
        &stop,
        &mut |_| {},
    )?;
    Ok(json!(series_compare::encode(&out).expect("it writes")))
}

fn series_opponent(f: &Value) -> SeriesOpponent {
    SeriesOpponent {
        deck: series_deck(field(f, "deck")),
        share: 0.0,
        plans: list(f, "plans").iter().map(|p| (plan_of(&p[0]), plan_of(&p[1]))).collect(),
    }
}

fn read(input: &Value) -> Value {
    let Some(run) = series_compare::decode(text(input, "run")) else { return Value::Null };
    let r = series_compare::read(&run);
    let refused =
        [("p1", "p2"), ("p2", "p2"), ("p1", "p1"), ("", "")].map(|(a, b)| series_compare::refusal(&run, a, b));
    json!({
        "again": series_compare::encode(&run).expect("it writes"),
        "played": run.played(),
        "total": run.total(),
        "pairs": r.pairs,
        "verdict": r.verdict(),
        "numbers": Vec::from([r.difference, r.interval.0, r.interval.1, r.a, r.b].map(bits)),
        "shares": run.coverage.iter().map(|c| bits(c.share())).collect::<Vec<_>>(),
        "headline": [series_compare::headline(&r, false), series_compare::headline(&r, true)],
        "words": series_compare::words(&run, &r, false),
        "expect": series_compare::expect(&run).map(|e| kotlinx::encode(&e, &WHOLE).expect("writes")),
        "refusals": Vec::from(refused),
        "proposal": series_compare::for_proposal(&run, "p1", "p2").is_some(),
    })
}

fn verdict(v: Option<&Verdict>) -> Value {
    v.map_or(Value::Null, |v| {
        json!({
            "counts": format!("{} {} {} {}", v.ahead, v.behind, v.even, v.pass),
            "bar": bits(v.bar),
            "words": v.words,
        })
    })
}

/// How a deal went for the player in use and for the candidate, by its place.
type Way = dyn Fn(usize) -> (Option<i32>, Option<i32>);

fn planned(input: &Value) -> Value {
    let opponents: Vec<Opponent> = words(input, "names")
        .into_iter()
        .zip(list(input, "shares"))
        .map(|(name, share)| Opponent { deck: SeriesDeck { name, ..SeriesDeck::default() }, share: double(share) })
        .collect();
    let made = player_series::plan(&opponents, int(input, "seeds"), int(input, "attempts"), "a made-up player");
    let Ok(plan) = made else { return json!({ "throws": true }) };
    let ways: [&Way; 5] =
        [&|_| (Some(1), Some(0)), &|_| (Some(0), Some(0)), &|_| (None, Some(0)), &|_| (Some(0), Some(1)), &|i| {
            ([Some(0), Some(1), None][i % 3], [Some(0), Some(0), Some(1), None][i % 4])
        }];
    let runs = ways.map(|w| {
        let one = |(i, d): (usize, &Deal)| {
            let (base, candidate) = w(i);
            Paired { deal: *d, base, candidate }
        };
        plan.deals.iter().enumerate().map(one).collect::<Vec<_>>()
    });
    let judged = |r: &[Paired]| verdict(player_series::judge(&plan, r).as_ref());
    let deals: Vec<String> = plan.deals.iter().map(|d| format!("{} {} {}", d.opponent, d.seed, d.opener)).collect();
    // Kotlin's own list has no second of a plan of no deal; every plan here has two.
    let all = &runs[0];
    let without = &all[1..];
    let stranger = Paired { deal: Deal { opponent: 0, seed: 99, opener: 0 }, base: Some(1), candidate: Some(0) };
    let none =
        [without.to_vec(), [all, &all[..1]].concat(), [without, &all[1..2]].concat(), [without, &[stranger]].concat()];
    json!({
        "deals": sha(&deals.join(";")),
        "count": plan.deals.len(),
        "bar": bits(plan.bar),
        "words": plan.words,
        "verdicts": runs.iter().map(|r| judged(r)).collect::<Vec<_>>(),
        "none": none.iter().map(|r| judged(r)).collect::<Vec<_>>(),
    })
}

fn bars(input: &Value) -> Value {
    let said: Vec<String> = list(input, "bars").iter().map(|b| train_gate::percent(double(b))).collect();
    json!({ "said": said, "spent": (-1..=12).map(|n| bits(train_gate::spend(n))).collect::<Vec<_>>() })
}

fn players(input: &Value) -> Result<Value, Thrown> {
    let field_of = [Opponent { deck: series_deck(field(input, "field")), share: 1.0 }];
    let mine = series_deck(field(input, "mine"));
    let own = hints(field(input, "lines"));
    let plan: Plan =
        player_series::plan(&field_of, 1, 1, "the search that reads your playbook's lines").expect("a field");
    let heard: Heard = Rc::default();
    let kit = kit();
    let rig = Rig { kit: &kit, is_extra: &is_extra, turns: match_series::TURNS };
    let made = |name: &'static str| {
        let heard = heard.clone();
        move |_: &Deck| -> Box<dyn DoorPlayer> {
            heard.borrow_mut().push(name.to_string());
            if name == "base" {
                Box::new(GreedyPlayer)
            } else {
                Box::new(Told { inner: Box::new(GreedyPlayer), heard: heard.clone() })
            }
        }
    };
    let (base, candidate, theirs) = (made("base"), made("candidate"), made("field"));
    let seats = Seats { base: &base, candidate: &candidate, field: &theirs };
    let (paired, judged) = player_series::run(&plan, &mine, &field_of, &rig, &seats, &own, &mut |dealt| {
        if let Some(p) = dealt {
            heard.borrow_mut().push(format!("dealt {}", p.deal.opener));
        }
        false
    })?;
    let told = heard.borrow().join("\n");
    let stopped = player_series::run(&plan, &mine, &field_of, &rig, &seats, &[], &mut |p| p.is_none())?;
    let one = |p: &Paired| format!("{} {} {} {}", p.deal.seed, p.deal.opener, or_null(p.base), or_null(p.candidate));
    Ok(json!({
        "paired": paired.iter().map(one).collect::<Vec<_>>(),
        "verdict": verdict(judged.as_ref()),
        "told": sha(&told),
        "stopped": format!("{} {}", stopped.0.len(), if stopped.1.is_some() { "judged" } else { "null" }),
    }))
}

fn kept(input: &Value) -> Value {
    let Some(text) = input.get("text").and_then(Value::as_str) else {
        return json!({
            "next": record::next(None, Some("p")),
            "after": record::write(&record::after(None, "d", "p", true, "w", 1)),
            "tried": record::write(&record::tried(None, "d", "p")),
            "path": record::path("d"),
        });
    };
    let r = record::read(Some(text));
    let offer = |r: &PlaybookSeriesRecord, p: Option<&str>| {
        let (may, why) = r.offer(p);
        let mut out = format!("({may}, {why}) {} ", r.used(p));
        match r.withdrawn(p) {
            Some((x, why)) => write!(out, "{} {why}", x.in_use).expect("writes"),
            None => out.push_str("null"),
        }
        out
    };
    let offers = [None, Some("print-a"), Some("print-b"), Some("p1"), Some(" ")]
        .map(|p| r.as_ref().map(|r| offer(r, p)).unwrap_or_default());
    let after = [("print-a", true), ("print-a", false), ("print-b", true)]
        .map(|(p, pass)| record::write(&record::after(r.as_ref(), "d2", p, pass, "words", 8)));
    json!({
        "again": r.as_ref().map(record::write),
        "verdict": r.as_ref().is_some_and(PlaybookSeriesRecord::has_verdict),
        "offers": Vec::from(offers),
        "off": r.as_ref().and_then(PlaybookSeriesRecord::off_by_the_rules).map(|r| record::write(&r)),
        "next": Vec::from([None, Some("print-a"), Some("print-b"), Some("p1")].map(|p| record::next(r.as_ref(), p))),
        "after": Vec::from(after),
        "tried": Vec::from(["print-a", "print-c"].map(|p| record::write(&record::tried(r.as_ref(), "d2", p)))),
    })
}

/// `match-series`.
pub fn match_series(input: &Value) -> Value {
    match text(input, "op") {
        "play" => or(play(input)),
        "seeds" => seeds(),
        "winner" => winners(input),
        "decks" => decks(input),
        "runner" => or(runner(input)),
        "counted" => or(stopped(input)),
        "read" => read(input),
        "safe" => {
            json!(words(input, "ids").iter().map(|id| i32::from(series_compare::safe_id(id))).collect::<Vec<_>>())
        }
        "plan" => planned(input),
        "bars" => bars(input),
        "players" => or(players(input)),
        _ => kept(input),
    }
}

// ---- search-lines ---------------------------------------------------------------------------------------------------

/// A move as Kotlin's data class says it.
fn move_text(m: &FxMove) -> String {
    match m {
        FxMove::Activate { uid, effect } => format!("Activate(uid={uid}, effect={effect})"),
        FxMove::NormalSummon { uid, set } => format!("NormalSummon(uid={uid}, set={set})"),
        FxMove::Procedure { uid, proc } => format!("Procedure(uid={uid}, proc={proc})"),
        FxMove::Phase(to) => format!("Phase(to={})", to.serial_name()),
        FxMove::Pass => "Pass".to_string(),
        FxMove::Resolve => "Resolve".to_string(),
    }
}

/// `search-lines`.
pub fn search_lines(input: &Value) -> Value {
    let hints = hints(field(input, "hints"));
    if text(input, "op") == "search" {
        let made: Rc<RefCell<Vec<String>>> = Rc::default();
        let (noted, done) = (made.clone(), made.clone());
        let search = SearchPlayer::new(
            Rc::new(|_: &Seen| Prior::Blank),
            Strength::Fast,
            Rc::new(move || !done.borrow().is_empty()),
            search_version::v0(),
            Box::new(move |d, _| {
                let all: Vec<String> = d.all.iter().map(|w| format!("{} {}", root(&w.root), w.worlds)).collect();
                let choice = or_null(d.choice.as_ref().map(|c| root(&c.root)));
                noted.borrow_mut().push(format!("{} {} {choice} {}", d.moves, d.complete, all.join(", ")));
            }),
        );
        let mut search = if field(input, "reads") == &json!(true) { search.reading_lines() } else { search };
        let kit = kit();
        let reaches = Reaches { lines: Box::new(move |_| hints.clone()), ..Reaches::default() };
        let catalog = Rc::new(kit.catalog.clone());
        let game = DuelGame::of(&DuelCodec::decode(text(input, "record")).expect("a duel")).expect("folds");
        let mut t = MatchTable::new(game, catalog, MatchRules::default(), reaches);
        t.begin_cue(0, Some(CueKind::Play));
        search.cue(&mut MatchDoor::new(&mut t, 0, CueKind::Play, kit));
        let made = made.borrow();
        return json!(made.iter().take(1).cloned().chain([made.len().to_string()]).collect::<Vec<_>>());
    }
    if text(input, "op") == "seen" {
        let kit = kit();
        let mut out = Vec::new();
        for r in list(input, "records") {
            let g = DuelGame::of(&DuelCodec::decode(r.as_str().expect("a record")).expect("a duel")).expect("folds");
            for seat in [0, 1] {
                let seen = Seen::with_lines(&g, seat, &kit, brief::SELF, &hints);
                out.push(seen.lines.iter().map(hint_text).collect::<Vec<_>>());
            }
        }
        return json!(out);
    }
    let facts = fx_ref::facts();
    let canonical: Canonical = Rc::new(move |c| facts.canonical(c));
    let (_, t): (_, FxTable) = fx_ref::full(7);
    let moves = fx_engine::moves(&t, 0);
    let hand = playbook_order::hand_of(&t, 0);
    let order = |p: &Rc<dyn MovePrior>, seat: i32, moves: &[FxMove]| {
        p.order(&t, seat, moves, 0).iter().map(move_text).collect::<Vec<_>>()
    };
    let of = playbook_order::of(&hints, 0, &canonical);
    let late = playbook_order::lines(&hints, 0, &canonical);
    let live = playbook_order::live(&hints, &hand, &*canonical);
    let mut out = Map::new();
    let mut put = |key: &str, v: Value| out.insert(key.to_string(), v);
    put("of", json!(order(&of, 0, &moves)));
    put("lines", json!(order(&late, 0, &moves)));
    put("at", json!(order(&late.clone().at(&t, 0), 0, &moves)));
    put("again", json!(order(&of.clone().at(&t, 0), 0, &moves)));
    put("theirs", json!(order(&late.at(&t, 1), 0, &moves)));
    put("asked", json!(order(&of, 1, &moves)));
    put("one", json!(order(&of, 0, &moves[..1])));
    put("live", json!(live.iter().map(|h| format!("{} {}", said(&h.needs), h.sure)).collect::<Vec<_>>()));
    put("bare", json!(playbook_order::live(&hints, &[], &*canonical).len()));
    put("hand", json!(hand));
    Value::Object(out)
}
