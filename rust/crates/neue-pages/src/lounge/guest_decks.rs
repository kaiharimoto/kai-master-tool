//! A friend's decks (`DecksPage.kt`), kept on the host's computer so they follow them to any browser: brought as a file or a
//! `ydke://` code, built or changed here with the search the builder uses, and saved back.
//!
//! Kotlin's editor has the builder's filters beside its search; they are not here, since the builder's own are not yet (R7.13).

use neue_core::duel::lounge::lounge_brought::CODE;
use neue_core::duel::lounge::lounge_decks;
use neue_core::duel::lounge::lounge_wire::{Check, DeckDelete, DeckGet, DeckSave, LoungeWire};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::search::card_filter::CardFilter;
use neue_core::search::search_query::SearchScope;
use neue_core::ydk::ydk_codec;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;

use super::client::{AWAY, Client};
use super::guest::Asks;
use super::lobby::{called, legal_mark, of, which};
use crate::desk::Input;
use crate::faces::{self, Shown, Slot};
use crate::imports::{self, PASTED};
use crate::parts::{self, Writing, Wrote, written};
use crate::shell::{App, Field, Room};

const UPLOAD: &str = "decks:upload";
const NEW: &str = "decks:new";
const PASTE: &str = "decks:code";
const ADD: &str = "decks:add";
const EDIT: &str = "decks:edit:";
const FILE: &str = "decks:file:";
const DELETE: &str = "decks:delete:";
const NAME: &str = "decks:name";
const SAVE: &str = "decks:save";
const CANCEL: &str = "decks:cancel";
const CARD: &str = "decks:card:";
const FIND: &str = "decks:find";
const TAKE: &str = "decks:take:";
const TO: &str = "decks:to:";

/// A card of the deck, and one found, in dp.
const HELD: (f32, f32) = (54.0, 79.0);
const FOUND: (f32, f32) = (66.0, 96.0);
/// How many are found, and how long a deck stands still before it is checked.
const MOST: usize = 120;
const CHECKS_AFTER: i64 = 400;
/// Under this many dp a page has room for the search and what it finds, and no more.
const SHORT: f32 = 200.0;
/// The box what is found runs on in, there.
const ACROSS: &str = "scroll:across:found";
/// The box it stands in where there is room for it.
const FOUND_BOX: &str = "scroll:found";
/// A window narrower than this has the search under the deck, in dp.
const BESIDE: f32 = 760.0;
const PILES: [&str; 3] = ["Main deck", "Extra deck", "Side deck"];

/// A deck being built (`Editing`): its id when it is one already kept, its name and its three piles.
struct Editing {
    id: Option<String>,
    name: String,
    piles: [Vec<CardId>; 3],
    query: String,
    found: Vec<Card>,
    to_side: bool,
    stands: Stands,
    /// Its name and its text as they were last sent to be kept, until they are.
    sent: Option<(String, String)>,
    /// The answer to that is awaited.
    awaits: bool,
}

impl Editing {
    fn of(id: Option<String>, name: String, deck: Deck) -> Self {
        let piles = [deck.main, deck.extra, deck.side];
        Editing {
            id,
            name,
            piles,
            query: String::new(),
            found: Vec::new(),
            to_side: false,
            stands: Stands::Changed,
            sent: None,
            awaits: false,
        }
    }

    fn text(&self) -> Option<String> {
        let [main, extra, side] = self.piles.clone();
        ydk_codec::write(&Deck { main, extra, side }, None, None).ok()
    }

    /// The copies of a card in it, whichever artwork each is.
    fn copies(&self, card: &Card) -> usize {
        let names = card.passcodes();
        self.piles.iter().flatten().filter(|id| names.contains(id)).count()
    }
}

/// Whether what stands on the page was checked by the host's rules.
#[derive(Clone, Copy)]
enum Stands {
    Checked,
    /// It changed since the page's clock was last told.
    Changed,
    /// It has stood still since then, on that clock.
    Still(i64),
}

/// What a deck asked for whole is for, once it comes.
enum Wanted {
    Edit(String),
    File(String),
}

