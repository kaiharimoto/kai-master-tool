//! Test scores (`TrustDialog.kt`): how a connection does on questions with known answers, a row a set with its last score and
//! what that means for the person, and opened out what it asked and missed. What is measured without one stands under them.
//!
//! Run says what it would spend, and then the questions are asked ([`super::exams`]), whether the dialog stays or not.

use std::collections::BTreeSet;

use neue_core::ai::brain::{brain_measure, brain_series};
use neue_core::ai::chat::Usage;
use neue_core::ai::eval::puzzles::{self, Puzzle};
use neue_core::ai::eval::trials;
use neue_core::ai::eval::trust_words::{self, Verdict};
use neue_core::ai::eval::{self, EvalRun, EvalSet, Graded, eval_sets, puzzle_table};
use neue_core::ai::exam::author_exam;
use neue_core::ai::predict::predictions::{self, Prediction};
use neue_core::ai::proposals::proposals::Proposal;
use neue_core::ai::proposals::{proposal_score, proposals};
use neue_core::ai::providers::prices::{self, Price};
use neue_core::ai::report::session_report;
use neue_core::ai::text::chat_markdown;
use neue_core::duel::Thrown;
use neue_core::duel::record::duel_results::{self, DuelResult};
use neue_core::kotlin;
use neue_core::search::card_index::CardIndex;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::stored::generated::{AiConnection, PrepDoc, TestGame};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use neue_profile::DataRoot;
use skia_safe::textlayout::TextAlign;

use super::answer::{CARD, Sheet};
use super::cards::Names;
use super::context::labelled;
use super::exams::{self, Exams, Progress, Trial};
use super::memory::on_disk;
use super::{ablation, hands, ladder, nights, playbook_series, scores};
use crate::library;
use crate::pages::duel::duels::Duels;
use crate::prep::ledgers::Ledgers;
use crate::prep::{self, Prep};
use crate::shell::{After, App, Dialog, Drawn, Held, Menu, Row};
use crate::work::{Came, Work};

const CONNECTION: &str = "ai:trust:connection";
const TRIES: &str = "ai:trust:tries:";
/// What each of a set's own begins with, then its place.
const OPEN: &str = "ai:trust:open:";
const RUN: &str = "ai:trust:run:";
const REALLY: &str = "ai:trust:really";
const CANCEL: &str = "ai:trust:cancel";
const STOP: &str = "ai:trust:stop";
const CLOSE: &str = "ai:trust:close";
const TOGETHER: &str = "ai:trust:together";

/// How many times each question may be asked.
const TIMES: [(i32, &str); 2] = [(1, "Once"), (3, "3 times")];
/// How far in what is said of a set stands, in dp.
const IN: f32 = 30.0;
/// The misses named; the rest are counted.
const NAMED: usize = 5;

/// What the puzzles score with no model at all: doing nothing, only attacking, and the solutions known.
type Bounds = [usize; 3];

/// Something worked out away from the window.
enum Found {
    Sets(Vec<EvalSet>, Bounds),
    /// What the app's own search solves.
    Searched(usize),
    Said(Box<Measured>),
}

/// What is measured with no connection: the lines of each part.
#[derive(Default)]
struct Measured {
    suggestions: Vec<String>,
    /// Each model that made predictions, and how they went.
    predictions: Vec<(String, String)>,
    brain: Option<Vec<String>>,
}

/// The connection just chosen from the menu, which closes over the dialog before it hears of it.
#[derive(Default)]
struct Picked(Option<String>);

impl Held for Picked {
    fn make(_: &App) -> Self {
        Picked::default()
    }
}

/// The dialog.
pub(super) struct Trust {
    connection: Option<String>,
    tries: i32,
    /// The set whose run asks first.
    asking: Option<usize>,
    /// The sets opened out.
    open: Vec<usize>,
    /// Every run kept for the connection, the oldest first, and how many had ended as they were read.
    runs: Vec<EvalRun>,
    ended: usize,
    sets: Vec<EvalSet>,
    bounds: Bounds,
    searched: Option<usize>,
    measured: Option<Measured>,
    work: Option<Work<Found>>,
    cards: Names,
    /// A crew tried against one loop, which ends with the dialog; what it came to is kept nowhere.
    trial: Option<Box<dyn Trial>>,
    tried: Vec<String>,
}

