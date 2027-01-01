//! One step of a campaign's loop (`SwarmCampaigns.tick`): a cycle begun when one is due, the drafts that waited judged again once
//! what they waited on has changed, and the free lanes filled: the seminar first, then units queued before, then the
//! allocation's. A unit is a thread of the loop's: its failure is logged, and is never its siblings' or the loop's end.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::Scope;
use std::time::Duration;

use neue_core::ai::swarm::brief::{self, For};
use neue_core::ai::swarm::campaign::{Campaign, PAUSED, RUNNING};
use neue_core::ai::swarm::campaign_decisions as decisions;
use neue_core::ai::swarm::campaign_log::{CampaignEntry, UNIT_QUEUED, UnitView, kinds};
use neue_core::ai::swarm::failover::{self, Choice, Conn, Out, PATIENCE_MS, for_review};
use neue_core::ai::swarm::gap_board::{self, GapBoard};
use neue_core::ai::swarm::keep::draft::{Draft, OPEN, UNDONE, WAITING};
use neue_core::ai::swarm::keep::keep_journal::JournalOutcome;
use neue_core::ai::swarm::progress_chapter;
use neue_core::ai::swarm::rate::allocation;
use neue_core::ai::swarm::rate::competency::Rating;
use neue_core::ai::swarm::rate::parts::{self, FIELD, MATCHUP, PLAN, Part, SIDING};
use neue_core::ai::swarm::rests;
use neue_core::ai::swarm::steer;
use neue_core::ai::tool_tiers::ALLOW;
use neue_core::ai::web::one_line;
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;

use super::judge::{pinned, short};
use super::places::Room;
use super::scheduler::{CHAPTER, CHECK, Filling, SEMINAR_READ};
use super::study::{Cut, Runs, SETTLED, UnitRan, waits};
use super::{Local, Moment, Swarms, held};
use crate::crews::uuid;

/// `Rests.NO_PLAN`: why a cycle in which every part rests asks for no plan.
const NO_PLAN: &str = "no plan this cycle: every part rests";
/// Why one in which every part is marked Enough asks for none either.
const ENOUGH_ALL: &str = "no plan this cycle: every part is marked Enough";
/// Why a cycle has no plan.
const NO_PLANNER: &str = "no plan this cycle: no connection that decides can be asked now";

/// How many units of a part may wait for a connection that is out before no more is queued for it.
const MOST_WAIT: usize = 3;
/// How long a campaign waits for the app's cards before the person is told.
const NO_CARDS_MS: i64 = 5 * 60_000;

/// Told apart where the system gave no random number.
static UNITS: AtomicU64 = AtomicU64::new(0);

fn conn(c: &AiConnection) -> Conn {
    Conn { id: c.id.clone(), provider: c.provider.clone(), model: c.model.clone() }
}

fn rated<'a>(ratings: &'a [(String, Rating)], part: &str) -> Option<&'a Rating> {
    ratings.iter().find(|(id, _)| id == part).map(|(_, r)| r)
}

/// A unit until its end is written down, or it is queued again ([`super::campaigns::Campaigns::ending`]).
struct Ending<'a>(&'a Swarms, &'a str);

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        held(&self.0.0.campaigns.ending).remove(self.1);
    }
}

impl Swarms {
    /// `quiet(c)`: whether its quiet hours hold now: no model is asked in them, not a unit's, the advisor's or the planner's.
    fn quiet(&self, c: &Campaign) -> bool {
        c.quiet.is_some_and(|q| q.quiet(self.0.home.local(self.now()).hour))
    }

    /// Whether no model is asked for it now: its quiet hours, or its amount for the day is spent.
    fn asks_nobody(&self, c: &Campaign) -> bool {
        self.quiet(c) || self.day_is_over(c)
    }

    /// `reviewTurn(c)`: enough drafts wait for the person to say so, or no longer ([`for_review`]): a line of its log, and one quiet
    /// note as it begins; it goes on all the same. The line is written first: with none of it kept the note would come again at every step.
    fn review_turn(&self, c: &Campaign) -> Result<(), String> {
        let waiting = for_review::held(&self.drafts_of(&c.id));
        let Some(turn) = for_review::turn(&self.log_known(&c.id)?, waiting) else { return Ok(()) };
        let (words, most) = (for_review::words(RUNNING, waiting), for_review::MOST);
        self.append(&c.id, CampaignEntry { why: words.clone(), ..self.entry(turn) })?;
        if words.is_empty() {
            self.0.home.note(&format!("campaign {}: fewer than {most} drafts wait for review", c.id));
        } else {
            self.0.home.note(&format!("campaign {}: {waiting} drafts to review", c.id));
            let name = &c.name;
            self.tells(&c.id, &format!("{name}. {words}. It goes on meanwhile."));
        }
        Ok(())
    }

    /// Whether `c` waits for the app's cards, which are read a moment after it opens. Where they do not come, for the first start had no
    /// network, the person is told once (LATER 70): a campaign that does nothing says nothing else.
    fn waits_for_the_cards(&self, c: &Campaign) -> bool {
        let mut waits = held(&self.0.campaigns.no_cards);
        if !self.no_cards() {
            waits.remove(&c.id);
            return false;
        }
        let (since, told) = waits.entry(c.id.clone()).or_insert_with(|| (self.now(), false));
        if !*told && self.now().wrapping_sub(*since) >= NO_CARDS_MS {
            *told = true;
            self.0.home.note(&format!("campaign {}: waits, for the app has no cards", c.id));
            let words = format!(
                "{} waits: the app has no cards yet. They come with a network: \u{201c}Refresh the card pool\u{201d} in the palette asks for them again.",
                c.name
            );
            self.tells(&c.id, &words);
        }
        true
    }

