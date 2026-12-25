//! Cards chosen for a slide (`CardPicker.kt`): the presentation's deck first, any card by its name or by what it says, one or
//! many, in the order they are picked.

use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::present::present_model::{DeckSnapshot, Element};
use neue_core::search::card_filter::CardFilter;
use neue_core::search::search_query::SearchScope;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use crate::builder::CARD_RATIO;
use crate::desk::Input;
use crate::faces::{self, Shown, Slot};
use crate::parts::{self, Writing, Wrote};
use crate::present::actions;
use crate::present::holder::Presentations;
use crate::present::stand::Place;
use crate::shell::{After, App, Dialog, Field};

const FIND: &str = "present:cards:find";
const PICK: &str = "present:cards:pick:";
const CLEAR: &str = "present:cards:clear";
const DONE: &str = "present:cards:done";
/// The cards, which run on under the field.
const LIST: &str = "scroll:dialog:present:cards";

/// How many a search shows, from how many letters on it searches, how high the cards stand and the least a card is wide, in dp.
const FOUND: usize = 90;
const LEAST: usize = 2;
const TALL: f32 = 420.0;
const CARD: f32 = 96.0;

/// What the cards are for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum For {
    /// A card of its own on the slide.
    New,
    /// Cards in a row.
    Row,
    /// Those of what is selected.
    Replace,
}

struct Picker {
    what: For,
    /// The element whose cards they are, and whether it holds one alone.
    of: Option<(String, bool)>,
    picked: Vec<i32>,
    query: String,
    writing: Option<Writing>,
    deck: Vec<Card>,
    /// What the search found; none before one is asked.
    found: Option<Vec<Card>>,
}

/// Opens it.
pub(super) fn open(app: &mut App, what: &For) {
    let Some(present) = app.held::<Presentations>() else { return };
    let Some(p) = present.open() else { return };
    let cards = [Element::CARD, Element::CARDS];
    let existing = actions::selected(present).into_iter().find(|e| cards.contains(&e.kind.as_str()));
    let existing = existing.filter(|_| *what == For::Replace);
    let picked = existing.map(|e| e.cards.clone()).unwrap_or_default();
    let of = existing.map(|e| (e.id.clone(), e.kind == Element::CARD));
    let ids = p.deck.as_ref().map(DeckSnapshot::distinct).unwrap_or_default();
    let mut deck: Vec<Card> = Vec::new();
    // A card held in two artworks stands once.
    for card in ids.into_iter().filter_map(|id| app.builder.cards.by_id(CardId(id))) {
        if deck.iter().all(|own| own.id != card.id) {
            deck.push(card.clone());
        }
    }
    app.scrolls.remove(LIST);
    app.open_dialog(Picker { what: what.clone(), of, picked, query: String::new(), writing: None, deck, found: None });
}

impl Picker {
    /// Whether one card is what is asked for.
    fn single(&self) -> bool {
        match self.what {
            For::New => self.picked.len() <= 1,
            For::Row => false,
            For::Replace => self.of.as_ref().is_some_and(|(_, one)| *one),
        }
    }

    fn done(&self, app: &mut App) {
        let mut picked = self.picked.clone();
        app.with(|present: &mut Presentations, _| {
            if let Some((id, one)) = &self.of {
                if *one {
                    picked.drain(..picked.len().saturating_sub(1));
                }
                actions::on_elements(present, std::slice::from_ref(id), "Cards", None, |e| Element {
                    cards: picked.clone(),
                    ..e
                });
            } else if picked.len() == 1 && self.what == For::New {
                let e = actions::new_element(present, Element::CARD);
                actions::insert_sized(present, Element { w: 400.0, h: 720.0, cards: picked, ..e }, false);
            } else if !picked.is_empty() {
                let e = actions::new_element(present, Element::CARDS);
                let e = Element { w: 1_600.0, h: 620.0, cards: picked, card_labels: true, ..e };
                actions::insert_sized(present, e, false);
            }
        });
    }

    fn takes(&mut self, app: &App, input: &Input<'_>) -> bool {
        match self.writing.as_mut().map_or(Wrote::Nothing, |writing| writing.takes(input)) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                self.query = self.writing.as_ref().map(|w| w.field.text().to_string()).unwrap_or_default();
                let words = kotlin::trim(&self.query);
                self.found = (kotlin::length(words) >= LEAST).then(|| {
                    let found =
                        app.builder.cards.search(&self.query, &CardFilter::NONE, SearchScope::Names, FOUND, || false);
                    found.cards.into_iter().cloned().collect()
                });
            }
        }
        true
    }
}

