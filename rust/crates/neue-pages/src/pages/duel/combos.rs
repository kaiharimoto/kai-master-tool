//! A deck's combos (`DuelCombos.kt`, and `DuelAi.kt`'s `DuelAiDialog`, whose rows about Ai are [`super::seat_dialog`]'s): lines kept with the deck in
//! the words of the command line, recorded from a turn or from lines picked in the log, and played out on the table a step at
//! a time, by the cards' names, so against any shuffle. A file of them this version cannot read is left alone, and that is
//! said.

use crate::effects::Effects;
use crate::effects::asks;
use crate::free_id;
use neue_core::duel::effects::fx_asks::{COMBO, FxOffer, cost_words};
use neue_core::duel::effects::fx_suggest;
use neue_core::duel::text::hand_words;
use neue_core::model::card::Card;
use std::fmt::Write;

use neue_core::deck::deck_dependents;
use neue_core::duel::Thrown;
use neue_core::duel::action::DuelAction;
use neue_core::duel::ai::combo_recorder::{self, Reader};
use neue_core::duel::ai::combos::{self, Combo, ComboBook, ComboRun, Playing};
use neue_core::duel::log::{DuelEntry, DuelGame};
use neue_core::duel::turn_start::TurnStart;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::duels::Duels;
use super::library;
use super::seat_dialog;
use super::store::Kept;
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote, written};
use crate::shell::{After, App, Dialog, Field, Stands};

const TITLE: &str = "Ai and combos";
const NAME: &str = "duel:combo:name";
const RECORD: &str = "duel:combo:record";
const RUN: &str = "duel:combo:run:";
const WRITE: &str = "duel:combo:write:";
const DELETE: &str = "duel:combo:delete:";
const DRAW: &str = "duel:combo:draw:";
const DONE: &str = "duel:combos:done";
/// The setting that has the table draw, as its row and its switch are called.
const DRAWS: &str = "Draw for each turn's player";
const DRAWS_ON: &str = "After End Turn the table draws one card for the next player \u{2014} never on the first turn \u{2014} and \
                        the turn waits in the Draw Phase: move on (N) through the Standby Phase to Main Phase 1 yourself.";
const DRAWS_OFF: &str = "Each turn starts in the Draw Phase with nothing drawn: draw (D) and move on (N) yourself.";
/// The quickest a combo is played, a step to the next, in milliseconds.
const QUICKEST: i32 = 250;

/// A combo being played out: what is left of it, and when its next step is made.
#[derive(Debug, Clone)]
pub struct PlayOut {
    /// The combo's name.
    name: String,
    /// The duel it is played on.
    duel: String,
    seat: i32,
    /// The combo planned: its steps, and the tags of the effects a Shortcut among them uses.
    run: ComboRun,
    done: usize,
    pace: i64,
    /// When the next step is made, on the wall's clock.
    due: i64,
}

/// What a line kept as a combo is made of: what it needs in hand, and its steps.
struct Line {
    needs: Vec<String>,
    steps: Vec<String>,
}

impl Duels {
    /// The seat whose combos these are: the one sat at, or the only one there is.
    fn combo_seat(&self, game: Option<&DuelGame>) -> i32 {
        if game.is_some_and(|g| g.state.solo) { 0 } else { self.bottom }
    }

    /// `deckOf(seat)`: the library deck a seat of the duel shown is playing.
    fn deck_of(&self, seat: i32) -> Option<String> {
        let at = usize::try_from(seat).ok()?;
        self.shown()?.header.seats.get(at)?.deck_id.clone()
    }

    /// `combos(deckId)`: what is kept with a deck.
    fn combos_of(&self, deck: &str) -> Kept<ComboBook> {
        self.store.read(&combos::path(deck), ComboBook::read)
    }

    /// `saveCombos(deckId, book)`, the book as `change` leaves it: read again first, and never written over one this version
    /// cannot read. The book kept; none where it was not, which is said.
    fn change_combos(&mut self, deck: &str, change: impl FnOnce(&mut ComboBook)) -> Option<ComboBook> {
        let mut book = match self.combos_of(deck) {
            Kept::None => ComboBook::default(),
            Kept::Read(book) => book,
            Kept::Unread => {
                self.unsaid.push(unread(deck));
                return None;
            }
        };
        change(&mut book);
        if let Err(why) = self.store.write(&combos::path(deck), &book.encode()) {
            self.unsaid.push(format!("The combos could not be kept: {why}"));
            return None;
        }
        Some(book)
    }

