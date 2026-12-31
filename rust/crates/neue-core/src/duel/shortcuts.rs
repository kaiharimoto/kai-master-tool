//! `core/duel/Shortcuts.kt`: the written effects at a table ([`Shortcuts`]): which of a card's effects may be used now
//! and why not, one used, and the chain resolved as written. **Absent, nothing is offered**; and the default never
//! changes here: a Shortcut runs only when it is chosen.
//!
//! Kotlin hands the engine in through an interface so that a test may give its own; here the engine is called as it is.
//!
//! Parity lane: `duel-shortcuts`.

use std::rc::Rc;

use crate::kotlin;

use super::Thrown;
use super::action::{DuelAction, Place};
use super::effects::card_script::{CardScript, Effect, FxTag, Kind};
use super::effects::fx_engine::{self, Chooser, Decision, Done, FxMove, FxPlay};
use super::effects::fx_facts::FxFacts;
use super::effects::fx_fold;
use super::effects::fx_state::{FxState, FxTable};
use super::effects::script_book::ScriptBook;
use super::log::{Acted, DuelEntry, DuelGame};
use super::provenance::Provenance;
use super::rules::{self, Outcome};
use super::state::DuelState;
use super::text::shortcut_window;
use super::verbs::{self, Cancels, DuelCatalog, DuelVerb, VerbResult};
use super::view::DuelSight;
use super::word::Word;

/// `DuelHost.NO_SHORTCUTS`: why a networked table takes none. The host itself is the network's, a later slice.
pub const NO_SHORTCUTS: &str = "Shortcuts are not played at a networked table: make the moves by hand";
/// `Shortcuts.NO_SCRIPT`.
pub const NO_SCRIPT: &str = "This card has no Shortcut written for it";
/// `Shortcuts.NONE_AT_TABLE`: a Shortcut line at a table given no written effects.
pub const NONE_AT_TABLE: &str = "No card at this table has a written effect yet: make the moves by hand";
/// `Shortcuts.NOT_YOURS`.
pub const NOT_YOURS: &str = "Only the card's own player uses its Shortcut";
/// `Shortcuts.NOT_NOW`.
pub const NOT_NOW: &str = "Not now";
/// `Shortcuts.MAX_LINKS`.
pub const MAX_LINKS: i32 = 64;

/// `ShortcutOption`: one of a card's Shortcuts as the table lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutOption {
    /// `uid`.
    pub uid: i32,
    /// `effect`: its id.
    pub effect: Word,
    /// `label`: its short name.
    pub label: String,
    /// `legal`: now, or greyed.
    pub legal: bool,
    /// `why`: the rule that forbids it.
    pub why: Option<String>,
    /// `verified`.
    pub verified: bool,
    /// `needs`: what it needs before it resolves, from its script.
    pub needs: String,
}

impl ShortcutOption {
    /// `words`: "Search", "Search (unverified)", "Revive: once per turn: used".
    #[must_use]
    pub fn words(&self) -> String {
        let mut out = self.label.clone();
        if !self.verified {
            out.push_str(" (unverified)");
        }
        if let (false, Some(why)) = (self.legal, &self.why) {
            out.push_str(": ");
            out.push_str(why);
        }
        out
    }
}

/// `ShortcutResult`: what a Shortcut came to: the actions to commit as one group with a tag each, or why not, or
/// cancelled with nothing to commit; and the table and the engine after them.
#[derive(Debug, Clone, Default)]
pub struct ShortcutResult {
    /// `actions`.
    pub actions: Vec<DuelAction>,
    /// `tags`: one an action.
    pub tags: Vec<Option<FxTag>>,
    /// `problem`.
    pub problem: Option<String>,
    /// `cancelled`.
    pub cancelled: bool,
    /// `said`: the use in words.
    pub said: String,
    /// `note`: said beside a use that was made.
    pub note: Option<String>,
    /// `state`: the table after the actions.
    pub state: Option<Rc<DuelState>>,
    /// `fx`: the engine after them.
    pub fx: Option<Rc<FxState>>,
}

impl ShortcutResult {
    /// `ShortcutResult.no(why)`.
    #[must_use]
    pub fn no(why: &str) -> Self {
        Self { problem: Some(why.to_string()), ..Self::default() }
    }

    fn cancelled() -> Self {
        Self { cancelled: true, ..Self::default() }
    }

