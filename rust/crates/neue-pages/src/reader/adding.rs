//! A guide written by hand: its first chapter, another paragraph, another chapter; and the ways to give it to somebody.

use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::own_words::Spot;
use neue_core::json::{self, Element, Object};
use neue_core::{kotlin, kotlinx};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::editors::{lines, of_lines, one, plain, spaced};
use super::exports::{self, Kind};
use super::page::{EDIT, PUBLISH};
use super::shelf::{self, Books};
use super::{editing, editors};
use crate::desk::Input;
use crate::library::new_id;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Field};

const UNREADABLE: &str = "The guide's file is there, and this version of Neue cannot read it. Nothing was written.";

/// Where words written by hand go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Where {
    /// A chapter of its own, at the end: the first one begins the guide, called by the deck's name.
    Chapter(String),
    /// The end of the chapter with this id.
    Paragraph(String),
}

/// `text` written at the end of the guide of `deck`, in a chapter called `title` where it begins one. Everything else of the file
/// is left as it is.
///
/// # Errors
///
/// It cannot be done without writing over something, in the words said to the person.
pub fn add(app: &App, deck: &str, at: &Where, title: &str, text: &str) -> Result<(), String> {
    app.books.with(|| held(app, deck, at, title, text))
}

fn held(app: &App, deck: &str, at: &Where, title: &str, text: &str) -> Result<(), String> {
    let file = guide_book::path(deck);
    let raw = match (shelf::read(app, &file), at) {
        (Some(raw), _) => raw,
        (None, Where::Chapter(called)) if !shelf::there(app, &file) => {
            let seed = GuideBook { title: called.clone(), ..kotlinx::constant::<GuideBook>(r#"{"title":""}"#) };
            guide_book::write(&seed).map_err(|_| UNREADABLE)?
        }
        _ => return Err(UNREADABLE.to_string()),
    };
    let read = |raw: &str| guide_book::read(Some(raw)).map(|book| book.with_ids());
    let book = read(&raw).ok_or(UNREADABLE)?;
    let Ok(Element::Object(mut root)) = json::parse(&raw) else { return Err(UNREADABLE.to_string()) };
    let block = new_id();
    // What is written here by hand is the person's own, and Ai leaves it so (B1707).
    let mut wrote = vec![(Spot::Block(block.clone()), text)];
    let paragraph = object(&[("type", "text"), ("id", &block), ("text", text)]);
    let mut chapters = items(&root, "chapters")?;
    match at {
        Where::Chapter(_) => {
            let mut section = object(&[("id", &new_id()), ("title", "")]);
            section.put("blocks", Element::Array(vec![Element::Object(paragraph)]));
            let id = new_id();
            let mut chapter = object(&[("id", &id), ("title", title)]);
            wrote.push((Spot::Chapter(id), title));
            chapter.put("sections", Element::Array(vec![Element::Object(section)]));
            chapters.push(Element::Object(chapter));
        }
        Where::Paragraph(id) => {
            let gone = "That chapter is not there any more. Copy your words, and open the guide again.";
            let place = book.chapters.iter().position(|c| c.id == *id).ok_or(gone)?;
            let Some(Element::Object(chapter)) = chapters.get_mut(place) else { return Err(gone.to_string()) };
            let mut sections = items(chapter, "sections")?;
            if sections.is_empty() {
                sections.push(Element::Object(object(&[("id", &new_id()), ("title", "")])));
            }
            let Some(Element::Object(last)) = sections.last_mut() else { return Err(gone.to_string()) };
            let mut blocks = items(last, "blocks")?;
            blocks.push(Element::Object(paragraph));
            last.put("blocks", Element::Array(blocks));
            chapter.put("sections", Element::Array(sections));
        }
    }
    root.put("chapters", Element::Array(chapters));
    editing::stamp(&mut root, &book);
    let result = json::write_pretty(&Element::Object(root)).map_err(|_| UNREADABLE)?;
    let written = read(&result).is_some_and(|book| {
        let mut blocks = book.chapters.iter().flat_map(|c| &c.sections).flat_map(|s| s.blocks.0.iter());
        blocks.any(|b| b.id() == block)
    });
    if !written {
        return Err(UNREADABLE.to_string());
    }
    editing::note_own(app, deck, &wrote)?;
    shelf::write(app, &file, &result)
}

fn object(fields: &[(&str, &str)]) -> Object {
    let mut own = Object::default();
    for (key, said) in fields {
        own.put(*key, Element::string(*said));
    }
    own
}

/// What `of` holds under `key`: nothing where there is none, and never something that is no list written over.
fn items(of: &Object, key: &str) -> Result<Vec<Element>, String> {
    match of.get(key) {
        None => Ok(Vec::new()),
        Some(Element::Array(all)) => Ok(all.clone()),
        Some(_) => Err(UNREADABLE.to_string()),
    }
}

// ---- writing it -------------------------------------------------------------------------------------------------------

const TITLE: &str = "adding:title";
const TEXT: &str = "adding:text";
const SAVE: &str = "adding:save";
const CANCEL: &str = "adding:cancel";
const KEEP: &str = "adding:keep";
const DISCARD: &str = "adding:discard";

/// What is written by hand, before it is in the guide.
pub(super) struct Adding {
    deck: String,
    at: Where,
    /// Nothing is written in this guide yet.
    first: bool,
    title: String,
    text: String,
    writing: Option<Writing>,
    confirm: bool,
    problem: Option<String>,
}

impl Adding {
    pub fn new(deck: &str, at: Where, first: bool) -> Self {
        let title = if first { "How I play it" } else { "" };
        // The words themselves, unless a chapter has no name yet.
        let named = first || matches!(at, Where::Paragraph(_));
        let writing = if named { Writing::new(TEXT, "", true) } else { Writing::new(TITLE, "", false) };
        Adding {
            deck: deck.to_string(),
            at,
            first,
            title: title.to_string(),
            text: String::new(),
            writing: Some(writing),
            confirm: false,
            problem: None,
        }
    }

    fn chapter(&self) -> bool {
        matches!(self.at, Where::Chapter(_))
    }

    /// Why it cannot be saved yet.
    fn missing(&self) -> Option<&'static str> {
        if self.chapter() && kotlin::is_blank(&self.title) {
            Some("Give the chapter a name first")
        } else if kotlin::is_blank(&self.text) {
            Some("Write something first")
        } else {
            None
        }
    }

    fn save(&mut self, app: &mut App) -> After {
        if self.confirm || self.missing().is_some() {
            return After::Stays;
        }
        let (title, text) = (kotlin::trim(&self.title), kotlin::trim(&self.text));
        let saved = editing::free(app, &self.deck, editors::DESK_UPDATES)
            .and_then(|()| add(app, &self.deck, &self.at, title, text));
        shelf::changed(app);
        match saved {
            Ok(()) => {
                if self.first {
                    // It goes on being written: the ways to add to it are out.
                    app.with(|books: &mut Books, _| books.asked = Some(EDIT.to_string()));
                }
                app.note("Guide saved");
                After::Closes
            }
            Err(why) => {
                self.problem = Some(why);
                After::Stays
            }
        }
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = self.writing.as_mut().filter(|_| !self.confirm) else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done if writing.name == TITLE => self.writing = Some(Writing::new(TEXT, &self.text, true)),
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                let said = writing.field.text().to_string();
                *(if writing.name == TITLE { &mut self.title } else { &mut self.text }) = said;
                self.problem = None;
            }
        }
        true
    }
}

