//! What a duel's log says of the game's rules, by the log alone: the moves as they stand in it, the table they fold to, and what
//! each card's text allows, never what the engine makes of it. Kotlin's prints tell that two apps differ; this tells that a duel
//! was played wrong, and still does when there is no Kotlin.
//!
//! One Normal Summon or Set a turn, and one more for each grant; a monster's Tributes by its Level; an effect once a turn used
//! once; no Spell Speed 1 on the other's turn, outside a Main Phase or in answer to a chain, and no Spell Speed under the
//! link's it answers; a Trap or a Quick-Play not on the turn it was Set; an effect used where the card is; one attack a monster,
//! and what it comes to by the ATK and DEF printed; a card for the turn, and what an effect draws by its text; the phases in their order.

use std::collections::{BTreeMap, BTreeSet};

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction, Place};
use neue_core::duel::effects::card_script::{Cond, Effect, FxTag, Kind, Op, Opt, Proc, Rel, Step, Where};
use neue_core::duel::effects::fx_facts::FxCard;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::log::{DuelEntry, DuelRecord};
use neue_core::duel::replay::replays;
use neue_core::duel::state::{DuelState, PileKind, ZoneKind};

use super::int;

/// A link of the chain, as the log put it there.
struct Link {
    uid: i32,
    speed: i32,
    trigger: bool,
    /// The use it counted, given back if its activation is negated; none where a negated one counts.
    refund: Option<String>,
    /// How many cards its effect draws, by its text; none where no text is known.
    draws: Option<(i32, i32)>,
    drawn: i32,
    negated: bool,
}

impl Link {
    /// A link of which no text is known.
    const fn untold(uid: i32) -> Self {
        Self { uid, speed: 1, trigger: false, refund: None, draws: None, drawn: 0, negated: false }
    }
}

/// What one turn has seen.
#[derive(Default)]
struct Turn {
    normals: i32,
    grants: i32,
    uses: BTreeMap<String, i32>,
    attacked: BTreeSet<(i32, i32)>,
    set: BTreeSet<i32>,
    drew: i32,
    /// The cards whose effects were negated.
    quiet: BTreeSet<i32>,
}

struct Judge<'a> {
    kit: &'a GoldfishKit,
    entries: &'a [DuelEntry],
    turn: Turn,
    chain: Vec<Link>,
    /// How often each card has come to another place: a new card once it has.
    lives: BTreeMap<i32, i32>,
    /// The attack declared last, and what of it is still owed once it is being settled.
    attack: Option<action::Attack>,
    owed: Option<Vec<DuelAction>>,
    /// Where the move under way began.
    began: usize,
    faults: Vec<String>,
}

/// What a fault begins with when the move was typed at the table and not made by the engine, which would have refused it.
pub const BY_HAND: &str = "typed, ";

const MAIN: [DuelPhase; 2] = [DuelPhase::Main1, DuelPhase::Main2];

fn seat_of(rel: Rel, seat: i32, active: i32) -> bool {
    match rel {
        Rel::You => active == seat,
        Rel::Them => active != seat,
        Rel::Any => true,
    }
}

/// The fewest and the most cards these steps draw for the one who uses them.
fn draws(steps: &[Step]) -> (i32, i32) {
    let add = |(a, b): (i32, i32), (c, d): (i32, i32)| (a + c, b + d);
    let either = |all: Vec<(i32, i32)>| {
        let least = all.iter().map(|d| d.0).min().unwrap_or(0);
        (least, all.iter().map(|d| d.1).max().unwrap_or(0))
    };
    steps.iter().fold((0, 0), |so_far, step| {
        let more = match &step.op {
            Op::Draw(d) => (d.n, d.n),
            Op::Choose(c) => either(c.options.iter().map(|o| draws(o)).collect()),
            Op::If(i) => either(vec![draws(&i.then), draws(&i.otherwise)]),
            _ => (0, 0),
        };
        add(so_far, more)
    })
}

fn grants(steps: &[Step]) -> i32 {
    int(steps.iter().filter(|s| matches!(s.op, Op::NormalSummonAgain(_))).count())
}

fn place_words(place: Option<&Place>) -> Option<Where> {
    Some(match place? {
        Place::Zone(z) => match z.kind {
            ZoneKind::Monster | ZoneKind::Emz => Where::MonsterZone,
            ZoneKind::Spell => Where::SpellZone,
            ZoneKind::Field => Where::FieldZone,
        },
        Place::Pile(p) => match p.kind {
            PileKind::Hand => Where::Hand,
            PileKind::Deck => Where::Deck,
            PileKind::Extra => Where::Extra,
            PileKind::Gy => Where::Gy,
            PileKind::Banished => Where::Banished,
        },
        _ => return None,
    })
}