/// Roughly what a question of `set` costs, in tokens (`tokensEach`).
fn tokens_each(set: &EvalSet) -> i64 {
    match set.id.as_str() {
        eval_sets::PUZZLES => 30_000,
        eval_sets::OPTIMIZE => 24_000,
        eval_sets::DECKLIST_PICTURES => 8_000,
        _ => 6_000,
    }
}

/// `12k`, `1.4M`.
fn counted(n: i64) -> String {
    match n {
        n if n >= 1_000_000 => format!("{}M", library::fixed(n as f64 / 1_000_000.0, 1)),
        n if n >= 1_000 => format!("{}k", n / 1_000),
        n => n.to_string(),
    }
}

/// How many of the puzzles `plays` passes.
fn passed(plays: impl Fn(&Puzzle) -> Result<Graded, Thrown>) -> usize {
    puzzles::ALL.iter().filter(|puzzle| plays(puzzle).is_ok_and(|graded| graded.pass)).count()
}

/// A connection in the menu of them all, its model after it.
fn called(connection: &AiConnection) -> String {
    let label = if kotlin::is_blank(&connection.label) { &connection.provider } else { &connection.label };
    if kotlin::is_blank(&connection.model) { label.clone() } else { format!("{label} \u{b7} {}", connection.model) }
}

/// What the measures with no connection are read from, taken from the app.
struct From {
    root: DataRoot,
    doc: PrepDoc,
    deck: Option<String>,
    now: i64,
}

impl From {
    fn text(&self, path: &str) -> Option<String> {
        on_disk(&self.root, path).ok().flatten()
    }

    /// The duels ended here, those that read.
    fn duels(&self) -> Vec<DuelResult> {
        let kept = prep::files_in(&self.root, &format!("duel/{}", duel_results::FOLDER));
        kept.iter().filter_map(|(_, text)| duel_results::decode(text)).collect()
    }

    /// Every game of the decks these proposals are of, from the one ledger.
    fn games(&self, of: &[Proposal]) -> Vec<TestGame> {
        // With no field to find them in, no deck's cards are asked for.
        let pool = CardIndex::default();
        let ledgers = Ledgers::new(&self.doc, &[], &pool, Some(&self.root));
        let decks: BTreeSet<&str> = of.iter().map(|p| p.deck_id.as_str()).collect();
        decks.into_iter().flat_map(|deck| ledgers.read(Some(deck), None).all).collect()
    }

    fn measured(&self) -> Measured {
        let duels = self.duels();
        let books = self.root.list(&format!("ai/{}", proposals::FOLDER)).unwrap_or_default();
        let books =
            books.iter().map(|name| proposals::decode(self.text(&format!("{}/{name}", proposals::FOLDER)).as_deref()));
        let all: Vec<_> = books.flat_map(|book| book.proposals).collect();
        let score = proposal_score::score(&all, &self.games(&all));
        let kept = predictions::read(self.text(predictions::PATH).as_deref());
        // Settled as they are read, and written by whoever makes them.
        let settled = predictions::settle(&kept, &duels, &self.doc.games, &self.doc.events, self.now);
        let mut models: Vec<(String, Vec<Prediction>)> = Vec::new();
        for one in &settled {
            let model = if kotlin::is_blank(&one.model) { "a model" } else { &one.model };
            match models.iter_mut().find(|(name, _)| name == model) {
                Some((_, own)) => own.push(one.clone()),
                None => models.push((model.to_string(), vec![one.clone()])),
            }
        }
        let brain = self.deck.as_ref().map(|deck| {
            let runs = author_exam::read(self.text(&author_exam::path(deck)).as_deref());
            let reports = session_report::read(self.text(&session_report::path(deck)).as_deref());
            let series = brain_series::read(&duels, deck, None);
            brain_measure::read(&runs, &settled, reports.last(), Some(&series)).lines()
        });
        Measured {
            suggestions: kotlin::lines(&proposal_score::words(&score)).into_iter().map(str::to_string).collect(),
            predictions: models.into_iter().map(|(model, own)| (model, predictions::words(&own))).collect(),
            brain,
        }
    }
}

