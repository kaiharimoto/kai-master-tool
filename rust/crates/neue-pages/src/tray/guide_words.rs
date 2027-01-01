//! **Ai asks before it changes what the person wrote in a guide themselves** ([`own_kept`]): theirs stand, and its words wait here with them. Without
//! this a chapter written again under the same ids took them without a word (B1707).

use neue_core::ai::questions::asking::{Ask, Held as Asked};
use neue_core::ai::questions::reading::{self, Reading};
use neue_core::ai::questions::tray::{Asker, Question};
use neue_core::ai::report::book::chapter_past;
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::guide_over;
use neue_core::ai::report::book::own_kept::{self, Done, Held, KIND, WHOLE};

use super::deeds::Kind;
use crate::library::now;
use crate::reader::shelf;
use crate::remote;
use crate::shell::{App, Note};
use crate::tools::files;

/// What a yes to it does.
pub(super) const ROW: Kind =
    Kind { name: KIND, says, does, undoes, refuses: None, elsewhere: |_, _| None, lasting: false };

const UNREAD: &str = "This change does not read.";
const CHANGED: &str = "The guide was changed there since you were asked, so it stands as it is.";

/// `held` asked of the person, one question for each place: the ids of those that wait now, and why the others do not.
pub(crate) fn asks(
    app: &mut App,
    deck: &str,
    held: &[Held],
    (by, outside): (&Asker, &[String]),
) -> (Vec<String>, Vec<String>) {
    let name = app.assistant().to_string();
    let (mut waits, mut not) = (Vec::new(), Vec::new());
    for one in held {
        let called = reading::quote(&one.was.called, 120);
        let claim = match one.was.what.as_str() {
            WHOLE => format!("Take the chapter {called} out of the guide, with words of yours in it?"),
            own_kept::COVER => "Change words of yours on the guide\u{2019}s cover?".to_string(),
            _ if one.now.text.is_empty() => format!("Take words of yours out of {called}?"),
            _ => format!("Change words of yours in {called}?"),
        };
        let does = match one.deed() {
            Ok(does) => does,
            Err(why) => {
                not.push(why.what);
                continue;
            }
        };
        let ask = Ask {
            claim,
            why: format!("{name} wrote this part of the guide again, and you had written these words yourself."),
            pro: Vec::new(),
            con: Vec::new(),
            changes: "Until you say yes, yours stand as you left them.".into(),
            does: Some(does),
            by: by.clone(),
            outside: outside.to_vec(),
            unlike: String::new(),
        };
        match super::hold(app, deck, &ask) {
            Ok((_, Asked::New(_, id) | Asked::Waits(_, id, _))) => waits.push(id),
            Ok((_, Asked::Answered(..))) => not.push("They have answered that change already.".to_string()),
            Ok((_, Asked::Alike(_))) => not.push("One like it waits already.".to_string()),
            Ok((_, Asked::Refused(why))) | Err(why) => not.push(why),
        }
    }
    (waits, not)
}

/// What the person is told of `held`, each a question by its deck and its id.
pub(crate) fn left(app: &App, held: &[(String, String)]) -> String {
    let (n, s, were) = match held.len() {
        1 => ("a".to_string(), "", "it was"),
        n => (n.to_string(), "s", "they were"),
    };
    format!("{} left {n} passage{s} of yours as {were}.", app.assistant())
}

/// The questions of `held` opened, at the first.
pub(crate) fn see(app: &mut App, held: &[(String, String)]) {
    if let Some((deck, id)) = held.first() {
        super::dialog::open_on(app, deck, id);
    }
}

