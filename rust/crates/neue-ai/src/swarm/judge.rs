//! The advisor's Keep (`Swarms.judge`): one draft judged at a time, in the order they arrive: the code's gates first, whose refusal
//! is final, then the advisor, then the playbook ([`super::land`]), each outcome one line of the journal. A draft that must wait
//! says why once, and is judged again only when what it waited on has changed.

use std::collections::BTreeMap;

use neue_core::ai::crew::crew_review::EntryChange;
use neue_core::ai::lint::claim::{self, Claim};
use neue_core::ai::playbook::matchup_words;
use neue_core::ai::playbook::playbook::{Play, Playbook};
use neue_core::ai::playbook::playbook_ids;
use neue_core::ai::seminar::seminar::{self, Seminar};
use neue_core::ai::seminar::seminar_codec;
use neue_core::ai::swarm::campaign_decisions;
use neue_core::ai::swarm::campaign_log::{CampaignEntry, kinds};
use neue_core::ai::swarm::keep::chapter;
use neue_core::ai::swarm::keep::conflicts;
use neue_core::ai::swarm::keep::draft::{
    self, AWAITING_KEEPER, Draft, DraftOp, HELD, Held, READ, REFUSED, SETTLED, WAITING, Who, wait_ready,
};
use neue_core::ai::swarm::keep::keep_apply;
use neue_core::ai::swarm::keep::keep_gates::{self, Brain, Context, Refusal};
use neue_core::ai::swarm::keep::keep_journal::{self, DecidedBy, JournalEntry, JournalOutcome};
use neue_core::ai::swarm::keep::keeper_brief::{self, MOST_CARDS, MOST_RELATED, Shown};
use neue_core::ai::swarm::keep::keeper_calibration;
use neue_core::ai::swarm::keep::keeper_pick;
use neue_core::ai::swarm::keep::keeper_verdict::{self, Outcome};
use neue_core::ai::swarm::keep::{seminar_cite, unit_job};
use neue_core::ai::web::one_line;
use neue_core::kotlin;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;

use super::keeper::KeeperRun;
use super::study::Cut;
use super::unit::distinct;
use super::{HAND, Swarms, held};
use crate::crews::hosted::Stopped;
use crate::crews::take;
use crate::remote::kept;
use crate::sleep::Sight;

/// `CAMPAIGN_UNREADABLE`: its drafts are held, never refused for good.
pub const CAMPAIGN_UNREADABLE: &str =
    "its campaign's file could not be read, so its scope cannot be checked: its drafts are held for you";
const OFF_WAITS: &str = "Heavy Swarm is off: the draft waits.";

const NO_BRAIN: &str = "the deck's brain could not be read whole, so the gates cannot run: the draft waits";

/// `NO_CARDS`: why a draft waits while the app has not read its cards.
const NO_CARDS: &str = "the app is still reading its cards: the draft waits";

/// `KeepJournal`'s words for a draft: its kind, its title, what it holds; the outcome is whoever's that decides.
pub(super) fn entry_of(d: &Draft, outcome: JournalOutcome) -> JournalEntry {
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let passed = d.runs.iter().filter(|r| r.ok).count();
    JournalEntry {
        unit: d.unit.clone(),
        kind: d.kind.clone(),
        deck: d.deck.clone(),
        against: d.against.clone(),
        resource: d.resource.clone(),
        title: keep_journal::title(d),
        summary: format!("{} change{}, {passed} run{} passed", d.ops.len(), s(d.ops.len()), s(passed)),
        outside: d.outside.clone(),
        writer: d.writer.clone(),
        read: d.read.clone(),
        ..JournalEntry::new(0, 0, &d.campaign, &d.id, outcome)
    }
}

