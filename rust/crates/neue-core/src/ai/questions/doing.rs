//! What the answers given on this device do ([`Deed`](super::tray::Deed)), kept by the device itself: `ai/run/questions.json`, which is in no sync and
//! no backup. **The tray's file sets nothing going**: a yes is carried out where it was pressed, or by the desk that checked a phone's signature,
//! and only by what stands here.

use crate::ai::questions::tray::{NO, Question, YES};
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// The file under `<data>/ai/`.
pub const PATH: &str = "run/questions.json";

/// It is to be done.
pub const DUE: &str = "due";
/// It was done.
pub const DONE: &str = "done";
/// It could not be done.
pub const FAILED: &str = "failed";
/// It is to be undone: the person took the yes back.
pub const BACK: &str = "back";
/// It could not be undone, and stands.
pub const STUCK: &str = "stuck";

kotlinx_class! {
    /// One yes this device took.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Taken {
        /// The deck of its tray.
        "deck" => pub deck: String,
        /// The question.
        "id" => pub id: String,
        /// When the yes was given, which tells it from another to the same question.
        "at" => pub at: i64,
        /// What was shown.
        "to" => pub to: String,
        /// [`DUE`] and the others.
        "stands" => pub stands: String,
        /// What it made or changed, each as its store names it.
        "made" => pub made: Vec<String> = Vec::new(),
        /// Why it could not be done, or undone.
        "why" => pub why: String = String::new(),
    }
}

kotlinx_class! {
    /// One no this device took, to a change that stands until the person has spoken.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Refused {
        /// The deck of its tray.
        "deck" => pub deck: String,
        /// The question.
        "id" => pub id: String,
        /// When the no was given, which tells it from another to the same question.
        "at" => pub at: i64,
    }
}

