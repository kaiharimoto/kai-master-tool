//! What a finger, the soft keyboard and Back do to the companion: a tap presses what is under it, a drag scrolls, a resting
//! thumb presses nothing (`muClickable`), and Back unwinds one thing at a time. The match changes only through
//! [`Companion::edit`], with the clocks as they stand at the tap.

use neue_core::companion::session::{self, CompanionSession, LifeChange, Player, RoundTimer};
use neue_core::input::desk_touch;
use neue_core::model::card::CardId;
use neue_kit::layout::Placed;

use super::board::{key, life_panel};
use super::dialogs::{CHOOSE, KEY, LOOKS, OPERATIONS, ROUND};
use super::{Ask, Companion, Decks, Field, Page, Panel, Place, SCROLL, SEARCH_WAIT, Scrolls, TAP, gallery};
use crate::builder::BuilderState;
use crate::fingers::{Finger, FingerPhase, LONG_PRESS_MS, SLOP_DP};

/// The finger on the companion.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Hand {
    press: Option<Press>,
}

/// A finger down: where and when it touched, what is under it, how far it has been from there and where it last was.
#[derive(Debug, Clone, PartialEq)]
struct Press {
    id: i32,
    at: (f32, f32),
    time: i64,
    tap: Option<String>,
    scroll: Option<String>,
    travel: f32,
    last: f32,
}

/// What a finger or a key came to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Did {
    /// Something drawn changed.
    pub redraw: bool,
    /// What was pressed, by its name on the page.
    pub tapped: Option<String>,
}

impl Companion {
    /// One finger on the companion as `page` drew it, `density` pixels a dp; `time` is the hands' clock.
    pub fn finger(&mut self, finger: Finger, page: &Placed, builder: &BuilderState, density: f32, time: i64) -> Did {
        let at = (finger.x, finger.y);
        match finger.phase {
            FingerPhase::Down => {
                // One finger at a time: a second changes nothing the first is doing.
                if self.hand.press.is_none() {
                    self.hand.press = Some(Press {
                        id: finger.id,
                        at,
                        time: finger.time,
                        tap: page.hit(TAP, at.0, at.1),
                        scroll: page.hit(SCROLL, at.0, at.1),
                        travel: 0.0,
                        last: at.1,
                    });
                }
                Did::default()
            }
            FingerPhase::Moved => {
                let slop = SLOP_DP * density;
                let Some(press) = self.hand.press.as_mut().filter(|p| p.id == finger.id) else { return Did::default() };
                press.travel = press.travel.max((at.0 - press.at.0).hypot(at.1 - press.at.1));
                if press.travel <= slop {
                    return Did::default();
                }
                let by = press.last - at.1;
                press.last = at.1;
                let Some(name) = press.scroll.clone() else { return Did::default() };
                Did { redraw: self.scroll(&name, by, page), tapped: None }
            }
            FingerPhase::Up => {
                let Some(press) = self.hand.press.take_if(|p| p.id == finger.id) else { return Did::default() };
                let hold = desk_touch::hold_ms(LONG_PRESS_MS);
                let travel = press.travel.max((at.0 - press.at.0).hypot(at.1 - press.at.1));
                if !desk_touch::is_tap(press.time, finger.time, travel, SLOP_DP * density, hold) {
                    return Did::default();
                }
                self.pressed(press.tap, page, builder, at, time)
            }
            FingerPhase::Cancelled => {
                self.hand.press = None;
                Did::default()
            }
        }
    }

    /// A mouse's click at `x`, `y`, on a tablet with one.
    pub fn click(&mut self, (x, y): (f32, f32), page: &Placed, builder: &BuilderState, time: i64) -> Did {
        self.pressed(page.hit(TAP, x, y), page, builder, (x, y), time)
    }

    fn pressed(
        &mut self,
        name: Option<String>,
        page: &Placed,
        builder: &BuilderState,
        at: (f32, f32),
        time: i64,
    ) -> Did {
        let Some(name) = name else { return Did::default() };
        let field = [Field::Minutes, Field::Amount, Field::Notes, Field::Search, Field::FindDeck]
            .into_iter()
            .find(|f| f.name() == name);
        let redraw = if let Some(field) = field {
            self.field = Some(field);
            self.composing = None;
            self.caret = page.caret_at(&name, at.0, at.1).unwrap_or(self.text().len()).min(self.text().len());
            true
        } else {
            self.tap(&name, builder, time)
        };
        Did { redraw, tapped: Some(name) }
    }

    /// The box named `name` scrolled down by `pixels`; whether it moved.
    pub fn scroll(&mut self, name: &str, pixels: f32, page: &Placed) -> bool {
        let by = pixels.round() as i32;
        if by == 0 {
            return false;
        }
        if name == "s:grid" {
            let from = self.settled.get();
            self.place = Place { row: from.row, offset: from.offset.saturating_add(by) };
            return true;
        }
        let Some((now, most)) = page.scroll(name) else { return false };
        let to = now.saturating_add(by).clamp(0, most);
        let slot = match name {
            "s:board" => &mut self.scrolls.board,
            "s:dialog" => &mut self.scrolls.dialog,
            "s:words" => &mut self.scrolls.words,
            "s:notes" => &mut self.scrolls.notes,
            _ => return false,
        };
        *slot = to;
        to != now
    }

