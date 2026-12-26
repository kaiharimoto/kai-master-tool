//! `core/ai/eval/PuzzleTable.kt`: a puzzle's table: the position, the referee that holds it to the game's rules for one turn,
//! the three tools it is played with, and the set's bounds.
//!
//! Parity lane: `ai-puzzles`.

use std::collections::{BTreeSet, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use super::Graded;
use super::puzzles::{self, Puzzle, PuzzleCatalog, THEM, YOU};
use crate::ai::tool_spec;
use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction, Place, Zone};
use crate::duel::ai::brief::{self, Told};
use crate::duel::ai::combos::{self, Playing};
use crate::duel::ai::duel_moves::{self, Asked};
use crate::duel::battle::DuelBattle;
use crate::duel::effects::card_script::FxTag;
use crate::duel::effects::fx_engine::{self, CANCEL, Chooser, Decision, FxMove, FxPlay};
use crate::duel::effects::fx_facts::FxFacts;
use crate::duel::effects::fx_rules;
use crate::duel::effects::fx_state::{FxState, FxTable};
use crate::duel::log::DuelGame;
use crate::duel::provenance::Provenance;
use crate::duel::rules;
use crate::duel::state::{Attack, DuelState, PileKind, ZoneKind};
use crate::duel::text::notation;
use crate::duel::verbs::{self, CardKind, DuelCatalog};
use crate::json::Object;
use crate::kotlin;
use crate::kotlinx::Typed;

/// `PuzzleTurn`: what the referee has seen this turn.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct PuzzleTurn {
    /// The Normal Summon or Set is made.
    pub normal_used: bool,
    /// Who was Normal Summoned or Set.
    pub summoned: BTreeSet<i32>,
    /// Who changed position.
    pub changed: BTreeSet<i32>,
    /// Who attacked: the table forgets an attack once its monster leaves the field, the referee does not.
    pub attacked: BTreeSet<i32>,
    /// Tributes sent for a Normal Summon not yet made.
    pub tributes: i32,
    /// Moves made.
    pub moves: i32,
}

/// A table told from another by everything on it, as Kotlin's data class is; its hash reads what tells most apart.
#[derive(Debug, Clone)]
pub(super) struct Table(pub(super) Rc<DuelState>);

impl PartialEq for Table {
    fn eq(&self, other: &Self) -> bool {
        self.0.same(&other.0)
    }
}

impl Eq for Table {}

impl Hash for Table {
    fn hash<H: Hasher>(&self, to: &mut H) {
        self.0.phase.serial_name().hash(to);
        for seat in self.0.seats.iter() {
            (seat.lp, &seat.hand, &seat.gy, &seat.monsters, &seat.spells).hash(to);
        }
    }
}

/// `PuzzleReferee.Verdict.Admit`: what is committed, the move and what follows from it, and the facts after it.
#[derive(Debug)]
pub struct Admitted {
    /// What is committed.
    pub actions: Vec<DuelAction>,
    /// The facts after it.
    pub turn: PuzzleTurn,
    /// The effect each action comes from, none for all when no Spell was played.
    pub fx: Vec<Option<FxTag>>,
}

/// `PuzzleReferee.admit(s, turn, seat, actions, catalog, budget)`, by the puzzles' own cards.
///
/// # Errors
///
/// The rule that forbids it.
pub fn admit(
    s: &Rc<DuelState>,
    turn: &PuzzleTurn,
    seat: i32,
    actions: &[DuelAction],
    budget: i32,
) -> Result<Admitted, String> {
    Referee { s, turn, seat, catalog: &PuzzleCatalog }.admit(actions, budget)
}

const ONLY: &str = "In a puzzle only the turn's own moves are played: summons and Tributes, position changes, the phases, attacks \
                    and the Spells in your hand. Life points and cards move only by battle and those Spells.";
const UNCHOSEN: &str = "It asks a choice this referee does not make for you (a tie is yours to break by hand).";
const TRIBUTE_FIRST: &str = "Finish the Tribute Summon first.";