/// The friend's decks as they use them.
#[derive(Default)]
pub(super) struct Decks {
    editing: Option<Editing>,
    wanted: Option<Wanted>,
    /// What was pasted, its lines as they came, until the host has the deck.
    code: String,
    /// It is on its way there; and what is said once it is kept, of its lines that name no card.
    adding: bool,
    unfound: Option<String>,
    writing: Option<Writing>,
    /// The deck whose Delete was pressed once.
    pub(super) deleting: Option<String>,
    /// The connection went and is not back: nothing sent now would arrive.
    pub(super) away: bool,
}

/// Said of anything else that is pasted.
const NO_DECK: &str = "Paste a deck's ydke code, or its list of cards";
/// The same of more words than any deck has.
const TOO_LONG: &str = "That is too long for a deck. Paste its ydke code, or its list of cards";

/// Whether there is a deck in the box: a code somewhere in it, or a list of several lines.
fn may_be_a_deck(said: &str) -> bool {
    said.contains("ydke://") || kotlin::trim(said).contains('\n')
}

/// A deck in the words of a message, read here by the cards this page has, as the app itself reads what is pasted: the host is sent the deck
/// alone (B1814). Its name, its text, and what is said of the lines no card was found for.
fn in_words(app: &App, words: &str) -> Result<(String, String, Option<String>), String> {
    if words.len() > lounge_decks::MAX_TEXT {
        return Err(TOO_LONG.into());
    }
    let (parsed, name, unknown) = imports::in_words(words, &app.builder.cards).ok_or(NO_DECK)??;
    let code = kotlin::trim(words);
    let alone = code.starts_with("ydke://") && !code.contains(kotlin::is_whitespace_char);
    let written = || ydk_codec::write(&parsed.document.deck, None, None).map_err(|_| NO_DECK.to_string());
    let text = if alone { code.to_string() } else { written()? };
    Ok((name.unwrap_or_else(|| PASTED.into()), text, imports::not_found(&unknown)))
}

fn is_extra(app: &App, id: CardId) -> bool {
    app.builder.cards.by_id(id).is_some_and(Card::is_extra_deck)
}

fn act(kit: &Kit, name: impl Into<String>, words: &str, style: ActionStyle, off: Option<&str>) -> Node {
    let style = ActionStyle { disabled: off.is_some(), ..style };
    kit.action(words, style).pressing(Press::new(name).unless(off.is_some(), off))
}

fn plain() -> ActionStyle {
    ActionStyle::default()
}

fn primary() -> ActionStyle {
    ActionStyle { primary: true, ..ActionStyle::default() }
}

impl Decks {
    /// A deck's text brought in, to be kept.
    pub(super) fn brought(&self, client: &mut Client, from: &str, name: String, text: String) {
        (client.problem, client.notice) = (None, None);
        if self.away {
            client.problem = Some(format!("{AWAY}: bring {name} again when it is back"));
            return;
        }
        client.ask(LoungeWire::DeckSave(DeckSave { id: None, name, text, library: None, from: Some(from.into()) }));
    }

    /// A deck that was asked for has come: opened to be changed, or saved as a file. One just saved opens nothing.
    pub(super) fn follows(&mut self, client: &mut Client, asks: &mut Vec<Asks>) {
        if client.problem.is_some()
            && let Some(e) = &mut self.editing
        {
            e.awaits = false;
        }
        if client.problem.is_some() {
            (self.adding, self.unfound) = (false, None);
        }
        let Some(deck) = client.open_deck.take() else { return };
        if let Some(e) = &mut self.editing
            && e.id.as_ref().is_none_or(|id| *id == deck.id)
            && let Some(sent) = e.sent.take_if(|sent| kept_as(sent, &deck.name, &deck.text))
        {
            // Changed again since it was sent, it stays to be saved again, as the deck it now is.
            if (Some(&sent.0), Some(sent.1)) == (Some(&e.name), e.text()) {
                self.editing = None;
            } else {
                (e.id, e.awaits) = (Some(deck.id), false);
            }
            return;
        }
        match self.wanted.take() {
            Some(Wanted::Edit(id)) if id == deck.id => {
                self.editing = lounge_decks::read(&deck.text).map(|read| Editing::of(Some(id), deck.name, read));
            }
            Some(Wanted::File(id)) if id == deck.id => {
                asks.push(Asks::Save { name: format!("{}.ydk", deck.name), text: deck.text });
            }
            other => {
                self.wanted = other;
                if std::mem::take(&mut self.adding) {
                    self.code = String::new();
                    let said = [client.notice.take(), self.unfound.take()].into_iter().flatten().collect::<Vec<_>>();
                    client.notice = (!said.is_empty()).then(|| said.join(" "));
                }
            }
        }
    }

