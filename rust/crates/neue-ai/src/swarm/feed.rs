//! Heavy Swarm as the person's phone and the progress chapter are shown it (`Swarms.feed`): the classes the advisor is held to
//! and which are paused, the day's spot check, and every campaign with its newest decisions, bounded: words and states only.

use std::sync::atomic::Ordering;

use neue_core::ai::swarm::campaign::RouteStep;
use neue_core::ai::swarm::campaign_log::{CampaignEntry, CampaignView, kinds};
use neue_core::ai::swarm::failover::{self, for_review};
use neue_core::ai::swarm::keep::draft::{AWAITING_KEEPER, HELD, REFUSED, WAITING};
use neue_core::ai::swarm::keep::keep_journal::{self, JournalEntry, JournalOutcome};
use neue_core::ai::swarm::keep::keeper_calibration::{self, Reading};
use neue_core::ai::swarm::keep::keeper_pick;
use neue_core::ai::swarm::rests;
use neue_core::ai::swarm::swarm_feed::{self, CampaignCard, ClassCard, DraftStatus, MOST_DRAFTS, Row, SwarmFeed};
use neue_core::ai::usage::spend;
use neue_core::kotlin;
use neue_core::kotlinx::Map;

use super::review::CLASS_KIND;
use super::study::waits;
use super::{Swarms, held};

/// What was decided, as the journal lists it: `waiting` lines are said and decide nothing, so none is here.
const KINDS: [JournalOutcome; 4] =
    [JournalOutcome::Kept, JournalOutcome::Undone, JournalOutcome::Held, JournalOutcome::Refused];

/// The advisor's journal as it is shown ([`Swarms::decided`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Decided {
    /// What is shown, the newest first.
    pub shown: Vec<JournalEntry>,
    /// How many stand in all: more than `shown` says so.
    pub all: usize,
    /// How many of each kind, of all of them.
    pub counts: [(JournalOutcome, usize); 4],
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

fn standing<'a>(all: &'a [JournalEntry], draft: &str) -> Option<&'a JournalEntry> {
    keep_journal::standing(all).into_iter().find(|s| s.draft == draft)
}

impl Swarms {
    /// `classReadings(campaign)`: its calibration classes as they read now: the person's resumes lift a pause from before them,
    /// and one they paused by hand stays paused until they resume it. What the feed, the progress chapter and the Keep all read.
    ///
    /// # Errors
    ///
    /// The log or the journal is there and does not read: which are paused is not known, which is not none.
    pub fn class_readings(&self, campaign: &str) -> Result<Vec<Reading>, String> {
        let (log, all) = (self.log_known(campaign)?, self.journal_known(campaign)?);
        let of_class: Vec<&CampaignEntry> = log.iter().filter(|e| e.kind == CLASS_KIND).collect();
        let mut resumed: Vec<(String, i64)> = Vec::new();
        for e in of_class.iter().filter(|e| e.why == "resume") {
            match resumed.iter_mut().find(|(cls, _)| *cls == e.part) {
                Some((_, at)) => *at = e.at.max(*at),
                None => resumed.push((e.part.clone(), e.at)),
            }
        }
        let last_at = |at: i64| all.iter().filter(|e| e.at <= at).map(|e| e.n).max().unwrap_or(0);
        let resumed: Vec<(String, i32)> = resumed.into_iter().map(|(cls, at)| (cls, last_at(at))).collect();
        // `maxBy { it.n }`: the first of those with the greatest number.
        let by_hand = |id: &str| {
            let mine = of_class.iter().filter(|e| e.part == id);
            let last = mine.fold(
                None,
                |best: Option<&&CampaignEntry>, e| {
                    if best.is_some_and(|b| b.n >= e.n) { best } else { Some(e) }
                },
            );
            last.is_some_and(|e| e.why == "pause")
        };
        let bar = self.campaign(campaign).map_or(0.85, |c| c.bar);
        let mut out = keeper_calibration::read(&all, bar, &resumed);
        for r in out.iter_mut().filter(|r| !r.paused) {
            if by_hand(&r.cls.id()) {
                r.paused = true;
                r.why = "you paused it".to_string();
            }
        }
        Ok(out)
    }