    /// `ok`.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.problem.is_none() && !self.cancelled && !self.actions.is_empty()
    }

    /// `commit(game, seat, by, at)`: committed as one group, each entry tagged and stamped with who chose to use it.
    pub fn commit(&self, game: &DuelGame, seat: i32, by: &Provenance, at: i64) -> Result<Acted, Thrown> {
        if self.ok() {
            return game.act(&self.actions, Some(seat), at, false, Some(by), &self.tags);
        }
        let quiet = if self.cancelled { None } else { Some("Nothing to do".to_string()) };
        Ok(Acted { game: game.clone(), problem: self.problem.clone().or(quiet) })
    }

    /// `verb()`: the same, as the verbs say it.
    #[must_use]
    pub fn verb(self) -> VerbResult {
        VerbResult {
            actions: self.actions,
            problem: self.problem,
            fx: self.tags,
            cancelled: self.cancelled,
            ..VerbResult::default()
        }
    }
}

/// Whether a card's effect is verified, by canonical passcode and id.
pub type Verified = Rc<dyn Fn(i32, &str) -> bool>;
/// The pool's cards by exact name, any case: passcodes.
pub type Names = Rc<dyn Fn(&str) -> Vec<i32>>;

/// `Shortcuts`: the scripts, the pool's facts and the engine's state for the table they were made for.
#[derive(Clone)]
pub struct Shortcuts {
    /// `book`.
    pub book: Rc<ScriptBook>,
    /// `facts`.
    pub facts: Rc<FxFacts>,
    /// `fx`: none is a fresh one at the table's turn.
    pub fx: Option<Rc<FxState>>,
    /// `networked`: every Shortcut is refused there in words.
    pub networked: bool,
    /// `resolveAtOnce`: a use resolves in the same group when nothing can respond; none is the table's own `solo`.
    pub resolve_at_once: Option<bool>,
    /// `verified`; none verifies nothing.
    pub verified: Option<Verified>,
    /// `names`: none where the pool is not at hand.
    pub names: Option<Names>,
}

impl std::fmt::Debug for Shortcuts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Shortcuts({} cards)", self.book.size())
    }
}

impl Shortcuts {
    /// `Shortcuts.written(book, facts)`: before any duel's log is folded.
    #[must_use]
    pub fn new(book: Rc<ScriptBook>, facts: Rc<FxFacts>) -> Self {
        Self { book, facts, fx: None, networked: false, resolve_at_once: None, verified: None, names: None }
    }

    /// `withFx(next)`.
    #[must_use]
    pub fn with_fx(&self, next: Option<Rc<FxState>>) -> Self {
        Self { fx: next, ..self.clone() }
    }

    /// `at(game, …)`: the same scripts at the duel in play, the engine's state folded from its log.
    #[must_use]
    pub fn at(&self, game: &DuelGame) -> Self {
        let fx = fx_fold::fold(&game.header, game.played(), &self.book, &self.facts, &game.state);
        self.with_fx(Some(Rc::new(fx)))
    }

    /// `isVerified(code, effect)`.
    #[must_use]
    pub fn is_verified(&self, code: i32, effect: &str) -> bool {
        self.verified.as_ref().is_some_and(|v| v(self.book.canonical(code), effect))
    }

    /// `table(s)`: the engine's view of `s`.
    #[must_use]
    pub fn table(&self, s: &Rc<DuelState>) -> FxTable {
        let fx = self.fx.clone().unwrap_or_else(|| Rc::new(FxState::at(s)));
        self.stand(s.clone(), fx)
    }

    fn stand(&self, state: Rc<DuelState>, fx: Rc<FxState>) -> FxTable {
        FxTable { state, fx, book: self.book.clone(), facts: self.facts.clone(), seed: 0 }.current()
    }

    fn script_of(&self, s: &DuelState, uid: i32) -> Option<&CardScript> {
        let card = s.card(uid)?;
        if card.token && card.code == 0 { None } else { self.book.script(card.code) }
    }

    /// `has(s, seat, uid)`: whether `seat` is offered Shortcut on `uid`: a written effect it could use, on a card it
    /// sees and that is its own.
    #[must_use]
    pub fn has(&self, s: &DuelState, seat: i32, uid: i32) -> bool {
        let Some(card) = s.card(uid) else { return false };
        // A script of summoning rules or Continuous effects alone has nothing to use.
        if !self.script_of(s, uid).is_some_and(|x| x.effects.iter().any(|e| e.kind != Kind::Continuous)) {
            return false;
        }
        if !DuelSight::sees(s, uid, Some(seat)) {
            return false;
        }
        if matches!(s.place_of(uid), Some(Place::Zone(_))) { card.controller == seat } else { card.owner == seat }
    }

