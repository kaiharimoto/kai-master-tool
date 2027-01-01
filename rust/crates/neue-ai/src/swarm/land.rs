//! A Keep into the playbook (`Swarms.landKeep`), the advisor's or the person's: applied, saved, its lines checked again on the
//! stored entries. It never waits while it holds anything: a sitting, a busy engine or another job's claim makes the draft wait
//! with its decision kept, nothing applied. Once it may land its intent is journalled first, and from there to its journal line
//! nothing stops it.

use std::sync::PoisonError;

use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::crew_review::EntryChange;
use neue_core::ai::playbook::line_check;
use neue_core::ai::playbook::playbook::{Kind, Play, Playbook};
use neue_core::ai::swarm::keep::draft::{
    CLAIM, DECK, Draft, DraftKind, ENGINE, HELD, KEPT, READ, REFUSED, SITTING, UNDONE, WAITING,
};
use neue_core::ai::swarm::keep::keep_apply;
use neue_core::ai::swarm::keep::keep_gates::{G7, G10, G14, Refusal};
use neue_core::ai::swarm::keep::keep_journal::{DecidedBy, JournalEntry, JournalOutcome, KEEPING};
use neue_core::ai::swarm::rate::proved::Known;

use super::chapters::NO_RULES;
use super::judge::{claims, entry_of, refused};
use super::{Swarms, held};
use crate::crews::take;

/// How often a playbook another hand keeps writing is read again to take a Keep out of it.
const TRIES: usize = 5;

const OFF_LANDS: &str = "Heavy Swarm is off: the Keep lands when it is on again";

/// The playbook of a deck claimed to write, let go of however its work ends.
pub(super) struct Claimed<'a> {
    swarms: &'a Swarms,
    holder: String,
}

impl Drop for Claimed<'_> {
    fn drop(&mut self) {
        self.swarms.0.crews.release(&self.holder);
        self.swarms.0.crews.job_ended(&self.holder);
    }
}

/// What a Keep has written, to be proved.
struct Landed {
    undo: Vec<EntryChange>,
    items: Vec<String>,
    /// The entries' ids in the store.
    ids: Vec<String>,
}

/// `refusal(decided, gate, why)`: a gate's line, never the person's reversal or the advisor's.
pub(super) fn refusal(decided: &JournalEntry, gate: &str, why: String) -> JournalEntry {
    JournalEntry {
        outcome: JournalOutcome::Refused,
        by: by_gate(gate),
        reasons: vec![why],
        reverses: None,
        agrees: None,
        ..decided.clone()
    }
}

fn by_gate(gate: &str) -> DecidedBy {
    DecidedBy { gate: gate.to_string(), ..DecidedBy::default() }
}

