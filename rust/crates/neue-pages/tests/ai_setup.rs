//! Ai's setup pressed as a person presses it, over a machine and a network that are made up: every way to a connection, what each
//! step says when it goes wrong, and that a key is typed once and never seen again.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};

use common::ai::{Made, called};
use common::window::Window;
use neue_core::ai::chat::ChatTurn;
use neue_core::ai::providers::providers::{Os, Provider};
use neue_core::ai::wire::unreachable::NoList;
use neue_core::stored::generated::{AiConnection, TierCeiling};
use neue_kit::reader::{Does, What};
use neue_pages::ai::run::Problem;
use neue_pages::ai::setup::{Ran, Ways, secret_name};
use neue_pages::ai::{AiState, Standing, hands};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use neue_pages::tools::Host;
use neue_store::secrets::{Seal, Secrets};

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);
const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 2400), 2.625);
const KEY: &str = "sk-made-up-0123456789-lantern";

/// What the made-up machine has, and what was asked of it.
#[allow(clippy::struct_excessive_bools)] // Each is a thing the machine has or has not.
#[derive(Default)]
struct Machine {
    program: Option<String>,
    signed_in: bool,
    /// What a plan's program says more of its sign-in.
    account: String,
    models: Option<Result<Vec<String>, String>>,
    /// The status of an answer that lists none; none where no answer came.
    status: Option<u16>,
    tools: bool,
    /// Why a model tried for its tools did not answer.
    fails: Option<String>,
    env: Option<(String, String)>,
    no_terminal: bool,
    device: bool,
    asked: Vec<String>,
    /// It keeps its answers back until the test lets them go.
    holds: bool,
    /// How many questions it has been asked and has not answered.
    open: usize,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<Machine>>);