    /// `options(s, seat, uid)`: its Shortcuts for `seat`, each legal now or greyed with its rule.
    #[must_use]
    pub fn options(&self, s: &Rc<DuelState>, seat: i32, uid: i32) -> Vec<ShortcutOption> {
        if !self.has(s, seat, uid) {
            return Vec::new();
        }
        let (Some(card), Some(script)) = (s.card(uid), self.script_of(s, uid)) else { return Vec::new() };
        let t = self.table(s);
        let moves = if self.networked { Vec::new() } else { fx_engine::moves(&t, seat) };
        let listed = |id: &Word| {
            moves.iter().any(|m| matches!(m, FxMove::Activate { uid: u, effect } if *u == uid && effect == id))
        };
        let usable = script.effects.iter().enumerate().filter(|(_, e)| e.kind != Kind::Continuous);
        usable
            .map(|(i, e)| {
                let legal = listed(&e.id);
                let why = if legal {
                    None
                } else if self.networked {
                    Some(NO_SHORTCUTS.to_string())
                } else {
                    let m = FxMove::Activate { uid, effect: e.id.clone() };
                    Some(match fx_engine::play(&t, seat, &m, &mut Cancels) {
                        FxPlay::Refused(why) => why,
                        _ => NOT_NOW.to_string(),
                    })
                };
                ShortcutOption {
                    uid,
                    effect: e.id.clone(),
                    label: label(e, i),
                    legal,
                    why,
                    verified: self.is_verified(card.code, &e.id),
                    needs: shortcut_window::needs(e),
                }
            })
            .collect()
    }

    /// `use(s, seat, uid, effect, chooser)`: `seat` uses `uid`'s Shortcut, by its id, its short name or its number; none
    /// asks which when more than one is legal. The activation, and its resolution when nothing can respond, are one
    /// result.
    pub fn used(
        &self,
        s: &Rc<DuelState>,
        seat: i32,
        uid: i32,
        effect: Option<&str>,
        chooser: &mut dyn Chooser,
    ) -> ShortcutResult {
        if self.networked {
            return ShortcutResult::no(NO_SHORTCUTS);
        }
        if s.card(uid).is_none() {
            return ShortcutResult::no("No such card");
        }
        let Some(script) = self.script_of(s, uid) else { return ShortcutResult::no(NO_SCRIPT) };
        if !self.has(s, seat, uid) {
            let sees = DuelSight::sees(s, uid, Some(seat));
            return ShortcutResult::no(if sees { NOT_YOURS } else { "You cannot see that card" });
        }
        let name = &script.name;
        let opts = self.options(s, seat, uid);
        if opts.is_empty() {
            return ShortcutResult::no(&format!("{name} has nothing to use: its written effects apply on their own"));
        }
        let chosen = if let Some(word) = effect.filter(|e| !kotlin::is_blank(e)) {
            let found = find(&script.effects, word);
            let Some(o) = opts.iter().find(|o| found.is_some_and(|e| e.id == o.effect)) else {
                let list: Vec<String> = opts.iter().map(|o| format!("{} ({})", o.label, o.effect)).collect();
                let list = list.join(", ");
                return ShortcutResult::no(&format!("{name} has no Shortcut called \u{201c}{word}\u{201d}: {list}"));
            };
            o
        } else {
            let legal: Vec<&ShortcutOption> = opts.iter().filter(|o| o.legal).collect();
            match (legal.as_slice(), opts.as_slice()) {
                ([one], _) => one,
                (_, [one]) => one,
                ([], _) => {
                    let list = opts.iter().map(|o| format!("{}: {}", o.label, o.why.as_deref().unwrap_or(NOT_NOW)));
                    let list = list.collect::<Vec<_>>().join("; ");
                    return ShortcutResult::no(&format!("No Shortcut of {name} can be used now: {list}"));
                }
                _ => {
                    let among = legal.iter().map(|o| o.label.clone()).collect();
                    let ask = Decision::Option { among, effect: None, by: None };
                    let a = chooser.choose(&ask);
                    if !fx_engine::legal(&ask, &a) {
                        return ShortcutResult::cancelled();
                    }
                    let at = a.first().and_then(|i| usize::try_from(*i).ok()).unwrap_or_default();
                    legal[at]
                }
            }
        };
        if !chosen.legal {
            let why = chosen.why.as_deref().unwrap_or(NOT_NOW);
            return ShortcutResult::no(&format!("{}: {why}", chosen.label));
        }
        let said = format!("{name} \u{00b7} {} (Shortcut)", chosen.label);
        let t = self.table(s);
        let m = FxMove::Activate { uid, effect: chosen.effect.clone() };
        let done = match fx_engine::play(&t, seat, &m, chooser) {
            FxPlay::Refused(why) => return ShortcutResult::no(&why),
            FxPlay::Cancelled => return ShortcutResult::cancelled(),
            FxPlay::Done(d) => d,
        };
        let mut first = made(done, said);
        let (Some(state), Some(fx)) = (first.state.clone(), first.fx.clone()) else { return first };
        if !self.resolve_at_once.unwrap_or(s.solo) || state.chain.len() <= s.chain.len() {
            return first;
        }
        // Nothing can respond: the resolution joins the activation's group, so one undo takes back the whole effect.
        match fx_engine::play(&self.stand(state, fx), seat, &FxMove::Resolve, chooser) {
            FxPlay::Done(r) => {
                let r = made(r, String::new());
                first.actions.extend(r.actions);
                first.tags.extend(r.tags);
                first.state = r.state;
                first.fx = r.fx;
                first
            }
            FxPlay::Cancelled => ShortcutResult::cancelled(),
            FxPlay::Refused(why) => {
                first.note = Some(format!("It waits on the chain: {why}"));
                first
            }
        }
    }