    /// The connection went: what was sent and not answered is to be sent again.
    pub(super) fn lost(&mut self) {
        (self.away, self.adding, self.unfound) = (true, false, None);
        if let Some(e) = &mut self.editing {
            e.awaits = false;
        }
    }

    pub(super) fn body(&self, kit: &Kit, app: &App, client: &Client, room: Room) -> Node {
        match &self.editing {
            Some(e) => self.editor(kit, app, client, e, room),
            None => super::guest::scrolled(kit, app, "scroll:decks", self.list(kit, app, client)),
        }
    }

    fn list(&self, kit: &Kit, app: &App, client: &Client) -> Node {
        let mut words = format!(
            "Kept on {}'s computer for this browser. For another one, save them as files.",
            client.lounge.host()
        );
        if !client.rules.is_empty() {
            words += &format!(" Legal marks a deck legal in {}, {}'s rules.", client.rules, client.lounge.host());
        }
        let (upload, new) = (ActionStyle { opens: true, ..primary() }, plain());
        let presses = vec![act(kit, UPLOAD, "Upload .ydk", upload, None), act(kit, NEW, "New deck", new, None)];
        let gap = kit.px(8.0);
        let none = (!may_be_a_deck(&self.code)).then_some(NO_DECK).or_else(|| self.away.then_some(AWAY));
        let none = none.or_else(|| self.adding.then_some("It is being kept"));
        let code = self.code.replace('\n', " ");
        let paste = vec![
            self.field(kit, PASTE, &code, "Paste a code or a list of cards", 420.0).weighted(1.0, false),
            act(kit, ADD, "Add", plain(), none),
        ];
        let mut rows = vec![kit.title("Your decks", false), kit.words(&words, false, true)];
        rows.extend(client.problem.as_deref().map(|why| kit.words(why, true, false)));
        rows.extend(client.notice.as_deref().map(|what| kit.words(what, true, false)));
        rows.extend([
            Node::row(gap, Bias::CENTER, presses).outside(vec![kit.flush_start()]),
            Node::row(gap, Bias::CENTER, paste).with(Modifier::FillMaxWidth),
        ]);
        if client.decks.is_empty() {
            rows.push(kit.words("No decks yet.", false, true));
        }
        for (i, d) in client.decks.iter().enumerate() {
            let mut said = vec![kit.words(&d.name, true, false)];
            said.extend(which(app, d).map(|words| kit.words(&words, false, true)));
            said.extend(d.issues.first().map(|issue| kit.words(issue, false, true)));
            let mut end: Vec<Node> = legal_mark(kit, d, &client.rules).into_iter().collect();
            end.push(kit.label(&format!("{} \u{b7} {} \u{b7} {}", d.main, d.extra, d.side), true));
            for (press, words) in [(EDIT, "Edit"), (FILE, "Save as file")] {
                end.push(of(act(kit, format!("{press}{i}"), words, plain(), None), words, &called(app, d)));
            }
            let sure = self.deleting.as_ref() == Some(&d.id);
            let (words, style) = if sure { ("Delete it?", primary()) } else { ("Delete", plain()) };
            end.push(of(act(kit, format!("{DELETE}{i}"), words, style, None), words, &called(app, d)));
            let said = Node::column(0, Bias::START, said);
            if app.builder.form.phone() {
                // What a deck can have done to it goes under its name, over as many lines as it needs.
                let gap = kit.px(4.0);
                let end = Node::flow(kit.px(12.0), Along::Start, 0, end);
                rows.push(Node::column(gap, Bias::START, vec![said, end]).with(Modifier::FillMaxWidth));
                continue;
            }
            let line: Vec<Node> = std::iter::once(said.weighted(1.0, true)).chain(end).collect();
            rows.push(Node::row(kit.px(12.0), Bias::CENTER, line).with(Modifier::FillMaxWidth));
        }
        Node::column(kit.px(16.0), Bias::START, rows).with(Modifier::FillMaxWidth)
    }

