//! *Is this what you told Ai?*, asked of an entry of the playbook that stands as Ai's account of the person ([`taught`]).

use neue_core::ai::playbook::playbook::Play;
use neue_core::ai::questions::asking::{Ask, Held};
use neue_core::ai::questions::reading::{self, Reading};
use neue_core::ai::questions::taught;
use neue_core::ai::questions::tray::{Asker, Question};

use super::deeds::Kind;
use super::writes;
use crate::library::now;
use crate::shell::App;
use crate::tools::files;
use crate::tools::learn;

/// What a yes to it does.
pub(super) const ROW: Kind =
    Kind { name: taught::KIND, says, does, undoes, refuses: None, elsewhere: |_, _| None, lasting: false };

/// How many are asked of one write: nobody wants a list of their own words read back.
const MOST: usize = 3;

const GONE: &str = "That entry is not in the playbook any more.";
const CHANGED: &str = "The entry was changed since you were asked, so it stands as it is.";

/// The person asked of what was just written of `deck`, as far as it is an account of theirs; and what was asked of entries that say another thing
/// now let go. How many were asked.
pub(crate) fn asks(app: &mut App, deck: &str, written: &[String], by: &Asker) -> usize {
    let (Some(book), Ok(was)) = (files::playbook(app, deck), super::of(app, deck)) else { return 0 };
    let _ = super::keep(app, deck, &was, &taught::settled(&was, &book.entries, now()));
    let (name, print) = (app.assistant().to_string(), learn::deck_print(app, deck));
    let one = |p: &Play| {
        Some(Ask {
            claim: format!("You told {name} this: {}", reading::quote(&p.title, 200)),
            why: format!(
                "It stands in the playbook as {name}'s account of you, for none of its sentences is in what you wrote."
            ),
            pro: Vec::new(),
            con: Vec::new(),
            changes: format!(
                "It counts as your own word, which nobody but you rewords. After a no it stays {name}'s account."
            ),
            does: Some(taught::deed(p, deck, &print)?),
            by: by.clone(),
            outside: Vec::new(),
            unlike: String::new(),
        })
    };
    let asked: Vec<Ask> = written.iter().filter_map(|id| one(book.entry(id)?)).take(MOST).collect();
    asked.iter().filter(|ask| matches!(super::hold(app, deck, ask), Ok((_, Held::New(..) | Held::Waits(..))))).count()
}

/// The entry `q` asks of, as it stands, while it says what they were asked about.
fn entry(app: &App, deck: &str, q: &Question) -> Result<Play, &'static str> {
    let book = files::playbook(app, deck).ok_or("The playbook does not read just now.")?;
    let deed = q.does.as_ref().ok_or(GONE)?;
    let p = book.entry(&deed.of).ok_or(GONE)?;
    if taught::is_same(deed, p) { Ok(p.clone()) } else { Err(CHANGED) }
}

fn says(app: &App, q: &Question) -> Reading {
    let deck = q.does.as_ref().and_then(taught::deck);
    deck.ok_or(GONE).and_then(|deck| entry(app, &deck, q)).map_or_else(Reading::says, |p| writes::whole(&p))
}

fn put(app: &App, deck: &str, p: Play) -> Result<Vec<String>, String> {
    let mut book = files::playbook(app, deck).ok_or(crate::playbooks::UNREADABLE)?;
    let id = p.id.clone();
    let there = book.entries.iter_mut().find(|e| e.id == id).ok_or(GONE)?;
    *there = Play { updated_at: now(), ..p };
    crate::playbooks::save(app, &book)?;
    Ok(vec![id])
}

fn does(app: &mut App, deck: &str, q: &Question) -> Result<Vec<String>, String> {
    let p = entry(app, deck, q)?;
    if taught::is_account(&p) { put(app, deck, taught::theirs(&p)) } else { Ok(vec![p.id]) }
}

fn undoes(app: &mut App, deck: &str, q: &Question, _: &[String]) -> Result<(), String> {
    let (p, deed) = (entry(app, deck, q)?, q.does.as_ref().ok_or(GONE)?);
    if taught::is_account(&p) {
        return Ok(());
    }
    put(app, deck, taught::undone(deed, &p).ok_or(CHANGED)?).map(|_| ())
}