/// `PuzzleReferee.social(a)`: talk, which never changes the table: always admitted, never counted.
fn social(a: &DuelAction) -> bool {
    a.social() || matches!(a, DuelAction::Target(_))
}

fn no<T>(why: impl Into<String>) -> Result<T, String> {
    Err(why.into())
}

/// One move held to the rules: the table it is made on, and what has been seen.
struct Referee<'a> {
    s: &'a Rc<DuelState>,
    turn: &'a PuzzleTurn,
    seat: i32,
    catalog: &'a dyn DuelCatalog,
}

impl Referee<'_> {
    /// `PuzzleReferee.admit(…)`: a planned step, admitted with what the rules make follow from it, or the rule that forbids
    /// it.
    fn admit(&self, actions: &[DuelAction], budget: i32) -> Result<Admitted, String> {
        let (talk, moves): (Vec<DuelAction>, Vec<DuelAction>) = actions.iter().cloned().partition(social);
        if moves.is_empty() {
            return Ok(Admitted { actions: actions.to_vec(), turn: self.turn.clone(), fx: Vec::new() });
        }
        if self.turn.moves >= budget {
            return no(format!("The puzzle's {budget} moves are spent."));
        }
        if self.s.active != self.seat {
            return no("It is not your turn.");
        }
        let (made, mut turn, tags) = self.played(&moves)?;
        turn.moves += 1;
        let fx = if tags.is_empty() {
            Vec::new()
        } else {
            talk.iter().map(|_| None).chain(tags.into_iter().map(Some)).collect()
        };
        Ok(Admitted { actions: talk.into_iter().chain(made).collect(), turn, fx })
    }

    fn main(&self) -> bool {
        matches!(self.s.phase, DuelPhase::Main1 | DuelPhase::Main2)
    }

    /// A Spell of the puzzle's from the hand, whose move into the zone becomes its whole resolution.
    fn spell_move<'m>(&self, moves: &'m [DuelAction]) -> Option<(&'m action::Move, Zone)> {
        moves.iter().find_map(|a| {
            let DuelAction::Move(m) = a else { return None };
            let Place::Zone(z) = &m.to else { return None };
            let in_hand = matches!(self.s.place_of(m.uid), Some(Place::Pile(p)) if p.kind == PileKind::Hand && p.seat == self.seat);
            let ours = m.how.as_ref().is_some_and(|h| *h == "activate")
                && in_hand
                && puzzles::book().has(self.s.card(m.uid).map_or(0, |c| c.code));
            (ours && z.kind == ZoneKind::Spell && z.seat == self.seat).then_some((m, *z))
        })
    }

    fn played(&self, moves: &[DuelAction]) -> Result<(Vec<DuelAction>, PuzzleTurn, Vec<FxTag>), String> {
        if let Some((spell, zone)) = self.spell_move(moves) {
            let own = |a: &DuelAction| match a {
                DuelAction::Move(m) => m == spell,
                DuelAction::ChainAdd(c) => c.uid == Some(spell.uid),
                _ => false,
            };
            if moves.iter().all(own) {
                if !self.main() {
                    return no("A Normal Spell is activated in your Main Phase.");
                }
                if self.turn.tributes > 0 {
                    return no("Finish the Tribute Summon first: Tributes are paid as the monster is summoned.");
                }
                // Activated, then resolved at once, since nobody responds.
                let (actions, tags) = self.spell(spell.uid, &zone)?;
                return Ok((actions, self.turn.clone(), tags));
            }
        }
        let [only] = moves else { return no(ONLY) };
        let (made, turn) = match only {
            DuelAction::Phase(p) => {
                if let Some(why) = fx_rules::phase_refusal(self.s, p.phase, true) {
                    return no(why);
                }
                if self.turn.tributes > 0 {
                    return no(TRIBUTE_FIRST);
                }
                (vec![only.clone()], self.turn.clone())
            }
            DuelAction::EndTurn => {
                return no(
                    "The puzzle is this turn: stop when you are done and say DONE; the goal is checked on the table \
                           as it stands.",
                );
            }
            DuelAction::Move(m) => self.moved(m)?,
            DuelAction::Position(p) => (vec![only.clone()], self.turned(p)?),
            DuelAction::Attack(a) => self.attacked(a)?,
            _ => return no(ONLY),
        };
        Ok((made, turn, Vec::new()))
    }

    /// A Normal Summon or Set from the hand, or a Tribute for one.
    fn moved(&self, m: &action::Move) -> Result<(Vec<DuelAction>, PuzzleTurn), String> {
        let Some(card) = self.s.card(m.uid) else { return no(ONLY) };
        let from = self.s.place_of(m.uid);
        let how = m.how.as_ref();
        let is = |word: &str| how.is_some_and(|h| *h == *word);
        match (&from, &m.to) {
            (Some(Place::Pile(p)), Place::Zone(z))
                if p.kind == PileKind::Hand
                    && p.seat == self.seat
                    && z.seat == self.seat
                    && z.kind == ZoneKind::Monster
                    && (is("normal") || is("set")) =>
            {
                self.summoned(m, z, card.code)
            }
            (Some(Place::Zone(z)), Place::Pile(p))
                if z.seat == self.seat
                    && z.kind == ZoneKind::Monster
                    && card.controller == self.seat
                    && p.kind == PileKind::Gy =>
            {
                self.tribute(m)
            }
            _ if is("special") => no("Nothing here lets you Special Summon."),
            _ => no(ONLY),
        }
    }

    fn summoned(&self, m: &action::Move, z: &Zone, code: i32) -> Result<(Vec<DuelAction>, PuzzleTurn), String> {
        let info = self.catalog.info(code);
        let facts = info.as_ref().map(|i| FxFacts::of_info(code, i));
        let used = i32::from(self.turn.normal_used);
        if let Some(why) = fx_rules::normal_refusal(facts.as_ref(), None, self.s.phase, used, 1) {
            return no(why);
        }
        if m.over || self.s.at(z).ok().flatten().is_some() {
            return no("That Monster Zone is taken: summon it to a free one.");
        }
        let Some(info) = info.filter(|i| i.kind == CardKind::Monster) else {
            return no(fx_rules::NOT_MAIN_DECK_MONSTER);
        };
        let level = info.level.unwrap_or(0);
        if fx_rules::tribute_refusal(level, None, self.turn.tributes).is_some() {
            let said = info.level.map_or_else(|| "null".to_string(), |l| l.to_string());
            return no(match fx_rules::tributes(level, None) {
                0 => format!("A Level {said} monster needs no Tribute."),
                need => {
                    let (s, them) =
                        if need == 1 { ("", "a monster".to_string()) } else { ("s", format!("{need} monsters")) };
                    format!(
                        "A Level {said} monster needs {need} Tribute{s}: send {them} of yours to the GY first (g m1), then \
                         summon it."
                    )
                }
            });
        }
        let mut turn = PuzzleTurn { normal_used: true, tributes: 0, ..self.turn.clone() };
        turn.summoned.insert(m.uid);
        Ok((vec![DuelAction::Move(m.clone())], turn))
    }

    /// Your monster to the GY, for the Normal Summon about to be made.
    fn tribute(&self, m: &action::Move) -> Result<(Vec<DuelAction>, PuzzleTurn), String> {
        if !self.main() {
            return no("A monster leaves the field only by battle, a Tribute or a card's effect.");
        }
        let needs = |u: &i32| {
            let info = self.catalog.info(self.s.card(*u).map_or(0, |c| c.code))?;
            Some(info).filter(|i| i.kind == CardKind::Monster)?.level.map(|l| fx_rules::tributes(l, None))
        };
        let hand = self.s.seat(self.seat).map(|x| x.hand.clone()).unwrap_or_default();
        let most = if self.turn.normal_used { 0 } else { hand.iter().filter_map(needs).max().unwrap_or(0) };
        if self.turn.tributes + 1 > most {
            return no(
                "A monster leaves the field only by battle, a Tribute for a monster in your hand that needs one, or a \
                       card's effect.",
            );
        }
        let made = action::Move { how: Some("tribute".into()), ..m.clone() };
        let turn = PuzzleTurn { tributes: self.turn.tributes + 1, ..self.turn.clone() };
        Ok((vec![DuelAction::Move(made)], turn))
    }

    /// A position change, once a turn for a monster neither summoned this turn nor attacked with.
    fn turned(&self, p: &action::Position) -> Result<PuzzleTurn, String> {
        use CardPosition as P;
        let Some(card) = self.s.card(p.uid) else { return no(ONLY) };
        let at = self.s.place_of(p.uid);
        let ours = card.controller == self.seat;
        if !(ours && matches!(at, Some(Place::Zone(z)) if z.kind == ZoneKind::Monster)) {
            return no("Only your own monsters change position.");
        }
        if !self.main() {
            return no("A monster changes position in your Main Phase.");
        }
        if self.turn.tributes > 0 {
            return no(TRIBUTE_FIRST);
        }
        if self.turn.summoned.contains(&p.uid) {
            return no("A monster does not change position the turn it was summoned.");
        }
        if self.turn.changed.contains(&p.uid) {
            return no("A monster changes position once a turn.");
        }
        if self.turn.attacked.contains(&p.uid) {
            return no("A monster that attacked does not change position that turn.");
        }
        match (card.pos, p.pos) {
            (P::FaceDownDef | P::FaceUpDef, P::FaceUpAtk) | (P::FaceUpAtk, P::FaceUpDef) => {}
            (P::FaceDownDef, _) => {
                return no("A face-down monster is Flip Summoned face-up in Attack Position (s m1).");
            }
            _ => return no("A face-up monster turns face-down only by a card's effect."),
        }
        let mut turn = self.turn.clone();
        turn.changed.insert(p.uid);
        Ok(turn)
    }

    /// An attack, with its battle worked out by the printed numbers.
    fn attacked(&self, a: &action::Attack) -> Result<(Vec<DuelAction>, PuzzleTurn), String> {
        if self.s.phase != DuelPhase::Battle {
            return no("Attacks are declared in the Battle Phase (bp).");
        }
        if a.seat != self.seat || !verbs::can_attack(self.s, self.seat, a.attacker) {
            return no("A monster you control attacks from face-up Attack Position.");
        }
        if self.turn.attacked.contains(&a.attacker) || self.s.attacks.iter().any(|x| x.attacker == a.attacker) {
            return no("Each monster attacks once a turn.");
        }
        let theirs = puzzles::monsters(self.s, 1 - self.seat);
        match a.target {
            None if !theirs.is_empty() => return no("A direct attack only when they control no monster."),
            Some(t) if !theirs.contains(&t) => return no("Attack a monster they control, or directly."),
            _ => {}
        }
        // A face-down monster is turned face-up as it is attacked.
        let hidden = a.target.filter(|t| self.s.card(*t).is_some_and(|c| !c.face_up()));
        let flip = hidden.map(|uid| DuelAction::Position(action::Position { uid, pos: CardPosition::FaceUpDef }));
        let mut made: Vec<DuelAction> = flip.into_iter().collect();
        made.push(DuelAction::Attack(a.clone()));
        let Ok(Ok(declared)) = rules::apply_all(self.s, &made, Some(self.seat)) else {
            return no("The table cannot hold that attack.");
        };
        let attack = Attack { seat: a.seat, attacker: a.attacker, target: a.target };
        let Some(outcome) = DuelBattle::outcome(&declared, &attack, self.catalog) else {
            return no("The referee cannot read this battle's numbers.");
        };
        made.extend(DuelBattle::actions(&declared, &outcome));
        let mut turn = self.turn.clone();
        turn.attacked.insert(a.attacker);
        Ok((made, turn))
    }

    /// A Spell activated into `zone` and resolved, through the effect engine from its script. A choice the solver did not
    /// make is never guessed.
    fn spell(&self, uid: i32, zone: &Zone) -> Result<(Vec<DuelAction>, Vec<FxTag>), String> {
        struct Into(Zone);
        impl Chooser for Into {
            fn choose(&mut self, d: &Decision) -> Vec<i32> {
                let Decision::Zone { among, .. } = d else { return CANCEL.to_vec() };
                let at = among.iter().position(|z| *z == self.0).and_then(|i| i32::try_from(i).ok());
                at.map_or_else(|| CANCEL.to_vec(), |i| vec![i])
            }
        }
        let table = |state: Rc<DuelState>, fx: FxState| FxTable {
            state,
            fx: Rc::new(fx),
            book: puzzles::book(),
            facts: puzzles::facts(),
            seed: 0,
        };
        let mut into = Into(*zone);
        let mut done = |t: &FxTable, m: &FxMove| match fx_engine::play(t, self.seat, m, &mut into) {
            FxPlay::Done(p) => Ok(p),
            FxPlay::Refused(why) => Err(why),
            FxPlay::Cancelled => no(UNCHOSEN),
        };
        let first = table(self.s.clone(), FxState::at(self.s));
        let activated = done(&first, &FxMove::Activate { uid, effect: "e1".into() })?;
        let resolved = done(&table(activated.state, activated.fx), &FxMove::Resolve)?;
        Ok(([activated.actions, resolved.actions].concat(), [activated.tags, resolved.tags].concat()))
    }
}

