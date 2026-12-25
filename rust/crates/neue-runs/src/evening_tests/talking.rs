//! An evening out loud: the app whole, with a microphone and a voice of the test's own. What the person says is heard once and
//! asked once, each answer is read once, and nobody listens while it is read.

use std::collections::VecDeque;

use neue_core::ai::voice::voice_model::VoiceModel;
use neue_pages::ai::hearing;
use neue_pages::sound::sound_over;
use neue_sound::mic::Turn;
use neue_sound::speaker::NoSpeaker;
use neue_sound::{Ask, Heard, Voice};

use super::*;

#[derive(Default)]
struct Kept {
    /// What the person says next, a line each time they are listened to; past the last they are silent until it is shut.
    says: VecDeque<String>,
    /// How many microphones are open, and how often one was as something was read.
    open: i64,
    both: usize,
    read: Vec<String>,
}

#[derive(Clone, Default)]
struct Mouth(Arc<Mutex<Kept>>);

impl Mouth {
    fn given(app: &mut App, says: &[&str]) -> Self {
        let mouth = Self::default();
        mouth.0.lock().expect("it").says = says.iter().map(ToString::to_string).collect();
        sound_over(&mut app.host.app, Arc::new(mouth.clone()), Arc::new(NoSpeaker));
        mouth
    }

    fn of<T>(&self, of: impl FnOnce(&mut Kept) -> T) -> T {
        of(&mut self.0.lock().expect("it"))
    }

    fn read(&self) -> Vec<String> {
        self.of(|kept| kept.read.clone())
    }
}

impl Voice for Mouth {
    fn can_listen(&self) -> bool {
        true
    }

    fn uses_models(&self) -> bool {
        false
    }

    fn needs_model(&self, _: VoiceModel) -> bool {
        false
    }

    fn download(&self, _: VoiceModel, _: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
        Ok(())
    }

    fn listen(&self, _: &Ask, turn: Turn, hears: &mut dyn FnMut(Heard)) {
        self.of(|kept| kept.open += 1);
        hears(Heard::Level(0.1));
        let mut said = None;
        for _ in 0..5 {
            thread::sleep(Duration::from_millis(2));
        }
        while said.is_none() && !turn.asked().gone() && !turn.asked().stopped() {
            said = self.of(|kept| kept.says.pop_front());
            thread::sleep(Duration::from_millis(1));
        }
        self.of(|kept| kept.open -= 1);
        if let Some(said) = said {
            hears(Heard::Partial(said.split(' ').next().unwrap_or_default().to_string()));
            hears(Heard::Transcribing);
            hears(Heard::Final(said));
        } else {
            hears(Heard::Failed(neue_sound::NOTHING_SAID.to_string()));
        }
    }

    fn prewarm(&self, _: VoiceModel) {}

    fn can_speak(&self) -> bool {
        true
    }