kotlinx_class! {
    /// Every yes this device took and has not undone, and every no that it has not carried out.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Doing {
        /// The oldest first.
        "taken" => pub taken: Vec<Taken> = Vec::new(),
        /// The same of the noes.
        "refused" => pub refused: Vec<Refused> = Vec::new(),
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// None where it says nothing this version can read.
#[must_use]
pub fn read(text: &str) -> Option<Doing> {
    kotlinx::decode(text, &JSON).ok()
}

/// As it is written.
///
/// # Errors
///
/// Never, for what these classes hold.
pub fn encode(doing: &Doing) -> Result<String, Failure> {
    kotlinx::encode(doing, &JSON)
}

/// Whose it is.
fn is(t: &Taken, deck: &str, id: &str) -> bool {
    t.deck == deck && t.id == id
}

impl Doing {
    /// What this device took of the question `id` of `deck`.
    #[must_use]
    pub fn of(&self, deck: &str, id: &str) -> Option<&Taken> {
        self.taken.iter().find(|t| is(t, deck, id))
    }

    /// The person said no to `q` here, to a change that stands already: it is to be taken out, and that is known here until it was ([`Self::carried`]). The
    /// same where no no of theirs stands.
    #[must_use]
    pub fn refused(&self, deck: &str, q: &Question) -> Self {
        let Some(no) = q.answer().filter(|a| a.kind == NO && q.does.is_some()) else { return self.clone() };
        let mut next = self.carried(deck, &q.id);
        next.refused.push(Refused { deck: deck.to_string(), id: q.id.clone(), at: no.at });
        next
    }

    /// Whether this device took the no that stands for `q`, and has not carried it out.
    #[must_use]
    pub fn refuses(&self, deck: &str, q: &Question) -> bool {
        let no = q.answer().filter(|a| a.kind == NO);
        no.is_some_and(|no| self.refused.iter().any(|r| (r.deck.as_str(), &r.id, r.at) == (deck, &q.id, no.at)))
    }

    /// The no to `id` was carried out, or is asked again: there is nothing more to do for it.
    #[must_use]
    pub fn carried(&self, deck: &str, id: &str) -> Self {
        let mut next = self.clone();
        next.refused.retain(|r| !(r.deck == deck && r.id == id));
        next
    }

    /// The person said yes to `q` here: what it would do is due. The same where it does nothing, or no yes of theirs stands. What an earlier yes
    /// here did, which counted no more once there was more to the question, is not done a second time: it is the same change.
    #[must_use]
    pub fn took(&self, deck: &str, q: &Question) -> Self {
        let Some(yes) = q.answer().filter(|a| a.kind == YES && q.does.is_some()) else { return self.clone() };
        let (made, stands) = match self.of(deck, &q.id) {
            Some(was) if was.stands == DONE => (was.made.clone(), DONE),
            // Not undone yet, or only in part: it is looked at again, with what it had made.
            Some(was) if [BACK, STUCK].contains(&was.stands.as_str()) => (was.made.clone(), DUE),
            _ => (Vec::new(), DUE),
        };
        let mut next = self.clone();
        next.taken.retain(|t| !is(t, deck, &q.id));
        next.taken.push(Taken {
            deck: deck.to_string(),
            id: q.id.clone(),
            at: yes.at,
            to: yes.to.clone(),
            stands: stands.to_string(),
            made,
            why: String::new(),
        });
        next
    }

    /// Whether this device is to do what `q` says: it took the yes that stands, for the words that stand, and has not done it.
    #[must_use]
    pub fn does(&self, deck: &str, q: &Question) -> bool {
        let yes = q.answer().filter(|a| a.kind == YES);
        let mine = self.of(deck, &q.id).filter(|t| [DUE, FAILED].contains(&t.stands.as_str()));
        yes.zip(mine).is_some_and(|(yes, t)| (yes.at, &yes.to) == (t.at, &t.to))
    }

    /// The person took the yes to `id` back here: what this device did is to be undone. What it had not done is forgotten.
    #[must_use]
    pub fn back(&self, deck: &str, id: &str) -> Self {
        let mut next = self.clone();
        next.taken.retain(|t| !is(t, deck, id) || [DONE, STUCK, BACK].contains(&t.stands.as_str()));
        next.stand(deck, id, |t| t.stands = BACK.to_string());
        next
    }

    /// Whether this device is to undo what it did for `id`.
    #[must_use]
    pub fn undoes(&self, deck: &str, id: &str) -> bool {
        self.of(deck, id).is_some_and(|t| [BACK, STUCK].contains(&t.stands.as_str()))
    }

    /// Whether this device did what `id` asked for, and it stands.
    #[must_use]
    pub fn did(&self, deck: &str, id: &str) -> bool {
        self.of(deck, id).is_some_and(|t| t.stands == DONE)
    }

    /// It was done: what was made, with what an earlier yes had made and nobody could undo.
    #[must_use]
    pub fn done(&self, deck: &str, id: &str, made: &[String]) -> Self {
        let mut next = self.clone();
        next.stand(deck, id, |t| {
            let all = crate::ai::distinct(t.made.iter().chain(made).cloned());
            (t.stands, t.made, t.why) = (DONE.to_string(), all, String::new());
        });
        next
    }

    /// It could not be done, or not undone. It is not tried again by itself: the person presses it.
    #[must_use]
    pub fn failed(&self, deck: &str, id: &str, why: &str) -> Self {
        let mut next = self.clone();
        next.stand(deck, id, |t| {
            t.stands = if [DONE, BACK, STUCK].contains(&t.stands.as_str()) { STUCK } else { FAILED }.to_string();
            t.why = why.to_string();
        });
        next
    }

    /// The deck is gone, and all of its with it.
    #[must_use]
    pub fn without(&self, deck: &str) -> Self {
        let mut next = self.clone();
        next.taken.retain(|t| t.deck != deck);
        next.refused.retain(|r| r.deck != deck);
        next
    }

    /// It was undone, or never came to be: there is nothing more to know of it.
    #[must_use]
    pub fn over(&self, deck: &str, id: &str) -> Self {
        let mut next = self.clone();
        next.taken.retain(|t| !is(t, deck, id));
        next
    }

    fn stand(&mut self, deck: &str, id: &str, does: impl Fn(&mut Taken)) {
        self.taken.iter_mut().filter(|t| is(t, deck, id)).for_each(does);
    }
}
