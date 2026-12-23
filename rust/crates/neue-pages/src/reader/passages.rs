//! `GuideReferences.kt` without its drawing: what a name in a guide is of, and the passages of the guide that name it.

use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::ai::report::book::guide_card_index::{GuideCardMention, GuideNames};
use neue_core::ai::report::book::ink::{Drawing, Op};
use neue_core::kotlin;
use neue_core::model::card::Card;

/// What a name opens: a card, or an archetype the guide tells of (`GuideTopic`).
#[derive(Debug, Clone, PartialEq)]
pub struct Topic {
    /// The card's number, or an archetype's own below nought.
    pub id: i32,
    /// Its name.
    pub name: String,
    /// Its printed text, or what the guide says of the archetype.
    pub description: String,
    /// The card, when it is one.
    pub card: Option<Card>,
}

/// `GuideReferences.topic(tag)`: what the place to touch `tag` opens, by the guide's own names first.
pub fn topic(
    book: &GuideBook,
    names: &GuideNames,
    tag: &str,
    by_name: &dyn Fn(&str) -> Option<Card>,
    by_id: &dyn Fn(i32) -> Option<Card>,
) -> Option<Topic> {
    let (kind, name) = tag.split_once(':')?;
    let id = match kind {
        "entry" => kotlin::to_int_or_null(name),
        "card" => names.id(name).or_else(|| by_name(name).map(|c| c.id.0)),
        "deck" => names.id(name).filter(|id| *id < 0),
        _ => None,
    }?;
    if id < 0 {
        let name = names.archetypes().iter().find(|(of, _)| *of == id).map(|(_, name)| name.clone())?;
        let description = book.archetypes.0.iter().find(|(k, _)| *k == name).map(|(_, v)| v.clone());
        return Some(Topic { id, name, description: description.unwrap_or_default(), card: None });
    }
    let card = by_id(id)?;
    let text = if kotlin::is_blank(&card.description) { "No card text.".to_string() } else { card.description.clone() };
    Some(Topic { id, name: card.name.clone(), description: text, card: Some(card) })
}

/// A place in the guide that names a card (`GuidePassage`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    /// The section, chapter or cover it is in.
    pub group: String,
    /// What that is called.
    pub heading: String,
    /// Where it lands.
    pub destination: String,
    /// The words round the name.
    pub excerpt: String,
}

/// `guidePassages`: where the guide names `id`. A name said twice in one paragraph is one landing, and a heading has its own.
#[must_use]
pub fn passages(book: &GuideBook, mentions: &[GuideCardMention], id: i32) -> Vec<Passage> {
    let mut out: Vec<Passage> = Vec::new();
    for m in mentions.iter().filter(|m| m.card_id == id) {
        let chapter = book.chapters.iter().rfind(|c| c.id == m.chapter_id);
        let section = chapter.and_then(|c| c.sections.iter().find(|s| s.id == m.section_id));
        let group = section.map(|s| &s.id).or(chapter.map(|c| &c.id)).map_or("cover", String::as_str).to_string();
        let titles = [chapter.map(|c| c.title.as_str()), section.map(|s| s.title.as_str())];
        let titles: Vec<&str> = titles.into_iter().flatten().filter(|t| !kotlin::is_blank(t)).collect();
        let heading = titles.join(" · ");
        let or = |a: &str, b: &str| if kotlin::is_blank(a) { b.to_string() } else { a.to_string() };
        let destination = or(&m.block_id, &group);
        if out.iter().any(|p| p.destination == destination) {
            continue;
        }
        let heading = or(&heading, &book.title);
        out.push(Passage { group, heading, destination, excerpt: or(&m.excerpt, &m.name) });
    }
    out
}

/// `Drawing.mentions`: whether a picture names `id`, so a block of many rows lands on its row for the card.
#[must_use]
pub fn mentions(drawing: &Drawing, names: &GuideNames, id: i32) -> bool {
    let mut text = String::new();
    for op in drawing.flat() {
        match op {
            Op::Text(words) => {
                text.push_str(&words.text);
                text.push(' ');
            }
            Op::Artwork { name, .. } | Op::Card { name, .. } if names.id(name) == Some(id) => return true,
            _ => {}
        }
    }
    names.matches(&text).iter().any(|m| m.card_id == id)
}