impl Fake {
    fn has<R>(&self, does: impl FnOnce(&mut Machine) -> R) -> R {
        does(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// `does` answered once the test lets it be.
    fn answers<R>(&self, does: impl FnOnce(&mut Machine) -> R) -> R {
        self.has(|m| m.open += 1);
        while self.has(|m| m.holds) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        self.has(|m| {
            m.open -= 1;
            does(m)
        })
    }
}

impl Ways for Fake {
    fn runs_apps(&self) -> bool {
        !self.has(|m| m.device)
    }
    fn os(&self) -> Os {
        if self.has(|m| m.device) { Os::Android } else { Os::Linux }
    }
    fn env(&self, name: &str) -> Option<String> {
        self.has(|m| m.env.clone()).filter(|(own, _)| own == name).map(|(_, value)| value)
    }
    fn which(&self, program: &str, hint: Option<&str>) -> Option<String> {
        self.has(|m| {
            m.asked.push(format!("which {program} {}", hint.unwrap_or("-")));
            hint.filter(|hint| hint.starts_with("/opt")).map(str::to_string).or_else(|| m.program.clone())
        })
    }
    fn run(&self, args: &[&str], _: u64) -> Ran {
        self.has(|m| {
            m.asked.push(args.join(" "));
            let out = if args.contains(&"--version") {
                "\n2.0.1 (Made up)\n".to_string()
            } else {
                format!("{{\"loggedIn\": {}{}}}", m.signed_in, m.account)
            };
            Ran { exit: 0, out, err: String::new() }
        })
    }
    fn open_terminal(&self, command: &str) -> bool {
        self.has(|m| {
            m.asked.push(format!("terminal {command}"));
            !m.no_terminal
        })
    }
    fn models(&self, provider: &'static Provider, key: &str, base: Option<&str>) -> Result<Vec<String>, NoList> {
        self.answers(|m| {
            m.asked.push(format!("models {} {key} {}", provider.id, base.unwrap_or("-")));
            let listed = m.models.clone().unwrap_or_else(|| Err("nobody there".into()));
            listed.map_err(|message| NoList { status: m.status, message, kind: None })
        })
    }
    fn calls_tools(&self, _: &'static Provider, _: &str, _: &str, model: &str) -> Result<bool, NoList> {
        self.has(|m| {
            m.asked.push(format!("tools {model}"));
            let none = |message: String| NoList { status: m.status, message, kind: None };
            m.fails.clone().map_or(Ok(m.tools), |why| Err(none(why)))
        })
    }
    fn watches(&self, key: &str) -> Result<String, String> {
        self.answers(|m| {
            m.asked.push(format!("watches {key}"));
            m.models.clone().unwrap_or_else(|| Err("nobody there".into())).map(|models| models[0].clone())
        })
    }
}

struct Setup {
    w: Window,
    fake: Fake,
    secrets: Secrets,
}

impl Setup {
    fn over((form, size, density): (Form, (i32, i32), f32), seal: Option<Box<dyn Seal>>) -> Self {
        let mut w = Window::bare(form, size, density);
        let root = w.hands.app.folder.clone().expect("a folder");
        let (fake, secrets) = (Fake::default(), Secrets::new(root, seal));
        let (ways, keys) = (fake.clone(), secrets.clone());
        w.hands.app.with(|ai: &mut AiState, _| {
            ai.reaches(Arc::new(ways), Some(keys));
            ai.runs_on(Box::new(Made::default()));
        });
        hands::set_open(&mut w.hands.app, true);
        w.settled();
        Setup { w, fake, secrets }
    }

    fn desk() -> Self {
        Self::over(DESK, None)
    }

    /// The step on show, by its title.
    fn on(&self, title: &str) {
        assert!(self.w.says(title), "not at {title:?}: {:?}", self.w.said());
    }

    /// Presses the control that says `words`.
    fn press(&mut self, words: &str) {
        let page = self.w.hands.page.said();
        let all = page.all();
        let found = all.iter().find(|said| said.name == words && !said.off && said.does != Does::Nothing);
        let does = found.unwrap_or_else(|| panic!("nothing says {words:?}: {:?}", self.w.said())).does.clone();
        self.w.hands.dispatch(Input::Asked(&does, neue_pages::desk::Ask::Press));
        self.w.hands.lay_out();
        self.w.settled();
    }

    /// Waits until the page says `words`.
    fn until(&mut self, words: &str) {
        for _ in 0..12_000 {
            self.w.settled();
            if self.w.mentions(words) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("never {words:?}: {:?}", self.w.said());
    }

    /// Waits until the step called `title` is there: a step before it may mention it, as a guide's words do.
    fn until_on(&mut self, title: &str) {
        for _ in 0..12_000 {
            self.w.settled();
            if self.w.says(title) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("never at {title:?}: {:?}", self.w.said());
    }

    /// The made-up machine has been asked, and is not answering.
    fn is_asked(&self) {
        for _ in 0..60_000 {
            if self.fake.has(|m| m.open > 0) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("nothing was asked: {:?}", self.w.said());
    }

    /// Whatever the machine was asked is answered, and has been read.
    fn after_all(&mut self) {
        self.fake.has(|m| m.holds = false);
        while self.fake.has(|m| m.open > 0) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
        for _ in 0..10 {
            self.w.settled();
        }
    }

    /// Ctrl V with `words` on the clipboard, as the window answers it.
    fn paste(&mut self, words: &str) {
        self.w.asked();
        self.w.hands.dispatch(Input::Key("v", true, false, false));
        assert!(self.w.asked().contains(&Ask::PasteWords), "nothing was asked of the clipboard");
        self.w.hands.dispatch(Input::Query(words));
        self.w.settled();
    }

    fn write(&mut self, field: usize, words: &str) {
        let name = format!("ai:setup:field:{field}");
        self.w.click(&name);
        self.w.typed(words);
        self.w.settled();
    }

    fn asked(&self) -> Vec<String> {
        self.fake.has(|m| m.asked.clone())
    }

    /// From the start to a provider's own first step.
    fn to(&mut self, kind: &str, provider: &str) {
        self.on("Which of these is you?");
        self.press(kind);
        // The one provider of a way that has one is not asked about.
        if kind != GOOGLE {
            self.press(provider);
        }
    }

    /// The key given is tried, and opens the service: a model is chosen, and it is ready.
    fn opens(&mut self) {
        self.press("Check the key");
        self.until_on("Ai is ready");
    }

    fn finishes(&mut self) {
        self.on("Ai is ready");
        self.press("Start chatting");
        assert!(hands::open(&self.w.hands.app) && !hands::setting_up(&self.w.hands.app));
    }

    /// Everywhere a person, a screen reader, a picture's words or a file could find the key.
    fn nowhere(&self, key: &str) {
        let seen = self.w.hands.page.readings().into_iter().map(|r| r.value);
        let told: Vec<String> = self.w.hands.page.said().all().iter().map(|said| format!("{said:?}")).collect();
        let presses = self.w.hands.page.presses().into_iter().map(|(press, _)| format!("{press:?}"));
        let mut all: Vec<String> = seen.chain(told).chain(presses).chain(self.w.said()).collect();
        let app = &self.w.hands.app;
        all.push(format!("{:?}", app.settings()));
        all.push(format!("{:?}", app.asked));
        all.push(app.notes.said().map(|note| note.words().to_string()).unwrap_or_default());
        assert!(!all.iter().any(|words| words.contains(key)), "the key is told");
    }
}

const PLAN: &str = "I pay for Claude or ChatGPT";
const GOOGLE: &str = "I have a Google account";
const BY_KEY: &str = "I will pay for what I use";
const LOCAL: &str = "I already run a model of my own";

#[test]
fn someone_with_a_google_account_is_in_for_nothing_in_three_steps() {
    let mut s = Setup::desk();
    assert!(s.w.mentions("It can be free: a Google account is enough."));
    s.to(GOOGLE, "");
    s.on("Get a free key from Google");
    assert!(s.w.says("Step 2 of 3") && s.w.mentions("A key is a long password that Google makes for you."));
    s.press("Open Google's page");
    s.w.settled();
    assert!(s.w.mentions("On another device, go to aistudio.google.com/apikey."), "{:?}", s.w.said());
    assert!(matches!(&s.w.asked()[..], [Ask::Browse(page)] if page == "https://aistudio.google.com/apikey"));
    // What Google sends for a key it does not know, said in words to act on, and what it sent under them.
    s.fake.has(|m| (m.models, m.status) = (Some(Err("HTTP 400: API key not valid.".into())), Some(400)));
    s.write(2, KEY);
    s.w.key("enter");
    s.until("Google did not accept that key.");
    assert!(s.w.mentions("What came back: HTTP 400: API key not valid."));
    for (status, said) in [
        (Some(402), "there is no credit on the account yet"),
        (Some(429), "its limit is used up for now"),
        (Some(503), "could not say which models the key opens"),
        (None, "Google could not be reached, so the key is not checked yet."),
    ] {
        s.fake.has(|m| (m.models, m.status) = (Some(Err("x".into())), status));
        s.press("Check the key");
        s.until(said);
    }
    // The same again is said to be another try, or it looks like a press that did nothing.
    s.press("Check the key");
    s.until("Tried again just now: Google still could not be reached");
    // A model that is on the free plan, that talks in words and is no trial of one, and nothing asked about it.
    let models = [
        "gemini-2.5-flash",
        "gemini-2.5-flash-lite",
        "gemini-2.5-pro",
        "gemini-3-flash-preview",
        "gemini-3.1-flash-live-preview",
    ];
    s.fake.has(|m| m.models = Some(Ok(models.map(String::from).to_vec())));
    s.opens();
    assert!(s.w.mentions("Nothing, while your Google account has no billing turned on."), "{:?}", s.w.said());
    assert!(s.w.mentions("It asks you before it deletes anything."));
    s.finishes();
    common::ai::show(&mut s.w, common::ai::long(1));
    assert!(s.w.mentions("Cost\u{2026}"), "{:?}", s.w.said());
    s.w.click("ai:context");
    assert!(s.w.mentions("Nothing on Google's free plan."), "{:?}", s.w.said());
    let ai = &s.w.hands.app.settings().ai;
    let made = ai.connection().expect("a connection");
    assert_eq!((made.provider.as_str(), made.model.as_str(), ai.always_allow), ("gemini", "gemini-2.5-flash", false));
}

#[test]
fn a_guide_asked_for_with_nobody_to_write_it_is_written_as_the_setup_ends() {
    let mut s = Setup::desk();
    s.press("Not now");
    s.w.hands.app.builder.deck_id = Some("d".into());
    hands::write_guide(&mut s.w.hands.app);
    s.w.settled();
    s.to(GOOGLE, "");
    s.write(2, KEY);
    s.fake.has(|m| m.models = Some(Ok(vec!["gemini-2.5-flash".into()])));
    s.opens();
    s.finishes();
    s.w.settled();
    let mode = |s: &Setup| common::ai::ai(&s.w).session().map(|session| session.mode.clone());
    assert_eq!(mode(&s).as_deref(), Some("write"), "{:?}", s.w.said());
    // Put away before it is through, nothing is written of itself later.
    let mut s = Setup::desk();
    s.w.hands.app.builder.deck_id = Some("d".into());
    hands::write_guide(&mut s.w.hands.app);
    s.press("Not now");
    hands::set_open(&mut s.w.hands.app, true);
    s.w.settled();
    s.to(GOOGLE, "");
    s.write(2, KEY);
    s.fake.has(|m| m.models = Some(Ok(vec!["gemini-2.5-flash".into()])));
    s.opens();
    s.finishes();
    assert_ne!(mode(&s).as_deref(), Some("write"));
}

#[test]
fn a_plan_s_app_is_found_signed_in_and_connected() {
    let mut s = Setup::desk();
    assert!(hands::setting_up(&s.w.hands.app) && s.w.says("Meet Ai.") && s.w.says("Setting up Ai"));
    s.to(PLAN, "Claude Code");
    s.until("Claude Code is not installed, or not where the app can see it.");
    assert_eq!(s.asked(), ["which claude -"]);
    // A command is copied, and said to be.
    let copies = called(&s.w, "ai:setup:copy:");
    assert!(!copies.is_empty());
    s.w.click(&copies[0]);
    assert!(matches!(&s.w.asked()[..], [Ask::Copy { text, .. }] if text.contains("claude")) && s.w.says("Copied"));
    s.press("Open a terminal");
    assert!(s.asked()[1].starts_with("terminal "));
    // It is where somebody put it.
    s.write(1, "/opt/made up/claude");
    s.w.key("enter");
    s.until("Found Claude Code 2.0.1 (Made up) at /opt/made up/claude.");
    s.press("Next");
    s.until("Not signed in yet.");
    s.press("Sign in");
    assert!(s.asked().last().expect("asked").starts_with("terminal \"/opt/made up/claude\""), "{:?}", s.asked());
    s.fake.has(|m| {
        (m.signed_in, m.account) =
            (true, r#","authMethod":"claude.ai","email":"robin@example.com","subscriptionType":"pro""#.into());
    });
    s.press("Check again");
    s.until("Signed in as robin@example.com, Claude Pro.");
    s.press("Next");
    assert!(s.w.mentions("Nothing more than your plan."));
    s.finishes();
    let ai = &s.w.hands.app.settings().ai;
    let made = ai.connection().expect("a connection");
    assert_eq!((made.provider.as_str(), made.program.as_deref()), ("claude-code", Some("/opt/made up/claude")));
    assert!(made.id.starts_with("claude-code-") && made.id.len() == "claude-code-".len() + 6);
    assert!(s.secrets.values().is_empty(), "a plan has no key");
}

#[test]
fn a_key_is_typed_once_kept_in_its_store_and_never_seen_again() {
    let mut s = Setup::desk();
    s.to(BY_KEY, "OpenAI");
    s.on("Get a key from OpenAI");
    assert!(!s.w.hides());
    s.write(2, KEY);
    assert!(s.w.hides(), "a soft keyboard is to learn nothing of it");
    s.nowhere(KEY);
    assert!(s.w.mentions(&"\u{2022}".repeat(KEY.len())));
    // Shown while it is typed, on the person's own press, and still read as dots.
    let keys = |s: &Setup| s.w.hands.page.keys_shown().iter().map(|(_, words)| words.to_string()).collect::<Vec<_>>();
    assert_eq!(keys(&s), [KEY]);
    s.press("Show");
    s.nowhere(KEY);
    assert_eq!(keys(&s), [KEY]);
    s.press("Hide");
    // Refused, in words that say the key back: they are said without it.
    s.fake.has(|m| (m.models, m.status) = (Some(Err(format!("Incorrect key provided: {KEY}."))), Some(401)));
    s.press("Check the key");
    s.until("OpenAI did not accept that key. Copy the whole of it again, or make a new one.");
    assert!(s.w.mentions("What came back: Incorrect key provided"), "{:?}", s.w.said());
    s.nowhere(KEY);
    // The service is down, or the network is away: the key was not tried, is not called wrong, and stays (B1013).
    for (status, message, said) in [
        (Some(503), "HTTP 503: Overloaded", "What came back: HTTP 503: Overloaded"),
        (None, "api.openai.com: Name or service not known", "This device could not look up api.openai.com, so"),
        (None, "api.openai.com timed out", "Could not connect to api.openai.com: the network did not answer."),
    ] {
        s.fake.has(|m| (m.models, m.status) = (Some(Err(message.into())), status));
        s.press("Check the key");
        s.until(said);
        assert!(!s.w.mentions("did not accept"), "{:?}", s.w.said());
        assert_eq!(keys(&s), [KEY]);
    }
    let models = ["paper-lamp-2", "gpt-5", "text-embedding-3-small"].map(String::from).to_vec();
    s.fake.has(|m| m.models = Some(Ok(models)));
    s.opens();
    s.nowhere(KEY);
    // Back on the key's step the field is empty, and the key is in hand.
    s.press("Back");
    s.on("Get a key from OpenAI");
    s.until("Your key is in hand, and is not shown again. Paste another to change it.");
    s.nowhere(KEY);
    assert!(!s.w.mentions("\u{2022}"));
    s.opens();
    s.finishes();
    let made = s.w.hands.app.settings().ai.connection().expect("a connection").clone();
    assert_eq!(s.secrets.get(&secret_name(&made.id)).as_deref(), Some(KEY));
    s.nowhere(KEY);
    // Another connection to the same service is offered it by the name it was saved with, and never the key itself.
    hands::set_up(&mut s.w.hands.app, true);
    s.w.settled();
    s.press(BY_KEY);
    s.press("OpenAI");
    s.until("The key saved with \u{201c}OpenAI\u{201d} is used. Paste another to change it.");
    s.nowhere(KEY);
    s.opens();
    assert!(s.asked().last().expect("asked").contains(KEY), "it is the one tried");
}

#[test]
fn a_setup_put_away_keeps_no_key_and_says_so() {
    let mut s = Setup::desk();
    s.to(BY_KEY, "Anthropic");
    s.write(2, KEY);
    s.press("Not now");
    assert!(!hands::setting_up(&s.w.hands.app) && !s.w.hands.app.settings().ai.panel_open);
    hands::set_open(&mut s.w.hands.app, true);
    s.w.settled();
    s.on("Get a key from Anthropic");
    let gone = "Your key was not kept when this was closed. Paste it again.";
    assert!(!s.w.mentions("\u{2022}") && !s.w.mentions("in hand") && s.w.says(gone));
    s.nowhere(KEY);
    s.write(2, KEY);
    assert!(!s.w.says(gone), "said until one is typed");
    // Another provider chosen, it is gone; and so it is once Ai is turned off.
    s.press("Back");
    s.press("OpenAI");
    assert!(!s.w.mentions("in hand"), "{:?}", s.w.said());
    s.write(2, KEY);
    hands::enable(&mut s.w.hands.app, false);
    hands::enable(&mut s.w.hands.app, true);
    hands::set_open(&mut s.w.hands.app, true);
    s.w.settled();
    assert!(!s.w.mentions("in hand"), "{:?}", s.w.said());
    s.press("Back");
    s.press("Anthropic");
    s.fake.has(|m| m.models = Some(Ok(vec!["claude-paper-1".into()])));
    s.write(2, KEY);
    s.opens();
    assert!(s.secrets.values().is_empty(), "nothing is kept before it is finished");
    // Told that Ai is ready, a person who leaves has it: the key is kept, and nothing is begun.
    assert!(s.w.mentions("Your key is kept, and is not asked for again.") && !s.w.says("Not now") && s.w.says("Done"));
    s.w.key("escape");
    let app = &s.w.hands.app;
    assert!(!hands::setting_up(app) && !hands::open(app) && app.settings().ai.connection().is_some());
    assert_eq!(s.secrets.values(), [KEY]);
    hands::set_open(&mut s.w.hands.app, true);
    s.w.settled();
    assert!(!hands::setting_up(&s.w.hands.app) && hands::open(&s.w.hands.app));
    s.nowhere(KEY);
}

#[test]
fn another_provider_s_address_is_judged_before_its_key_is_sent_anywhere() {
    let mut s = Setup::desk();
    let name = neue_core::ai::providers::providers::COMPATIBLE.label;
    s.to(BY_KEY, name);
    s.write(2, KEY);
    assert!(s.w.why_not("ai:setup:check").is_some_and(|why| why == "The address first"));
    s.write(4, "http://lamps.example.com/v1");
    assert!(s.w.why_not("ai:setup:check").is_some(), "a key is never sent in the clear");
    s.press("DeepSeek");
    assert!(s.w.why_not("ai:setup:check").is_none());
    s.fake.has(|m| m.models = Some(Ok(vec!["deepseek-chat".into()])));
    s.press("Check the key");
    s.until_on("Choose a model");
    assert_eq!(s.asked(), [format!("models {} {KEY} https://api.deepseek.com/v1", "compatible")]);
    // It is asked whether it can call tools, and says when it cannot.
    s.press("Try tool use");
    s.until("deepseek-chat answered, and did not use the tool this time.");
    s.fake.has(|m| m.tools = true);
    s.press("Try tool use");
    s.until("deepseek-chat can call tools.");
    s.press("Next");
    s.finishes();
    let one = s.w.hands.app.settings().ai.connection().expect("made").clone();
    assert_eq!((one.label.as_str(), one.base_url.as_deref()), ("DeepSeek", Some("https://api.deepseek.com/v1")));
    // The person's own, saved before, fills everything in; and the same again replaces it, never a twin, and goes on with
    // what is being said on it.
    let mut talk = common::ai::long(1);
    talk.connection = Some(one.id.clone());
    common::ai::show(&mut s.w, talk);
    hands::set_up(&mut s.w.hands.app, true);
    s.w.settled();
    s.press(BY_KEY);
    s.press(name);
    assert!(s.w.says("Yours, saved before"));
    s.w.click("ai:setup:mine:0");
    s.press("Check the key");
    s.until_on("Choose a model");
    s.press("Next");
    s.finishes();
    let all = &s.w.hands.app.settings().ai.connections;
    assert_eq!((all.len(), all[0].id.as_str()), (1, one.id.as_str()));
    assert_eq!(common::ai::ai(&s.w).session().map(|s| s.id.as_str()), Some("long"));
}

#[test]
fn a_server_of_one_s_own_is_found_and_plain_http_stays_near() {
    let mut s = Setup::desk();
    s.to(LOCAL, "LM Studio");
    s.on("Find the server");
    s.press("Find it");
    s.until("nobody there");
    s.fake.has(|m| m.models = Some(Ok(Vec::new())));
    s.press("Find it");
    s.until("LM Studio is there, and has no model yet. Load one there, then press Find it.");
    s.fake.has(|m| m.models = Some(Ok(vec!["paper-lamp".into()])));
    s.press("Find it");
    s.until_on("Choose a model");
    assert!(s.w.mentions("the longer your computer takes") && !s.w.mentions("cost"), "{:?}", s.w.said());
    s.press("Back");
    s.w.click("ai:setup:field:4");
    for _ in 0..80 {
        s.w.key("backspace");
    }
    s.w.typed("http://lamps.example.com/v1");
    s.w.settled();
    assert!(s.w.mentions("Plain http only on this machine or your own network"));
    assert_eq!(s.w.why_not("ai:setup:check").as_deref(), Some("An address first"));
}

#[test]
fn on_a_phone_a_plan_waits_for_a_computer_and_localhost_is_not_one() {
    let mut s = Setup::over(PHONE, None);
    s.fake.has(|m| m.device = true);
    s.w.hands.app.android = true;
    s.w.settled();
    assert!(s.w.says("For people who are 18 or older, or as your provider allows."), "said before one is chosen");
    let plan = s.w.why_not("ai:setup:kind:1");
    assert_eq!(plan.as_deref(), Some("Desktop only"));
    s.press(LOCAL);
    s.press("Ollama");
    // The line begins empty, and what is wrong is said only once it stands there.
    assert!(
        s.w.mentions("Paste their answer here, like 192.168.1.20") && !s.w.mentions("localhost"),
        "{:?}",
        s.w.said()
    );
    assert_eq!(s.w.why_not("ai:setup:check").as_deref(), Some("An address first"));
    s.write(4, "http://localhost:11434/v1");
    assert!(s.w.mentions("localhost here is this phone, not your computer."));
    assert!(s.w.mentions("Use the computer's address, like http://1"), "one of the network's: {:?}", s.w.said());
    // What is to be done on the computer is a message to send, and not for who stands here with a phone.
    assert!(s.w.mentions("Ask for its address") && !s.w.mentions("OLLAMA_HOST"), "{:?}", s.w.said());
    s.press("Read the message");
    assert!(s.w.mentions("To close it again") && s.w.mentions("Hide the message"));
    s.press("Copy the message");
    let asked = s.w.asked();
    let [Ask::Copy { text, .. }] = &asked[..] else { panic!("{asked:?}") };
    assert!(text.contains("Expose Ollama to the network") && text.contains("On a Mac"));
    // Everything of a step can be come to: it scrolls, and nothing is wider than the phone.
    for (press, at) in s.w.hands.page.presses() {
        assert!(at[0] >= -1.0 && at[2] <= 1081.0, "{} is off the side: {at:?}", press.name);
    }
}

/// Their answer is pasted as it came.
#[test]
fn on_a_phone_the_answer_to_the_message_finds_the_computer() {
    let mut s = Setup::over(PHONE, None);
    s.fake.has(|m| (m.device, m.models) = (true, Some(Ok(vec!["paper-lamp".into()]))));
    s.w.hands.app.android = true;
    s.w.settled();
    s.press(LOCAL);
    s.press("Ollama");
    s.write(4, "I will do it tonight");
    s.press("Find it");
    s.until("That is no address on your own Wi-Fi.");
    s.w.click("ai:setup:field:4");
    for _ in 0..30 {
        s.w.key("backspace");
    }
    s.w.hands.dispatch(Input::Typed("Done! It is 192.168.1.44:11434, see you"));
    s.w.settled();
    s.press("Find it");
    s.until_on("Choose a model");
    s.press("Back");
    assert!(s.w.says("http://192.168.1.44:11434/v1"), "{:?}", s.w.said());
}

#[test]
fn the_assistant_is_named_and_what_it_says_of_itself_follows() {
    let mut s = Setup::desk();
    let root = s.w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai").expect("made");
    root.write("ai/SOUL.md", b"You are Ai, a partner. Ai answers.").expect("kept");
    hands::rename(&mut s.w.hands.app, "A lantern bearer of a very long name");
    s.w.settled();
    assert!(s.w.mentions("Meet A lantern bearer"), "{:?}", s.w.said());
    let name = s.w.hands.app.settings().ai.name.clone();
    assert_eq!(name.chars().count(), 24);
    let soul = String::from_utf8(root.read("ai/SOUL.md").expect("read")).expect("words");
    assert_eq!(soul, format!("You are {name}, a partner. {name} answers."));
}

#[test]
fn a_connection_made_is_offered_first_and_another_is_a_press_away() {
    let mut s = Setup::desk();
    let connection = |id: &str| common::ai::connection(id);
    s.w.hands.app.update_settings(|set| {
        set.ai.connections = vec![connection("one"), connection("two")];
        set.ai.active = Some("one".into());
    });
    s.w.settled();
    hands::set_up(&mut s.w.hands.app, false);
    s.w.settled();
    assert!(s.w.says("Your connections") && s.w.says("Setting up") && !s.w.has("ai:box"));
    s.w.click("ai:setup:use:1");
    assert_eq!(s.w.hands.app.settings().ai.active.as_deref(), Some("two"));
    assert!(s.w.has("ai:box"), "and the conversation is back");
    hands::set_up(&mut s.w.hands.app, false);
    s.w.settled();
    s.press("Add a connection");
    s.on("Which of these is you?");
    s.press("Back");
    assert!(s.w.says("Your connections"), "the way back from the start is to them");
    s.press("Close");
    assert!(s.w.has("ai:box") && hands::open(&s.w.hands.app));
    // What is behind More says the way back from it.
    hands::set_up(&mut s.w.hands.app, false);
    s.w.settled();
    s.w.click("ai:more");
    s.w.settled();
    assert!(s.w.says("Back to setup") && !s.w.says("Conversations"));
    s.w.click("ai:directory:row:0");
    s.w.settled();
    assert!(s.w.has("ai:box"));
}

#[test]
fn the_way_through_is_beside_the_first_setup_and_a_step_done_is_a_way_back() {
    let mut s = Setup::desk();
    s.to(BY_KEY, "OpenAI");
    assert!(s.w.says("The steps") && s.w.says("You will need") && s.w.says("Step 3 of 4"));
    s.w.click("ai:setup:step:0");
    s.on("Which of these is you?");
    // Under it nothing of the page is pressed or told, on whatever page it was asked for.
    s.w.go(PageId::Decks);
    s.w.hands.app.update_settings(|set| set.ai.panel_open = true);
    s.w.settled();
    let page = s.w.hands.page.said();
    assert_eq!(page.inside[0].what, What::Dialog);
    assert!(page.inside[0].name.starts_with("Setting up "));
    assert!(!page.all().iter().any(|said| said.name == "New deck"));
}

#[test]
fn a_key_where_its_own_tools_keep_it_is_offered_by_its_name() {
    let mut s = Setup::desk();
    s.fake.has(|m| m.env = Some(("ANTHROPIC_API_KEY".into(), KEY.into())));
    s.to(BY_KEY, "Anthropic");
    s.press("Use the key in ANTHROPIC_API_KEY");
    s.nowhere(KEY);
    s.fake.has(|m| m.models = Some(Ok(vec!["claude-paper-1".into()])));
    s.opens();
    assert_eq!(s.asked().last().expect("asked").split(' ').nth(2), Some(KEY));
}

/// Shuts as it is told, until what it shuts with is gone.
struct Lost(Arc<Mutex<bool>>);

impl Seal for Lost {
    fn shut(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        Ok(plain.iter().map(|b| !b).collect())
    }
    fn open(&self, kept: &[u8]) -> Result<Vec<u8>, String> {
        if self.lost(kept) {
            Err("The Keystore has no such key.".into())
        } else {
            Ok(kept.iter().map(|b| !b).collect())
        }
    }
    fn lost(&self, _: &[u8]) -> bool {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn anew(&self) -> Result<(), String> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = false;
        Ok(())
    }
}

#[test]
fn keys_that_can_never_be_opened_are_begun_anew_on_the_person_s_own_press_alone() {
    let gone = Arc::new(Mutex::new(false));
    let mut s = Setup::over(PHONE, Some(Box::new(Lost(gone.clone()))));
    s.secrets.put("sync:made-up", "an old one").expect("kept");
    let root = s.w.hands.app.folder.clone().expect("a folder");
    let before = root.read("secrets/credentials.bin").expect("there");
    *gone.lock().expect("held") = true;
    s.to(BY_KEY, "OpenAI");
    s.fake.has(|m| m.models = Some(Ok(vec!["gpt-5".into()])));
    s.write(2, KEY);
    s.opens();
    s.press("Start chatting");
    // Nothing is made without its key, nothing is written over, and why is said.
    assert!(hands::setting_up(&s.w.hands.app) && s.w.mentions("can no longer be opened"));
    assert!(s.w.hands.app.settings().ai.connections.is_empty());
    assert_eq!(root.read("secrets/credentials.bin").expect("there"), before);
    s.nowhere(KEY);
    s.press("Delete the old keys and start anew");
    s.until("The keys are started anew.");
    s.press("Start chatting");
    assert!(hands::open(&s.w.hands.app));
    let id = s.w.hands.app.settings().ai.connection().expect("made").id.clone();
    assert_eq!(s.secrets.get(&secret_name(&id)).as_deref(), Some(KEY));
    assert_eq!(s.secrets.get("sync:made-up"), None);
    // A store that still opens is never begun anew.
    assert!(s.secrets.begin_anew().is_err() && s.secrets.get(&secret_name(&id)).is_some());
}

#[test]
fn the_key_for_videos_is_tried_kept_and_never_seen_again() {
    let mut s = Setup::desk();
    hands::open_settings(&mut s.w.hands.app);
    s.w.settled();
    assert!(s.w.mentions("It needs a Gemini key: free from Google AI Studio."));
    s.press("Get a free key");
    assert!(matches!(&s.w.asked()[..], [Ask::Browse(page)] if page == "https://aistudio.google.com/apikey"));
    s.press("Save the key");
    assert!(s.w.says("Type or paste a key first.") && s.asked().is_empty());
    s.w.click("ai:video:key");
    s.w.hands.dispatch(Input::Query(&format!(" {KEY} ")));
    s.w.settled();
    assert!(s.w.hides(), "a soft keyboard is to learn nothing of it");
    s.nowhere(KEY);
    assert!(s.w.says(&"\u{2022}".repeat(KEY.len())), "and no space about it: {:?}", s.w.said());
    // Refused, in words that say it back: they are said without it, and nothing is kept.
    s.fake.has(|m| m.models = Some(Err(format!("The Gemini key was refused: {KEY}"))));
    s.press("Save the key");
    s.until("Not saved: The Gemini key was refused");
    s.nowhere(KEY);
    assert!(s.secrets.values().is_empty() && s.w.mentions("\u{2022}"), "it is still in the field to be mended");
    s.fake.has(|m| m.models = Some(Ok(vec!["gemini-9.9-flash".into()])));
    s.w.click("ai:video:key");
    s.w.key("enter");
    s.until("Saved: videos will be watched with gemini-9.9-flash.");
    assert_eq!(s.secrets.get("video:gemini").as_deref(), Some(KEY));
    assert!(!s.w.mentions("\u{2022}") && s.w.says("Saved. Type another to change it"));
    assert!(!s.w.hides() && s.w.mentions("Ai watches it with this key"));
    s.nowhere(KEY);
    s.press("Remove the key");
    assert!(s.w.says("Removed.") && s.secrets.get("video:gemini").is_none());
    assert_eq!(s.asked(), [format!("watches {KEY}"), format!("watches {KEY}")]);
}

/// A video needed a key: its box stands under the answer, with nothing else asked.
fn needs_a_key() -> Setup {
    let mut s = Setup::desk();
    s.to(BY_KEY, "OpenAI");
    s.write(2, KEY);
    s.fake.has(|m| m.models = Some(Ok(vec!["gemini-9.9-flash".into()])));
    s.opens();
    s.press("Start chatting");
    common::ai::show(&mut s.w, common::ai::long(2));
    assert!(!s.w.has("ai:video:key"));
    s.w.hands.app.with(|host: &mut Host, _| host.talk.video_key_asked.store(true, Ordering::Release));
    s.w.settled();
    s
}

#[test]
fn a_video_with_no_key_asks_for_one_under_the_answer_and_goes_once_one_works() {
    const OTHER: &str = "another-made-up-key";
    let mut s = needs_a_key();
    assert!(s.w.says("Watch videos with Gemini") && s.w.mentions("3. Ask again."), "{:?}", s.w.said());
    s.w.click("ai:video:key");
    s.w.hands.dispatch(Input::Query(&format!(" {OTHER} ")));
    s.w.settled();
    assert!(s.w.hides(), "a soft keyboard is to learn nothing of it");
    s.nowhere(OTHER);
    s.press("Show");
    s.nowhere(OTHER);
    s.press("Hide");
    s.fake.has(|m| m.models = Some(Err(format!("The Gemini key was refused: {OTHER}"))));
    s.w.click("ai:video:key");
    s.w.key("enter");
    s.until("Not saved: The Gemini key was refused");
    s.nowhere(OTHER);
    assert!(s.secrets.get("video:gemini").is_none() && s.w.has("ai:video:key"));
    s.fake.has(|m| m.models = Some(Ok(vec!["gemini-9.9-flash".into()])));
    s.press("Save the key");
    s.until("Gemini key saved. Ask again, and Ai will watch the video.");
    assert!(!s.w.has("ai:video:key") && !s.w.hides());
    assert_eq!(s.secrets.get("video:gemini").as_deref(), Some(OTHER));
    s.nowhere(OTHER);
}

#[test]
fn the_box_for_a_video_s_key_is_put_away_and_comes_back_when_one_is_needed_again() {
    let mut s = needs_a_key();
    s.w.click("ai:video:key");
    s.w.typed("half");
    s.press("Not now");
    assert!(!s.w.has("ai:video:key") && !s.w.hides());
    s.w.hands.app.with(|host: &mut Host, _| host.talk.video_key_asked.store(true, Ordering::Release));
    s.w.settled();
    s.w.click("ai:video:key");
    assert!(!s.w.mentions("\u{2022}"), "what was typed is gone with it");
    s.w.key("escape");
    assert!(s.w.has("ai:video:key") && !s.w.hides(), "Esc lets go of the field alone");
}

#[test]
fn a_key_a_soft_keyboard_writes_is_a_key_still() {
    let mut s = Setup::desk();
    s.to(BY_KEY, "OpenAI");
    s.w.click("ai:setup:field:2");
    s.w.hands.dispatch(Input::Query(KEY));
    s.w.settled();
    assert!(s.w.hides(), "nothing of it is learned, copied or told");
    s.nowhere(KEY);
}

#[test]
fn what_it_can_do_is_shown_once_it_is_connected_and_not_when_its_key_cannot_be_kept() {
    let ready = || {
        let mut s = Setup::desk();
        s.to(BY_KEY, "OpenAI");
        s.write(2, KEY);
        s.fake.has(|m| m.models = Some(Ok(vec!["paper-lamp-2".into()])));
        s.opens();
        s
    };
    let mut s = ready();
    s.press("What can you do?");
    assert!(s.w.has("ai:demo:skip") && s.w.hands.app.settings().ai.connection().is_some(), "{:?}", s.w.said());
    // One that works is not lost by a second whose key cannot be kept (B1012).
    let mut s = ready();
    s.press("Start chatting");
    let first = s.w.hands.app.settings().ai.clone();
    hands::set_up(&mut s.w.hands.app, true);
    s.w.settled();
    s.press(BY_KEY);
    s.press("OpenAI");
    s.write(2, "sk-made-up-another");
    s.press("Check the key");
    s.until("Ai is ready");
    // A folder with something in it stands where the keys go.
    let at = s.w.dir.path().join("data/secrets");
    std::fs::rename(&at, s.w.dir.path().join("aside")).expect("moved");
    std::fs::write(&at, b"in the way").expect("written");
    s.press("Start chatting");
    s.until("The key could not be kept: ");
    assert_eq!(s.w.hands.app.settings().ai, first);
    std::fs::remove_file(&at).expect("removed");
    std::fs::rename(s.w.dir.path().join("aside"), &at).expect("moved back");
    assert_eq!(s.secrets.get(&secret_name(&first.connection().expect("one").id)).as_deref(), Some(KEY));
    let mut s = ready();
    s.w.hands.app.with(|ai: &mut AiState, _| ai.reaches(Arc::new(Fake::default()), None));
    s.press("What can you do?");
    assert!(s.w.mentions("Nothing was saved: the app's data folder could not be used"), "{:?}", s.w.said());
    let (fake, keys) = (s.fake.clone(), s.secrets.clone());
    s.w.hands.app.with(|ai: &mut AiState, _| ai.reaches(Arc::new(fake), Some(keys)));
    s.press("Start chatting");
    assert!(s.w.has("ai:box") && !s.w.has("ai:demo:skip"), "nothing was waiting to be shown: {:?}", s.w.said());
}

#[test]
fn a_key_for_videos_is_not_kept_beside_ones_that_can_never_be_opened() {
    let gone = Arc::new(Mutex::new(false));
    let mut s = Setup::over(DESK, Some(Box::new(Lost(gone.clone()))));
    s.secrets.put("sync:made-up", "an old one").expect("kept");
    let root = s.w.hands.app.folder.clone().expect("a folder");
    let before = root.read("secrets/credentials.bin").expect("there");
    *gone.lock().expect("held") = true;
    s.fake.has(|m| m.models = Some(Ok(vec!["gemini-9.9-flash".into()])));
    hands::open_settings(&mut s.w.hands.app);
    s.w.settled();
    s.w.click("ai:video:key");
    s.w.hands.dispatch(Input::Query(KEY));
    s.press("Save the key");
    s.until("Not saved: the keys saved on this device can no longer be opened. Set up a connection");
    assert_eq!(root.read("secrets/credentials.bin").expect("there"), before, "nothing is written over");
    s.nowhere(KEY);
}

/// Ctrl with `key`, as a hand presses it.
fn ctrl(s: &mut Setup, key: &str) {
    s.w.hands.dispatch(Input::Key(key, true, false, false));
    s.w.settled();
}

#[test]
fn nothing_of_a_key_is_copied_or_cut_and_a_press_among_its_dots_is_at_that_letter() {
    let setup = || {
        let mut s = Setup::desk();
        s.to(BY_KEY, "OpenAI");
        (s, "ai:setup:field:2", "ai:setup:show")
    };
    let videos = || {
        let mut s = Setup::desk();
        hands::open_settings(&mut s.w.hands.app);
        s.w.settled();
        (s, "ai:video:key", "ai:video:show")
    };
    for first in [true, false] {
        let (mut s, field, show) = if first { setup() } else { videos() };
        s.w.asked();
        s.w.click(field);
        s.w.typed("lantern");
        s.w.settled();
        // Seven dots: a press at the left of the field is before the first, and one far past them after the last.
        let [left, top, right, foot] = s.w.hands.page.press_at(field).expect("the field");
        let middle = f32::midpoint(top, foot);
        let at = |s: &mut Setup, x: f32| {
            s.w.click_at((x, middle), neue_pages::desk::Button::Primary);
            s.w.settled();
            s.w.hands.shell.caret(&mut s.w.hands.app).expect("a caret").at
        };
        assert_eq!((at(&mut s, left + 1.0), at(&mut s, right - 1.0)), (0, 7), "{field}");
        let between = (1..60).map(|x| at(&mut s, left + x as f32)).collect::<Vec<_>>();
        assert!(between.is_sorted() && (0..=7).all(|n| between.contains(&n)), "each letter once: {between:?}");
        for key in ["c", "x"] {
            ctrl(&mut s, "a");
            ctrl(&mut s, key);
            assert!(s.w.asked().is_empty(), "{field}: {key} gives it out");
        }
        assert!(s.w.mentions("\u{2022}"), "nor is it cut: {:?}", s.w.said());
        // Seen as it is typed, it is still not given out, and its letters are where they are drawn.
        s.w.click(show);
        s.w.settled();
        assert_eq!(at(&mut s, right - 1.0), 7);
        ctrl(&mut s, "a");
        ctrl(&mut s, "c");
        assert!(s.w.asked().is_empty());
        s.nowhere("lantern");
    }
}

/// A connection as it was kept, of `provider`, with what is said of it.
fn saved(id: &str, provider: &str, label: &str, model: &str, base: Option<&str>) -> AiConnection {
    let one = common::ai::connection(id);
    let base_url = base.map(str::to_string);
    AiConnection { provider: provider.into(), label: label.into(), model: model.into(), base_url, ..one }
}

fn times(s: &Setup, words: &str) -> usize {
    s.w.said().iter().filter(|said| *said == words).count()
}

#[test]
fn a_step_begins_at_its_top_and_what_is_no_step_leaves_the_page_where_it_is() {
    let mut s = Setup::desk();
    // A step begins at its top, and what is no step leaves the page where it is.
    s.w.hands.app.scrolls.insert("scroll:setup".into(), 40.0);
    s.press(BY_KEY);
    assert!(!s.w.hands.app.scrolls.contains_key("scroll:setup"));
    s.press("OpenAI");
    s.w.hands.app.scrolls.insert("scroll:setup".into(), 40.0);
    s.press("Show");
    assert!(s.w.hands.app.scrolls.contains_key("scroll:setup"));
}

#[test]
fn a_command_copied_is_the_one_that_says_so_and_a_terminal_that_will_not_open_is_said() {
    let mut s = Setup::desk();
    s.to(PLAN, "Claude Code");
    s.until("Check again");
    assert!(s.w.says("/\u{2026}/claude") && !s.w.mentions("C:\\"), "a path as this system writes one");
    let ways = times(&s, "Copy");
    assert!(ways > 0 && times(&s, "Copied") == 0);
    s.press("Copy");
    assert_eq!((times(&s, "Copy"), times(&s, "Copied")), (ways - 1, 1));
    let said = "No terminal could be opened. Copy the command and run it in one.";
    s.press("Open a terminal");
    assert!(!s.w.says(said));
    s.fake.has(|m| m.no_terminal = true);
    s.press("Open a terminal");
    assert!(s.w.says(said));
    s.w.asked();
    s.press("Claude Code's own guide");
    assert!(matches!(&s.w.asked()[..], [Ask::Browse(page)] if page.starts_with("https://")));
}

/// The path is typed by the person: one a terminal would read as more than a path is handed to none.
#[test]
fn a_path_that_is_a_command_opens_no_terminal() {
    let mut s = Setup::desk();
    s.to(PLAN, "Claude Code");
    s.until("Check again");
    s.write(1, "/opt/$(lamp)/claude");
    s.fake.has(|m| m.program = Some("/opt/$(lamp)/claude".into()));
    s.w.key("enter");
    s.until("Found Claude Code");
    s.press("Next");
    s.until("Not signed in yet.");
    s.fake.has(|m| m.asked = Vec::new());
    s.press("Sign in");
    assert!(s.asked().is_empty() && s.w.says("No terminal could be opened. Copy the command and run it in one."));
}

#[test]
fn the_models_offered_are_the_ones_that_chat_and_one_is_recommended() {
    let mut s = Setup::desk();
    s.to(BY_KEY, "OpenAI");
    s.write(2, KEY);
    let models = ["paper-lamp-2", "gpt-5", "paper-lamp-3", "text-embedding-3-small"].map(String::from).to_vec();
    s.fake.has(|m| m.models = Some(Ok(models)));
    s.opens();
    s.press("Another model...");
    s.on("Choose a model");
    let offered = |s: &Setup| common::ai::called(&s.w, "ai:setup:model:").len();
    assert_eq!((offered(&s), times(&s, "Recommended")), (3, 1), "{:?}", s.w.said());
    assert!(s.w.mentions("How hard it thinks before answering."));
    // Anthropic's own list is offered whole, and the app's choice of it is recommended.
    s.press("Back");
    s.press("Back");
    s.press("Anthropic");
    let own = neue_core::ai::wire::anthropic_models::DEFAULT.to_string();
    s.fake.has(|m| m.models = Some(Ok(vec!["claude-paper-image".into(), own, "claude-paper-1".into()])));
    s.write(2, KEY);
    s.opens();
    s.press("Another model...");
    s.on("Choose a model");
    assert_eq!((offered(&s), times(&s, "Recommended")), (3, 1), "{:?}", s.w.said());
}

#[test]
fn a_key_kept_for_an_address_is_offered_as_it_is_typed_and_one_with_no_name_is_said_by_its_service() {
    let mut s = Setup::desk();
    let base = "https://lamps.example.com/v1";
    s.w.hands.app.update_settings(|set| {
        set.ai.connections = vec![
            saved("one", "compatible", "", "paper-lamp-2", Some(base)),
            saved("two", "openai", "", "", None),
            saved("three", "gone", "", "x", None),
        ];
        set.ai.active = Some("two".into());
    });
    for id in ["one", "two"] {
        s.secrets.put(&secret_name(id), KEY).expect("kept");
    }
    hands::set_up(&mut s.w.hands.app, false);
    s.w.settled();
    let label = neue_core::ai::providers::providers::COMPATIBLE.label;
    assert!(s.w.says(label) && s.w.says("OpenAI") && s.w.says("gone"), "{:?}", s.w.said());
    assert!(s.w.mentions("Default model \u{b7} OpenAI \u{b7} in use"), "{:?}", s.w.said());
    s.press("Add a connection");
    s.press(BY_KEY);
    s.press("OpenAI");
    s.until("The key saved with \u{201c}OpenAI\u{201d} is used.");
    s.press("Back");
    s.press(label);
    assert!(!s.w.mentions("is used. Paste another"));
    s.write(4, base);
    s.until(&format!("The key saved with \u{201c}{label}\u{201d} is used."));
    // The person's own, filled in at a press, is called by its address when it was given no name.
    let tag = s.w.said().iter().filter(|said| *said == base).count();
    assert_eq!(tag, 2, "the field and the one saved before: {:?}", s.w.said());
    s.w.click("ai:setup:mine:0");
    s.w.settled();
    s.until("The key saved with \u{201c}it\u{201d} is used.");
}

#[test]
fn a_connection_forgotten_ends_its_own_run_alone() {
    let (mut w, made) = common::ai::open((Form::Desk, (1920, 1600), 1.0));
    w.hands.app.update_settings(|set| set.ai.connections.push(common::ai::connection("two")));
    common::ai::send(&mut w, "Go");
    hands::forget(&mut w.hands.app, "two");
    assert_eq!(made.0.borrow().stops, 0, "it is another's");
    hands::forget(&mut w.hands.app, "one");
    assert_eq!(made.0.borrow().stops, 1);
}

#[test]
fn a_server_s_step_asks_for_a_key_only_where_one_may_be_wanted_and_shows_an_address_of_its_own() {
    let mut s = Setup::desk();
    hands::rename(&mut s.w.hands.app, "Mano");
    s.w.settled();
    s.to(LOCAL, "LM Studio");
    let own = neue_core::ai::providers::providers::LMSTUDIO.base_url.expect("an address");
    assert!(s.w.says(own) && !s.w.has("ai:setup:field:2"), "{:?}", s.w.said());
    s.fake.has(|m| m.models = Some(Ok(vec!["paper-lamp".into()])));
    s.press("Find it");
    s.until_on("Choose a model");
    assert!(s.w.mentions("Mano needs a model that can call tools") && !s.w.mentions("How hard it thinks before"));
    s.press("Back");
    s.press("Back");
    s.press("Another server");
    assert!(s.w.has("ai:setup:field:2"));
    // Put away while the key has the keys, they are the page's again.
    s.write(2, KEY);
    assert!(s.w.hides());
    s.press("Not now");
    hands::set_open(&mut s.w.hands.app, true);
    s.w.settled();
    assert!(!s.w.hides());
}

#[test]
fn the_picker_of_a_model_offers_what_the_provider_lists() {
    let mut s = Setup::desk();
    s.to(BY_KEY, "OpenAI");
    s.write(2, KEY);
    s.fake.has(|m| m.models = Some(Ok(vec!["gpt-5".into()])));
    s.opens();
    s.finishes();
    // Asked for with the connection's own key and at its provider's address, and what cannot talk is not offered.
    let listed = ["gpt-5", "paper-lamp-3", "text-embedding-3-small"].map(String::from).to_vec();
    s.fake.has(|m| {
        m.asked.clear();
        m.models = Some(Ok(listed));
    });
    hands::open_settings(&mut s.w.hands.app);
    s.until("Model \u{b7} OpenAI \u{b7} 2 offered");
    assert_eq!(s.asked(), [format!("models openai {KEY} https://api.openai.com/v1")]);
    s.nowhere(KEY);
    s.w.click("ai:quick:model");
    s.press("paper-lamp-3");
    let model = |s: &Setup| s.w.hands.app.settings().ai.connection().expect("one").model.clone();
    assert_eq!(model(&s), "paper-lamp-3");
    s.w.settled();
    assert_eq!(s.asked().len(), 1, "it is asked once for each connection shown");
    // Another connection chosen while it is open is asked in its turn, and the last one's are not offered on it.
    s.w.hands.app.update_settings(|own| {
        let mut other = own.ai.connections[0].clone();
        (other.id, other.provider, other.model) = ("other".into(), "openrouter".into(), "a-lamp".into());
        own.ai.connections.push(other);
    });
    let first = s.w.hands.app.settings().ai.connections[0].id.clone();
    s.fake.has(|m| m.models = Some(Err("nobody there".into())));
    hands::use_connection(&mut s.w.hands.app, "other");
    s.until("Model \u{b7} OpenRouter");
    while s.asked().len() < 2 {
        s.w.settled();
    }
    assert_eq!(s.asked().len(), 2, "{:?}", s.asked());
    s.until("Model \u{b7} OpenRouter");
    assert!(!s.w.mentions("2 offered") && !s.w.has("ai:quick:model"), "{:?}", s.w.said());
    hands::use_connection(&mut s.w.hands.app, &first);
    s.w.key("escape");
    // One that cannot be read leaves what the app knows, and says nothing of the key.
    s.fake.has(|m| m.models = Some(Err(format!("no: {KEY}"))));
    hands::open_settings(&mut s.w.hands.app);
    let presets = neue_core::ai::providers::providers::by_id(Some("openai")).expect("it").preset_models.len();
    let words = if presets > 0 {
        format!("Model \u{b7} OpenAI \u{b7} {presets} offered")
    } else {
        "Model \u{b7} OpenAI".into()
    };
    s.until(&words);
    s.nowhere(KEY);
    // A key is never sent in the clear because a dialog was opened.
    s.w.key("escape");
    s.fake.has(|m| m.asked.clear());
    s.w.hands.app.update_settings(|own| own.ai.connections[0].base_url = Some("http://lamps.example.com/v1".into()));
    hands::open_settings(&mut s.w.hands.app);
    s.w.settled();
    assert!(s.asked().is_empty() && !s.w.mentions("asking OpenAI"));
}

#[test]
fn a_key_is_pasted_with_ctrl_v_in_every_field_that_takes_one_as_dots_and_with_no_space_about_it() {
    let dots = "\u{2022}".repeat(KEY.len());
    let mut s = Setup::desk();
    s.to(BY_KEY, "OpenAI");
    s.w.click("ai:setup:field:2");
    s.paste(&format!("  {KEY}\n"));
    assert!(s.w.says(&dots), "{:?}", s.w.said());
    s.nowhere(KEY);
    s.fake.has(|m| m.models = Some(Ok(vec!["paper-lamp-2".into()])));
    s.opens();
    assert_eq!(s.asked().last().expect("asked").split(' ').nth(2), Some(KEY));
    let mut s = Setup::desk();
    hands::open_settings(&mut s.w.hands.app);
    s.w.settled();
    s.w.click("ai:video:key");
    s.paste(&format!("{KEY}\n"));
    assert!(s.w.says(&dots), "{:?}", s.w.said());
    s.nowhere(KEY);
    s.press("Save the key");
    s.until("Not saved");
    assert_eq!(s.asked(), [format!("watches {KEY}")]);
}

#[test]
fn only_the_key_for_videos_that_was_tried_is_ever_kept() {
    let trying = || {
        let mut s = Setup::desk();
        hands::open_settings(&mut s.w.hands.app);
        s.w.settled();
        s.fake.has(|m| (m.models, m.holds) = (Some(Ok(vec!["gemini-9.9-flash".into()])), true));
        s.w.click("ai:video:key");
        s.w.hands.dispatch(Input::Query(KEY));
        s.w.settled();
        s.press("Save the key");
        assert!(s.w.says("Trying"));
        s.is_asked();
        s
    };
    let mut s = trying();
    s.w.click("ai:video:key");
    s.w.hands.dispatch(Input::Query("another-never-tried"));
    s.w.settled();
    assert!(s.w.says("Save the key"), "nothing is being tried any more: {:?}", s.w.said());
    s.after_all();
    assert_eq!((s.secrets.get("video:gemini"), s.w.mentions("Saved: ")), (None, false));
    s.press("Save the key");
    s.until("Saved: ");
    assert_eq!(s.secrets.get("video:gemini").as_deref(), Some("another-never-tried"));
    // One removed while another is tried is not put back by it.
    s.w.click("ai:video:key");
    s.w.hands.dispatch(Input::Query(KEY));
    s.fake.has(|m| m.holds = true);
    s.press("Save the key");
    s.is_asked();
    s.press("Remove the key");
    s.after_all();
    assert_eq!(s.secrets.get("video:gemini"), None);
    // Left alone, it is kept.
    let mut s = trying();
    s.after_all();
    s.until("Saved: ");
    assert_eq!(s.secrets.get("video:gemini").as_deref(), Some(KEY));
}

#[test]
fn what_a_check_finds_is_of_what_stood_in_the_fields_as_it_was_asked() {
    let trying = || {
        let mut s = Setup::desk();
        s.to(BY_KEY, neue_core::ai::providers::providers::COMPATIBLE.label);
        s.press("DeepSeek");
        s.write(2, KEY);
        s.fake.has(|m| (m.models, m.holds) = (Some(Ok(vec!["paper-lamp-2".into()])), true));
        s.press("Check the key");
        s.is_asked();
        s
    };
    // The key changed, the address changed, another service pressed, and the step left: none goes on by itself.
    let changes: [fn(&mut Setup); 4] = [
        |s| s.w.typed("-and-more"),
        |s| s.write(4, "/more"),
        |s| s.press("Groq"),
        |s| {
            s.w.click("ai:setup:step:0");
            s.w.settled();
        },
    ];
    for (at, change) in changes.into_iter().enumerate() {
        let mut s = trying();
        if at == 0 {
            s.w.click("ai:setup:field:2");
        }
        change(&mut s);
        let was = s.w.said();
        s.after_all();
        assert_eq!(s.w.said(), was, "{at}: nothing came of it");
        assert!(!s.w.says("Choose a model"), "{at}");
    }
    let mut s = trying();
    s.after_all();
    s.until_on("Choose a model");
}

#[test]
fn a_key_given_for_one_host_is_let_go_and_said_when_the_address_is_another_s() {
    let given = |tried: bool| {
        let mut s = Setup::desk();
        s.to(BY_KEY, neue_core::ai::providers::providers::COMPATIBLE.label);
        s.press("DeepSeek");
        s.write(2, KEY);
        s.fake.has(|m| m.models = Some(Ok(vec!["paper-lamp-2".into()])));
        if tried {
            s.press("Check the key");
            s.until_on("Choose a model");
            s.press("Back");
        }
        s
    };
    for tried in [false, true] {
        let mut s = given(tried);
        let before = s.asked().len();
        // Another path of the same host is the same service.
        s.write(4, "/beta");
        assert!(s.w.why_not("ai:setup:check").is_none(), "{:?}", s.w.said());
        s.press("Groq");
        let said = "The key given was for api.deepseek.com, so it is not sent to api.groq.com. Paste the one for \
                    api.groq.com.";
        assert!(s.w.says(said), "{:?}", s.w.said());
        assert!(!s.w.mentions("\u{2022}") && !s.w.mentions("in hand"));
        assert_eq!(s.w.why_not("ai:setup:check").as_deref(), Some("Paste the key first"));
        assert_eq!(s.asked().len(), before);
    }
    // Typed by hand, it is the same.
    let by_hand = |s: &mut Setup, address: &str| {
        s.w.click("ai:setup:field:4");
        s.w.hands.dispatch(Input::Query(address));
        s.w.settled();
    };
    for tried in [false, true] {
        let mut s = given(tried);
        by_hand(&mut s, "https://lamps.example.com/v1");
        assert!(s.w.mentions("so it is not sent to lamps.example.com") && !s.w.mentions("in hand"), "{:?}", s.w.said());
    }
    // A key given before any address was there waits for the one typed, letter by letter.
    let mut s = Setup::desk();
    s.to(BY_KEY, neue_core::ai::providers::providers::COMPATIBLE.label);
    s.write(2, KEY);
    s.write(4, "https://lamps.example.com/v1");
    assert!(s.w.why_not("ai:setup:check").is_none(), "{:?}", s.w.said());
    // Sent there, it is that one's; and so it is once another is pressed.
    s.fake.has(|m| m.models = Some(Err("not now".into())));
    s.press("Check the key");
    s.until("could not be reached");
    by_hand(&mut s, "https://heron.example.com/v1");
    assert!(s.w.mentions("was for lamps.example.com") && s.w.why_not("ai:setup:check").is_some());
    by_hand(&mut s, "");
    s.write(2, KEY);
    s.write(4, "https://lamps.example.com/v1");
    s.press("DeepSeek");
    assert!(s.w.mentions("was for lamps.example.com") && s.w.why_not("ai:setup:check").is_some());
}

#[test]
fn a_key_saved_with_one_service_is_never_used_for_another_of_the_person_s_own() {
    let mut s = Setup::desk();
    s.w.hands.app.update_settings(|set| {
        set.ai.connections = vec![
            saved("one", "compatible", "One", "a", Some("https://one.example.com/v1")),
            saved("two", "compatible", "Two", "b", Some("https://two.example.com/v1")),
        ];
    });
    s.secrets.put(&secret_name("one"), KEY).expect("kept");
    hands::set_up(&mut s.w.hands.app, true);
    s.w.settled();
    s.press(BY_KEY);
    s.press(neue_core::ai::providers::providers::COMPATIBLE.label);
    s.press("One");
    s.until("The key saved with \u{201c}One\u{201d} is used.");
    s.press("Two");
    assert!(!s.w.mentions("is used."), "{:?}", s.w.said());
    assert_eq!(s.w.why_not("ai:setup:check").as_deref(), Some("Paste the key first"));
}

#[test]
fn a_key_shown_is_dots_again_once_its_step_is_left() {
    let mut s = Setup::desk();
    s.to(BY_KEY, "OpenAI");
    s.write(2, KEY);
    // The pool's own Hide is there too.
    let hides = times(&s, "Hide");
    s.press("Show");
    assert_eq!(times(&s, "Hide"), hides + 1);
    s.fake.has(|m| m.models = Some(Ok(vec!["paper-lamp-2".into()])));
    s.opens();
    s.press("Back");
    s.write(2, KEY);
    assert_eq!(times(&s, "Hide"), hides);
    assert!(s.w.says("Show") && s.w.says(&"\u{2022}".repeat(KEY.len())), "{:?}", s.w.said());
    // A server found with nothing on it stays on its step, and its key is in hand and shown no more.
    let mut s = Setup::desk();
    s.to(LOCAL, neue_core::ai::providers::providers::by_id(Some("custom")).expect("there").label);
    s.write(4, "http://localhost:8000/v1");
    s.write(2, KEY);
    s.press("Show");
    assert_eq!(times(&s, "Hide"), hides + 1);
    s.fake.has(|m| m.models = Some(Ok(Vec::new())));
    s.w.click("ai:setup:check");
    s.until("The server is there, and has no model yet.");
    assert_eq!(times(&s, "Hide"), hides);
}

#[test]
fn a_service_set_up_again_keeps_the_limit_and_the_advisor_its_connection_had_and_deleting_is_asked() {
    let mut s = Setup::desk();
    let limit = TierCeiling { write: "ask".into(), outward: "off".into(), destructive: "off".into() };
    s.w.hands.app.update_settings(|set| {
        let one = saved("one", "openai", "OpenAI", "paper-lamp-2", None);
        set.ai.connections = vec![AiConnection { ceiling: limit.clone(), advisor: "a-lamp".into(), ..one }];
        set.ai.active = Some("one".into());
    });
    hands::set_up(&mut s.w.hands.app, true);
    s.w.settled();
    s.press(BY_KEY);
    s.press("OpenAI");
    s.write(2, KEY);
    s.fake.has(|m| m.models = Some(Ok(vec!["paper-lamp-2".into()])));
    s.opens();
    s.finishes();
    let ai = &s.w.hands.app.settings().ai;
    assert_eq!(ai.connections.len(), 1);
    assert_eq!((&ai.connections[0].ceiling, ai.connections[0].advisor.as_str()), (&limit, "a-lamp"));
    assert!(!ai.always_allow, "it was not asked for");
}

#[test]
fn the_models_of_the_connection_before_are_not_offered_for_the_one_chosen_after() {
    let mut s = Setup::desk();
    s.w.hands.app.update_settings(|set| {
        let at = |id: &str| Some(format!("https://{id}.example.com/v1"));
        set.ai.connections = vec![
            saved("one", "compatible", "One", "lantern-1", at("one").as_deref()),
            saved("two", "compatible", "Two", "kettle-1", at("two").as_deref()),
        ];
        set.ai.active = Some("one".into());
    });
    s.fake.has(|m| m.models = Some(Ok(vec!["lantern-1".into(), "lantern-2".into()])));
    hands::open_settings(&mut s.w.hands.app);
    s.until("2 offered");
    s.w.click("ai:quick:model");
    assert!(s.w.menu().iter().any(|row| row == "lantern-2"), "{:?}", s.w.menu());
    s.w.key("escape");
    // The other's own list is slow to come, and then does not.
    s.fake.has(|m| (m.models, m.holds) = (Some(Err("nobody there".into())), true));
    s.w.hands.app.update_settings(|set| set.ai.active = Some("two".into()));
    s.w.settled();
    s.is_asked();
    for _ in 0..2 {
        assert!(!s.w.mentions("2 offered") && !s.w.mentions("lantern-2"), "{:?}", s.w.said());
        if s.w.has("ai:quick:model") {
            s.w.click("ai:quick:model");
            assert!(!s.w.menu().iter().any(|row| row.starts_with("lantern")), "{:?}", s.w.menu());
            s.w.key("escape");
        }
        s.after_all();
    }
    let asked = s.asked();
    assert!(asked.last().is_some_and(|last| last.ends_with("https://two.example.com/v1")), "{asked:?}");
}

/// From a phone, each way the computer does not answer says what it is and what to do, and none a code (B1823).
#[test]
fn on_a_phone_each_failure_of_the_computer_says_what_it_is() {
    let mut s = Setup::over(PHONE, None);
    s.fake.has(|m| m.device = true);
    s.w.hands.app.android = true;
    s.w.settled();
    s.press(LOCAL);
    s.press("Ollama");
    // Typed letter by letter, a sentence keeps its spaces; that it holds no address of the home is said once it is asked for.
    s.w.click("ai:setup:field:4");
    for letter in "it is 8.8.8.8".chars() {
        s.w.typed(&letter.to_string());
    }
    s.w.settled();
    assert!(s.w.says("it is 8.8.8.8") && !s.w.mentions("Plain http"), "{:?}", s.w.said());
    s.press("Find it");
    s.until("That is no address on your own Wi-Fi. It looks like 192.168.1.20.");
    assert!(s.asked().is_empty(), "nobody was asked");
    s.w.click("ai:setup:field:4");
    for _ in 0..30 {
        s.w.key("backspace");
    }
    s.w.typed("192.168.1.20");
    s.w.settled();
    for (fails, said) in [
        ("Connection refused", "That computer is there, but Ollama is not open to other devices yet, or not running."),
        ("No route to host", "Nothing answers at 192.168.1.20. Is the computer awake"),
        ("192.168.1.20 timed out", "192.168.1.20 gives no answer. If the computer is awake, its firewall"),
    ] {
        s.fake.has(|m| m.models = Some(Err(fails.into())));
        s.press("Find it");
        s.until(said);
        assert!(s.w.says("If it is not found"), "{fails}: {:?}", s.w.said());
    }
    s.fake.has(|m| m.models = Some(Ok(Vec::new())));
    s.press("Find it");
    s.until("Ollama is there, and has no model yet. Ask for the line that begins");
    assert!(!s.w.says("If it is not found"), "it was found");
}

/// A model that did not answer has not "answered, and did not use the tool" (B1822).
#[test]
fn trying_a_tool_says_why_nobody_answered() {
    let mut s = Setup::desk();
    s.fake.has(|m| m.models = Some(Ok(vec!["paper-lamp".into()])));
    s.to(LOCAL, "LM Studio");
    s.press("Find it");
    s.until_on("Choose a model");
    for (status, fails, said) in [
        (Some(404), "HTTP 404: No models loaded.", "LM Studio has no model loaded. Load paper-lamp on this computer"),
        (Some(500), "HTTP 500: the lamp fell over", "LM Studio answered with an error: the lamp fell over"),
        (None, "Connection refused", "LM Studio does not answer on this computer. Open it, then try again."),
    ] {
        s.fake.has(|m| (m.status, m.fails) = (status, Some(fails.into())));
        s.press("Try tool use");
        s.until(said);
        assert!(!s.w.mentions("did not use the tool") && !s.w.mentions("HTTP"), "{:?}", s.w.said());
    }
    // A service one pays for is tried in the same place.
    let mut s = Setup::desk();
    s.fake.has(|m| m.models = Some(Ok(vec!["deepseek-chat".into()])));
    s.to(BY_KEY, neue_core::ai::providers::providers::COMPATIBLE.label);
    s.press("DeepSeek");
    s.write(2, KEY);
    s.press("Check the key");
    s.until_on("Choose a model");
    s.fake.has(|m| (m.status, m.fails) = (Some(402), Some(format!("no credit for {KEY}"))));
    s.press("Try tool use");
    s.until("did not answer as deepseek-chat, so it was not tried.");
    assert!(s.w.mentions("What came back: no credit for") && !s.w.mentions(KEY), "{:?}", s.w.said());
}

/// A computer's address at home changes by itself: it is asked for anew under the failure, and the same connection goes on (LATER 96).
#[test]
fn a_computer_that_moved_is_asked_for_its_address_and_stays_one_connection() {
    let mut s = Setup::over(PHONE, None);
    s.fake.has(|m| (m.device, m.models) = (true, Some(Err("No route to host".into()))));
    s.w.hands.app.android = true;
    s.w.settled();
    s.press("Not now");
    let base = "http://192.168.1.20:11434/v1";
    s.w.hands.app.update_settings(|set| {
        set.ai.connections = vec![
            AiConnection { base_url: Some(base.into()), ..saved("home", "ollama", "Ollama", "paper-lamp", None) },
            saved("other", "openai", "OpenAI", "a-lamp", None),
        ];
        set.ai.active = Some("home".into());
    });
    let failed = "Nothing answers at 192.168.1.20. Is the computer awake, and is that still its address? It can change from one day to \
                  the next.";
    let put = |s: &mut Setup, message: &str| {
        let problem = Some(Problem { message: message.into(), auth: false });
        let mut talk = common::ai::long(1);
        talk.connection = Some("home".into());
        talk.turns.push(ChatTurn::user("Which hand is best?", None, neue_pages::library::now() + 60_000, Vec::new()));
        s.w.hands.app.with(|ai: &mut AiState, _| {
            ai.show(Some(talk));
            ai.stand(Standing { problem, ..Standing::default() });
        });
        hands::set_open(&mut s.w.hands.app, true);
        s.w.settled();
    };
    put(&mut s, "The answer broke off.");
    assert!(!s.w.has("ai:address"), "only where nobody was reached");
    put(&mut s, failed);
    s.press("Change the address");
    assert!(s.w.says("Ask for its address") && s.w.says(base) && !s.w.mentions("Step "), "{:?}", s.w.said());
    s.press("Find it");
    s.until("Nothing answers at 192.168.1.20.");
    s.w.click("ai:setup:field:4");
    s.w.typed("192.168.1.31");
    s.fake.has(|m| m.models = Some(Ok(vec!["another".into(), "paper-lamp".into()])));
    s.press("Find it");
    s.until("Ollama is there again, at 192.168.1.31.");
    assert!(s.w.has("ai:ask-again") && !s.w.has("ai:address"), "{:?}", s.w.said());
    let now = s.w.hands.app.settings().ai.clone();
    assert_eq!(now.connections.len(), 2);
    let home = now.connection().expect("the same");
    assert_eq!((home.id.as_str(), home.base_url.as_deref()), ("home", Some("http://192.168.1.31:11434/v1")));
    // Without its model another is chosen, for the same connection; and left half-way nothing is changed.
    put(&mut s, &failed.replace(".20", ".31"));
    s.press("Change the address");
    s.press("Back");
    assert!(s.w.has("ai:address"), "{:?}", s.w.said());
    s.press("Change the address");
    s.fake.has(|m| m.models = Some(Ok(vec!["another".into()])));
    s.press("Find it");
    s.until("paper-lamp is not there any more. Choose another.");
    s.press("Next");
    s.finishes();
    let now = s.w.hands.app.settings().ai.clone();
    assert_eq!(now.connections.len(), 2, "never a second one of it");
    assert_eq!(
        (now.connection().expect("it").id.as_str(), now.connection().expect("it").model.as_str()),
        ("home", "another")
    );
}

/// A plan's program goes by a key as readily as by a plan, and then each question is paid for: it was called the plan's (B1834).
#[test]
fn a_plan_s_program_that_goes_by_a_key_says_that_questions_are_paid_for() {
    for (account, signed, costs) in [
        (
            r#","authMethod":"api_key","apiKeySource":"ANTHROPIC_API_KEY""#,
            "signed in with a key, not with your plan",
            "Each question is paid for",
        ),
        ("", "Signed in.", "does not say whether it goes by your plan or by a key"),
    ] {
        let mut s = Setup::desk();
        s.fake.has(|m| (m.program, m.signed_in, m.account) = (Some("/opt/claude".into()), true, account.into()));
        s.to(PLAN, "Claude Code");
        s.until("Found Claude Code");
        s.press("Next");
        s.until(signed);
        s.press("Next");
        assert!(s.w.mentions(costs) && !s.w.mentions("Nothing more than your plan."), "{:?}", s.w.said());
    }
    // Somebody else's plan is one press from one's own, and who it is now is asked again.
    let mut s = Setup::desk();
    let whose = |who: &str| format!(r#","authMethod":"claude.ai","email":"{who}@example.com""#);
    s.fake.has(|m| (m.program, m.signed_in, m.account) = (Some("/opt/claude".into()), true, whose("sam")));
    s.to(PLAN, "Claude Code");
    s.until("Found Claude Code");
    s.press("Next");
    s.until("Signed in as sam@example.com.");
    s.press("Another account");
    assert!(s.asked().last().expect("asked").starts_with("terminal ") && !s.w.mentions("sam@example.com"));
    s.fake.has(|m| m.account = whose("robin"));
    s.press("Check again");
    s.until("Signed in as robin@example.com.");
}
