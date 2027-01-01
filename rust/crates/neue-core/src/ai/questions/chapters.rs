//! What a crew wrote of a deck's guide, as a person reads it: a chapter by its title and its paragraphs, never as the file holds it.
//!
//! What no reader of the guide sees (ids, stamps, prints) is not read out. Everything else is: a table's cells and a chart's numbers stand after the
//! words of their block, each by the name the file has for it.
//!
//! Held by `tests/questions.rs`: no Kotlin came before it.

use super::reading::{self, Reading};
use crate::ai::crew::crew_review::{self, CrewWrite, EntryChange};
use crate::ai::report::book::book_prose;
use crate::ai::report::book::guide_book::{self, Chapter};
use crate::json::{self, Element};
use crate::kotlin;
use crate::kotlinx;

/// Keys of the file that say nothing to a reader.
const UNSEEN: [&str; 5] = ["id", "type", "deckPrint", "notesHash", "updatedAt"];
/// What each part of the front is called.
const FRONT: [(&str, &str); 13] = [
    ("@title", "title"),
    ("@subtitle", "subtitle"),
    ("@bigIdea", "big idea"),
    ("@roles", "roles"),
    ("@sources", "sources"),
    ("@keyTagline", "opening line"),
    ("@home", "first page"),
    ("@cardAliases", "short names of cards"),
    ("@archetypes", "words on archetypes"),
    ("@writingStyle", "writing style"),
    ("@readerTheme", "look"),
    ("@methodology", "words on how it was made"),
    ("@deckPrint", "stamps"),
];

fn chapter(text: &str) -> Option<Chapter> {
    kotlinx::decode(text, &guide_book::JSON).ok()
}

/// Every value in `e` but what no reader sees, each after the name of its field.
fn values(e: &Element, name: &str, out: &mut Vec<String>) {
    match e {
        Element::Object(o) => {
            o.entries().filter(|(k, _)| !UNSEEN.contains(k)).for_each(|(k, v)| values(v, k, out));
        }
        // A row of a table is one thing.
        Element::Array(all) if !all.is_empty() && all.iter().all(|v| v.content().is_some()) => {
            let row = all.iter().filter_map(Element::content).collect::<Vec<_>>().join(", ");
            values(&Element::string(row), name, out);
        }
        Element::Array(all) => all.iter().for_each(|v| values(v, name, out)),
        other => {
            let said = other.content().filter(|said| !kotlin::is_blank(said));
            out.extend(said.map(|said| if name.is_empty() { said.to_string() } else { format!("{name}: {said}") }));
        }
    }
}

/// What a chapter says, a line for its summary, for each heading and for each block. None where a block cannot be written.
fn lines(c: &Chapter) -> Option<Vec<String>> {
    let mut out = vec![c.title.clone(), c.part.clone(), c.summary.clone()];
    for section in &c.sections {
        out.push(section.title.clone());
        for block in &section.blocks.0 {
            let (mut said, rest) = book_prose::apart(block).ok()?;
            values(&rest, "", &mut said);
            out.push(said.join(" \u{b7} "));
        }
    }
    out.retain(|line| !kotlin::is_blank(line));
    Some(out)
}

/// How each block of it is shown.
fn kinds(c: &Chapter) -> Vec<String> {
    c.blocks().map(guide_book::Block::kind).collect()
}

/// `of` without those of `other`, each as often as it stands there.
fn without(of: &[String], other: &[String]) -> Vec<String> {
    let mut other: Vec<&String> = other.iter().collect();
    let new = |line: &&String| match other.iter().position(|had| had == line) {
        Some(at) => {
            other.swap_remove(at);
            false
        }
        None => true,
    };
    of.iter().filter(new).cloned().collect()
}

/// An entry the app cannot read as a chapter, whole and as it stands.
fn raw(c: &EntryChange) -> Vec<Reading> {
    let was = c.before.as_ref().map(|text| Reading::says("It was ").quotes(text));
    let is = match &c.after {
        Some(text) => Reading::says("Written: ").quotes(text),
        None => Reading::says("Taken out: ").quotes(&c.id),
    };
    was.into_iter().chain([is]).collect()
}

