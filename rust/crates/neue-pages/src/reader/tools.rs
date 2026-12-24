//! `Guide tools`, the reader's More (`BookReader.kt`): what can be done with a guide besides reading it.

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::chrome::sync_status;
use super::exports::{self, Kind};
use super::item::OPEN;
use super::page::{DESIGN, EDIT, PASS, PUBLISH, REVIEWS, Reader, STYLE, SUGGEST, TAGLINE, TEACHING, UPDATE};
use super::shelf::Books;
use crate::present::holder::Presentations;
use crate::shell::{After, App, Dialog, Drawn, PageId};
use crate::sync;

/// What needs Ai, which is not here yet.
pub fn not_here(app: &mut App, what: &str) {
    app.missing(what);
}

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
const ASKS: [&str; 10] = [EDIT, SUGGEST, UPDATE, PUBLISH, STYLE, REVIEWS, PASS, TEACHING, OPEN, COPIES];

/// The dialog, for the guide open now: what is asked of the reader is done by the reader, once this has gone.
#[allow(clippy::struct_excessive_bools)] // What the reader is doing, each on its own.
pub struct Tools {
    deck: String,
    pages: bool,
    book: bool,
    compact: bool,
    short: bool,
    authoring: bool,
    suggesting: bool,
    stale: bool,
}

impl Tools {
    /// For `reader`'s guide, in the window as it is.
    pub fn new(reader: &Reader, drawn: &Drawn<'_>) -> Self {
        let wide = drawn.size.0 as f32 / drawn.density;
        Tools {
            deck: reader.deck.clone(),
            pages: reader.has_pages(),
            book: reader.book.is_some(),
            compact: wide < 620.0,
            short: wide < 410.0,
            authoring: reader.authoring(),
            suggesting: reader.suggesting,
            stale: reader.stale(),
        }
    }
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
            if self.short && self.authoring {
                writing.push(act(if self.stale { "Update (!)" } else { "Update" }, UPDATE, plain));
            }
        }
        writing.push(act("Writing style", STYLE, opens));
        if self.pages {
            writing.push(act("Review Center", REVIEWS, opens));
            writing.push(act("Writing pass", PASS, opens));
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
            column.push(group(if self.compact { "Export and publish" } else { "Export" }, export));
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
            exports::deliver(app, &self.deck, *kind);
            return After::Stays;
        }
        if name == SYNC_NOW {
            sync::sync_now(app);
            return After::Stays;
        }
        if name == PROFILE {
            // The talk open there is written first: the page may be left for good.
            let problem = app.with(|present: &mut Presentations, _| {
                present.flush_now();
                present.save_problem.clone()
            });
            if let Some(why) = problem {
                app.note(format!("No profile was begun. {why}"));
                return After::Closes;
            }
            app.shut::<Reader>();
            app.go(PageId::Present, Some(self.deck.clone()));
        }
        if ASKS.contains(&name) || name == DESIGN || name == TAGLINE {
            app.with(|books: &mut Books, _| books.asked = Some(name.to_string()));
        }
        After::Closes
    }
}

const KEEP: &str = "tools:keep:";
const PROFILE: &str = "tools:profile";
/// The reader's Sync now.
pub(super) const SYNC_NOW: &str = "reader:sync-now";
/// Its Review copies, which closes Guide tools first.
pub(super) const COPIES: &str = "reader:copies";
