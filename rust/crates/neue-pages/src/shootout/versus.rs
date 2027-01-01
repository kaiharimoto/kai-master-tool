//! Card against card (`shootout/ShootoutVersus.kt`): a card of the deck and one that might take its place, hands dealt from the
//! deck as it is and from the deck with the other in every copy's place, and what they say of the two. Its hands are a log of
//! their own under `shootout/<deck>/versus/`, never mixed into the deck's ratings.

use neue_core::model::card::CardId;
use neue_core::shootout::bench::deck_bench::{self, Bench, CardSwap, Given};
use neue_core::shootout::bench::shootout_reasons::TrialMarks;
use neue_core::shootout::model::trial::Answer;
use neue_core::shootout::model::trial::Stratum;
use neue_core::shootout::store::shootout_log::{self, ShootoutLog, VersusPick};
use neue_core::shootout::store::shootout_paths;
use neue_core::shootout::versus::versus_results::{POOL, VersusResults};
use neue_core::shootout::versus::versus_run::{FOCUS, VersusDeal, VersusRun};

use super::worker::{self, Input, Line};
use super::{Dealt, Shootouts, View, kept, text, why};
use crate::library;
use crate::shell::App;

/// `ShootoutVersus.Phase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// The two cards are being chosen.
    #[default]
    Setup,
    /// A hand.
    Trial,
    /// What the hands say.
    Results,
}

/// `ShootoutVersus`.
#[derive(Default)]
pub struct Versus {
    /// What is on show.
    pub phase: Phase,
    /// The deck's card, by its own passcode.
    pub card: Option<i32>,
    /// The one put in its place.
    pub substitute: Option<i32>,
    /// The turn dealt; none for both.
    pub pinned: Option<Stratum>,
    /// The comparisons made before with this deck and target, the newest first, and how many hands each has.
    pub earlier: Vec<(VersusPick, usize)>,
    /// The hand on screen.
    pub dealt: Option<Dealt>,
    deal: Option<VersusDeal>,
    /// Who it is against; none on its own.
    pub opponent: Option<String>,
    /// How the two stand so far.
    pub progress: Option<VersusResults>,
    /// The results.
    pub results: Option<VersusResults>,
    /// Something is being worked out.
    pub thinking: bool,
    /// This session's answers, and how long it had gone when the last was given.
    pub answers: usize,
    /// In milliseconds.
    pub lasted: i64,
    /// Cards turned up for draws by effects.
    pub drawn: (i32, i32),
    session: Option<(String, i64, usize)>,
    shown_at: i64,
    pub(super) line: Option<Line>,
}

impl Versus {
    /// Another deck or target: the session ends, and the cards stay chosen while the deck holds them.
    pub(super) fn forget(&mut self, app: &App, shows: bool, input: Option<&Input>, deck: &str, opponent: Option<&str>) {
        let held = |card: &i32| input.is_some_and(|i| i.deck.main.iter().any(|id| i.canonical(id.0) == *card));
        let earlier = if shows { earlier(app, deck, opponent) } else { std::mem::take(&mut self.earlier) };
        *self = Versus {
            card: self.card.filter(held),
            substitute: self.substitute,
            pinned: self.pinned,
            earlier,
            ..Versus::default()
        };
    }

    fn end(&mut self) {
        (self.session, self.dealt, self.deal) = (None, None, None);
    }
}

/// The comparisons kept of a deck and target, the newest first (`readEarlier`).
fn earlier(app: &App, deck: &str, opponent: Option<&str>) -> Vec<(VersusPick, usize)> {
    let Some(root) = &app.folder else { return Vec::new() };
    let prefix = format!("{}.", opponent.map_or_else(|| "alone".to_string(), shootout_paths::safe));
    let named = |path: &String| {
        path.rsplit('/').next().is_some_and(|n| n.starts_with(&prefix) && n.strip_suffix(".json").is_some())
    };
    let files = root.files(&shootout_paths::versus_folder(deck)).unwrap_or_default();
    let when = |path: &String| {
        root.file_path(path).ok().and_then(|p| std::fs::metadata(p).ok()).and_then(|m| m.modified().ok())
    };
    let mut files: Vec<String> = files.into_iter().filter(named).collect();
    files.sort_by_key(|path| std::cmp::Reverse(when(path)));
    let read = |path: &String| {
        let log = shootout_log::decode(text(app, path).as_deref())?;
        Some((log.versus?, log.trials.len()))
    };
    files.iter().filter_map(read).collect()
}