/// A draft's gates' refusals as its journal line gives them.
pub(super) fn refused(gates: &[Refusal], base: JournalEntry) -> JournalEntry {
    JournalEntry {
        by: DecidedBy { gate: gates.first().map(|g| g.gate.to_string()).unwrap_or_default(), ..DecidedBy::default() },
        reasons: gates.iter().take(6).map(|g| take(&g.to_string(), 300)).collect(),
        ..base
    }
}

/// Whether an id this Keep was to add was given to another draft's since: then it never landed, and what stands under the id is
/// that one's. The playbook only counts past an id once it holds it (B462).
fn given_away(journal: &[JournalEntry], intent: &JournalEntry) -> bool {
    let adds = |e: &JournalEntry, id: &str| e.undo.iter().any(|c| c.before.is_none() && c.id == id);
    let later = journal.iter().filter(|e| e.n > intent.n && e.draft != intent.draft);
    later.into_iter().any(|e| intent.undo.iter().any(|c| c.before.is_none() && adds(e, &c.id)))
}

/// Whether what stands under the ids of a Keep that `landed` is the Keep's own, edited since or not. An id with a print of the
/// entry's words in it is given to no other; one of before, a number alone, may have been given to somebody else's entry when the
/// Keep never came to the playbook, so there the entry has to read as the Keep set it.
fn its_own(stored: &Playbook, intent: &JournalEntry) -> bool {
    let plain = |c: &EntryChange| c.before.is_none() && playbook_ids::shared(&c.id);
    !intent.undo.iter().any(plain) || keep_apply::stands(stored, &intent.undo)
}

/// Why a draft is held whose Keep the app ended in, where what stands under its entry's id reads otherwise.
const NOT_AS_KEPT: &str = "the app ended while this was being kept, and the playbook's entry under its id does not read as it was kept: it may be your own. Held for you";

/// `d`'s Keep under way whose entries are in the playbook.
fn landed<'a>(journal: &'a [JournalEntry], d: &Draft, stored: &Playbook) -> Option<&'a JournalEntry> {
    let intent = keep_journal::keeping(journal, &d.id)?;
    (keep_apply::landed(stored, &intent.undo) && !given_away(journal, intent)).then_some(intent)
}

/// The decision `d` was settled by though its own file never came to say so: the app ended between the journal's line and the
/// draft's. None for one that is to be judged: nothing decided yet, or the person's word on that line is still to land.
fn settled_by<'a>(journal: &'a [JournalEntry], d: &Draft) -> Option<&'a JournalEntry> {
    let last = journal.iter().rev().find(|e| e.draft == d.id && e.agrees.is_none())?;
    let theirs = d.decided.as_ref().and_then(|mine| mine.reverses) == Some(last.n);
    (last.outcome != JournalOutcome::Waiting && !theirs).then_some(last)
}

impl Swarms {
    /// `judge(campaign, id)`: a draft judged now, and its outcome in words.
    ///
    /// # Errors
    ///
    /// It was stopped, or what it came to could not be written down: the draft waits as it did.
    pub fn judge(&self, campaign: &str, id: &str, stop: &Stop) -> Result<String, Cut> {
        let _turn = self.0.judging.enter(stop)?;
        let Some(d) = self.draft(campaign, id) else { return Ok(format!("No draft {id}.")) };
        if SETTLED.contains(&d.state.as_str()) {
            return Ok(format!("Draft {id} is already {}.", d.state));
        }
        if held(&self.0.gone).contains(&d.deck) {
            return Ok(self.deck_went(&d)?);
        }
        self.judge_now(&d, stop)
    }

    /// `waits(d, state, why, waitFor, decided)`: a draft that waits, and why, said once in the journal: a waiting line decides
    /// nothing. `decided` is a decision already made that lands once it may, never asked again.
    pub(super) fn waits(
        &self,
        d: &Draft,
        state: &str,
        why: &str,
        wait_for: &str,
        decided: Option<&JournalEntry>,
    ) -> Result<String, String> {
        self.save_draft(&Draft {
            state: state.to_string(),
            wait_for: wait_for.to_string(),
            waited_at: self.now(),
            decided: decided.cloned(),
            ..d.clone()
        })?;
        if !keep_journal::said_waiting(&self.journal_known(&d.campaign)?, &d.id, why) {
            let line = JournalEntry { reasons: vec![why.to_string()], ..entry_of(d, JournalOutcome::Waiting) };
            self.journal_now(&d.campaign, line)?;
        }
        let mut words = why.to_string();
        if let Some(first) = words.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        Ok(words + ".")
    }