    fn speak(&self, text: &str, _: f32, wanted: &dyn Fn() -> bool) {
        self.of(|kept| kept.read.push(text.to_string()));
        for _ in 0..15 {
            self.of(|kept| kept.both += usize::from(kept.open > 0));
            if !wanted() {
                return;
            }
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn stop_speaking(&self) {}

    fn close(&self) {}
}

/// Talk mode begun, by its own button.
fn talks(app: &mut App) {
    app.press("ai:talk");
    assert!(hearing::talking(&app.host.app));
}

fn shut(app: &mut App, mouth: &Mouth) {
    app.until("the microphone shut", |_| mouth.of(|kept| kept.open == 0).then_some(()));
}

const SAID: [&str; 3] = ["How many lanterns?", "And how many paper ones?", "Once more"];

#[test]
fn an_evening_out_loud_is_heard_once_and_read_once() {
    let mut kinds = vec!["like", "wire"];
    if cfg!(target_os = "linux") {
        kinds.extend(["claude-code", "codex"]);
    }
    for on in kinds {
        let models = Models::serve(evening());
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        #[cfg(target_os = "linux")]
        let _plans = {
            let plans = plans::Plans::installed(&models);
            plans.used_by(&mut app, on);
            plans
        };
        hands::use_connection(&mut app.host.app, on);
        let mouth = Mouth::given(&mut app, &SAID);
        talks(&mut app);
        app.until("three answers read", |_| (mouth.read().len() >= 3).then_some(()));
        app.until("listened to again", |_| mouth.of(|kept| kept.open == 1).then_some(()));
        app.press("ai:talk");
        shut(&mut app, &mouth);
        let talk = app.answered();
        assert_eq!(mouth.read(), ["There are three."; 3], "{on}");
        assert_eq!(mouth.of(|kept| kept.both), 0, "{on}: it heard itself");
        let words: Vec<String> = talk.turns.iter().flat_map(ChatTurn::person_words).collect();
        assert_eq!(words, SAID, "{on}");
        models.refused_nothing();
        app.adds_up(&talk, &models);
    }
}

/// An answer that says nothing is not told as the one before it.
#[test]
fn an_answer_without_words_reads_nothing_of_the_last() {
    let models = Models::serve(Arc::new(|body, _| {
        if body.contains("Once more") { vec![json!({ "text": "" })] } else { words("There are three.") }
    }));
    for on in ["like", "wire"] {
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        hands::use_connection(&mut app.host.app, on);
        let mouth = Mouth::given(&mut app, &["How many lanterns?", "Once more"]);
        talks(&mut app);
        app.until("both are over", |app| {
            let over = app.ai(|ai| !ai.running() && ai.session().is_some_and(|s| s.turns.len() >= 3));
            (over && mouth.of(|kept| kept.says.is_empty() && kept.open == 1) || !hearing::talking(&app.host.app))
                .then_some(())
        });
        assert_eq!(mouth.read(), ["There are three."], "{on}: {:?}", app.ai(|ai| ai.wrong().map(String::from)));
    }
}

/// A provider that fails for good ends talk mode, and nobody is listened to; begun again it goes on.
#[test]
fn a_provider_in_trouble_ends_it_and_it_begins_again() {
    let models = Models::serve(evening());
    for on in ["like", "wire"] {
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        hands::use_connection(&mut app.host.app, on);
        let mouth = Mouth::given(&mut app, &["How many lanterns?"]);
        // Broken every time it is tried.
        models.seed.store(4, Ordering::SeqCst);
        models.trouble.store(1, Ordering::SeqCst);
        talks(&mut app);
        app.until("it is over, one way or the other", |app| {
            (!hearing::talking(&app.host.app) || mouth.read().len() == 1).then_some(())
        });
        if !hearing::talking(&app.host.app) {
            shut(&mut app, &mouth);
            assert!(app.ai(|ai| ai.wrong().is_some()), "{on}");
            mouth.of(|kept| kept.says.push_back("Go on".into()));
            talks(&mut app);
            app.until("an answer read", |_| (mouth.read().len() == 1).then_some(()));
        }
        models.trouble.store(0, Ordering::SeqCst);
        models.refused_nothing();
    }
}

/// Stopped, or closed, wherever it stands: nobody listens on and nothing is read on, and what was heard is not lost twice.
#[test]
fn stopped_or_closed_at_any_moment_nobody_listens_on() {
    let models = Models::serve(evening());
    let folder = DataRoot::scratch().expect("a folder");
    let mut app = App::opens(folder.root(), &models.at);
    let mouth = Mouth::given(&mut app, &[]);
    for n in 0..30u64 {
        mouth.of(|kept| kept.says = [format!("How many lanterns, time {n}?")].into());
        talks(&mut app);
        let until = Instant::now() + Duration::from_millis((n * 13) % 180);
        while Instant::now() < until {
            app.host.dispatch(Input::Tick);
            thread::sleep(Duration::from_millis(1));
        }
        if n % 2 == 0 {
            hands::stops(&mut app.host.app);
            app.host.dispatch(Input::Tick);
        }
        if hearing::talking(&app.host.app) {
            app.press("ai:talk");
        }
        shut(&mut app, &mouth);
        app.until("it is over", |app| {
            app.ai(|ai| (!ai.running() && ai.waiting().is_empty()).then_some(()))
                .filter(|()| !hearing::microphone(&app.host.app))
        });
        assert!(!hearing::talking(&app.host.app) && !hearing::aloud(&app.host.app), "time {n}");
        let read = mouth.read().len();
        thread::sleep(Duration::from_millis(20));
        app.host.dispatch(Input::Tick);
        assert_eq!(mouth.read().len(), read, "time {n}");
    }
    assert_eq!(mouth.of(|kept| kept.both), 0);
    models.refused_nothing();
    mouth.of(|kept| kept.says.clear());
    talks(&mut app);
    app.until("listened to", |_| mouth.of(|kept| kept.open == 1).then_some(()));
    app.host.closing();
    drop(app);
    let over = Instant::now() + Duration::from_secs(5);
    while mouth.of(|kept| kept.open) > 0 {
        assert!(Instant::now() < over, "it listens on");
        thread::sleep(Duration::from_millis(5));
    }
}
