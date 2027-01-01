//! Who has been at the Lounge, for the person it is of (IMPROVEMENTS 120): their names, when they were last there and how many decks they
//! keep, and one let go of with all of it. Asked with the Lounge open or closed.

use neue_core::duel::lounge::lounge_rules::LoungeAsk;
use neue_core::duel::lounge::rooms::beginning;
use neue_profile::DataRoot;

use super::{Around, Known, LoungeHost, MEMBERS, deck_id, known_text, plain, read_known};
use crate::pages::duel::store::{Kept, Store};

/// Somebody the Lounge knows again by their browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guest {
    /// The number they are known by.
    pub id: String,
    /// The name they last came as.
    pub nick: String,
    /// When they were last there; none where no version had written it.
    pub at: Option<i64>,
    /// How many decks of theirs are kept.
    pub decks: usize,
}

fn guests(files: &Store, known: &[Known]) -> Vec<Guest> {
    let decks = |id: &str| {
        let found = if plain(id) { files.list(&format!("decks/{id}"), ".json") } else { Vec::new() };
        found.iter().filter(|f| deck_id(f).is_some()).count()
    };
    // The list has whoever was here last at its end.
    known
        .iter()
        .rev()
        .map(|k| Guest { id: k.id.clone(), nick: k.nick.clone(), at: k.at, decks: decks(&k.id) })
        .collect()
}

/// The guests of a Lounge that is closed, whoever was there last first.
///
/// # Errors
///
/// Their list does not read, in words.
pub fn of(root: Option<DataRoot>) -> Result<Vec<Guest>, String> {
    let files = Store::under(root, "lounge");
    match files.read(MEMBERS, read_known) {
        Kept::None => Ok(Vec::new()),
        Kept::Read(known) => Ok(guests(&files, &known)),
        Kept::Unread => Err("The list of guests cannot be read by this version, and is left as it is.".into()),
    }
}

/// One let go of while the Lounge is closed: their decks at it first, then their name, so that nothing is left that nobody can come to.
///
/// # Errors
///
/// Why they are still there, in words.
pub fn let_go(root: Option<DataRoot>, id: &str) -> Result<(), String> {
    let files = Store::under(root, "lounge");
    let known = files.to_change(MEMBERS, 1, read_known)?.unwrap_or_default();
    forget(&files, id)?;
    let left: Vec<Known> = known.into_iter().filter(|k| k.id != id).collect();
    files.write(MEMBERS, &known_text(&left))
}

fn forget(files: &Store, id: &str) -> Result<(), String> {
    if !plain(id) {
        return Ok(());
    }
    super::brought::forget(files, id)?;
    files.remove_all(&format!("decks/{id}"))
}

impl LoungeHost {
    /// The guests, whoever was there last first.
    pub fn guests(&self) -> Vec<Guest> {
        guests(&self.files, &self.known)
    }

    /// One let go of: sent away if they are here, their seat with them, and their decks at this Lounge gone.
    ///
    /// # Errors
    ///
    /// Why they are still there, in words.
    pub fn lets_go(&mut self, id: &str, around: &Around<'_>) -> Result<(), String> {
        if self.unread {
            return Err("The list of guests cannot be read by this version, and is left as it is.".into());
        }
        forget(&self.files, id)?;
        self.infos.remove(id);
        self.change(&LoungeAsk::Leave { id: id.into() });
        self.forgets(
            id,
            &format!(
                "{} removed you from this Lounge. Your name and decks here are deleted",
                beginning(self.lounge.host())
            ),
        );
        self.push(around);
        Ok(())
    }
}