impl Trust {
    /// It as it opens, on the connection in use.
    pub fn new(app: &mut App) -> Self {
        ablation::read(app);
        ladder::load(app);
        playbook_series::load(app);
        nights::load(app);
        let connection = app.settings().ai.connection().map(|c| c.id.clone());
        let from = app.folder.clone().map(|root| {
            let doc = app.with(|prep: &mut Prep, _| prep.doc().clone());
            From { root, doc, deck: app.builder.deck_id.clone(), now: library::now() }
        });
        // The puzzles played with no model are a moment's work, and the search over them seconds': none on the frame.
        let work = Work::begin("Test scores", app.waker.clone(), move |asked, tell| {
            tell.say(Found::Said(Box::new(from.map(|from| from.measured()).unwrap_or_default())));
            let bounds = [passed(puzzle_table::nothing), passed(puzzle_table::greedy), passed(puzzle_table::solved)];
            tell.say(Found::Sets(eval_sets::all(), bounds));
            if let Some(solved) = ladder::puzzles_searched(|| asked.stopped()) {
                tell.say(Found::Searched(solved));
            }
        });
        let mut trust = Trust {
            connection: None,
            tries: 1,
            asking: None,
            open: Vec::new(),
            runs: Vec::new(),
            ended: 0,
            sets: Vec::new(),
            bounds: [0; 3],
            searched: None,
            measured: None,
            work: work.map_err(|why| app.note(why)).ok(),
            cards: Names::default(),
            trial: None,
            tried: Vec::new(),
        };
        trust.turn(app, connection);
        trust
    }

    /// The sets at the places `at` opened out.
    pub fn open_out(&mut self, at: &[usize]) {
        self.open = at.to_vec();
    }

    /// Another connection's scores.
    fn turn(&mut self, app: &App, connection: Option<String>) {
        (self.connection, self.asking) = (connection, None);
        self.read(app);
    }

    /// Its runs as they are kept now.
    fn read(&mut self, app: &App) {
        self.runs = exams::kept(app, self.connection.as_deref());
        self.ended = app.held::<Exams>().map_or(0, Exams::ended);
    }