    /// `pausedClasses(campaign)`: by the person's checks, or by their own word, until resumed.
    ///
    /// # Errors
    ///
    /// As [`Self::class_readings`]'s.
    pub fn paused_classes(&self, campaign: &str) -> Result<Vec<String>, String> {
        let all = self.class_readings(campaign)?;
        Ok(all.into_iter().filter(|r| r.paused).map(|r| r.cls.id()).collect())
    }

    /// `spot(campaign)`: today's spot check, drawn once a day and kept in the campaign's log, so that what the person does to a
    /// drawn entry never moves the draw under their phone. What they had looked at when it was drawn is never drawn.
    #[must_use]
    pub fn spot(&self, campaign: &str) -> Vec<i32> {
        let Some(c) = self.campaign(campaign) else { return Vec::new() };
        let day = self.0.home.local(self.now()).day;
        let log = self.log(campaign);
        if let Some(e) = log.iter().rev().find(|e| e.kind == kinds::SPOT && e.target == day) {
            return e.drafts.iter().filter_map(|n| kotlin::to_int_or_null(n)).collect();
        }
        let all = self.journal(campaign);
        let looked: Vec<i32> = keeper_calibration::reviews(&all).iter().map(|(e, _)| e.n).collect();
        let most = usize::try_from(c.spot_check).unwrap_or(0);
        let drawn: Vec<i32> =
            keeper_calibration::sample(&all, &c.id, &day, most, &looked).iter().map(|e| e.n).collect();
        if !drawn.is_empty() {
            let drafts = drawn.iter().map(ToString::to_string).collect();
            // Drawn and not written down, it would be another draw the next time it is asked: none until it is.
            if let Err(why) = self.append(campaign, CampaignEntry { target: day, drafts, ..self.entry(kinds::SPOT) }) {
                self.0.home.note(&why);
                return Vec::new();
            }
        }
        drawn
    }

    /// `feed()`: as a paired phone is shown it, read now. Never on the window's thread.
    #[must_use]
    pub fn feed(&self) -> SwarmFeed {
        let mut out = SwarmFeed { at: self.now(), ..SwarmFeed::default() };
        for c in self.all_campaigns() {
            let (v, all): (CampaignView, _) = (self.view(&c.id), self.journal(&c.id));
            let rows = keep_journal::decisions(&all).collect::<Vec<_>>();
            let reversed: Vec<i32> = all.iter().filter_map(|e| e.reverses).collect();
            for e in swarm_feed::shown(&rows, &keep_journal::standing(&all), &reversed) {
                out.journal.push(row(&all, e));
            }
            let mut drafts = self.drafts_of(&c.id);
            let waiting = drafts.iter().filter(|d| waits(d)).count();
            let review = rests::page(v.state, for_review::held(&drafts), &self.log(&c.id));
            drafts.retain(|d| [WAITING, AWAITING_KEEPER, HELD, REFUSED].contains(&d.state.as_str()));
            let past = drafts.len().saturating_sub(MOST_DRAFTS);
            out.drafts.extend(drafts.iter().skip(past).map(|d| DraftStatus {
                campaign: c.id.clone(),
                draft: d.id.clone(),
                title: keep_journal::title(d),
                outcome: d.state.clone(),
                entry: d.entry,
                chapter: String::new(),
            }));
            for r in self.class_readings(&c.id).unwrap_or_default() {
                let mut card = ClassCard {
                    cls: r.cls.id(),
                    words: r.words(),
                    paused: r.paused,
                    print: String::new(),
                    campaign: c.id.clone(),
                };
                card.print = swarm_feed::print_class(&card);
                out.classes.push(card);
            }
            let stands = keep_journal::standing(&all);
            let mut spot = self.spot(&c.id);
            spot.sort_unstable();
            spot.dedup();
            let counts = keep_journal::counts(&all).into_iter().map(|(o, n)| (o.word().to_string(), count(n)));
            let mut card = CampaignCard {
                id: c.id.clone(),
                name: c.name.clone(),
                deck: c.deck.clone(),
                state: v.state.to_string(),
                running: count(v.running().count()),
                queued: count(v.queued().count()),
                spot,
                waiting: count(waiting),
                held: count(stands.iter().filter(|e| e.outcome == JournalOutcome::Held).count()),
                spend: self.today(&c),
                providers: String::new(),
                counts: Map(counts.collect()),
                print: String::new(),
                targets: self.targets(&c),
                review,
            };
            card.print = swarm_feed::print_campaign(&card);
            out.campaigns.push(card);
        }
        out.orders = self.orders().into_iter().map(|(name, _)| name).collect();
        *held(&self.0.feed) = Some(out.clone());
        out
    }

