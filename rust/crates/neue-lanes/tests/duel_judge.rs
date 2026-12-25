//! The judge of whole duels (`duel_evening::judge`): a duel played right breaks no rule, and each rule broken in its log by hand is
//! said to be.

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::effects::card_script::{FxTag, Kind, Opt};
use neue_core::duel::effects::fx_ref;
use neue_core::duel::log::{DuelCodec, DuelEntry, DuelGame, DuelRecord};
use neue_core::duel::record::hand_count::HandCount;
use neue_core::duel::replay::replays;
use neue_core::duel::search::ladder::bench;
use neue_core::duel::state::SEAT_UIDS;
use neue_lanes::duel_evening::judge::judged;
use neue_lanes::duel_evening::typed;

fn int(n: usize) -> i32 {
    i32::try_from(n).expect("a small number")
}

struct Log {
    record: DuelRecord,
    floor: usize,
}

impl Log {
    fn at(&self, what: impl Fn(&DuelEntry) -> bool) -> usize {
        self.record.entries.iter().position(what).expect("in the log")
    }

    /// What is said of the log once `alter` has had it.
    fn found(&self, alter: impl FnOnce(&mut Vec<DuelEntry>)) -> Vec<String> {
        let mut record = self.record.clone();
        alter(&mut record.entries);
        for (i, e) in record.entries.iter_mut().enumerate() {
            e.i = int(i);
        }
        judged(&record, self.floor, &bench::kit())
    }

    /// The same with the entry at `k` there twice.
    fn twice(&self, k: usize) -> Vec<String> {
        self.found(|e| e.insert(k, self.record.entries[k].clone()))
    }
}

fn how(e: &DuelEntry, word: &str) -> bool {
    matches!(&e.action, DuelAction::Move(m) if m.how.as_ref().is_some_and(|h| *h == word))
}

fn part(e: &DuelEntry, part: &str) -> bool {
    e.fx.as_ref().is_some_and(|t| t.part == part)
}

fn says(words: &str, all: &[String]) {
    assert!(all.iter().any(|f| f.contains(words)), "{words}: {all:?}");
}

/// `judged.json`: duel 14 of the evening, as Kotlin and Rust both play it.
fn log() -> Log {
    let record = DuelCodec::decode(include_str!("../src/duel_evening/judged.json")).expect("a duel's log");
    let floor = DuelGame::of(&record).expect("a table that stands").floor;
    Log { record, floor }
}

#[test]
fn a_duel_played_right_breaks_no_rule() {
    assert_eq!(log().found(|_| {}), Vec::<String>::new());
}

/// Each rule, broken in the log by hand, is said to be: no engine is there to ask.
#[test]
fn a_log_that_breaks_a_rule_is_known_by_itself() {
    let log = log();
    let entries = &log.record.entries;
    let draws = |e: &DuelEntry| matches!(e.action, DuelAction::Draw(_));
    says("2 drawn for the turn", &log.twice(log.at(|e| draws(e) && e.fx.is_none() && e.i > int(log.floor))));
    says("its text says", &log.twice(log.at(|e| draws(e) && part(e, FxTag::RESOLVE))));
    let damage = log.at(|e| matches!(e.action, DuelAction::Lp(_)) && e.fx.is_none());
    says("'s attack comes to", &log.twice(damage));
    // What the same battle asks for, and one step of it never made.
    says("'s battle is left with", &log.found(|e| drop(e.remove(destroyed(&log)))));
    says("attacks twice", &log.twice(log.at(|e| matches!(e.action, DuelAction::Attack(_)))));
    let battle = |e: &DuelEntry| matches!(&e.action, DuelAction::Phase(p) if p.phase == DuelPhase::Battle);
    says("Battle after Battle", &log.twice(log.at(battle)));
    let tribute = log.at(|e| how(e, "tribute") && part(e, FxTag::RULE));
    says("Tributes and not", &log.found(|e| drop(e.remove(tribute))));
    // Another monster of the same hand after the turn's own.
    let normal = log.at(|e| how(e, "normal"));
    let table = replays::timeline(&log.record).at(int(normal + 1)).expect("a table that stands").0;
    let DuelAction::Move(summon) = &entries[normal].action else { panic!("a move") };
    let hand = &table.seat(table.active).expect("a seat").hand;
    let kit = bench::kit();
    let monster = |u: &&i32| kit.facts.get(table.card(**u).expect("a card").code).is_some_and(|f| f.monster());
    let again =
        DuelAction::Move(action::Move { uid: *hand.iter().find(monster).expect("a monster"), ..summon.clone() });
    let second = DuelEntry { action: again, ..entries[normal].clone() };
    says("is Normal Summon 2 of 1", &log.found(|e| e.insert(normal + 1, second)));
    // A card played before the turn is its player's.
    let played = log.at(|e| part(e, FxTag::ACTIVATE));
    let end = entries[log.at(|e| e.action == DuelAction::EndTurn)].clone();
    says("on the other's turn", &log.found(|e| e.insert(played, end)));
}