    fn on<'a>(&self, app: &'a App) -> Option<&'a AiConnection> {
        let id = self.connection.as_deref()?;
        app.settings().ai.connections.iter().find(|c| c.id == id)
    }

    /// The set's newest run, and the one before it.
    fn last(&self, set: &EvalSet) -> (Option<&EvalRun>, Option<&EvalRun>) {
        let mut own: Vec<&EvalRun> = self.runs.iter().filter(|run| run.set == set.id).collect();
        own.sort_by_key(|run| run.at);
        let last = own.pop();
        (last, own.pop())
    }

    /// The connection chosen, and how many times each question is asked.
    fn picks(&self, kit: &Kit, app: &App, on: &AiConnection) -> Node {
        let choice = kit.choice_menu(&called(on)).pressing(Press::labelled(CONNECTION, "connection"));
        let connection = labelled(kit, "Connection", vec![choice]);
        let words = TIMES.map(|(times, words)| {
            let chosen = times == self.tries;
            kit.chosen_word(words, chosen, chosen).pressing(Press::new(format!("{TRIES}{times}")))
        });
        let row = kit.across(0, words.into()).outside(vec![kit.flush_start()]);
        let times = Node::column(0, Bias::START, vec![kit.label("Tries", false), row]);
        if app.builder.form.phone() {
            return Node::column(kit.px(12.0), Bias::START, vec![connection, times]);
        }
        Node::row(kit.px(16.0), Bias::END, vec![connection.weighted(1.0, true), times])
    }

    /// A set's row (`SetRow`), the `n`th from nothing.
    fn row(&self, kit: &Kit, app: &App, on: &AiConnection, n: usize) -> Node {
        let (set, phone) = (&self.sets[n], app.builder.form.phone());
        let asked = app.held::<Exams>().and_then(Exams::progress);
        let (busy, asked) = (asked.is_some(), asked.filter(|asked| asked.set == set.id));
        let (last, before) = self.last(set);
        let greedy = (set.id == eval_sets::PUZZLES).then_some(self.bounds[1]);
        let verdict = last.and_then(|run| trust_words::verdict(set, run, greedy));
        let verdict = verdict.map(|of| kit.label(of.words(), of != Verdict::Yourself));
        let run = (self.asking != Some(n) && asked.is_none()).then(|| {
            let words = if last.is_none() { "Run" } else { "Run again" };
            let press = Press::new(format!("{RUN}{n}")).unless(busy, Some("Another set is running"));
            kit.action(words, ActionStyle { disabled: busy, ..ActionStyle::default() }).pressing(press)
        });
        let mut head = vec![numbered(kit, n + 1), titled(kit, &set.title)];
        head.push(last.map_or_else(|| kit.words("Not run", false, true), |run| kit.title(&headline(set, run), false)));
        let (beside, below) = if phone { (Vec::new(), [verdict, run]) } else { (vec![verdict, run], [None, None]) };
        head.extend(beside.into_iter().flatten());
        let mut parts = vec![Node::row(kit.px(12.0), Bias::CENTER, head).with(Modifier::FillMaxWidth)];
        if set.checker {
            let name = app.assistant();
            let about = format!(
                "The pass that checks {name}'s answers after it replies ({}).",
                crate::places::to(SettingsTopic::Connections, Some("Chat settings"), "Ai \u{203a} Fact-check")
            );
            parts.push(under(kit, kit.words(&about, false, true)));
        }
        if set.regression {
            let about = "The app's own tools answer these, so nearly every answer should be right. If this falls, the app \
                         is at fault and not the model.";
            parts.push(under(kit, kit.words(about, false, true)));
        }
        let fell = last.and_then(|run| trust_words::regressed(set, before, run));
        parts.extend(fell.map(|words| under(kit, kit.words(&words, false, false))));
        parts.extend(last.filter(|_| phone).map(|run| under(kit, kit.label(&ran_when(app, run), true))));
        let [verdict, run] = below;
        let mut foot: Vec<Node> = verdict.into_iter().collect();
        foot.push(if phone {
            Node::space().weighted(1.0, true)
        } else {
            kit.label(&last.map(|run| ran_when(app, run)).unwrap_or_default(), true).weighted(1.0, true)
        });
        let missed = last.map_or(0, |run| run.items.iter().filter(|item| !item.first_pass).count());
        let opened = self.open.contains(&n);
        let more = match () {
            () if opened => "Less".to_string(),
            () if missed > 0 => format!("{missed} missed"),
            () if last.is_some() => "Details".to_string(),
            () => "About".to_string(),
        };
        foot.push(kit.action(&more, ActionStyle::default()).pressing(Press::new(format!("{OPEN}{n}"))));
        foot.extend(run);
        parts.push(inset(kit, Node::row(kit.px(12.0), Bias::CENTER, foot)));
        if let Some(asked) = asked {
            parts.push(inset(kit, going(kit, asked)));
        } else if self.asking == Some(n) {
            parts.push(inset(kit, self.asks(kit, set, on, phone)));
        }
        if opened {
            parts.push(inset(kit, self.details(kit, app, set, last, on)));
        }
        Node::column(kit.px(4.0), Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    /// What a run will spend, in tokens and at list prices, before it does.
    fn asks(&self, kit: &Kit, set: &EvalSet, on: &AiConnection, phone: bool) -> Node {
        let questions = set.items.len() as i64 * i64::from(self.tries);
        let spend = questions * tokens_each(set);
        let price = prices::of_connection(&on.provider, on.base_url.as_deref(), &on.model);
        let plural = if questions == 1 { "" } else { "s" };
        let said = format!("{questions} question{plural} \u{b7} \u{2248} {} tokens on this connection", counted(spend));
        let cost = prices::words(price.map(|price: &Price| prices::estimate(price, spend)));
        let words = Node::column(0, Bias::START, vec![kit.words(&said, false, false), kit.words(&cost, false, false)]);
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        let ways = vec![
            kit.action("Run now", primary).pressing(Press::new(REALLY)),
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
        ];
        let node = if phone {
            Node::column(kit.px(8.0), Bias::START, vec![words, Node::row(kit.px(10.0), Bias::CENTER, ways)])
        } else {
            let row = std::iter::once(words.weighted(1.0, true)).chain(ways).collect();
            Node::row(kit.px(10.0), Bias::CENTER, row)
        };
        node.with(Modifier::Padding(0, kit.px(4.0), 0, 0))
    }

    /// A set opened out (`Details`): what it asks, what the score means, what it cost and what it missed.
    fn details(&self, kit: &Kit, app: &App, set: &EvalSet, last: Option<&EvalRun>, on: &AiConnection) -> Node {
        let mut parts = vec![kit.words(&set.about, false, false)];
        if let Some(run) = last {
            let (figure, words) = if set.checker {
                let of = trust_words::checker(set, run);
                let plural = if of.alarms == 1 { "" } else { "s" };
                let words = format!("false alarm{plural} in {} clean answers: how often it cries wolf", of.clean);
                (of.alarms.to_string(), words)
            } else {
                let share = |of: f64| (of * 100.0) as i32;
                let all = if run.tries > 1 {
                    format!(" \u{b7} right all {} times {}%", run.tries, share(run.pass_all()))
                } else {
                    String::new()
                };
                (format!("{}%", share(run.pass_at_1())), format!("right first time{all}"))
            };
            let words = kit.words(&words, false, true).with(Modifier::Padding(0, 0, 0, kit.px(3.0)));
            parts.push(Node::row(kit.px(8.0), Bias::END, vec![kit.title(&figure, false), words]));
        }
        if set.id == eval_sets::PUZZLES {
            parts.push(self.scale(kit, last.map(|run| run.items.iter().filter(|item| item.first_pass).count())));
        }
        parts.push(kit.words(&trust_words::bars_words(set), false, true));
        if let Some(run) = last {
            let cost = cost_words(app, set, run, &on.provider);
            parts.push(kit.nu_text(&cost, Role::Label, kit.colors.quiet, Some(3), TextAlign::Left));
            parts.extend(self.misses(kit, app, set, run));
        }
        Node::column(kit.px(8.0), Bias::START, parts).with(Modifier::Padding(0, kit.px(8.0), 0, 0))
    }

    /// The puzzles' frame of reference (`PuzzleScale`): where no model at all lands, and this score on the same line.
    fn scale(&self, kit: &Kit, score: Option<usize>) -> Node {
        let [nothing, greedy, solved] = self.bounds;
        let searched = self.searched.map(|n| format!(" The app's own search, with no model, scores {n}."));
        let own = score.map(|n| format!(" The square is this connection's {n}."));
        let words = format!(
            "For scale: a player who does nothing scores {nothing}; one who only attacks scores {greedy}; the known solutions \
             score {solved}.{}{}",
            searched.unwrap_or_default(),
            own.unwrap_or_default()
        );
        let track = scores::puzzles(kit, self.bounds, puzzles::ALL.len().max(1), score);
        Node::column(kit.px(4.0), Bias::START, vec![track, kit.words(&words, false, true)]).with(Modifier::FillMaxWidth)
    }

    /// The first few it got wrong, each led by its question (`Misses`).
    fn misses(&self, kit: &Kit, app: &App, set: &EvalSet, run: &EvalRun) -> Option<Node> {
        let missed: Vec<_> = run.items.iter().filter(|item| !item.first_pass).collect();
        if missed.is_empty() {
            return None;
        }
        let sheet = Sheet {
            kit,
            pool: &app.builder.cards,
            names: &self.cards,
            faces: &app.faces,
            corner: &|card| app.builder.listed(card),
            phone: app.builder.form.phone(),
            pictured: false,
        };
        let line = |outcome: &&eval::ItemOutcome| {
            let item = set.items.iter().find(|item| item.id == outcome.id);
            let miss = trust_words::miss(item, outcome, trust_words::GIST);
            let mut words = chat_markdown::inline(&miss.question);
            let lead = if words.is_empty() { "" } else { " \u{2014} " };
            words.push(chat_markdown::Inline::Text(format!("{lead}{}", miss.verdict)));
            sheet.tailed(&words, &format!("  \u{b7}  {}", miss.id))
        };
        let mut lines: Vec<Node> = missed.iter().take(NAMED).map(line).collect();
        if missed.len() > NAMED {
            lines.push(kit.words(&format!("and {} more", missed.len() - NAMED), false, true));
        }
        Some(Node::column(kit.px(6.0), Bias::START, lines))
    }

    /// A crew tried against one loop on the connection in use (`CrewTrialSection`).
    fn together(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let items: usize =
            self.sets.iter().filter(|set| trials::SETS.contains(&set.id.as_str())).map(|set| set.items.len()).sum();
        let quiet = |words: &str| kit.words(words, false, true);
        let mut parts = vec![quiet(&format!(
            "The {items} questions of hand odds, rulings and card truth, asked twice on your connection: once by a lead that may \
             send up to {} scouts out at once, once by one Ai alone \u{2014} each question held to the same {}k tokens, graded \
             by code and read as pairs. It spends on your connection, about two Test scores runs.",
            trials::SCOUTS,
            trials::BUDGET / 1000
        ))];
        parts.push(match app.settings().ai.connection() {
            _ if self.sets.is_empty() => quiet("Reading the questions\u{2026}"),
            None => quiet("Set up a connection first."),
            Some(on) if exams::own_loop(app, on) => {
                quiet("API connections only: a plan's command-line app runs its own loop.")
            }
            Some(_) if self.trial.is_some() => kit.working("Asking", None),
            Some(_) => kit.action("Run", ActionStyle::default()).pressing(Press::new(TOGETHER)),
        });
        parts.extend(self.tried.iter().map(|line| kit.words(line, false, false)));
        parts
    }

    /// What is measured with no connection, the `n`th part from one.
    fn sections(&self, kit: &Kit, app: &App, n: usize) -> Vec<Node> {
        let name = app.assistant();
        let reading = |words: &str| vec![kit.words(words, false, true)];
        let plain = |words: &[String]| words.iter().map(|words| kit.words(words, false, false)).collect::<Vec<_>>();
        let quiet = |words: &str| kit.words(words, false, true);
        let measured = self.measured.as_ref();
        let mut suggestions = measured.map_or_else(
            || reading("Reading the proposals\u{2026}"),
            |of| {
                let lines = of.suggestions.iter().enumerate();
                lines
                    .map(|(i, line)| if i == 0 { line.as_str() } else { line.strip_prefix("- ").unwrap_or(line) })
                    .map(|line| kit.words(line, false, false))
                    .collect()
            },
        );
        suggestions.push(quiet(&format!(
            "A suggestion is scored once its deck has {} games on each side of the change, at the versions it came from and \
             made.",
            proposal_score::MIN_GAMES
        )));
        let mut said = measured.map_or_else(
            || reading("Reading the predictions\u{2026}"),
            |of| match of.predictions.as_slice() {
                [] => vec![kit.words(&predictions::words(&[]), false, false)],
                all => all.iter().flat_map(|(model, words)| plain(&[model.clone(), words.clone()])).collect(),
            },
        );
        said.push(quiet(&format!(
            "When {name} gives a chance about the duel in play or a round at your event, it keeps it, and it is scored here \
             once the duel's record or the round's games say how it went. A draw, or a round left even, is not scored."
        )));
        let mut brain = match measured {
            _ if app.builder.deck_id.is_none() => {
                reading("Open a saved deck in the builder: its brain is measured here.")
            }
            None => reading("Reading the measures\u{2026}"),
            Some(of) => plain(of.brain.as_deref().unwrap_or_default()),
        };
        // The series begun from the Ai vs Ai dialog's More options, where it stands.
        if let Some(pairs) = app.held::<Duels>().map(|duels| &duels.pairs) {
            let plays = pairs.running().then(|| format!("Pairs playing: {} of {} matches.", pairs.played, pairs.total));
            brain.extend(plays.or_else(|| pairs.said.clone()).map(|words| kit.words(&words, false, false)));
        }
        let on_ladder = ladder::draw(kit, app, puzzles::ALL.len(), self.bounds[1], self.searched);
        let on_ladder = Node::column(kit.px(8.0), Bias::START, on_ladder);
        brain.push(quiet(&format!(
            "The exam against its control asks the same positions with nothing learned; predictions are split by how much of the \
             deck's brain stood checked when {name} spoke. What has too little behind it says not measured, never a number."
        )));
        vec![
            headed(kit, n, "The app's own search, on its ladder", ladder::way(kit, app), vec![inset(kit, on_ladder)]),
            section(kit, n + 1, &format!("{name}'s suggestions, against your games"), suggestions),
            ablation::draw(kit, app, n + 2),
            section(kit, n + 3, &format!("{name}'s predictions, against what happened"), said),
            section(kit, n + 4, &format!("Does the brain make {name} play better"), brain),
            section(kit, n + 5, "Does the search play better reading the playbook", playbook_series::draw(kit, app)),
            section(kit, n + 6, &format!("Does {name} play better after a night"), nights::draw(kit, app)),
            section(kit, n + 7, "Do agents together answer better than one", self.together(kit, app)),
        ]
    }
}

/// A part's numeral, as all of them wear theirs.
fn numbered(kit: &Kit, n: usize) -> Node {
    kit.label(&format!("{n:02}"), true)
}

fn titled(kit: &Kit, words: &str) -> Node {
    let title = kit.nu_text(words, Role::Title, kit.colors.ink, Some(2), TextAlign::Left);
    title.is(Is::a(What::Heading)).weighted(1.0, true)
}

/// `node` under a set's title, as wide as it is.
fn under(kit: &Kit, node: Node) -> Node {
    node.outside(vec![Modifier::Padding(kit.px(IN), 0, 0, 0)])
}

/// The same in all the room there is.
fn inset(kit: &Kit, node: Node) -> Node {
    node.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(kit.px(IN), 0, 0, 0)])
}

