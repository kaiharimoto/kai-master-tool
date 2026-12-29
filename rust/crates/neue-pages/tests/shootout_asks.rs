//! What Shootout asks of Ai, with a made-up model behind it: the deck read before any hand, Ai's exam on a calibration set, and
//! hands judged beside the person and alone.
//! Nothing of the person's answer to a hand, and nothing kept after it, is ever handed with the hand.

use neue_pages_common as common;

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use common::shootout::{self as made_up, Ask};
use common::window::Window;
use neue_core::ai::agent_loop::ToolRunner;
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_critic::Verdict;
use neue_core::ai::code::code_package::CodePackage;
use neue_core::ai::helping::{Asker, Ending, Models, Question, Takes, Watched};
use neue_core::json::{Element, Object, parse};
use neue_core::kotlinx::{self, Config};
use neue_core::shootout::store::shootout_log::{self, AI, PERSON, ShootoutLog, StoredTrial, TrustSettings};
use neue_core::shootout::store::shootout_paths;
use neue_core::shootout::store::shootout_priors::{self, ShootoutPriors};
use neue_core::shootout::teach::judge_ablation::{self, Run};
use neue_core::shootout::teach::teach_steps::TeachAction;
use neue_pages::builder::Form;
use neue_pages::shell::PageId;
use neue_pages::shootout::{Mode, Shootouts, View};
use neue_pages::webs::Webs;

fn input(text: &str) -> Object {
    match parse(text).expect("JSON") {
        Element::Object(o) => o,
        other => panic!("{other:?}"),
    }
}

type Answers = Box<dyn Fn(&Question, usize) -> Result<Vec<String>, String> + Send + Sync>;

/// A made-up model: what it was asked, and what it answers each question with, one try after another.
struct Made {
    asked: Mutex<Vec<(Asker, Question)>>,
    told: Mutex<Vec<String>>,
    answers: Answers,
}

impl Made {
    fn new(answers: impl Fn(&Question, usize) -> Result<Vec<String>, String> + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Made { asked: Mutex::default(), told: Mutex::default(), answers: Box::new(answers) })
    }

    fn count(&self) -> usize {
        self.asked.lock().unwrap().len()
    }
}

impl Models for Made {
    fn question(&self, by: &Asker, asks: &Question, mut takes: Takes, ending: &Ending) -> Option<Result<(), String>> {
        let at = {
            let mut asked = self.asked.lock().unwrap();
            asked.push((by.clone(), asks.clone()));
            asked.len() - 1
        };
        let tries = match (self.answers)(asks, at) {
            Ok(tries) => tries,
            Err(why) if why == "hang" => {
                while !ending.over() {
                    std::thread::sleep(Duration::from_millis(1));
                }
                self.told.lock().unwrap().push("ended".into());
                return None;
            }
            Err(why) => return Some(Err(why)),
        };
        for answer in tries.iter().take(asks.steps) {
            match takes(&input(answer), "made-up-model") {
                Ok(()) => return Some(Ok(())),
                Err(why) => self.told.lock().unwrap().push(why),
            }
        }
        Some(Err(asks.silent.to_string()))
    }

    fn delegate(
        &self,
        _: &Asker,
        _: (&str, usize),
        _: &mut dyn ToolRunner,
        _: &Ending,
    ) -> Option<Result<String, String>> {
        unreachable!()
    }

    fn consult(
        &self,
        _: &Asker,
        _: (&str, &[String]),
        _: &mut i32,
        _: &mut dyn ToolRunner,
        _: &Ending,
    ) -> Option<Result<String, String>> {
        unreachable!()
    }

    fn critic(&self, _: &Asker, _: (&CodePackage, &Admission), _: &Ending) -> Option<Verdict> {
        unreachable!()
    }

    fn watch(&self, _: &Asker, _: &str, _: Option<&str>, _: &Ending) -> Option<Watched> {
        unreachable!()
    }
}

thread_local! {
    /// Each test's own clock: a session's hands are dealt by the time it begins, which another test must not move.
    static NOW: Cell<i64> = const { Cell::new(1_797_975_000_000) };
}

/// A clock that moves a second each time it is read.
fn ticks() -> i64 {
    NOW.replace(NOW.get() + 1_000)
}

fn s(window: &Window) -> &Shootouts {
    window.hands.app.held::<Shootouts>().expect("Shootout")
}

fn settle(window: &mut Window) {
    window.hands.app.with(|s: &mut Shootouts, app| s.settle(app));
    window.settled();
}

fn press(window: &mut Window, name: &str) {
    window.click(name);
    settle(window);
}

