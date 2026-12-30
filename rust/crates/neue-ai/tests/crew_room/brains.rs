//! A deck's brain as the app would read it, from a room's own files, for the tests of Sleep and of Heavy Swarm.

use std::sync::{Arc, Mutex};

use neue_ai::remote::Files;
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::sleep::batches::Batches;
use neue_ai::sleep::deep::Answers;
use neue_ai::sleep::{Brain, Home, Learning};
use neue_core::ai::brain::brain_checks::{self, BrainCheck};
use neue_core::ai::brain::brain_items::{self, Known};
use neue_core::ai::brain::sleep::sleep::BrainView;
use neue_core::ai::evidence::ledger;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::playbook::playbook::{self, Play, Playbook};
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;

use super::{held, used};

/// What the app knows of a deck's brain, from the room's own files.
pub struct Brains {
    pub files: AiFiles,
    pub learning: Mutex<Option<Learning>>,
    /// Who answers for batches, and what was asked of them.
    pub batches: Mutex<Option<Arc<Made>>>,
    pub measured: Mutex<Vec<String>>,
    pub awake: Mutex<Vec<bool>>,
    /// Whether the app has yet to read its cards.
    pub no_cards: Mutex<bool>,
    /// While it is held, a brain is not read.
    pub gate: Mutex<()>,
    /// What another hand does as a playbook is about to be saved, the last of them first.
    pub meanwhile: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
    /// The same, once a brain was read.
    pub once_read: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Home for Brains {
    fn brain(&self, deck: &str) -> Option<Brain> {
        let _gate = held(&self.gate);
        let book = playbook::read(self.files.read(&playbook::path(deck)).as_deref(), deck)?;
        let guide = self.files.read(&ai_memory::path(MemoryKind::Guide, Some(deck)));
        let items = |v: &BrainView| {
            let known = Known { prints: &[], checks: &v.checks, ai_scripts: &|_| Vec::new(), inert: &|_| false };
            let mut out = brain_items::of(&v.book, &known);
            out.extend(brain_items::guide(&v.guide, &v.ledger));
            out
        };
        let brain = Brain {
            book,
            guide: guide.map_or_else(Vec::new, |text| ai_memory::parse(&text).entries),
            ledger: ledger::read(self.files.read(&ledger::path(deck)).as_deref()),
            checks: brain_checks::read(self.files.read(&brain_checks::path(deck)).as_deref()),
            items: Box::new(items),
        };
        if let Some(meanwhile) = held(&self.once_read).take() {
            meanwhile();
        }
        Some(brain)
    }

    fn open_print(&self, _: &str) -> String {
        String::new()
    }

    fn measure(&self, _: &str, stale: &[Play]) -> Vec<BrainCheck> {
        held(&self.measured).extend(stale.iter().map(|p| p.id.clone()));
        Vec::new()
    }

    fn has_cards(&self) -> bool {
        !*held(&self.no_cards)
    }

    fn learning(&self, _: &str) -> Option<Learning> {
        *held(&self.learning)
    }

    fn save(&self, was: &Playbook, book: &Playbook) -> Result<bool, String> {
        let meanwhile = held(&self.meanwhile).pop();
        if let Some(meanwhile) = meanwhile {
            meanwhile();
        }
        let path = playbook::path(&book.deck_id);
        if playbook::read(self.files.read(&path).as_deref(), &book.deck_id).as_ref() != Some(was) {
            return Ok(false);
        }
        let text = playbook::write(book).map_err(|why| why.what)?;
        self.files.write(&path, Some(&text)).map(|()| true)
    }

    fn batches(&self, _: &AiConnection, _: &Stop) -> Option<Box<dyn Batches>> {
        held(&self.batches).clone().map(|made| Box::new(Asks(made)) as Box<dyn Batches>)
    }

    fn awake(&self, on: Option<(&str, &str)>) {
        held(&self.awake).push(on.is_some());
    }
}

impl Brains {
    /// Over a room's folder.
    pub fn new(root: &neue_profile::DataRoot) -> Arc<Self> {
        Arc::new(Self {
            files: AiFiles::new(root.clone()),
            learning: Mutex::default(),
            batches: Mutex::default(),
            measured: Mutex::default(),
            awake: Mutex::default(),
            no_cards: Mutex::default(),
            gate: Mutex::default(),
            once_read: Mutex::default(),
            meanwhile: Mutex::default(),
        })
    }

    /// `deck`'s playbook kept, and its text.
    pub fn book(&self, deck: &str, entries: Vec<Play>) -> String {
        let text = playbook::write(&Playbook { entries, next: 40, ..Playbook::new(deck) }).expect("written");
        self.files.write(&playbook::path(deck), Some(&text)).expect("kept");
        text
    }

    pub fn read(&self, deck: &str) -> Playbook {
        playbook::read(self.files.read(&playbook::path(deck)).as_deref(), deck).expect("a playbook")
    }
}

/// Batches made up: what was asked, and whether it has ended.
#[derive(Default)]
pub struct Made {
    pub asked: Mutex<Vec<(String, String)>>,
    pub ended: Mutex<bool>,
}

struct Asks(Arc<Made>);

impl Batches for Asks {
    fn create(&self, _: &str, _: &str, asks: &[(String, String)]) -> Result<String, String> {
        *held(&self.0.asked) = asks.to_vec();
        Ok("batch-1".to_string())
    }

    fn ended(&self, id: &str) -> Result<bool, String> {
        Ok(*held(&self.0.ended) && id == "batch-1")
    }

    /// Two errored: one is answered when it is asked again, one is not.
    fn results(&self, _: &str) -> Result<Answers, String> {
        let asked = held(&self.0.asked);
        let one = |(i, (key, message)): (usize, &(String, String))| {
            let said = (i != 0 && i != 4).then(|| told(message)).flatten();
            let spent = if said.is_some() { used(100, 10, None) } else { used(0, 0, None) };
            (key.clone(), (said, spent))
        };
        Ok(asked.iter().enumerate().map(one).collect())
    }
}

/// Answers only from the message it is given: the entry for the question's situation, and its card.
pub fn told(message: &str) -> Option<String> {
    let (_, found) = message.split_once("brain_search for the question returned:")?;
    let (_, question) = message.split_once("The question: ")?;
    let situation = question.split_once('\u{201c}')?.1.split_once('\u{201d}')?.0;
    let block = found.split("\n\n").find(|b| b.lines().any(|l| l.trim_ascii().ends_with(situation)));
    let card = block.and_then(|b| b.split_once("use Card ")).map(|(_, after)| {
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        format!("Card {digits}")
    });
    Some(format!("ANSWER: {}", card.unwrap_or_else(|| "unknown".to_string())))
}
