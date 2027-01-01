//! One moment out of each of an evening's duels, solved: what the app's search chooses there for whoever moved, seeing only what
//! that seat sees, and the best whole turn where it is its turn. Two commits' answers over one folder of logs say where a mend
//! has the search go another way.
//!
//! `NEUE_ROAD` names the folder (`cargo xtask duel-gate --logs <folder>`), `NEUE_ROAD_OUT` the file to write, a line a table, and
//! `NEUE_ROAD_PART=<k>/<n>` a part of them. With `NEUE_ROAD_BLANK` nothing is known of the other deck, as at a person's table.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use neue_core::duel::action::Place;
use neue_core::duel::ai::brief;
use neue_core::duel::effects::fx_engine::FxMove;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelRecord};
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::regret::{self, Ask};
use neue_core::duel::search::seen::Seen;
use neue_core::duel::search::turn_search::{Root, Settings, TurnStep};
use neue_core::duel::search::turn_solve;
use neue_core::duel::search::worlds::{Prior, Strategy};
use neue_core::duel::state::DuelState;

/// The search's effort unless `NEUE_ROAD_MOVES` and `NEUE_ROAD_WORLDS` say another: its fast strength.
const MOVES: i32 = 5_000;
const WORLDS: i32 = 8;

struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % n as u64).expect("small")
    }
}

/// A card by its number in the log, what it is, and where it is.
fn card(s: &DuelState, uid: i32) -> String {
    let code = s.card(uid).map_or(0, |c| c.code);
    let at = match s.place_of(uid) {
        Some(Place::Zone(z)) => format!("{:?}{}@{}", z.kind, z.index, z.seat),
        Some(Place::Pile(p)) => format!("{:?}@{}", p.kind, p.seat),
        _ => "?".to_string(),
    };
    format!("{code}:{at}")
}

fn mv(s: &DuelState, m: &FxMove) -> String {
    match m {
        FxMove::Activate { uid, effect } => format!("activate {} {}", card(s, *uid), effect.as_str()),
        FxMove::NormalSummon { uid, set } => format!("{} {}", if *set { "set" } else { "summon" }, card(s, *uid)),
        FxMove::Procedure { uid, proc } => format!("procedure {proc} {}", card(s, *uid)),
        other => format!("{other:?}"),
    }
}

fn root(s: &DuelState, r: &Root) -> String {
    match r {
        Root::Move(m) => mv(s, m),
        Root::End(sets) => format!("end, Set {:?}", sets.iter().map(|u| card(s, *u)).collect::<Vec<_>>()),
        Root::Attack { attacker, target } => {
            format!("attack {} at {}", card(s, *attacker), target.map_or("direct".to_string(), |t| card(s, t)))
        }
        other => format!("{other:?}"),
    }
}

fn step(s: &DuelState, t: &TurnStep) -> String {
    match t {
        TurnStep::Move { mv: m, answers, .. } => format!("{} {answers:?}", mv(s, m)),
        other => format!("{other:?}"),
    }
}

/// The moments somebody chose at: the first entry of each move of a seat's own.
fn moments(r: &DuelRecord) -> Vec<(usize, i32)> {
    let mut last = None;
    let mut out = Vec::new();
    for (i, e) in r.entries.iter().enumerate() {
        let Some(seat) = e.seat else { continue };
        if last != Some(e.group) && !e.action.social() {
            out.push((i, seat));
        }
        last = Some(e.group);
    }
    out
}

#[test]
fn an_evening_s_tables_solved() {
    let (Some(folder), Some(to)) = (std::env::var_os("NEUE_ROAD"), std::env::var_os("NEUE_ROAD_OUT")) else { return };
    let part = std::env::var("NEUE_ROAD_PART").unwrap_or_else(|_| "0/1".into());
    let (k, of) = part.split_once('/').expect("k/n");
    let (k, of): (u64, u64) = (k.parse().expect("k"), of.parse().expect("n"));
    let mut logs: Vec<(u64, PathBuf)> = fs::read_dir(folder)
        .expect("a folder")
        .map(|f| f.expect("a file").path())
        .filter_map(|p| Some((p.file_stem()?.to_str()?.parse().ok()?, p)))
        .filter(|(n, _)| n % of == k)
        .collect();
    logs.sort();
    let blank = std::env::var_os("NEUE_ROAD_BLANK").is_some();
    let of = |name: &str, or: i32| std::env::var(name).ok().map_or(or, |v| v.parse().expect("a number"));
    let (moves, worlds) = (of("NEUE_ROAD_MOVES", MOVES), of("NEUE_ROAD_WORLDS", WORLDS));
    let kit = bench::kit();
    let mut out = String::new();
    for (n, path) in logs {
        let whole = DuelCodec::decode(&fs::read_to_string(path).expect("a log")).expect("a duel");
        let all = moments(&whole);
        let mut dice = Dice(n * 7_919 + 3);
        let (at, seat) = all[dice.below(all.len())];
        let cut = DuelRecord {
            entries: whole.entries[..at].to_vec(),
            cursor: i32::try_from(at).expect("short"),
            ..whole.clone()
        };
        let game = DuelGame::of(&cut).expect("the duel opens");
        let s = &game.state;
        let seen = Seen::of(&game, seat, &kit, brief::SELF);
        let field = game.header.seats.iter().map(|d| Strategy { share: 0.5, lists: vec![d.main.clone()] }).collect();
        let prior = if blank { Prior::Blank } else { Prior::Field(field) };
        let d = regret::decide(&seen, &prior, &kit, &Ask::new(worlds, moves));
        let mut ways: Vec<String> =
            d.all.iter().map(|w| format!("{} r{:.4} m{:.4}", root(s, &w.root), w.regret, w.mean)).collect();
        ways.sort();
        let chosen = d.choice.as_ref().map_or("nothing".to_string(), |w| root(s, &w.root));
        let settings = Settings { budget: moves, ..Settings::default() };
        let turn = turn_solve::solve(&game, seat, &kit, brief::FULL, settings, None).map_or("-".to_string(), |t| {
            let steps: Vec<String> = t.result.steps.iter().map(|x| step(s, x)).collect();
            format!("{:.4} {} {}", t.result.value, t.result.complete, steps.join("; "))
        });
        let about = format!("turn {} {:?} chain {} active {}", s.turn, s.phase, s.chain.len(), s.active);
        writeln!(out, "{n}|{at}|{seat}|{about}|{chosen}|{}|{}|{turn}", d.complete, ways.join(" ;; ")).expect("text");
    }
    fs::write(to, out).expect("written");
}
