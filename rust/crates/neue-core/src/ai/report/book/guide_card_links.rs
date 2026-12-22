//! `core/ai/report/book/GuideCardLinks.kt`: one export's names as links to their cards, and the details of the cards named.
//!
//! Parity lane: `guide-export`.

use std::cell::{Cell, RefCell};
use std::fmt::Write as _;

use super::guide_book::GuideBook;
use super::guide_card_index::{self, GuideCardIndex};
use super::svg_ink::{attr, esc};
use crate::ai::{text_of, units};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::Failure;
use crate::model::card::{Attribute, Card};

/// `GuideCardLinks`: only names which appeared in the export acquire entries.
pub struct GuideCardLinks<'a> {
    book: &'a GuideBook,
    cards: Vec<Card>,
    index: GuideCardIndex<'a>,
    used: RefCell<Vec<i32>>,
    serial: Cell<i32>,
}

fn stat(value: i32) -> String {
    if value < 0 { "?".to_string() } else { value.to_string() }
}

/// A card's stats in one line.
fn details(card: &Card) -> String {
    let mut all = Vec::new();
    if card.attribute != Attribute::Unknown {
        all.push(card.attribute.name().to_string());
    }
    all.extend(card.race.clone().filter(|r| !kotlin::is_blank(r)));
    let rank = if kotlin::lowercase(&card.frame_type).contains("xyz") { "Rank" } else { "Level" };
    all.extend(card.level.map(|l| format!("{rank} {l}")));
    all.extend(card.link_value.map(|l| format!("Link {l}")));
    if !card.link_markers.is_empty() {
        all.push(card.link_markers.join(", "));
    }
    all.extend(card.pendulum_scale.map(|s| format!("Scale {s}")));
    all.extend(card.atk.map(|v| format!("ATK {}", stat(v))));
    all.extend(card.def.map(|v| format!("DEF {}", stat(v))));
    all.push(format!("{:0>8}", card.id.0.to_string()));
    all.join(" \u{b7} ")
}

impl<'a> GuideCardLinks<'a> {
    /// `GuideCardLinks(book, other, card)`.
    ///
    /// # Errors
    ///
    /// A block kept as it was that kotlinx cannot write.
    pub fn new(book: &'a GuideBook, other: &[String], card: &dyn Fn(&str) -> Option<Card>) -> Result<Self, Failure> {
        let cards: RefCell<Vec<Card>> = RefCell::default();
        let index = guide_card_index::build(book, other, &|name| {
            let card = card(name)?;
            let id = card.id.0;
            let mut held = cards.borrow_mut();
            // Of two names with one card, the last answer stands.
            match held.iter_mut().find(|c| c.id == card.id) {
                Some(same) => *same = card,
                None => held.push(card),
            }
            Some(id)
        })?;
        Ok(Self { book, cards: cards.into_inner(), index, used: RefCell::default(), serial: Cell::new(0) })
    }

    fn family(&self, id: i32) -> Option<&str> {
        self.index.archetypes().iter().find(|(k, _)| *k == id).map(|(_, name)| name.as_str())
    }

    fn card(&self, id: i32) -> Option<&Card> {
        self.cards.iter().find(|c| c.id.0 == id)
    }

    fn info(&self, id: i32, picture: &dyn Fn(&str) -> String) -> Element {
        let entry = |name: &str, kind: &str, details: &str, text: &str, picture: &str| {
            let mut o = Object::default();
            o.put("id", Element::literal(id.to_string()));
            for (key, value) in
                [("name", name), ("type", kind), ("details", details), ("text", text), ("picture", picture)]
            {
                o.put(key, Element::string(value));
            }
            Element::Object(o)
        };
        if let Some(family) = self.family(id) {
            let said = self.book.archetypes.0.iter().find(|(k, _)| k == family).map_or("", |(_, v)| v);
            return entry(family, "Archetype", "In this guide", said, "");
        }
        self.card(id)
            .map_or(Element::Null, |c| entry(&c.name, &c.type_name, &details(c), &c.description, &picture(&c.name)))
    }

    /// `catalog(picture)`: the details of every card named, as data a script reads; `picture` gives its picture's id.
    #[must_use]
    pub fn catalog(&self, picture: &dyn Fn(&str) -> String) -> String {
        let used = self.used.borrow();
        if used.is_empty() {
            return String::new();
        }
        let all = Element::Array(used.iter().map(|id| self.info(*id, picture)).collect());
        let data = json::write(&all).unwrap_or_default();
        let data = data.replace('<', "\\u003c").replace('>', "\\u003e").replace('&', "\\u0026");
        format!(r#"<script type="application/json" id="cg-catalog">{data}</script>"#)
    }

    fn attributes(&self, id: i32) -> String {
        let mut used = self.used.borrow_mut();
        if !used.contains(&id) {
            used.push(id);
        }
        self.serial.set(self.serial.get() + 1);
        let title = self.family(id).or_else(|| self.card(id).map(|c| c.name.as_str())).unwrap_or_default();
        format!(
            r#"class="cg-mention" data-card-id="{id}" role="button" tabindex="0" id="cg-ref-{}" aria-haspopup="dialog" aria-label="{}""#,
            self.serial.get(),
            attr(title)
        )
    }

    /// `wrap(name, html, tag)`: a link round what the renderer wrote.
    pub(super) fn wrap(&self, name: &str, html: &str, tag: &str) -> String {
        match self.index.id(name) {
            Some(id) => format!("<{tag} {}>{html}</{tag}>", self.attributes(id)),
            None => html.to_string(),
        }
    }

    /// `words(text, svg)`: every name in the words a link, all the original words escaped.
    #[must_use]
    pub fn words(&self, text: &str, svg: bool) -> String {
        let tag = if svg { "tspan" } else { "span" };
        let all = units(text);
        let part = |from: usize, to: usize| esc(&text_of(&all[from..to]));
        let (mut out, mut start) = (String::new(), 0);
        for m in self.index.matches(text) {
            out.push_str(&part(start, m.start));
            let _ = write!(out, "<{tag} {}>{}</{tag}>", self.attributes(m.card_id), part(m.start, m.end));
            start = m.end;
        }
        out + &part(start, all.len())
    }
}
