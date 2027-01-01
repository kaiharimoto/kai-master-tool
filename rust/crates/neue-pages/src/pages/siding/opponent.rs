//! Who a matchup is against (`OpponentHeader`, `OpponentDialog.kt`): their faces and their name, what can be done with one
//! made here, and the dialog one is made in: a name, and three cards to know the deck by, which the name suggests.

use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_filter::CardFilter;
use neue_core::search::search_query::SearchScope;
use neue_core::siding::deck_siding::{COVERS, Matchup};
use neue_core::siding::opponent_guess;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node, kotlin_round};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;

use super::{EDIT, LINK, LOOSE, REMOVE, Sheet, UNLINK, keep, read};
use crate::builder::CARD_RATIO;
use crate::faces::{self, Shown, Slot};
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Field};
use crate::webs::{self, Webs};

/// A face over the plans, in dp.
const FACE: (f32, f32) = (34.0, 50.0);

/// Their faces, their name, and what a matchup made here can do.
pub(super) fn header(sheet: &Sheet<'_>) -> Node {
    let (kit, app, model) = (sheet.kit, sheet.app, &sheet.model);
    let known: Vec<&Card> = if let Some(deck) = model.their_deck() {
        parts::known_by(app, deck)
    } else {
        let covers = model.matchup().map(|m| m.covers.as_slice()).unwrap_or_default();
        covers.iter().filter_map(|id| app.builder.cards.by_id(*id)).collect()
    };
    // A face with neither a picture nor a name says nothing beside theirs.
    let known: Vec<&Card> = known.into_iter().filter(|c| !app.faces.nameless(Slot::Mark(c.id.0), c, FACE.0)).collect();
    let mut row = Vec::new();
    if !known.is_empty() {
        let faces = known.into_iter().map(|c| parts::small(kit, app, Slot::Mark(c.id.0), c, FACE));
        row.push(Node::row(kit.px(3.0), Bias::START, faces.collect()));
    }
    let name = format!("vs {}", model.name());
    let mut said =
        vec![kit.nu_text(&name, Role::Title, kit.colors.ink, Some(2), TextAlign::Left).is(Is::a(What::Heading))];
    let made = model.opponent().is_none() && model.matchup().is_some();
    let linked = model.linked().map(|d| d.entry.name.clone());
    if made {
        let line = linked.as_ref().map_or("No decklist linked".to_string(), |name| format!("Decklist: {name}"));
        said.push(kit.words(&line, false, true));
    }
    row.push(Node::column(0, Bias::START, said).weighted(1.0, false));
    let mut parts = vec![Node::row(kit.px(12.0), Bias::CENTER, row)];
    if made {
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let does = |words: &str, name: &str, style| kit.action(words, style).pressing(Press::new(name));
        let mut actions = vec![
            does("Name and cards", EDIT, opens),
            does(if linked.is_none() { "Link a decklist" } else { "Change decklist" }, LINK, opens),
        ];
        if linked.is_some() {
            actions.push(does("Unlink", UNLINK, ActionStyle::default()));
        }
        actions.push(does("Remove", REMOVE, ActionStyle::default()));
        let gap = kit.px(8.0);
        parts.push(Node::flow(gap, Along::Start, gap, actions));
    }
    Node::column(kit.px(10.0), Bias::START, parts)
}

const NAME: &str = "opponent:name";
const FIND: &str = "opponent:find";
const PICK: &str = "opponent:pick:";
const TAKE: &str = "opponent:take:";
const CANCEL: &str = "opponent:cancel";
const DONE: &str = "opponent:done";
/// How many cards a name suggests, and how many a search shows.
const SUGGESTED: usize = 12;
const FOUND: usize = 24;

const NO_NAME: &str = "No archetype in that name: search the pool below.";
const NO_CARD: &str = "No card by that name.";

/// Whoever listens is told the first of `cards`, as many as are taken where none is picked, or that there are none.
fn tell(app: &App, what: &str, cards: &[Card], none: &str) {
    let names: Vec<&str> = cards.iter().take(COVERS).map(|card| card.name.as_str()).collect();
    match cards.len() {
        0 => app.says(none),
        of if of > COVERS => app.says(&format!("{what}: {}, of {of}", names.join(", "))),
        _ => app.says(&format!("{what}: {}", names.join(", "))),
    }
}

/// An opponent made by hand, or changed.
pub(super) struct Opponent {
    /// The matchup being changed; none for a new one.
    start: Option<Matchup>,
    name: String,
    covers: Vec<CardId>,
    query: String,
    /// The field with the keys.
    writing: Option<Writing>,
    /// What the name suggests, and what the search found, worked out as they are typed.
    suggested: Option<Vec<Card>>,
    found: Vec<Card>,
    /// Enter in the name added it.
    over: bool,
}

