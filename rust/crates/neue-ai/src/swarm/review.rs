//! The person's review of what the advisor decided: a decision reversed, agreed with or withdrawn, at the desk or by a phone's
//! signature over what it showed; their marks, the order its units start on, and a class of drafts paused or resumed.

use neue_core::ai::operator_words;
use neue_core::ai::remote::remote_messages::STEER_MARKS;
use neue_core::ai::swarm::campaign_log::{CampaignEntry, kinds};
use neue_core::ai::swarm::keep::chapter;
use neue_core::ai::swarm::keep::draft::{Draft, HELD, KEPT, REFUSED, UNDONE};
use neue_core::ai::swarm::keep::held_over;
use neue_core::ai::swarm::keep::keep_apply;
use neue_core::ai::swarm::keep::keep_gates;
use neue_core::ai::swarm::keep::keep_journal::{self, DESK, JournalEntry, JournalOutcome, OPERATOR, Reversal};
use neue_core::ai::swarm::keep::keeper_calibration;
use neue_core::ai::swarm::steer::{self, WRONG};
use neue_core::ai::swarm::swarm_feed;
use neue_core::kotlin;
use neue_net::live::Stop;

use super::Swarms;
use super::judge::claims;
use super::study::waits;
use crate::crews::hosted::Stopped;
use crate::crews::take;

/// `STALE`: said when a phone's signed screen no longer matches the desk.
pub const STALE: &str = "That decision is not as your phone showed it: open the journal again. If this keeps happening, update Neue on your phone.";
/// Said of an answer to what was decided before it came.
const MEANWHILE: &str = "It was decided meanwhile, so nothing was changed.";
/// `CLASS_KIND`: a class paused or resumed by the person, in the campaign's log.
pub const CLASS_KIND: &str = "class";

/// Whose word it is.
#[derive(Debug, Clone, Copy, Default)]
pub struct Said<'a> {
    /// The device it was given on: [`DESK`], a phone's.
    pub device: &'a str,
    /// Their words.
    pub why: &'a str,
    /// Whether the decision was in the day's spot check.
    pub sampled: bool,
}

/// What a decision is reversed to: [`JournalOutcome::Kept`] or [`JournalOutcome::Undone`].
struct Of<'a> {
    campaign: &'a str,
    draft: Draft,
    standing: JournalEntry,
    all: Vec<JournalEntry>,
    by: Said<'a>,
}

impl Of<'_> {
    fn reversal(&self, to: JournalOutcome, now: i64) -> JournalEntry {
        let Said { device, why, sampled } = self.by;
        let by = Reversal { device, why, sampled, ..Reversal::default() };
        keep_journal::reversal(&self.all, &self.standing, to, now, by)
    }
}

impl Swarms {
    /// `reverse(campaign, n, to, device, why, sampled, print)`: the person reverses a decision. A reversed Keep takes its entries
    /// back out if the store allows, and says what was built on it; a reversed Undo or Hold runs the gates on today's stores
    /// before it applies: the person's word never lifts one. `print` is a phone's signature, held to the row as it is now.
    ///
    /// # Errors
    ///
    /// It was stopped while it waited its turn.
    pub fn reverse(
        &self,
        (campaign, n): (&str, i32),
        to: JournalOutcome,
        by: Said<'_>,
        print: Option<&str>,
        stop: &Stop,
    ) -> Result<String, Stopped> {
        let stale = || {
            // A decision that moved since is refused, never applied on top of what the phone showed.
            let print = print?;
            match self.row_of(campaign, n) {
                None => Some(format!("No entry {n}.")),
                Some(row) => (row.print != print).then(|| STALE.to_string()),
            }
        };
        self.reverse_if((campaign, n), to, by, &stale, stop)
    }