impl Dialog for Adding {
    fn title(&self, _: &App) -> String {
        match (&self.at, self.first) {
            (Where::Paragraph(_), _) => "A new paragraph",
            (Where::Chapter(_), true) => "Your first chapter",
            (Where::Chapter(_), false) => "A new chapter",
        }
        .to_string()
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let mut column = Vec::new();
        if self.confirm {
            column.push(kit.words("Discard what you wrote?", false, false));
            return Some(spaced(kit, column));
        }
        column.extend(self.problem.as_deref().map(|why| kit.words(why, true, false)));
        if self.chapter() {
            let said = parts::written(self.writing.as_ref(), TITLE, &self.title);
            column.push(one(kit, TITLE, "Chapter", said, "What it is about"));
        }
        let label = if self.first { "First paragraph" } else { "Paragraph" };
        let said = parts::written(self.writing.as_ref(), TEXT, &self.text);
        let field = lines(kit, app, (TEXT, label), said, "Write here", of_lines(kit, (4, 12)));
        let label = kit.nu_text(label, Role::Label, kit.colors.ink, Some(1), TextAlign::Left);
        column.push(Node::column(kit.px(8.0), Bias::START, vec![label, field]).with(Modifier::FillMaxWidth));
        Some(spaced(kit, column))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        if self.confirm {
            let keep = kit.action("Keep writing", primary).pressing(Press::new(KEEP));
            return vec![plain(kit, "Discard it", DISCARD), keep];
        }
        let off = self.missing();
        let save = ActionStyle { disabled: off.is_some(), ..primary };
        vec![
            plain(kit, "Cancel", CANCEL),
            kit.action("Save", save).pressing(Press::new(SAVE).unless(off.is_some(), off)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            TITLE => self.writing = Some(Writing::new(TITLE, &self.title, false)),
            TEXT => self.writing = Some(Writing::new(TEXT, &self.text, true)),
            CANCEL if !kotlin::is_blank(&self.text) => self.confirm = true,
            CANCEL | DISCARD => return After::Closes,
            KEEP => self.confirm = false,
            SAVE => return self.save(app),
            _ => {}
        }
        After::Stays
    }

    fn back(&mut self, _: &mut App) -> bool {
        self.confirm |= !kotlin::is_blank(&self.text);
        self.confirm
    }

    fn saves(&mut self, app: &mut App) -> Option<After> {
        Some(self.save(app))
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.takes(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        !self.confirm && parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}

// ---- giving it to somebody --------------------------------------------------------------------------------------------

const PAGE: &str = "share:page";
const PAPER: &str = "share:paper";
const LINK: &str = "share:link";
const CLOSE: &str = "share:close";

/// The ways to give a guide to somebody who may not have Neue, by what they would do with it.
pub(super) struct Share {
    pub deck: String,
}

impl Dialog for Share {
    fn title(&self, _: &App) -> String {
        "Share the guide".to_string()
    }

    fn width(&self) -> f32 {
        520.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let making = exports::making(app).is_some();
        let way = |words: &str, name: &str, does: &str, off: Option<&str>| {
            let style = ActionStyle { opens: true, disabled: off.is_some(), ..ActionStyle::default() };
            let press = Press::new(name).unless(off.is_some(), off);
            let word = kit.action(words, style).pressing(press).outside(vec![kit.flush_start()]);
            Node::column(0, Bias::START, vec![word, kit.words(does, false, true)]).with(Modifier::FillMaxWidth)
        };
        let busy = making.then_some("Being made");
        let ways = vec![
            way(
                "A file that opens in any browser",
                PAGE,
                "On a phone too, with the pictures inside. Send it as you would a photo: your friend needs nothing else.",
                busy,
            ),
            way("A PDF", PAPER, "To print, or to send.", busy),
            way(
                "A link that anyone can open",
                LINK,
                "The guide on the web. It needs a place of your own at GitHub, set up once in Settings \u{203a} Sharing & \
                 integrations \u{203a} Published guide.",
                None,
            ),
            kit.words("Your notes and highlights stay with you, whichever you choose.", false, false),
            kit.words("Slides, and a file for another Neue, are in More\u{2026}", false, true),
        ];
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, ways).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            PAGE => exports::deliver(app, &self.deck, Kind::Html, false),
            PAPER => exports::deliver(app, &self.deck, Kind::Pdf, false),
            LINK => app.with(|books: &mut Books, _| books.asked = Some(PUBLISH.to_string())),
            _ => {}
        }
        After::Closes
    }
}