    /// What `seat` did in `entries`, played from entry `from`, as the lines a combo keeps: its own cards by name, and one it
    /// has not seen by where it stands.
    fn line_of(&self, app: &App, g: &DuelGame, seat: i32, from: usize, entries: &[DuelEntry]) -> Result<Line, Thrown> {
        let (start, pool) = (g.state_at(from)?, self.pool(app));
        let reader = Reader { catalog: &pool, seat: Some(seat), secret: g.header.seed };
        let steps = combo_recorder::steps(&start, entries, reader)?;
        Ok(Line { needs: combo_recorder::needs(&start, seat, entries, &pool)?, steps })
    }

    /// `recorded`: the duel a turn is recorded from: over an open replay, the replay as far as it is stepped, whose deck
    /// [`Self::deck_of`] is.
    fn recorded(&self) -> Option<&DuelGame> {
        if self.replay.is_some() { self.shown() } else { self.game.as_ref() }
    }

    /// "Record this turn": the seat's own moves since the turn's play began. What was kept, and the book with it.
    fn record_turn(&mut self, app: &App, deck: &str, name: &str) -> Option<ComboBook> {
        let g = self.recorded()?;
        let seat = self.combo_seat(Some(g));
        // From the last End Turn, past its draw and its phases.
        let ended = g.played().iter().rposition(|e| e.action == DuelAction::EndTurn);
        let from = TurnStart::after_opening(&g.entries, ended.map_or(g.floor, |i| i + 1), g.cursor);
        let own: Vec<DuelEntry> =
            g.entries[from.min(g.cursor)..g.cursor].iter().filter(|e| e.seat == Some(seat)).cloned().collect();
        let line = match self.line_of(app, g, seat, from, &own) {
            Ok(line) => line,
            Err(thrown) => {
                self.problem = Some(thrown.what.to_string());
                return None;
            }
        };
        if line.steps.is_empty() {
            self.unsaid.push("Nothing played this turn to record.".into());
            return None;
        }
        let (at, steps) = (self.now(), line.steps.len());
        let mut called = name.to_string();
        let book = self.change_combos(deck, |book| {
            if kotlin::is_blank(&called) {
                called = format!("Line {}", book.combos.len() + 1);
            }
            book.combos.push(free_id::combo(book, combo(&called, deck, line, at)));
        })?;
        self.unsaid.push(format!("Kept \u{201c}{called}\u{201d}: {}", hand_words::steps(steps)));
        Some(book)
    }

    /// `saveSpan`: the lines picked in the log, from the first to the last, kept as a combo of the deck the seat sat at plays.
    pub(super) fn save_span(&mut self, app: &App) {
        let mut picked: Vec<usize> = self.log_pick.iter().filter_map(|i| usize::try_from(*i).ok()).collect();
        picked.sort_unstable();
        let (Some(from), Some(to), Some(g)) = (picked.first(), picked.last(), self.shown()) else { return };
        let (from, to) = (*from, *to);
        let seat = self.combo_seat(Some(g));
        let Some(deck) = self.deck_of(seat) else {
            let why = "Combos are kept with a library deck: start the duel with a saved deck.";
            self.unsaid.push(why.into());
            return;
        };
        let to = (to + 1).min(g.cursor);
        let span: Vec<DuelEntry> =
            g.entries[from.min(to)..to].iter().filter(|e| e.seat.is_none_or(|s| s == seat)).cloned().collect();
        let read = g.state_at(from).and_then(|start| Ok((start.turn, self.line_of(app, g, seat, from, &span)?)));
        let (turn, line) = match read {
            Ok(read) => read,
            Err(thrown) => {
                self.problem = Some(thrown.what.to_string());
                return;
            }
        };
        if line.steps.is_empty() {
            self.unsaid.push("Nothing in those lines to keep.".into());
            return;
        }
        let (at, steps, name) = (self.now(), line.steps.len(), format!("Line from turn {turn}"));
        if self
            .change_combos(&deck, |book| book.combos.push(free_id::combo(book, combo(&name, &deck, line, at))))
            .is_none()
        {
            return;
        }
        self.unsaid.push(format!("Kept \u{201c}{name}\u{201d}: {}, in Combos", hand_words::steps(steps)));
        self.log_pick = Vec::new();
    }