    /// [`Swarms::reverse`], where `not` has nothing against it once it is its turn: what it says is the answer, and nothing is
    /// decided.
    ///
    /// # Errors
    ///
    /// It was stopped while it waited its turn.
    pub fn reverse_if(
        &self,
        (campaign, n): (&str, i32),
        to: JournalOutcome,
        by: Said<'_>,
        not: &dyn Fn() -> Option<String>,
        stop: &Stop,
    ) -> Result<String, Stopped> {
        let _turn = self.0.judging.enter(stop)?;
        if let Some(why) = not() {
            return Ok(why);
        }
        Ok(self
            .reverse_now(campaign, n, to, by)
            .unwrap_or_else(|why| format!("Not all of it could be written down: {why}")))
    }

    /// The person's yes or no to the draft that entry `n` held over for them, as the tray asked it ([`held_over`]): a Keep through the same gates as
    /// [`Self::reverse`]'s, or an Undo. What came of it in words; nothing is done where it is asked no more. What could not be carried out, and is
    /// asked still, is an error.
    ///
    /// # Errors
    ///
    /// It was stopped while it waited its turn.
    pub fn answer(
        &self,
        (campaign, n): (&str, i32),
        keep: bool,
        by: Said<'_>,
        stop: &Stop,
    ) -> Result<Result<String, String>, Stopped> {
        let held = |draft: &str| {
            let d = self.draft(campaign, draft)?;
            held_over::of(&self.journal(campaign), &d).map(|e| e.n)
        };
        let Some(draft) = self.journal(campaign).into_iter().find(|e| e.n == n).map(|e| e.draft) else {
            return Ok(Err(MEANWHILE.to_string()));
        };
        let to = if keep { JournalOutcome::Kept } else { JournalOutcome::Undone };
        let not = || (held(&draft) != Some(n)).then(|| MEANWHILE.to_string());
        let said = self.reverse_if((campaign, n), to, by, &not, stop)?;
        Ok(if said == MEANWHILE || held(&draft).is_some() { Err(said) } else { Ok(said) })
    }

    fn reverse_now(&self, campaign: &str, n: i32, to: JournalOutcome, by: Said<'_>) -> Result<String, String> {
        let all = self.journal_known(campaign)?;
        let Some(e) = all.iter().find(|e| e.n == n) else { return Ok(format!("No entry {n}.")) };
        let standing = keep_journal::standing(&all).into_iter().find(|s| s.draft == e.draft).unwrap_or(e).clone();
        let gone = || Ok(format!("The draft of entry {n} is gone."));
        let Some(mut d) = self.draft(campaign, &e.draft) else { return gone() };
        let word = standing.outcome.word();
        // The person's own Keep still waiting to land is theirs to withdraw: it goes back to where it stood, and lands no more.
        let waiting = d.decided.as_ref().is_some_and(|decided| decided.reverses.is_some()) && waits(&d);
        if to != JournalOutcome::Kept && waiting {
            // Never while it is landing: its entries may be in the playbook already.
            if keep_journal::keeping(&all, &d.id).is_some() {
                return Ok(format!("Your Keep of entry {n} is landing now: undo it once it has."));
            }
            let back = match standing.outcome {
                JournalOutcome::Undone => UNDONE,
                JournalOutcome::Refused => REFUSED,
                JournalOutcome::Kept => KEPT,
                _ => HELD,
            };
            self.save_draft(&Draft { state: back.to_string(), decided: None, wait_for: String::new(), ..d.clone() })?;
            let Some(now) = self.draft(campaign, &d.id) else { return gone() };
            d = now;
            if to == standing.outcome {
                return Ok(format!("Your Keep is withdrawn before it landed: entry {n} stays {word}."));
            }
        }
        if to == standing.outcome {
            return Ok(format!("Entry {n} is already {word}."));
        }
        // A held one whose Keep could not be taken back left its entries in the playbook: undoing it takes them out, or says it
        // could not, never "Undone" with them still there.
        let undoes = to == JournalOutcome::Undone;
        let left = undoes
            && standing.outcome == JournalOutcome::Held
            && !standing.undo.is_empty()
            && self.stored(&d.deck).is_none_or(|book| keep_apply::left_in(&book, &standing.undo));
        let writes = (undoes && standing.outcome == JournalOutcome::Kept) || to == JournalOutcome::Kept || left;
        let of = Of { campaign, draft: d, standing, all, by };
        if !writes {
            if !undoes {
                return Ok(format!("Entry {n} is {word}: keep it or undo it."));
            }
            self.undone(&of)?;
            return Ok("Undone.".to_string());
        }
        if self.0.home.sitting(&of.draft.deck) {
            return Ok("The deck's exam is sitting, and reads the playbook: try again once it ends.".to_string());
        }
        if to == JournalOutcome::Kept {
            return self.keep_by_hand(&of);
        }
        // Never waited for: busy, the person is told to try again.
        match self.claim(format!("swarm-keep/{campaign}/{}", of.draft.id), &of.draft.deck) {
            Ok(_claimed) => self.undo_keep(&of),
            Err(why) => Ok(format!("The playbook is being written by another job: try again in a moment. ({why})")),
        }
    }

