//! The pool searched away from the frame's thread (`DeckBuilderState.runSearch`, `SearchStudio`'s own): the largest pool
//! takes longer than a frame, so what was found last stands until the next is found, and only the last asked is ever shown.

use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::deck::deck_rules::DeckRules;
use neue_core::model::card::CardId;
use neue_core::search::card_filter::CardFilter;
use neue_core::search::card_index::CardIndex;
use neue_core::search::search_query::SearchScope;

use crate::shell::Waker;
use crate::work::{Came, Work};

/// The facets of a search: one object, so another is another search.
pub type Facets = Arc<CardFilter<'static>>;

/// What is asked of the pool.
pub(crate) struct Question {
    /// The words.
    pub query: String,
    /// Where they are read.
    pub scope: SearchScope,
    /// What is kept besides.
    pub facets: Facets,
    /// The rules the facets are read by, and the day.
    pub rules: DeckRules,
    /// Today, `yyyy-MM-dd`.
    pub today: String,
    /// The pool.
    pub pool: Arc<CardIndex>,
    /// The most cards listed.
    pub limit: usize,
}

/// The same question, whatever it was made from: a rules' list is known by its name.
impl PartialEq for Question {
    fn eq(&self, other: &Self) -> bool {
        let rules = |q: &Self| (q.rules.format, q.rules.genesys_cap);
        self.query == other.query
            && self.scope == other.scope
            && Arc::ptr_eq(&self.facets, &other.facets)
            && Arc::ptr_eq(&self.pool, &other.pool)
            && (self.limit, &self.today, rules(self)) == (other.limit, &other.today, rules(other))
            && (&self.rules.as_of, &self.rules.list_name) == (&other.rules.as_of, &other.rules.list_name)
    }
}

/// What was found: the first of the cards, how many matched, and how many of those by their text alone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    /// The cards listed.
    pub ids: Vec<CardId>,
    /// How many matched.
    pub matched: usize,
    /// How many of them by their text.
    pub by_text: usize,
}

impl Question {
    fn answer(&self, cancelled: impl FnMut() -> bool) -> Answer {
        let source = self.rules.ban_source();
        let facets: &CardFilter<'_> = &self.facets;
        let filter = CardFilter {
            format: self.rules.format,
            ban_source: Some(&*source),
            rules: Some(&self.rules),
            today: self.today.clone(),
            ..facets.clone()
        };
        let found = self.pool.search(&self.query, &filter, self.scope, self.limit, cancelled);
        Answer {
            ids: found.cards.iter().map(|card| card.id).collect(),
            matched: found.match_count,
            by_text: found.effect_match_count,
        }
    }
}

/// A search of the pool and what it last found.
#[derive(Default)]
pub(crate) struct Finder {
    found: Option<(Arc<Question>, Answer)>,
    /// The question being answered.
    under_way: Option<(Arc<Question>, Work<Answer>)>,
}

impl Finder {
    /// What was found last; none before anything was.
    pub fn answer(&self) -> Option<&Answer> {
        self.found.as_ref().map(|(_, answer)| answer)
    }

    /// Whether what was found last answers `question`.
    pub fn answers(&self, question: &Question) -> bool {
        self.found.as_ref().is_some_and(|(asked, _)| **asked == *question)
    }

    /// The question answered last: another object for each answer.
    pub fn asked(&self) -> Option<&Arc<Question>> {
        self.found.as_ref().map(|(asked, _)| asked)
    }

    /// Whether something is being looked for.
    #[cfg(test)]
    pub fn looking(&self) -> bool {
        self.under_way.is_some()
    }

    /// `question` answered here and now.
    pub fn here(&mut self, question: Question) {
        self.under_way = None;
        if !self.answers(&question) {
            let answer = question.answer(|| false);
            self.found = Some((Arc::new(question), answer));
        }
    }