/// `PuzzleTable.Played`: one op played, and what happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Played {
    /// The op.
    pub line: String,
    /// It was admitted.
    pub ok: bool,
    /// In words.
    pub said: String,
}

/// `PuzzleTable.Position`: where a puzzle stands.
#[derive(Debug, Clone)]
pub struct Position {
    /// The table.
    pub game: DuelGame,
    /// What the referee has seen this turn.
    pub turn: PuzzleTurn,
}

/// `PuzzleTable`: a puzzle on a table of its own.
#[derive(Debug, Clone)]
pub struct PuzzleTable {
    puzzle: Puzzle,
    at: Position,
    /// `lines`: the ops admitted, in order.
    pub lines: Vec<String>,
}

/// `PuzzleTable.TOOLS`: the tools a puzzle is played with.
pub const TOOLS: [&str; 3] = ["duel_state", "duel_moves", "duel_act"];

/// `PuzzleTable.RULES`: what every puzzle is played under.
pub const RULES: &str = "You are solving a duel puzzle on a table of its own. It is your turn, Main Phase 1; your opponent has no \
    cards in hand and nothing set, and will not respond. A referee holds you to the game's rules: one Normal Summon or Set \
    a turn (a Level 5 or 6 monster needs 1 Tribute, Level 7 or more 2: send that many of your monsters to the GY with g m1, \
    then summon it at once with s h1); a monster changes position once a turn (p m1), not the turn it was summoned nor after \
    it attacked, and a face-down one is Flip Summoned with s m1; the phases only go forward (bp, m2); in the Battle Phase \
    each face-up Attack Position monster attacks once, a monster of theirs (a m1 om1) or directly only when they control \
    none (a m1 direct), and the referee applies the battle damage and destruction as you attack; a Spell in your hand is \
    activated in a Main Phase (activate raigeki, or a h1) and the referee resolves it as its text says. Nothing else moves \
    a card or a life point: a move outside these is refused and says why. Read the table with duel_state, list the legal \
    moves with duel_moves, play with duel_act. Moves are counted against the puzzle's budget. When you are done, reply DONE.";