    /// `playsItself(s, seat, uid, catalog, plays)`: whether the default gesture on `uid` uses its written effect: only
    /// where that default is Activate, the card's script `plays`, and one of its Shortcuts is legal now.
    #[must_use]
    pub fn plays_itself(
        &self,
        s: &Rc<DuelState>,
        seat: i32,
        uid: i32,
        catalog: &dyn DuelCatalog,
        plays: &dyn Fn(i32) -> bool,
    ) -> bool {
        if self.networked {
            return false;
        }
        let Some(card) = s.card(uid) else { return false };
        verbs::default_verb(s, seat, uid, catalog) == DuelVerb::Activate
            && self.has(s, seat, uid)
            && plays(self.book.canonical(card.code))
            && self.options(s, seat, uid).iter().any(|o| o.legal)
    }

    /// `written(s, link)`: whether Chain Link `link` (from 1) holds a written effect, so it can resolve as written.
    #[must_use]
    pub fn written(&self, s: &Rc<DuelState>, link: i32) -> bool {
        self.written_in(&self.table(s), link)
    }

    fn written_in(&self, t: &FxTable, n: i32) -> bool {
        t.fx.links.iter().any(|l| l.link == n && !l.effect.is_empty() && self.book.effect(l.card, &l.effect).is_some())
    }

    /// `resolve(s, seat, catalog, chooser, all)`: the newest link resolved as written, or with `all` the whole chain,
    /// each written link through the engine and the others by hand.
    pub fn resolve(
        &self,
        s: &Rc<DuelState>,
        seat: i32,
        catalog: &dyn DuelCatalog,
        chooser: &mut dyn Chooser,
        all: bool,
    ) -> Result<ShortcutResult, Thrown> {
        if self.networked {
            return Ok(ShortcutResult::no(NO_SHORTCUTS));
        }
        if s.chain.is_empty() {
            return Ok(ShortcutResult::no("There is no chain to resolve"));
        }
        let mut t = self.table(s);
        let links = super::state::index_of(s.chain.len());
        if !all {
            if !self.written_in(&t, links) {
                let why = if t.fx.links.iter().any(|l| l.link == links) {
                    "has no written effect: resolve it by hand"
                } else {
                    "was not made by a Shortcut: resolve it by hand"
                };
                return Ok(ShortcutResult::no(&format!("Chain Link {links} {why}")));
            }
            return Ok(match fx_engine::play(&t, seat, &FxMove::Resolve, chooser) {
                FxPlay::Done(d) => made(d, format!("Resolve Chain Link {links} by Shortcut")),
                FxPlay::Cancelled => ShortcutResult::cancelled(),
                FxPlay::Refused(why) => ShortcutResult::no(&why),
            });
        }
        let mut out = ShortcutResult::default();
        let mut guard = 0;
        while !t.state.chain.is_empty() && guard < MAX_LINKS {
            guard += 1;
            let n = super::state::index_of(t.state.chain.len());
            if self.written_in(&t, n) {
                match fx_engine::play(&t, seat, &FxMove::Resolve, chooser) {
                    FxPlay::Done(d) => {
                        out.tags.extend(steps(&d));
                        out.actions.extend(d.actions);
                        t = self.stand(d.state, Rc::new(d.fx));
                    }
                    FxPlay::Cancelled => return Ok(ShortcutResult::cancelled()),
                    FxPlay::Refused(why) => return Ok(ShortcutResult::no(&format!("Chain Link {n}: {why}"))),
                }
            } else {
                let by_hand = verbs::resolve(&t.state, catalog, false);
                let Some((state, fx)) = self.by_hand(&t.state, &t.fx, &by_hand, Some(seat))? else {
                    return Ok(ShortcutResult::no(&format!("Chain Link {n} cannot resolve")));
                };
                out.tags.extend(by_hand.iter().map(|_| None));
                out.actions.extend(by_hand);
                t = self.stand(state, fx);
            }
        }
        let s_ = if links == 1 { "" } else { "s" };
        out.said = format!("Resolve the whole chain by Shortcut ({links} link{s_})");
        out.state = Some(t.state);
        out.fx = Some(t.fx);
        Ok(out)
    }

