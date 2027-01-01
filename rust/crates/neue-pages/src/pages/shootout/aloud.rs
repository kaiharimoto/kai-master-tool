//! A session to a screen reader: the hand as it is dealt, what was answered, and what the page asks of it. A hand is not something
//! the keys come to, and the page's own keys answer it wherever they are, so without this nobody could judge one by ear.

use neue_core::shootout::bench::shootout_reasons as reasons;
use neue_core::shootout::bench::shootout_words as words;
use neue_core::shootout::bench::trial_draws::{Ordered, Shown};
use neue_core::shootout::store::shootout_log::{AiVerdict, LEFT, PERSON};

use super::{card_name, trial};
use crate::shell::App;
use crate::shootout::{Dealt, Shootouts, Stand, View, answer_of};

/// How far a listener has been told.
#[derive(Default, PartialEq)]
pub(super) struct Told {
    /// Whether hands are being dealt, and how many were answered since that began.
    dealing: bool,
    answers: usize,
    /// The hand on show, in words, and how many were answered before it.
    hand: Option<(usize, String)>,
    /// What effects drew of it, yours and theirs.
    drew: (Vec<i32>, Vec<i32>),
    /// The question about the hand just answered, Ai's own, and what is said of the session's pace.
    asks: [Option<String>; 3],
    /// Ai's answer to the hand on show, where that is shown first.
    verdict: Option<String>,
    tags: Vec<String>,
    decided: Option<i32>,
    results: bool,
}

/// `cards` by their names, one after another.
fn named(app: &App, cards: &[i32]) -> String {
    let name = |id: &i32| card_name(app, *id).unwrap_or_else(|| id.to_string());
    cards.iter().map(name).collect::<Vec<_>>().join(", ")
}

/// Whose hand it is and what is in it, the turn's draw apart.
fn hand(app: &App, whose: &str, cards: &[i32], draw: Option<i32>) -> String {
    let draw = draw.map(|card| format!(". Drawn for the turn: {}", named(app, &[card]))).unwrap_or_default();
    format!("{whose}: {}{draw}.", named(app, cards))
}

/// A hand as it was dealt: the situation, and every card on show.
fn dealt(app: &App, dealt: &Dealt) -> String {
    let mut said = vec![format!("{}.", words::situation(dealt.proposal.stratum()))];
    if let Some((one, other)) = dealt.pair() {
        let of = |whose, it: &Ordered| hand(app, whose, &it.opening, it.draw);
        said.extend([of("The left hand", one), of("The right hand", other)]);
    } else {
        let mine = dealt.mine(0);
        said.push(hand(app, "Your hand", &mine.opening, mine.draw));
    }
    let theirs = dealt.theirs(0);
    said.extend(theirs.map(|theirs| hand(app, "Their hand", &theirs.opening, theirs.draw)));
    said.join(" ")
}

/// What is asked of the hands, and the keys that answer.
fn question(rates: bool, alone: bool) -> String {
    if !rates {
        return "Which would you rather open with? Left or Right.".to_string();
    }
    let keys = words::SCALE.map(|answer| format!("{} {}", words::key_of(answer), words::label(answer, alone)));
    format!("{} {}.", words::question(alone), keys.join(", "))
}

/// Ai's answer in words: its band, or the hand it would rather open with.
fn says(verdict: &AiVerdict, alone: bool) -> Option<String> {
    let side = |side: &str| if side == LEFT { "The left hand" } else { "The right hand" }.to_string();
    let band = answer_of(verdict).map(|answer| words::label(answer, alone).to_string());
    band.or_else(|| verdict.prefer.as_deref().map(side))
}

fn alone(s: &Shootouts) -> bool {
    s.stand.as_ref().is_none_or(Stand::alone)
}