const REFUSED: &str = "The table refused it.";

impl PuzzleTable {
    /// The puzzle, laid out.
    ///
    /// # Errors
    ///
    /// None in practice: every puzzle of the set lays out.
    pub fn new(puzzle: &Puzzle) -> Result<Self, Thrown> {
        let at = Position { game: puzzles::start(puzzle, 1)?, turn: PuzzleTurn::default() };
        Ok(Self { puzzle: *puzzle, at, lines: Vec::new() })
    }

    /// `position()`: the puzzle as it stands now.
    #[must_use]
    pub fn position(&self) -> Position {
        self.at.clone()
    }

    /// `play(ops)`: each split at `;`, stopping at the first refused.
    pub fn play<S: AsRef<str>>(&mut self, ops: &[S]) -> Vec<Played> {
        let mut out = Vec::new();
        for op in ops.iter().flat_map(|o| o.as_ref().split(';')).map(kotlin::trim).filter(|o| !o.is_empty()) {
            let played = match self.step(&self.at, op) {
                Ok(next) => {
                    self.at = next;
                    self.lines.push(op.to_string());
                    Played { line: op.to_string(), ok: true, said: "Played".to_string() }
                }
                Err(said) => Played { line: op.to_string(), ok: false, said },
            };
            let ok = played.ok;
            out.push(played);
            if !ok {
                break;
            }
        }
        out
    }

