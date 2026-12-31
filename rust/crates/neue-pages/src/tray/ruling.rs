//! **A rule Ai drafted asks for its yes** (IMPROVEMENTS 132): it only watches until the person has said that it may refuse. A yes lets it, by the
//! hand *Let it refuse* is in the list of rules; a no turns it off.

use neue_core::ai::lint::forms;
use neue_core::ai::lint::rule::{self, EVERY, Says, UNDONE};
use neue_core::ai::questions::asking::{self, Ask, Held};
use neue_core::ai::questions::reading::Reading;
use neue_core::ai::questions::tray::{Asker, Deed, Question};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config};

use super::deeds::Kind;
use crate::library::now;
use crate::lint::by_hand::{self, Hand};
use crate::shell::App;
use crate::tools::files;

/// The kind of change.
pub(super) const KIND: &str = "rule";

/// What a yes to it does, and a no.
pub(super) const ROW: Kind =
    Kind { name: KIND, says, does, undoes, refuses: Some(refuses), elsewhere: |_, _| None, lasting: false };

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
/// What stands before the id of a rule of every deck's.
const EVERYS: &str = "every:";

/// Whose the rule is, and its id.
fn named(of: &str) -> (bool, &str) {
    of.strip_prefix(EVERYS).map_or((false, of), |id| (true, id))
}

/// The question of whether the rule that says `rule_says`, drafted for `deck`, may refuse: held for the person. `why` is what the person said of the
/// mistake. Whether it waits for them.
///
/// # Errors
///
/// The tray does not read, or was not written.
pub(crate) fn asks(
    app: &mut App,
    deck: &str,
    rule_says: &Says,
    (why, by, outside): (&str, Asker, Vec<String>),
) -> Result<bool, String> {
    let id = rule::id(rule_says);
    let every = forms::home(rule_says, &app.builder.cards, deck, false) == EVERY;
    let sentence = forms::sentence(rule_says);
    let why = if kotlin::is_blank(why) { "Ai thinks that it made this mistake." } else { why };
    let ask = Ask {
        claim: format!("{sentence} Shall this refuse what Ai writes from now on?"),
        why: why.to_string(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "Ai can no longer write what it refuses. You can turn the rule off under Rules, in Ai\u{2019}s brain."
            .into(),
        does: Some(Deed {
            kind: KIND.into(),
            of: if every { format!("{EVERYS}{id}") } else { id.clone() },
            data: kotlinx::encode(rule_says, &JSON).map_err(|why| why.what)?,
            key: id,
            was: String::new(),
            deck: String::new(),
        }),
        by,
        outside,
        unlike: String::new(),
    };
    let (_, held) = super::hold(app, deck, &ask)?;
    Ok(matches!(held, Held::New(..) | Held::Waits(..)))
}

/// The person said it of the rule themselves, in the list: what was asked of it needs no answer any more.
pub(crate) fn settled(app: &mut App, deck: &str, rule: &str) {
    let Ok(was) = super::of(app, deck) else { return };
    let of_it = |q: &&Question| q.does.as_ref().is_some_and(|d| d.kind == KIND && named(&d.of).1 == rule);
    let waits: Vec<String> = was.open().into_iter().filter(of_it).map(|q| q.id.clone()).collect();
    let why = "You settled it in the list of rules.";
    let next = waits.iter().fold(was.clone(), |tray, id| asking::drop(&tray, id, why, now()));
    // Left there, its yes would only do what was done.
    let _ = super::keep(app, deck, &was, &next);
}

fn read(q: &Question) -> Option<(bool, String, Says)> {
    let deed = q.does.as_ref()?;
    let says: Says = kotlinx::decode(&deed.data, &JSON).ok()?;
    let (every, id) = named(&deed.of);
    // What is read out is what the yes is for.
    (rule::id(&says) == id).then(|| (every, id.to_string(), says))
}

fn says(_: &App, q: &Question) -> Reading {
    read(q).map_or_else(|| Reading::says(super::deeds::UNKNOWN), |(_, _, says)| reads(&forms::sentence(&says)))
}

/// What a yes changes, by the rule's `sentence`: it may hold words of anybody's.
pub(super) fn reads(sentence: &str) -> Reading {
    Reading::says("Ai can no longer write what this rule refuses: ").quotes(sentence)
}

/// Whether the rule is there, and the person has not taken it away.
fn there(app: &App, deck: &str, every: bool, id: &str) -> Result<bool, String> {
    let rules = files::known_as(app, &rule::path(if every { EVERY } else { deck }), rule::read)?;
    Ok(rules.rule(id).is_some_and(|rule| rule.hand != UNDONE))
}

fn does(app: &mut App, deck: &str, q: &Question) -> Result<Vec<String>, String> {
    let (every, id, _) = read(q).ok_or(super::deeds::UNKNOWN)?;
    if !there(app, deck, every, &id)? {
        return Err("You took the rule away since you were asked.".into());
    }
    by_hand::set(app, deck, (every, &id), Hand::Yes)?;
    Ok(vec![id])
}

fn off(app: &mut App, deck: &str, q: &Question) -> Result<(), String> {
    let (every, id, _) = read(q).ok_or(super::deeds::UNKNOWN)?;
    if there(app, deck, every, &id)? {
        by_hand::set(app, deck, (every, &id), Hand::Off)?;
    }
    Ok(())
}

fn undoes(app: &mut App, deck: &str, q: &Question, _: &[String]) -> Result<(), String> {
    off(app, deck, q)
}

fn refuses(app: &mut App, deck: &str, q: &Question) -> Result<(), String> {
    off(app, deck, q)
}
