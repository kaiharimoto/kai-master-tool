//! Who a matchup is against (`OpponentHeader`, `OpponentDialog.kt`): their faces and their name, what can be done with one
//! made here, and the dialog one is made in: a name, and three cards to know the deck by, which the name suggests.

use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_filter::CardFilter;
use neue_core::search::search_query::SearchScope;
use neue_core::siding::deck_siding::{COVERS, Matchup, SidePlan};
use neue_core::siding::opponent_guess;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node, kotlin_round};
use neue_kit::press::Press;
use neue_store::decks::StoredDeck;
use skia_safe::textlayout::TextAlign;

use super::{EDIT, JOIN, LINK, LOOSE, REMOVE, Sheet, UNLINK, keep, read};
use crate::builder::CARD_RATIO;
use crate::faces::{self, Shown, Slot};
use crate::library;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog};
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
    let mut row = Vec::new();
    if !known.is_empty() {
        let faces = known.into_iter().map(|c| parts::small(kit, app, Slot::Mark(c.id.0), c, FACE));
        row.push(Node::row(kit.px(3.0), Bias::START, faces.collect()));
    }
    let name = format!("vs {}", model.name());
    let mut said = vec![kit.nu_text(&name, Role::Title, kit.colors.ink, Some(2), TextAlign::Left)];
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
        // It joins the field where there is one, and every deck sided against that field then has it.
        let join = ActionStyle { primary: true, ..ActionStyle::default() };
        let mut actions: Vec<Node> = model.web.iter().map(|_| does("Put in the field", JOIN, join)).collect();
        actions.extend([
            does("Name and cards", EDIT, opens),
            does(if linked.is_none() { "Link a decklist" } else { "Change decklist" }, LINK, opens),
        ]);
        if linked.is_some() {
            actions.push(does("Unlink", UNLINK, ActionStyle::default()));
        }
        actions.push(does("Remove", REMOVE, ActionStyle::default()));
        let gap = kit.px(8.0);
        parts.push(Node::flow(gap, Along::Start, gap, actions));
    } else if model.name_only().is_some() {
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        parts.push(kit.action("Name and cards", opens).pressing(Press::new(EDIT)));
    }
    Node::column(kit.px(10.0), Bias::START, parts)
}

/// Whether anything is written in a matchup: a plan, a reason or a note.
fn written(m: &Matchup) -> bool {
    let plan = |p: &SidePlan| p.sided() || !kotlin::is_blank(&p.note);
    plan(&m.first) || plan(&m.second) || !kotlin::is_blank(&m.note)
}