    /// The journal's line for an undo of the person's, and the draft settled by it.
    fn undone(&self, of: &Of<'_>) -> Result<(), String> {
        let line = self.journal_now(of.campaign, of.reversal(JournalOutcome::Undone, self.now()))?;
        self.save_draft(&Draft { state: UNDONE.to_string(), entry: line.n, ..of.draft.clone() })
    }

    /// `undoKeep(…)`: a Keep's entries out again, if the store allows, and what was built on it said.
    fn undo_keep(&self, of: &Of<'_>) -> Result<String, String> {
        let taken = if Self::is_chapter(&of.draft) {
            Some(self.undo_chapter(&of.draft))
        } else {
            self.taken_out(&of.draft.deck, |now| keep_apply::undo(now, &of.standing.undo))
        };
        let Some(taken) = taken else { return Ok("The playbook cannot be read.".to_string()) };
        if let Err(err) = taken {
            // The held line keeps the undo it could not apply: a later Keep sees that its entries are still there.
            let why = format!("{} — could not undo cleanly: {err}", of.by.why);
            let by = Reversal {
                device: of.by.device,
                why: &why,
                undo: of.standing.undo.clone(),
                items: of.standing.items.clone(),
                sampled: false,
            };
            let line = keep_journal::reversal(&of.all, &of.standing, JournalOutcome::Held, self.now(), by);
            self.journal_now(of.campaign, line)?;
            self.save_draft(&Draft { state: HELD.to_string(), ..of.draft.clone() })?;
            return Ok(format!("Could not undo cleanly: {err}"));
        }
        self.undone(of)?;
        let built = keep_journal::built_on(&of.all, of.standing.n);
        if built.is_empty() {
            return Ok("Undone.".to_string());
        }
        let built: Vec<String> = built.iter().map(ToString::to_string).collect();
        Ok(format!("Undone. Built on it: entries {} — they are flagged to check again.", built.join(", ")))
    }

