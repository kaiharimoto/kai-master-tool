//! `Recovered copies` (`GuideRecoveryDialog.kt`): the originals sync kept of a guide where two edits met, to read, to copy
//! from and to keep as files. It changes nothing: which they are is the sync centre's to say, never a path handed in.

use std::cell::{Ref, RefCell};

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use crate::menus::Ask;
use crate::shell::{After, App, Dialog, choosing};
use crate::sync;

/// How many of a copy's letters are shown at once, as Kotlin counts them.
const PAGE: usize = 3_000;

const COPY: &str = "recovered:copy";
const SAVE: &str = "recovered:save";
const CLOSE: &str = "recovered:close";
const FILE: &str = "recovered:file:";
const BACK: &str = "recovered:back";
const NEXT: &str = "recovered:next";
const COPY_PAGE: &str = "recovered:copy-page";

/// A copy read: where it is, and its words; none where it could not be read.
type Read = (String, Option<String>);

/// The dialog, for one deck's guide.
pub struct Recovered {
    deck: String,
    /// The one chosen; the first until one is, and again where it is gone.
    chosen: Option<String>,
    page: usize,
    said: Option<&'static str>,
    /// The one last read, so it is read once.
    read: RefCell<Option<Read>>,
}

impl Recovered {
    /// For `deck`'s guide.
    pub fn new(deck: &str) -> Self {
        Recovered { deck: deck.to_string(), chosen: None, page: 0, said: None, read: RefCell::new(None) }
    }

    fn path(&self, copies: &[String]) -> Option<String> {
        self.chosen.as_ref().filter(|path| copies.contains(path)).or(copies.first()).cloned()
    }

    /// The copy shown, and its words.
    fn shown(&self, app: &App) -> Option<Ref<'_, Read>> {
        let path = self.path(&sync::guide_recoveries(app, &self.deck))?;
        if self.read.borrow().as_ref().is_none_or(|(of, text)| *of != path || text.is_none()) {
            let bytes = app.folder.as_ref().and_then(|root| root.read(&path).ok());
            *self.read.borrow_mut() = Some((path, bytes.and_then(|bytes| String::from_utf8(bytes).ok())));
        }
        Ref::filter_map(self.read.borrow(), Option::as_ref).ok()
    }

    /// Its words, a page at a time.
    fn pages(text: &str) -> Vec<String> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let pages: Vec<String> = units.chunks(PAGE).map(String::from_utf16_lossy).collect();
        if pages.is_empty() { vec![String::new()] } else { pages }
    }
}

fn act(kit: &Kit, words: &str, name: String, style: ActionStyle) -> Node {
    kit.action(words, style).pressing(Press::new(name).unless(style.disabled, None))
}

impl Dialog for Recovered {
    fn title(&self, _: &App) -> String {
        "Recovered copies".into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some("These originals are read-only. Copy the words you need, then use Edit in the guide.".into())
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let copies = sync::guide_recoveries(app, &self.deck);
        let path = self.path(&copies);
        let plain = ActionStyle::default();
        let file = |(i, of): (usize, &String)| {
            let called = if of.contains(".notes.json/") { "Notes" } else { "Guide" };
            let on = ActionStyle { toggled: Some(Some(of) == path.as_ref()), ..plain };
            act(kit, &format!("{called} {}", i + 1), format!("{FILE}{of}"), on)
        };
        let mut column = vec![Node::flow_plain(0, 0, copies.iter().enumerate().map(file).collect())];
        column.extend(self.said.map(|said| kit.words(said, false, false)));
        match self.shown(app).as_deref() {
            None => column.push(kit.words("No recovered copies for this deck.", false, false)),
            Some((_, None)) => {
                column.push(kit.words("This copy is unavailable. Close this window and sync again.", false, false));
            }
            Some((_, Some(text))) => {
                let pages = Self::pages(text);
                let at = self.page.min(pages.len() - 1);
                if pages.len() > 1 {
                    let at_an_end = |end: bool| ActionStyle { disabled: end, ..plain };
                    let back = act(kit, "Previous", BACK.into(), at_an_end(at == 0));
                    column.push(Node::row(
                        0,
                        Bias::CENTER,
                        vec![
                            back.outside(vec![kit.flush_start()]),
                            kit.label(&format!("{} / {}", at + 1, pages.len()), false),
                            act(kit, "Next", NEXT.into(), at_an_end(at + 1 == pages.len())),
                            act(kit, "Copy page", COPY_PAGE.into(), plain),
                        ],
                    ));
                }
                let name = format!("{FILE}words:{at}:{}", path.as_deref().unwrap_or_default());
                column.push(kit.words(&pages[at], false, false).outside(vec![choosing::chooses(kit, app, name)]));
            }
        }
        Some(Node::column(kit.px(12.0), Bias::START, column).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let plain = ActionStyle::default();
        let mut out = Vec::new();
        if self.shown(app).is_some_and(|shown| shown.1.is_some()) {
            out.push(act(kit, "Copy source", COPY.into(), plain));
            out.push(act(kit, "Save JSON", SAVE.into(), ActionStyle { opens: true, ..plain }));
        }
        out.push(act(kit, "Close", CLOSE.into(), plain));
        out
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == CLOSE {
            return After::Closes;
        }
        if let Some(path) = name.strip_prefix(FILE) {
            if self.shown(app).is_none_or(|shown| shown.0 != path) {
                (self.page, self.said) = (0, None);
            }
            self.chosen = Some(path.to_string());
            return After::Stays;
        }
        let Some((path, text)) = self.shown(app).and_then(|shown| Some((shown.0.clone(), shown.1.clone()?))) else {
            return After::Stays;
        };
        let copied = |text: String| Ask::Copy { text, said: String::new() };
        match name {
            COPY => {
                app.asked.push(copied(text));
                self.said = Some("Source copied.");
            }
            SAVE => {
                let name = format!("recovered-{}", path.rsplit('/').next().unwrap_or_default());
                app.asked.push(Ask::KeepDocument { name, bytes: text.into_bytes(), missing: 0 });
            }
            BACK => self.page = self.page.saturating_sub(1),
            NEXT => self.page = (self.page + 1).min(Self::pages(&text).len() - 1),
            COPY_PAGE => {
                let pages = Self::pages(&text);
                app.asked.extend(pages.into_iter().nth(self.page).map(copied));
                self.said = Some("Page copied.");
            }
            _ => {}
        }
        After::Stays
    }
}
