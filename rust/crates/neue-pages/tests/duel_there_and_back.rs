//! What another version of the app keeps under `duel/`, gone on with as a person goes on with it: each duel opened as the one left in
//! play, played on, taken back and closed; each replay given a note, a step cut, a move put into its past and a *what if*; a
//! ruling, a combo and a result added beside the old ones. What comes of it is laid in another folder, for the other version to open.
//!
//! `NEUE_THERE` names the folder `tools/rewrite/long-ago.py` filled and `NEUE_BACK` the one to fill, in the same shape.

use neue_pages_common as common;

use std::fs;
use std::path::{Path, PathBuf};

use common::table::Table;
use neue_core::duel::action::DuelAction;
use neue_core::duel::ai::combo_recorder::{self, Reader};
use neue_core::duel::ai::combos::{Combo, ComboBook};
use neue_core::duel::log::{DuelCodec, DuelGame, DuelRecord, DuelTimeline};
use neue_core::duel::record::duel_results;
use neue_core::duel::state::DuelState;
use neue_core::duel::verbs::DuelVerb;
use neue_core::kotlinx;
use neue_pages::builder::Form;
use neue_pages::pages::duel::duels::{Aim, Duels};
use neue_pages::shell::App;
use serde_json::json;

const STEPS: usize = 45;

/// The dice of the made-up players.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % n as u64).expect("small")
    }

    fn of<T: Clone>(&mut self, all: &[T]) -> Option<T> {
        (!all.is_empty()).then(|| all[self.below(all.len())].clone())
    }
}

fn copied(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a folder");
    for f in fs::read_dir(from).expect("a folder").map(|f| f.expect("a file")) {
        let at = to.join(f.file_name());
        if f.path().is_dir() {
            copied(&f.path(), &at);
        } else {
            fs::copy(f.path(), at).expect("copied");
        }
    }
}

