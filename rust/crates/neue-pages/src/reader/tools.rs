//! `Guide tools`, the reader's More (`BookReader.kt`): what can be done with a guide besides reading it.

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::chrome::sync_status;
use super::earlier;
use super::exports::{self, Kind};
use super::item::OPEN;
use super::page::{DESIGN, EDIT, OWN, PASS, PUBLISH, REVIEWS, Reader, STYLE, SUGGEST, TAGLINE, TEACHING, UPDATE};
use super::shelf::Books;
use crate::present::holder;
use crate::shell::{After, App, Dialog, Drawn, PageId};
use crate::sync;

/// `openGuideHome`, from the reader.
///
/// # Errors
///
/// There is no page to open, in the words said to the person.
pub fn open_guide(app: &mut App, deck: &str) -> Result<(), String> {
    exports::open(app, deck, None, false)
}

const CLOSE: &str = "tools:close";
/// What each of the reader's own rows is called, here and on the reader.
const ASKS: [&str; 12] =
    [earlier::OPEN, OWN, EDIT, SUGGEST, UPDATE, PUBLISH, STYLE, REVIEWS, PASS, TEACHING, OPEN, COPIES];

/// The dialog, for the guide open now: what is asked of the reader is done by the reader, once this has gone.
#[allow(clippy::struct_excessive_bools)] // What the reader is doing, each on its own.
pub struct Tools {
    deck: String,
    pages: bool,
    book: bool,
    compact: bool,
    short: bool,
    /// Whether Update stands in the bar.
    update: bool,
    authoring: bool,
    suggesting: bool,
    stale: bool,
    /// Whether earlier versions of its chapters are kept.
    earlier: bool,
    /// Whether the reader shows which words are the person's; none where that is not known.
    own: Option<bool>,
    /// Whether there are highlights or notes of the person's to ask about.
    marked: bool,
    /// Whether they are to be in the file: off each time this opens.
    marks: bool,
}

impl Tools {
    /// For `reader`'s guide, in the window as it is.
    pub fn new(app: &App, reader: &Reader, kit: &Kit, drawn: &Drawn<'_>) -> Self {
        let room = reader.bar(kit, drawn.size.0);
        Tools {
            deck: reader.deck.clone(),
            pages: reader.has_pages(),
            book: reader.book.is_some(),
            compact: room.compact,
            short: room.short,
            update: room.update,
            authoring: reader.authoring(),
            suggesting: reader.suggesting,
            stale: reader.stale(),
            earlier: earlier::any(app, &reader.deck),
            own: reader.own.is_some().then_some(reader.show_own),
            marked: reader.book.as_ref().is_some_and(|book| exports::has_marks(app, &reader.deck, book)),
            marks: false,
        }
    }
}

/// `ExportMarks`: whether the PDF and the HTML carry the person's own highlights and notes.
fn include(kit: &Kit, on: bool) -> Node {
    let words = "Include my highlights and notes";
    let press = Press::labelled(MARKS, words).caption(if on { "Turn off" } else { "Turn on" });
    let row = vec![kit.words(words, false, false).weighted(1.0, true), kit.toggle(on, words, false).pressing(press)];
    Node::row(0, Bias::CENTER, row).with(Modifier::FillMaxWidth)
}