/// A step of a battle that asks for two: a monster destroyed, beside the damage.
fn destroyed(log: &Log) -> usize {
    let e = &log.record.entries;
    let by_hand = |k: usize| e[k].fx.is_none() && e[k].by.is_some();
    let sent = |k: usize| how(&e[k], "send") && by_hand(k);
    let hurt = |k: usize| matches!(e[k].action, DuelAction::Lp(_)) && by_hand(k);
    (1..e.len() - 1).find(|k| sent(*k) && (hurt(k - 1) || hurt(k + 1))).expect("a battle of two steps")
}

/// A Normal Trap has Spell Speed 2, and none answers a Counter Trap with it.
#[test]
fn a_trap_in_answer_to_a_counter_trap_is_known() {
    let mut log = log();
    let kit = bench::kit();
    let of = |name: &str| fx_ref::cards().iter().find(|c| c.name == name).expect("a card").id.0;
    let used = log.at(|e| matches!(e.action, DuelAction::ChainAdd(_)) && part(e, FxTag::ACTIVATE));
    let first = log.record.entries[used].clone();
    let one = first.fx.as_ref().expect("tagged").uid;
    let two = if one == 1 { 2 } else { 1 };
    let mut link = |uid: i32, code: i32| {
        let seat = usize::from(uid > SEAT_UIDS);
        let at = usize::try_from((uid - 1) % SEAT_UIDS).expect("a place");
        log.record.header.seats[seat].main[at] = code;
        let script = kit.book.script(code).expect("a script");
        let effect = script.effects.iter().find(|e| e.kind == Kind::Activation).expect("an activation").id.clone();
        let mut e = first.clone();
        e.action = DuelAction::ChainAdd(action::ChainAdd { uid: Some(uid), ..chain(&first) });
        e.fx = e.fx.map(|t| FxTag { uid, effect: effect.clone(), ..t });
        e
    };
    let (counter, trap) = (link(one, of("Example Denial")), link(two, of("Example Snare")));
    let found = log.found(|e| drop(e.splice(used..=used, [counter, trap])));
    says("Spell Speed 2, in answer to a faster link", &found);
}

fn chain(e: &DuelEntry) -> action::ChainAdd {
    let DuelAction::ChainAdd(c) = &e.action else { panic!("a link") };
    c.clone()
}

/// An effect that is once a turn, its activation and its resolution there a second time.
#[test]
fn an_effect_used_twice_in_a_turn_is_known() {
    let log = log();
    let entries = &log.record.entries;
    let kit = bench::kit();
    let codes = |uid: i32| log_code(&log, uid);
    let once = log.at(|e| {
        let of = |t: &FxTag| kit.book.effect(kit.book.canonical(codes(t.uid)), &t.effect).cloned();
        matches!(e.action, DuelAction::ChainAdd(_))
            && e.fx.as_ref().and_then(of).is_some_and(|x| matches!(x.opt, Some(Opt::ByName(_))))
    });
    let done = once + entries[once..].iter().position(|e| e.action == DuelAction::ChainResolve).expect("resolved");
    let again: Vec<DuelEntry> = entries[once..=done].to_vec();
    let after = done + 1;
    says("2 times this turn and 1 allowed", &log.found(|e| drop(e.splice(after..after, again))));
}

fn log_code(log: &Log, uid: i32) -> i32 {
    let end = int(log.record.entries.len());
    let table = replays::timeline(&log.record).at(end).expect("a table that stands").0;
    table.card(uid).map_or(0, |c| c.code)
}

/// What a match's record counts of its typed moves (B1068), beside what the judge finds in its log. The record reads no card's
/// text, so it also counts a monster that by its text asks for no Tributes; and it gives a turn's one Normal Summon to the
/// turn's player alone, where the judge gives it to whoever came first.
#[test]
fn a_records_count_misses_nothing_the_judge_finds() {
    let mut all = HandCount::default();
    for n in 1..=4 {
        let (_, broken, counted) = typed::judged(n);
        let of = |words: &str| int(broken.iter().filter(|b| b.contains(words)).count());
        assert_eq!(counted.attacks, of("attacks twice"), "match {n}");
        assert!(counted.tributes >= of("Tributes and not"), "match {n}: {counted:?} {broken:#?}");
        assert!(counted.normals >= of("is Normal Summon"), "match {n}: {counted:?} {broken:#?}");
        all = all.and(&counted);
    }
    assert!(all.normals > 0 && all.tributes > 0 && all.attacks > 0, "{all:?}");
}