fn spell_speed(effect: &Effect, card: Option<&FxCard>) -> i32 {
    let sub = |word: &str| card.is_some_and(|c| c.is_spell_sub(word));
    match effect.kind {
        Kind::Quick => 2,
        Kind::Activation if sub("Counter") => 3,
        Kind::Activation if sub("Quick-Play") => 2,
        // A Trap's kinds are Normal, Continuous and Counter, and a Spell has the first two as well.
        Kind::Activation if card.is_some_and(|c| c.type_ == trap()) => 2,
        _ => 1,
    }
}

const fn trap() -> neue_core::duel::effects::card_script::CardType {
    neue_core::duel::effects::card_script::CardType::Trap
}

impl Judge<'_> {
    fn fault(&mut self, k: usize, s: &DuelState, words: &str) {
        self.faults.push(format!("rule: turn {} entry {k}: {words}", s.turn));
    }

    fn code(&self, s: &DuelState, uid: i32) -> i32 {
        s.card(uid).map_or(0, |c| self.kit.book.canonical(c.code))
    }

    fn name(&self, s: &DuelState, uid: i32) -> String {
        self.kit.facts.get(self.code(s, uid)).map_or_else(|| "a card".to_string(), |c| c.name.clone())
    }

    fn used(&mut self, k: usize, s: &DuelState, key: &str, times: i32) {
        let n = self.turn.uses.entry(key.to_string()).or_default();
        *n += 1;
        if *n > times {
            let n = *n;
            self.fault(k, s, &format!("{key}, {n} times this turn and {times} allowed"));
        }
    }

    /// A Normal Summon or Set: the turn's one, by whose turn it is, for the Tributes its Level asks.
    fn summoned(&mut self, k: usize, s: &DuelState, start: &DuelState, m: &action::Move, by_engine: bool) {
        let name = format!("{}{}", if by_engine { "" } else { BY_HAND }, self.name(s, m.uid));
        let (code, seat) = (self.code(s, m.uid), start.card(m.uid).map_or(0, |c| c.owner));
        self.turn.normals += 1;
        if self.turn.normals > 1 + self.turn.grants {
            let (n, may) = (self.turn.normals, 1 + self.turn.grants);
            self.fault(k, s, &format!("{name} is Normal Summon {n} of {may} this turn"));
        }
        if s.active != seat || !MAIN.contains(&s.phase) || !self.chain.is_empty() {
            self.fault(k, s, &format!("{name} Normal Summoned out of its time"));
        }
        let rule = self.kit.book.script(code).and_then(|c| c.summon.as_ref());
        let level = self.kit.facts.get(code).and_then(|c| c.level).unwrap_or(0);
        let by_level = if level >= 7 { 2 } else { i32::from(level >= 5) };
        let asks = rule.and_then(|r| r.tributes).unwrap_or(by_level);
        let given = self.entries[self.began..k]
            .iter()
            .filter(|e| {
                matches!(&e.action, DuelAction::Move(t) if t.how.as_ref().is_some_and(|h| *h == "tribute")
                && matches!(start.place_of(t.uid), Some(Place::Zone(z)) if z.seat == seat || z.kind == ZoneKind::Emz))
            })
            .count();
        if int(given) != asks {
            self.fault(k, s, &format!("{name}, Level {level}, for {given} Tributes and not {asks}"));
        }
        if rule.is_some_and(|r| !r.normal) {
            self.fault(k, s, &format!("{name} cannot be Normal Summoned"));
        }
    }

    /// A card put on the chain by its own effect.
    fn linked(&mut self, k: usize, s: &DuelState, start: &DuelState, seat: i32, tag: &FxTag) {
        let (uid, code, name) = (tag.uid, self.code(s, tag.uid), self.name(s, tag.uid));
        let Some(effect) = self.kit.book.effect(code, &tag.effect).cloned() else {
            return self.chain.push(Link::untold(uid));
        };
        let facts = self.kit.facts.get(code);
        let (speed, trigger) = (spell_speed(&effect, facts.as_deref()), effect.kind == Kind::Trigger);
        if trigger {
            if self.chain.iter().any(|l| !l.trigger) {
                self.fault(k, s, &format!("{name}'s trigger in answer to a chain"));
            }
        } else if speed == 1 {
            if s.active != seat {
                self.fault(k, s, &format!("{name}, Spell Speed 1, on the other's turn"));
            }
            if !MAIN.contains(&s.phase) || !self.chain.is_empty() {
                self.fault(k, s, &format!("{name}, Spell Speed 1, outside a Main Phase or on a chain"));
            }
        } else if self.chain.last().is_some_and(|l| l.speed > speed) {
            self.fault(k, s, &format!("{name}, Spell Speed {speed}, in answer to a faster link"));
        }
        let from = place_words(if trigger { s.place_of(uid) } else { start.place_of(uid) }.as_ref());
        if from.is_some_and(|w| !effect.from.0.is_empty() && !effect.from.0.contains(&w)) {
            self.fault(k, s, &format!("{name}'s {} used from where it is not", effect.label));
        }
        if effect.kind == Kind::Activation && speed > 1 {
            let hand = from == Some(Where::Hand);
            if self.turn.set.contains(&uid) && !effect.same_turn {
                self.fault(k, s, &format!("{name} on the turn it was Set"));
            }
            if hand && (s.active != seat || facts.is_some_and(|c| c.type_ == trap())) {
                self.fault(k, s, &format!("{name} from the hand out of its turn"));
            }
        }
        if matches!(&effect.condition, Some(Cond::Turn(t)) if !seat_of(t.whose, seat, s.active)) {
            self.fault(k, s, &format!("{name}'s {} on the wrong player's turn", effect.label));
        }
        let mut refund = None;
        match &effect.opt {
            Some(Opt::ByName(by)) => {
                let key = format!("{name}'s {} by seat {seat}", by.group.as_deref().unwrap_or(&effect.id));
                self.used(k, s, &key, by.times);
                refund = (by.activate || by.group.as_deref() == Some(Opt::CARD)).then_some(key);
            }
            Some(Opt::PerCopy) => {
                let life = self.lives.get(&uid).copied().unwrap_or(0);
                self.used(k, s, &format!("{name}'s {} by card {uid} ({life})", effect.id), 1);
            }
            _ => {}
        }
        let draws = Some(draws(&effect.does));
        self.chain.push(Link { uid, speed, trigger, refund, draws, drawn: 0, negated: false });
    }

    /// The newest link resolved: what it drew against its text, and the Normal Summons it grants.
    fn resolved(&mut self, k: usize, s: &DuelState, tag: Option<&FxTag>) {
        let Some(link) = self.chain.pop() else {
            return self.fault(k, s, "a link resolved with no chain");
        };
        let name = self.name(s, link.uid);
        let Some(tag) = tag.filter(|t| t.part == FxTag::RESOLVE) else {
            // The table resolved it: nothing was done.
            return;
        };
        if tag.uid != link.uid {
            self.fault(k, s, &format!("{name} is the newest link, and another resolved"));
        }
        if link.negated {
            if link.drawn > 0 {
                self.fault(k, s, &format!("{name} was negated, and drew"));
            }
            return;
        }
        let quiet = self.turn.quiet.contains(&link.uid);
        if let Some((least, most)) = link.draws.map(|(least, most)| (if quiet { 0 } else { least }, most))
            && !(least..=most).contains(&link.drawn)
        {
            self.fault(k, s, &format!("{name} drew {}, and its text says {least} to {most}", link.drawn));
        }
        let effect = self.kit.book.effect(self.code(s, link.uid), &tag.effect);
        self.turn.grants += effect.map_or(0, |e| grants(&e.does));
    }

    fn moved(&mut self, k: usize, s: &DuelState, start: &DuelState, e: &DuelEntry, m: &action::Move) {
        let from = s.place_of(m.uid);
        let how = m.how.as_ref().map_or("", |h| h.as_str());
        if let Place::Zone(z) = &m.to {
            let to_monsters = matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz);
            let hand = from.as_ref().is_some_and(|p| place_words(Some(p)) == Some(Where::Hand));
            if to_monsters && hand && (how == "normal" || how == "set") {
                self.summoned(k, s, start, m, e.fx.is_some());
            }
            if how == "set" {
                self.turn.set.insert(m.uid);
            }
            if e.fx.as_ref().is_some_and(|t| t.part == FxTag::PROC && t.uid == m.uid) {
                self.by_procedure(k, s, m.uid, z.seat);
            }
        }
        let stays = matches!((&from, &m.to), (Some(Place::Zone(_)), Place::Zone(_)));
        if !stays {
            *self.lives.entry(m.uid).or_default() += 1;
        }
    }

    /// Special Summoned by its own procedure: in its player's Main Phase, no chain standing, and once where its text says so.
    fn by_procedure(&mut self, k: usize, s: &DuelState, uid: i32, seat: i32) {
        let (name, code) = (self.name(s, uid), self.code(s, uid));
        if s.active != seat || !MAIN.contains(&s.phase) || !self.chain.is_empty() {
            self.fault(k, s, &format!("{name} summoned by its procedure out of its time"));
        }
        let Some(rule) = self.kit.book.script(code).and_then(|c| c.summon.clone()) else { return };
        let once = rule.procs.iter().any(|p| matches!(p, Proc::Inherent(i) if matches!(i.opt, Some(Opt::ByName(_)))));
        if once || rule.once_per_turn {
            self.used(k, s, &format!("{name}'s summon by seat {seat}"), 1);
        }
    }

    fn attacked(&mut self, k: usize, s: &DuelState, a: &action::Attack) {
        let name = self.name(s, a.attacker);
        let life = self.lives.get(&a.attacker).copied().unwrap_or(0);
        if !self.turn.attacked.insert((a.attacker, life)) {
            self.fault(k, s, &format!("{name} attacks twice"));
        }
        let stands = s.card(a.attacker).is_some_and(|c| c.controller == a.seat && c.face_up() && !c.defense());
        if s.phase != DuelPhase::Battle || s.active != a.seat || s.turn < 2 || !stands || !self.chain.is_empty() {
            self.fault(k, s, &format!("{name} attacks when it cannot"));
        }
    }

    /// What an attack comes to by what is printed: the monsters it destroys, and the damage.
    fn battle(&self, s: &DuelState, a: &action::Attack) -> Vec<DuelAction> {
        let print = |uid: i32| self.kit.facts.get(self.code(s, uid));
        let atk = |uid: i32| s.card(uid).and_then(|c| c.atk).or_else(|| print(uid)?.atk).unwrap_or(0);
        let def = |uid: i32| s.card(uid).and_then(|c| c.def).or_else(|| print(uid)?.def).unwrap_or(0);
        let hurt = |seat: i32, by: i32| DuelAction::Lp(action::Lp { seat, delta: -by, set: None });
        let gone = |uid: i32| {
            let owner = s.card(uid).map_or(0, |c| c.owner);
            let to = Place::Pile(action::Pile { seat: owner, kind: PileKind::Gy, at: None });
            DuelAction::Move(action::Move { uid, to, pos: None, how: None, over: false })
        };
        let (mine, own, other) = (atk(a.attacker), a.seat, 1 - a.seat);
        let Some(target) = a.target else { return vec![hurt(other, mine)] };
        let defends = s.card(target).is_some_and(|c| c.defense());
        let theirs = if defends { def(target) } else { atk(target) };
        let mut out = Vec::new();
        if mine > theirs {
            out.push(gone(target));
            if !defends {
                out.push(hurt(other, mine - theirs));
            }
        } else if mine < theirs {
            if !defends {
                out.push(gone(a.attacker));
            }
            out.push(hurt(own, theirs - mine));
        } else if !defends && mine > 0 {
            out.extend([gone(a.attacker), gone(target)]);
        }
        out
    }

    /// A step of a battle put to the table: one its ATK and DEF ask for.
    fn settled(&mut self, k: usize, s: &DuelState, step: &DuelAction) {
        let Some(attack) = self.attack.clone() else { return };
        let mut owed = self.owed.take().unwrap_or_else(|| self.battle(s, &attack));
        let same = |a: &DuelAction, b: &DuelAction| match (a, b) {
            (DuelAction::Move(a), DuelAction::Move(b)) => a.uid == b.uid,
            (DuelAction::Lp(a), DuelAction::Lp(b)) => (a.seat, a.delta) == (b.seat, b.delta),
            _ => false,
        };
        if let Some(i) = owed.iter().position(|o| same(o, step)) {
            owed.remove(i);
        } else {
            let name = self.name(s, attack.attacker);
            self.fault(k, s, &format!("{name}'s attack comes to {step:?}, and it asks for {owed:?}"));
        }
        self.owed = Some(owed);
    }

    fn drew(&mut self, k: usize, s: &DuelState, d: &action::Draw, tag: Option<&FxTag>) {
        if tag.is_some_and(|t| t.part == FxTag::RESOLVE) {
            match self.chain.last_mut() {
                Some(link) => link.drawn += d.n,
                None => self.fault(k, s, "drawn by an effect with no chain"),
            }
            return;
        }
        self.turn.drew += d.n;
        if s.phase != DuelPhase::Draw || s.active != d.seat || s.turn < 2 || self.turn.drew > 1 {
            self.fault(k, s, &format!("{} drawn for the turn", self.turn.drew));
        }
    }

    fn entry(&mut self, k: usize, s: &DuelState, start: &DuelState) {
        let entries = self.entries;
        let e = &entries[k];
        let tag = e.fx.as_ref();
        self.turn.quiet.extend(tag.and_then(|t| t.memo.as_ref()?.negated.as_ref()).map(|n| n.uid));
        let by_battle = matches!(&e.action, DuelAction::Lp(_))
            || matches!(&e.action, DuelAction::Move(m) if m.how.as_ref().is_some_and(|h| *h == "send"));
        if tag.is_none() && by_battle && s.phase == DuelPhase::Battle {
            self.settled(k, s, &e.action);
        }
        match &e.action {
            DuelAction::Move(m) => self.moved(k, s, start, e, m),
            DuelAction::ChainAdd(c) => match tag {
                Some(tag) if tag.part == FxTag::ACTIVATE => self.linked(k, s, start, c.seat, tag),
                _ => {
                    self.fault(k, s, &format!("{BY_HAND}{} on the chain", self.name(s, c.uid.unwrap_or(0))));
                    self.chain.push(Link::untold(c.uid.unwrap_or(0)));
                }
            },
            DuelAction::ChainResolve => self.resolved(k, s, tag),
            DuelAction::Negate(n) => {
                let effect_only = tag.and_then(|t| t.memo.as_ref()).is_some_and(|m| m.effect_only);
                let at = usize::try_from(n.link - 1).ok();
                let Some(link) = at.and_then(|i| self.chain.get_mut(i)) else {
                    return self.fault(k, s, "a link negated that is none");
                };
                link.negated = true;
                let refund = link.refund.take().filter(|_| !effect_only);
                if let Some(n) = refund.and_then(|key| self.turn.uses.get_mut(&key)) {
                    *n -= 1;
                }
            }
            DuelAction::Attack(a) => {
                self.attacked(k, s, a);
                (self.attack, self.owed) = (Some(a.clone()), None);
            }
            DuelAction::Draw(d) => self.drew(k, s, d, tag),
            DuelAction::Phase(p) => {
                let order = |p: DuelPhase| DuelPhase::ENTRIES.iter().position(|q| *q == p);
                let early = p.phase == DuelPhase::Battle && s.turn < 2;
                let late = p.phase == DuelPhase::Main2 && s.phase != DuelPhase::Battle;
                if order(p.phase) <= order(s.phase) || early || late || !self.chain.is_empty() {
                    self.fault(k, s, &format!("{:?} after {:?}", p.phase, s.phase));
                }
            }
            DuelAction::EndTurn => {
                if !self.chain.is_empty() {
                    self.fault(k, s, "the turn ended on a chain");
                }
                self.turn = Turn::default();
            }
            _ => {}
        }
    }
}

/// What of a duel's log breaks a rule, in words, each with its turn and its place in the log.
///
/// # Panics
///
/// Where a table does not stand.
#[must_use]
pub fn judged(record: &DuelRecord, floor: usize, kit: &GoldfishKit) -> Vec<String> {
    let line = replays::timeline(record);
    let at = |k: usize| line.at(int(k)).expect("a table that stands").0;
    let entries = &record.entries;
    let mut judge = Judge {
        kit,
        entries,
        turn: Turn::default(),
        chain: Vec::new(),
        lives: BTreeMap::new(),
        attack: None,
        owed: None,
        began: floor,
        faults: Vec::new(),
    };
    let mut start = at(floor);
    for k in floor..entries.len() {
        let now = at(k);
        if k > floor && entries[k].group != entries[k - 1].group {
            judge.began = k;
            start = now.clone();
        }
        judge.entry(k, &now, &start);
    }
    judge.faults
}

#[cfg(test)]
mod tests {
    use neue_core::duel::log::{DuelCodec, DuelGame};
    use neue_core::duel::search::ladder::bench;

    use super::*;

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
        let record = DuelCodec::decode(include_str!("judged.json")).expect("a duel's log");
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
}