    /// The page changed to `page`: what the last one remembered is let go, as Compose lets go of a page that leaves.
    fn go(&mut self, page: Page) {
        self.page = page;
        self.scrolls = Scrolls::default();
        self.leave_dialogs();
        self.reading = None;
        self.query = String::new();
        self.found = None;
        self.search_at = None;
        self.place = Place::default();
        if page == Page::Cards {
            self.foil = self.foils;
            self.decks = Decks::Opening;
            self.asked.push(Ask::Decks);
        }
    }

    /// Whatever dialog is open closed, and the field in it let go of.
    fn leave_dialogs(&mut self) {
        self.panel = None;
        self.clearing = false;
        self.choosing = false;
        self.field = None;
        self.composing = None;
        self.scrolls.dialog = 0;
    }

    fn open(&mut self, panel: Panel) {
        self.leave_dialogs();
        self.panel = Some(panel);
        match panel {
            Panel::Timer => self.minutes = self.session.as_ref().map_or(50, |s| s.timer.minutes).to_string(),
            Panel::Life(_) => {
                self.operation = LifeChange::Subtract;
                self.digits = String::new();
            }
            Panel::Options => self.pinned = None,
            Panel::History | Panel::NextGame | Panel::NewMatch => {}
        }
    }

    /// What pressing `name` does; whether it did anything. `time` is the hands' clock, which a search waits by.
    pub fn tap(&mut self, name: &str, builder: &BuilderState, time: i64) -> bool {
        let now = self.now;
        if let Some(panel) = life_panel(name) {
            self.open(panel);
            return true;
        }
        if let Some((player, quick)) = quick(name) {
            let (operation, amount) = quick;
            self.edit(|s| s.change(player, operation, amount, now));
            return true;
        }
        if let Some((word, ..)) = LOOKS.iter().find(|(_, tap, _)| *tap == name) {
            self.edit(|s| CompanionSession { look: word.map(str::to_string), ..s.clone() });
            return true;
        }
        if let Some((operation, _)) = OPERATIONS.iter().find(|(_, tap)| *tap == name) {
            self.operation = *operation;
            return true;
        }
        if let Some(minutes) = name.strip_prefix(ROUND) {
            self.set_text(Field::Minutes, minutes, time);
            return true;
        }
        if let Some(pressed) = name.strip_prefix(KEY) {
            if pressed == "Delete" {
                self.digits.pop();
            } else if self.digits.len() + pressed.len() <= 10 {
                self.digits.push_str(pressed);
            }
            self.caret = self.digits.len();
            return true;
        }
        if let Some(id) = name.strip_prefix(CHOOSE) {
            let chosen = (!id.is_empty()).then(|| id.to_string());
            self.edit(|s| CompanionSession { saved_deck_id: chosen, ..s.clone() });
            self.leave_dialogs();
            // The search and the grid are remembered by the deck.
            self.set_text(Field::Search, "", time);
            return true;
        }
        if let Some(id) = name.strip_prefix(gallery::CARD).and_then(|id| id.parse().ok()) {
            self.read_card(CardId(id), builder);
            return true;
        }
        self.word(name, time)
    }

    /// A tap that is a word of its own.
    fn word(&mut self, name: &str, time: i64) -> bool {
        let now = self.now;
        match name {
            "c:close" => self.closed = true,
            "c:standby" => self.go(Page::Standby),
            "c:cards" => self.go(Page::Cards),
            "c:notes" => self.go(Page::Notes),
            "c:home" | "c:wake" | "c:done" => self.go(Page::Match),
            "c:more" => self.open(Panel::Options),
            "c:time" => self.open(Panel::Timer),
            "c:new-match" => self.open(Panel::NewMatch),
            "c:next-game" => self.open(Panel::NextGame),
            "c:history" if self.changed() => self.open(Panel::History),
            "c:undo" if self.changed() || self.goes_back() => self.undo(),
            "c:next-match" => self.next_match(),
            "c:start" => self.edit(|s| CompanionSession { timer: s.timer.toggle(now), ..s.clone() }),
            "c:longer" => self.edit(|s| CompanionSession { timer: s.timer.longer(), ..s.clone() }),
            "c:shorter" => {
                self.edit(|s| CompanionSession { timer: s.timer.shorter(), ..s.clone() });
                self.leave_dialogs();
            }
            "c:save-time" => {
                let Some(timer) = session::amount(&self.minutes).and_then(RoundTimer::new) else { return false };
                self.edit(|s| CompanionSession { timer, ..s.clone() });
                self.leave_dialogs();
            }
            "c:apply" => {
                let (Some(Panel::Life(player)), Some(amount)) = (self.panel, session::amount(&self.digits)) else {
                    return false;
                };
                let operation = self.operation;
                let before = self.session.as_ref().map(|s| s.totals().of(player));
                if before.is_none_or(|before| operation.result(before, amount) == before) {
                    return false;
                }
                self.edit(|s| s.change(player, operation, amount, now));
                self.leave_dialogs();
            }
            "c:begin-game" => {
                self.edit(|s| s.next_game(now));
                self.leave_dialogs();
            }
            "c:begin-match" => {
                self.next_match();
                self.leave_dialogs();
            }
            "c:pin" => self.asked.push(Ask::Pin),
            "c:cancel" | super::VEIL => self.leave_dialogs(),
            "c:clear-notes" if self.session.as_ref().is_some_and(|s| !s.notes.is_empty()) => {
                self.leave_dialogs();
                self.clearing = true;
            }
            "c:clear" => {
                self.edit(|s| CompanionSession { notes: String::new(), ..s.clone() });
                self.leave_dialogs();
            }
            "c:deck" => {
                self.leave_dialogs();
                self.find = String::new();
                self.choosing = true;
            }
            "c:again" => {
                self.decks = Decks::Opening;
                self.asked.push(Ask::Decks);
            }
            "c:update-cards" => self.asked.push(Ask::Pool),
            "c:clear-search" => {
                self.set_text(Field::Search, "", time);
            }
            "c:gallery" | "c:gallery:face" => self.reading = None,
            "c:foil" => self.foil = !self.foil,
            "c:words" => {
                self.unavailable = false;
                self.words = !self.words;
                self.scrolls.words = 0;
            }
            _ => return false,
        }
        true
    }