    /// `settle(d, state, e)`: the journal's line, and the draft settled by it.
    ///
    /// # Errors
    ///
    /// One of the two could not be written. Without its line it is not settled.
    pub(super) fn settle(&self, d: &Draft, state: &str, e: JournalEntry) -> Result<(), String> {
        let entry = self.journal_now(&d.campaign, e)?;
        self.save_draft(&Draft {
            state: state.to_string(),
            entry: entry.n,
            decided: None,
            wait_for: String::new(),
            ..d.clone()
        })
    }

    /// `noCards()`: whether the app has not read its cards yet, or its window has closed: nothing is judged by them then, or a
    /// right siding is refused for good.
    pub(super) fn no_cards(&self) -> bool {
        self.0.home.cards().cards().is_empty()
    }

    /// `waitsForCards(d, decided)`: until the cards are read, and judged at the next look after that.
    pub(super) fn waits_for_cards(&self, d: &Draft, decided: Option<&JournalEntry>) -> Result<String, String> {
        self.waits(d, WAITING, NO_CARDS, "", decided)
    }

    /// `readyAgain(d)`: whether a waiting draft may be judged again now.
    pub(super) fn ready_again(&self, d: &Draft) -> bool {
        if self.no_cards() {
            return false;
        }
        let resource = format!("playbook:{}", d.deck);
        let claim = held(self.0.crews.board())
            .holders()
            .iter()
            .any(|(_, claims)| claims.iter().any(|c| c.write && c.resource == resource));
        let now = Held { engine: self.0.home.engine_busy(), claim, sitting: self.0.home.sitting(&d.deck) };
        wait_ready(&d.wait_for, d.waited_at, self.now(), now)
    }

    /// `refuseApart(refused, gates)`: the refused part of a draft written and journalled before the rest goes on without it: the app
    /// closing in between finds the draft whole again, and what it then sets apart under the same name is this one, never a second.
    fn refuse_apart(&self, part: Draft, gates: &[Refusal]) -> Result<(), String> {
        let first = part.id.clone();
        let mut d = Draft { state: REFUSED.to_string(), ..part };
        let mut n = 1;
        while self.draft(&d.campaign, &d.id).is_some_and(|there| there.ops != d.ops) {
            n += 1;
            d.id = format!("{first}-{n}");
        }
        self.save_draft(&d)?;
        self.kept_with_the_rules(&d, gates);
        let journal = self.journal_known(&d.campaign)?;
        match settled_by(&journal, &d) {
            Some(said) => self.save_draft(&Draft { entry: said.n, ..d }),
            None => self.settle(&d, REFUSED, refused(gates, entry_of(&d, JournalOutcome::Refused))),
        }
    }

    /// What the deck's rules refused of a draft, kept with them where nothing else refused it.
    pub(super) fn kept_with_the_rules(&self, d: &Draft, gates: &[Refusal]) {
        let mut all = claims(d);
        all.retain(|(id, _)| {
            let mut of = gates.iter().filter(|r| r.op.as_ref() == Some(id)).peekable();
            of.peek().is_some() && of.all(|r| r.gate == keep_gates::G14)
        });
        // Each where it would stand.
        let store = if Self::is_chapter(d) { "guide" } else { "playbook" };
        for (id, _) in &mut all {
            *id = format!("{store}:{id}");
        }
        if !all.is_empty() {
            self.0.home.rules_refused(&d.deck, &all, &format!("draft:{}/{}", d.campaign, d.id));
        }
    }