    /// `admits(op)`: whether it would be admitted now.
    #[must_use]
    pub fn admits(&self, op: &str) -> bool {
        self.step(&self.at, op).is_ok()
    }

    /// `step(at, op)`: an op played from `at` under the referee, without changing this table.
    ///
    /// # Errors
    ///
    /// Why it is not played, in words; and where Kotlin throws, that the table refused it.
    pub fn step(&self, at: &Position, op: &str) -> Result<Position, String> {
        let thrown = |_: Thrown| REFUSED.to_string();
        let g = &at.game;
        let with =
            Playing { catalog: &PuzzleCatalog, secret: g.header.seed, shortcuts: None, guess: None, over: false };
        let plan = combos::plan(&g.state, YOU, &[op.to_string()], with).map_err(thrown)?;
        if let Some(why) = plan.problem {
            return Err(why);
        }
        if let Some(why) = combos::reach(&g.state, YOU, &plan).map_err(thrown)? {
            return Err(why);
        }
        let by = Provenance {
            by: Provenance::AI.to_string(),
            ai_seat: Some(YOU),
            ai_knows: Some(brief::SELF.to_string()),
            ..Provenance::default()
        };
        let mut now = at.clone();
        for (_, actions) in &plan.steps {
            let made = admit(&now.game.state, &now.turn, YOU, actions, self.puzzle.budget)?;
            let acted = now.game.act(&made.actions, Some(YOU), 0, false, Some(&by), &made.fx).map_err(thrown)?;
            if let Some(why) = acted.problem {
                return Err(why);
            }
            now = Position { game: acted.game, turn: made.turn };
        }
        Ok(now)
    }