impl Shootouts {
    /// Whether card against card is dealing hands.
    pub fn compares(&self) -> bool {
        self.view == View::Versus && self.versus.phase == Phase::Trial && self.versus.session.is_some()
    }

    /// Card against card opened on its setup.
    pub fn open_versus(&mut self, app: &App) {
        if self.running() {
            return;
        }
        self.view = View::Versus;
        if self.versus.phase == Phase::Trial && self.versus.session.is_none() {
            self.versus.phase = Phase::Setup;
        }
        self.read_earlier(app);
    }

    fn read_earlier(&mut self, app: &App) {
        if let Some(deck) = self.read_deck() {
            self.versus.earlier = earlier(app, deck, self.opponent_id.as_deref());
        }
    }

    /// Back to the Shootout's own setup.
    pub fn leave_versus(&mut self) {
        self.versus.end();
        self.reading = None;
        self.versus.phase = Phase::Setup;
        self.view = View::Setup;
    }

    /// Back to choosing the cards.
    pub fn versus_setup(&mut self, app: &App) {
        self.versus.end();
        self.reading = None;
        self.versus.phase = Phase::Setup;
        self.read_earlier(app);
    }

    /// The Main Deck's cards, each once, and its copies.
    pub fn deck_cards(&self) -> Vec<(i32, usize)> {
        let mut out: Vec<(i32, usize)> = Vec::new();
        for id in self.input.iter().flat_map(|i| &i.deck.main) {
            let own = self.canonical(id.0);
            match out.iter_mut().find(|(card, _)| *card == own) {
                Some((_, n)) => *n += 1,
                None => out.push((own, 1)),
            }
        }
        out
    }

    /// The Side Deck's Main Deck cards, each once: the first a player would try.
    pub fn side_cards(&self) -> Vec<i32> {
        let Some(input) = &self.input else { return Vec::new() };
        let mut out: Vec<i32> = Vec::new();
        for id in &input.deck.side {
            let extra = input.cards.by_id(*id).is_some_and(neue_core::model::card::Card::is_extra_deck);
            let own = self.canonical(id.0);
            if !extra && Some(own) != self.versus.card && !out.contains(&own) {
                out.push(own);
            }
        }
        out
    }

    /// The deck's card chosen; a substitute that is the same is let go.
    pub fn compare_card(&mut self, card: i32) {
        self.versus.card = Some(card);
        if self.versus.substitute == Some(card) {
            self.versus.substitute = None;
        }
    }

    /// The situations a comparison can deal: both turns, game 1 in a matchup.
    pub fn versus_strata(&self) -> Vec<Stratum> {
        if self.opponent_id.is_none() || self.stand.as_ref().is_none_or(super::Stand::alone) {
            deck_bench::ALONE.to_vec()
        } else {
            deck_bench::MATCHUP.into_iter().filter(|s| !s.sided()).collect()
        }
    }

    /// What a comparison's bench is built from, or why it cannot be yet.
    fn swapped(&self, app: &App) -> Result<Input, String> {
        let Some(input) = &self.input else {
            return Err(self.problem.clone().unwrap_or_else(|| "Choose a deck first.".to_string()));
        };
        let card = self.versus.card.ok_or("Choose the card to compare.")?;
        let substitute = self.versus.substitute.ok_or("Choose its substitute.")?;
        let named = input.cards.cards().iter().map(|c| c.id.0).chain([substitute]);
        let swapped = Input {
            cards: std::sync::Arc::new(worker::named(&app.builder.cards, named)),
            mine: [None, None],
            theirs: [None, None],
            priors: None,
            swap: Some(CardSwap { card: CardId(card), substitute: CardId(substitute) }),
            ..input.clone()
        };
        match swapped.read(&[], Bench::problem) {
            Some(why) => Err(why),
            None => Ok(swapped),
        }
    }