fn until(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    for _ in 0..60_000 {
        settle(window);
        if done(window) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("{what} never came: {:#?}", window.said());
}

fn says(window: &Window, words: &str) {
    assert!(window.mentions(words), "{words:?} is not in {:#?}", window.said());
}

fn note(window: &Window) -> String {
    window.hands.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default()
}

fn connect(window: &mut Window, provider: &str) {
    let text = format!(r#"{{"id":"made-up","provider":"{provider}","model":"made-up"}}"#);
    let connection = kotlinx::decode(&text, &Config::DEFAULT).expect("a connection");
    window.hands.app.update_settings(|s| s.ai.connections = vec![connection]);
    window.settled();
}

/// The page on the web's starred deck against another with hands judged, `made` to be asked.
fn room(made: &Arc<Made>, provider: &str) -> Window {
    taught(made, provider, &Ask::of(40, View::Setup))
}

fn taught(made: &Arc<Made>, provider: &str, ask: &Ask) -> Window {
    let mut window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let ids = window.ids();
    made_up::demo(&mut window.hands.app, &ids[0], Some(ids[1].as_str()), ask);
    window.go(PageId::Shootout);
    connect(&mut window, provider);
    let models: Arc<dyn Models> = Arc::<Made>::clone(made);
    window.hands.app.models = Some(models);
    window.hands.app.with(|s: &mut Shootouts, _| s.clock = ticks);
    window
}

fn log(window: &Window) -> ShootoutLog {
    s(window).log.clone().expect("hands")
}

fn data(window: &Window, path: &str) -> PathBuf {
    window.dir.path().join("data").join(path)
}

fn kept(window: &Window) -> ShootoutLog {
    let ids = window.ids();
    let text = fs::read_to_string(data(window, &shootout_paths::file(&ids[0], Some(&ids[1])))).expect("hands");
    shootout_log::decode(Some(&text)).expect("a log")
}

fn reading(window: &Window) -> Option<ShootoutPriors> {
    let ids = window.ids();
    let text = fs::read_to_string(data(window, &shootout_paths::priors(&ids[0], Some(&ids[1])))).ok();
    shootout_priors::decode(text.as_deref())
}

/// The next step pressed and the set it begins judged, every hand a coin flip.
fn judge_the_set(window: &mut Window) -> usize {
    press(window, "shootout:next");
    judge_what_is_left(window)
}

fn judge_what_is_left(window: &mut Window) -> usize {
    let (_, of) = s(window).teach.place().expect("a set");
    for _ in 0..of {
        window.key("3");
        settle(window);
        if s(window).asking.is_some() {
            press(window, "shootout:why:skip");
        }
    }
    of
}

fn exam_done(window: &Window) -> bool {
    !s(window).teach.exam_running() && s(window).teach.exam.is_some()
}

/// The set's hands, and Ai's answers to them.
fn sat(window: &Window) -> (Vec<StoredTrial>, Vec<StoredTrial>) {
    let trials = kept(window).trials;
    let of = |judge: &str, mode: &str| {
        trials.iter().filter(|t| t.judge == judge && t.mode.as_deref() == Some(mode)).cloned().collect::<Vec<_>>()
    };
    (of(PERSON, "calibration"), of(AI, "exam"))
}

const FLIP: &str = r#"{"answer":"3","sure":0.7,"why":"Made up."}"#;

#[test]
fn a_deck_is_read_once_its_reading_reads() {
    let made = Made::new(|_, _| Err("nobody asks this one".into()));
    let mut window = room(&made, "anthropic");
    let role = s(&window).stand.as_ref().expect("read").roles[0].clone();
    let right = format!(r#"{{"leans":[{{"role":"{role}","step":2,"why":"Opens it."}}],"summary":"It wins."}}"#);
    let go = Arc::new(AtomicBool::new(false));
    let goes = go.clone();
    let made = Made::new(move |_, _| {
        // It answers once the page was seen to wait for it.
        while !goes.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(vec![r#"{"leans":[{"role":"No such role","step":1,"why":"x"}],"summary":"s"}"#.into(), right.clone()])
    });
    let models: Arc<dyn Models> = Arc::<Made>::clone(&made);
    window.hands.app.models = Some(models);
    window.click("shootout:read");
    says(&window, "Ai is reading the deck");
    go.store(true, Ordering::SeqCst);
    until(&mut window, "the reading", |w| s(w).priors.is_some() && s(w).stand.is_some());
    assert!(made.told.lock().unwrap()[0].contains("is not a role"), "what was wrong is told");
    let read = reading(&window).expect("kept");
    assert_eq!(
        (read.leans[0].step, read.summary.as_str(), read.model.as_deref()),
        (2, "It wins.", Some("made-up-model"))
    );
    assert!(note(&window).starts_with("Ai read the deck: 1 roles leaned, 0 pairs named."), "{}", note(&window));
    says(&window, "Read it again");
    let (by, asks) = made.asked.lock().unwrap()[0].clone();
    assert_eq!((asks.tool.name.as_str(), asks.traced.0, asks.light), ("shootout_priors", "shootout-priors", false));
    assert!(by.tools.is_empty() && by.soul.is_empty() && by.deck.is_none(), "nothing of a conversation");
}

#[test]
fn a_reading_is_kept_for_the_deck_it_was_asked_of_and_a_failure_is_said() {
    let made = Made::new(|_, at| if at == 0 { Err("It is busy.".into()) } else { Err("hang".into()) });
    let mut window = room(&made, "anthropic");
    window.click("shootout:read");
    until(&mut window, "the failure", |w| note(w) == "It is busy.");
    assert!(!s(&window).is_reading() && reading(&window).is_none());
    // Let go of with the page's holder, the model is let go of too.
    window.click("shootout:read");
    until(&mut window, "the second", |_| made.count() == 2);
    window.hands.app.with(|s: &mut Shootouts, app| {
        let id = s.deck(app).expect("a deck").to_string();
        s.forget_deck(app, &id);
    });
    for _ in 0..60_000 {
        if !made.told.lock().unwrap().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(*made.told.lock().unwrap(), ["ended"]);
}

#[test]
fn ai_sits_its_exam_blind_on_the_set_just_judged() {
    let made = Made::new(|_, at| {
        if at == 2 { Err("It fell over.".into()) } else { Ok(vec![r#"{"answer":"9","sure":1}"#.into(), FLIP.into()]) }
    });
    let mut window = room(&made, "anthropic");
    let of = judge_the_set(&mut window);
    assert_eq!(s(&window).view, View::Exam);
    until(&mut window, "the exam", exam_done);
    let (set, answers) = sat(&window);
    assert_eq!((set.len(), answers.len(), made.count()), (of, of - 1, of));
    let mut asked_of: Vec<&str> = answers.iter().filter_map(|t| t.of.as_deref()).collect();
    asked_of.dedup();
    assert_eq!(asked_of.len(), of - 1, "each once");
    let trials = kept(&window).trials;
    for ai in &answers {
        let hand = set.iter().find(|t| Some(&t.id) == ai.of.as_ref()).expect("of the set");
        let said = ai.ai.as_ref().expect("a verdict");
        assert_eq!(
            (said.model.as_deref(), said.sure, ai.answer.as_deref()),
            (Some("made-up-model"), Some(0.7), hand.answer.as_deref())
        );
        assert_eq!((&ai.hand, &ai.opponent), (&hand.hand, &hand.opponent));
        for example in &said.examples {
            let shown = trials.iter().find(|t| t.id == *example).expect("one of the person's");
            assert!(shown.at < hand.at && shown.judge == PERSON, "shown one answered later");
        }
    }
    assert!(answers.iter().any(|t| !t.ai.as_ref().expect("a verdict").examples.is_empty()));
    let exam = s(&window).teach.exam.clone().expect("an exam");
    assert_eq!((exam.of, exam.agreed, exam.failed), (of - 1, of - 1, 1));
    says(&window, "1 not judged");
    let asks = made.asked.lock().unwrap()[0].1.clone();
    assert_eq!((asks.tool.name.as_str(), asks.steps, asks.light), ("shootout_judge", 3, true));
    // The one not judged is all that is left of it, and the person's own hands are as they were.
    press(&mut window, "shootout:exam:back");
    window.hands.app.with(|s: &mut Shootouts, app| s.act(app, TeachAction::Exam));
    until(&mut window, "the rest", exam_done);
    assert_eq!((made.count(), sat(&window).1.len()), (of + 1, of));
    assert_eq!(sat(&window).0, set);
}

/// B1080: a deck opened in the builder before Ai sits its exam or while it does, and the page come back to, on the exam or on its
/// setup. Nothing is read under the exam, which goes on to its end, and the page is the other deck's once it is on its setup.
#[test]
fn a_deck_opened_around_an_exam_is_the_page_s_once_it_is_over() {
    // Two rooms, for a whole set is judged in each: opened before, and the exam seen to its end; opened during it, and left.
    for before in [true, false] {
        let go = Arc::new(AtomicBool::new(false));
        let goes = go.clone();
        let made = Made::new(move |_, _| {
            while !goes.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            Ok(vec![FLIP.into()])
        });
        let mut window = room(&made, "anthropic");
        let ids = window.ids();
        window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[0]));
        window.hands.app.with(|s: &mut Shootouts, _| s.deck_id = None);
        window.settled();
        let opens_another = |window: &mut Window| {
            window.go(PageId::Builder);
            window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[2]));
            window.settled();
            window.go(PageId::Shootout);
        };
        press(&mut window, "shootout:next");
        if before {
            opens_another(&mut window);
        }
        judge_what_is_left(&mut window);
        assert!(s(&window).teach.exam_running());
        let is_the_first_s = |window: &Window, on_setup: bool| {
            assert!(s(window).on_setup() == on_setup && s(window).teach.exam_running(), "before {before}");
            assert_eq!(s(window).read_deck(), Some(&*ids[0]), "not while it is sat");
            assert_eq!(s(window).deck_named(&window.hands.app), Some(&*ids[0]));
        };
        settle(&mut window);
        is_the_first_s(&window, false);
        if !before {
            opens_another(&mut window);
            settle(&mut window);
            is_the_first_s(&window, false);
            press(&mut window, "shootout:exam:back");
            is_the_first_s(&window, true);
            window.go(PageId::Builder);
            window.go(PageId::Shootout);
            settle(&mut window);
            is_the_first_s(&window, true);
        }
        go.store(true, Ordering::SeqCst);
        if before {
            until(&mut window, "the exam", exam_done);
            assert_eq!(s(&window).read_deck(), Some(&*ids[0]), "what it came to is on the page still");
            press(&mut window, "shootout:exam:back");
        }
        until(&mut window, "the other deck", |w| s(w).read_deck() == Some(&*ids[2]) && s(w).stand.is_some());
        assert_eq!(s(&window).deck_named(&window.hands.app), Some(&*ids[2]));
        let (set, answers) = sat(&window);
        assert_eq!(set.len(), answers.len(), "before {before}: it was sat to its end");
    }
}

/// B1150: a deck chosen by hand on the page while Ai sits its exam. The exam goes on, its answers in the file of the deck they are
/// of and Ai told of that one; the page is the other's from the moment it is chosen. Come back to, it is the first one's again, and
/// what is erased there stays erased, and the exam's end is said.
#[test]
fn a_deck_chosen_during_an_exam_leaves_it_to_go_on() {
    let may = Arc::new(AtomicI64::new(0));
    let let_by = may.clone();
    let made = Made::new(move |_, at| {
        while let_by.load(Ordering::SeqCst) <= i64::try_from(at).expect("few") {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(vec![FLIP.into()])
    });
    let mut window = room(&made, "anthropic");
    let ids = window.ids();
    let of = judge_the_set(&mut window);
    let first = s(&window).deck_name.clone();
    press(&mut window, "shootout:exam:back");
    let choose = |window: &mut Window, deck: usize| {
        window.click("shootout:deck");
        press(window, &format!("menu:shootoutdeck:{}", ids[deck]));
    };
    choose(&mut window, 2);
    may.store(3, Ordering::SeqCst);
    until(&mut window, "three answers", |w| {
        assert_eq!((s(w).read_deck(), s(w).deck_named(&w.hands.app)), (Some(&*ids[2]), Some(&*ids[2])));
        assert!(log(w).trials.is_empty() && s(w).stand.is_some() && s(w).teach.exam_running());
        made.count() == 4
    });
    assert_eq!(sat(&window).1.len(), 3);
    let second = s(&window).deck_name.clone();
    choose(&mut window, 0);
    window.hands.app.with(|s: &mut Shootouts, app| s.choose_opponent(app, Some(ids[1].clone())));
    settle(&mut window);
    let (set, answers) = sat(&window);
    assert_eq!(log(&window).trials.iter().filter(|t| t.judge == AI).count(), answers.len());
    let last = set.last().expect("a hand").clone();
    window.hands.app.with(|s: &mut Shootouts, _| s.erase(&last));
    settle(&mut window);
    may.store(i64::MAX, Ordering::SeqCst);
    until(&mut window, "the exam", exam_done);
    assert_eq!(s(&window).teach.exam.as_ref().map(|exam| (exam.of, exam.failed)), Some((of - 1, 0)));
    let (set, answers) = sat(&window);
    assert_eq!((set.len(), answers.len()), (of - 1, of - 1), "one erased stays erased");
    assert_eq!(log(&window).trials, kept(&window).trials);
    assert_ne!(first, second);
    for (_, asks) in made.asked.lock().unwrap().iter() {
        assert!(asks.words.contains(&first) && !asks.words.contains(&second), "{}", asks.words);
    }
}

/// The page follows the builder, which has gone on to another deck while Ai sits its exam, and that one is deleted: the exam, on the
/// page's own thread still, goes on to its end.
#[test]
fn the_builder_s_deck_deleted_during_another_s_exam_leaves_it_to_go_on() {
    let go = Arc::new(AtomicBool::new(false));
    let goes = go.clone();
    let made = Made::new(move |_, _| {
        while !goes.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(vec![FLIP.into()])
    });
    let mut window = room(&made, "anthropic");
    let ids = window.ids();
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[0]));
    window.hands.app.with(|s: &mut Shootouts, _| s.deck_id = None);
    window.settled();
    let of = judge_the_set(&mut window);
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[2]));
    window.settled();
    window.hands.app.with(|s: &mut Shootouts, app| s.forget_deck(app, &ids[2]));
    assert!(s(&window).teach.exam_running());
    go.store(true, Ordering::SeqCst);
    // The page has gone on by then, and what the exam came to with it: its answers are in their file.
    until(&mut window, "the exam's end", |w| !s(w).teach.exam_running());
    assert_eq!((made.count(), sat(&window).1.len()), (of, of));
}

/// The deck deleted while Ai sits its exam, nothing of it writes its hands again.
#[test]
fn a_deck_deleted_during_its_exam_stays_gone() {
    let go = Arc::new(AtomicBool::new(false));
    let goes = go.clone();
    let made = Made::new(move |_, _| {
        while !goes.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(vec![FLIP.into()])
    });
    let mut window = room(&made, "anthropic");
    let ids = window.ids();
    judge_the_set(&mut window);
    press(&mut window, "shootout:exam:back");
    window.click("shootout:deck");
    press(&mut window, &format!("menu:shootoutdeck:{}", ids[2]));
    let file = data(&window, &shootout_paths::file(&ids[0], Some(&ids[1])));
    fs::remove_file(&file).expect("deleted");
    window.hands.app.with(|s: &mut Shootouts, app| s.forget_deck(app, &ids[0]));
    go.store(true, Ordering::SeqCst);
    for _ in 0..100 {
        settle(&mut window);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!file.exists() && !s(&window).teach.exam_running());
    assert_eq!(s(&window).read_deck(), Some(&*ids[2]), "and the page stays where it was");
}

#[test]
fn a_rubric_written_since_is_not_handed_with_a_hand_answered_before() {
    for (at, handed) in [(1_797_000_000_i64, true), (1_900_000_000, false)] {
        let made = Made::new(|_, _| Ok(vec![FLIP.into()]));
        let mut window = room(&made, "anthropic");
        let ids = window.ids();
        window.hands.app.with(|s: &mut Shootouts, app| s.rule(app, "A made-up rule of mine about lanterns.", true));
        let file = data(&window, &shootout_paths::rubric(&ids[0], Some(&ids[1])));
        let when = UNIX_EPOCH + Duration::from_secs(at.unsigned_abs());
        fs::File::options().write(true).open(file).expect("a rubric").set_modified(when).expect("set");
        judge_the_set(&mut window);
        until(&mut window, "the exam", exam_done);
        let asked = made.asked.lock().unwrap();
        assert!(asked.iter().all(|(_, asks)| asks.words.contains("about lanterns") == handed));
        assert!(sat(&window).1.iter().all(|t| t.ai.as_ref().expect("a verdict").rubric.is_some() == handed));
    }
}

#[test]
fn no_exam_is_sat_where_the_answers_could_be_read_off_the_disk() {
    let made = Made::new(|_, _| Ok(vec![FLIP.into()]));
    let mut window = room(&made, "codex");
    judge_the_set(&mut window);
    assert_eq!((made.count(), s(&window).view), (0, View::Exam));
    let why = s(&window).teach.exam.clone().expect("said").problem.expect("why not");
    assert!(why.contains("Ai's exam") && why.contains("Codex"), "{why}");
    // One changed to while it is under way asks nothing more.
    connect(&mut window, "anthropic");
    press(&mut window, "shootout:exam:back");
    let slow = Made::new(|_, at| if at == 0 { Ok(vec![FLIP.into()]) } else { Err("hang".into()) });
    let models: Arc<dyn Models> = Arc::<Made>::clone(&slow);
    window.hands.app.models = Some(models);
    press(&mut window, "shootout:next");
    until(&mut window, "the second hand", |_| slow.count() == 2);
    says(&window, " answered");
    assert!(s(&window).teach.exam_running());
    assert_eq!(window.why_not("shootout:exam:apprentice").as_deref(), Some("Ai is sitting its exam"));
    // Another target leaves it to go on (B1150). Its deck forgotten ends it, and what it answered was kept.
    window.hands.app.with(|s: &mut Shootouts, app| s.choose_opponent(app, None));
    settle(&mut window);
    assert!(s(&window).teach.exam_running() && slow.told.lock().unwrap().is_empty());
    let id = window.ids()[0].clone();
    window.hands.app.with(|s: &mut Shootouts, app| s.forget_deck(app, &id));
    settle(&mut window);
    assert!(s(&window).teach.exam.is_none());
    until(&mut window, "its end", |_| slow.told.lock().unwrap().len() == 1);
    assert_eq!(sat(&window).1.len(), 1);
}

/// The hands kept that `judge` answered in a session of `mode`; none before the first is written.
fn of(window: &Window, judge: &str, mode: &str) -> Vec<StoredTrial> {
    let ids = window.ids();
    if !data(window, &shootout_paths::file(&ids[0], Some(&ids[1]))).exists() {
        return Vec::new();
    }
    kept(window).trials.into_iter().filter(|t| t.judge == judge && t.mode.as_deref() == Some(mode)).collect()
}

fn begin(window: &mut Window, mode: Mode) {
    window.hands.app.with(|s: &mut Shootouts, app| s.begin(app, mode));
    until(window, "a hand", |w| s(w).dealt.is_some());
}

fn skip_why(window: &mut Window) {
    if s(window).asking.is_some() {
        press(window, "shootout:why:skip");
    }
}

/// An answer for whatever is on show: the third of the scale, or the left hand.
fn answers(window: &mut Window) {
    let rates = s(window).dealt.as_ref().expect("a hand").rates();
    window.key(if rates { "3" } else { "left" });
    settle(window);
}

const SAYS: &str = r#"{"answer":"3","prefer":"left","sure":0.7,"why":"Made up.","question":"Why so?"}"#;

#[test]
fn a_supervised_answer_is_shown_first_and_one_given_before_it_lands_is_blind() {
    let open = Arc::new(AtomicBool::new(true));
    let gate = Arc::clone(&open);
    let made = Made::new(move |_, _| {
        while !gate.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(vec![SAYS.into()])
    });
    let mut window = room(&made, "anthropic");
    begin(&mut window, Mode::Supervised);
    says(&window, "You see Ai's answer first, so your answers count a little less");
    until(&mut window, "its answer", |w| s(w).teach.verdict.is_some());
    says(&window, "says ");
    says(&window, "\u{201c}Made up.\u{201d}");
    let words = made.asked.lock().unwrap()[0].1.words.clone();
    assert!(!words.contains("You answered"), "{words}");
    window.key("space");
    until(&mut window, "it put beside", |w| of(w, AI, "supervised").len() == 1);
    let (mine, its) = (of(&window, PERSON, "supervised"), of(&window, AI, "supervised"));
    assert_eq!((mine.len(), mine[0].saw_ai), (1, true));
    assert_eq!((its[0].of.as_ref(), &its[0].hand, &its[0].answer), (Some(&mine[0].id), &mine[0].hand, &mine[0].answer));
    skip_why(&mut window);
    // The next is answered while Ai still thinks.
    until(&mut window, "the second", |w| s(w).teach.verdict.is_some());
    open.store(false, Ordering::SeqCst);
    answers(&mut window);
    skip_why(&mut window);
    until(&mut window, "the third asked", |_| made.count() == 3);
    says(&window, "Ai is judging this hand. Answer whenever you like: an answer before it lands is blind.");
    assert!(s(&window).teach.verdict.is_none());
    window.key("space");
    settle(&mut window);
    assert_eq!(of(&window, PERSON, "supervised").len(), 2, "there is nothing to take yet");
    answers(&mut window);
    let mine = of(&window, PERSON, "supervised");
    assert_eq!(mine.iter().map(|t| t.saw_ai).collect::<Vec<_>>(), [true, true, false]);
    open.store(true, Ordering::SeqCst);
    until(&mut window, "all beside", |w| of(w, AI, "supervised").len() == 3);
    assert_eq!(of(&window, PERSON, "supervised"), mine, "none of the person's changed");
}

#[test]
fn an_apprentice_says_nothing_before_the_answer_and_asks_one_question_after() {
    // As far from what the person will say as it can be.
    let made = Made::new(|_, _| {
        Ok(vec![
            r#"{"answer":"1","prefer":"right","sure":0.9,"why":"Made up.","question":"What would change it?"}"#.into(),
        ])
    });
    let mut window = room(&made, "anthropic");
    window.hands.app.with(|s: &mut Shootouts, app| s.act(app, TeachAction::Apprentice));
    until(&mut window, "a hand", |w| s(w).dealt.is_some());
    says(&window, "Apprentice \u{b7} Ai is predicting silently");
    let mut asked = 0;
    for n in 1..=5 {
        until(&mut window, "it is asked", |_| made.count() >= n);
        for _ in 0..50 {
            settle(&mut window);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!window.mentions("Made up.") && s(&window).teach.verdict.is_none(), "it said something first");
        let rates = s(&window).dealt.as_ref().expect("a hand").rates();
        window.key(if rates { "5" } else { "left" });
        settle(&mut window);
        until(&mut window, "it put beside", |w| of(w, AI, "apprentice").len() == n);
        skip_why(&mut window);
        if s(&window).teach.note.is_some() {
            asked += 1;
            if asked == 1 {
                says(&window, "asks about the hand you just answered");
                says(&window, "What would change it?");
                window.hands.app.with(|s: &mut Shootouts, _| {
                    s.teach.note.as_mut().expect("asked").draft = "Their second trap.".into();
                    s.send_note();
                });
                settle(&mut window);
            } else {
                window.click("shootout:note:cancel");
            }
        }
    }
    assert_eq!(asked, 2, "at most one in four");
    let log = kept(&window);
    let mine = of(&window, PERSON, "apprentice");
    let note = log.notes.last().expect("kept");
    assert_eq!((note.text.as_str(), note.question.as_deref()), ("Their second trap.", Some("What would change it?")));
    assert!(mine.iter().any(|t| t.id == note.trial) && mine.iter().all(|t| !t.saw_ai));
}

#[test]
fn ai_takes_alone_only_what_it_earned_and_is_sure_of() {
    let ask = Ask { teach: Some("solo".into()), ..Ask::of(60, View::Setup) };
    // Unsure of everything, it takes nothing.
    let unsure = Made::new(|_, _| Ok(vec![r#"{"answer":"3","prefer":"left","sure":0.1,"why":"x"}"#.into()]));
    let mut window = taught(&unsure, "anthropic", &ask);
    begin(&mut window, Mode::Judge);
    assert_eq!((s(&window).teach.solo, s(&window).teach.audits), (0, 0));
    let before = s(&window).log.clone().expect("hands").trials;
    // Sure, it takes some, and gives some back.
    let sure = Made::new(|_, _| Ok(vec![r#"{"answer":"3","prefer":"left","sure":0.95,"why":"x"}"#.into()]));
    window.hands.app.with(|s: &mut Shootouts, _| s.stop());
    settle(&mut window);
    let models: Arc<dyn Models> = Arc::<Made>::clone(&sure);
    window.hands.app.models = Some(models);
    begin(&mut window, Mode::Judge);
    let mut audited = 0;
    for _ in 0..8 {
        assert!(s(&window).teach.solo <= 12 * 9);
        if s(&window).audits() {
            audited += 1;
            says(&window, "An audit: Ai judged this hand; you judge it blind");
            assert!(!window.mentions("\u{201c}x\u{201d}"), "its answer is not shown");
        }
        let n = s(&window).judged();
        answers(&mut window);
        until(&mut window, "the next", |w| s(w).judged() > n && (s(w).dealt.is_some() || s(w).asking.is_some()));
        skip_why(&mut window);
    }
    let taken = s(&window).teach.solo;
    assert!(taken > 0, "it took none: {:#?}", window.said());
    says(&window, &format!("Ai judged {taken} alone"));
    until(&mut window, "the audits put beside", |w| of(w, AI, "audit").len() >= audited);
    let trials = kept(&window).trials;
    assert_eq!(trials[..before.len()], before[..], "nothing kept before is changed");
    let new = &trials[before.len()..];
    let solo: Vec<_> = new.iter().filter(|t| t.mode.as_deref() == Some("solo")).collect();
    assert_eq!(solo.len(), taken);
    assert!(solo.iter().all(|t| t.judge == AI && t.of.is_none() && t.ai.is_some()));
    let blind = new.iter().filter(|t| t.judge == PERSON);
    assert!(blind.clone().all(|t| !t.saw_ai && t.ai.is_none()));
}

#[test]
fn a_bar_raised_or_judging_alone_turned_off_in_a_session_is_gone_by_from_the_next_hand() {
    for raised in [true, false] {
        let sure = Made::new(|_, _| Ok(vec![r#"{"answer":"3","prefer":"left","sure":0.95,"why":"x"}"#.into()]));
        let mut window = taught(&sure, "anthropic", &Ask { teach: Some("solo".into()), ..Ask::of(60, View::Setup) });
        begin(&mut window, Mode::Judge);
        let go = |window: &mut Window, hands: usize| {
            for _ in 0..hands {
                let n = s(window).judged();
                answers(window);
                until(window, "the next", |w| s(w).judged() > n && (s(w).dealt.is_some() || s(w).asking.is_some()));
                skip_why(window);
            }
        };
        go(&mut window, 6);
        let taken = s(&window).teach.solo;
        assert!(taken > 0, "it took none");
        window.hands.app.with(|s: &mut Shootouts, app| {
            let was = s.trusts();
            let next = if raised { TrustSettings { bar: 0.95, ..was } } else { TrustSettings { solo: false, ..was } };
            s.set_trust(app, next);
        });
        settle(&mut window);
        // The hand on screen was chosen already; from the one after it, all are the person's.
        go(&mut window, 1);
        let (taken, asked) = (s(&window).teach.solo, sure.count());
        go(&mut window, 6);
        assert_eq!((s(&window).teach.solo, sure.count()), (taken, asked), "raised: {raised}");
    }
}

#[test]
fn a_session_can_be_stopped_while_ai_judges_alone() {
    let made = Made::new(|_, _| Err("hang".into()));
    let ask = Ask { teach: Some("solo".into()), ..Ask::of(60, View::Setup) };
    let mut window = taught(&made, "anthropic", &ask);
    window.hands.app.with(|s: &mut Shootouts, app| s.begin(app, Mode::Judge));
    // The hands before one it has earned are the person's.
    for _ in 0..40 {
        settle(&mut window);
        if s(&window).teach.routing {
            break;
        }
        if s(&window).asking.is_some() {
            skip_why(&mut window);
        } else if s(&window).dealt.is_some() {
            answers(&mut window);
        }
    }
    assert!(s(&window).teach.routing, "it was never asked first");
    says(&window, "Ai is judging a hand of a kind it has earned");
    until(&mut window, "it is asked", |_| made.count() == 1);
    window.key("escape");
    until(&mut window, "the results", |w| s(w).results.is_some());
    assert_eq!(s(&window).view, View::Results);
    until(&mut window, "its end", |_| made.told.lock().unwrap().len() == 1);
    assert!(!s(&window).teach.routing && s(&window).teach.solo == 0);
}

#[test]
fn with_nobody_to_ask_a_session_goes_on_and_says_why() {
    let made = Made::new(|_, _| Err("It is busy.".into()));
    let mut window = room(&made, "anthropic");
    begin(&mut window, Mode::Supervised);
    until(&mut window, "why", |w| s(w).teach.trouble.is_some());
    says(&window, "It is busy.");
    answers(&mut window);
    assert_eq!(of(&window, PERSON, "supervised").len(), 1);
    assert!(of(&window, AI, "supervised").is_empty());
}

fn runs(window: &Window) -> Vec<Run> {
    let ids = window.ids();
    let text = fs::read_to_string(data(window, &shootout_paths::ablation(&ids[0], Some(&ids[1])))).ok();
    judge_ablation::decode(text.as_deref()).map(|log| log.runs).unwrap_or_default()
}

#[test]
fn is_it_better_leaves_out_a_piece_at_a_time_and_makes_no_trial() {
    let made = Made::new(|_, at| if at == 5 { Err("It fell over.".into()) } else { Ok(vec![SAYS.into()]) });
    let mut window = taught(&made, "codex", &Ask::of(60, View::Setup));
    window.hands.app.with(|s: &mut Shootouts, app| {
        s.rule(app, "A made-up rule of mine about lanterns.", true);
        assert!(s.compare_problem(app).expect("refused").contains("Codex"));
        s.compare_judging(app);
    });
    settle(&mut window);
    assert_eq!((made.count(), s(&window).compared()), (0, None));
    connect(&mut window, "anthropic");
    // The rubric is older than every hand held out.
    let ids = window.ids();
    let file = data(&window, &shootout_paths::rubric(&ids[0], Some(&ids[1])));
    let when = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    fs::File::options().write(true).open(file).expect("a rubric").set_modified(when).expect("set");
    let before = log(&window);
    window.hands.app.with(|s: &mut Shootouts, app| s.compare_judging(app));
    until(&mut window, "the run", |w| s(w).compared().is_none());
    let run = runs(&window).pop().expect("kept");
    assert_eq!((made.count(), run.hands.len(), run.said.len(), run.failed), (80, 20, 79, 1));
    assert_eq!(s(&window).compare_trouble(), Some("It fell over."));
    let asked = made.asked.lock().unwrap();
    let picked = judge_ablation::pick(&before.trials, judge_ablation::HANDS).expect("enough");
    assert_eq!(run.hands, picked.iter().map(|t| t.id.clone()).collect::<Vec<_>>());
    for four in asked.chunks(4) {
        let says: Vec<&str> = four.iter().map(|(_, asks)| asks.words.as_str()).collect();
        let rubric: Vec<bool> = says.iter().map(|w| w.contains("about lanterns")).collect();
        assert_eq!(rubric, [true, false, true, true]);
        assert!(says[2].len() < says[0].len() && says[3].len() < says[0].len());
        assert!((1..4).all(|i| says[i] != says[0]));
    }
    assert_eq!(log(&window), before, "no trial of anybody's is made or changed");
}

/// B1150: another deck chosen while "Is it better?" runs. It goes on, Ai told of the deck its hands are of, and its runs are kept
/// in that deck's file alone.
#[test]
fn another_deck_chosen_leaves_a_comparison_to_go_on() {
    let go = Arc::new(AtomicBool::new(false));
    let goes = go.clone();
    let made = Made::new(move |_, _| {
        while !goes.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(vec![SAYS.into()])
    });
    let mut window = taught(&made, "anthropic", &Ask::of(60, View::Setup));
    let ids = window.ids();
    let first = s(&window).deck_name.clone();
    window.hands.app.with(|s: &mut Shootouts, app| s.compare_judging(app));
    until(&mut window, "the first question", |_| made.count() == 1);
    window.click("shootout:deck");
    press(&mut window, &format!("menu:shootoutdeck:{}", ids[2]));
    assert_eq!((s(&window).read_deck(), s(&window).compared()), (Some(&*ids[2]), Some((0, 80))));
    go.store(true, Ordering::SeqCst);
    until(&mut window, "its end", |w| {
        assert_eq!(s(w).read_deck(), Some(&*ids[2]));
        s(w).compared().is_none()
    });
    assert_eq!(runs(&window).iter().map(|run| run.said.len()).collect::<Vec<_>>(), [80]);
    assert!(!data(&window, &shootout_paths::ablation(&ids[2], None)).exists());
    let second = s(&window).deck_name.clone();
    for (_, asks) in made.asked.lock().unwrap().iter() {
        assert!(asks.words.contains(&first) && !asks.words.contains(&second), "{}", asks.words);
    }
}

#[test]
fn a_comparison_stopped_keeps_the_hands_it_has_whole() {
    let made = Made::new(|_, at| if at == 9 { Err("hang".into()) } else { Ok(vec![SAYS.into()]) });
    let mut window = taught(&made, "anthropic", &Ask::of(60, View::Setup));
    window.hands.app.with(|s: &mut Shootouts, app| s.compare_judging(app));
    until(&mut window, "the tenth", |_| made.count() == 10);
    assert_eq!(s(&window).compared(), Some((9, 80)));
    window.hands.app.with(|s: &mut Shootouts, _| s.stop_comparing());
    until(&mut window, "its end", |_| made.told.lock().unwrap().len() == 1);
    assert_eq!(runs(&window).pop().expect("kept").said.len(), 8);
    // Runs that do not read are left as they are.
    let ids = window.ids();
    let file = data(&window, &shootout_paths::ablation(&ids[0], Some(&ids[1])));
    fs::write(&file, "{torn").expect("torn");
    window.hands.app.with(|s: &mut Shootouts, app| s.compare_judging(app));
    settle(&mut window);
    assert!(note(&window).contains("could not be read") && s(&window).compared().is_none());
    assert_eq!(fs::read_to_string(file).expect("there"), "{torn");
}

/// The deck deleted while its hands are compared: a hand answered after would write its runs again, and sync would carry them.
#[test]
fn a_deck_deleted_during_its_comparison_stays_gone() {
    let go = Arc::new(AtomicBool::new(false));
    let goes = go.clone();
    let made = Made::new(move |_, at| {
        while at == 5 && !goes.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(vec![SAYS.into()])
    });
    let mut window = taught(&made, "anthropic", &Ask::of(60, View::Setup));
    let ids = window.ids();
    window.hands.app.with(|s: &mut Shootouts, app| s.compare_judging(app));
    until(&mut window, "a question of the second hand", |_| made.count() == 6);
    let file = data(&window, &shootout_paths::ablation(&ids[0], Some(&ids[1])));
    assert!(file.exists(), "the first hand's are kept");
    // Another deck gone is nothing to it.
    window.hands.app.with(|s: &mut Shootouts, app| s.forget_deck(app, &ids[2]));
    assert!(s(&window).compared().is_some());
    fs::remove_file(&file).expect("deleted");
    window.hands.app.with(|s: &mut Shootouts, app| s.forget_deck(app, &ids[0]));
    assert!(s(&window).compared().is_none());
    go.store(true, Ordering::SeqCst);
    for _ in 0..100 {
        settle(&mut window);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!file.exists() && made.count() == 6, "{} asked", made.count());
}