    fn field(&self, kit: &Kit, name: &str, kept: &str, empty: &str, most: f32) -> Node {
        let (said, caret) = written(self.writing.as_ref(), name, kept);
        kit.dense_typed(said, empty, caret)
            .pressing(Press::field(name))
            .outside(vec![Modifier::WidthIn(0, kit.px(most)), Modifier::FillMaxWidth])
            .named(name)
    }

    /// `DeckEditor`: the deck beside the search, or over it where there is no room for both.
    fn editor(&self, kit: &Kit, app: &App, client: &Client, e: &Editing, room: Room) -> Node {
        let gap = kit.px(12.0);
        let head = vec![
            self.field(kit, NAME, &e.name, "", 360.0).weighted(1.0, false),
            act(kit, SAVE, if e.awaits { "Saving" } else { "Save" }, primary(), self.unsaveable(e)),
            act(kit, CANCEL, "Cancel", plain(), None),
        ];
        let head = Node::row(kit.px(8.0), Bias::CENTER, head).with(Modifier::FillMaxWidth);
        // A Save refused is said beside Save, which on a phone is some screens over the deck.
        let refused = client.problem.as_deref().map(|why| kit.words(why, true, false));
        let head =
            Node::column(gap, Bias::START, std::iter::once(head).chain(refused).collect()).with(Modifier::FillMaxWidth);
        let narrow = (room.width as f32 / kit.density) < BESIDE;
        let mut deck = Vec::new();
        if let Some(checked) = client.checked.as_ref().filter(|_| !client.rules.is_empty()) {
            deck.push(standing(kit, &client.rules, &checked.issues));
        }
        let words = if app.builder.form.touch() {
            "Tap a card here to take one copy out; hold it to move it between the decks and the Side Deck."
        } else {
            "Click a card here to take one copy out; right-click moves it between the decks and the Side Deck."
        };
        deck.push(kit.words(words, false, true));
        for (i, title) in PILES.iter().enumerate() {
            deck.push(pile(kit, app, client, i, title, &e.piles[i]));
        }
        let wide = room.width as f32 / kit.density;
        let mut title = vec![kit.section("Find cards")];
        if narrow {
            // The deck lies under all that is found: a card added is seen here.
            let [main, extra, side] = [0, 1, 2].map(|i| e.piles[i].len());
            title.push(kit.label(&format!("Main {main} \u{b7} Extra {extra} \u{b7} Side {side}"), true));
        }
        let find = vec![
            Node::row(kit.px(12.0), Bias::CENTER, title),
            self.field(kit, FIND, &e.query, "A name, or text: words it says", 520.0),
            to_where(kit, e.to_side),
            Self::found(kit, app, client, e),
        ];
        // Over all that is found where the search stands over the deck, so that Save is in reach.
        let above = if narrow {
            Some(head)
        } else {
            deck.insert(0, head);
            None
        };
        let deck = Node::column(gap, Bias::START, deck).with(Modifier::FillMaxWidth);
        let find = Node::column(kit.px(10.0), Bias::START, find).with(Modifier::FillMaxWidth);
        if narrow {
            let parts = above.into_iter().chain([find, deck]).collect();
            let all = Node::column(kit.px(24.0), Bias::START, parts).with(Modifier::FillMaxWidth);
            return super::guest::scrolled(kit, app, "scroll:editor", all);
        }
        let side = kit.px((wide * 0.4).clamp(320.0, 520.0));
        let deck = super::guest::scrolled(kit, app, "scroll:editor", deck);
        let find = super::guest::scrolled(kit, app, FOUND_BOX, find).outside(vec![Modifier::Width(side)]);
        Node::row(0, Bias::START, vec![deck.weighted(1.0, true), find]).with(Modifier::FillMaxSize)
    }

