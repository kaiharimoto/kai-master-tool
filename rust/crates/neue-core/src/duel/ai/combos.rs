//! `core/duel/ai/Combos.kt`: a combo, a line a deck plays kept with the deck, what it needs in hand and its steps as the
//! command line says them; its file; and `ComboRunner`, which plays it out a step at a time. Steps name cards, never
//! uids, so a combo plays against any shuffle.
//!
//! What a run may show the other player and what it may reach are [`redacted`] and [`reach`]; a combo recorded off a
//! duel's log is [`super::combo_recorder`].
//!
//! Parity lanes: `goldfish-combos`, `duel-combos`.

use std::rc::Rc;

use crate::duel::Thrown;
use crate::duel::action::{DuelAction, Place};
use crate::duel::effects::card_script::FxTag;
use crate::duel::effects::fx_engine::Chooser;
use crate::duel::reach::DuelReach;
use crate::duel::rules;
use crate::duel::shortcuts::Shortcuts;
use crate::duel::state::DuelState;
use crate::duel::text::command::{self, Parsed};
use crate::duel::text::{lookup, name_score, shortcut_line};
use crate::duel::verbs::{DuelCatalog, name_of};
use crate::kotlin;
use crate::kotlinx::{self, Config};
use crate::kotlinx_class;

use super::secrets;

kotlinx_class! {
    /// `Combo`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Combo {
        /// `id`.
        "id" => pub id: String,
        /// `name`.
        "name" => pub name: String,
        /// `deckId`.
        "deckId" => pub deck_id: Option<String> = None,
        /// `needs`: the cards it needs in hand, by name.
        "needs" => pub needs: Vec<String> = Vec::new(),
        /// `steps`: as the command line says them.
        "steps" => pub steps: Vec<String> = Vec::new(),
        /// `notes`.
        "notes" => pub notes: String = String::new(),
        /// `created`.
        "created" => pub created: i64 = 0,
    }
}

kotlinx_class! {
    /// `ComboBook`: a deck's combos.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ComboBook {
        /// `combos`.
        "combos" => pub combos: Vec<Combo> = Vec::new(),
        /// `version`.
        "version" => pub version: i32 = 1,
    }
}

const JSON: Config = Config {
    ignore_unknown_keys: true,
    encode_defaults: false,
    explicit_nulls: true,
    is_lenient: true,
    coerce_input_values: false,
    pretty_print: true,
    class_discriminator: "type",
    special_floats: false,
    tree: false,
};

impl Default for ComboBook {
    fn default() -> Self {
        Self { combos: Vec::new(), version: 1 }
    }
}

impl ComboBook {
    /// `ComboCodec.encode(b)`.
    ///
    /// # Panics
    ///
    /// Never: a book holds no number that is not finite.
    #[must_use]
    pub fn encode(&self) -> String {
        kotlinx::encode(self, &JSON).expect("a book writes")
    }

    /// `ComboCodec.decode(text)`: an empty book of what does not read.
    #[must_use]
    pub fn decode(text: &str) -> Self {
        Self::read(text).unwrap_or_default()
    }

    /// The same, none where the text is no book: a file that cannot be read is told from an empty one, and left alone.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        kotlinx::decode(text, &JSON).ok()
    }
}

/// `ComboCodec.path(deckId)`: the file a deck's combos live in, under `<data>/duel/`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    let kept: Vec<u16> =
        deck_id.encode_utf16().filter(|u| kotlin::is_letter_or_digit(*u) || *u == 0x2d || *u == 0x5f).collect();
    let name = String::from_utf16_lossy(&kept);
    format!("combos/{}.json", if kotlin::is_blank(&name) { "deck" } else { &name })
}

/// `ComboRun`: each step's actions, or where and why it stopped.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComboRun {
    /// `steps`.
    pub steps: Vec<(String, Vec<DuelAction>)>,
    /// `stoppedAt`.
    pub stopped_at: Option<usize>,
    /// `problem`.
    pub problem: Option<String>,
    /// `fx`: a Shortcut step's engine tags, by the step's place in [`steps`](Self::steps), one an action.
    pub fx: Vec<(usize, Vec<Option<FxTag>>)>,
}

