//! The studio's made-up answers for Shootout, one for one (`Shootouts.demo`, `ShootoutTeach.demo`), so its pictures and ours
//! are of the same hands.

use neue_core::kotlin::random::Random;
use neue_core::shootout::Thrown;
use neue_core::shootout::bench::deck_bench::Given;
use neue_core::shootout::bench::shootout_reasons::{self as reasons, TrialMarks};
use neue_core::shootout::bench::shootout_run::ShootoutRun;
use neue_core::shootout::bench::trial_draws::SeenDraws;
use neue_core::shootout::model::trial::Answer;
use neue_core::shootout::select::proposal::Proposal;
use neue_core::shootout::store::shootout_log::{
    AiVerdict, PERSON, RATE, ShootoutLog, StoredTrial, TrialNote, TrustSettings,
};
use neue_core::shootout::store::shootout_paths;
use neue_core::shootout::store::shootout_priors::{self, PairPick, RoleLean, ShootoutPriors};
use neue_core::shootout::teach::agreement::{APPRENTICE, AUDIT, CALIBRATION, EXAM, SOLO, SUPERVISED};
use neue_pages::shell::App;
use neue_pages::shootout::{Exam, Mode, Shootouts, View, WhyAsk};

/// When the demo's first hand was answered.
const BEGAN: i64 = 1_760_000_000_000;
/// The session's own seed.
const SEED: i64 = 5;

/// What the studio is asked to show.
#[derive(Debug, Clone, Default)]
pub struct Ask {
    pub answers: usize,
    pub show: View,
    /// `--shootout-teach=`.
    pub teach: Option<String>,
    /// `--shootout-why=`.
    pub why: Option<String>,
}

impl Ask {
    pub fn of(answers: usize, show: View) -> Self {
        Ask { answers, show, ..Ask::default() }
    }
}

type Run<'b, 'c> = ShootoutRun<'b, 'c>;

fn given(id: &str, i: usize, ms: Option<i64>) -> Given<'_> {
    Given {
        id,
        at: BEGAN + i as i64 * 7_000,
        ms,
        session: Some("demo"),
        saw_ai: false,
        mode: None,
        draws: SeenDraws::default(),
        marks: TrialMarks::default(),
    }
}

/// `answers` hands judged by one who likes the deck's most-played card.
fn judged(run: &mut Run<'_, '_>, answers: usize) -> Result<(), Thrown> {
    let bench = run.bench;
    let favourite = bench.own[0];
    let copies = |ids: &[i32]| ids.iter().filter(|id| **id == favourite).count() as i32;
    for i in 0..answers {
        let id = format!("demo-{i}");
        match run.next_proposal()? {
            Proposal::Rate(p) => {
                let ids = bench.ids(&p.hand);
                let mut each = ids.clone();
                each.sort_unstable();
                each.dedup();
                let theirs = p.opponent.as_ref().map_or(0, |hand| bench.opponent_ids(hand).len()) as i32;
                let score = copies(&ids) * 2 + each.len() as i32 - theirs / 3 + (i % 3) as i32 - 3;
                let answer = match score {
                    4.. => Answer::ClearWin,
                    2..=3 => Answer::LeanWin,
                    1 => Answer::CoinFlip,
                    0 => Answer::LeanLoss,
                    _ => Answer::ClearLoss,
                };
                run.answer(&p, answer, &given(&id, i, Some(3_000)))?;
            }
            Proposal::Compare(p) => {
                let left = copies(&bench.ids(&p.left)) >= copies(&bench.ids(&p.right));
                run.prefer(&p, left, &given(&id, i, None))?;
            }
        }
    }
    Ok(())
}

fn rated(t: &StoredTrial) -> bool {
    t.judge == PERSON && t.kind == RATE
}

/// `demoReasons`: a loss without the favourite bricked, one with it interrupted, the favourite deciding a win that holds it.
fn explained(run: &Run<'_, '_>) -> ShootoutLog {
    let (bench, mut log) = (run.bench, run.log().clone());
    let favourite = bench.own[0];
    for (i, t) in log.trials.iter_mut().enumerate() {
        if !rated(t) || i % 3 == 0 {
            continue;
        }
        let holds = t.hand.contains(&favourite);
        let loss = [Answer::ClearLoss, Answer::LeanLoss].iter().any(|a| Some(a.name()) == t.answer.as_deref());
        if loss {
            t.tags = vec![if holds { reasons::INTERRUPTED } else { reasons::BRICKED }.to_string()];
        } else if holds {
            t.tags = if !bench.alone() && i % 2 == 0 { vec![reasons::OUT_RESOURCED.to_string()] } else { Vec::new() };
            t.decisive = Some(favourite);
        }
    }
    log
}

/// `demoEarly`: the first twelve a calibration set Ai has not sat its exam on.
fn early(run: &Run<'_, '_>) -> ShootoutLog {
    let mut log = run.log().clone();
    for t in log.trials.iter_mut().filter(|t| t.judge == PERSON).take(12) {
        (t.mode, t.session) = (Some(CALIBRATION.to_string()), Some("cal-demo".to_string()));
    }
    log
}

