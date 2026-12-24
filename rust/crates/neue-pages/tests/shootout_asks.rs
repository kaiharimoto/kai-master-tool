//! What Shootout asks of Ai, with a made-up model behind it: the deck read before any hand, and Ai's exam on a calibration set.
//! Nothing of the person's answer to a hand, and nothing kept after it, is ever handed with the hand.

mod common;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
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
use neue_core::shootout::store::shootout_log::{self, AI, PERSON, ShootoutLog, StoredTrial};
use neue_core::shootout::store::shootout_paths;
use neue_core::shootout::store::shootout_priors::{self, ShootoutPriors};
use neue_core::shootout::teach::teach_steps::TeachAction;
use neue_pages::builder::Form;
use neue_pages::shell::PageId;
use neue_pages::shootout::{Shootouts, View};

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

/// A clock that moves a second each time it is read.
fn ticks() -> i64 {
    static NOW: AtomicI64 = AtomicI64::new(1_797_975_000_000);
    NOW.fetch_add(1_000, Ordering::SeqCst)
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
    for _ in 0..20_000 {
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
    let mut window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let ids = window.ids();
    made_up::demo(&mut window.hands.app, &ids[0], Some(ids[1].as_str()), &Ask::of(40, View::Setup));
    window.go(PageId::Shootout);
    connect(&mut window, provider);
    let models: Arc<dyn Models> = Arc::<Made>::clone(made);
    window.hands.app.models = Some(models);
    window.hands.app.with(|s: &mut Shootouts, _| s.clock = ticks);
    window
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
    let made = Made::new(move |_, _| {
        Ok(vec![r#"{"leans":[{"role":"No such role","step":1,"why":"x"}],"summary":"s"}"#.into(), right.clone()])
    });
    let models: Arc<dyn Models> = Arc::<Made>::clone(&made);
    window.hands.app.models = Some(models);
    window.click("shootout:read");
    says(&window, "Ai is reading the deck");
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
    for _ in 0..5_000 {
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
    // Another target ends it, and what it answered is kept.
    window.hands.app.with(|s: &mut Shootouts, app| s.choose_opponent(app, None));
    settle(&mut window);
    assert!(s(&window).teach.exam.is_none());
    until(&mut window, "its end", |_| slow.told.lock().unwrap().len() == 1);
    assert_eq!(sat(&window).1.len(), 1);
}