impl ComboRun {
    /// `ok`.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.problem.is_none()
    }

    /// `tags(i)`.
    #[must_use]
    pub fn tags(&self, i: usize) -> &[Option<FxTag>] {
        self.fx.iter().find(|(k, _)| *k == i).map_or(&[], |(_, t)| t)
    }

    fn stopped(mut self, i: usize, text: &str, why: &str) -> Self {
        self.stopped_at = Some(i);
        self.problem = Some(format!("Step {} (“{text}”): {why}", i + 1));
        self
    }
}

/// `ComboRunner.missing(s, seat, combo, catalog)`: what the combo needs that `seat`'s hand does not hold.
///
/// # Errors
///
/// A seat the table does not have, or a hand's card it does not.
pub fn missing(s: &DuelState, seat: i32, needs: &[String], catalog: &dyn DuelCatalog) -> Result<Vec<String>, Thrown> {
    let mut hand: Vec<String> = Vec::new();
    for u in s.seat(seat)?.hand.iter() {
        hand.push(name_of(catalog, s.card(*u).ok_or(Thrown::NO_SUCH_ELEMENT)?));
    }
    Ok(needs
        .iter()
        .filter(|need| match hand.iter().position(|h| name_score::of(need, h) > 0) {
            Some(i) => {
                hand.remove(i);
                false
            }
            None => true,
        })
        .cloned()
        .collect())
}

/// What a combo is played with: the table's catalogue, the duel's secret, the written effects its Shortcut steps use
/// (none where there are none) and who makes a choice a step does not settle.
pub struct Playing<'a> {
    /// `catalog`.
    pub catalog: &'a dyn DuelCatalog,
    /// `secret`.
    pub secret: i64,
    /// `shortcuts`.
    pub shortcuts: Option<Shortcuts>,
    /// `guess`.
    pub guess: Option<&'a mut dyn Chooser>,
    /// `over`: a Field Spell goes over the seat's own, for a person, for Ai at their table, for the search and at a match (B1192).
    pub over: bool,
}

/// `ComboRunner.plan(s, seat, steps, …)`: every step made in turn on the table the ones before it leave.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn plan(s: &Rc<DuelState>, seat: i32, steps: &[String], with: Playing<'_>) -> Result<ComboRun, Thrown> {
    let Playing { catalog, secret, shortcuts: mut written, mut guess, over } = with;
    let mut state = s.clone();
    let mut run = ComboRun::default();
    for (i, text) in steps.iter().enumerate() {
        if says_it_again(steps, i, &state)? {
            continue;
        }
        match command::parse_over(text, &state, seat, catalog, secret, true, over)? {
            Parsed::Problem(p) => {
                run.fx.clear();
                return Ok(run.stopped(i, text, &p.text));
            }
            Parsed::Ruling { .. } => {
                run.fx.clear();
                return Ok(run.stopped(i, text, "a ruling is kept with duel_ruling, not played"));
            }
            Parsed::Query(_) | Parsed::Ui(_) => {
                return Ok(run.stopped(i, text, "a question or the table's chrome, not a move"));
            }
            Parsed::Actions(m) => {
                let next = match rules::apply_all(&state, &m.actions, Some(seat))? {
                    Ok(next) => next,
                    Err(why) => return Ok(run.stopped(i, text, &why)),
                };
                written = by_hand(written, &state, &m.actions, seat)?;
                run.steps.push((text.clone(), m.actions));
                state = next;
            }
            Parsed::Many { parts, lines } => {
                for (k, part) in parts.into_iter().enumerate() {
                    let line = lines.get(k).unwrap_or(text);
                    let next = match rules::apply_all(&state, &part.actions, Some(seat))? {
                        Ok(next) => next,
                        Err(why) => return Ok(run.stopped(i, line, &why)),
                    };
                    written = by_hand(written, &state, &part.actions, seat)?;
                    run.steps.push((line.clone(), part.actions));
                    state = next;
                }
            }
            Parsed::Shortcut { ask, .. } => {
                let Some(sc) = written.take() else {
                    return Ok(run.stopped(i, text, crate::duel::shortcuts::NONE_AT_TABLE));
                };
                let asked: Option<&mut dyn Chooser> = match guess.as_mut() {
                    Some(g) => Some(&mut **g),
                    None => None,
                };
                let r = shortcut_line::answered(&ask, &sc, &state, seat, catalog, secret, asked)?;
                if let Some(why) = r.problem {
                    return Ok(run.stopped(i, text, &why));
                }
                let next = match rules::apply_all(&state, &r.actions, Some(seat))? {
                    Ok(_) if r.actions.is_empty() => return Ok(run.stopped(i, text, "nothing to do")),
                    Ok(next) => next,
                    Err(why) => return Ok(run.stopped(i, text, &why)),
                };
                run.fx.push((run.steps.len(), r.tags));
                run.steps.push((text.clone(), r.actions));
                written = Some(sc.with_fx(r.fx));
                state = next;
            }
        }
    }
    Ok(run)
}