    fn settled_already(&self, d: &Draft, by: &JournalEntry) -> Result<String, String> {
        let (state, entry) = (by.outcome.word().to_string(), by.n);
        let said = format!("Draft {} is already {state}.", d.id);
        self.save_draft(&Draft { state, entry, decided: None, wait_for: String::new(), ..d.clone() })?;
        Ok(said)
    }

    fn finish_keep(&self, d: &Draft, intent: &JournalEntry) -> Result<String, String> {
        let reasons = intent.reasons.iter().skip(1).cloned().collect();
        let decided = JournalEntry { reasons, ..intent.clone() };
        self.land_keep(d, &decided, Some(intent))
    }

    /// `finishDecided(campaign, id)`: a waiting draft whose decision was made and never written down whole, since the app ended in
    /// the middle: finished, whatever has become of its campaign (B481). One that is not decided is left as it is: nobody is
    /// asked. Whether it was one.
    pub(super) fn finish_decided(&self, campaign: &str, id: &str, stop: &Stop) -> Result<bool, Cut> {
        let _turn = self.0.judging.enter(stop)?;
        let Some(d) = self.draft(campaign, id).filter(|d| !SETTLED.contains(&d.state.as_str())) else {
            return Ok(false);
        };
        let journal = self.journal_known(campaign)?;
        if let Some(by) = settled_by(&journal, &d) {
            self.settled_already(&d, by)?;
            return Ok(true);
        }
        let Some(stored) = self.stored(&d.deck) else { return Ok(false) };
        let Some(intent) = landed(&journal, &d, &stored).filter(|intent| its_own(&stored, intent)) else {
            return Ok(false);
        };
        self.finish_keep(&d, intent)?;
        Ok(true)
    }

    fn judge_now(&self, d: &Draft, stop: &Stop) -> Result<String, Cut> {
        if !self.on() {
            return Ok(OFF_WAITS.to_string());
        }
        // Decided, and the app ended before its draft said so: settled by that line, never judged or kept again.
        let journal = self.journal_known(&d.campaign)?;
        if let Some(by) = settled_by(&journal, d) {
            return Ok(self.settled_already(d, by)?);
        }
        let decided = d.decided.clone();
        let waits = |why: &str| self.waits(d, WAITING, why, READ, decided.as_ref());
        let Some(stored) = self.stored(&d.deck) else {
            return Ok(waits(&format!("the playbook of {} could not be read: the draft waits", d.deck))?);
        };
        // A Keep the app was stopped in between its save and its journal: its entries are there, so it is checked as any Keep is
        // and settled, never applied twice and never journalled as kept without its check.
        if let Some(intent) = landed(&journal, d, &stored) {
            if its_own(&stored, intent) {
                return Ok(self.finish_keep(d, intent)?);
            }
            // Edited since, or somebody else's under the same number: nobody can tell which, so it is not said to
            // be the advisor's, nor kept a second time beside it.
            let line = JournalEntry { reasons: vec![NOT_AS_KEPT.to_string()], ..entry_of(d, JournalOutcome::Held) };
            self.settle(d, HELD, line)?;
            return Ok("Held for you: its entry does not read as it was kept.".to_string());
        }
        // A campaign whose file cannot be read has no scope to check: held for the person, and said once in its log.
        if !d.campaign.starts_with(HAND) && self.campaign(&d.campaign).is_none() {
            if !self.log_known(&d.campaign)?.iter().any(|e| e.why == CAMPAIGN_UNREADABLE) {
                let said = CampaignEntry { why: CAMPAIGN_UNREADABLE.to_string(), ..self.entry(kinds::FAILED) };
                self.append(&d.campaign, said)?;
            }
            let line =
                JournalEntry { reasons: vec![CAMPAIGN_UNREADABLE.to_string()], ..entry_of(d, JournalOutcome::Held) };
            self.settle(d, HELD, line)?;
            return Ok("Held for you: its campaign's file could not be read.".to_string());
        }
        let cards = self.0.home.cards();
        if cards.cards().is_empty() {
            return Ok(self.waits_for_cards(d, decided.as_ref())?);
        }
        if Self::is_chapter(d) {
            return self.judge_chapter(d, &stored, stop);
        }
        let Some(mut gates) = self.gates(d, &stored, &cards) else { return Ok(waits(NO_BRAIN)?) };
        // The entries that fail alone are refused alone (B1394), and the rest judged again; a draft already decided on stays whole.
        let mut rest = d.clone();
        while decided.is_none()
            && let Some((bad, stays)) = keep_gates::apart(&rest, &gates)
        {
            self.refuse_apart(bad, &gates)?;
            self.save_draft(&stays)?;
            rest = stays;
            let Some(again) = self.gates(&rest, &stored, &cards) else {
                return Ok(self.waits(&rest, WAITING, NO_BRAIN, READ, None)?);
            };
            gates = again;
        }
        // Of one decided on, the rules are asked as it lands.
        gates.retain(|r| decided.is_none() || r.gate != keep_gates::G14);
        let d = &rest;
        let base = entry_of(d, JournalOutcome::Refused);
        if let Some(first) = gates.first() {
            self.kept_with_the_rules(d, &gates);
            self.settle(d, REFUSED, refused(&gates, base))?;
            return Ok(format!("Refused by {first}"));
        }
        // A decision already made, the advisor's or the person's, lands as it is: the advisor is never asked twice.
        if let Some(decided) = &d.decided {
            return Ok(self.land_keep(d, decided, None)?);
        }
        if let Some(said) = self.held_by_class(d, &base)? {
            return Ok(said);
        }
        let brief = self.brief_of(d, &stored, &journal);
        self.ask_the_advisor(d, &brief, base, stop)
    }