/// How far a set being asked is, and Stop.
fn going(kit: &Kit, asked: &Progress) -> Node {
    let words = kit.working("Asking", Some(&format!("{} of {}", asked.done, asked.of)));
    let stop = kit.action("Stop", ActionStyle::default()).pressing(Press::new(STOP));
    let row = Node::row(kit.px(10.0), Bias::CENTER, vec![words.weighted(1.0, true), stop]);
    row.with(Modifier::Padding(0, kit.px(4.0), 0, 0))
}

fn section(kit: &Kit, n: usize, title: &str, holds: Vec<Node>) -> Node {
    headed(kit, n, title, None, holds)
}

/// A part with what can be done of it beside its title.
fn headed(kit: &Kit, n: usize, title: &str, way: Option<Node>, holds: Vec<Node>) -> Node {
    let head = [Some(numbered(kit, n)), Some(titled(kit, title)), way].into_iter().flatten().collect();
    let head = Node::row(kit.px(12.0), Bias::CENTER, head).with(Modifier::FillMaxWidth);
    let above = kit.px((tokens().grid.line * 2) as f32);
    Node::column(kit.px(6.0), Bias::START, std::iter::once(head).chain(holds).collect())
        .outside(vec![Modifier::Padding(0, above, 0, 0), Modifier::FillMaxWidth])
}

