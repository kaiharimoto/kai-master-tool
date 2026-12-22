//! `core/ai/report/book/GuideCardArt.kt`: the reflowing guide's card windows, over the same one-copy library of pictures as
//! the fixed page.
//!
//! Parity lane: `guide-export`.

use super::book_marks::{BookMark, BookMarks};
use super::guide_card_links::GuideCardLinks;
use super::ink::Area;
use super::pen;
use super::svg_ink::{Href, Library, attr, esc};
use crate::kotlin::{self, float_to_string};

/// `GuideCardArt`.
pub(super) struct GuideCardArt<'a> {
    art: Href<'a>,
    marks: BookMarks<'a>,
    back: Option<&'a str>,
    links: Option<&'a GuideCardLinks<'a>>,
    pictures: Library,
}

/// How a picture is drawn: whole, standing alone, and faded into its back.
#[derive(Debug, Clone, Copy, Default)]
struct Look {
    full: bool,
    standalone: bool,
    down: bool,
}

/// A row of pictures' own look.
#[derive(Debug, Clone, Copy)]
pub(super) struct Strip {
    /// Whole prints, else square art.
    pub full: bool,
    /// Set cards.
    pub down: bool,
    /// A card with no picture says its name.
    pub keep_missing: bool,
}

impl Default for Strip {
    fn default() -> Self {
        Self { full: true, down: false, keep_missing: false }
    }
}

/// The pictures an offline page may carry.
const OFFLINE: [&str; 3] = ["data:image/jpeg;base64,", "data:image/png;base64,", "data:image/webp;base64,"];

impl<'a> GuideCardArt<'a> {
    pub fn new(
        art: Href<'a>,
        marks: BookMarks<'a>,
        back: Option<&'a str>,
        links: Option<&'a GuideCardLinks<'a>>,
    ) -> Self {
        Self { art, marks, back, links, pictures: Library::default() }
    }

    pub fn library(&self) -> String {
        self.links.map(|l| l.catalog(&|name| self.id(name))).unwrap_or_default() + &self.pictures.html()
    }

    pub fn words(&self, text: &str) -> String {
        self.links.map_or_else(|| esc(text), |l| l.words(text, false))
    }

    pub fn mention(&self, name: &str, html: &str) -> String {
        self.links.map_or_else(|| html.to_string(), |l| l.wrap(name, html, "span"))
    }

    /// A picture's id, none for one that is not in the page: nothing is loaded from elsewhere.
    fn picture(&self, uri: Option<&str>) -> String {
        let offline = uri.filter(|u| OFFLINE.iter().any(|p| u.starts_with(p)) && !u.ends_with(','));
        offline.map(|u| self.pictures.id(u)).unwrap_or_default()
    }

    fn back(&self) -> String {
        self.picture(self.back)
    }

    fn id(&self, name: &str) -> String {
        let key = match self.marks.resolve(name) {
            Some(BookMark::Card { card, .. }) => card,
            Some(BookMark::Deck { cover, .. }) => cover,
            _ => name.to_string(),
        };
        let found = (self.art)(&key).or_else(|| if key == name { None } else { (self.art)(name) });
        self.picture(found.as_deref())
    }

    /// Only a picture standing on its own needs an accessible name.
    fn image(&self, name: &str, style: &str, look: Look) -> String {
        if kotlin::is_blank(name) {
            return String::new();
        }
        let id = self.id(name);
        if id.is_empty() {
            return String::new();
        }
        let said = attr(name);
        let alt = if look.standalone {
            format!(r#"role="img" aria-label="{said}""#)
        } else {
            r#"aria-hidden="true""#.to_string()
        };
        let crop = pen::cover_art(Area::new(0.0, 0.0, 1.0, 1.0));
        let [x, y, w, h] = [crop.x, crop.top, crop.w, crop.h].map(float_to_string);
        let transform =
            if look.full { String::new() } else { format!(r#" transform="translate({x} {y}) scale({w} {h})""#) };
        let back = if look.down { self.back() } else { String::new() };
        let overlay =
            if back.is_empty() { String::new() } else { format!(r##"<use class="cg-down" href="#{back}"/>"##) };
        format!(
            concat!(
                r#"<svg class="cg-art {style}" data-card="{said}" {alt} viewBox="0 0 1 1" preserveAspectRatio="none">"#,
                r##"<use href="#{id}"{transform}/>{overlay}</svg>"##
            ),
            style = style,
            said = said,
            alt = alt,
            id = id,
            transform = transform,
            overlay = overlay
        )
    }

    pub fn tile(&self, name: &str) -> String {
        self.image(name, "cg-tile", Look::default())
    }

    pub fn named(&self, name: &str) -> String {
        self.mention(name, &(self.image(name, "cg-inline", Look::default()) + &esc(name)))
    }

    pub fn entry(&self, name: &str) -> String {
        self.mention(name, &(self.tile(name) + &esc(name)))
    }

    /// The card back beside a page's first Set.
    pub fn set_mark(&self) -> String {
        let back = if self.marks.terms { self.back() } else { String::new() };
        if back.is_empty() {
            return back;
        }
        format!(
            r##"<svg class="cg-art cg-set" aria-hidden="true" viewBox="0 0 1 1" preserveAspectRatio="none"><use href="#{back}"/></svg>"##
        )
    }

    /// `strip(names, …)`: a row of pictures, readable with only some of them.
    pub fn strip(&self, names: &[String], how: Strip) -> String {
        let style = if how.full { "cg-print" } else { "cg-icon" };
        let look = Look { full: how.full, standalone: true, down: how.down };
        let one = |name: &String| {
            let mut item = self.image(name, style, look);
            if item.is_empty() && how.keep_missing {
                item = format!(r#"<span class="cg-no-art" title="{}">{}</span>"#, attr(name), esc(name));
            }
            if item.is_empty() { item } else { self.mention(name, &item) }
        };
        let items: String = names.iter().map(one).collect();
        if items.is_empty() { items } else { format!(r#"<span class="cg-strip">{items}</span>"#) }
    }
}