impl Opponent {
    /// A new opponent called `typed`, or the one a matchup is against.
    ///
    /// The name of a new one has the keys, but for a finger's, which is not handed a keyboard over the cards it came for.
    pub(super) fn new(app: &App, start: Option<Matchup>, typed: &str) -> Self {
        let name = start.as_ref().map_or(typed.to_string(), |m| m.name.clone());
        let covers = start.as_ref().map(|m| m.covers.clone()).unwrap_or_default();
        let asked = start.is_none() && !app.builder.form.touch();
        let writing = asked.then(|| Writing::new(NAME, &name, false));
        let (query, found) = (String::new(), Vec::new());
        Opponent { start, name, covers, query, writing, suggested: None, found, over: false }
    }

    fn suggestions(&self, app: &App) -> Vec<Card> {
        self.suggested.clone().unwrap_or_else(|| self.guess(app))
    }

    fn guess(&self, app: &App) -> Vec<Card> {
        opponent_guess::suggest(kotlin::trim(&self.name), &app.builder.cards, SUGGESTED)
    }

    /// The cards it is known by: those picked, else the first of a new opponent's suggestions.
    fn taken(&self, app: &App) -> Vec<CardId> {
        if !self.covers.is_empty() || self.start.is_some() {
            return self.covers.clone();
        }
        self.suggestions(app).iter().take(COVERS).map(|c| c.id).collect()
    }

    /// The words of the field that has the keys taken in, and what they find.
    fn wrote(&mut self, app: &App, wrote: Wrote) -> bool {
        let Some(writing) = &self.writing else { return false };
        match wrote {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                let said = writing.field.text().to_string();
                if writing.name == NAME {
                    let was = (kotlin::is_blank(&self.name), self.suggestions(app));
                    self.name = said;
                    let now = self.guess(app);
                    let names = !kotlin::is_blank(&self.name);
                    if was != (!names, now.clone()) && names {
                        tell(app, "Suggested", &now, NO_NAME);
                    }
                    self.suggested = Some(now);
                } else {
                    let was = (kotlin::is_blank(&self.query), std::mem::take(&mut self.found));
                    let cards = &app.builder.cards;
                    self.found = if kotlin::is_blank(&said) {
                        Vec::new()
                    } else {
                        let found = cards.search(&said, &CardFilter::NONE, SearchScope::Names, FOUND, || false);
                        found.cards.into_iter().cloned().collect()
                    };
                    self.query = said;
                    let seeks = !kotlin::is_blank(&self.query);
                    if seeks && was != (false, self.found.clone()) {
                        tell(app, "Found", &self.found, NO_CARD);
                    }
                }
            }
        }
        true
    }

    fn turn(&mut self, id: CardId) {
        if let Some(at) = self.covers.iter().position(|c| *c == id) {
            self.covers.remove(at);
        } else if self.covers.len() < COVERS {
            self.covers.push(id);
        }
    }

    fn save(&self, app: &mut App) {
        let (name, covers) = (kotlin::trim(&self.name).to_string(), self.taken(app));
        super::fresh(app);
        let Some((deck, siding)) = read(app, |m| Some((m.me.entry.id.clone(), m.siding.clone()))) else { return };
        let matchup = match &self.start {
            // Its plans as they are now: Ai or another device may have changed them while this was open (B1311).
            Some(start) => Matchup { name, covers, ..siding.by_id(Some(&start.id)).unwrap_or(start).clone() },
            None => Matchup { id: webs::new_matchup(), name, covers, ..Matchup::default() },
        };
        let at = format!("{LOOSE}{}", matchup.id);
        keep(app, &deck, &siding.with_matchup(matchup));
        app.with(|webs: &mut Webs, _| webs.editor.selected = Some(at));
    }

    /// Cards to pick from, wrapping: a press picks one, or puts it back.
    fn choices(&self, kit: &Kit, app: &App, cards: &[Card], prefix: &str) -> Node {
        let full = self.covers.len() >= COVERS;
        let (width, height) = thumb(kit, app);
        let cells = cards.iter().map(|card| {
            let chosen = self.covers.contains(&card.id);
            let off = !chosen && full;
            let press = Press::new(format!("{prefix}{}", card.id.0))
                .caption(if chosen { "Remove" } else { "Add" })
                .unless(off, Some("Three cards already: take one out first"));
            let shown = Shown { selected: chosen, dimmed: off, corner: app.builder.plainly(card), ..Shown::default() };
            faces::face(kit, &app.faces, Slot::Foe(card.id.0), card, width, height, shown).pressing(press)
        });
        let gap = kit.px(4.0);
        Node::flow(gap, Along::Start, gap, cells.collect())
    }

    fn field(&self, kit: &Kit, name: &str, label: &str, value: &str, placeholder: &str) -> Node {
        let (said, caret) = parts::written(self.writing.as_ref(), name, value);
        let field = kit.field_typed(said, Some(label), placeholder, caret, None);
        field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(name))]).named(name)
    }
}