    /// Why the two cards cannot be compared yet.
    pub fn versus_problem(&self, app: &App) -> Option<String> {
        self.swapped(app).err()
    }

    /// An earlier comparison taken up again.
    pub fn resume(&mut self, app: &mut App, pick: VersusPick, shows_results: bool) {
        (self.versus.card, self.versus.substitute) = (Some(pick.card), Some(pick.substitute));
        self.compare(app, shows_results);
    }

    /// `begin(showResults)`: a session begun on the two cards, their kept hands read first, or only their results.
    pub fn compare(&mut self, app: &mut App, shows_results: bool) {
        if self.versus.thinking || self.compares() {
            return;
        }
        let input = match self.swapped(app) {
            Ok(input) => input,
            Err(why) => return app.note(why),
        };
        let (Some(deck), Some(swap), Some(root)) = (self.read_deck().map(String::from), input.swap, app.folder.clone())
        else {
            return;
        };
        let opponent = input.opponent.as_ref().map(|(id, ..)| id.clone());
        let path = shootout_paths::versus(&deck, opponent.as_deref(), swap.card.0, swap.substitute.0);
        let log = match kept(app, &path) {
            Ok(log) => log.unwrap_or_else(|| ShootoutLog::new(&deck)),
            Err(why) => return app.note(why),
        };
        let log = ShootoutLog {
            opponent,
            opponent_name: input.opponent.as_ref().map(|(_, name, _)| name.clone()),
            versus: Some(VersusPick { card: swap.card.0, substitute: swap.substitute.0 }),
            ..log
        };
        let v = &mut self.versus;
        v.opponent.clone_from(&log.opponent_name);
        let (now, pin) = ((self.clock)(), v.pinned);
        let id = format!("v{}", library::base36(u64::try_from(now).unwrap_or(0)));
        v.line = Line::open((root, app.waker.clone()), input, (log, path), None);
        let asked = v.line.as_mut().is_some_and(|line| {
            line.ask(Box::new(move |t| {
                let begun = (|| {
                    let mut run = VersusRun::new(t.bench, t.log.clone(), pin, now, FOCUS)?;
                    if shows_results {
                        return Ok(Err(run.results(POOL)?));
                    }
                    let deal = run.next_deal()?;
                    let dealt = Dealt::of(t.bench, &rated(&deal), deal.substituted)?;
                    let progress = run.progress()?;
                    let pinned = run.pinned;
                    t.versus = Some(run);
                    Ok(Ok((deal, dealt, progress, pinned)))
                })();
                super::then(move |s, app| {
                    s.versus.thinking = false;
                    match begun {
                        Ok(Ok((deal, dealt, progress, pinned))) => {
                            // Carried where its deck cannot deal it any more: the picker says what is dealt.
                            s.versus.pinned = pinned;
                            s.versus.session = Some((id, now, 0));
                            (s.versus.answers, s.versus.lasted, s.reading) = (0, 0, None);
                            s.versus.phase = Phase::Trial;
                            s.versus_deal(deal, dealt, progress);
                        }
                        Ok(Err(results)) => {
                            s.reads += 1;
                            s.versus.results = Some(results);
                            s.versus.phase = Phase::Results;
                        }
                        Err(thrown) => s.versus_failed(app, "The comparison could not begin", &thrown),
                    }
                })
            }))
        });
        self.versus.thinking = asked;
    }

    fn versus_failed(&mut self, app: &mut App, what: &str, thrown: &neue_core::shootout::Thrown) {
        self.versus.thinking = false;
        app.failed(format!("{what}: {}", why(thrown)));
    }

    fn versus_deal(&mut self, deal: VersusDeal, dealt: Dealt, progress: VersusResults) {
        let v = &mut self.versus;
        (v.deal, v.dealt, v.progress, v.drawn) = (Some(deal), Some(dealt), Some(progress), (0, 0));
        v.shown_at = (self.clock)();
    }