    /// A class the person's checks paused holds its drafts for them: what was said, or none where it is not paused.
    pub(super) fn held_by_class(&self, d: &Draft, base: &JournalEntry) -> Result<Option<String>, String> {
        let cls = keeper_calibration::of(base);
        if !self.paused_classes(&d.campaign)?.contains(&cls.id()) {
            return Ok(None);
        }
        let why = format!("{} is paused by your checks: held for you", cls.words());
        let line = JournalEntry { outcome: JournalOutcome::Held, reasons: vec![why], ..base.clone() };
        self.settle(d, HELD, line)?;
        Ok(Some("Held for you: its class is paused.".to_string()))
    }

    fn brief_of(&self, d: &Draft, stored: &Playbook, journal: &[JournalEntry]) -> (String, keeper_verdict::Facts) {
        let named = distinct(d.after().iter().flat_map(Play::all_cards));
        let cards: Vec<String> = named.iter().map(|c| kotlin::lowercase(c)).collect();
        let on_them = |p: &&Play| p.all_cards().iter().any(|c| cards.contains(&kotlin::lowercase(c)));
        let related: Vec<&Play> = stored.entries.iter().filter(on_them).take(MOST_RELATED).collect();
        let texts: Vec<(String, String)> = named.iter().take(MOST_CARDS).filter_map(|n| self.0.home.card(n)).collect();
        // The person's reasons when they reversed the advisor on drafts of the same kind: precedents, their words.
        let cls = keeper_calibration::of(&entry_of(d, JournalOutcome::Waiting));
        // `unitBriefOf(d)`: the job its unit had, its opponent by its deck's name, and the deck's list.
        let them = Some(&d.against).filter(|id| !kotlin::is_blank(id)).and_then(|id| self.0.home.deck_name(id));
        let index = self.0.home.cards();
        let name = |id| index.by_id(id).map(|c| c.name.clone());
        let list = self.0.home.deck(&d.deck).map(|deck| unit_job::list(&deck, &name)).unwrap_or_default();
        let shown = Shown {
            unit_brief: &unit_job::words(
                &d.unit_kind,
                &take(&one_line::of(&them.unwrap_or_default(), one_line::MAX, false), 80),
            ),
            deck: &list,
            candidates: &conflicts::candidates(d, stored),
            related: &related,
            cards: &texts,
            precedents: &keeper_calibration::precedents(journal, cls),
            omitted: conflicts::omitted(d, stored),
            ..Shown::default()
        };
        keeper_brief::of(d, &shown)
    }