/// `demoTeaching`: the answers read as a calibration set and apprentice sessions, Ai beside every one of them.
fn taught<'b, 'c>(
    run: &Run<'b, 'c>,
    again: &dyn Fn(ShootoutLog) -> Result<Run<'b, 'c>, Thrown>,
) -> Result<Run<'b, 'c>, Thrown> {
    let bench = run.bench;
    let mut random = Random::new(11);
    let mut log = run.log().clone();
    for (i, t) in log.trials.iter_mut().filter(|t| rated(t)).enumerate() {
        let mode = match i {
            0..32 => {
                t.session = Some("cal-demo".to_string());
                CALIBRATION
            }
            _ if i % 9 == 4 => AUDIT,
            _ if i % 11 == 7 => {
                t.saw_ai = true;
                SUPERVISED
            }
            _ => APPRENTICE,
        };
        t.mode = Some(mode.to_string());
    }
    let person: Vec<StoredTrial> = log.trials.iter().filter(|t| rated(t)).cloned().collect();
    let mut run = again(log)?;
    let mut ai = Vec::new();
    for (i, t) in person.iter().enumerate() {
        let Some(p) = bench.proposal(t).filter(|p| matches!(p, Proposal::Rate(_))) else { continue };
        let mine = Answer::ENTRIES.into_iter().find(|a| Some(a.name()) == t.answer.as_deref()).expect("an answer");
        let shift = match random.next_int_until(10) {
            0 => -2,
            1 | 2 => 1,
            3 => -1,
            _ => 0,
        };
        let moved = usize::try_from((mine.ordinal() as i32 + shift).clamp(0, 4)).expect("a place");
        let said = if t.saw_ai { mine } else { Answer::ENTRIES[moved] };
        let sure = if shift == 0 || shift == 1 {
            0.8 + 0.18 * random.next_double()
        } else {
            0.55 + 0.3 * random.next_double()
        };
        let verdict = AiVerdict {
            answer: Some(said.name().to_string()),
            sure: Some(sure),
            why: Some("Reads as the examples nearest it.".to_string()),
            model: Some("demo".to_string()),
            kind: Some(bench.kind_of(&p).key()),
            print: Some(bench.print.clone()),
            asked: Some(t.at - 1_000),
            ..AiVerdict::default()
        };
        let mode = if t.mode.as_deref() == Some(CALIBRATION) { EXAM } else { t.mode.as_deref().unwrap_or(APPRENTICE) };
        let (id, session) = (format!("{}~ai", t.id), t.session.as_deref());
        ai.push(bench.ai_answer(&p, verdict.clone(), (&id, t.at + 500), Some(&t.id), mode, session));
        if i % 5 == 0 {
            let q = run.next_proposal()?;
            if !matches!(q, Proposal::Rate(_)) {
                continue;
            }
            let likeliest = run.predict(&q, 0.0).likeliest.unwrap_or(said);
            let verdict = AiVerdict { answer: Some(likeliest.name().to_string()), sure: Some(0.9), ..verdict };
            let id = format!("{}~solo", t.id);
            ai.push(bench.ai_answer(&q, verdict, (&id, t.at + 700), None, SOLO, session));
        }
    }
    run.record_all(ai)?;
    // The studio's own notes name real cards, and none of the pictures show them.
    let notes = ["A trap on the starter", "A trap on the starter again", "Bricked", "The trap again"];
    let notes: Vec<TrialNote> = notes
        .iter()
        .enumerate()
        .map(|(k, text)| TrialNote {
            trial: person[(k * 5).min(person.len() - 1)].id.clone(),
            text: (*text).to_string(),
            at: BEGAN + k as i64 * 40_000,
            question: None,
        })
        .collect();
    run.amend(|log| ShootoutLog { notes, trust: Some(TrustSettings { bar: 0.85, sure: 0.8, solo: true }), ..log });
    Ok(run)
}

/// `Shootouts.demo`: `deck` judged alone or against `opponent`, then what is asked for shown.
pub fn demo(app: &mut App, deck: &str, opponent: Option<&str>, ask: &Ask) {
    let (deck, opponent) = (Some(deck.to_string()), opponent.map(String::from));
    app.with(|s: &mut Shootouts, app| {
        s.prepare(app, deck, opponent);
        s.settle(app);
        assert_eq!(s.problem, None);
        let (answers, show) = (ask.answers, ask.show);
        stage(s, ask.clone());
        s.settle(app);
        assert!(app.notes.said().is_none(), "the demo is dealt");
        if show == View::Trial {
            (s.answers, s.lasted) = (answers.min(14), 6 * 60_000);
        }
    });
    dressed(app, ask);
}

fn stage(s: &mut Shootouts, ask: Ask) {
    fn play<'b, 'c>(
        mut run: Run<'b, 'c>,
        again: &dyn Fn(ShootoutLog) -> Result<Run<'b, 'c>, Thrown>,
        ask: &Ask,
    ) -> Result<Run<'b, 'c>, Thrown> {
        judged(&mut run, ask.answers)?;
        let run = match ask.teach.as_deref() {
            None => run,
            Some("early") => again(early(&run))?,
            Some(_) => taught(&run, again)?,
        };
        if ask.why.is_some() { again(explained(&run)) } else { Ok(run) }
    }
    s.stage(SEED, ask.show, move |run, again| play(run, again, &ask));
}