/// The cards `tools/rewrite/long-ago/LongAgoTest.kt` deals from, beside the table's own.
fn pool() -> serde_json::Value {
    let mut cards = serde_json::Map::new();
    for n in 1..60 {
        let kind = ["MONSTER", "MONSTER", "SPELL", "MONSTER", "TRAP", "FIELD_SPELL", "MONSTER"][(900_000_000 + n) % 7];
        let card = json!({"name": format!("Example Card {n}"), "kind": kind, "pendulum": n % 11 == 0, "atk": n * 50, "def": 500});
        cards.insert((900_000_000 + n).to_string(), card);
    }
    for n in 1..30 {
        let card =
            json!({"name": format!("Example Boss {n}"), "kind": "EXTRA_MONSTER", "link": n % 5 == 0, "atk": 2500});
        cards.insert((900_000_900 + n).to_string(), card);
    }
    json!({ "catalog": cards, "header": r#"{"id":"none","seed":1,"seats":[{"name":"Aster"},{"name":"Birch"}]}"# })
}

/// A move of any kind there is, sense or none: the table refuses what cannot be.
fn any_move(s: &DuelState, d: &mut Dice) -> DuelAction {
    let all: Vec<i32> = s.cards.uids().to_vec();
    let (uid, other) = (d.of(&all).unwrap_or(1), d.of(&all).unwrap_or(1));
    let seat = d.below(2);
    let of = |i: usize| s.seat(i32::try_from(i).expect("a seat")).expect("a seat");
    let hand = d.of(&of(seat).hand).unwrap_or(uid);
    let field = d.of(&s.on_field()).unwrap_or(uid);
    let index = d.below(5);
    let kind = d.of(&["MONSTER", "SPELL", "MONSTER", "FIELD", "EMZ"]).expect("a kind");
    let zone = json!({"t": "zone", "seat": seat, "kind": kind, "index": index});
    let pile = d.of(&["HAND", "DECK", "EXTRA", "GY", "BANISHED"]).expect("a pile");
    let at = d.of(&[json!(null), json!(0), json!(-1), json!(2)]).expect("a place");
    let pile = json!({"t": "pile", "seat": seat, "kind": pile, "at": at});
    let pos = d.of(&["FACE_UP_ATK", "FACE_UP_DEF", "FACE_DOWN_DEF", "FACE_DOWN_ATK"]).expect("a position");
    let phase = d.of(&["DRAW", "STANDBY", "MAIN1", "BATTLE", "MAIN2", "END"]).expect("a phase");
    let hundred = 100 * d.below(9);
    let side = |mine: bool| {
        s.on_field().into_iter().filter(move |u| s.card(*u).is_some_and(|c| (c.controller == s.active) == mine))
    };
    let (mine, theirs) =
        (d.of(&side(true).collect::<Vec<_>>()).unwrap_or(field), d.of(&side(false).collect::<Vec<_>>()));
    let battle = s.phase.label() == "Battle";
    let made = match d.below(54) {
        0 | 1 => json!({"t": "phase", "phase": phase}),
        2 | 3 => json!({"t": "end"}),
        4 | 5 => json!({"t": "draw", "seat": seat, "n": 1}),
        6 => json!({"t": "shuffle", "seat": seat, "pile": "DECK"}),
        7 | 8 => json!({"t": "move", "uid": hand, "to": zone, "pos": pos}),
        9 => json!({"t": "move", "uid": uid, "to": pile}),
        10 => json!({"t": "move", "uid": uid, "to": {"t": "under", "host": field}}),
        11 => json!({"t": "move", "uid": hand, "to": zone, "pos": "FACE_UP_ATK", "how": "special", "over": true}),
        12 => json!({"t": "token", "seat": seat, "to": zone, "name": "Example Token", "atk": hundred, "def": 500}),
        13 => json!({"t": "counter", "uid": field, "delta": 1, "kind": "Spell"}),
        14 => json!({"t": "lp", "seat": seat, "delta": -i32::try_from(hundred).expect("small")}),
        15 => json!({"t": "lp", "seat": seat, "set": 4000 + hundred}),
        16 | 17 => json!({"t": "chain", "seat": seat, "uid": field, "note": "a line", "targets": [uid]}),
        18 | 19 => json!({"t": "resolve"}),
        20 => json!({"t": "target", "seat": seat, "from": field, "to": [uid, other]}),
        21 => json!({"t": "reveal", "seat": seat, "uids": [hand], "to": 1 - seat}),
        22 => json!({"t": "coin", "seat": seat}),
        23 => json!({"t": "dice", "seat": seat}),
        24 => json!({"t": "chat", "seat": seat, "text": "é “well” 日本"}),
        25 => json!({"t": "ping", "seat": seat, "kind": "look", "uid": field}),
        26 => json!({"t": "thinking", "seat": seat}),
        27 => json!({"t": "note", "text": "a note", "seat": 0}),
        28 => json!({"t": "propose", "seat": 1 - s.active, "phase": phase}),
        29 => json!({"t": "decline", "seat": seat}),
        30 => json!({"t": "lock", "seat": seat, "text": "Example Bosses only", "until": "turn"}),
        31 => json!({"t": "unlock", "id": 1}),
        32 | 33 => json!({"t": "attack", "seat": s.active, "attacker": field, "target": other}),
        34 => json!({"t": "negate", "seat": seat, "link": 1}),
        35 => json!({"t": "keep", "uid": field}),
        36 => json!({"t": "stow", "seat": seat}),
        37 => json!({"t": "clear"}),
        38 => json!({"t": "answer", "seat": seat, "respond": false}),
        40..=44 if !battle => json!({"t": "phase", "phase": "BATTLE"}),
        40..=44 => json!({"t": "attack", "seat": s.active, "attacker": mine, "target": theirs}),
        45 => json!({"t": "ping", "seat": seat, "kind": "think", "place": zone}),
        46 => json!({"t": "stow", "seat": seat, "coin": true}),
        47 => {
            json!({"t": "pick", "seat": seat, "to": {"t": "pile", "seat": seat, "kind": "BANISHED"}, "among": [uid, other],
            "n": 2, "pos": "FACE_DOWN_DEF", "how": "banish"})
        }
        48 => json!({"t": "propose", "seat": 1 - s.active, "end": true}),
        49 => json!({"t": "thinking", "seat": seat, "on": false}),
        50 => json!({"t": "token", "seat": seat, "to": zone, "pos": "FACE_UP_ATK", "code": 900_000_099}),
        51 => json!({"t": "target", "seat": seat, "from": field, "to": [uid], "on": false}),
        52 => json!({"t": "chain", "seat": seat}),
        _ => json!({"t": "move", "uid": field, "to": pile, "how": "tribute"}),
    };
    let text = made.to_string();
    kotlinx::decode::<DuelAction>(&text, &DuelCodec::JSON).unwrap_or_else(|_| panic!("no move: {text}"))
}

fn plays_on(d: &mut Duels, app: &mut App, dice: &mut Dice) -> usize {
    let verbs: Vec<DuelVerb> = DuelVerb::ENTRIES.iter().copied().filter(|v| *v != DuelVerb::Shortcut).collect();
    let mut made = 0;
    for _ in 0..STEPS {
        let s = d.game.as_ref().expect("a duel").state.clone();
        if dice.below(10) == 0 {
            d.undo(app);
            if dice.below(2) == 0 {
                d.redo(app);
            }
            continue;
        }
        let seat = if dice.below(5) == 0 { 1 - s.active } else { s.active };
        let held = s.seat(seat).expect("a seat").hand.clone();
        made += usize::from(if dice.below(5) < 3 {
            let from = [held.to_vec(), s.on_field()].concat();
            let (Some(uid), Some(verb)) = (dice.of(&from), dice.of(&verbs)) else { continue };
            d.verb(app, uid, verb, Aim { seat: Some(seat), ..Aim::default() })
        } else {
            d.act(app, &[any_move(&s, dice)], Some(seat))
        });
    }
    made
}

fn table_of(g: &DuelGame) -> String {
    kotlinx::encode(&*g.state, &DuelCodec::JSON).expect("a table is written")
}

fn read(at: &Path) -> DuelRecord {
    DuelCodec::decode(&fs::read_to_string(at).expect("a file")).unwrap_or_else(|| panic!("{} is read", at.display()))
}

/// The home as a person's own, the app closed and opened over it.
struct Home {
    t: Table,
    duel: PathBuf,
}

impl Home {
    fn over(kept: &Path) -> Self {
        let mut t = Table::of_the_lanes(Form::Desk, (1920, 1080), 1.0, &pool());
        let duel = t.window.dir.path().join("data/duel");
        assert!(t.duels(|d, _| d.close()), "what the table had is kept");
        fs::remove_dir_all(&duel).expect("emptied");
        copied(kept, &duel);
        let mut home = Self { t, duel };
        home.again();
        home
    }

    fn again(&mut self) {
        let cards = self.t.window.hands.app.builder.cards.clone();
        self.t.opened_again();
        self.t.window.hands.app.builder.cards = cards;
        self.t.window.hands.app.update_settings(|s| s.duel.auto_draw = false);
        let said = self.t.window.said();
        assert!(!said.iter().any(|w| w.contains("could not be read") || w.contains("set aside")), "{said:?}");
    }

    /// The duel `name` as the one left in play: opened as it was, played on, and opened again as it then is.
    fn goes_on(&mut self, name: &str, dice: &mut Dice) -> usize {
        let was = read(&self.duel.join("replays").join(name));
        fs::copy(self.duel.join("replays").join(name), self.duel.join("current.json")).expect("copied");
        self.again();
        let g = self.t.duel().game.clone().expect("the duel left in play stands on the table");
        assert_eq!((&g.entries, g.cursor), (&was.entries, usize::try_from(was.cursor).expect("a place")), "{name}");
        // A table between two devices that was left stays as it was; its moves go on as a *what if* of its replay.
        if self.t.duel().left() {
            let (id, at) = (name.trim_end_matches(".json"), g.cursor);
            self.t.duels(|d, app| {
                assert!(d.open_replay(id, Some(at)), "{id} is opened");
                d.branch(app);
            });
            let g = self.t.duel().game.as_ref().expect("a duel");
            assert_eq!(g.entries, was.entries[..at], "{name} from its replay");
        }
        let made = self.t.duels(|d, app| plays_on(d, app, dice));
        // One in three is given up, so a result is kept of it.
        if dice.below(3) == 0 {
            let gives_up = kotlinx::decode(r#"{"t":"concede","seat":1}"#, &DuelCodec::JSON).expect("a move");
            self.t.duels(|d, app| d.act(app, &[gives_up], Some(1)));
        }
        assert!(self.t.duels(|d, _| d.close()), "{name} is kept");
        let left = self.t.duel().game.clone().expect("a duel");
        self.again();
        let found = self.t.duel().game.as_ref().expect("a duel");
        assert_eq!((&found.entries, found.cursor), (&left.entries, left.cursor), "{name} as it was left");
        assert_eq!(table_of(found), table_of(&left), "{name}'s table as it was left");
        made
    }

    /// The replay `name` worked on as the library lets a person, and found again as it was left.
    fn is_edited(&mut self, name: &str, dice: &mut Dice) {
        let id = name.trim_end_matches(".json");
        assert!(self.t.duels(|d, _| d.open_replay(id, None)), "{id} is opened");
        let steps = self.t.duel().replay.as_ref().expect("a replay").record.entries.len();
        for turn in 0..3 {
            let at = 14 + dice.below(steps - 18);
            self.t.duels(|d, app| {
                d.seek(at);
                match turn {
                    0 => d.annotate("what I should have done: “wait” 日本"),
                    1 => d.delete_step(),
                    _ => {
                        let s = d.state().cloned().expect("a table");
                        let _ = d.act(app, &[any_move(&s, dice)], Some(0));
                    }
                }
            });
        }
        let left = self.t.duel().replay.as_ref().expect("a replay").record.clone();
        let kept = read(&self.duel.join("replays").join(name));
        assert_eq!(kept.entries, left.entries, "{id} is kept as it stands");
        self.t.duels(|d, _| d.close_replay());
    }

    /// *What if*, from the middle of a replay, played on and kept as a replay of its own.
    fn what_if(&mut self, name: &str, dice: &mut Dice) {
        let id = name.trim_end_matches(".json");
        let before = self.names().len();
        self.t.duels(|d, app| {
            assert!(d.open_replay(id, Some(30)), "{id} is opened");
            d.branch(app);
            plays_on(d, app, dice);
            assert!(d.save_replay(app, "What if"), "{:?}", d.problem);
            d.close()
        });
        assert!(self.names().len() > before, "{id}'s what if is kept");
    }

    fn names(&self) -> Vec<String> {
        let files = fs::read_dir(self.duel.join("replays")).expect("replays");
        let mut names: Vec<String> =
            files.map(|f| f.expect("a file").file_name().into_string().expect("a name")).collect();
        names.sort();
        names
    }

    /// A combo of the first moves of a replay added to a deck's book, and the book's oldest played out.
    fn combos(&mut self, name: &str) {
        let r = read(&self.duel.join("replays").join(name));
        let from = r.entries.iter().position(|e| e.seat.is_some()).unwrap_or(0);
        let start = DuelTimeline::new(r.header.clone(), r.entries.clone())
            .at(i32::try_from(from).expect("a short log"))
            .expect("the log folds")
            .0;
        let span: Vec<_> = r.entries[from..].iter().filter(|e| e.seat == Some(0)).take(12).cloned().collect();
        let steps = self.t.duels(|d, app| {
            let reader = Reader { catalog: &d.pool(app), seat: None, secret: 0 };
            combo_recorder::steps(&start, &span, reader).expect("the line reads")
        });
        let file = self.duel.join("combos/d0.json");
        let mut book = ComboBook::decode(&fs::read_to_string(&file).unwrap_or_default());
        let old = book.combos.first().cloned();
        book.combos.push(Combo {
            id: format!("c{}", book.combos.len() + 90),
            name: "Later".into(),
            steps,
            ..old.clone().expect("a combo")
        });
        fs::write(&file, book.encode()).expect("written");
        self.again();
        self.t.duels(|d, app| d.play_out(app, &old.expect("a combo"), 0, 0));
    }
}

#[test]
fn what_another_version_kept_is_gone_on_with_and_laid_out_for_it() {
    let (Some(there), Some(back)) = (std::env::var_os("NEUE_THERE"), std::env::var_os("NEUE_BACK")) else { return };
    let (there, back) = (PathBuf::from(there), PathBuf::from(back));
    let mut dice = Dice(there.file_name().map_or(7, |n| n.len() as u64) + 0x5eed);
    let mut home = Home::over(&there.join("kept/duel"));
    let names = home.names();
    fs::create_dir_all(back.join("kept")).expect("a folder");
    let mut made = 0;
    for name in names.iter().filter(|n| n.starts_with('d')) {
        made += home.goes_on(name, &mut dice);
        let n = name.trim_start_matches('d').trim_end_matches(".json");
        fs::copy(home.duel.join("current.json"), back.join(format!("{n}.duel"))).expect("copied");
        fs::copy(there.join(format!("{n}.combo")), back.join(format!("{n}.combo"))).expect("copied");
        home.is_edited(name, &mut dice);
    }
    for name in names.iter().filter(|n| n.starts_with('d')).step_by(7) {
        home.what_if(name, &mut dice);
    }
    home.combos(&names[0]);
    let rulings = home.t.duel().rulings.rulings.len();
    home.t
        .duels(|d, _| d.keep_ruling(Some(900_000_003), Some("Example Card 3".into()), "agreed “later”").expect("kept"));
    home.again();
    assert_eq!(home.t.duel().rulings.rulings.len(), rulings + 1);
    // Every result there reads, the old ones and those of the duels given up here.
    let results = fs::read_dir(home.duel.join("records")).expect("results").map(|f| f.expect("a file").path());
    let results: Vec<PathBuf> = results.collect();
    for f in &results {
        assert!(duel_results::decode(&fs::read_to_string(f).expect("read")).is_some(), "{} is read", f.display());
    }
    assert!(home.t.duels(|d, _| d.close()));
    copied(&home.duel, &back.join("kept/duel"));
    println!("{} duels, {made} moves made, {} replays, {} results", names.len(), home.names().len(), results.len());
}