/// `place`: where a new chapter stands, and among how many.
fn changed(c: &EntryChange, place: Option<(usize, usize)>) -> Vec<Reading> {
    let read = |text: Option<&String>| text.map(|text| chapter(text).and_then(|c| Some((c.title.clone(), lines(&c)?))));
    let (was, is) = match (read(c.before.as_ref()), read(c.after.as_ref())) {
        (Some(None), _) | (_, Some(None)) => return raw(c),
        (was, is) => (was.flatten(), is.flatten()),
    };
    match (was, is) {
        (None, None) => Vec::new(),
        (None, Some((title, lines))) => {
            let mut head = Reading::says("A new chapter of the guide: ").quotes(&title);
            if let Some((at, all)) = place {
                head = head.and(". It stands as chapter ").count(at).and(" of ").count(all);
            }
            let rest = lines.iter().skip(1).map(|line| Reading::says("").quotes(line));
            std::iter::once(head).chain(rest).collect()
        }
        (Some((title, lines)), None) => {
            let head = Reading::says("Taken out, a whole chapter of the guide: ").quotes(&title);
            let rest = lines.iter().skip(1).map(|line| Reading::says("").quotes(line));
            std::iter::once(head).chain(rest).collect()
        }
        (Some((_, was)), Some((title, is))) => {
            let mut out = vec![Reading::says("Changed in the chapter ").quotes(&title)];
            out.extend(without(&was, &is).iter().map(|line| Reading::says("Taken out: ").quotes(line)));
            out.extend(without(&is, &was).iter().map(|line| Reading::says("Added: ").quotes(line)));
            if out.len() == 1 {
                let kinds = |text: Option<&String>| text.and_then(|text| chapter(text)).map(|c| kinds(&c));
                out.push(if kinds(c.before.as_ref()) != kinds(c.after.as_ref()) && was == is {
                    Reading::says("The same words, shown another way.")
                } else if was == is {
                    Reading::says("Nothing that a reader sees.")
                } else {
                    Reading::says("The same words in another order.")
                });
            }
            out
        }
    }
}

/// A part of the front.
fn front(c: &EntryChange, called: &'static str) -> Vec<Reading> {
    if called == "stamps" {
        return Vec::new();
    }
    let said = |text: Option<&String>| {
        let mut out = Vec::new();
        let read = text.and_then(|text| json::parse_strict(text).ok());
        if let Some(read) = read {
            values(&read, "", &mut out);
        }
        out.join(" \u{b7} ")
    };
    let (was, is) = (said(c.before.as_ref()), said(c.after.as_ref()));
    let mut head = Reading::says("The guide's ").and(called);
    if kotlin::is_blank(&was) && kotlin::is_blank(&is) {
        return vec![head.and(": changed, in nothing that a reader sees.")];
    }
    if !kotlin::is_blank(&was) {
        head = head.and(" was ").quotes(&was).and(", and");
    }
    vec![if kotlin::is_blank(&is) { head.and(" is taken out") } else { head.and(" is now ").quotes(&is) }]
}

/// The chapters' ids as the write's own list has them, before and after.
fn order(w: &CrewWrite) -> Option<(Vec<String>, Vec<String>)> {
    let c = w.entries.iter().find(|c| c.id == crew_review::ORDER)?;
    Some((crew_review::listed(c.before.as_deref())?, crew_review::listed(c.after.as_deref())?))
}

/// What `w` changed of a guide, a line each; none where it is no write of one.
#[must_use]
pub fn reads(w: &CrewWrite) -> Vec<Reading> {
    if w.kind != crew_review::BOOK {
        return Vec::new();
    }
    let order = order(w);
    let mut out = Vec::new();
    for c in &w.entries {
        if c.id == crew_review::ORDER {
            let stand = |of: &[String], other: &[String]| -> Vec<String> {
                of.iter().filter(|id| other.contains(id)).cloned().collect()
            };
            match &order {
                Some((was, is)) if stand(was, is) == stand(is, was) => {}
                Some(_) => out.push(Reading::says("The chapters that were there stand in another order.")),
                None => out.extend(raw(c)),
            }
        } else if c.id == crew_review::WHOLE {
            out.push(Reading::says("The guide is new."));
        } else if let Some((_, called)) = FRONT.iter().find(|(id, _)| *id == c.id) {
            out.extend(front(c, called));
        } else if c.id.starts_with(crew_review::FRONT) {
            out.extend(raw(c));
        } else {
            let place = order.as_ref().and_then(|(_, is)| Some((is.iter().position(|id| *id == c.id)? + 1, is.len())));
            out.extend(changed(c, place));
        }
    }
    if out.is_empty() {
        out.push(Reading::says("Nothing that a reader sees."));
    }
    out
}

/// The parts that `w` wrote for a reader: its chapters and what it did to the front. The chapters' order and the book's own stamps move with those, and are
/// told only where nothing else was written.
#[must_use]
pub fn written(w: &CrewWrite) -> Vec<&EntryChange> {
    let kept = |id: &str| {
        [crew_review::ORDER, crew_review::WHOLE].contains(&id)
            || id.strip_prefix(crew_review::FRONT).is_some_and(|part| UNSEEN.contains(&part))
    };
    let all: Vec<&EntryChange> = w.entries.iter().filter(|c| w.kind != crew_review::BOOK || !kept(&c.id)).collect();
    if all.is_empty() { w.entries.iter().collect() } else { all }
}

/// What a question of `w` is called by: the chapter it wrote, and how many more. None where it wrote none.
#[must_use]
pub fn called(w: &CrewWrite) -> Option<String> {
    if w.kind != crew_review::BOOK {
        return None;
    }
    let title = |c: &EntryChange| chapter(c.after.as_ref().or(c.before.as_ref())?).map(|c| c.title);
    let all: Vec<String> =
        w.entries.iter().filter(|c| !c.id.starts_with(crew_review::FRONT)).filter_map(title).collect();
    let first = reading::quote(all.first()?, 160);
    Some(if all.len() > 1 { format!("{first} and {} more", all.len() - 1) } else { first })
}