    /// Where a soft keyboard leaves too little for the deck and its search, a card being looked for: the box, and what it finds
    /// in one line that runs on beside it, which can be taken with the keyboard up. None where there is room for more.
    pub(super) fn looked_for(&self, kit: &Kit, app: &App, client: &Client, room: Room) -> Option<Node> {
        let e = self.editing.as_ref()?;
        let looks = self.writing.as_ref().is_some_and(|writing| writing.name == FIND);
        if !looks || room.height as f32 / kit.density >= SHORT {
            return None;
        }
        let (across, down, gap) = (kit.px(16.0), kit.px(4.0), kit.px(6.0));
        let field = self.field(kit, FIND, &e.query, "A name, or text: words it says", 520.0);
        let top = Node::row(kit.px(16.0), Bias::CENTER, vec![field.weighted(1.0, true), to_where(kit, e.to_side)]);
        let top = top.with(Modifier::FillMaxWidth);
        let used = measure(&top, Constraints::up_to(room.width - 2 * across, INFINITY)).bounds.height;
        let tall = (room.height - used - 2 * down - gap).clamp(kit.px(24.0), kit.px(FOUND.1));
        let wide = (tall as f32 * FOUND.0 / FOUND.1).round() as i32;
        let cards =
            e.found.iter().enumerate().map(|card| Self::card(kit, app, client, e, card, (wide, tall))).collect();
        let runs = vec![
            Modifier::Named(ACROSS.into()),
            Modifier::FillMaxWidth,
            Modifier::HorizontalScrolled(app.scrolled(ACROSS)),
        ];
        let cards = Node::row(gap, Bias::START, cards).outside(runs);
        let held = Node::column(gap, Bias::START, vec![top, cards]);
        Some(held.outside(vec![Modifier::FillMaxSize, Modifier::Padding(across, down, across, down)]))
    }

    fn card(kit: &Kit, app: &App, client: &Client, e: &Editing, (i, card): (usize, &Card), (w, h): (i32, i32)) -> Node {
        let full = e.copies(card) >= 3;
        let shown = Shown { dimmed: full, corner: client.wears(card), ..Shown::default() };
        let press = Press::new(format!("{TAKE}{i}")).caption(if full { "Three already" } else { "Add" });
        faces::face(kit, &app.faces, Slot::Picker(card.id.0), card, w, h, shown).pressing(press)
    }

    fn found(kit: &Kit, app: &App, client: &Client, e: &Editing) -> Node {
        let size = (kit.px(FOUND.0), kit.px(FOUND.1));
        let card = |card: (usize, &Card)| Self::card(kit, app, client, e, card, size);
        let gap = kit.px(6.0);
        Node::flow(gap, Along::Start, gap, e.found.iter().enumerate().map(card).collect())
    }

    /// Something of it was pressed; whether it was its.
    pub(super) fn chose(&mut self, app: &App, client: &mut Client, name: &str, asks: &mut Vec<Asks>) -> bool {
        let sure = self.deleting.take();
        if !name.starts_with("decks:") {
            return false;
        }
        (self.writing, client.notice) = (None, None);
        let at = |prefix: &str| name.strip_prefix(prefix).and_then(|i| i.parse::<usize>().ok());
        let deck = |i: Option<usize>| i.and_then(|i| client.decks.get(i)).map(|d| d.id.clone());
        match name {
            UPLOAD => asks.push(Asks::Choose),
            NEW => self.editing = Some(Editing::of(None, "New deck".into(), Deck::default())),
            PASTE => self.writing = Some(Writing::new(PASTE, &self.code.replace('\n', " "), false)),
            ADD => self.adds(app, client),
            SAVE => self.saves(client),
            CANCEL => self.editing = None,
            NAME | FIND => {
                let kept = self.editing.as_ref().map(|e| if name == NAME { &e.name } else { &e.query });
                self.writing = kept.map(|kept| Writing::new(name, kept, false));
            }
            _ => {
                if let Some(id) = deck(at(EDIT)) {
                    client.ask(LoungeWire::DeckGet(DeckGet { id: id.clone() }));
                    self.wanted = Some(Wanted::Edit(id));
                } else if let Some(id) = deck(at(FILE)) {
                    client.ask(LoungeWire::DeckGet(DeckGet { id: id.clone() }));
                    self.wanted = Some(Wanted::File(id));
                } else if let Some(id) = deck(at(DELETE)) {
                    // It is kept nowhere else, and there is no way back: the second press is the one that does it.
                    if sure.as_ref() == Some(&id) {
                        client.ask(LoungeWire::DeckDelete(DeckDelete { id }));
                    } else {
                        self.deleting = Some(id);
                    }
                } else if let Some(e) = &mut self.editing {
                    if let Some(side) = at(TO) {
                        e.to_side = side == 1;
                    } else if let Some(card) = at(TAKE).and_then(|i| e.found.get(i)) {
                        if e.copies(card) < 3 {
                            let (id, to) = (card.id, if e.to_side { 2 } else { usize::from(card.is_extra_deck()) });
                            e.piles[to].push(id);
                            e.stands = Stands::Changed;
                        }
                    } else if let Some((pile, at)) = placed(name) {
                        let pile = e.piles.get_mut(pile).filter(|pile| at < pile.len());
                        if let Some(pile) = pile {
                            pile.remove(at);
                            e.stands = Stands::Changed;
                        }
                    }
                }
            }
        }
        true
    }