    /// `question` answered on a thread of its own after `pause`, which another question asked meanwhile saves it; the one
    /// before it is let go. Nothing for the one being answered already.
    pub fn away(&mut self, question: Question, pause: Duration, waker: &Waker) {
        if self.under_way.as_ref().is_some_and(|(asked, _)| **asked == question) {
            return;
        }
        self.under_way = None;
        if self.answers(&question) {
            return;
        }
        let question = Arc::new(question);
        let asked = Arc::clone(&question);
        let begun = Work::begin("search", waker.clone(), move |stop, tell| {
            let until = Instant::now() + pause;
            while !stop.stopped() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            let answer = asked.answer(|| stop.stopped());
            if !stop.stopped() {
                tell.say(answer);
            }
        });
        if let Ok(work) = begun {
            self.under_way = Some((question, work));
        } else {
            // No thread to be had: the window waits for it.
            let answer = question.answer(|| false);
            self.found = Some((question, answer));
        }
    }

    /// What came of the search under way. Whether there is something new to show.
    pub fn hear(&mut self) -> bool {
        let Some((asked, work)) = &self.under_way else { return false };
        match work.next() {
            None => false,
            Some(Came::Found(answer)) => {
                self.found = Some((Arc::clone(asked), answer));
                self.under_way = None;
                true
            }
            // It died, or ended with nothing said: what was found before stands, and is not asked for again.
            Some(Came::Died(_) | Came::Over) => {
                let kept = self.found.take().map(|(_, answer)| answer).unwrap_or_default();
                self.found = Some((Arc::clone(asked), kept));
                self.under_way = None;
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::model::card::Card;

    fn pool(many: i32) -> Arc<CardIndex> {
        let one = |n| Card { id: CardId(n), name: format!("Made-up {n}"), ..Card::default() };
        Arc::new(CardIndex::build((1..=many).map(one).collect()))
    }

    fn ask(pool: &Arc<CardIndex>, facets: &Facets, query: &str) -> Question {
        Question {
            query: query.into(),
            scope: SearchScope::All,
            facets: Arc::clone(facets),
            rules: DeckRules::default(),
            today: "2026-12-23".into(),
            pool: Arc::clone(pool),
            limit: 150,
        }
    }

    fn wait(finder: &mut Finder) {
        let begun = Instant::now();
        while !finder.hear() {
            assert!(begun.elapsed() < Duration::from_secs(60), "nothing was found");
            std::thread::yield_now();
        }
    }

    #[test]
    fn of_questions_asked_faster_than_they_are_answered_only_the_last_is_shown() {
        let (pool, facets, waker) = (pool(4_000), Facets::default(), Waker::default());
        let mut finder = Finder::default();
        finder.here(ask(&pool, &facets, ""));
        assert_eq!(finder.answer().map(|a| (a.ids.len(), a.matched)), Some((150, 4_000)));
        for query in ["m", "ma", "mad", "made-up 39", "made-up 399", "made-up 3999"] {
            finder.away(ask(&pool, &facets, query), Duration::ZERO, &waker);
            assert_eq!(finder.answer().map(|a| a.matched), Some(4_000), "what stood still stands");
        }
        wait(&mut finder);
        assert_eq!(finder.answer().map(|a| a.ids[0]), Some(CardId(3_999)));
        assert!(!finder.looking() && !finder.hear());
    }

    #[test]
    fn a_question_is_asked_once_and_one_answered_already_not_at_all() {
        let (pool, facets, waker) = (pool(50), Facets::default(), Waker::default());
        let mut finder = Finder::default();
        finder.here(ask(&pool, &facets, "7"));
        finder.away(ask(&pool, &facets, "7"), Duration::ZERO, &waker);
        assert!(!finder.looking());
        finder.away(ask(&pool, &facets, "8"), Duration::ZERO, &waker);
        let first = finder.under_way.as_ref().map(|(asked, _)| Arc::as_ptr(asked));
        finder.away(ask(&pool, &facets, "8"), Duration::ZERO, &waker);
        assert_eq!(finder.under_way.as_ref().map(|(asked, _)| Arc::as_ptr(asked)), first);
        // Back to the first before the second came: nothing is to come.
        finder.away(ask(&pool, &facets, "7"), Duration::ZERO, &waker);
        assert!(!finder.looking());
        // Other facets, the same as they may be, are another question.
        finder.away(ask(&pool, &Facets::default(), "7"), Duration::ZERO, &waker);
        assert!(finder.looking());
    }
}