    /// One more card for an effect that draws, off your deck or theirs.
    pub fn versus_draw(&mut self, theirs: bool) {
        let v = &mut self.versus;
        let Some(dealt) = &v.dealt else { return };
        let more = dealt.more(v.drawn);
        if theirs && more.1 {
            v.drawn.1 += 1;
        } else if !theirs && more.0 {
            v.drawn.0 += 1;
        }
    }

    /// The hand on screen answered.
    pub fn versus_answer(&mut self, answer: Answer) {
        let now = (self.clock)();
        let v = &mut self.versus;
        let (Some((session, _, given)), Some(deal), Some(dealt)) = (&v.session, &v.deal, &v.dealt) else { return };
        if v.thinking {
            return;
        }
        let (of, id, ms) = (session.clone(), format!("{session}-{given}"), now - v.shown_at);
        let (deal, draws) = (deal.clone(), dealt.seen(v.drawn));
        let asked = v.line.as_mut().is_some_and(|line| {
            line.ask(Box::new(move |t| {
                let marks = TrialMarks::default();
                let given = Given {
                    id: &id,
                    at: now,
                    ms: Some(ms),
                    session: Some(&of),
                    saw_ai: false,
                    mode: None,
                    draws,
                    marks,
                };
                let bench = t.bench;
                let Some(run) = &mut t.versus else { return super::then(|s, _| s.versus.thinking = false) };
                if let Err(thrown) = run.answer(&deal, answer, &given) {
                    return super::then(move |s, app| s.versus_failed(app, "The answer could not be kept", &thrown));
                }
                let failed = t.save();
                let Some(run) = &mut t.versus else { return super::then(|s, _| s.versus.thinking = false) };
                let next = run.next_deal().and_then(|deal| {
                    let dealt = Dealt::of(bench, &rated(&deal), deal.substituted)?;
                    Ok((deal, dealt, run.progress()?))
                });
                super::then(move |s, app| s.versus_answered(app, next, failed))
            }))
        });
        self.versus.thinking = asked;
    }

    fn versus_answered(
        &mut self,
        app: &mut App,
        next: Result<(VersusDeal, Dealt, VersusResults), neue_core::shootout::Thrown>,
        failed: Option<String>,
    ) {
        self.versus.thinking = false;
        if let Some(why) = failed {
            app.failed(format!("The answer could not be kept: {why}"));
        }
        let now = (self.clock)();
        let Some((_, began, given)) = &mut self.versus.session else { return };
        *given += 1;
        let lasted = now - *began;
        match next {
            Ok((deal, dealt, progress)) => {
                self.versus_deal(deal, dealt, progress);
                self.versus.answers += 1;
                self.versus.lasted = lasted;
                self.reading = None;
            }
            Err(thrown) => self.versus_failed(app, "The answer could not be kept", &thrown),
        }
    }

    /// The session stopped, and its results shown.
    pub fn versus_stop(&mut self) {
        if self.versus.session.is_none() || self.versus.thinking {
            return;
        }
        self.versus.end();
        self.reading = None;
        self.versus.phase = Phase::Results;
        let asked = self.versus.line.as_mut().is_some_and(|line| {
            line.ask(Box::new(|t| {
                let read = t.versus.as_ref().map(|run| run.results(POOL));
                t.end();
                super::then(move |s, app| {
                    s.versus.thinking = false;
                    match read {
                        Some(Ok(results)) => {
                            s.reads += 1;
                            s.versus.results = Some(results);
                        }
                        Some(Err(thrown)) => s.versus_failed(app, "The results could not be read", &thrown),
                        None => {}
                    }
                })
            }))
        });
        self.versus.thinking = asked;
    }
}

fn rated(deal: &VersusDeal) -> neue_core::shootout::select::proposal::Proposal {
    neue_core::shootout::select::proposal::Proposal::Rate(deal.proposal.clone())
}