    /// `shownFeed()`: for the window's thread: the last one read, and another read started off it, one at a time; none until the
    /// first is read, which is not the same as nothing there. What a phone signs is checked against [`Self::feed`], never
    /// against this.
    #[must_use]
    pub fn shown_feed(&self) -> Option<SwarmFeed> {
        if !self.0.reading.swap(true, Ordering::SeqCst) {
            let own = self.clone();
            self.off_the_window("the feed", move || {
                let _ = own.feed();
                own.0.reading.store(false, Ordering::SeqCst);
                own.0.home.changed();
            });
        }
        held(&self.0.feed).clone()
    }

    /// `standing`, as the advisor's journal shows it: every campaign's decisions as they stand, the newest first, `most` of them
    /// and every one that is held whatever its age, with how many there are of each kind. Kotlin shows the newest 200 and leaves
    /// an older held one out of reach.
    #[must_use]
    pub fn decided(&self, most: usize) -> Decided {
        let mut all: Vec<JournalEntry> = Vec::new();
        for campaign in self.campaign_ids() {
            all.extend(keep_journal::standing(&self.journal(&campaign)).into_iter().cloned());
        }
        all.sort_by_key(|e| std::cmp::Reverse(e.at));
        let of = |outcome: JournalOutcome| all.iter().filter(|e| e.outcome == outcome).count();
        let counts = KINDS.map(|outcome| (outcome, of(outcome)));
        let count = all.len();
        let shown = all.into_iter().enumerate().filter(|(at, e)| *at < most || e.outcome == JournalOutcome::Held);
        Decided { shown: shown.map(|(_, e)| e).collect(), all: count, counts }
    }

    /// `orders()`: the failover orders saved on the desk, by name: what a phone may name. Connections only, never a key.
    #[must_use]
    pub fn orders(&self) -> Vec<(String, Vec<RouteStep>)> {
        let all = self.connections();
        let first = |maker: &str| {
            let of =
                |c: &&neue_core::stored::generated::AiConnection| keeper_pick::maker(&c.provider, &c.model) == maker;
            let (theirs, others): (Vec<_>, Vec<_>) = all.iter().partition(of);
            theirs.into_iter().chain(others).map(|c| RouteStep::new(&c.id, "")).collect::<Vec<_>>()
        };
        let plans = all
            .iter()
            .filter(|c| spend::is_plan(&c.provider) && !self.0.crews.traces().by_key(c))
            .map(|c| RouteStep::new(&c.id, ""))
            .collect();
        let named = [("Claude first", first("anthropic")), ("OpenAI first", first("openai")), ("Plans only", plans)];
        let kept = named.into_iter().filter(|(_, steps)| !steps.is_empty());
        kept.map(|(name, steps)| (name.to_string(), steps)).collect()
    }

    /// `rowOf(campaign, n)`: an entry's row as it is shown now, with its draft's standing decision: what a phone's signature must
    /// match.
    #[must_use]
    pub fn row_of(&self, campaign: &str, n: i32) -> Option<Row> {
        let all = self.journal(campaign);
        all.iter().find(|e| e.n == n).map(|e| row(&all, e))
    }

    /// `today(c)`: today's spend against a campaign's line, in words.
    #[must_use]
    pub fn today(&self, c: &neue_core::ai::swarm::campaign::Campaign) -> String {
        let day = self.0.home.local(self.now()).day;
        self.day_words(c, failover::warn_words(&failover::warn_read(&self.view(&c.id), &day, c.warn_at)))
    }
}

fn row(all: &[JournalEntry], e: &JournalEntry) -> Row {
    let reversed = all.iter().any(|r| r.reverses == Some(e.n));
    swarm_feed::row(e, &keeper_calibration::of(e).id(), reversed, standing(all, &e.draft))
}