    /// The keeper's order: one whose provider fails is passed over for the next; when none answers the draft waits, never held,
    /// which would be a decision nobody made. Two advisors for a draft from outside: one of them failing is a Hold.
    pub(super) fn ask_the_advisor(
        &self,
        d: &Draft,
        brief: &(String, keeper_verdict::Facts),
        base: JournalEntry,
        stop: &Stop,
    ) -> Result<String, Cut> {
        let mut tried: Vec<String> = Vec::new();
        let left = |tried: &[String]| -> Vec<Who> {
            let mut all = self.keeper_candidates(&d.campaign);
            all.retain(|c| !tried.contains(&c.connection));
            all
        };
        let waits = |why: &str| self.waits(d, AWAITING_KEEPER, why, READ, d.decided.as_ref());
        let (pick, runs) = loop {
            if !self.on() {
                return Ok(OFF_WAITS.to_string());
            }
            let pick = match keeper_pick::choose(d, &left(&tried)) {
                Ok(pick) => pick,
                Err(why) => return Ok(waits(&format!("waiting for the advisor: {why}"))?),
            };
            let mut runs = Vec::new();
            for keeper in &pick.keepers {
                runs.push(self.one_advisor(d, brief, keeper, stop)?);
            }
            let failed: Vec<&KeeperRun> = runs.iter().filter(|r| r.failed).collect();
            if failed.is_empty() {
                break (pick, runs);
            }
            let said = failed.iter().map(|r| take(&r.verdict.void, 200)).collect::<Vec<_>>().join(", ");
            self.0.home.note(&format!("an advisor failed on {}: {said}", d.id));
            // Turned off between the two: that is no failure of theirs, and it waits.
            if !self.on() {
                return Ok(OFF_WAITS.to_string());
            }
            if d.outside_sourced() && pick.keepers.len() >= 2 {
                let why = "one of its two advisors failed, and an outside-sourced draft needs both: held for you";
                let by =
                    DecidedBy { keepers: runs.into_iter().map(|r| r.verdict.keeper).collect(), ..DecidedBy::default() };
                let reasons = vec![why.to_string()];
                self.settle(d, HELD, JournalEntry { outcome: JournalOutcome::Held, by, reasons, ..base })?;
                return Ok("Held for you: one of its two advisors failed.".to_string());
            }
            let out = pick.keepers.iter().zip(&runs).filter(|(_, run)| run.failed).map(|(k, _)| k.connection.clone());
            tried.extend(out);
            // No other after this one: it waits, and is tried again later, not at every tick.
            if left(&tried).is_empty() {
                return Ok(waits("every advisor failed just now: tried again later")?);
            }
        };
        let verdicts: Vec<_> = runs.into_iter().map(|r| r.verdict).collect();
        let (outcome, why) = keeper_verdict::combine(&verdicts, d.outside_sourced());
        let mut reasons: Vec<String> = verdicts.iter().flat_map(|v| v.reasons.clone()).take(8).collect();
        // Why it waits comes before what its advisor thought of it: the progress chapter tells the first.
        if why == keeper_verdict::ONE_MAKER {
            reasons.insert(0, why.clone());
        } else if !kotlin::is_blank(&why) {
            reasons.push(why.clone());
        }
        let decided = JournalEntry {
            by: DecidedBy { keepers: verdicts.iter().map(|v| v.keeper.clone()).collect(), ..DecidedBy::default() },
            reasons,
            relied: distinct(verdicts.iter().flat_map(|v| v.relied.clone())),
            sure: verdicts.iter().map(|v| v.sure).min().unwrap_or(0),
            same_model: pick.same_model,
            ..base
        };
        Ok(match outcome {
            Outcome::Undo => {
                self.settle(d, draft::UNDONE, JournalEntry { outcome: JournalOutcome::Undone, ..decided })?;
                "Undone by the advisor.".to_string()
            }
            Outcome::Hold => {
                self.settle(d, HELD, JournalEntry { outcome: JournalOutcome::Held, ..decided })?;
                // A hold raised: the progress chapter says so now, not at the cycle's end.
                if let Some(c) = self.campaign(&d.campaign) {
                    self.say_unwritten(self.write_progress(&c, false));
                }
                let why = if kotlin::is_blank(&why) { "the advisor held it" } else { &why };
                format!("Held for you: {why}.")
            }
            Outcome::Keep => self.land_keep(d, &JournalEntry { outcome: JournalOutcome::Kept, ..decided }, None)?,
        })
    }