impl Swarms {
    /// The playbook of `deck` claimed to write by `holder`, never waited for: why not, in words.
    pub(super) fn claim(&self, holder: String, deck: &str) -> Result<Claimed<'_>, String> {
        let crews = &self.0.crews;
        crews.job_began(&holder);
        let claims = [Claim { resource: format!("playbook:{deck}"), write: true }];
        let mut board = crews.board().lock().unwrap_or_else(PoisonError::into_inner);
        let taken = board.look(&holder, &claims, &[]);
        drop(board);
        match taken {
            Ok(()) => Ok(Claimed { swarms: self, holder }),
            Err(why) => {
                crews.job_ended(&holder);
                Err(why)
            }
        }
    }

    /// `landKeep(d, decided, recovered)`: `recovered` is the intent of a Keep whose entries landed before the app was stopped.
    pub(super) fn land_keep(
        &self,
        d: &Draft,
        decided: &JournalEntry,
        recovered: Option<&JournalEntry>,
    ) -> Result<String, String> {
        if Self::is_chapter(d) {
            return self.land_chapter(d, decided);
        }
        let waits = |why: &str, wait_for: &str| self.waits(d, WAITING, why, wait_for, Some(decided));
        if !self.on() {
            return waits(OFF_LANDS, READ);
        }
        if self.0.home.sitting(&d.deck) {
            return waits("the deck's exam is sitting: the Keep waits until it ends", SITTING);
        }
        let checks = d.after().iter().any(checked_kind);
        if checks && self.no_cards() {
            return self.waits_for_cards(d, Some(decided));
        }
        if checks && self.0.home.engine_busy() {
            return waits("the engine is busy, so the check at Keep cannot run: the Keep waits", ENGINE);
        }
        let _claimed = match self.claim(format!("swarm-keep/{}/{}", d.campaign, d.id), &d.deck) {
            Ok(claimed) => claimed,
            Err(why) => {
                let why = format!("the playbook is being written by another job ({why}): the Keep waits");
                return waits(&why, CLAIM);
            }
        };
        // The switch read again with the claim held: a Keep never lands after Heavy Swarm was turned off.
        if !self.on() {
            return waits(OFF_LANDS, READ);
        }
        // And the deck: deleted while the advisor was asked, its playbook is never made again.
        if held(&self.0.gone).contains(&d.deck) {
            return self.deck_went(d);
        }
        if recovered.is_none()
            && let Some(said) = self.held_by_a_rule(d, decided)?
        {
            return Ok(said);
        }
        let d = Draft { decided: None, wait_for: String::new(), ..d.clone() };
        match recovered {
            Some(intent) => self.recover_held(&d, decided, intent),
            None => self.keep_held(&d, decided),
        }
    }

    /// The deck's rules asked once more as a Keep is carried out, an entry's or a chapter's (B1706): the person may have made one while the
    /// advisor thought, or the Keep waited. What one refuses is held for them, with what was thought of it. What was said then, or none
    /// where nothing refuses it.
    pub(super) fn held_by_a_rule(&self, d: &Draft, decided: &JournalEntry) -> Result<Option<String>, String> {
        let claims = claims(d);
        let Some(broken) = self.0.home.ruled(&d.deck, &claims) else {
            return self.waits(d, WAITING, NO_RULES, READ, Some(decided)).map(Some);
        };
        let refusal = |(id, why): (String, String)| Refusal { gate: G14, words: format!("{id}: {why}"), op: Some(id) };
        let each = broken.into_iter().flat_map(|(id, all)| all.into_iter().map(move |why| (id.clone(), why)));
        let gates: Vec<Refusal> = each.map(refusal).collect();
        if gates.is_empty() {
            return Ok(None);
        }
        self.kept_with_the_rules(d, &gates);
        let mut reasons = refused(&gates, entry_of(d, JournalOutcome::Held)).reasons;
        reasons.extend(decided.reasons.iter().cloned());
        let line = JournalEntry {
            outcome: JournalOutcome::Held,
            // The gate's word, whoever said Keep: that the person held it is never said in their name.
            by: DecidedBy { gate: G14.to_string(), person: String::new(), ..decided.by.clone() },
            reasons,
            reverses: None,
            agrees: None,
            ..decided.clone()
        };
        self.settle(d, HELD, line)?;
        Ok(Some("Held for you: a rule of this deck made since refuses it.".to_string()))
    }

    /// `deckGone(d)`: nothing is kept of a draft whose deck was deleted.
    pub(super) fn deck_went(&self, d: &Draft) -> Result<String, String> {
        self.save_draft(&Draft { state: UNDONE.to_string(), ..d.clone() })?;
        Ok("The deck was deleted: nothing is kept for it.".to_string())
    }

    /// `recoverHeld(d, decided, intent)`: read again under the claim, its lines checked as any Keep's; gone since, it is judged
    /// afresh.
    fn recover_held(&self, d: &Draft, decided: &JournalEntry, intent: &JournalEntry) -> Result<String, String> {
        let Some(stored) = self.stored(&d.deck) else {
            return self.waits(d, WAITING, "the playbook could not be read at Keep: the draft waits", READ, None);
        };
        if !keep_apply::landed(&stored, &intent.undo) {
            let why = "its Keep's entries changed while it waited: judged again";
            return self.waits(d, WAITING, why, READ, None);
        }
        let ids = intent.undo.iter().map(|c| c.id.clone()).collect();
        self.prove_and_settle(d, decided, &Landed { undo: intent.undo.clone(), items: intent.items.clone(), ids })
    }

    fn keep_held(&self, d: &Draft, decided: &JournalEntry) -> Result<String, String> {
        let Some(stored) = self.stored(&d.deck) else {
            let why = "the playbook could not be read at Keep: the draft waits";
            return self.waits(d, WAITING, why, READ, Some(decided));
        };
        let applied = match keep_apply::apply(&stored, d, self.now()) {
            Ok(applied) => applied,
            Err(why) => {
                self.settle(d, REFUSED, refusal(decided, G7, why.clone()))?;
                return Ok(format!("Refused: {why}"));
            }
        };
        // Waiting with its decision before the intent is journalled: an end of the app between the save and the check leaves a
        // draft that is taken up again, never a held or undone one whose entries are in the playbook.
        let (undo, items) = (applied.undo.clone(), applied.items());
        self.save_draft(&Draft {
            state: WAITING.to_string(),
            decided: Some(decided.clone()),
            wait_for: READ.to_string(),
            waited_at: 0,
            ..d.clone()
        })?;
        let mut reasons = vec![KEEPING.to_string()];
        reasons.extend(decided.reasons.iter().cloned());
        let intent = JournalEntry {
            outcome: JournalOutcome::Waiting,
            reasons,
            undo: undo.clone(),
            items: items.clone(),
            ..decided.clone()
        };
        // No Keep without its intent on the disk: nothing has been written of it yet.
        self.journal_now(&d.campaign, intent)?;
        // Nothing landed where it is not written: its intent stands beside a playbook without it, and it is judged again.
        let why = match self.0.sleep.save(&stored, &applied.book) {
            Ok(true) => None,
            Ok(false) => Some("the playbook was written by another hand at Keep: the draft waits".to_string()),
            Err(why) => Some(format!("the playbook could not be written at Keep ({why}): the draft waits")),
        };
        if let Some(why) = why {
            return self.waits(d, WAITING, &why, READ, Some(decided));
        }
        let ids = applied.ids.into_iter().map(|(_, id)| id).collect();
        let decided = JournalEntry { items: items.clone(), ..decided.clone() };
        self.prove_and_settle(d, &decided, &Landed { undo, items, ids })
    }

    /// `takeBack(why)`: a Keep's entries out again; not, when they cannot be, which is said and the draft held: never
    /// journalled as kept by a later judging.
    fn take_back(&self, d: &Draft, decided: &JournalEntry, landed: &Landed, why: &str) -> Result<bool, String> {
        let held = |why: String| {
            let line = JournalEntry {
                outcome: JournalOutcome::Held,
                by: by_gate(G10),
                reasons: vec![why],
                undo: landed.undo.clone(),
                items: landed.items.clone(),
                reverses: None,
                agrees: None,
                ..decided.clone()
            };
            self.journal_now(&d.campaign, line)?;
            self.save_draft(&Draft { state: HELD.to_string(), ..d.clone() })?;
            Ok(false)
        };
        let taken =
            self.taken_out(&d.deck, |now| keep_apply::undo(now, &keep_apply::checked_since(Some(now), &landed.undo)));
        match taken {
            None => held(format!("{why}, and the playbook could not be read to take it back out")),
            Some(Ok(())) => Ok(true),
            Some(Err(err)) => held(format!("{why}, and it could not be taken back out cleanly: {err}")),
        }
    }

    /// `deck`'s playbook written as `back` makes it from what it holds, read again where another hand wrote it meanwhile; none
    /// when it cannot be read.
    pub(super) fn taken_out(
        &self,
        deck: &str,
        back: impl Fn(&Playbook) -> Result<Playbook, String>,
    ) -> Option<Result<(), String>> {
        for _ in 0..TRIES {
            let now = self.stored(deck)?;
            match back(&now).and_then(|book| self.0.sleep.save(&now, &book)) {
                Ok(true) => return Some(Ok(())),
                Ok(false) => {}
                Err(why) => return Some(Err(why)),
            }
        }
        Some(Err("the playbook is being written by another hand".to_string()))
    }

    /// `proveAndSettle(…)`: the check run again at Keep on the stored entries, which writes each one's check. A line it does not
    /// prove is taken back out and the draft refused; when it cannot run, the Keep is taken back and the draft waits.
    fn prove_and_settle(&self, d: &Draft, decided: &JournalEntry, landed: &Landed) -> Result<String, String> {
        let kept = self.stored(&d.deck);
        let of = |id: &String| kept.as_ref().and_then(|b| b.entry(id)).cloned();
        let run: Vec<Play> = landed.ids.iter().filter_map(of).filter(checked_kind).collect();
        if !run.is_empty() {
            let most = usize::try_from(line_check::MOST).unwrap_or(1);
            // A line's check is on its entry; a decision and a ruling have a record of their own beside the playbook.
            let ids = |line: bool| -> Vec<String> {
                run.iter().filter(|p| (p.kind == Kind::Line) == line).map(|p| p.id.clone()).collect()
            };
            let (lines, others) = (ids(true), ids(false));
            let mut refused: Vec<String> =
                lines.chunks(most).filter_map(|chunk| self.0.home.check(&d.deck, chunk).refused).collect();
            refused.extend(others.chunks(most).filter_map(|chunk| self.0.home.prove(&d.deck, chunk).refused));
            let after = self.stored(&d.deck);
            let states = if others.is_empty() { None } else { self.brain(&d.deck).map(|view| view.states) };
            let stands = |id: &String| {
                let known = Known { entries: &run, states: states.as_deref().unwrap_or_default() };
                run.iter().find(|p| p.id == *id).is_some_and(|p| known.proven(p))
            };
            let proven = |id: &&String| {
                if lines.contains(id) {
                    after.as_ref().and_then(|b| b.entry(id)).is_some_and(Play::checked)
                } else {
                    stands(id)
                }
            };
            let unproven: Vec<&str> =
                lines.iter().chain(&others).filter(|id| !proven(id)).map(String::as_str).collect();
            if let Some(why) = refused.first().filter(|_| !unproven.is_empty()) {
                if !self.take_back(d, decided, landed, "the check at Keep could not run")? {
                    return Ok(
                        "Held: the check at Keep could not run, and the Keep could not be taken back.".to_string()
                    );
                }
                let why = format!("the check at Keep could not run ({}): the Keep waits", take(why, 160));
                let wait_for = if self.0.home.engine_busy() { ENGINE } else { DECK };
                return self.waits(d, WAITING, &why, wait_for, Some(decided));
            }
            if !unproven.is_empty() {
                let why = format!("the check at Keep did not prove {}", unproven.join(", "));
                if !self.take_back(d, decided, landed, &why)? {
                    return Ok("Held: the check failed and the Keep could not be taken back.".to_string());
                }
                self.settle(d, REFUSED, refusal(decided, G10, why.clone()))?;
                return Ok(format!("Refused: {why}."));
            }
        }
        let undo = keep_apply::checked_since(self.stored(&d.deck).as_ref(), &landed.undo);
        self.settle(d, KEPT, JournalEntry { outcome: JournalOutcome::Kept, undo, ..decided.clone() })?;
        Ok(if decided.reverses.is_some() {
            "Kept.".to_string()
        } else {
            format!("Kept by the advisor: {}.", landed.ids.join(", "))
        })
    }
}

/// `CHECKED_KINDS`: what a Keep is held to a check of.
fn checked_kind(p: &Play) -> bool {
    DraftKind::of_play(p.kind).checked()
}