/// The score that matters most: right first time of all, or for the checker the mistakes it caught.
fn headline(set: &EvalSet, run: &EvalRun) -> String {
    if set.checker {
        let of = trust_words::checker(set, run);
        return format!("caught {} of {}", of.caught, of.planted);
    }
    format!("{} of {}", run.items.iter().filter(|item| item.first_pass).count(), run.items.len())
}

/// `3 Oct`, by the device's own clock, and `3 Oct, 14:05`.
pub(super) fn day(app: &App, at: i64) -> String {
    let (_, month, day) = library::civil((at + (app.zone)(at)).div_euclid(86_400_000));
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let month = usize::try_from(month - 1).ok().and_then(|m| months.get(m)).copied().unwrap_or_default();
    format!("{day} {month}")
}

/// When it last ran, and on which model.
fn ran_when(app: &App, run: &EvalRun) -> String {
    let model = Some(&run.model).filter(|model| !kotlin::is_blank(model));
    std::iter::once(day(app, run.at)).chain(model.cloned()).collect::<Vec<_>>().join(" \u{b7} ")
}

/// What a run cost and when, whole (`costWords`).
fn cost_words(app: &App, set: &EvalSet, run: &EvalRun, provider: &str) -> String {
    let mut parts = vec![format!("{} in, {} out", counted(run.tokens_in), counted(run.tokens_out))];
    if let Some(price) = prices::of(provider, &run.model) {
        let used = Usage { input: run.tokens_in, output: run.tokens_out, ..Usage::default() };
        parts.push(prices::words(Some(prices::of_many(price, &used))));
    }
    parts.push(format!("{}, {}", day(app, run.at), app.clock(run.at)));
    parts.extend(Some(run.model.clone()).filter(|model| !kotlin::is_blank(model)));
    if run.stopped_early {
        parts.push(format!("stopped after {} of {}", run.items.len(), set.items.len()));
    }
    parts.join(" \u{b7} ")
}