    /// `keepByHand(…)`: the person keeps what the advisor undid or held: the gates run again on today's stores, and its lines are
    /// checked again on the stored entries, as the advisor's Keep is.
    fn keep_by_hand(&self, of: &Of<'_>) -> Result<String, String> {
        if self.0.home.deck_is_gone(&of.draft.deck) {
            return Ok("Not kept: its deck is not in the library any more. The draft stays as it is.".to_string());
        }
        if chapter::is(&of.draft) {
            return self.chapter_by_hand(&of.draft, &of.reversal(JournalOutcome::Kept, self.now()));
        }
        let Some(stored) = self.stored(&of.draft.deck) else { return Ok("The playbook cannot be read.".to_string()) };
        // An undo that failed left its entries in the playbook: keeping it again would write them twice.
        let last = keep_journal::last_undo(&of.all, &of.draft.id);
        if keep_apply::still_in(&stored, &of.standing.undo) || keep_apply::still_in(&stored, last) {
            return Ok(
                "Not kept: its entries are still in the playbook from before. Undo them there first.".to_string()
            );
        }
        let cards = self.0.home.cards();
        if cards.cards().is_empty() {
            let why = "Not kept: the app is still reading its cards, so the gates cannot run. Try again in a moment.";
            return Ok(why.to_string());
        }
        let Some(gates) = self.gates(&of.draft, &stored, &cards) else {
            return Ok("Not kept: the deck's brain could not be read whole, so the gates cannot run.".to_string());
        };
        // A rule made of a mistake is the person's own word, and their Keep is a newer one: it stops the rule. It is theirs alone to
        // give, and lifts no other gate.
        if !gates.is_empty() && gates.iter().all(|r| r.gate == keep_gates::G14) && of.by.device != OPERATOR {
            self.0.home.rules_outvoted(&of.draft.deck, &claims(&of.draft));
        } else if let Some(first) = gates.first() {
            return Ok(format!("Not kept: {first} still refuses it, and your word does not lift a gate."));
        }
        // Their decision, carried as theirs through any wait: it lands as their reversal, never as one the advisor makes.
        self.land_keep(&of.draft, &of.reversal(JournalOutcome::Kept, self.now()), None)
    }

    /// `reverseBatch(campaign, ns, to, device, why, print, sampled)`: up to twenty decisions reversed together, signed over their
    /// rows as shown; each is checked again with its turn held, so one that moved meanwhile is refused alone.
    ///
    /// # Errors
    ///
    /// It was stopped between two of them.
    pub fn reverse_batch(
        &self,
        campaign: &str,
        ns: &[i32],
        to: JournalOutcome,
        (device, why): (&str, &str),
        (print, sampled): (&str, &[i32]),
        stop: &Stop,
    ) -> Result<String, Stopped> {
        let rows: Option<Vec<_>> = ns.iter().map(|n| self.row_of(campaign, *n)).collect();
        let Some(rows) = rows else { return Ok("Not every one of those decisions is here.".to_string()) };
        if swarm_feed::batch_print(&rows) != print {
            return Ok(STALE.to_string());
        }
        let mut said = Vec::new();
        for (n, row) in ns.iter().zip(&rows) {
            let by = Said { device, why, sampled: sampled.contains(n) };
            said.push(format!("{n}: {}", self.reverse((campaign, *n), to, by, Some(&row.print), stop)?));
        }
        Ok(said.join("\n"))
    }

    /// `agreeSigned(campaign, n, device, sampled, print)`: a phone's agreement, signed over the row it showed.
    ///
    /// # Errors
    ///
    /// Why not, in words.
    pub fn agree_signed(
        &self,
        campaign: &str,
        n: i32,
        (device, sampled): (&str, bool),
        print: &str,
        stop: &Stop,
    ) -> Result<String, String> {
        let _turn = self.0.judging.enter(stop).map_err(|Stopped| "Stopped.")?;
        let row = self.row_of(campaign, n).ok_or_else(|| format!("No decision {n} in that campaign."))?;
        if row.print != print {
            return Err(STALE.to_string());
        }
        self.agree(campaign, n, device, sampled)?;
        Ok("Agreed.".to_string())
    }

    /// `agree(campaign, n, device, sampled)`: the person opened a decision and agreed with it: a line of its own.
    ///
    /// # Errors
    ///
    /// It was not written down.
    pub fn agree(&self, campaign: &str, n: i32, device: &str, sampled: bool) -> Result<(), String> {
        let all = self.journal_known(campaign)?;
        let Some(e) = all.iter().find(|e| e.n == n) else { return Ok(()) };
        let device = if device.is_empty() { DESK } else { device };
        self.journal_now(campaign, keep_journal::agreement(&all, e, device, self.now(), sampled)).map(|_| ())
    }