    /// One advisor on exactly the connection and the model the pick chose, what it cost in the campaign's log.
    fn one_advisor(
        &self,
        d: &Draft,
        brief: &(String, keeper_verdict::Facts),
        keeper: &Who,
        stop: &Stop,
    ) -> Result<KeeperRun, Stopped> {
        let Some(on) = self.connections().into_iter().find(|c| c.id == keeper.connection) else {
            let gone = "the advisor's connection is gone".to_string();
            return Ok(KeeperRun::failed(gone, Who::default(), neue_core::ai::chat::Usage::default(), true));
        };
        let on = pinned(on, &keeper.model);
        let run = self.verdict(d, brief, &on, stop)?;
        // Its verdict stands whatever the log says of its cost, as in Kotlin.
        self.say_unwritten(self.spent_on(&d.campaign, &on, &run.usage, !run.priced, "the advisor"));
        Ok(run)
    }

    /// The gates' refusals (`gateContext`, `KeepGates.judge`): the store as kept, and the deck's brain whole as Sleep reads it.
    /// None when the brain cannot be read: they fail closed, and the draft waits. Whoever asks has seen that there are `cards`.
    pub(super) fn gates(&self, d: &Draft, stored: &Playbook, cards: &CardIndex) -> Option<Vec<Refusal>> {
        let sight: Sight = self.0.sleep.sight(&d.deck)?;
        let read = |v: &_| sight.read(v);
        let mut view = sight.view.clone();
        view.book = stored.clone();
        let states = read(&view).0.states;
        // Against what the draft does not say of itself: its campaign's own deck, or the one its hand campaign is named for. A
        // draft that names another deck fails.
        let deck = self.campaign(&d.campaign).map(|c| c.deck);
        let deck = deck.or_else(|| (Self::hand_campaign(&d.deck) == d.campaign).then(|| d.deck.clone()));
        let scope: Vec<String> = deck.map(|deck| format!("playbook:{deck}")).into_iter().collect();
        // A seminar cited, as it is on this desk.
        let mut cited: BTreeMap<String, Seminar> = BTreeMap::new();
        for source in d.after().iter().flat_map(|p| &p.sources) {
            if let Some(cite) = seminar_cite::parse(&source.ref_, &source.note)
                && !cited.contains_key(&cite.seminar)
                && let path = seminar::path(&d.deck, &cite.seminar)
                // One that is there and does not read cannot be held to: the draft waits, and is never refused for it.
                && let Some(s) = seminar_codec::read(kept(&*self.0.files, &path).ok()?.as_deref())
            {
                cited.insert(cite.seminar, s);
            }
        }
        let exam = |r: &str| r.starts_with("exam:") || r.starts_with("sitting:") || self.0.home.held_out(&d.deck, r);
        let home = &self.0.home;
        let broken = home.ruled(&d.deck, &claims(d))?;
        let rules = |id: &str| broken.iter().find(|(of, _)| of == id).map(|(_, said)| said.clone()).unwrap_or_default();
        let across: Vec<Deck> =
            Some(&d.against).filter(|id| !kotlin::is_blank(id)).and_then(|id| home.deck(id)).into_iter().collect();
        Some(matchup_words::on(home.deck(&d.deck).as_ref(), &across, cards, |held| {
            let context = Context {
                stored,
                sources: &[],
                held_out: &exam,
                scope: &scope,
                states: &states,
                now: self.now(),
                seminars: &|id| cited.get(id),
                brain: Some(Brain { view: &sight.view, read: &read }),
                matchups: Some(*held),
                rules: Some(&rules),
            };
            keep_gates::judge(d, &context)
        }))
    }