    /// A right-click on a card of the deck: over to the Side Deck, or back from it. Whether it was one.
    pub(super) fn moves(&mut self, app: &App, name: &str) -> bool {
        let (Some(e), Some((pile, at))) = (&mut self.editing, placed(name)) else { return false };
        if e.piles.get(pile).is_none_or(|cards| at >= cards.len()) {
            return false;
        }
        let card = e.piles[pile].remove(at);
        let to = if pile < 2 { 2 } else { usize::from(is_extra(app, card)) };
        e.piles[to].push(card);
        e.stands = Stands::Changed;
        true
    }

    /// The deck in the box brought. What was pasted stays there until the host has kept it: to be put right, or sent once the line is back.
    fn adds(&mut self, app: &App, client: &mut Client) {
        if kotlin::is_blank(&self.code) || self.adding {
            return;
        }
        let read = if self.away { Err(AWAY.to_string()) } else { in_words(app, &self.code) };
        match read {
            Ok((name, text, unfound)) => {
                (self.adding, self.unfound, self.writing) = (true, unfound, None);
                self.brought(client, CODE, name, text);
            }
            Err(why) => {
                (client.problem, client.notice) = (Some(why), None);
                self.writing = Some(Writing::new(PASTE, &self.code.replace('\n', " "), false));
            }
        }
    }

    fn saves(&mut self, client: &mut Client) {
        if self.editing.as_ref().is_none_or(|e| self.unsaveable(e).is_some()) {
            return;
        }
        if let Some(e) = &mut self.editing
            && let Some(text) = e.text()
        {
            // It stays open until the host has kept it: a refusal, or a connection that goes, loses nothing of it.
            (e.sent, e.awaits) = (Some((e.name.clone(), text.clone())), true);
            client.problem = None;
            client.ask(LoungeWire::DeckSave(DeckSave {
                id: e.id.clone(),
                name: e.name.clone(),
                text,
                library: None,
                from: None,
            }));
        }
    }