/// `saysItAgain(steps, i, state)`: whether step `i` is the "link X" that a combo kept until B1079 says after its own "activate X
/// from hand to s3": that step put the card on the chain already, so this one adds nothing. A second "link X" is the card's
/// next effect, and a "link X" after anything else, or where the activation made no link, is one of its own.
///
/// # Errors
///
/// A chain whose card the table does not hold.
pub fn says_it_again(steps: &[String], i: usize, state: &DuelState) -> Result<bool, Thrown> {
    let card = steps[i].strip_prefix("link ");
    let before = i.checked_sub(1).and_then(|k| steps[k].strip_prefix("activate "));
    let (Some(card), Some(before)) = (card, before) else { return Ok(false) };
    if !before.strip_prefix(card).is_some_and(|rest| rest.starts_with(' ')) {
        return Ok(false);
    }
    let Some(link) = state.chain.last().and_then(|l| l.uid) else { return Ok(false) };
    let zone = before.rsplit_once(" to ").map_or(before, |(_, zone)| zone);
    let zone = lookup::zone_of(zone, state.card_value(link)?.controller).map(Place::Zone);
    Ok(zone == state.place_of(link))
}

/// What the engine makes of a step made by hand, so the Shortcut steps after it know of it.
fn by_hand(
    written: Option<Shortcuts>,
    before: &Rc<DuelState>,
    actions: &[DuelAction],
    seat: i32,
) -> Result<Option<Shortcuts>, Thrown> {
    written.map(|w| w.after(before, actions, Some(seat))).transpose()
}

/// `redacted(s, seat, run, catalog)`: the run with every word the seat says cleared of its own hidden cards, each step's
/// against the table that step is played on.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn redacted(s: &Rc<DuelState>, seat: i32, run: &ComboRun, catalog: &dyn DuelCatalog) -> Result<ComboRun, Thrown> {
    if s.solo {
        return Ok(run.clone());
    }
    let mut state = s.clone();
    let mut out = run.clone();
    for (text, actions) in &mut out.steps {
        let was = actions.clone();
        let hide = |words: &str| secrets::redact(words, &state, 1_i32.wrapping_sub(seat), seat, catalog).text;
        for a in actions.iter_mut() {
            match a {
                DuelAction::Chat(c) => c.text = hide(&c.text),
                DuelAction::Note(n) => n.text = hide(&n.text),
                DuelAction::Lock(l) => l.text = hide(&l.text),
                DuelAction::ChainAdd(c) if !kotlin::is_blank(&c.note) => c.note = hide(&c.note).into(),
                _ => {}
            }
        }
        if *actions != was {
            *text = hide(text);
        }
        if let Ok(next) = rules::apply_all(&state, actions, Some(seat))? {
            state = next;
        }
    }
    Ok(out)
}

/// `reach(s, seat, run)`: the first step that does to a card what a player may not to one they cannot see, and why.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn reach(s: &Rc<DuelState>, seat: i32, run: &ComboRun) -> Result<Option<String>, Thrown> {
    let mut state = s.clone();
    for (i, (text, actions)) in run.steps.iter().enumerate() {
        if let Some(why) = DuelReach::check(&state, seat, actions)? {
            return Ok(Some(format!("Step {} (\u{201c}{text}\u{201d}): {why}", i + 1)));
        }
        match rules::apply_all(&state, actions, Some(seat))? {
            Ok(next) => state = next,
            Err(_) => return Ok(None),
        }
    }
    Ok(None)
}
