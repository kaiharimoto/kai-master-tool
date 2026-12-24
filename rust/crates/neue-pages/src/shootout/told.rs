//! What the page says to Ai (`Shootouts.describeForAi`, `resultsForAi`, `whatIfForAi`): read off the same fit as the page, on
//! the deck's own thread.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::search::card_index::CardIndex;
use neue_core::shootout::Thrown;
use neue_core::shootout::bench::shootout_reasons::ReasonCounts;
use neue_core::shootout::bench::{shootout_patterns, shootout_results_words, shootout_trust, shootout_trust_words};
use neue_core::shootout::teach::priors_brief;

use super::worker::Table;
use super::{Matchup, Shootouts};
use crate::shell::App;

/// An answer on its way: its words, or that it cannot be read and why; or what broke down. Let go of with nothing said where the
/// deck could not be read at all.
pub(crate) type Told = Receiver<Result<Result<String, String>, String>>;

fn name(cards: &CardIndex, id: i32) -> String {
    cards.by_id(CardId(id)).map_or_else(|| format!("#{id}"), |card| card.name.clone())
}

impl Shootouts {
    /// `read` done on the deck's thread; none where there is no deck on the page.
    fn tell(
        &mut self,
        read: impl for<'b, 'c> FnOnce(&Table<'b, 'c>, &CardIndex) -> Result<Result<String, String>, Thrown> + Send + 'static,
    ) -> Option<Told> {
        self.stand.as_ref()?;
        let cards = Arc::clone(&self.input.as_ref()?.cards);
        let (tell, told) = channel();
        let asked = self.ask(Box::new(move |t| {
            let said = read(t, &cards).map_err(|thrown| thrown.message);
            let _ = tell.send(said);
            Box::new(|_, _| ())
        }));
        asked.then_some(told)
    }

    /// `describeForAi()`: the matchup, its hands, the rubric and how far Ai is trusted, in words.
    pub(crate) fn describe(&mut self) -> Option<Told> {
        let (deck, rubric) = (self.deck_name.clone(), self.teach.rubric.clone());
        let (priors, results) = (self.priors.clone(), self.results.clone());
        self.tell(move |t, cards| {
            let (bench, name) = (t.bench, |id: i32| name(cards, id));
            let report = t.read(shootout_trust::read)?;
            let log = t.kept();
            let mut out =
                vec![shootout_trust_words::describe(&deck, bench, log, rubric.as_deref(), &report, &name)];
            let read = results.map_or_else(|| t.read(|run| run.results(&[])), Ok)?;
            let reading = priors_brief::describe(priors.as_ref(), &name);
            let reasons = ReasonCounts::of(&log.trials, &|id| bench.canonical(id)).words(name);
            let (alone, opponent) = (bench.alone(), bench.opponent_name.as_deref());
            let patterns = shootout_patterns::describe(&read.patterns, &read.plans, &read.strata, alone, opponent);
            for (title, said) in [
                (
                    "Your reading of the deck before the first hand (where the ratings start, the person's to change):",
                    reading,
                ),
                ("The person's reasons for hands they explained (theirs; they never move a rating):", reasons),
                (
                    "What the hands say \u{2014} opening patterns called at 95 % with every pattern counted, and siding \
                     plans compared on the hands they leave:",
                    patterns,
                ),
            ] {
                if !kotlin::is_blank(&said) {
                    out.push(format!("{title}\n{said}"));
                }
            }
            Ok(Ok(out.join("\n\n")))
        })
    }

    /// `resultsForAi()`: every card's number with its range, and what they are read from.
    pub(crate) fn describe_results(&mut self) -> Option<Told> {
        let deck = self.deck_name.clone();
        self.tell(move |t, cards| {
            let read = t.read(|run| run.results(&[]))?;
            let opponent = t.bench.opponent_name.as_deref();
            Ok(Ok(if read.kept == 0 {
                let against = opponent.map(|o| format!(" against \u{201c}{o}\u{201d}")).unwrap_or_default();
                format!("No hands judged yet for \u{201c}{deck}\u{201d}{against}: nothing is rated.")
            } else {
                shootout_results_words::describe(&read, &deck, opponent, &|id| name(cards, id))
            }))
        })
    }

    /// `whatIfForAi(from, to)`: a copy of one card made another, each a name or a passcode of one the hands have numbered.
    pub(crate) fn what_if(&mut self, from: Option<String>, to: Option<String>) -> Option<Told> {
        self.tell(move |t, cards| {
            let bench = t.bench;
            let find = |word: &String| -> Result<i32, String> {
                let w = kotlin::trim(word);
                let none = || format!("\u{201c}{word}\u{201d} is not a card Shootout has numbered for this deck.");
                if let Some(code) = kotlin::to_int_or_null(w) {
                    return Some(bench.canonical(code)).filter(|id| bench.own.contains(id)).ok_or_else(none);
                }
                let called = |id: &i32| cards.by_id(CardId(*id)).map(|c| c.name.as_str());
                let whole = |id: &&i32| called(id).is_some_and(|n| kotlin::equals_ignore_case(n, w));
                if let Some(id) = bench.own.iter().find(whole) {
                    return Ok(*id);
                }
                let part = |id: &&i32| called(id).is_some_and(|n| kotlin::contains_ignore_case(n, w));
                let mut near = bench.own.iter().filter(part);
                near.next().filter(|_| near.next().is_none()).copied().ok_or_else(none)
            };
            let (a, c) = match (from.as_ref().map(find).transpose(), to.as_ref().map(find).transpose()) {
                (Ok(a), Ok(c)) => (a, c),
                (Err(why), _) | (_, Err(why)) => return Ok(Err(why)),
            };
            let n = |id: i32| name(cards, id);
            let change = match (a, c) {
                (None, None) => return Ok(Err("Name from, to, or both.".into())),
                (Some(a), Some(c)) if a == c => return Ok(Err("from and to are the same card.".into())),
                (Some(a), Some(c)) => format!("One copy of {} made {}", n(a), n(c)),
                (None, Some(c)) => format!("One more {}, in the place of a copy of any other card alike", n(c)),
                (Some(a), None) => format!("One fewer {}, its place any other card of the deck alike", n(a)),
            };
            let by = t.read(|run| run.what_if(a, c))?;
            Ok(by
                .map(|by| shootout_results_words::what_if(&change, &by))
                .ok_or_else(|| "Nothing is judged yet to read a change from.".to_string()))
        })
    }

    /// `rubricTarget()`: the matchup a rubric is written for: an interview's while it is on screen, whatever the page turned to
    /// meanwhile, else the page's; none before the deck is read.
    /// `on`: the interview on screen, by its conversation's id.
    pub(crate) fn rubric_target(&self, app: &App, on: Option<&str>) -> Option<Matchup> {
        let interviewed = self.interviewing.as_ref().filter(|(id, _)| on == Some(id.as_str()));
        interviewed.map(|(_, of)| of.clone()).or_else(|| {
            let (deck, opponent) = self.target(app)?;
            let opponent_name = self.opponent_name().map(String::from);
            Some(Matchup { deck, deck_name: self.deck_name.clone(), opponent, opponent_name })
        })
    }

    /// The rubric of the interview begun last, as a review of what Ai learned names it (`reviewPath`).
    pub(crate) fn interviewed(&self) -> Option<String> {
        self.interviewing.as_ref().map(|(_, of)| format!("../{}", of.path()))
    }
}