    /// `steer(campaign, deck, target, mark, words)`: a mark from the person: a line of the campaign's log, and a WRONG with words
    /// kept as their own correction in the playbook, their words and never reworded.
    #[must_use]
    pub fn steer(&self, campaign: &str, deck: &str, target: &str, mark: &str, words: &str) -> String {
        let Some(c) = self.campaign(campaign) else { return format!("No campaign {campaign} on this desk.") };
        if c.deck != deck {
            return "That campaign studies another deck.".to_string();
        }
        if !STEER_MARKS.contains(&mark) {
            return format!("No mark '{mark}'.");
        }
        if !self.targets(&c).iter().any(|t| t.id == target) {
            let named = take(target, 80);
            return format!("Nothing called '{named}' is studied in that campaign: choose one of its parts.");
        }
        let line = CampaignEntry {
            target: take(target, 200),
            part: mark.to_string(),
            why: take(words, 2_000),
            cycle: self.view(campaign).cycle,
            ..self.entry(kinds::STEER)
        };
        let e = match self.append(campaign, line) {
            Ok(e) => e,
            Err(why) => return format!("Not marked: it could not be written down. {why}"),
        };
        // Claude's words at the desk are Claude's, and never kept as the person's.
        if mark == WRONG && !kotlin::is_blank(words) && !operator_words::is_led(words) {
            let draft = steer::correction(words, target, e.n, &self.0.home.local(e.at).day);
            let said = self.0.home.correct(deck, &draft);
            // Said as kept only when the playbook holds them, never from the call alone.
            let note = format!("steer:{}", e.n);
            let kept = self.stored(deck).is_some_and(|book| {
                book.entries
                    .iter()
                    .any(|p| Some(&p.title) == draft.title.as_ref() && p.sources.iter().any(|s| s.note == note))
            });
            return if kept {
                "Marked wrong; your words are kept as your own.".to_string()
            } else {
                format!("Marked wrong. Your words could not be kept in the playbook: {said}")
            };
        }
        format!("Marked {}.", kotlin::lowercase(mark))
    }

    /// `route(campaign, order)`: a saved order named by the person: units start on it from now; running ones finish where they are.
    #[must_use]
    pub fn route(&self, campaign: &str, order: &str) -> String {
        let Some(mut c) = self.campaign(campaign) else { return format!("No campaign {campaign} on this desk.") };
        let orders = self.orders();
        let Some((_, steps)) = orders.iter().find(|(name, _)| name == order) else {
            return format!("No order called '{order}' is saved on this desk.");
        };
        for role in ["worker", "keeper"] {
            match c.failover.0.iter_mut().find(|(of, _)| of == role) {
                Some((_, was)) => was.clone_from(steps),
                None => c.failover.0.push((role.to_string(), steps.clone())),
            }
        }
        if let Err(why) = self.save_campaign(&c) {
            return format!("Units start as before: '{order}' could not be written down. {why}");
        }
        format!("Units start on '{order}' from now.")
    }

    /// `cls(campaign, cls, op)`: a class paused or resumed by the person: a line of the campaign's log, never a threshold moved.
    #[must_use]
    pub fn class(&self, campaign: &str, cls: &str, op: &str) -> String {
        if self.campaign(campaign).is_none() {
            return format!("No campaign {campaign} on this desk.");
        }
        let Some(k) = keeper_calibration::of_id(cls) else { return format!("No class '{cls}'.") };
        let words = k.words();
        let line = CampaignEntry { part: k.id(), why: op.to_string(), ..self.entry(CLASS_KIND) };
        if let Err(why) = self.append(campaign, line) {
            return format!("{words}: as before, since it could not be written down. {why}");
        }
        if op == "resume" { format!("{words}: the advisor decides again.") } else { format!("{words}: held for you.") }
    }
}