/// A card to pick, in pixels.
fn thumb(kit: &Kit, app: &App) -> (i32, i32) {
    let width = kit.px(if app.builder.form.touch() { 64.0 } else { 56.0 });
    (width, kotlin_round(width as f32 / CARD_RATIO))
}

impl Dialog for Opponent {
    fn title(&self, _: &App) -> String {
        if self.start.is_none() { "New opponent".into() } else { "Edit opponent".into() }
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "A name, and three cards to know the deck by: the name suggests them. Link its decklist later, if \
                     you get one.";
        Some(words.into())
    }

    fn width(&self) -> f32 {
        640.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let labelled = |label: &str, inside: Vec<Node>| {
            let mut parts = vec![kit.label(label, false)];
            parts.extend(inside);
            Node::column(0, Bias::START, parts)
        };
        let guess = kotlin::trim(&self.name);
        let suggested = self.suggestions(app);
        let mut form = vec![self.field(kit, NAME, "Name", &self.name, "The deck\u{2019}s name")];
        if !suggested.is_empty() {
            let label = format!("Suggested for \u{201c}{guess}\u{201d}");
            form.push(labelled(&label, vec![self.choices(kit, app, &suggested, PICK)]));
        } else if !guess.is_empty() {
            form.push(kit.words(NO_NAME, false, true));
        }
        let mut own = Vec::new();
        let (width, height) = thumb(kit, app);
        let picked: Vec<Node> = self
            .covers
            .iter()
            .filter_map(|id| app.builder.cards.by_id(*id).map(|card| (id, card)))
            .map(|(id, card)| {
                let press = Press::new(format!("{TAKE}{}", id.0)).caption("Remove");
                let slot = Slot::Foe(card.id.0);
                let shown = Shown { corner: app.builder.plainly(card), ..Shown::default() };
                faces::face(kit, &app.faces, slot, card, width, height, shown).pressing(press)
            })
            .collect();
        if !self.covers.is_empty() {
            own.push(Node::row(kit.px(8.0), Bias::CENTER, picked));
        } else if !self.taken(app).is_empty() {
            let line = "Nothing picked: Add the opponent takes the first three suggestions.";
            own.push(kit.words(line, false, true));
        }
        form.push(labelled(&format!("Its cards, {} of {COVERS}", self.covers.len()), own));
        let mut search = vec![self.field(kit, FIND, "Or search the pool", &self.query, "A card of theirs, by name")];
        if !kotlin::is_blank(&self.query) && self.found.is_empty() {
            search.push(kit.words(NO_CARD, false, true));
        }
        search.push(self.choices(kit, app, &self.found, PICK));
        form.push(Node::column(0, Bias::START, search));
        Some(Node::column(kit.px(24.0), Bias::START, form).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let bare = kotlin::is_blank(&self.name);
        let words = if self.start.is_none() { "Add the opponent" } else { "Save" };
        let style = ActionStyle { primary: true, disabled: bare, ..ActionStyle::default() };
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
            kit.action(words, style).pressing(Press::new(DONE).unless(bare, Some("Name the deck first"))),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        match name {
            NAME => self.writing = Some(Writing::new(NAME, &self.name, false)),
            FIND => self.writing = Some(Writing::new(FIND, &self.query, false)),
            CANCEL => return After::Closes,
            DONE => {
                self.save(app);
                return After::Closes;
            }
            _ => {
                let id = name.strip_prefix(PICK).or_else(|| name.strip_prefix(TAKE)).and_then(|id| id.parse().ok());
                if let Some(id) = id {
                    self.turn(CardId(id));
                    if let Some(card) = app.builder.cards.by_id(CardId(id)) {
                        let does = if self.covers.contains(&CardId(id)) { "added" } else { "taken out" };
                        app.says(&format!("{} {does}, {} of {COVERS}", card.name, self.covers.len()));
                    }
                }
            }
        }
        After::Stays
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(&crate::desk::Input::Typed(words)));
        self.wrote(app, wrote)
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        let input = crate::desk::Input::Key(key, false, false, false);
        if key == "enter" && self.writing.as_ref().is_some_and(|w| w.name == NAME) {
            // With no name yet it stays to be named.
            if !kotlin::is_blank(&self.name) {
                self.save(app);
                self.over = true;
            }
            return true;
        }
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(&input));
        self.wrote(app, wrote)
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(&crate::desk::Input::Query(words)));
        self.wrote(app, wrote)
    }

    fn over(&self) -> bool {
        self.over
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}
