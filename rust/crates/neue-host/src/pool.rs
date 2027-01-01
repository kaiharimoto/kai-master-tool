//! The card pool brought up to date, as the window says it (`DeckBuilderState.refreshCardPool`): how far it has got in the
//! bar, and how it ended in a passing note. Fetching it is each window's own, on a thread of its own.

use std::sync::Arc;

use neue_core::data::pool_sync::{PoolCheck, PoolProgress, grouped};
use neue_core::search::card_index::CardIndex;
use neue_pages::banlists::with_regions;
use neue_pages::offline::Missed;
use neue_pages::shell::Work;
use neue_pages::{imports, offline};
use neue_store::pool::{PoolError, SyncResult};

use crate::Host;

/// How an update of the pool ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// In a few words, for a window's log.
    pub said: String,
    /// What the person is told, when there is something to tell.
    pub note: Option<String>,
    /// Whether the pool is another one now.
    pub changed: bool,
    /// What a pool just fetched is known to be, as if it had been asked after.
    pub check: Option<PoolCheck>,
    /// Where it failed, why no cards came of it.
    pub missed: Option<Missed>,
}

impl Ended {
    /// How `result` is said at `now`; `asked` when a person asked for the update, who is told of a pool that was fresh
    /// already.
    pub fn of(result: Result<SyncResult, PoolError>, asked: bool, now: i64) -> Self {
        match result {
            Ok(SyncResult::UpToDate(cards)) => Ended {
                said: format!("up to date, {} cards", grouped(cards)),
                note: asked.then(|| "Card database is up to date.".into()),
                changed: false,
                check: None,
                missed: None,
            },
            Ok(SyncResult::Updated { cards, version }) => Ended {
                said: format!(
                    "{} cards{}",
                    grouped(i64::try_from(cards).unwrap_or(i64::MAX)),
                    version.as_ref().map_or_else(String::new, |version| format!(", version {version}"))
                ),
                note: Some(format!("Card database updated \u{2014} {cards} cards.")),
                changed: true,
                check: Some(PoolCheck::Current {
                    version,
                    cards: i64::try_from(cards).unwrap_or(i64::MAX),
                    checked_at: now,
                }),
                missed: None,
            },
            Ok(SyncResult::Failed { why, cards, answered }) => {
                let kept = if cards > 0 {
                    format!("Using the {cards} cards already on this device.")
                } else {
                    "Neue has no cards yet, and tries again by itself.".into()
                };
                Ended {
                    said: format!("{why} {} cards kept.", grouped(cards)),
                    note: Some(format!("Couldn't reach the card database. {kept}")),
                    changed: false,
                    check: None,
                    missed: Some(if answered { Missed::NotWhole } else { Missed::Nobody }),
                }
            }
            Err(why) => Ended::failed(why.to_string()),
        }
    }

    /// An update that could not begin, or not be kept, `why`. It is this device's own, and tried again as seldom as where the server answered.
    pub fn failed(why: String) -> Self {
        let missed = Some(Missed::Unkept(why.clone()));
        Ended { note: Some(why.clone()), said: why, changed: false, check: None, missed }
    }
}

/// Which steps are worth a frame: those that move the bar (`refreshCardPool`'s two hundredths).
#[derive(Debug, Default)]
pub struct Steps(Option<i32>);

impl Steps {
    /// Whether `step` moves the bar from where the last one that did left it.
    pub fn moves(&mut self, step: &PoolProgress) -> bool {
        let at = (step.fraction() * 200.0) as i32;
        self.0.replace(at) != Some(at)
    }
}

impl Host {
    /// The pool is being brought up to date, `step` how far.
    pub fn pool_step(&mut self, step: &PoolProgress) {
        self.app.syncing = true;
        self.app.work = Some(Work::pool(step));
        self.app.pool.progress = Some(*step);
        self.invalidate();
    }

    /// The pool was asked after: what it is, or none where nothing could be read of it.
    pub fn pool_checked(&mut self, check: Option<PoolCheck>) {
        match check {
            Some(check) => offline::checked(&mut self.app, check),
            None => self.app.pool.checking = false,
        }
        self.invalidate();
    }

    /// The update is over, and said. A pool that is another one now comes with it, read already by the thread that fetched it.
    pub fn pool_ended(&mut self, ended: &Ended, fresh: Option<Arc<CardIndex>>) {
        if let Some(fresh) = fresh {
            self.app.builder.renew_pool(fresh);
            // Where cards were printed may have been fetched while that thread read, and laid over the pool this one replaces.
            let over = self.app.folder.as_ref().and_then(|root| with_regions(root, &self.app.builder.cards));
            if let Some(cards) = over {
                self.app.builder.renew_pool(cards);
            }
        }
        self.app.syncing = false;
        self.app.work = None;
        self.app.pool.progress = None;
        if let Some(check) = &ended.check {
            self.app.pool.check = Some(check.clone());
        }
        let now = self.now();
        let told = offline::ended(&mut self.app, now, ended.missed.as_ref());
        // What the page says itself is said in no note besides, unless it was asked for by hand.
        if let Some(note) = ended.note.as_ref().filter(|_| !told) {
            self.app.builder.say(note.as_str());
        }
        if let Some(words) = offline::read_now(&mut self.app) {
            // It is a list or nothing: words that waited here are typed nowhere.
            let before = self.app.builder.deck.clone();
            if let Some(said) = imports::pasted(&mut self.app, &words) {
                // It may take the place of a deck begun since: said, with the way back. Where the person is asked first, they know.
                if self.app.builder.deck != before {
                    self.app.builder.say_undo(format!("{} {said}", offline::READ));
                }
                self.edited(neue_pages::desk::Outcome { edited: true, ..Default::default() });
            } else {
                self.app.note(imports::NOTHING_PASTED);
            }
        }
        self.invalidate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_is_said_as_the_app_says_it() {
        let ended = |result, asked| Ended::of(Ok(result), asked, 7).note;
        let updated = SyncResult::Updated { cards: 1_234, version: Some("1.2".into()) };
        assert_eq!(ended(updated.clone(), false).as_deref(), Some("Card database updated \u{2014} 1234 cards."));
        let done = Ended::of(Ok(updated), false, 7);
        assert_eq!(done.said, "1,234 cards, version 1.2");
        let known = PoolCheck::Current { version: Some("1.2".into()), cards: 1_234, checked_at: 7 };
        assert_eq!(done.check, Some(known), "what was just fetched is current");
        assert_eq!(ended(SyncResult::UpToDate(3), true).as_deref(), Some("Card database is up to date."));
        assert_eq!(ended(SyncResult::UpToDate(3), false), None, "nobody asked");
        let failed = |cards| {
            ended(SyncResult::Failed { why: "No way out.".into(), cards, answered: false }, false).expect("said")
        };
        assert_eq!(failed(12), "Couldn't reach the card database. Using the 12 cards already on this device.");
        assert!(failed(0).ends_with("Neue has no cards yet, and tries again by itself."));
    }

    #[test]
    fn a_step_is_drawn_only_when_the_bar_moves() {
        let mut steps = Steps::default();
        let at = |bytes| PoolProgress::Downloading { bytes, expected: 1_000_000 };
        assert!(steps.moves(&PoolProgress::Asking) && steps.moves(&at(0)));
        assert!(!steps.moves(&at(10)) && steps.moves(&at(100_000)));
        assert_eq!(Work::pool(&at(500_000)).figure, "42%");
    }
}