impl Told {
    fn now(app: &App, s: &Shootouts) -> Self {
        let versus = s.view == View::Versus;
        let (on, drawn, answers) =
            if versus { (&s.versus.dealt, s.versus.drawn, s.versus.answers) } else { (&s.dealt, s.drawn, s.answers) };
        let asking = s.asking.as_ref().filter(|_| !versus);
        // Nor is one behind a phone's note: it is said as it comes back.
        let on = on.as_ref().filter(|_| asking.is_none() && !trial::note_alone(app, s));
        let off_the_top = |shown: Shown| shown.drawn;
        let marks = asking.map_or((&s.marks.tags, s.marks.decisive), |asking| (&asking.tags, asking.decisive));
        let verdict = s.teach.verdict.as_ref().filter(|_| !versus && on.is_some() && app.settings().ai.enabled);
        Told {
            dealing: s.running() || s.compares(),
            answers,
            hand: on.map(|on| (answers, dealt(app, on))),
            drew: on.filter(|on| on.rates()).map_or_else(Default::default, |on| {
                (off_the_top(on.mine(drawn.0)), on.theirs(drawn.1).map(off_the_top).unwrap_or_default())
            }),
            asks: [
                asking.map(|asking| asking.question.clone()),
                s.teach.note.as_ref().and_then(|note| note.question.clone()),
                s.fatigue.as_ref().map(|(_, said)| said.clone()),
            ],
            verdict: verdict.and_then(|verdict| says(verdict, alone(s))),
            tags: marks.0.clone(),
            decided: marks.1,
            results: s.view == View::Results,
        }
    }

    /// What is new since `was`, said.
    fn news(&self, app: &App, s: &Shootouts, was: &Told) -> Vec<String> {
        let mut said = Vec::new();
        let on = if s.view == View::Versus { &s.versus.dealt } else { &s.dealt };
        let again = self.hand.is_some() && self.hand != was.hand;
        // Said back before what comes after it: the next hand, a question about this one, or Ai's own turn at the next.
        if was.dealing && self.answers > was.answers {
            let last = s.log.as_ref().filter(|_| s.view == View::Trial);
            let last = last.and_then(|log| log.trials.iter().rev().find(|t| t.judge == PERSON));
            said.push(last.map_or_else(|| "Your answer is kept.".to_string(), |t| trial::you_said(t, alone(s))));
        }
        said.extend(self.asks.iter().zip(&was.asks).filter(|(now, was)| now != was).filter_map(|(now, _)| now.clone()));
        if again {
            said.extend(self.hand.as_ref().map(|(_, words)| words.clone()));
            if !was.dealing
                && let Some(on) = on
            {
                said.push(question(on.rates(), alone(s)));
            }
        } else if (&self.hand, &self.asks[0]) == (&was.hand, &was.asks[0]) {
            for (whose, now, was) in [("Drew", &self.drew.0, &was.drew.0), ("They drew", &self.drew.1, &was.drew.1)] {
                let new = now.get(was.len()..).filter(|new| !new.is_empty());
                said.extend(new.map(|new| format!("{whose} {}.", named(app, new))));
            }
            said.extend(
                self.tags.iter().filter(|tag| !was.tags.contains(tag)).map(|tag| format!("{}.", reasons::words(tag))),
            );
            let off = was.tags.iter().filter(|tag| !self.tags.contains(tag));
            said.extend(off.map(|tag| format!("{}, taken back.", reasons::words(tag))));
            if self.decided != was.decided {
                let card = self.decided.map(|card| format!("Decided by {}.", named(app, &[card])));
                said.push(card.unwrap_or_else(|| "No card decided it.".to_string()));
            }
        }
        if self.verdict != was.verdict {
            let name = crate::pages::duel::ai_name(app);
            said.extend(self.verdict.as_ref().map(|answer| format!("{name} says: {answer}.")));
        }
        if self.results && !was.results {
            said.push("Results.".to_string());
        }
        said
    }
}

/// What came since `told`, said to whoever listens.
pub(super) fn follow(app: &App, told: &mut Told) {
    let Some(s) = app.held::<Shootouts>().filter(|_| app.listened) else {
        *told = Told::default();
        return;
    };
    let now = Told::now(app, s);
    if now != *told {
        let said = now.news(app, s, told);
        app.says(&said.join(" "));
        *told = now;
    }
}
