//! A voice of the tests' own, in the platform's place: it hears what it is told it hears, and keeps what it is asked for.

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::ai::voice::voice_model::VoiceModel;
use neue_pages::pages::duel::voice::{Heard, Speech};

use super::table::Table;

/// What was asked of the voice, and what it has to tell.
#[derive(Default)]
pub struct Told {
    pub deaf: bool,
    pub dumb: bool,
    /// The listening it was last asked for, and the words it was told are likely.
    pub turn: u64,
    pub hints: String,
    pub listens: usize,
    pub stops: usize,
    pub forgets: usize,
    pub hushes: usize,
    pub said: Vec<(String, f32)>,
    /// Whether it says something still, or anybody listens.
    pub taken: bool,
    pub tells: Vec<(u64, Heard)>,
    /// How often it was asked what it has to tell.
    pub asked: usize,
}

struct Voice(Rc<RefCell<Told>>);

impl Speech for Voice {
    fn hears(&self) -> bool {
        !self.0.borrow().deaf
    }

    fn speaks(&self) -> bool {
        !self.0.borrow().dumb
    }

    fn listen(&mut self, turn: u64, hints: &str, _: VoiceModel) {
        let mut told = self.0.borrow_mut();
        (told.turn, told.hints) = (turn, hints.to_string());
        told.listens += 1;
    }

    fn stop(&mut self) {
        self.0.borrow_mut().stops += 1;
    }

    fn forget(&mut self) {
        self.0.borrow_mut().forgets += 1;
    }

    fn told(&mut self) -> Vec<(u64, Heard)> {
        let mut told = self.0.borrow_mut();
        told.asked += 1;
        std::mem::take(&mut told.tells)
    }

    fn say(&mut self, words: &str, rate: f32) {
        self.0.borrow_mut().said.push((words.to_string(), rate));
    }

    fn hush(&mut self) {
        self.0.borrow_mut().hushes += 1;
    }

    fn taken(&mut self) -> bool {
        self.0.borrow().taken
    }
}

/// The test's end of it.
#[derive(Clone, Default)]
pub struct Ear(Rc<RefCell<Told>>);

impl Ear {
    /// A voice given to a table.
    pub fn given(t: &mut Table) -> Self {
        let ear = Ear::default();
        let voice = Voice(ear.0.clone());
        t.duels(|d, _| d.voice.given(Box::new(voice)));
        ear
    }

    pub fn told(&self) -> std::cell::RefMut<'_, Told> {
        self.0.borrow_mut()
    }

    /// Told of the listening asked for last, and heard by the page.
    pub fn tells(&self, t: &mut Table, heard: Heard) {
        let turn = self.told().turn;
        self.tells_of(t, turn, heard);
    }

    pub fn tells_of(&self, t: &mut Table, turn: u64, heard: Heard) {
        self.told().tells.push((turn, heard));
        t.pass(100);
    }

    /// Something said from the keyboard, start to end: M held, let go of, and the words come.
    pub fn says(&self, t: &mut Table, words: &str) {
        t.key("m");
        self.tells(t, Heard::Words(words.into()));
    }

    /// What was said aloud since this was last asked.
    pub fn aloud(&self) -> Vec<String> {
        std::mem::take(&mut self.told().said).into_iter().map(|(words, _)| words).collect()
    }
}
