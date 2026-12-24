//! A series of matches played by themselves (`BrainPairsRunner.kt`): each deal both ways, one seat with what its deck has
//! learned and without it, one match after another from the one Start. Every match keeps its own record, with the series' tag.

use neue_core::ai::brain::brain_pairs::{self, Game};

use super::duels::Duels;
use super::matches::{self, MatchChoice};
use crate::shell::App;

/// The series under way, or the last.
#[derive(Default)]
pub struct BrainPairs {
    /// How many matches were played to their end.
    pub played: usize,
    /// How many there are.
    pub total: usize,
    /// What there is to say of it.
    pub said: Option<String>,
    /// Its tag, while it plays.
    pub playing: Option<String>,
    /// The person's own Stop was for the series.
    by_person: bool,
    plan: Vec<Game>,
    choice: Option<(MatchChoice, usize)>,
    /// The match under way is over, and how: its words where it was cut short.
    pub(super) ended: Option<Result<(), String>>,
}

impl BrainPairs {
    /// `running`.
    pub fn running(&self) -> bool {
        self.playing.is_some()
    }

    fn over(&mut self, said: Option<String>) {
        self.playing = None;
        self.choice = None;
        self.said = said.or(self.said.take());
    }
}

/// `start(choice, seat, pairs)`: so many pairs of `choice`, `seat` without its brain in one of each; why it did not begin.
pub fn start(app: &mut App, choice: &MatchChoice, seat: usize, pairs: i32) -> Option<String> {
    let running = app.held::<Duels>().is_some_and(|d| d.pairs.running());
    let refused = match () {
        () if running => Some("A series is already playing."),
        () if pairs <= 0 => Some("Choose how many pairs."),
        () if seat >= choice.seats.len() => Some("Choose the seat that plays without its brain."),
        () => None,
    };
    if let Some(why) = refused {
        return Some(why.to_string());
    }
    let base = choice.seed.unwrap_or_else(matches::fresh_seed);
    let plan = brain_pairs::plan(base, pairs);
    app.with(|duels: &mut Duels, _| {
        duels.pairs = BrainPairs {
            total: plan.len(),
            said: Some(brain_pairs::words(base, pairs)),
            playing: Some(brain_pairs::tag(base, pairs)),
            plan,
            choice: Some((choice.clone(), seat)),
            ..BrainPairs::default()
        };
    });
    next(app);
    None
}

/// The next of its matches begun, or the series over.
fn next(app: &mut App) {
    let game = app.with(|duels: &mut Duels, _| {
        let pairs = &mut duels.pairs;
        let Some(g) = pairs.plan.get(pairs.played).copied() else {
            let total = pairs.total;
            pairs.over(Some(format!("Played all {total} matches: Test scores reads them, paired by deal.")));
            return None;
        };
        let (mut choice, seat) = pairs.choice.clone()?;
        choice.seed = Some(g.seed);
        choice.series.clone_from(&pairs.playing);
        for (i, s) in choice.seats.iter_mut().enumerate() {
            s.no_brain = i == seat && g.no_brain;
        }
        Some(choice)
    });
    let Some(choice) = game else { return };
    if let Some(why) = matches::start(app, &choice) {
        app.with(|duels: &mut Duels, _| duels.pairs.over(Some(format!("The series ended: {why}"))));
    }
}

/// After a match of the series is over: the next, or why it ends here.
pub(super) fn go_on(app: &mut App) {
    let on = app.with(|duels: &mut Duels, _| {
        let pairs = &mut duels.pairs;
        let ended = pairs.ended.take()?;
        if !pairs.running() {
            return None;
        }
        if let Err(words) = ended {
            // The person's Stop is a stop; a match that failed ends the series and says why.
            let (played, total) = (pairs.played, pairs.total);
            let said = if pairs.by_person {
                format!("Stopped after {played} of {total} matches: what was played is read as it stands.")
            } else {
                format!("The series ended after {played} of {total} matches: {words}")
            };
            pairs.over(Some(said));
            return None;
        }
        pairs.played += 1;
        Some(())
    });
    if on.is_some() {
        next(app);
    }
}

impl Duels {
    /// `stop()`: the match in play and the rest of the series.
    pub fn stop_the_pairs(&mut self) {
        self.pairs.by_person = true;
        self.matches.stop();
    }
}