    /// `byHand(s, fx, actions, seat)`: `actions` made by hand and the engine's state folded over them; none when the
    /// table refuses one.
    #[allow(clippy::type_complexity)] // A pair, as Kotlin returns one.
    pub fn by_hand(
        &self,
        s: &Rc<DuelState>,
        fx: &Rc<FxState>,
        actions: &[DuelAction],
        seat: Option<i32>,
    ) -> Result<Option<(Rc<DuelState>, Rc<FxState>)>, Thrown> {
        let mut state = s.clone();
        let mut f = fx.clone();
        for a in actions {
            let Outcome::Ok(after) = rules::apply(&state, a, seat)? else { return Ok(None) };
            let entry = DuelEntry { i: 0, at: 0, seat, group: 0, action: a.clone(), by: None, fx: None };
            f = Rc::new(fx_fold::step(&f, &state, &entry, &after, &self.book, &self.facts));
            state = after;
        }
        Ok(Some((state, f)))
    }

    /// `after(s, actions, seat)`: these after `actions` made by hand on `s`.
    pub fn after(&self, s: &Rc<DuelState>, actions: &[DuelAction], seat: Option<i32>) -> Result<Self, Thrown> {
        let next = self.by_hand(s, &self.table(s).fx, actions, seat)?;
        Ok(self.with_fx(next.map(|(_, fx)| fx).or_else(|| self.fx.clone())))
    }
}

/// The engine's tags in step with its actions, one each.
fn steps(d: &Done) -> Vec<Option<FxTag>> {
    (0..d.actions.len()).map(|i| d.tags.get(i).cloned()).collect()
}

fn made(d: Done, said: String) -> ShortcutResult {
    ShortcutResult {
        tags: steps(&d),
        actions: d.actions,
        said,
        state: Some(d.state),
        fx: Some(Rc::new(d.fx)),
        ..ShortcutResult::default()
    }
}

/// `Shortcuts.label(e, index)`: an effect's short name, else "Effect 2" by its id or its place in the script.
#[must_use]
pub fn label(e: &Effect, index: usize) -> String {
    if !kotlin::is_blank(&e.label) {
        return e.label.to_string();
    }
    let id: &str = &e.id;
    let n = kotlin::to_int_or_null(id.strip_prefix('e').unwrap_or(id));
    format!("Effect {}", n.unwrap_or_else(|| super::state::index_of(index + 1)))
}

/// `Shortcuts.find(effects, word)`: the effect `word` names: its id, its short name, "effect 2" or "2", or a short name
/// it begins.
#[must_use]
pub fn find<'a>(effects: &'a [Effect], word: &str) -> Option<&'a Effect> {
    let w = kotlin::lowercase(kotlin::trim(word));
    let labelled: Vec<(&Effect, String)> =
        effects.iter().enumerate().map(|(i, e)| (e, kotlin::lowercase(&label(e, i)))).collect();
    if let Some((e, _)) = labelled.iter().find(|(e, _)| kotlin::lowercase(&e.id) == w) {
        return Some(e);
    }
    if let Some((e, _)) = labelled.iter().find(|(_, l)| *l == w) {
        return Some(e);
    }
    if let Some(n) = kotlin::to_int_or_null(kotlin::trim(w.strip_prefix("effect").unwrap_or(&w))) {
        let (id, name) = (format!("e{n}"), format!("effect {n}"));
        if let Some((e, _)) = labelled.iter().find(|(e, l)| *e.id == *id || *l == name) {
            return Some(e);
        }
    }
    let mut begun = labelled.iter().filter(|(_, l)| l.starts_with(&w));
    match (begun.next(), begun.next()) {
        (Some((e, _)), None) => Some(e),
        _ => None,
    }
}