    // ---- played out -----------------------------------------------------------------------------------------------------------

    /// `playOut(steps, seat, paceMs)`: a combo checked whole on the table as it stands, so that nothing moves when a step of it
    /// cannot be done, then played: the first step now and the rest `pace` milliseconds apart, each its own step of undo.
    pub fn play_out(&mut self, app: &App, combo: &Combo, seat: i32, pace: i64) {
        let planned = self.planned(app, &combo.steps, seat);
        match planned {
            Ok(mut out) => {
                out.name.clone_from(&combo.name);
                (out.pace, out.due) = (pace, self.now());
                self.playing = Some(out);
                self.play_on(app);
            }
            Err(why) => self.unsaid.push(format!("{}: {why}", combo.name)),
        }
    }

    fn planned(&self, app: &App, steps: &[String], seat: i32) -> Result<PlayOut, String> {
        // A guest's table is the host's; a combo is played on a duel held here.
        let Some(g) = self.game.as_ref().filter(|_| !self.net.guest()) else {
            return Err("There is no duel on the table.".into());
        };
        // Played on the live table only: never into an open replay.
        if self.replay.is_some() {
            return Err("A replay is open on the table; close it first.".into());
        }
        // The table's written effects, so a Shortcut recorded in a combo is used again, tagged as it was the first time.
        let written = self.shortcuts();
        // The duel's own secret, so that a card named by its place in a hidden hand is the one the table shows there.
        let with = Playing {
            catalog: &self.pool(app),
            secret: g.header.seed,
            shortcuts: written.as_deref().cloned(),
            guess: None,
            over: true,
        };
        let run = combos::plan(&g.state, seat, steps, with).map_err(|thrown| thrown.what.to_string())?;
        if let Some(why) = &run.problem {
            return Err(format!("Nothing was played. {why}"));
        }
        let duel = g.header.id.clone();
        Ok(PlayOut { name: String::new(), duel, seat, run, done: 0, pace: 0, due: 0 })
    }

    /// Whether a line is being played out, a combo's or Ai's (`playing`).
    pub(super) fn plays_out(&self) -> bool {
        self.playing.is_some() || self.ai.playing()
    }

    /// The step that is due made, if one is. Whether anything was done.
    pub(super) fn play_on(&mut self, app: &App) -> bool {
        let now = self.now();
        let Some(out) = self.playing.as_ref().filter(|p| p.due <= now).cloned() else { return false };
        let total = out.run.steps.len();
        let Some((text, actions)) = out.run.steps.get(out.done) else {
            self.played_out(&out, &format!("Played all {}:", hand_words::steps(total)));
            return true;
        };
        // The table it was planned on has gone from under it: another duel, a replay opened over it, or others' table sat at.
        let same =
            self.replay.is_none() && !self.net.guest() && self.game.as_ref().is_some_and(|g| g.header.id == out.duel);
        if !(same && self.act_tagged(app, actions, Some(out.seat), out.run.tags(out.done))) {
            let why = self.problem.take().filter(|_| same).unwrap_or_else(|| "refused".into());
            let done = out.done;
            let head = format!(
                "Played {done} of {total}; \u{201c}{text}\u{201d} no longer fits the table: {why}. What was played:"
            );
            self.played_out(&out, &head);
            return true;
        }
        let out = PlayOut { done: out.done + 1, due: now + out.pace, ..out };
        if out.done == total {
            self.played_out(&out, &format!("Played all {}:", hand_words::steps(total)));
        } else {
            self.playing = Some(out);
        }
        true
    }

    /// Esc while a combo plays (`stopRequested`): what is made stays made, and the rest is let go.
    pub(super) fn stop_playing(&mut self) {
        // Ai's own line says itself where it stopped.
        self.ai.stop = self.ai.playing();
        let Some(out) = self.playing.clone() else { return };
        let head = format!("Stopped by the person after {} of {}:", out.done, hand_words::steps(out.run.steps.len()));
        self.played_out(&out, &head);
    }