impl Dialog for Trust {
    fn put_away(&mut self, app: &mut App) {
        nights::leaves(app);
    }

    fn title(&self, app: &App) -> String {
        format!("How {} scores on questions with known answers", app.assistant())
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some(
            "Graded by the app, never by a model. A score is a connection's: the same questions, asked of another model, give \
             another score."
                .to_string(),
        )
    }

    fn width(&self) -> f32 {
        760.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let line = tokens().grid.line as f32;
        let mut parts = Vec::new();
        if let Some(on) = self.on(app) {
            let about = "Right first time: the share it got right on its first try. A score is one connection's; each run is a \
                         fresh sample, so a few points either way is noise.";
            parts.push(kit.words(about, false, true));
            parts.push(
                self.picks(kit, app, on)
                    .outside(vec![Modifier::Padding(0, kit.px(12.0), 0, 0), Modifier::FillMaxWidth]),
            );
            let note = app.held::<Exams>().and_then(Exams::note);
            parts.extend(
                note.map(|note| kit.words(note, false, false).outside(vec![Modifier::Padding(0, kit.px(8.0), 0, 0)])),
            );
            let rows = (0..self.sets.len()).map(|n| self.row(kit, app, on, n)).collect::<Vec<_>>();
            let rows =
                if rows.is_empty() { vec![kit.words("Reading the questions\u{2026}", false, true)] } else { rows };
            let above = Modifier::Padding(0, kit.px(line * 2.0), 0, 0);
            parts.push(Node::column(kit.px(line), Bias::START, rows).outside(vec![above, Modifier::FillMaxWidth]));
        } else {
            parts.push(kit.words("Set up a connection first: test scores measure one.", false, true));
        }
        parts.extend(self.sections(kit, app, self.sets.len() + 1));
        Some(Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))]
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        if name == CONNECTION {
            let now = self.connection.clone();
            let rows = app.settings().ai.connections.iter().map(|connection| {
                let id = connection.id.clone();
                let chosen = now.as_ref() == Some(&id);
                Row::new(id.clone(), called(connection), move |app: &mut App| {
                    app.with(|picked: &mut Picked, _| picked.0 = Some(id.clone()));
                })
                .chosen(chosen)
            });
            app.menu = Some(Menu::new("ai-trust", drawn.under_choice(CONNECTION), rows.collect()));
            return After::Stays;
        }
        self.chose(app, name)
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        let number = |prefix: &str| name.strip_prefix(prefix).and_then(|at| at.parse::<usize>().ok());
        if let Some(n) = number(OPEN) {
            match self.open.iter().position(|open| *open == n) {
                Some(at) => _ = self.open.remove(at),
                None => self.open.push(n),
            }
        } else if let Some(n) = number(RUN) {
            self.asking = Some(n);
        } else if let Some(times) = number(TRIES) {
            self.tries = i32::try_from(times).unwrap_or(1);
        } else if name.starts_with(CARD) {
            if let Some(id) = hands::reads(app, name) {
                app.desk.viewing = Some(id);
            }
        } else if !ablation::chose(app, name)
            && !ladder::chose(app, name)
            && !playbook_series::chose(app, name)
            && !nights::chose(app, name)
        {
            match name {
                REALLY => {
                    let set = self.asking.take().and_then(|n| self.sets.get(n));
                    if let Some((set, on)) = set.zip(self.on(app).cloned()) {
                        exams::start(app, set, &on, self.tries);
                    }
                }
                STOP => app.with(|exams: &mut Exams, _| exams.stop()),
                TOGETHER => {
                    let on = app.settings().ai.connection().cloned();
                    if let Some(on) = on.filter(|_| self.trial.is_none()) {
                        match exams::tries(app, &on) {
                            Ok(trial) => self.trial = Some(trial),
                            Err(why) => self.tried = vec![format!("It did not run: {why}")],
                        }
                    }
                }
                CANCEL => self.asking = None,
                CLOSE => return After::Closes,
                _ => {}
            }
        }
        After::Stays
    }

    fn lives(&mut self, app: &mut App, _: bool, _: i64) -> bool {
        let picked = app.held::<Picked>().is_some_and(|picked| picked.0.is_some());
        let picked = if picked { app.with(|picked: &mut Picked, _| picked.0.take()) } else { None };
        let mut changed = picked.is_some();
        if picked.is_some() {
            self.turn(app, picked);
        }
        if app.held::<Exams>().is_some_and(|exams| exams.ended() != self.ended) {
            self.read(app);
            changed = true;
        }
        if let Some(over) = self.trial.as_mut().and_then(|trial| trial.over()) {
            (self.trial, changed) = (None, true);
            self.tried = over.unwrap_or_else(|why| vec![format!("It did not run: {why}")]);
        }
        while let Some(came) = self.work.as_ref().and_then(Work::next) {
            changed = true;
            match came {
                Came::Found(Found::Sets(sets, bounds)) => (self.sets, self.bounds) = (sets, bounds),
                Came::Found(Found::Searched(n)) => self.searched = Some(n),
                Came::Found(Found::Said(measured)) => self.measured = Some(*measured),
                Came::Died(_) | Came::Over => {
                    self.work = None;
                    self.measured.get_or_insert_with(Measured::default);
                }
            }
        }
        changed
    }
}