#[cfg(test)]
pub(super) mod tests {
    use neue_core::ai::report::book::guide_book;
    use neue_core::ai::report::book::guide_card_index::{self, GuideCardIndex};
    use neue_core::ai::report::book::ink::{Area, Weight, Words};

    use super::*;

    /// A guide that calls a card and an archetype by short names.
    pub fn named() -> GuideBook {
        guide_book::read(Some(
            r#"{"title":"Test","chapters":[{"id":"plan","title":"Game plan","summary":"Start with Kettle.","sections":[
              {"id":"first","title":"Going first","blocks":[
                {"type":"text","text":"Set Kettle. Save Kettle for later.","id":"set"},
                {"type":"text","text":"Activate [[Kettle Orchard]].","id":"activate"}]},
              {"id":"second","title":"Going second","blocks":[
                {"type":"text","text":"Use Kettle against Moths.","id":"later"}]}]}],
              "cardAliases":{"Kettle":"Kettle Orchard","Moths":"Paper Moths"},
              "archetypes":{"Paper Moths":"A Rank 3 deck."}}"#,
        ))
        .expect("a guide")
    }

    /// Its names.
    pub fn index(book: &GuideBook) -> GuideCardIndex<'_> {
        guide_card_index::build(book, &[], &|name: &str| (name == "Kettle Orchard").then_some(15)).expect("the names")
    }

    #[test]
    fn a_card_is_found_in_chapters_sections_and_words_once_a_landing() {
        let book = named();
        let index = index(&book);
        let all = index.mentions().expect("mentions");
        let card = passages(&book, &all, 15);
        let of = |f: fn(&Passage) -> &String| card.iter().map(f).map(String::as_str).collect::<Vec<_>>();
        assert_eq!(of(|p| &p.destination), ["plan", "set", "activate", "later"]);
        assert_eq!(of(|p| &p.group), ["plan", "first", "first", "second"]);
        assert_eq!((card[0].heading.as_str(), card[1].heading.as_str()), ("Game plan", "Game plan · Going first"));
        assert_eq!(card[2].excerpt, "Activate Kettle Orchard.");
        assert_eq!(passages(&book, &all, index.archetypes()[0].0)[0].destination, "later");
        assert!(passages(&book, &all, 100).is_empty());
    }

    #[test]
    fn a_block_of_many_rows_is_found_by_its_art_or_its_wrapped_words() {
        let book = named();
        let names = index(&book).into_names();
        let words = |text: &str, baseline| {
            let (x, size, gray, tracking) = (0.0, 16.0, 0.0, 0.0);
            Op::Text(Words { text: text.into(), x, baseline, size, weight: Weight::Regular, gray, tracking })
        };
        let drawing = |ops| Drawing { width: 352.0, height: 72.0, ops };
        let art = drawing(vec![Op::Artwork { name: "Kettle Orchard".into(), area: Area::new(0.0, 0.0, 52.0, 52.0) }]);
        let text = drawing(vec![words("Against Paper", 16.0), words("Moths", 40.0)]);
        assert_eq!([mentions(&art, &names, 15), mentions(&art, &names, -1)], [true, false]);
        assert_eq!([mentions(&text, &names, -1), mentions(&text, &names, 15)], [true, false]);
    }

    #[test]
    fn a_name_opens_its_card_and_an_archetype_what_the_guide_says_of_it() {
        let book = named();
        let names = index(&book).into_names();
        let none = |_: &str| None;
        let of = |tag: &str| topic(&book, &names, tag, &none, &|_| None);
        assert_eq!(of("entry:-1").expect("an archetype").description, "A Rank 3 deck.");
        assert_eq!(of("deck:Paper Moths").expect("an archetype").id, -1);
        for closed in ["deck:Kettle Orchard", "entry:x", "link:plan", "entry:15", "check:a:0"] {
            assert_eq!(of(closed), None, "{closed}");
        }
    }
}