    fn played_out(&mut self, out: &PlayOut, head: &str) {
        self.playing = None;
        self.unsaid.push(format!("{}: {head}", out.name));
    }

    /// When the next step of a combo being played is made, on the wall's clock.
    pub(super) fn step_due(&self) -> Option<i64> {
        self.playing.as_ref().map(|p| p.due)
    }
}

/// A line kept at `at`; its id is the book's to give ([`free_id::combo`]).
fn combo(name: &str, deck: &str, line: Line, at: i64) -> Combo {
    Combo {
        id: String::new(),
        name: name.into(),
        deck_id: Some(deck.into()),
        needs: line.needs,
        steps: line.steps,
        notes: String::new(),
        created: at,
    }
}

/// What is said of a file of combos left alone.
fn unread(deck: &str) -> String {
    let file = combos::path(deck);
    format!("This deck's combos cannot be read by this version. The file is left as it is, in duel/{file}.")
}

// ---- the dialog ---------------------------------------------------------------------------------------------------------------

/// "Ai and combos": who plays Ai's seat, who draws for each turn, and the deck's combos.
struct Combos {
    /// The deck whose combos these are: the duel's, or with no duel the builder's; none for a deck that is not kept.
    deck: Option<String>,
    book: Kept<ComboBook>,
    /// The deck's cards, which a combo names its own of.
    cards: Vec<Card>,
    /// What the next one recorded is to be called.
    name: String,
    writing: Option<Writing>,
}

/// Opens it, once, over the duel whose holder is `duels`.
pub(super) fn open(app: &mut App, duels: &Duels) {
    if crate::GUESTS_ALONE {
        return;
    }
    if app.top_dialog().is_some_and(|d| d.title(app) == TITLE) {
        return;
    }
    let of_the_duel = duels.deck_of(duels.combo_seat(duels.recorded()));
    let deck = of_the_duel.or_else(|| app.builder.deck_id.clone().filter(|_| duels.game.is_none()));
    let book = deck.as_ref().map_or(Kept::None, |deck| duels.combos_of(deck));
    let cards = deck.as_ref().map(|deck| cards_of(app, deck)).unwrap_or_default();
    app.open_dialog(Combos { deck, book, cards, name: String::new(), writing: None });
}

/// The cards of the deck `id`, each once.
fn cards_of(app: &App, id: &str) -> Vec<Card> {
    let open = app.builder.deck_id.as_deref() == Some(id);
    let stored = || neue_store::decks::by_id(app.library.as_deref()?, id).ok()?.map(|kept| kept.entry.deck);
    let deck = if open { Some(app.builder.deck.clone()) } else { stored() };
    let Some(deck) = deck else { return Vec::new() };
    let mut cards: Vec<Card> = Vec::new();
    for card in deck.main.iter().chain(&deck.extra).filter_map(|id| app.builder.cards.by_id(*id)) {
        if !cards.iter().any(|c| c.id == card.id) {
            cards.push(card.clone());
        }
    }
    cards
}

pub(super) fn labelled(kit: &Kit, label: &str, held: Vec<Node>) -> Node {
    let mut said = vec![kit.label(label, false)];
    said.extend(held);
    Node::column(0, Bias::START, said)
}

/// On and Off, the one not in force to be pressed (`Toggle`): `name` to a reader, its presses `press` and which.
pub(super) fn switch(kit: &Kit, on: bool, name: &str, press: &str) -> Node {
    let words = [(true, "On", "on", "Turn on"), (false, "Off", "off", "Turn off")].map(|(state, word, way, does)| {
        let press = Press { label: Some(name.into()), ..Press::new(format!("{press}{way}")) };
        let press = press.told(format!("{word}, {name}"));
        let press = if state == on { press } else { press.caption(does) };
        kit.chosen_word(word, state == on, state == on).pressing(press)
    });
    let row = kit.across(0, words.into());
    row.outside(vec![Modifier::Describes(name.into()), kit.flush_start()])
}

impl Combos {
    fn kept(&self) -> &[Combo] {
        if let Kept::Read(book) = &self.book { &book.combos } else { &[] }
    }