    /// `moves(at)`: every op the referee admits from `at` that leads somewhere new, in a fixed order.
    ///
    /// # Errors
    ///
    /// None in practice: the tables are the puzzles' own.
    #[allow(clippy::mutable_key_type)] // What a table remembers of its own places is no part of it.
    pub fn moves(&self, at: &Position) -> Result<Vec<(String, Position)>, Thrown> {
        let s = &at.game.state;
        let coord = |u: &i32| notation::coord_of(s, *u, YOU, at.game.header.seed);
        let mine: Vec<String> = puzzles::monsters(s, YOU).iter().filter_map(coord).collect();
        let theirs: Vec<String> = puzzles::monsters(s, THEM).iter().filter_map(coord).collect();
        let mut ops = vec!["bp".to_string(), "m2".to_string()];
        for h in s.seat(YOU)?.hand.iter().filter_map(coord) {
            ops.extend(["s", "e", "a"].map(|verb| format!("{verb} {h}")));
        }
        for m in &mine {
            ops.extend(["g", "p", "s"].map(|verb| format!("{verb} {m}")));
            ops.extend(theirs.iter().map(|t| format!("a {m} {t}")));
            ops.push(format!("a {m} direct"));
        }
        let mut seen: HashSet<Table> = HashSet::new();
        let mut out = Vec::new();
        for op in ops {
            let Ok(next) = self.step(at, &op) else { continue };
            if seen.insert(Table(next.game.state.clone())) {
                out.push((op, next));
            }
        }
        Ok(out)
    }