    fn changed(&self) -> bool {
        self.session.as_ref().is_some_and(|s| !s.history.is_empty())
    }

    /// A card shown alone, its words at once where it has no picture to show.
    fn read_card(&mut self, id: CardId, builder: &BuilderState) {
        let blank = |url: &Option<String>| url.as_deref().is_none_or(neue_core::kotlin::is_blank);
        self.unavailable =
            builder.cards.by_id(id).is_some_and(|card| blank(&card.image_url_small) && blank(&card.image_url));
        self.words = self.unavailable;
        self.reading = Some(id);
        self.scrolls.words = 0;
        self.field = None;
        self.composing = None;
    }

    /// What the input method or a control put in `field`; whether the field took it. A field of digits takes nothing else,
    /// and stays as it was.
    pub fn set_text(&mut self, field: Field, text: &str, time: i64) -> bool {
        match field {
            Field::Minutes => match session::digits(text, 3) {
                Some(minutes) => self.minutes = minutes.to_string(),
                None => return false,
            },
            Field::Amount => match session::digits(text, 10) {
                Some(digits) => self.digits = digits.to_string(),
                None => return false,
            },
            Field::Notes => self.edit(|s| CompanionSession { notes: text.to_string(), ..s.clone() }),
            Field::FindDeck => self.find = text.to_string(),
            Field::Search => {
                let before = self.needle().to_string();
                self.query = text.to_string();
                if self.needle() != before {
                    self.found = None;
                    self.place = Place::default();
                    self.search_at = (!self.needle().is_empty()).then_some(time + SEARCH_WAIT);
                }
            }
        }
        true
    }

    /// The input method's state for the field with the keys: its whole text, the caret and what is composing, as byte
    /// offsets. Whether the field took the text; where it did not, the input method is told what the field holds.
    pub fn typed(&mut self, text: &str, caret: usize, composing: Option<(usize, usize)>, time: i64) -> bool {
        let Some(field) = self.field else { return false };
        let took = text == self.text() || self.set_text(field, text, time);
        if took {
            self.caret = caret.min(text.len());
            self.composing = composing;
            if field == Field::Notes && self.caret == text.len() {
                // The end being written stays in view: the layout holds this to the notes' own end.
                self.scrolls.notes = i32::MAX;
            }
        }
        took
    }

    /// The keyboard put away, or its own key pressed: the field lets go of the keys.
    pub fn let_go(&mut self) {
        self.field = None;
        self.composing = None;
    }

    /// Back, one thing at a time (`NeueHolders.back`, `DuelCompanion`'s `companionBack`): a dialog, then the card shown
    /// alone, then the page, and on the match board the companion closes. What it closed, for the log.
    pub fn back(&mut self) -> &'static str {
        if self.panel.is_some() || self.clearing || self.choosing {
            self.leave_dialogs();
            "closed the companion's dialog"
        } else if self.page == Page::Cards && self.reading.is_some() {
            self.reading = None;
            "closed the card shown alone"
        } else if self.page == Page::Match {
            self.closed = true;
            "closed the companion"
        } else {
            self.go(Page::Match);
            "back to the match"
        }
    }
}

/// A quick change by its tap's name (`c:me:-500`): whose total, and what is done to it.
fn quick(name: &str) -> Option<(Player, (LifeChange, i32))> {
    let (who, what) = name.strip_prefix(TAP)?.split_once(':')?;
    let player = Player::ENTRIES.into_iter().find(|p| key(*p) == who)?;
    let change = match what {
        "-500" => (LifeChange::Subtract, 500),
        "-1000" => (LifeChange::Subtract, 1000),
        "+500" => (LifeChange::Add, 500),
        "half" => (LifeChange::Half, 0),
        _ => return None,
    };
    Some((player, change))
}