impl Dialog for Tools {
    fn title(&self, _: &App) -> String {
        "Guide tools".into()
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let plain = ActionStyle::default();
        let opens = ActionStyle { opens: true, ..plain };
        let act = |words: &str, name: &str, style| kit.action(words, style).pressing(Press::new(name));
        let group = |title: &str, words: Vec<Node>| {
            let line = Node::flow_plain(0, 0, words).with(Modifier::FillMaxWidth);
            Node::column(0, Bias::START, vec![kit.label(title, true), line])
        };
        let mut writing = Vec::new();
        if self.compact && self.pages {
            if self.short && !self.authoring && !self.suggesting {
                writing.push(act("Edit", EDIT, plain));
            }
            if !self.authoring {
                writing.push(act(if self.suggesting { "Stop suggesting" } else { "Suggest" }, SUGGEST, plain));
            }
            if !self.update {
                writing.push(act(if self.stale { "Update (!)" } else { "Update" }, UPDATE, plain));
            }
        }
        writing.push(act("Writing style", STYLE, opens));
        if self.pages {
            writing.push(act("Review Center", REVIEWS, opens));
            writing.push(act("Writing pass", PASS, opens));
            if let Some(shown) = self.own {
                writing.push(act(if shown { "Hide what is yours" } else { "Show what is yours" }, OWN, plain));
            }
        }
        // Whoever has no Ai at hand gets their words back too.
        if self.earlier {
            writing.push(act("Earlier versions", earlier::OPEN, opens));
        }
        if app.settings().ai.enabled {
            writing.push(act("Teaching notes", TEACHING, opens));
        }
        let mut column = vec![group("Writing", writing)];
        if self.book {
            let opening = exports::opening(app).is_some();
            let primary = ActionStyle { primary: true, disabled: opening, ..plain };
            let open = Press::new(OPEN).unless(opening, None);
            let open = kit.action(if opening { "Opening\u{2026}" } else { "Open guide" }, primary).pressing(open);
            // `CoverActions`, whose words stand apart and begin at the line's start.
            let cover = [open, act("Guide design", DESIGN, opens), act("Edit key tagline", TAGLINE, opens)];
            let cover = cover.map(|word| word.outside(vec![kit.flush_start()]));
            let cover = Node::flow_plain(kit.px(16.0), 0, cover.into());
            column.push(Node::column(0, Bias::START, vec![kit.label("Cover", true), cover]));
            let making = exports::making(app);
            let called = Kind::ALL.iter().find(|(kind, ..)| Some(*kind) == making).map(|(_, words, _)| *words);
            let why = called.map(|words| format!("Preparing {words}"));
            let file = |(kind, words, about): &(Kind, &str, &str)| {
                let style = ActionStyle { disabled: making.is_some(), opens: Some(*kind) == making, ..plain };
                let press = Press::new(format!("{KEEP}{words}")).caption(*about);
                kit.action(words, style).pressing(press.unless(making.is_some(), why.as_deref()))
            };
            let mut export: Vec<Node> = Kind::ALL.iter().map(file).collect();
            if self.pages {
                export.push(act("Make a deck profile", PROFILE, opens));
            }
            if self.compact {
                export.push(act("Publish", PUBLISH, opens));
            }
            let mut export = group(if self.compact { "Export and publish" } else { "Export" }, export);
            if self.marked {
                export.children.insert(1, include(kit, self.marks));
            }
            column.push(export);
        }
        column.push(sync_status(kit, app, &self.deck));
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, column).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        let kept = name.strip_prefix(KEEP).and_then(|words| Kind::ALL.iter().find(|(_, of, _)| *of == words));
        if let Some((kind, ..)) = kept {
            exports::deliver(app, &self.deck, *kind, self.marks);
            return After::Stays;
        }
        if name == MARKS {
            self.marks = !self.marks;
            return After::Stays;
        }
        if name == SYNC_NOW {
            sync::sync_now(app);
            return After::Stays;
        }
        if name == PROFILE {
            // The talk open there is written first: the page may be left for good. One that could not be stays where it is, and
            // why is said (Kotlin's Guide tools close and say nothing).
            if let Some(why) = holder::kept_now(app) {
                app.note(why);
                return After::Closes;
            }
            super::page::leave(app, &self.deck);
            app.go(PageId::Present, Some(self.deck.clone()));
        }
        if ASKS.contains(&name) || name == DESIGN || name == TAGLINE {
            app.with(|books: &mut Books, _| books.asked = Some(name.to_string()));
        }
        After::Closes
    }
}

const KEEP: &str = "tools:keep:";
/// Its switch for the person's highlights and notes.
const MARKS: &str = "tools:marks";
const PROFILE: &str = "tools:profile";
/// The reader's Sync now.
pub(super) const SYNC_NOW: &str = "reader:sync-now";
/// Its Review copies, which closes Guide tools first.
pub(super) const COPIES: &str = "reader:copies";