    /// `tick(scope, c, v)`.
    pub(super) fn tick<'s>(&self, scope: &'s Scope<'s, '_>, c: &Campaign, stop: &Stop) -> Result<(), Cut> {
        // Nothing is rated, checked or paid for by cards that are not there: every checked line would read as stale, its part's
        // rating stay low after, and what was written wait all the same.
        // First of all, for units work on in quiet hours too.
        if self.day_ends(c)? || self.quiet(c) || self.waits_for_the_cards(c) {
            return Ok(());
        }
        self.review_turn(c)?;
        let log = self.log_known(&c.id)?;
        let began = log.iter().rev().find(|e| e.kind == kinds::CYCLE_BEGAN).map(|e| e.at);
        let lasts = i64::from(c.cycle_hours) * 3_600_000;
        if began.is_none_or(|at| self.now().wrapping_sub(at) >= lasts) {
            self.cycle(c, stop)?;
        } else if !held(&self.0.campaigns.cycle).contains_key(&c.id) {
            // After a restart the open cycle is taken up as it was: its parts and ratings read again, and nothing it already did
            // done again: no planner, no re-check, no new cycle.
            let parts = self.parts(c);
            let ratings = self.rate(c, &parts, &[]);
            held(&self.0.campaigns.cycle).insert(c.id.clone(), (parts, ratings));
        }
        // Drafts that wait are tried again only once what each waited on has changed: only a keeper or the person settles one.
        let mut waiting = self.drafts_of(&c.id);
        waiting.retain(|d| waits(d) && self.ready_again(d));
        for d in waiting.iter().take(4) {
            if !self.may_step(c) {
                return Ok(());
            }
            self.judge(&c.id, &d.id, stop)?;
        }
        // Paused while the planner or the advisor was asked, which takes minutes: nothing new starts (B484).
        if !self.may_step(c) {
            return Ok(());
        }
        Ok(self.fill(scope, c, stop)?)
    }

    pub(super) fn may_step(&self, c: &Campaign) -> bool {
        let prefs = self.0.app.prefs();
        // What it came to while a call was waited for ends its units now, and not with the next step.
        decisions::may_step(self.view(&c.id).state, prefs.heavy_swarm, prefs.enabled)
            && !self.day_ends(c).unwrap_or(true)
    }

    /// The free lanes filled. Lanes are the desk's, shared by every campaign on it.
    fn fill<'s>(&self, scope: &'s Scope<'s, '_>, c: &Campaign, stop: &Stop) -> Result<(), String> {
        let _looks = held(&self.0.campaigns.places.looks);
        let per = usize::try_from(c.lanes.per_connection).unwrap_or(0);
        let mut room = self.room(c, per * self.connections().len().max(1));
        let filled = self.fill_room(scope, c, &mut room, stop);
        self.looked(c, &room);
        filled
    }

    fn fill_room<'s>(
        &self,
        scope: &'s Scope<'s, '_>,
        c: &Campaign,
        room: &mut Room,
        stop: &Stop,
    ) -> Result<(), String> {
        if !room.is() {
            return Ok(());
        }
        // Past the advisor's backlog only units that need no model start; and none writes while a sitting of the deck's exam reads what it would write.
        let backlog = failover::waiting(&self.drafts_of(&c.id));
        let writing = failover::writing_allowed(backlog, c) && !self.0.home.sitting(&c.deck);
        let read = held(&self.0.campaigns.cycle).get(&c.id).cloned();
        let Some((parts, ratings)) = read else { return Ok(()) };
        // The seminar first: while any part of it is unread, a unit that reads it goes ahead of the allocation.
        if writing
            && !self.view(&c.id).queued().any(|u| u.kind == SEMINAR_READ)
            && let Some((target, _)) = self.next_seminar_part(c)
        {
            let unit = new_unit(self.now());
            self.append(
                &c.id,
                CampaignEntry {
                    unit: unit.clone(),
                    unit_kind: SEMINAR_READ.to_string(),
                    part: PLAN.to_string(),
                    target,
                    why: "the seminar is read first".to_string(),
                    draft: unit.clone(),
                    ..self.entry(kinds::UNIT_QUEUED)
                },
            )?;
            if let Some(u) = self.view(&c.id).queued().find(|u| u.unit == unit) {
                room.takes(self.launch(scope, c, u, stop)?);
            }
        }
        // Units queued before, by a restart or a handover, go first, as the lanes allow. One that waits for a connection that is out
        // takes none, or four of them would hold every lane from what another connection can do (B1404).
        let mut stuck: Vec<UnitView> = Vec::new();
        for u in self.view(&c.id).queued() {
            if !writing && u.kind != CHECK {
                continue;
            }
            if !room.is() {
                return Ok(());
            }
            if self.launch(scope, c, u, stop)? {
                room.takes(true);
            } else {
                stuck.push(u.clone());
            }
        }
        if !self.may_step(c) {
            return Ok(());
        }
        let begins = matches!(self.place(c, &self.connections(), &self.out_now()), Choice::On { .. });
        let view = self.view(&c.id);
        stuck.retain(|u| view.queued().any(|q| q.unit == u.unit));
        self.say_waits(c, &stuck, begins)?;
        if !room.is() {
            return Ok(());
        }
        let (mut resting, again) = self.rest_turn(c, &parts)?;
        let free = room.free();
        // Nothing is queued that nobody can begin, nor for a part `MOST_WAIT` of whose units wait already: it would pile up a step
        // at a time.
        let full = |u: &&UnitView| stuck.iter().filter(|o| o.part == u.part).count() >= MOST_WAIT;
        resting.extend(stuck.iter().filter(full).map(|u| u.part.clone()));
        // Nor for one a unit of which is being judged: what that comes to may be that it rests (B1405).
        let ending = held(&self.0.campaigns.ending).clone();
        resting.extend(view.running().filter(|u| ending.contains(&u.unit)).map(|u| u.part.clone()));
        // Every free lane chosen at once, its shares counted across the cycle; read again as each unit ends.
        let filling = Filling {
            lanes: if again > 0 { free.min(again) } else { free },
            cycle_lanes: room.lanes,
            writing: writing && begins,
            said_lines: self.said_lines(c),
            resting,
        };
        for choice in self.choose(c, &parts, &ratings, &filling)? {
            if stop.stopped() || !room.is() {
                break;
            }
            let u = self.queue(c, &choice)?;
            room.takes(self.launch(scope, c, &u, stop)?);
        }
        Ok(())
    }

    fn queue(&self, c: &Campaign, choice: &allocation::Choice) -> Result<UnitView, String> {
        let unit = new_unit(self.now());
        self.append(
            &c.id,
            CampaignEntry {
                unit: unit.clone(),
                unit_kind: choice.unit_kind.clone(),
                part: choice.part.clone(),
                target: choice.target.clone(),
                why: choice.why.clone(),
                draft: unit.clone(),
                ..self.entry(kinds::UNIT_QUEUED)
            },
        )?;
        Ok(UnitView {
            unit: unit.clone(),
            kind: choice.unit_kind.clone(),
            part: choice.part.clone(),
            target: choice.target.clone(),
            state: UNIT_QUEUED,
            draft: unit,
            ..UnitView::default()
        })
    }

    /// A line of a unit's.
    fn unit_line(&self, kind: &str, u: &UnitView) -> CampaignEntry {
        CampaignEntry { unit: u.unit.clone(), unit_kind: u.kind.clone(), ..self.entry(kind) }
    }

    /// `outNow()`: those out now: one whose time is over may be asked again, by a unit or the planner (B486).
    fn out_now(&self) -> Vec<String> {
        let (now, mut out) = (self.now(), held(&self.0.campaigns.out_until));
        out.retain(|_, (until, _)| *until > now);
        out.keys().cloned().collect()
    }

    /// `launchUnit(scope, c, u)`: on the first step of the order that answers, marked running at once, so that the next step does
    /// not start it twice; where none does it stays queued, or is given up. Whether it was begun.
    fn launch<'s>(&self, scope: &'s Scope<'s, '_>, c: &Campaign, u: &UnitView, stop: &Stop) -> Result<bool, String> {
        // Counted before anything is looked at: Ai turned off from here on is found (B1407).
        let since = self.0.crews.stops();
        if !self.may_step(c) {
            return Ok(false);
        }
        let (own, c, u, stop) = (self.clone(), c.clone(), u.clone(), stop.clone());
        if u.kind == CHECK {
            self.append(&c.id, self.unit_line(kinds::UNIT_BEGAN, &u))?;
            scope.spawn(move || own.say_unwritten(own.run_check(&c, &u)));
            return Ok(true);
        }
        let (all, mut out) = (self.connections(), self.out_now());
        // One that refused this very unit is not asked for it again while another of the order may do it, though that one be out for a
        // while: the unit waits for it (B1404).
        let no = Self::refused_by(&self.log_known(&c.id)?, &u.unit);
        if self.another_may(&c, &no) {
            out.extend(no.iter().cloned());
        }
        let Choice::On { step, conn, .. } = self.place(&c, &all, &out) else {
            self.give_up(&c, &u, &no)?;
            return Ok(false);
        };
        let Some(on) = all.iter().find(|c| c.id == conn.id).map(|on| pinned(on.clone(), &step.model)) else {
            return Ok(false);
        };
        self.append(
            &c.id,
            CampaignEntry {
                connection: on.id.clone(),
                provider: on.provider.clone(),
                model: on.model.clone(),
                ..self.unit_line(kinds::UNIT_BEGAN, &u)
            },
        )?;
        let begun = self.begins(&u.unit);
        scope.spawn(move || {
            let _begun = begun;
            own.0.home.moment(Moment::UnitBegins);
            if let Err(Cut::Failed(why)) = own.run_one(&c, &u, &on, (&step.model, since), &stop) {
                own.0.home.note(&format!("a unit of {} failed: {why}", c.id));
                let line = CampaignEntry { why: short(&why), ..own.entry(kinds::FAILED) };
                own.say_unwritten(own.append(&c.id, line));
            }
        });
        Ok(true)
    }

    /// Where a unit of `c` begins, with those `out` left aside. A connection limited below what a unit writes is passed over, never
    /// asked.
    fn place(&self, c: &Campaign, all: &[AiConnection], out: &[String]) -> Choice {
        let conns: Vec<Conn> = all.iter().map(conn).collect();
        let allows = |k: &Conn| all.iter().find(|c| c.id == k.id).is_some_and(|c| c.ceiling.write == ALLOW);
        failover::choose(&self.order(c, "worker"), &conns, out, false, &allows)
    }

    /// `outBeside(c, no)`: those of the order beside `no` that may do a unit's work and are out now, by id, and why; none where one of
    /// them is not out.
    fn out_beside(&self, c: &Campaign, no: &[String]) -> Option<Vec<(String, Out)>> {
        let (all, now) = (self.connections(), self.now());
        let out = held(&self.0.campaigns.out_until).clone();
        let mut of: Vec<(String, Out)> = Vec::new();
        for step in self.order(c, "worker") {
            let may = all.iter().any(|k| k.id == step.connection && k.ceiling.write == ALLOW);
            if !may || no.contains(&step.connection) || of.iter().any(|(id, _)| *id == step.connection) {
                continue;
            }
            let (_, why) = out.get(&step.connection).filter(|(until, _)| *until > now)?;
            of.push((step.connection, *why));
        }
        Some(of)
    }

    /// `giveUp(c, u, no)`: a unit that `no` have refused ends where every other connection is out until the person sees to it (a key,
    /// an empty account): it would wait for good. What it wrote so far goes to the advisor (B1404).
    fn give_up(&self, c: &Campaign, u: &UnitView, no: &[String]) -> Result<(), String> {
        let out = if no.is_empty() { None } else { self.out_beside(c, no) };
        let Some(out) = out.filter(|out| !out.is_empty() && out.iter().all(|(_, why)| why.lasts())) else {
            return Ok(());
        };
        let id = if kotlin::is_blank(&u.draft) { &u.unit } else { &u.draft };
        let mut drafts = Vec::new();
        if let Some(d) = self.draft(&c.id, id).filter(|d| d.state == OPEN) {
            drafts.push(d.id.clone());
            let state = if d.ops.is_empty() { UNDONE } else { WAITING }.to_string();
            self.save_draft(&Draft { state, ..d })?;
        }
        let mut refused: Vec<String> = Vec::new();
        for id in no {
            let name = self.named(id);
            if !refused.contains(&name) {
                refused.push(name);
            }
        }
        let line = CampaignEntry {
            part: u.part.clone(),
            drafts,
            why: failover::nobody(&refused, &self.by_name(out)),
            hours: Some(0.0),
            gain: Some(0.0),
            ..self.unit_line(kinds::UNIT_ENDED, u)
        };
        self.append(&c.id, line).map(|_| ())
    }

    /// `sayWaits(c, stuck, begins)`: which connections units wait for, or every new one does where none begins, and why: said in the
    /// log once a cycle, and to the person where waiting alone brings none of them back.
    fn say_waits(&self, c: &Campaign, stuck: &[UnitView], begins: bool) -> Result<(), String> {
        let mut of: Vec<(String, Out)> = Vec::new();
        for u in stuck {
            of.extend(self.out_beside(c, &Self::refused_by(&self.log_known(&c.id)?, &u.unit)).unwrap_or_default());
        }
        if !begins {
            of.extend(self.out_beside(c, &[]).unwrap_or_default());
        }
        let mut out: Vec<(String, Out)> = Vec::new();
        for step in self.order(c, "worker") {
            if let Some(one) = of.iter().find(|(id, _)| *id == step.connection)
                && !out.contains(one)
            {
                out.push(one.clone());
            }
        }
        if out.is_empty() {
            return Ok(());
        }
        let stands = !begins && failover::stands(&out.iter().map(|(_, why)| *why).collect::<Vec<_>>());
        let by = self.by_name(out);
        let why = failover::waits(&by);
        let log = self.log_known(&c.id)?;
        let since = log.iter().rfind(|e| [kinds::CYCLE_BEGAN, kinds::RESUMED].contains(&&*e.kind)).map_or(0, |e| e.n);
        if log.iter().any(|e| e.n > since && e.kind == kinds::BOARD && e.why == why) {
            return Ok(());
        }
        let cycle = self.view(&c.id).cycle;
        self.append(&c.id, CampaignEntry { why, cycle, ..self.entry(kinds::BOARD) })?;
        if stands {
            self.tells(&c.id, &failover::stands_note(&c.name, &by));
        }
        Ok(())
    }

    /// A connection as the person knows it.
    fn named(&self, id: &str) -> String {
        let on = self.connections().into_iter().find(|k| k.id == id);
        on.map_or_else(|| id.to_string(), |k| or_other(&k.label, &k.model).to_string())
    }

    fn by_name(&self, of: Vec<(String, Out)>) -> Vec<(String, Out)> {
        of.into_iter().map(|(id, why)| (self.named(&id), why)).collect()
    }

    /// A role's order in a campaign, else this desk's own.
    pub(super) fn order(&self, c: &Campaign, role: &str) -> Vec<neue_core::ai::swarm::campaign::RouteStep> {
        let set = c.failover.0.iter().find(|(of, _)| of == role).map(|(_, steps)| steps.clone());
        set.filter(|steps| !steps.is_empty()).unwrap_or_else(|| self.default_order())
    }

    fn part_low(&self, c: &Campaign, part: &str) -> f64 {
        let cycle = held(&self.0.campaigns.cycle);
        cycle.get(&c.id).and_then(|(_, ratings)| rated(ratings, part)).map_or(0.0, |r| r.low)
    }

    /// `runOne(c, u, connection, pin)`: a unit to its end: judged, handed over, queued again, or the campaign paused.
    fn run_one(
        &self,
        c: &Campaign,
        u: &UnitView,
        on: &AiConnection,
        (pin, since): (&str, u64),
        stop: &Stop,
    ) -> Result<(), Cut> {
        let id = if kotlin::is_blank(&u.draft) { &u.unit } else { &u.draft };
        let carried = self.draft(&c.id, id);
        if let Some(stored) = carried.as_ref().filter(|d| d.state != OPEN) {
            // Queued again after a restart that fell between its draft's save and its end: it ends here, its settled draft as it
            // is; one that waits is judged where it waits. Its work was counted when it first ended.
            if stored.state == WAITING && !self.asks_nobody(c) {
                self.judge(&c.id, &stored.id, stop)?;
            }
            self.append(
                &c.id,
                CampaignEntry {
                    part: u.part.clone(),
                    drafts: vec![stored.id.clone()],
                    why: SETTLED.to_string(),
                    hours: Some(0.0),
                    gain: Some(0.0),
                    ..self.unit_line(kinds::UNIT_ENDED, u)
                },
            )?;
            return Ok(());
        }
        let cycle = held(&self.0.campaigns.cycle).get(&c.id).cloned();
        let part = cycle.as_ref().and_then(|(parts, _)| parts.iter().find(|p| p.id == u.part));
        let parts = cycle.as_ref().map(|(parts, _)| parts.as_slice()).unwrap_or_default();
        let teaches = part.filter(|_| u.kind == CHAPTER).and_then(|p| self.teaches(c, p, parts));
        let base = match u.kind.as_str() {
            SEMINAR_READ => self.seminar_part(c, &u.target),
            CHAPTER => teaches.as_ref().map(|(_, brief)| brief.clone()),
            kind => Some(Self::brief(kind, part)),
        };
        let teaches = teaches.map(|(teaches, _)| teaches);
        let Some(base) = base else {
            let why = if u.kind == CHAPTER { "nothing is left for it to teach" } else { "its seminar part is gone" };
            self.unit_ended(c, u, (0, 0.0), Vec::new(), why)?;
            return Ok(());
        };
        let low = self.part_low(c, &u.part);
        let brief = self.whole_brief(c, u, part, base, carried.as_ref());
        let against = part.filter(|p| [FIELD, MATCHUP, SIDING].contains(&p.kind.as_str())).map_or("", |p| &p.target);
        let against = teaches.as_ref().map_or(against, |t| &t.against);
        let began = |crew: &str, task: &str| {
            let line = CampaignEntry {
                connection: on.id.clone(),
                crew: crew.to_string(),
                task: task.to_string(),
                ..self.unit_line(kinds::UNIT_BEGAN, u)
            };
            self.append(&c.id, line).map(|_| ())
        };
        let _ending = Ending(self, &u.unit);
        let ran = self.run_unit(
            &Runs {
                campaign: &c.id,
                deck: &c.deck,
                unit: id,
                brief: &brief,
                connection: on,
                carried,
                against,
                kind: &u.kind,
                ends: true,
                teaches: teaches.as_ref(),
                pin: Some(pin),
                since,
                began: &began,
                cut: &|on, used, unpriced| {
                    self.say_unwritten(self.unit_spent((&c.id, &u.unit), on, used, unpriced, "a unit stopped"));
                },
            },
            stop,
        );
        let ran = match ran {
            Ok(ran) => ran,
            Err(Cut::Stopped) => {
                // Stop, a switch off, the app closing: queued again with its draft, which a later run goes on with and the
                // advisor judges, never left open for ever.
                let why = "cancelled: it goes on from its draft".to_string();
                self.say_unwritten(self.requeued(c, u, vec![id.clone()], "", why));
                return Err(Cut::Stopped);
            }
            Err(Cut::Failed(why)) => {
                let why = format!("failed: {}", short(&why));
                let line = CampaignEntry { part: u.part.clone(), why, ..self.unit_line(kinds::UNIT_ENDED, u) };
                self.append(&c.id, line)?;
                return Ok(());
            }
        };
        self.unit_spent((&c.id, &u.unit), &ran.connection, &ran.spent, ran.unpriced, "a unit")?;
        self.after_unit(c, u, ran, low, stop)
    }

    /// A unit's job with all that stands beside it: what it is for, what this campaign wrote for its part already, and what a unit it takes
    /// over from had written.
    fn whole_brief(
        &self,
        c: &Campaign,
        u: &UnitView,
        part: Option<&Part>,
        base: String,
        carried: Option<&Draft>,
    ) -> String {
        // Beside the playbook it reads: what this campaign wrote for the part, and is not in it.
        let base = if u.kind == SEMINAR_READ {
            base
        } else {
            let known = |name: &str| self.0.home.card(name).map(|(name, _)| name);
            base + &self.what_for(c, u, part).words()
                + &rests::shown(&u.part, &self.log(&c.id), &self.drafts_of(&c.id), &known)
        };
        if u.handovers > 0 || carried.is_some() {
            let drafts: Vec<Draft> = carried.into_iter().cloned().collect();
            let required = if u.kind == CHAPTER {
                "Write the chapter with reader_guide."
            } else {
                "Check each line you write with playbook_check."
            };
            let why = "the connection it was on was out";
            failover::handover_brief(&base, &drafts, required, "another connection", why)
        } else {
            base
        }
    }

    /// What a unit is for, beside its job: the planner's target and reason, the person's words on its part, what the app counted of it,
    /// and what was refused of it before.
    fn what_for(&self, c: &Campaign, u: &UnitView, part: Option<&Part>) -> For {
        let log = self.log(&c.id);
        let marks = steer::marks(&log).into_iter().filter(|m| m.target == u.part).map(|m| (m.mark, m.words)).collect();
        // The planner's reason is the one it gave this very item, in the cycle the unit was queued in.
        let planned = |e: &&CampaignEntry| {
            e.kind == kinds::ADMITTED && e.part == u.part && e.unit_kind == u.kind && e.target == u.target
        };
        let planned = log.iter().rfind(planned).filter(|_| !kotlin::is_blank(&u.target));
        let of_part: Vec<&str> =
            log.iter().filter(|e| e.kind == kinds::UNIT_QUEUED && e.part == u.part).map(|e| e.unit.as_str()).collect();
        let mut refused: Vec<String> = Vec::new();
        for e in self.journal(&c.id).iter().rev().filter(|e| e.outcome == JournalOutcome::Refused) {
            // What read outside the app is not told on: its reasons may carry its words.
            if of_part.contains(&e.unit.as_str()) && !e.outside_sourced() {
                let why = e.reasons.first().map_or("no reason was written", String::as_str);
                refused.push(format!("{}: {why}", e.title));
            }
        }
        For {
            goal: self
                .0
                .home
                .goals(&c.deck)
                .map(|(book, asked)| brief::aim(&book, &asked, &u.part))
                .unwrap_or_default(),
            part: part.map(|p| p.words.clone()).unwrap_or_default(),
            target: self.target_words(c, &u.target),
            why: planned.map(|e| e.why.clone()).unwrap_or_default(),
            marks,
            facts: part.map(|p| self.counted(c).facts(p)).unwrap_or_default(),
            refused,
        }
    }

    /// A target as a unit is told it: an entry by its id and title, a deck by its name.
    fn target_words(&self, c: &Campaign, target: &str) -> String {
        if kotlin::is_blank(target) {
            return String::new();
        }
        if let Some(p) = self.stored(&c.deck).and_then(|book| book.entry(target).cloned()) {
            return format!("{} ({})", p.id, p.title);
        }
        self.0.home.deck_name(target).map_or_else(|| target.to_string(), |name| format!("{name} ({target})"))
    }

    fn requeued(
        &self,
        c: &Campaign,
        u: &UnitView,
        drafts: Vec<String>,
        connection: &str,
        why: String,
    ) -> Result<(), String> {
        let (unit, connection) = (u.unit.clone(), connection.to_string());
        self.append(&c.id, CampaignEntry { unit, drafts, connection, why, ..self.entry(kinds::REQUEUED) }).map(|_| ())
    }

    /// What a unit's end asks for, from what is typed: the status a provider's refusal carried, and whether the unit's own clock
    /// ended it, never a model's words about limits.
    fn after_unit(&self, c: &Campaign, u: &UnitView, ran: UnitRan, low: f64, stop: &Stop) -> Result<(), Cut> {
        let UnitRan { draft, connection, failure, worked, .. } = ran;
        let drafts: Vec<String> = draft.iter().map(|d| d.id.clone()).collect();
        if ran.cut_off {
            self.requeued(c, u, drafts, "", "cut off: it goes on from its draft".to_string())?;
            return Ok(());
        }
        // One that would come the same on every relaunch there: that connection is passed over for a while, and the unit goes on
        // with the next (B1378).
        let refused = decisions::pauses(&failure);
        if refused && self.passes_over(c, &u.unit, &connection.id)? {
            let why = format!("{}: {}", Out::Refused.words(), short(&failure));
            let line =
                CampaignEntry { unit: u.unit.clone(), connection: connection.id, why, ..self.entry(kinds::HANDOVER) };
            self.append(&c.id, line)?;
            self.requeued(c, u, drafts, "", Out::Refused.words().to_string())?;
            return Ok(());
        }
        // With no other: the unit queued again, and the campaign paused for the person.
        if refused {
            self.requeued(c, u, drafts, &connection.id, "its campaign paused".to_string())?;
            let why = format!("paused: {}", short(&failure));
            let said = self.append(&c.id, CampaignEntry { why, ..self.entry(kinds::PAUSED) })?;
            debug_assert_eq!(self.view(&c.id).state, PAUSED);
            // Told once, by the first of the units that ends so.
            let turns = |e: &CampaignEntry| e.n < said.n && [kinds::PAUSED, kinds::RESUMED].contains(&&*e.kind);
            if self.log(&c.id).into_iter().rfind(turns).is_none_or(|e| e.kind != kinds::PAUSED) {
                let name = or_other(&connection.label, &connection.model);
                self.0.home.tells(&paused_note(&c.name, name, &failure));
            }
            self.awake();
            return Ok(());
        }
        let now = self.now();
        let end = {
            let mut busy = held(&self.0.campaigns.busy_since);
            let end = |busy: &BTreeMap<String, i64>| {
                decisions::ended(&failure, ran.budget_spent, busy.get(&connection.id).copied(), now)
            };
            if end(&busy).limited() {
                // How long it has stayed busy is what the order weighs.
                busy.entry(connection.id.clone()).or_insert(now);
            } else {
                busy.remove(&connection.id);
            }
            end(&busy)
        };
        if decisions::retry_later(&end) {
            let why = "its connection is busy: tried again".to_string();
            self.requeued(c, u, drafts, &connection.id, why)?;
            return Ok(());
        }
        if let Some(out) = decisions::outage(&end) {
            // The unit moves, not the task: its crew is cancelled already, and its draft goes on under a handover brief.
            held(&self.0.campaigns.busy_since).remove(&connection.id);
            held(&self.0.campaigns.out_until).insert(connection.id.clone(), (now.wrapping_add(PATIENCE_MS), out));
            let line = CampaignEntry {
                unit: u.unit.clone(),
                connection: connection.id,
                why: format!("{}: {}", out.words(), short(&failure)),
                ..self.entry(kinds::HANDOVER)
            };
            self.append(&c.id, line)?;
            self.requeued(c, u, drafts, "", out.words().to_string())?;
            return Ok(());
        }
        if let Some(d) = draft {
            let drafted = !d.ops.is_empty();
            let state = if drafted { WAITING } else { UNDONE }.to_string();
            let id = d.id.clone();
            self.save_draft(&Draft { state, ..d })?;
            // In quiet hours, and once the day's amount is spent, it waits, unjudged: the next step after them judges it.
            if drafted && !self.asks_nobody(c) {
                self.judge(&c.id, &id, stop)?;
            }
        }
        let mut how = ran.state.map_or_else(String::new, |s| kotlin::lowercase(&format!("{s:?}")));
        if !kotlin::is_blank(&failure) {
            how = format!("{how}: {}", short(&failure));
        }
        Ok(self.unit_ended(c, u, (worked, low), drafts, &how)?)
    }

    /// The connection that refused `unit` is out for a while, where another of the order may do it, now or once it answers again: one
    /// that has not refused this unit too since the campaign last went on, however long ago, or a unit nobody can do would go
    /// round for ever. Where none may, it is left as it is.
    fn passes_over(&self, c: &Campaign, unit: &str, refused: &str) -> Result<bool, String> {
        let mut no = Self::refused_by(&self.log_known(&c.id)?, unit);
        no.push(refused.to_string());
        let another = self.another_may(c, &no);
        if another {
            let until = self.now().wrapping_add(PATIENCE_MS);
            held(&self.0.campaigns.out_until).insert(refused.to_string(), (until, Out::Refused));
        }
        Ok(another)
    }

    /// The connections that have refused `unit` since its campaign last went on.
    fn refused_by(log: &[CampaignEntry], unit: &str) -> Vec<String> {
        let since = log.iter().rfind(|e| e.kind == kinds::RESUMED).map_or(0, |e| e.n);
        let its = |e: &&CampaignEntry| e.n > since && e.unit == unit && e.kind == kinds::HANDOVER;
        let its = log.iter().filter(its).filter(|e| e.why.starts_with(Out::Refused.words()));
        its.map(|e| e.connection.clone()).collect()
    }

    /// Whether the order has a connection that is set up here and allowed a unit's writes, beside `no`: now, or once it answers again.
    fn another_may(&self, c: &Campaign, no: &[String]) -> bool {
        let all = self.connections();
        self.order(c, "worker").iter().any(|step| {
            let on = all.iter().find(|k| k.id == step.connection);
            !no.contains(&step.connection) && on.is_some_and(|k| k.ceiling.write == ALLOW)
        })
    }

    /// A `check` unit: the app's own run of the deck's said lines; no model, no connection.
    fn run_check(&self, c: &Campaign, u: &UnitView) -> Result<(), String> {
        let (low, at) = (self.part_low(c, &u.part), self.now());
        let n = self.check_said(c);
        self.unit_ended(c, u, (self.now().wrapping_sub(at), low), Vec::new(), &format!("checked {n} lines"))
    }

    /// `ended(c, u, workedMs, lowBefore, drafts, why)`: with what it did to its part: hours, and the rise of its low end.
    fn unit_ended(
        &self,
        c: &Campaign,
        u: &UnitView,
        (worked, low): (i64, f64),
        drafts: Vec<String>,
        why: &str,
    ) -> Result<(), String> {
        let hours = Duration::from_millis(u64::try_from(worked).unwrap_or(0)).as_secs_f64() / 3_600.0;
        let parts = held(&self.0.campaigns.cycle).get(&c.id).map(|(parts, _)| parts.clone()).unwrap_or_default();
        let ratings = self.rate(c, &parts, &[]);
        let after = rated(&ratings, &u.part).map_or(low, |r| r.low);
        held(&self.0.campaigns.cycle).insert(c.id.clone(), (parts, ratings));
        let line = CampaignEntry {
            part: u.part.clone(),
            drafts,
            why: why.to_string(),
            hours: Some(hours),
            gain: Some((after - low).max(0.0)),
            ..self.unit_line(kinds::UNIT_ENDED, u)
        };
        self.append(&c.id, line).map(|_| ())
    }

    /// `cycle(c)`: the stale lines checked again by code alone, the parts and their ratings, the planner once, the regional view
    /// and the progress chapter; then the lanes are filled until the cycle's end.
    fn cycle(&self, c: &Campaign, stop: &Stop) -> Result<(), Cut> {
        let cycle = self.view(&c.id).cycle.wrapping_add(1);
        let rechecked = self.recheck(c);
        if rechecked > 0 {
            let why = format!("re-checked {rechecked} stale lines (not a sleep)");
            self.append(&c.id, CampaignEntry { why, cycle, ..self.entry(kinds::BOARD) })?;
        }
        let before = held(&self.0.campaigns.cycle).get(&c.id).map(|(parts, _)| parts.clone()).unwrap_or_default();
        held(&self.0.campaigns.counted).remove(&c.id);
        let parts = self.parts(c);
        if !before.is_empty() {
            for why in parts::changes(&before, &parts) {
                self.append(&c.id, CampaignEntry { why, cycle, ..self.entry(kinds::PARTS) })?;
            }
        }
        let mut ratings = self.rate(c, &parts, &[]);
        // The planner on the first step of the keeper's order that answers, once a cycle: remembered in the log, so that a
        // restart does not ask it again.
        let planned = self.log_known(&c.id)?.iter().any(|e| e.kind == kinds::PLANNED && e.cycle == cycle);
        let mut tried: Vec<String> = Vec::new();
        let enough = self.all_enough(c, &parts)?;
        let every = enough || self.resting(c, &parts)?.1;
        if !planned && every {
            // Nobody is paid to plan what no unit would write.
            let why = if enough { ENOUGH_ALL } else { NO_PLAN }.to_string();
            self.append(&c.id, CampaignEntry { why, cycle, ..self.entry(kinds::BOARD) })?;
        }
        let mut asks = !planned && !every;
        while asks {
            let Some(on) = self.decider(c, &tried) else {
                let why = NO_PLANNER.to_string();
                self.append(&c.id, CampaignEntry { why, cycle, ..self.entry(kinds::BOARD) })?;
                break;
            };
            // In the log before it is asked: on a disk that takes nothing no model is paid for an answer nobody could keep.
            let why = "the planner is asked".to_string();
            self.append(&c.id, CampaignEntry { why, cycle, ..self.entry(kinds::BOARD) })?;
            let board = GapBoard { parts: gap_board::rows(&parts, &ratings), ..GapBoard::default() };
            let why = match self.plan(c, (&parts, &ratings), &board, &on, stop)? {
                Ok(estimates) => {
                    if !estimates.is_empty() {
                        ratings = self.rate(c, &parts, &estimates);
                    }
                    break;
                }
                Err(why) => why,
            };
            // It could not be asked there: said, out for everybody where its account or its key is why, and the next is asked (B486).
            let now = self.now();
            if let Some(out) = decisions::outage(&decisions::ended(&why, false, None, now)) {
                held(&self.0.campaigns.out_until).insert(on.id.clone(), (now.wrapping_add(PATIENCE_MS), out));
            }
            let why = if kotlin::is_blank(&why) { "no reason was given" } else { &why };
            let why = short(&format!("the planner could not be asked: {why}"));
            let line = CampaignEntry { connection: on.id.clone(), why, cycle, ..self.entry(kinds::BOARD) };
            self.append(&c.id, line)?;
            tried.push(on.id);
            asks = self.may_step(c);
        }
        for p in &parts {
            if let Some(r) = rated(&ratings, &p.id) {
                let end = kotlin::double_to_string;
                let why = format!("{} {}–{}", r.kind, end(r.low), end(r.high));
                self.append(&c.id, CampaignEntry { part: p.id.clone(), why, cycle, ..self.entry(kinds::RATED) })?;
            }
        }
        held(&self.0.campaigns.cycle).insert(c.id.clone(), (parts.clone(), ratings.clone()));
        self.regional(c, &parts, &ratings);
        // A gate is declared before its series plays.
        self.say_unwritten(self.gate(c));
        Ok(self.write_progress(c, true)?)
    }

    /// The first connection of the keeper's order that answers now and was not `tried`, on the step's own model when it pins one.
    fn decider(&self, c: &Campaign, tried: &[String]) -> Option<AiConnection> {
        let all = self.connections();
        let conns: Vec<Conn> = all.iter().map(conn).collect();
        let mut out = self.out_now();
        out.extend_from_slice(tried);
        match failover::choose(&self.order(c, "keeper"), &conns, &out, false, &|_| true) {
            Choice::On { step, conn, .. } => {
                all.into_iter().find(|c| c.id == conn.id).map(|on| pinned(on, &step.model))
            }
            Choice::Wait { .. } => None,
        }
    }

    /// `writeProgress(c, cycleEnds)`: the progress chapter written whole by code into the deck's book, and, as a cycle ends, the
    /// line that begins the next. Also written when a hold is raised.
    ///
    /// # Errors
    ///
    /// Its log or journal does not read, or the cycle that begins next is not in the log.
    pub(super) fn write_progress(&self, c: &Campaign, cycle_ends: bool) -> Result<(), String> {
        let (log, journal) = (self.log_known(&c.id)?, self.journal_known(&c.id)?);
        let (view, now) = (self.view(&c.id), self.now());
        let last = log.iter().rev().find(|e| e.kind == kinds::CYCLE_BEGAN).and_then(|e| e.drafts.first());
        let since = last.and_then(|n| kotlin::to_int_or_null(n)).unwrap_or(0);
        let out = held(&self.0.campaigns.out_until).clone();
        let busy = held(&self.0.campaigns.busy_since).clone();
        let or = |words: &'_ str, other: &'_ str| if kotlin::is_blank(words) { other } else { words }.to_string();
        let state = |k: &AiConnection| {
            let is_out = out.get(&k.id).filter(|(until, _)| *until > now);
            let how = match is_out {
                Some((_, why)) => format!("out for now: {}", why.words()),
                None if busy.contains_key(&k.id) => "busy: asked again in turn".to_string(),
                None => "answering".to_string(),
            };
            format!("{} on {}: {how}", or(&k.model, &k.provider), or(&k.label, &k.id))
        };
        let providers: Vec<String> = self.connections().iter().map(state).collect();
        let Local { day, words: written, .. } = self.0.home.local(now);
        let chapter = progress_chapter::build(&progress_chapter::Input {
            campaign: c,
            view: &view,
            journal: &journal,
            since,
            calibration: &self.class_readings(&c.id)?,
            spend: &failover::warn_read(&view, &day, c.warn_at),
            providers: &providers,
            sleep_suggestion: "",
            log: &log,
            written: &written,
        });
        let put = |book| progress_chapter::into(&book, &chapter);
        self.write_book(&c.deck, &c.name, "the progress chapter", &put);
        if !cycle_ends {
            return Ok(());
        }
        let top = journal.iter().map(|e| e.n).max().unwrap_or(0);
        let (cycle, drafts) = (view.cycle.wrapping_add(1), vec![top.to_string()]);
        self.append(&c.id, CampaignEntry { cycle, drafts, ..self.entry(kinds::CYCLE_BEGAN) }).map(|_| ())
    }
}

/// `CampaignDecisions.pausedNote(campaign, connection, failure)`: what the person is told as the last connection that could do its
/// units' work refused them.
fn paused_note(campaign: &str, connection: &str, failure: &str) -> String {
    let why = one_line::of(failure, 160, true);
    format!("{campaign} is paused, since no connection is left for its work: {connection} refused it ({why}).")
}

/// `words`, or `other` where they say nothing.
fn or_other<'a>(words: &'a str, other: &'a str) -> &'a str {
    if kotlin::is_blank(words) { other } else { words }
}

/// `newUnit()`: a unit's id, unique however many are queued in one millisecond.
fn new_unit(now: i64) -> String {
    let own = uuid().map_or_else(|_| format!("{:08}", UNITS.fetch_add(1, Ordering::Relaxed)), |id| id[..8].to_string());
    format!("u{now}-{own}")
}