    /// `keeperCandidates(campaign)`: this desk's connections as the pick weighs them: in the campaign's keeper order when it has
    /// one, then the panel's first and the rest. An order the person set is the whole list of who may decide.
    #[must_use]
    pub fn keeper_candidates(&self, campaign: &str) -> Vec<Who> {
        let (all, c) = (self.connections(), self.campaign(campaign));
        let order = c.as_ref().and_then(|c| c.failover.0.iter().find(|(role, _)| role == "keeper"));
        let step = |s: &neue_core::ai::swarm::campaign::RouteStep| {
            all.iter().find(|c| c.id == s.connection).map(|on| pinned(on.clone(), &s.model))
        };
        let mut ordered: Vec<AiConnection> = order.map_or_else(Vec::new, |(_, o)| o.iter().filter_map(step).collect());
        if !c.is_some_and(|c| c.orders_set) {
            let rest = self.0.app.chosen().into_iter().chain(all.iter().cloned());
            let known: Vec<String> = ordered.iter().map(|c| c.id.clone()).collect();
            ordered.extend(rest.filter(|c| !known.contains(&c.id)));
        }
        let mut out: Vec<Who> = Vec::new();
        for c in ordered {
            if !out.iter().any(|w| w.connection == c.id) {
                out.push(Who::new(&c.id, &c.provider, &c.model));
            }
        }
        out
    }

    /// A line for a campaign's log, dated now; [`Self::append`] numbers it.
    pub(super) fn entry(&self, kind: &str) -> CampaignEntry {
        super::campaigns::entry(0, self.now(), kind)
    }
}

/// `connection` on `model`, where one is named.
pub(super) fn pinned(connection: AiConnection, model: &str) -> AiConnection {
    if kotlin::is_blank(model) { connection } else { AiConnection { model: model.to_string(), ..connection } }
}

/// `CampaignDecisions.why(words)`.
pub(super) fn short(words: &str) -> String {
    campaign_decisions::why(Some(words))
}

/// A draft's entries, or what its chapter says anew, as the deck's rules are asked of them, by their ids. A run of the draft's own that passed proves its entry; and
/// whether a ruling was looked up was asked as the unit wrote it, by what its tools had answered.
pub(super) fn claims(d: &Draft) -> Vec<(String, Claim)> {
    if chapter::is(d) {
        let of = |op: &DraftOp| chapter::claims(op).into_iter().map(|(_, c)| (op.id.clone(), c)).collect::<Vec<_>>();
        return d.ops.iter().flat_map(of).collect();
    }
    let one = |op: &DraftOp| {
        let play = draft::play(Some(&op.after))?;
        let ran = play.checked() || !d.passing(op).is_empty();
        // The unit's own look-ups are kept with its draft.
        let looked = d.evidence.iter().map(|s| (s.tool.as_str(), s.content.as_str()));
        let ruled = claim::looked_up(looked, &play.all_cards());
        Some((op.id.clone(), claim::of_run(&play, &ruled, ran)))
    };
    d.ops.iter().filter_map(one).collect()
}