impl Dialog for Picker {
    fn title(&self, _: &App) -> String {
        match self.what {
            For::Replace => "Choose the cards",
            For::New => "Add a card",
            For::Row => "Add cards",
        }
        .into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let line =
            if self.single() { "Pick one, or several for a row." } else { "Pick them in the order they should stand." };
        Some(line.into())
    }

    fn width(&self) -> f32 {
        860.0
    }

    fn scrolls(&self) -> bool {
        false
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let (said, caret) = parts::written(self.writing.as_ref(), FIND, &self.query);
        let none = "A card's name, or text: what it says";
        let field = kit.field_typed(said, Some("Search the pool"), none, caret, None);
        let field = field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(FIND))]).named(FIND);
        let mut head = vec![field];
        let shown = self.found.as_ref().unwrap_or(&self.deck);
        if shown.is_empty() {
            let bare = kotlin::is_blank(&self.query);
            head.push(kit.words(if bare { "Type a card's name." } else { "No card matches." }, false, true));
        }
        let gap = kit.px(8.0);
        let columns = parts::columns(room, kit.px(CARD), gap);
        let (scrolled, tall) = (app.scrolled(LIST), kit.px(TALL));
        let mut top = 0;
        let mut rows = Vec::new();
        for row in shown.chunks(columns.len()) {
            let high = neue_kit::layout::kotlin_round(columns[0] as f32 / CARD_RATIO);
            let seen = top + high > scrolled - tall && top < scrolled + 2 * tall;
            top += high + gap;
            if !seen {
                rows.push(Node::space().with(Modifier::Height(high)));
                continue;
            }
            let cells = row.iter().zip(&columns).map(|(card, wide)| {
                let at = self.picked.iter().position(|id| *id == card.id.0);
                let shown =
                    Shown { copies: at.map_or(0, |at| at + 1), corner: app.builder.listed(card), ..Shown::default() };
                let slot = Slot::Slide(Place::Dialog as u8, card.id.0);
                let face = faces::face(kit, &app.faces, slot, card, *wide, high, shown);
                let dim = at.is_none() && !self.picked.is_empty();
                let face = if dim { face.outside(vec![Modifier::Alpha(0.8)]) } else { face };
                face.pressing(Press::labelled(format!("{PICK}{}", card.id.0), card.name.clone()))
            });
            rows.push(Node::row(gap, Bias::START, cells.collect()));
        }
        let list = Node::column(gap, Bias::START, rows).with(Modifier::Width(room));
        let list = list.outside(vec![Modifier::Height(tall), Modifier::VerticalScrolled(0, scrolled)]).named(LIST);
        let head = Node::column(0, Bias::START, head).with(Modifier::FillMaxWidth);
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, vec![head, list]))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let n = self.picked.len();
        let none = n == 0;
        let words = if none { "None picked".to_string() } else { format!("{n} picked") };
        let does = match self.what {
            For::Replace => "Use these",
            _ if self.single() => "Add the card",
            _ => "Add the cards",
        };
        let style = |primary: bool| ActionStyle { primary, disabled: none, ..ActionStyle::default() };
        let count = kit.label(&words, none);
        // In the middle of the actions' line.
        let count = Node::stack((Bias::START, Bias::CENTER), vec![count]).with(Modifier::Height(kit.line()));
        vec![
            count,
            kit.action("Clear", style(false)).pressing(Press::new(CLEAR).unless(none, Some("Nothing picked"))),
            kit.action(does, style(true)).pressing(Press::new(DONE).unless(none, Some("Pick a card"))),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = (name == FIND).then(|| Writing::new(FIND, &self.query, false));
        match name {
            CLEAR => self.picked.clear(),
            DONE => {
                self.done(app);
                return After::Closes;
            }
            _ => {}
        }
        if let Some(id) = name.strip_prefix(PICK).and_then(|id| id.parse::<i32>().ok()) {
            match self.picked.iter().position(|it| *it == id) {
                Some(at) => _ = self.picked.remove(at),
                None => self.picked.push(id),
            }
        }
        After::Stays
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.takes(app, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|writing| writing.field.text())
    }
}