/// What the studio sets on the trial by hand.
fn dressed(app: &mut App, ask: &Ask) {
    app.with(|s: &mut Shootouts, app| {
        match ask.why.as_deref() {
            Some("marks") => {
                // The hand's first card as the bench numbers it, not as it is shown.
                let hand = s.dealt.as_ref().filter(|dealt| dealt.rates()).map(|dealt| dealt.mine(0));
                if let (Some(hand), Some(stand)) = (hand, &s.stand) {
                    let held = |id: &i32| hand.opening.contains(id) || hand.draw == Some(*id);
                    let decisive = stand.own.iter().map(|(id, _)| *id).find(held);
                    s.marks = TrialMarks { tags: vec![reasons::BRICKED.to_string()], decisive };
                }
            }
            Some("ask") => {
                let trial = s.log.iter().flat_map(|log| &log.trials).rfind(|t| rated(t)).cloned();
                s.asking = trial.map(|trial| WhyAsk {
                    question: reasons::surprise_words(0.03),
                    tags: vec![reasons::INTERRUPTED.to_string()],
                    decisive: trial.hand.first().copied(),
                    note: "They had a trap for my only starter".to_string(),
                    trial,
                });
            }
            Some("fatigue") => {
                let ms: Vec<Option<i64>> = [4_000; 15].into_iter().chain([7_500; 15]).map(Some).collect();
                s.fatigue = reasons::fatigue(&ms, &[false; 30]);
            }
            _ => {}
        }
        match ask.teach.as_deref() {
            Some("calibration") => {
                if let Some(dealt) = &s.dealt {
                    let p = dealt.proposal.clone();
                    s.teach.stage(vec![p; neue_core::shootout::teach::calibration_set::SIZE], 11);
                }
            }
            Some("solo") => {
                s.teach.last_answered = s.log.as_ref().and_then(|log| log.trials.last()).map(|t| t.id.clone());
            }
            Some("supervised") => {
                s.teach.mode = Mode::Supervised;
                s.teach.verdict = Some(AiVerdict {
                    // The likeliest by the model, on the hand the studio deals.
                    answer: Some(Answer::LeanWin.name().to_string()),
                    sure: Some(0.82),
                    why: Some(
                        "A starter with a searcher behind it, and only one of their hand traps to play through."
                            .to_string(),
                    ),
                    ..AiVerdict::default()
                });
            }
            Some("judging") => (s.teach.mode, s.teach.judging) = (Mode::Supervised, true),
            Some("exam-running") => {
                let exam = Exam { done: 13, of: 32, running: true, left_ms: Some(95_000), ..Exam::default() };
                (s.teach.exam, s.view) = (Some(exam), View::Exam);
            }
            Some("exam") => {
                s.show_exam("cal-demo");
                s.settle(app);
            }
            _ => {}
        }
    });
}

/// `--shootout-priors=demo`: a reading of the deck as Ai's would be, written before the demo deals.
pub fn priors(app: &App, deck: &str, opponent: Option<&str>) {
    let library = app.library.as_deref().expect("a library");
    let stored = neue_store::decks::by_id(library, deck).expect("read").expect("a saved deck");
    let mut cards: Vec<i32> = Vec::new();
    for id in &stored.entry.deck.main {
        if !cards.contains(&id.0) {
            cards.push(id.0);
        }
    }
    let steps = [2, -1, 1, 0, -2];
    let whys = [
        "one card starts the engine and searches the rest",
        "dead going first, live only into their turn",
        "answers a board once it is made",
        "neither, by the text alone",
        "does nothing on its own",
    ];
    let roles = app.builder.groups.groups.ordered();
    let lean = |(i, role): (usize, &&neue_core::deck::deck_groups::DeckGroup)| RoleLean {
        role: role.name.clone(),
        step: steps[i % steps.len()],
        why: whys[i % whys.len()].to_string(),
        on: i != 3,
    };
    let pair = |a: usize, b: usize, why: &str, on| PairPick { a: cards[a], b: cards[b], why: why.to_string(), on };
    let priors = ShootoutPriors {
        leans: roles.iter().enumerate().map(lean).collect(),
        pairs: vec![
            pair(0, 1, "one searches the other", true),
            pair(2, 4, "both want the same once-a-turn summon", false),
        ],
        model: Some("studio".to_string()),
        at: BEGAN,
        summary: "Sets up one engine off one starter, and wins the turn after.".to_string(),
        ..ShootoutPriors::default()
    };
    let root = app.folder.as_ref().expect("a folder");
    root.create_dir(&shootout_paths::folder(deck)).expect("made");
    let text = shootout_priors::encode(&priors).expect("written");
    root.write(&shootout_paths::priors(deck, opponent), text.as_bytes()).expect("kept");
}