    /// What having a combo's cards written would take.
    fn offer(&self, app: &App, combo: &Combo) -> Option<FxOffer> {
        let Combo { name, needs, steps, .. } = combo.clone();
        let used = fx_suggest::combo_cards(&deck_dependents::Combo { name, needs, steps }, &self.cards);
        let what = format!("the cards of the combo \u{201c}{}\u{201d}", combo.name);
        Some(app.held::<Effects>()?.offer(app, &used, &what, self.deck.as_deref()))
    }

    fn row(&self, kit: &Kit, app: &App, duels: &Duels, at: usize, combo: &Combo) -> Node {
        let seat = duels.combo_seat(duels.recorded());
        let away = duels.game.as_ref().and_then(|g| {
            let away = combos::missing(&g.state, seat, &combo.needs, &duels.pool(app)).ok()?;
            (!away.is_empty()).then(|| away.join(", "))
        });
        let needs = Some(combo.needs.join(", ")).filter(|n| !kotlin::is_blank(n)).unwrap_or_else(|| "nothing".into());
        let mut about = format!("{} \u{b7} needs {needs}", hand_words::steps(combo.steps.len()));
        if let Some(away) = &away {
            about = format!("{about} \u{b7} not in hand: {away}");
        }
        let about = kit.nu_text(&about, Role::Text, kit.colors.quiet, Some(2), TextAlign::Left);
        let said = Node::column(0, Bias::START, vec![kit.words(&combo.name, false, false), about]);
        let why = away.map(|away| format!("Not in hand: {away}"));
        let off = duels.game.is_none() || why.is_some() || duels.plays_out();
        let runs = kit.action("Run", ActionStyle { disabled: off, ..ActionStyle::default() });
        let mut row =
            vec![said.weighted(1.0, true), runs.pressing(Press::new(format!("{RUN}{at}")).unless(off, why.as_deref()))];
        if app.settings().ai.enabled {
            let offer = self.offer(app, combo);
            let named = offer
                .as_ref()
                .is_some_and(|o| ![&o.write, &o.repair, &o.reused, &o.nothing].iter().all(|c| c.is_empty()));
            let (why, cost) = match &offer {
                Some(offer) if named => (asks::blocked(app, offer), cost_words(&offer.estimate())),
                _ => (
                    Some("No card of the deck is named in it".into()),
                    "No card of the deck is named in this combo".into(),
                ),
            };
            let press = Press::new(format!("{WRITE}{at}")).unless(why.is_some(), why.as_deref()).tip(&cost, None);
            let style = ActionStyle { disabled: why.is_some(), ..ActionStyle::default() };
            row.push(kit.action("Write its cards", style).pressing(press));
        }
        let deletes = kit.action("Delete", ActionStyle::default());
        row.push(deletes.pressing(Press::new(format!("{DELETE}{at}"))));
        Node::row(kit.px(8.0), Bias::CENTER, row)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, kit.px(4.0), 0, kit.px(4.0))])
    }

    fn recording(&self, kit: &Kit) -> Node {
        let (said, caret) = written(self.writing.as_ref(), NAME, &self.name);
        let field = kit
            .field_typed(said, Some("A line of this turn's"), "Its name", caret, None)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(NAME))])
            .named(NAME);
        let record = kit.action("Record this turn", ActionStyle::default()).pressing(Press::new(RECORD));
        Node::row(kit.px((tokens().grid.unit * 2) as f32), Bias::END, vec![field.weighted(1.0, true), record])
            .with(Modifier::FillMaxWidth)
    }

    /// The deck's combos, and the turn recorded as another.
    fn combos(&self, kit: &Kit, app: &App, duels: &Duels) -> Vec<Node> {
        let quiet = |words: &str| vec![kit.words(words, false, true)];
        let Some(deck) = &self.deck else {
            return quiet("Combos are kept with a deck from the library: start a duel with a saved deck to keep one.");
        };
        if self.book == Kept::Unread {
            return quiet(&unread(deck));
        }
        let kept = self.kept();
        let mut parts = if kept.is_empty() {
            quiet(
                "None kept for this deck yet. Play a line, then record it here \u{2014} it plays again against any shuffle.",
            )
        } else {
            let rows = kept.iter().enumerate().map(|(at, combo)| self.row(kit, app, duels, at, combo));
            vec![Node::column(0, Bias::START, rows.collect())]
        };
        // A turn is recorded into the deck it was played with, never into the builder's over a replay of another.
        let own = duels.recorded().is_some() && duels.deck_of(duels.combo_seat(duels.recorded())) == self.deck;
        parts.extend(own.then(|| self.recording(kit)));
        parts
    }

    fn wrote(&mut self, wrote: Wrote) -> bool {
        let Some(writing) = &self.writing else { return false };
        match wrote {
            Wrote::Nothing => return false,
            // Enter does nothing here: the turn is kept by its action alone.
            Wrote::Moved | Wrote::Done => {}
            Wrote::Changed => self.name = writing.field.text().to_string(),
        }
        true
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(input));
        self.wrote(wrote)
    }

    fn record(&mut self, app: &mut App) {
        let Some(deck) = self.deck.clone() else { return };
        let name = std::mem::take(&mut self.name);
        match library::told(app, |duels, app| duels.record_turn(app, &deck, &name)) {
            Some(book) => self.book = Kept::Read(book),
            None => self.name = name,
        }
    }

    fn delete(&mut self, app: &mut App, at: usize) {
        let (Some(deck), Some(combo)) = (self.deck.clone(), self.kept().get(at).cloned()) else { return };
        // `combos - combo`: the first that is the same.
        let without = |book: &mut ComboBook| {
            if let Some(i) = book.combos.iter().position(|c| *c == combo) {
                book.combos.remove(i);
            }
        };
        if let Some(book) = library::told(app, |duels, _| duels.change_combos(&deck, without)) {
            self.book = Kept::Read(book);
        }
    }
}