    /// Why a deck cannot be saved just now.
    fn unsaveable(&self, e: &Editing) -> Option<&'static str> {
        if e.piles[0].is_empty() {
            Some("An empty Main Deck")
        } else if self.away {
            Some(AWAY)
        } else {
            e.awaits.then_some("It is being kept")
        }
    }

    /// Its field being written, for the window. Whether there is one.
    pub(super) fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    /// What its field that has the keys says.
    pub(super) fn field_says(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    /// The same as [`Self::takes`], what another search finds shown from its start.
    pub(super) fn finds(&mut self, app: &mut App, client: &mut Client, input: &Input<'_>) -> bool {
        let query = |decks: &Self| decks.editing.as_ref().map(|e| e.query.clone());
        let was = query(self);
        let took = self.takes(app, client, input);
        if query(self) != was {
            app.scrolls.retain(|name, _| name != ACROSS && name != FOUND_BOX);
        }
        took
    }

    /// An input, while a field of it has the keys. Whether it was the field's.
    fn takes(&mut self, app: &App, client: &mut Client, input: &Input<'_>) -> bool {
        let Some(mut writing) = self.writing.take() else { return false };
        // A message of several lines has a line no field of one would keep: it is read as it came, in the one press.
        if let Input::Typed(words) | Input::Query(words) = input
            && writing.name == PASTE
            && kotlin::trim(words).contains('\n')
        {
            self.code = (*words).to_string();
            self.adds(app, client);
            return true;
        }
        let wrote = writing.takes(input);
        let said = writing.field.text().to_string();
        match wrote {
            Wrote::Done if writing.name == PASTE => self.adds(app, client),
            Wrote::Done => {}
            _ => self.writing = Some(writing),
        }
        let name = self.writing.as_ref().map(|w| w.name.clone()).unwrap_or_default();
        if wrote == Wrote::Changed {
            match (name.as_str(), &mut self.editing) {
                (PASTE, _) => self.code = said,
                (NAME, Some(e)) => e.name = said.chars().take(60).collect(),
                (FIND, Some(e)) => {
                    // A letter alone finds half the cards there are.
                    e.found = if kotlin::length(&said) < 2 {
                        Vec::new()
                    } else {
                        app.builder
                            .cards
                            .search(&said, &CardFilter::NONE, SearchScope::Names, MOST, || false)
                            .cards
                            .into_iter()
                            .cloned()
                            .collect()
                    };
                    e.query = said;
                }
                _ => {}
            }
        }
        wrote != Wrote::Nothing
    }

    /// A deck that changed and then stood still is checked by the host's rules. Whether it was sent.
    pub(super) fn ticks(&mut self, client: &mut Client, time: i64) -> bool {
        let Some(e) = &mut self.editing else { return false };
        match e.stands {
            Stands::Changed => e.stands = Stands::Still(time),
            Stands::Still(since) if time - since >= CHECKS_AFTER => {
                e.stands = Stands::Checked;
                if let Some(text) = e.text() {
                    client.ask(LoungeWire::Check(Check { text }));
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    /// When the next check is due, on the page's clock.
    pub(super) fn due(&self) -> Option<i64> {
        match self.editing.as_ref()?.stands {
            Stands::Checked => None,
            Stands::Changed => Some(i64::MIN),
            Stands::Still(since) => Some(since + CHECKS_AFTER),
        }
    }
}

/// Whether a deck the host sent is what was `sent` to be kept: as the host names it, and card for card.
fn kept_as(sent: &(String, String), name: &str, text: &str) -> bool {
    lounge_decks::name(&sent.0) == name && lounge_decks::read(&sent.1) == lounge_decks::read(text)
}

/// The pile and the place in it a card's name says.
fn placed(name: &str) -> Option<(usize, usize)> {
    let (pile, at) = name.strip_prefix(CARD)?.split_once(':')?;
    Some((pile.parse().ok()?, at.parse().ok()?))
}

fn standing(kit: &Kit, rules: &str, issues: &[String]) -> Node {
    if issues.is_empty() {
        return kit.words(&format!("Legal in {rules}"), false, true);
    }
    let mut said = vec![kit.words(&format!("Not legal in {rules}:"), true, false)];
    said.extend(issues.iter().take(6).map(|issue| kit.words(&format!("\u{b7} {issue}"), false, false)));
    if issues.len() > 6 {
        said.push(kit.words(&format!("and {} more", issues.len() - 6), false, true));
    }
    Node::column(kit.px(2.0), Bias::START, said)
}

fn to_where(kit: &Kit, side: bool) -> Node {
    let word = |(i, words): (usize, &str)| {
        let on = usize::from(side) == i;
        kit.chosen_word(words, on, on).pressing(Press::new(format!("{TO}{i}")))
    };
    let ways = ["Main / Extra", "Side"].into_iter().enumerate().map(word);
    let parts = std::iter::once(kit.label("Adds to", true)).chain(ways);
    Node::row(kit.px(8.0), Bias::CENTER, parts.collect())
}

fn pile(kit: &Kit, app: &App, client: &Client, pile: usize, title: &str, cards: &[CardId]) -> Node {
    let card = |(at, id): (usize, &CardId)| {
        let face = match app.builder.cards.by_id(*id) {
            Some(card) => {
                let shown = Shown { corner: client.wears(card), ..Shown::default() };
                faces::face(kit, &app.faces, Slot::Side(id.0), card, kit.px(HELD.0), kit.px(HELD.1), shown)
            }
            // A card this browser cannot draw keeps its place and its passcode.
            None => Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.label(&format!("#{}", id.0), true)]),
        };
        let press = Press::new(format!("{CARD}{pile}:{at}")).caption("Take out").with_menu();
        let size = [Modifier::Width(kit.px(HELD.0)), Modifier::Height(kit.px(HELD.1))];
        face.outside(size.into_iter().chain([Modifier::Press(press)]).collect())
    };
    let head = vec![kit.label(title, false), kit.label(&cards.len().to_string(), true)];
    let gap = kit.px(4.0);
    let cards = Node::flow(gap, Along::Start, gap, cards.iter().enumerate().map(card).collect());
    Node::column(kit.px(8.0), Bias::START, vec![Node::row(kit.px(8.0), Bias::CENTER, head), cards])
}