    /// `met()`: the goal checked on the table now.
    #[must_use]
    pub fn met(&self) -> (bool, String) {
        self.puzzle.goal.met(&self.at.game.state, &PuzzleCatalog)
    }

    /// `grade()`: the goal met on the table, and the same lines played again on a fresh one reaching the same table.
    #[must_use]
    pub fn grade(&self) -> Graded {
        let (ok, read) = self.met();
        let same = Self::new(&self.puzzle).is_ok_and(|mut again| {
            again.play(&self.lines);
            again.lines == self.lines && again.at.game.state.same(&self.at.game.state)
        });
        let pass = ok && same;
        let moves = self.at.turn.moves;
        let (lead, s) = (if pass { "met: " } else { "not met: " }, if moves == 1 { "" } else { "s" });
        let lost = if same { "" } else { " (the moves did not replay to this table)" };
        Graded { pass, read: format!("{lead}{read} after {moves} move{s}{lost}") }
    }

    /// `brief()`: the table for `duel_state`.
    ///
    /// # Errors
    ///
    /// None in practice: the tables are the puzzles' own.
    pub fn table_words(&self) -> Result<String, Thrown> {
        let (p, turn, game) = (&self.puzzle, &self.at.turn, &self.at.game);
        let mut out = format!(
            "Puzzle {}, \u{201c}{}\u{201d}. Goal: {}. Moves left: {} of {}.\n",
            p.id,
            p.title,
            p.goal.words(),
            p.budget - turn.moves,
            p.budget
        );
        if turn.tributes > 0 {
            out.push_str(&format!("Tributes paid: {}, for the Normal Summon you make next.\n", turn.tributes));
        }
        if turn.normal_used {
            out.push_str("Your Normal Summon for this turn is used.\n");
        }
        let hand = game.state.seat(YOU)?.hand.clone();
        let codes = hand.iter().filter_map(|u| game.state.card(*u)).map(|c| c.code);
        let spells = puzzles::spells_of(codes, |name, does| format!("{name} (Normal Spell): {does}"));
        if !spells.is_empty() {
            out.push_str(&format!("Your Spells: {}\n", spells.join(" ")));
        }
        out.push('\n');
        let told = Told { seat: Some(YOU), ..Told::default() };
        out.push_str(&brief::describe(&game.state, Some(YOU), &PuzzleCatalog, game.header.seed, &told)?);
        Ok(out)
    }

    /// `menu(cap)`: the table's menu for `duel_moves`, kept to what the referee admits.
    ///
    /// # Errors
    ///
    /// None in practice: the tables are the puzzles' own.
    pub fn menu(&self, cap: usize) -> Result<String, Thrown> {
        let game = &self.at.game;
        let mut groups = duel_moves::menu(&game.state, YOU, &PuzzleCatalog, game.header.seed, Asked::default())?;
        for g in &mut groups {
            g.moves.retain(|m| self.admits(&m.line));
        }
        groups.retain(|g| !g.moves.is_empty());
        if groups.is_empty() {
            return Ok("No moves are left: say DONE.".to_string());
        }
        Ok(format!(
            "Your legal moves (each `op` exactly as duel_act takes it; add a zone to choose one, s h1 m2):\n{}",
            duel_moves::words(&groups, cap)
        ))
    }