impl Dialog for Combos {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    /// It is the page's own: the bar stands clear of it.
    fn stands(&self) -> Stands {
        Stands::Page
    }

    fn width(&self) -> f32 {
        600.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let duels = app.held::<Duels>()?;
        let mut parts = Vec::new();
        if app.settings().ai.enabled && duels.game.is_some() {
            parts.extend(seat_dialog::seat(kit, app, duels));
        }
        let draws = app.settings().duel.auto_draw;
        let mut about = String::from(if draws { DRAWS_ON } else { DRAWS_OFF });
        if draws && app.settings().ai.enabled {
            let ai = library::ai_name(app);
            let _ = write!(
                about,
                " A response {ai} is watching for in the Draw Phase pauses the draw until {ai} has answered."
            );
        }
        let about = kit.words(&about, false, true);
        parts.extend([
            kit.words("Turns", true, false),
            labelled(kit, DRAWS, vec![switch(kit, draws, DRAWS, DRAW), about]),
            Node::space(),
            kit.words("Combos", true, false),
        ]);
        parts.extend(self.combos(kit, app, duels));
        let gap = kit.px(tokens().grid.line as f32);
        Some(Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    /// On a phone it is as wide and as tall as the window, with no veil to press and no Esc (B1247).
    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let done = || kit.action("Done", ActionStyle::default()).pressing(Press::new(DONE));
        app.builder.form.phone().then(done).into_iter().collect()
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        if name == DONE {
            return After::Closes;
        }
        if let Some(after) = seat_dialog::chose(app, name) {
            return after;
        }
        if name == NAME {
            self.writing = Some(Writing::new(NAME, &self.name, false));
        } else if name == RECORD {
            self.record(app);
        } else if let Some(at) = name.strip_prefix(WRITE).and_then(|n| n.parse::<usize>().ok()) {
            let offer = self.kept().get(at).and_then(|combo| self.offer(app, combo));
            if offer.is_some_and(|offer| asks::go(app, &offer, COMBO)) {
                return After::Closes;
            }
        } else if let Some(way) = name.strip_prefix(DRAW) {
            let on = way == "on";
            app.update_settings(|s| s.duel.auto_draw = on);
        } else if let Some(at) = name.strip_prefix(DELETE).and_then(|n| n.parse().ok()) {
            self.delete(app, at);
        } else if let Some(at) = name.strip_prefix(RUN).and_then(|n| n.parse::<usize>().ok())
            && let Some(combo) = self.kept().get(at).cloned()
        {
            let pace = i64::from(app.settings().duel.ai_pace.max(QUICKEST));
            library::told(app, |duels, app| {
                let seat = duels.combo_seat(duels.recorded());
                duels.play_out(app, &combo, seat, pace);
            });
            return After::Closes;
        }
        After::Stays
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
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}