/// The same said by itself, where no review will: of all that waits for them in those guides, for one write after another leaves a passage each.
pub(crate) fn note(app: &mut App, held: Vec<(String, String)>) {
    let mut all = held;
    let decks: Vec<String> = all.iter().map(|(deck, _)| deck.clone()).collect();
    for deck in decks {
        let Ok(tray) = super::of(app, &deck) else { continue };
        for q in tray.open().into_iter().filter(|q| q.does.as_ref().is_some_and(|d| d.kind == KIND)) {
            let one = (deck.clone(), q.id.clone());
            if !all.contains(&one) {
                all.push(one);
            }
        }
    }
    let words = left(app, &all);
    app.notes.say(Note::new(words).with("See", move |app| see(app, &all)).lasting(10_000));
}

fn says(_: &App, q: &Question) -> Reading {
    q.does.as_ref().and_then(Held::of).map_or_else(|| Reading::says(UNREAD), |held| both(&held))
}

/// What was kept to be shown, or the words as they stand in the file.
fn shown(kept: &str, raw: impl FnOnce() -> String) -> String {
    if kept.is_empty() { raw() } else { kept.to_string() }
}

/// Both texts, theirs first.
pub(super) fn both(held: &Held) -> Reading {
    let yours = Reading::says("Yours: ").quotes(&shown(&held.was.shown, || held.was.own.join(" ")));
    if held.now.text.is_empty() {
        let gone = if held.was.what == WHOLE {
            Reading::says("The chapter goes out of the guide.")
        } else {
            Reading::says("It goes out of the guide.")
        };
        return yours.line(&gone);
    }
    let new = shown(&held.now.shown, || held.new_words());
    let gone = shown(&held.was.goes, || held.gone_words());
    let mut all = if new.is_empty() {
        yours.line(&Reading::says("It goes out, and nothing comes in its place."))
    } else {
        yours.line(&Reading::says("In its place: ").quotes(&new))
    };
    // A yes is to all of it.
    if !gone.is_empty() {
        all = all.line(&Reading::says("With it goes: ").quotes(&gone));
    }
    if held.figures() {
        all = all.line(&Reading::says("Numbers in it change too."));
    }
    all
}

/// The guide of `deck` with one change turned into the other, and what its chapters were kept beside it.
fn turned(app: &mut App, deck: &str, q: &Question, back: bool) -> Result<Vec<String>, String> {
    let held = q.does.as_ref().and_then(Held::of).ok_or(UNREAD)?;
    let (from, to) = if back { (&held.now, &held.was) } else { (&held.was, &held.now) };
    if remote::desk_writes(app, deck) {
        return Err("Heavy Swarm writes this guide on your desk just now. Answer there, or once it is done.".into());
    }
    let books = app.books.clone();
    let changed = books.with(|| -> Result<bool, String> {
        let path = guide_book::path(deck);
        let text = files::read(app, &path).ok_or("The guide could not be read just now.")?;
        let book: GuideBook = guide_book::read(Some(&text)).ok_or("The guide cannot be read by this version.")?;
        let next = match own_kept::turn(&book, from, to).map_err(|why| why.what)? {
            Done::Stands => return Ok(false),
            Done::Another => return Err(CHANGED.into()),
            Done::Changed(next) => GuideBook { updated_at: now().max(book.updated_at.saturating_add(1)), ..*next },
        };
        let after = guide_over::write_over(Some(&text), &next).map_err(|why| why.what)?;
        let earlier = chapter_past::path(deck);
        if let Some(past) = chapter_past::read(files::read(app, &earlier).as_deref()) {
            let kept = chapter_past::remember(&past, (&book.with_ids(), &next), "write_chapter", now());
            files::write(app, &earlier, &chapter_past::write(&kept).map_err(|why| why.what)?)?;
        }
        files::write(app, &path, &after)?;
        Ok(true)
    })?;
    if changed {
        shelf::changed(app);
    }
    Ok(vec![format!("{}:{}", held.was.what, held.was.id)])
}

fn does(app: &mut App, deck: &str, q: &Question) -> Result<Vec<String>, String> {
    turned(app, deck, q, false)
}

fn undoes(app: &mut App, deck: &str, q: &Question, _: &[String]) -> Result<(), String> {
    turned(app, deck, q, true).map(|_| ())
}