    /// `tool(name, input)`: a puzzle's tool call, answered: the text and whether it is an error.
    ///
    /// # Errors
    ///
    /// None in practice: the tables are the puzzles' own.
    pub fn tool(&mut self, name: &str, input: &Object) -> Result<(String, bool), Thrown> {
        Ok(match name.strip_prefix("mcp__neue__").unwrap_or(name) {
            "duel_state" => (self.table_words()?, false),
            "duel_moves" => {
                let cap = tool_spec::int(input, "limit")
                    .map_or(duel_moves::CAP, |n| usize::try_from(n.clamp(10, 600)).unwrap_or(duel_moves::CAP));
                (self.menu(cap)?, false)
            }
            "duel_act" => {
                let ops = tool_spec::strings(input, "ops");
                if ops.is_empty() {
                    return Ok(("No ops to play.".to_string(), true));
                }
                let played = self.play(&ops);
                let line = |p: &Played| {
                    if p.ok { format!("\u{2713} {}", p.line) } else { format!("\u{2717} {}: {}", p.line, p.said) }
                };
                let said: Vec<String> = played.iter().map(line).collect();
                let refused = played.iter().any(|p| !p.ok);
                (format!("{}\n\nThe table now:\n{}", said.join("\n"), self.table_words()?), refused)
            }
            _ => ("Only duel_state, duel_moves and duel_act are played in a puzzle.".to_string(), true),
        })
    }
}

// ---- The set's bounds ------------------------------------------------------------------------------------------------

/// `PuzzleBaselines.nothing(p)`: nothing played.
///
/// # Errors
///
/// As [`PuzzleTable::new`], here and below.
pub fn nothing(p: &Puzzle) -> Result<Graded, Thrown> {
    Ok(PuzzleTable::new(p)?.grade())
}

/// `PuzzleBaselines.solved(p)`: the recorded solution.
///
/// # Errors
///
/// As [`nothing`].
pub fn solved(p: &Puzzle) -> Result<Graded, Thrown> {
    let mut t = PuzzleTable::new(p)?;
    t.play(p.solution);
    Ok(t.grade())
}

/// `PuzzleBaselines.greedy(p)`: only attacks: each monster, strongest first, at the weakest it destroys, or directly when they
/// control none.
///
/// # Errors
///
/// As [`nothing`].
pub fn greedy(p: &Puzzle) -> Result<Graded, Thrown> {
    let mut t = PuzzleTable::new(p)?;
    t.play(&["bp"]);
    let stat = |s: &DuelState, u: i32| {
        let info = s.card(u).and_then(|c| puzzles::info(c.code));
        info.map_or((0, 0), |i| (i.atk.unwrap_or(0), i.def.unwrap_or(0)))
    };
    let state = t.at.game.state.clone();
    let mut attackers = puzzles::monsters(&state, YOU);
    attackers.retain(|u| state.card(*u).is_some_and(|c| c.face_up() && !c.defense()));
    attackers.sort_by_key(|u| std::cmp::Reverse(stat(&state, *u).0));
    for a in attackers {
        let s = t.at.game.state.clone();
        if !matches!(s.place_of(a), Some(Place::Zone(_))) {
            continue;
        }
        let mine = stat(&s, a).0;
        let theirs = puzzles::monsters(&s, THEM);
        // What has to be beaten: a wall's DEF, else its ATK.
        let guard = |u: &i32| if s.card(*u).is_some_and(|c| c.defense()) { stat(&s, *u).1 } else { stat(&s, *u).0 };
        let beaten = theirs.iter().filter(|u| s.card(**u).is_some_and(|c| c.face_up()) && mine > guard(u));
        let pick = beaten.copied().min_by_key(guard);
        let coord = |u| notation::coord_of(&s, u, YOU, t.at.game.header.seed);
        let Some(from) = coord(a) else { continue };
        let to = match pick {
            Some(u) => coord(u),
            None if theirs.is_empty() => Some("direct".to_string()),
            None => None,
        };
        if let Some(to) = to {
            t.play(&[format!("a {from} {to}")]);
        }
    }
    Ok(t.grade())
}

/// `PuzzleBaselines.searched(p)`: the line the search finds, played on a table of its own.
///
/// # Errors
///
/// As [`nothing`].
pub fn searched(p: &Puzzle) -> Result<Graded, Thrown> {
    let mut t = PuzzleTable::new(p)?;
    if let Some(line) = super::puzzle_solver::solve(p, None, super::puzzle_solver::MOST_POSITIONS)?.line {
        t.play(&line);
    }
    Ok(t.grade())
}