/// The opponent the page is on, made for the deck being sided alone, put in its field: a copy of the decklist linked to it,
/// else a deck known by its name and its three cards. Its plans and all written with them stay the matchup's, which is
/// against that deck from now on. Where the deck has a plan against that one already, neither is touched: two plans for one
/// opponent, and only the first in the file would ever be read.
pub(super) fn join(app: &mut App) {
    let Some((deck, matchup, web, linked)) = read(app, |m| {
        let web = m.web?;
        let linked = m.linked().map(|d| d.entry.id.clone());
        Some((m.me.entry.id.clone(), m.matchup()?.clone(), (web.id.clone(), web.name.clone()), linked))
    }) else {
        return;
    };
    let joined = app.with(|webs: &mut Webs, app| match &linked {
        Some(list) => webs.add_from_library(app, &web.0, list),
        None => webs.by_name(app, &web.0, &matchup.name, Some(&deck)),
    });
    let id = match joined {
        Ok(id) => id,
        Err(why) => return app.note(format!("The opponent was not put in the field: {why}")),
    };
    let Some(siding) = read(app, |m| Some(m.siding.clone())) else { return };
    let other = siding.matchups.iter().find(|m| m.id != matchup.id && m.deck_id.as_deref() == Some(&*id)).cloned();
    if other.as_ref().is_some_and(written) {
        return app.note(format!(
            "This deck has a plan against \u{201c}{}\u{201d} in {} already. Remove one of the two first.",
            matchup.name, web.1
        ));
    }
    let siding = other.map_or(siding.clone(), |empty| siding.remove(&empty.id));
    let name = matchup.name.clone();
    app.with(|webs: &mut Webs, app| webs.know_by(app, &id, &matchup.covers));
    keep(app, &deck, &siding.with_matchup(Matchup { deck_id: Some(id.clone()), ..matchup }));
    app.with(|webs: &mut Webs, _| webs.editor.selected = Some(id));
    app.note(format!("\u{201c}{name}\u{201d} is in {} now.", web.1));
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

/// An opponent made by hand, or changed.
pub(super) struct Opponent {
    /// The matchup being changed; none for a new one.
    start: Option<Matchup>,
    /// The field's deck being changed, by its id, while it is known by its name alone.
    of: Option<String>,
    name: String,
    covers: Vec<CardId>,
    query: String,
    /// The field with the keys.
    writing: Option<Writing>,
    /// What the name suggests, and what the search found, worked out as they are typed.
    suggested: Option<Vec<Card>>,
    found: Vec<Card>,
}

impl Opponent {
    /// A new opponent called `typed`, or the one a matchup is against.
    pub(super) fn new(start: Option<Matchup>, typed: &str) -> Self {
        let name = start.as_ref().map_or(typed.to_string(), |m| m.name.clone());
        let covers = start.as_ref().map(|m| m.covers.clone()).unwrap_or_default();
        let (of, query, writing, suggested, found) = (None, String::new(), None, None, Vec::new());
        Opponent { start, of, name, covers, query, writing, suggested, found }
    }

    /// The same with the keys in its name.
    pub(super) fn named(self) -> Self {
        Opponent { writing: Some(Writing::new(NAME, &self.name, false)), ..self }
    }

    /// The field's `deck`, known by its name and by `covers`.
    pub(super) fn of_deck(deck: &StoredDeck, covers: Vec<CardId>) -> Self {
        let name = deck.entry.name.as_str();
        Opponent { of: Some(deck.entry.id.clone()), covers, ..Opponent::new(None, name) }
    }

    /// Whether it is one not made yet.
    fn new_one(&self) -> bool {
        self.start.is_none() && self.of.is_none()
    }

    fn suggestions(&self, app: &App) -> Vec<Card> {
        self.suggested.clone().unwrap_or_else(|| self.guess(app))
    }

    fn guess(&self, app: &App) -> Vec<Card> {
        opponent_guess::suggest(kotlin::trim(&self.name), &app.builder.cards, SUGGESTED)
    }

    /// The cards it is known by: those picked, else the first of a new opponent's suggestions.
    fn taken(&self, app: &App) -> Vec<CardId> {
        if !self.covers.is_empty() || !self.new_one() {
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
                    self.name = said;
                    self.suggested = Some(self.guess(app));
                } else {
                    let cards = &app.builder.cards;
                    self.found = if kotlin::is_blank(&said) {
                        Vec::new()
                    } else {
                        let found = cards.search(&said, &CardFilter::NONE, SearchScope::Names, FOUND, || false);
                        found.cards.into_iter().cloned().collect()
                    };
                    self.query = said;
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
        if let Some(deck) = &self.of {
            let was = app.held::<Webs>().and_then(|webs| webs.deck(deck)).map(|d| d.entry.name.clone());
            // A name left as it was is not written: a rename writes to every deck that knew it by its name.
            let renamed = was.as_ref() != Some(&name);
            let kept =
                if renamed { app.with(|webs: &mut Webs, app| webs.rename_deck(app, deck, &name)) } else { Ok(()) };
            if let Err(why) = kept {
                app.note(format!("The opponent was not changed: {why}"));
                return;
            }
            let covers: Vec<i32> = covers.iter().map(|id| id.0).collect();
            library::set_covers(app, deck, Some(covers));
            webs::reread(app);
            return;
        }
        let Some((deck, siding, web)) =
            read(app, |m| Some((m.me.entry.id.clone(), m.siding.clone(), m.web.map(|w| w.id.clone()))))
        else {
            return;
        };
        // Where the deck has a field, a new opponent is one of the field's.
        if let (None, Some(web)) = (&self.start, web) {
            match app.with(|webs: &mut Webs, app| webs.expect(app, &web, &name, Some(&deck))) {
                Ok(id) => {
                    app.with(|webs: &mut Webs, app| {
                        webs.know_by(app, &id, &covers);
                        webs.editor.selected = Some(id);
                    });
                }
                Err(why) => app.note(format!("The opponent was not added: {why}")),
            }
            return;
        }
        let matchup = match &self.start {
            Some(start) => Matchup { name, covers, ..start.clone() },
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
                .caption(format!("{} {}", if chosen { "Remove" } else { "Add" }, card.name))
                .unless(off, Some("Three cards already: take one out first"));
            let shown = Shown { selected: chosen, dimmed: off, ..Shown::default() };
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
        if self.new_one() { "New opponent".into() } else { "Edit opponent".into() }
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
            form.push(kit.words("No archetype in that name: search the pool below.", false, true));
        }
        let mut own = Vec::new();
        let (width, height) = thumb(kit, app);
        let picked: Vec<Node> = self
            .covers
            .iter()
            .filter_map(|id| app.builder.cards.by_id(*id).map(|card| (id, card)))
            .map(|(id, card)| {
                let press = Press::new(format!("{TAKE}{}", id.0)).caption(format!("Remove {}", card.name));
                let slot = Slot::Foe(card.id.0);
                faces::face(kit, &app.faces, slot, card, width, height, Shown::default()).pressing(press)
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
            search.push(kit.words("No card by that name.", false, true));
        }
        search.push(self.choices(kit, app, &self.found, PICK));
        form.push(Node::column(0, Bias::START, search));
        Some(Node::column(kit.px(24.0), Bias::START, form).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let bare = kotlin::is_blank(&self.name);
        let words = if self.new_one() { "Add the opponent" } else { "Save" };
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
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(&input));
        self.wrote(app, wrote)
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(&crate::desk::Input::Query(words)));
        self.wrote(app, wrote)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}
