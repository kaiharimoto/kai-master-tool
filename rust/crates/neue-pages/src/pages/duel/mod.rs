//! `07`, Duel (`DuelPage.kt`, `:table`): a duel played by hand, alone or at one screen for two. Everything moves because
//! somebody moved it: the table knows where cards may lie and never what they say. The duel is its log, so a move is an entry
//! in it, undo steps back along it, and what is drawn is where it stands, seen through the eyes of whoever sits there.
//!
//! Not here yet, and said so where a press would open one: the microphone.

use crate::effects::asks;
pub(crate) use library::ai_name;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::state::PileKind;
use neue_core::duel::text::spotlight::Mode;
use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::input::cursor_target::{CursorBox, CursorMode, CursorTarget};
use neue_core::input::desk_shortcuts::{DeskAction, DeskContext};
use neue_core::input::key_chord::KeyChord;
use neue_core::kotlin;
use neue_core::layout::duel_focus::{self, FocusSlot};
use neue_core::layout::duel_layout::INSPECTOR_MIN;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};

use crate::builder::Form;
use crate::cursor;
use crate::desk::{self, Button, Holding, Input, Outcome};
use crate::fingers::{Finger, FingerPhase};
use crate::first_look;
use crate::menus::Ask;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{App, Bar, Command, Drawn, Field, Hold, Menu, Page, PageId, Room};

mod answering;
mod around;
pub(crate) mod at_table;
mod bar;
pub mod brain_pairs;
mod charts;
mod chrome;
mod combos;
mod cover;
pub mod dice;
pub mod duels;
mod ear;
pub mod effects;
mod focus;
pub(crate) mod glide;
mod hands;
mod lessons;
mod library;
pub mod line;
mod log;
mod look;
mod marks;
pub(crate) use marks::set_tag;
mod match_bar;
mod match_dialog;
mod match_stays;
pub mod matches;
pub mod net;
mod net_again;
mod net_games;
mod net_siding;
pub(crate) mod online;
mod open_deck;
mod opening;
mod own_match;
mod picking;
mod picks;
mod rails;
pub mod records;
mod replay_bar;
pub mod replays;
pub mod reviews;
pub(crate) use reviews::version_of;
pub(crate) mod room;
pub(crate) mod saves;
mod scene;
pub mod search_seat;
pub mod seat_calls;
mod seat_dialog;
pub(crate) mod setup;
mod shortcut_window;
pub mod shortcuts;
pub mod solve;
pub mod spotlight;
pub mod store;
mod table;
pub mod voice;
mod wiring;
pub(crate) mod with_ai;

pub(crate) use chrome::{can_concede, over};
use dice::Dice;
use duels::Drawer;
pub use duels::Duels;
use glide::Glides;
use hands::{Hands, Who};
use scene::{Hit, Scene};
use store::Files;
use table::{Layers, View};

/// What stands on the page while the duel left in play is read from a slow disk.
const READING: &str = "Reading the duel you left\u{2026}";

/// The table's own box, in which every press on it is the arbiter's.
const TABLE: &str = "duel:table";
/// What the page's own rows scroll in where they stand beside the table and are taller than the card leaves them.
const ROWS: &str = "scroll:duel:rows";
/// The most of a phone's page they take over a replay or a match that is watched.
const ROWS_SHARE: f32 = 0.45;
/// What the card under them keeps, dp.
const CARD_LEFT: f32 = 72.0;
const TABS_LEFT: f32 = 44.0;
/// A window narrower than this says less in its bar, dp (`narrow`).
const NARROW: f32 = 1500.0;
/// What the page may be asked to open with.
const ASK_NEW: &str = "new";
const ASK_TEST: &str = "test";

/// A hand drawn of the builder's deck, from wherever it is asked for: the deck stays on the builder as it is, saved or not.
pub(crate) fn test_hand(app: &mut App) {
    app.go(PageId::Duel, Some(ASK_TEST.into()));
}
const ASK_REPLAYS: &str = "replays";

/// The page: the hands on the table and what it is drawn with. The duel is [`Duels`]'.
#[derive(Default)]
pub(crate) struct Duel {
    hands: Hands,
    glides: RefCell<Glides>,
    dice: RefCell<Dice>,
    log: RefCell<log::Kept>,
    /// The field being written.
    writing: Option<Writing>,
    /// Where the log was turned to for the keys to write in it, and goes back from by Escape.
    turned: bool,
    /// The words being written at this moment of a replay, while its field is on the page.
    noting: Option<String>,
    /// Concede has been pressed and is asked about.
    conceding: bool,
    /// Where the pointer is, in the window's pixels; none for a finger, or out of the page.
    at: Option<(f32, f32)>,
    /// Whether the table last drawn had the height of the page ([`Duel::beside`]).
    beside: Cell<bool>,
    /// How far the clock the page is given is ahead of the wall's.
    ahead: Option<i64>,
    /// The card read last, on a phone.
    card_read: Option<i32>,
    /// How many lines the log had when it was last laid out.
    read: Option<(i32, usize)>,
    /// How far whoever listens was told of the table; none while nobody does.
    heard: Option<log::Heard>,
    /// The Shortcut window's field the keys were last given to, and how many answers stood then.
    fielded: Option<(&'static str, usize)>,
    /// The seat whose life points' pad was open last.
    pad: Option<i32>,
    /// The duel last drawn: another is dealt, never slid into place.
    dealt: Option<(String, i64)>,
    /// The replay on the table when it was last drawn.
    watched: Option<String>,
    /// The table the focus was last made good on: its log's turn and its shape.
    made_good: Option<(u64, (f32, f32, bool))>,
    /// It is the page on show.
    on: bool,
    /// The duel left is still read, and what the page is asked to open with once it is; empty for nothing.
    waits: Option<String>,
}

/// The page's own rows `width` pixels wide, and how high they stand: no more than `most`, past which they scroll.
fn held(kit: &Kit, app: &App, rows: Vec<Node>, width: i32, most: i32) -> (Node, i32) {
    let rows = Node::column(0, Bias::START, rows).with(Modifier::Width(width));
    let asks = measure(&rows, Constraints::up_to(width, INFINITY)).bounds.height;
    if asks <= most {
        return (rows, asks);
    }
    let scrolls = Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(ROWS));
    (rows.outside(vec![Modifier::Named(ROWS.into()), Modifier::Height(most), scrolls]), most)
}

impl Duel {
    /// The card a hand parts round: the one the keys have, else the one read by a finger or under the pointer.
    fn riffle(&self, app: &App, duels: &Duels) -> Option<i32> {
        if self.hands.carry.is_some() {
            return None;
        }
        if duels.by_keys() {
            return match duels.focus() {
                Some(FocusSlot::HandCard(..)) => duels.focus_uid(app),
                _ => None,
            };
        }
        // A card whose verbs stand open keeps its place while the pointer goes to them: they hang from it, and would
        // slide away from the pointer with it.
        let state = duels.state()?;
        let in_hand = |uid: &i32| state.seats.iter().any(|seat| seat.hand.contains(uid));
        let opened = duels.inspected.filter(|_| duels.verbs_shown()).filter(in_hand);
        let read = if self.hands.finger_last { duels.inspected } else { duels.hovered };
        opened.or(read).filter(in_hand)
    }

    /// The table as it was last drawn.
    fn scene(&self, app: &App, duels: &Duels, drawn: &Drawn<'_>) -> Option<Scene> {
        let [left, top, right, bottom] = drawn.placed.whole(TABLE)?;
        let d = drawn.density;
        let size = ((right - left) / d, (bottom - top) / d);
        self.laid(app, duels, size, (left as i32, top as i32), d, self.beside.get())
    }

    /// The table laid out `size` dp big, with the dice lying out on it; `beside` as [`Scene::of`] has it.
    fn laid(
        &self,
        app: &App,
        duels: &Duels,
        size: (f32, f32),
        at: (i32, i32),
        density: f32,
        beside: bool,
    ) -> Option<Scene> {
        let mut scene = Scene::of(app, duels, size, at, density, self.riffle(app, duels), beside)?;
        let mut dice = self.dice.borrow_mut();
        dice.see(&scene.state, duels.replay.is_some());
        scene.out = dice.out(&scene.stage);
        Some(scene)
    }

    fn view<'a>(&'a self, kit: &'a Kit, app: &'a App, duels: &'a Duels, scene: &'a Scene) -> View<'a> {
        View {
            kit,
            app,
            duels,
            scene,
            hands: &self.hands,
            glides: &self.glides,
            dice: &self.dice,
            writing: self.writing.as_ref(),
            conceding: self.conceding,
            log: &self.log,
        }
    }

    /// The table in `room`, or `none` where there is none; on a phone what a networked table waits on has a row of its own over
    /// it.
    pub(crate) fn area(&self, kit: &Kit, app: &App, room: Room, none: impl FnOnce() -> Node) -> Node {
        self.area_with(kit, app, room, false, none)
    }

    /// The same, with the page's own rows over the card read beside the table where they are `beside`.
    fn area_with(&self, kit: &Kit, app: &App, room: Room, beside: bool, none: impl FnOnce() -> Node) -> Node {
        let duels = app.held::<Duels>();
        let net = duels.filter(|_| app.builder.form.phone()).and_then(|d| {
            // A friend's page has a way out of its own, so there the row stands only while something waits.
            online::bar(kit, d, room.width, app.guest)
        });
        let used = net.as_ref().map_or(0, |net| measure(net, Constraints::up_to(room.width, INFINITY)).bounds.height);
        let size = (room.width, (room.height - used).max(0));
        let table = duels.and_then(|d| self.play_area(kit, app, d, (room.left, room.top + used), size, beside));
        let rows = net.into_iter().chain([table.unwrap_or_else(none)]).collect();
        Node::column(0, Bias::START, rows).with(Modifier::FillMaxSize)
    }

    /// Whether the page's own rows stand over the card read beside the table: at a table for two on a phone lying down, where the
    /// height is all the cards have and those rows took a third of it. Not Kotlin's (`docs/usability/phone.md`). Larger letters
    /// have no room there, and a phone with no room for the card's column keeps its rows across; so does a table with a question in
    /// that column, whose cards to choose from they pushed out of sight. A replay's bar and a watched match's stand there with letters
    /// of any size: across the page they left the table sixty dp, and none with larger ones (LATER 48).
    fn beside(&self, kit: &Kit, app: &App, duels: &Duels, room: Room) -> bool {
        let watched = duels.replay.is_some() || duels.spectating();
        let two = duels.state().is_some_and(|s| !s.solo) && kit.text_scale <= 1.0;
        let asked = shortcut_window::beside_the_table(app, duels);
        if app.builder.form != (Form::Phone { tall: false }) || !(watched || two) || asked {
            return false;
        }
        let d = kit.density;
        let size = (room.width as f32 / d, room.height as f32 / d);
        let laid = self.laid(app, duels, size, (room.left, room.top), d, true);
        laid.is_some_and(|scene| scene.layout.inspector.is_some_and(|card| card.width >= INSPECTOR_MIN))
    }

    /// Those rows as wide as the card's column, which begins under them; the card keeps [`CARD_LEFT`] of its height, and rows that ask
    /// for more are scrolled.
    fn rows_beside(&self, kit: &Kit, app: &App, duels: &Duels, scene: &mut Scene, beside: bool) -> Option<Node> {
        let mut layout = (*scene.layout).clone();
        let card = layout.inspector.as_mut().filter(|_| beside)?;
        let wide = kit.px(card.right());
        let rows = if let Some(bar) = self.replay_bar(kit, app, duels, wide, true) {
            vec![bar]
        } else {
            duels.layout.replace(Some(scene.layout.clone()));
            bar::own_rows(kit, app, Some(duels), wide)
        };
        // A replay's judgement is worth more than two lines of the card: its tabs alone stand under it.
        let left = if duels.replay.is_some() { TABS_LEFT } else { CARD_LEFT };
        let most = kit.px((card.top + card.height - left).max(0.0));
        let (rows, used) = held(kit, app, rows, wide, most);
        let used = used as f32 / kit.density;
        (card.top, card.height) = (card.top.max(used), card.height - (used - card.top).max(0.0));
        scene.layout = Rc::new(layout);
        Some(rows)
    }

    /// The bar of the replay on the table, where there is one, `width` pixels wide; `beside` the table, what it says of the moment comes
    /// before what is done with the replay.
    fn replay_bar(&self, kit: &Kit, app: &App, duels: &Duels, width: i32, beside: bool) -> Option<Node> {
        let replay = duels.replay.as_ref()?;
        let around = replay_bar::Around {
            width,
            phone: beside || app.builder.form.phone() || parts::under(kit, width, replay_bar::LINES),
            beside,
            noting: self.noted(),
            unsolved: duels.solve_refusal(app),
            review: duels.review_view(app),
            ai: library::ai_name(app),
        };
        Some(replay_bar::bar(kit, replay, &around))
    }

    /// `DuelPlayArea`: the table and what stands round it, `size` pixels, its corner at `at`.
    fn play_area(
        &self,
        kit: &Kit,
        app: &App,
        duels: &Duels,
        at: (i32, i32),
        size: (i32, i32),
        beside: bool,
    ) -> Option<Node> {
        let d = kit.density;
        let dp = (size.0 as f32 / d, size.1 as f32 / d);
        self.beside.set(beside);
        let mut scene = self.laid(app, duels, dp, at, d, beside)?;
        let rows = self.rows_beside(kit, app, duels, &mut scene, beside);
        duels.layout.replace(Some(scene.layout.clone()));
        let view = self.view(kit, app, duels, &scene);
        let mut layers = Layers::new(kit);
        table::draw(&view, &mut layers);
        around::opening(&view, &mut layers);
        let (mut corners, mut nodes) = (vec![(0, 0)], vec![layers.stacked()]);
        if let Some(rows) = rows {
            corners.push((0, 0));
            nodes.push(rows);
        }
        for (corner, node) in around::round(&view, size, duels.log_tab) {
            corners.push(corner);
            nodes.push(node);
        }
        if let Some(node) = spotlight::layer(&view, size) {
            corners.push((0, 0));
            nodes.push(node);
        }
        Some(Node::place(corners, nodes).outside(vec![
            Modifier::Named(TABLE.into()),
            Modifier::Width(size.0),
            Modifier::Height(size.1),
            Modifier::Clip,
        ]))
    }

    /// Something done to the table with the page's own hands, and what follows from it said and set right.
    fn on_table<R>(&mut self, app: &mut App, does: impl FnOnce(&mut Self, &mut App, &mut Duels) -> R) -> R {
        app.with(|duels: &mut Duels, app| {
            duels.finds_the_voice(app);
            let answer = does(self, app, duels);
            self.after(app, duels);
            answer
        })
    }

    /// What the table has to say is said, and the pad's field follows the pad.
    fn after(&mut self, app: &mut App, duels: &mut Duels) {
        match_stays::asks(app, duels);
        duels.keep_look(app);
        duels.looks_in_the_deck(app);
        duels.look_at_the_end(app);
        if self.on {
            duels.poke_the_search(app, false);
        }
        duels.mind_the_voice();
        duels.hear_the_saves();
        // One note, since a note takes the place of the one before it: what the files had to say waits for the last of them.
        let mut words: Vec<String> = Vec::new();
        if !duels.effects.reading() {
            words.extend(duels.unsaid.drain(..).chain(duels.effects.unsaid.drain(..)));
        }
        words.extend(duels.problem.take());
        if self.on {
            words.extend(duels.waits_in_the_log(app));
        }
        if !words.is_empty() {
            app.note(words.join(" "));
        }
        // The box has the keys while it is open.
        if duels.spot.open.is_some() {
            self.writing = None;
        }
        self.fields(duels, app.builder.form == crate::builder::Form::Phone { tall: false });
        let dealt = duels.shown().map(|g| (g.header.id.clone(), g.header.seed));
        if self.dealt != dealt {
            self.dealt = dealt;
            let rolls = self.dice.get_mut().moving();
            self.glides.get_mut().forget();
            self.glides.get_mut().jumped |= rolls;
            self.dice.get_mut().forget();
            duels.battle_let_go = None;
            self.read = None;
        }
        // A replay put on the table or taken off it: what lies there now was not thrown a moment ago.
        let watched = duels.replay.as_ref().map(|r| r.id.clone());
        if self.watched != watched {
            self.watched = watched;
            self.glides.get_mut().jumped |= self.dice.get_mut().moving();
            self.dice.get_mut().forget();
        }
        if self.pad != duels.lp_pad {
            self.pad = duels.lp_pad;
            self.conceding = false;
            duels.lp_typed = String::new();
            if self.pad.is_some() && !app.builder.form.touch() {
                self.writing = Some(Writing::new(chrome::LP_FIELD, "", false));
            } else if self.writes(chrome::LP_FIELD) {
                self.writing = None;
            }
        }
    }

    /// The Shortcut window's own field has the keys as it opens (`RequestFocusOnce`), and holds what the window does.
    fn fields(&mut self, duels: &Duels, lying: bool) {
        let choosing = duels.choosing();
        let kept = choosing.and_then(|c| c.typed.as_deref()).unwrap_or_default();
        let wants = choosing.and_then(|c| {
            let answered = c.asking.given.len();
            if c.declares_name() {
                Some((shortcut_window::NAME, answered))
            } else {
                c.typed.as_ref().filter(|_| !c.declares()).map(|_| (shortcut_window::TYPE, answered))
            }
        });
        if self.fielded != wants {
            self.fielded = wants;
            // On a phone lying down a name's field takes no keys until it is pressed: the soft keyboard would stand over a
            // question nobody has read.
            if let Some((name, _)) = wants.filter(|(name, _)| !lying || *name != shortcut_window::NAME) {
                self.writing = Some(Writing::new(name, kept, false));
            } else if self.in_window() {
                self.writing = None;
            }
        } else if self.in_window() && self.writing.as_ref().is_some_and(|w| w.field.text() != kept) {
            self.writing = wants.map(|(name, _)| Writing::new(name, kept, false));
        }
    }

    /// The Shortcut window's field has the keys.
    fn in_window(&self) -> bool {
        self.writes(shortcut_window::TYPE) || self.writes(shortcut_window::NAME)
    }

    /// The words at this moment of a replay, and the field when it has the keys.
    fn noted(&self) -> replay_bar::Noting<'_> {
        Some((self.noting.as_deref()?, self.writing.as_ref()))
    }

    /// Where along the open replay a point of the window is.
    fn along(duels: &Duels, drawn: &Drawn<'_>, x: f32) -> Option<usize> {
        let [left, _, right, _] = drawn.placed.whole(replay_bar::TIMELINE)?;
        Some(replay_bar::along(duels.replay.as_ref()?, x, (left, right)))
    }

    fn writes(&self, name: &str) -> bool {
        self.writing.as_ref().is_some_and(|w| w.name == name)
    }

    /// The caption of the card under the pointer (`CardWords.caption`): what a right-click does to it.
    fn point(&self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let next = self.at.filter(|_| !self.hands.busy() && !app.builder.form.touch()).and_then(|at| {
            if let Some([left, top, right, bottom]) = over_timeline(drawn, at) {
                let bounds = CursorBox { x: left, y: top, w: right - left, h: bottom - top };
                let target = CursorTarget {
                    caption: Some(replay_bar::GO_HERE.into()),
                    ..CursorTarget::new(CursorMode::Pointer, bounds)
                };
                let over = (replay_bar::TIMELINE, Some(&target));
                return cursor::caption(app.desk.caption.as_ref(), over, None, at, drawn.density);
            }
            let duels = app.held::<Duels>().filter(|d| d.spot.open.is_none())?;
            let scene = self.scene(app, duels, drawn)?;
            let (x, y) = scene.point(at.0, at.1);
            let d = scene.density;
            let on_page = |b: &neue_core::layout::slot::Slot| CursorBox {
                x: scene.at.0 as f32 + b.left * d,
                y: scene.at.1 as f32 + b.top * d,
                w: b.width * d,
                h: b.height * d,
            };
            if duels.choosing().is_some() && over_window(drawn, at) {
                return None;
            }
            if let Some((name, slot, target)) = shortcut_window::pointed(duels, &scene, (x, y)) {
                let target = CursorTarget { bounds: on_page(&slot), ..target };
                return cursor::caption(app.desk.caption.as_ref(), (&name, Some(&target)), None, at, drawn.density);
            }
            // The dice lie over the cards.
            let piece = scene.piece_words(app, duels, (x, y)).filter(|_| scene.covers(x, y));
            let emphasis = piece.is_none();
            let (name, seen, words) = if let Some(piece) = piece {
                piece
            } else {
                let frame = scene.frame(duels.hovered?).filter(|_| scene.covers(x, y))?;
                let words = table::caption(app, duels, &scene, frame)?;
                (format!("duel:card:{}", frame.uid), scene::seen_box(frame), words)
            };
            let bounds = on_page(&seen);
            let target =
                CursorTarget { caption: Some(words), emphasis, ..CursorTarget::new(CursorMode::Pointer, bounds) };
            cursor::caption(app.desk.caption.as_ref(), (&name, Some(&target)), None, at, drawn.density)
        });
        let changed = next != app.desk.caption;
        app.desk.caption = next;
        changed
    }

    /// The pointer moves, with something held or with nothing.
    fn moved(&mut self, app: &mut App, drawn: &Drawn<'_>, at: (f32, f32), time: i64) -> bool {
        self.at = Some(at);
        let held = app.holding;
        let stirred = self.on_table(app, |page, app, duels| {
            let Some(scene) = page.scene(app, duels, drawn) else { return false };
            let (x, y) = scene.point(at.0, at.1);
            let ripe = page.hands.ripen(app, duels, &scene, time);
            let moved = if page.hands.scrubs(Who::Mouse, at, drawn.density) {
                Self::scrub(duels, drawn, at.0)
            } else if page.hands.busy() {
                page.hands.moved(app, duels, &scene, Who::Mouse, (x, y), held)
            } else if scene.covers(x, y) && duels.spot.open.is_none() {
                // While the Shortcut window asks for a zone, the one under the pointer is the one Enter takes.
                let zone = scene.zone_at(x, y).filter(|_| !over_window(drawn, at));
                duels.hover_zone(zone) | page.hands.hover(duels, &scene, (x, y))
            } else {
                Hands::leave(duels)
            };
            ripe | moved
        });
        stirred | self.point(app, drawn)
    }

    fn scrub(duels: &mut Duels, drawn: &Drawn<'_>, x: f32) -> bool {
        let Some(to) = Self::along(duels, drawn, x) else { return false };
        duels.seek(to);
        true
    }

    /// Something comes down where nothing of the window's stands: on the table, it is the arbiter's.
    fn pressed(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        (who, at): (Who, (f32, f32)),
        (secondary, held): (bool, Holding),
        time: i64,
    ) {
        let card = drawn.placed.hit(picks::ORDER_CARD, at.0, at.1);
        let card = card.and_then(|name| name.strip_prefix(picks::ORDER_CARD)?.parse().ok());
        let timeline = over_timeline(drawn, at).is_some();
        self.on_table(app, |page, app, duels| {
            let Some(mut scene) = page.scene(app, duels, drawn) else { return };
            let (x, y) = scene.point(at.0, at.1);
            // A die clicked and waiting on a second click is thrown first, unless this is it: then the table is another.
            if page.hands.thrown_again(app, duels, &scene, (x, y), time)
                && let Some(now) = page.scene(app, duels, drawn)
            {
                scene = now;
            }
            if timeline {
                if !secondary {
                    page.hands.scrub_from(who, at);
                }
            } else if let Some(card) = card.filter(|_| duels.ordering.is_some()) {
                if !secondary {
                    page.hands.slide_from(who, card, x);
                }
            } else if scene.covers(x, y) {
                page.hands.press(app, duels, &scene, who, (x, y), (secondary, held), time);
            }
        });
    }

    /// The cover taken off, and what was held as the table turned put down: a press held right through would have been let go of
    /// over the next player's table.
    fn uncover(&mut self, app: &mut App) {
        self.on_table(app, |page, _, duels| {
            page.hands.cut_off(duels);
            duels.covered = false;
        });
    }

    fn lifted(&mut self, app: &mut App, drawn: &Drawn<'_>, who: Who, at: (f32, f32), time: i64) {
        let held = app.holding;
        self.on_table(app, |page, app, duels| {
            let Some(scene) = page.scene(app, duels, drawn) else { return page.hands.cut_off(duels) };
            if page.hands.scrubbed(who) {
                Self::scrub(duels, drawn, at.0);
                return;
            }
            let at = scene.point(at.0, at.1);
            page.hands.ripen(app, duels, &scene, time);
            page.hands.lifted(app, duels, &scene, who, at, held, time);
        });
    }

    fn finger(&mut self, app: &mut App, drawn: &Drawn<'_>, f: Finger, time: i64) -> bool {
        self.at = None;
        let (who, at) = (Who::Finger(f.id), (f.x, f.y));
        match f.phase {
            FingerPhase::Down => self.pressed(app, drawn, (who, at), (false, app.holding), time),
            FingerPhase::Up => self.lifted(app, drawn, who, at, time),
            FingerPhase::Cancelled => self.on_table(app, |page, _, duels| page.hands.cut_off(duels)),
            FingerPhase::Moved => {
                let held = app.holding;
                return self.on_table(app, |page, app, duels| {
                    let Some(scene) = page.scene(app, duels, drawn) else { return false };
                    if page.hands.scrubs(who, at, drawn.density) {
                        return Self::scrub(duels, drawn, at.0);
                    }
                    let ripe = page.hands.ripen(app, duels, &scene, time);
                    ripe | page.hands.moved(app, duels, &scene, who, scene.point(at.0, at.1), held)
                });
            }
        }
        true
    }

    /// Time went by: a press held long enough, the cards on their way, and what stands on the table only for a moment.
    fn tick(&mut self, app: &mut App, drawn: &Drawn<'_>, time: i64) -> bool {
        let moving = self.glides.borrow().moving() || self.dice.borrow().moving();
        self.glides.get_mut().step(time);
        self.dice.get_mut().step(time);
        self.on_table(app, |page, app, duels| {
            let ripe = page.scene(app, duels, drawn).is_some_and(|scene| page.hands.ripen(app, duels, &scene, time));
            duels.voice.rolls = page.dice.borrow().moving();
            moving | ripe | duels.moments(app) | duels.effects.read_on()
        })
    }

    /// What the Spotlight hears while it is open. None where it was not for it.
    fn spotted(&mut self, app: &mut App, input: &Input<'_>) -> Option<Outcome> {
        if app.held::<Duels>().is_none_or(|d| d.spot.open.is_none()) {
            return None;
        }
        let took = self.on_table(app, |_, app, duels| match *input {
            Input::Key(..) | Input::Again(..) => duels.spot_key(app, input),
            Input::Typed(words) => duels.spot_typed(words),
            Input::Query(words) => {
                duels.spot_said(words);
                true
            }
            _ => false,
        });
        match input {
            // A key it leaves alone is still nobody else's: it types.
            Input::Key(..) | Input::Again(..) | Input::Typed(_) | Input::Query(_) => {
                Some(if took { Outcome::done() } else { Outcome::default() })
            }
            _ => None,
        }
    }

    /// What is typed in the field that has the keys. None where it was not for it.
    fn typed(&mut self, app: &mut App, input: &Input<'_>) -> Option<Outcome> {
        // The arrows walk the names under a declaration's field.
        if let Input::Key(key @ ("up" | "down"), false, false, false) | Input::Again(key @ ("up" | "down"), ..) = *input
            && self.writes(shortcut_window::NAME)
        {
            self.on_table(app, |_, app, duels| duels.walk_declared(app, key == "down"));
            return Some(Outcome::done());
        }
        let writing = self.writing.as_mut()?;
        match writing.takes(input) {
            Wrote::Nothing => return None,
            Wrote::Moved => {}
            Wrote::Changed => {
                let (name, text) = (writing.name.clone(), writing.field.text().to_string());
                if name == replay_bar::NOTE_FIELD {
                    self.noting = Some(text);
                    return Some(Outcome::done());
                }
                app.with(|duels: &mut Duels, _| match name.as_str() {
                    chrome::LP_FIELD => duels.lp_typed = text,
                    shortcut_window::TYPE | shortcut_window::NAME => duels.write_in_choice(&text),
                    _ => duels.chat = text,
                });
            }
            Wrote::Done if writing.name == shortcut_window::TYPE => {
                let said = writing.field.text().to_string();
                self.on_table(app, |_, app, duels| duels.typed_answer(app, &said));
            }
            Wrote::Done if writing.name == shortcut_window::NAME => {
                self.on_table(app, |_, app, duels| {
                    let row = duels.choosing().map_or(0, |c| c.cursor);
                    duels.declare(app, row);
                });
            }
            Wrote::Done if writing.name == replay_bar::NOTE_FIELD => {
                let words = self.noting.take().unwrap_or_default();
                self.writing = None;
                self.on_table(app, |_, _, duels| duels.annotate(&words));
            }
            Wrote::Done if writing.name == log::SAY => self.on_table(app, |page, app, duels| {
                if page.writing.as_mut().is_some_and(|writing| log::submit(app, duels, writing)) {
                    page.writing = None;
                }
            }),
            Wrote::Done => {
                let change = writing.field.text().to_string();
                self.on_table(app, |_, app, duels| change_lp(app, duels, &change));
            }
        }
        Some(Outcome::done())
    }

    /// What is pressed on the table's own chrome is done. Whether it was any of it.
    fn on_chrome(&mut self, app: &mut App, duels: &mut Duels, name: &str) -> bool {
        let Some(s) = duels.state().cloned() else { return false };
        if let Some(seat) = name.strip_prefix(chrome::SCORE).and_then(|n| n.parse().ok()) {
            if chrome::aimed(duels, &s, seat) {
                duels.attack(app, None);
            } else {
                duels.attacking = None;
                duels.lp_pad = if duels.lp_pad == Some(seat) { None } else { Some(seat) };
            }
            return true;
        }
        if let Some(what) = name.strip_prefix(chrome::PHASE) {
            let seat_turn = what.parse::<usize>().ok().and_then(|i| DuelPhase::ENTRIES.get(i).copied());
            let end = what == "end" || (what == "next" && s.phase == DuelPhase::End);
            let to = if what == "next" { Some(s.phase.next()) } else { seat_turn };
            if end || to.is_some_and(|to| to != s.phase) {
                duels.go_phase(app, to.filter(|_| !end), end);
            }
            return true;
        }
        if let Some(what) = name.strip_prefix(chrome::STRIP) {
            match what {
                "earlier" => duels.turn_rows(-1),
                "later" => duels.turn_rows(1),
                // Shutting the host's own at a table of two shuffles it already, and answers nothing.
                "shuffle" if duels.looking() => duels.close_strip(),
                "shuffle" => {
                    let seat = duels.strip.map_or(duels.bottom, |(seat, _)| seat);
                    duels.shuffle(app, seat);
                    duels.strip = None;
                }
                _ => duels.close_strip(),
            }
            return true;
        }
        if let Some(what) = name.strip_prefix(chrome::VERB) {
            let menu =
                duels.inspected.and_then(|uid| chrome::verb_menu(app, duels, uid, scene::plays_both(app, duels)));
            if what == "read" {
                duels.drawer = Some(Drawer::Card);
                // Put away behind it: the drawer shut, the next tap would press one of its verbs (B1034).
                duels.show_verbs(false);
                app.scrolls.remove(rails::READ);
            } else if let Some((menu, at)) = menu.zip(what.parse().ok()) {
                wiring::run_verb_item(app, duels, &menu, at);
            }
            return true;
        }
        if let Some(what) = name.strip_prefix(chrome::LP) {
            match what {
                "close" => duels.lp_pad = None,
                "field" => self.writing = Some(Writing::new(chrome::LP_FIELD, &duels.lp_typed, false)),
                change => change_lp(app, duels, change),
            }
            return true;
        }
        match name {
            chrome::CONCEDE => self.conceding = true,
            chrome::CONCEDE_NO => self.conceding = false,
            chrome::CONCEDE_YES => {
                self.conceding = false;
                duels.run_line(app, "concede");
            }
            chrome::SHUFFLE => {
                if let Some((seat, _)) = duels.offer_shuffle.take() {
                    duels.shuffle(app, seat);
                }
            }
            chrome::ATTACK_CANCEL => duels.attacking = None,
            chrome::BATTLE_NO => duels.lets_the_battle_go(),
            chrome::BATTLE_APPLY => duels.apply_battle(app),
            around::FIRST | around::SECOND => {
                if let Some(winner) = s.opening.as_ref().and_then(|o| o.winner) {
                    duels.go_first(app, winner, name == around::FIRST);
                }
            }
            around::SHUT | around::VEIL => duels.drawer = None,
            log::SAY => self.writing = Some(Writing::new(log::SAY, &duels.chat, false)),
            shortcut_window::TYPE | shortcut_window::NAME => {
                let typed = duels.choosing().and_then(|c| c.typed.clone()).unwrap_or_default();
                self.writing = Some(Writing::new(name, &typed, false));
            }
            spotlight::AWAY | spotlight::SHUT => duels.close_spotlight(),
            spotlight::FIELD => {}
            _ => {
                if let Some(tab) = name.strip_prefix(around::TAB) {
                    duels.log_tab = tab == "1";
                } else if let Some(at) = name.strip_prefix(spotlight::ROW).and_then(|n| n.parse().ok()) {
                    duels.spot_choose(app, at);
                } else if let Some(at) = name.strip_prefix(spotlight::RECENT).and_then(|n| n.parse().ok()) {
                    duels.spot_recent(app, at);
                } else {
                    return online::chose(app, duels, name)
                        || net_games::chose(app, duels, name)
                        || own_match::chose(app, duels, name)
                        || picks::chose(app, duels, name)
                        || rails::chose(app, duels, name)
                        || log::chose(app, duels, name)
                        || shortcut_window::chose(app, duels, name);
                }
            }
        }
        true
    }

    /// What is pressed in the replay's bar is done. Whether it was any of it.
    fn on_replay(&mut self, app: &mut App, duels: &mut Duels, name: &str) -> bool {
        match replay_bar::chose(app, duels, name) {
            None => return false,
            Some(replay_bar::Asked::Nothing) => {}
            Some(replay_bar::Asked::Solve) => solve::open(app, duels),
            Some(replay_bar::Asked::Review) => duels.review(app),
            Some(replay_bar::Asked::Better) => {
                let step = duels.review_view(app).and_then(|r| usize::try_from(r.here?.at).ok());
                if let Some(step) = step {
                    duels.seek(step);
                    solve::open(app, duels);
                }
            }
            Some(replay_bar::Asked::Teach) => lessons::open(app, duels),
            Some(replay_bar::Asked::Note) => self.noting = Some(String::new()),
            Some(replay_bar::Asked::Write) => {
                let words = self.noting.clone().unwrap_or_default();
                self.writing = Some(Writing::new(replay_bar::NOTE_FIELD, &words, false));
            }
        }
        true
    }

    /// The page's own row's, and a phone's.
    fn on_bar(app: &mut App, duels: &mut Duels, drawn: &Drawn<'_>, name: &str) -> bool {
        match name {
            bar::NEW => setup::open(app),
            bar::HAND => setup::new_hand(app, duels),
            bar::HAND_BEFORE => duels.turn_to_hand(app, true),
            bar::HAND_AFTER => duels.turn_to_hand(app, false),
            bar::REPLAYS => library::open(app, duels),
            bar::TABLE => {
                if let Some(s) = duels.state().cloned() {
                    app.menu = Some(bar::table_menu(
                        app,
                        duels,
                        &s,
                        drawn.below(name),
                        drawn.placed.press_at(bar::REPLAYS).is_none(),
                    ));
                }
            }
            bar::SEAT | around::ACROSS => duels.swap(app),
            bar::UNDO => duels.undo(app),
            bar::REDO => duels.redo(app),
            bar::COMMAND => duels.open_spotlight("", Mode::Typing),
            bar::LOG if app.builder.form.phone() => {
                duels.toggle_log();
            }
            bar::LOG => app.update_settings(|s| s.duel.log_shown = !s.duel.log_shown),
            bar::FULL => app.run(DeskAction::Immersive),
            _ if room::chose_who_hears(duels, name) => {}
            _ if match_bar::chose(app, duels, name) => {}
            around::TEST => setup::test_hand(app, duels),
            _ => return false,
        }
        true
    }

    /// The box the log is written in has the keys, by theirs. Where the log is out of sight it is turned to first, or nothing would happen and
    /// nothing be said (B1736).
    fn write_in_log(&mut self, duels: &mut Duels) {
        let shown = duels.layout.borrow().as_ref().is_some_and(|l| l.log.is_some());
        if !shown && !duels.log_open() {
            self.turned = true;
            duels.read(Drawer::Log);
        }
        self.writing = Some(Writing::new(log::SAY, &duels.chat, false));
    }

    /// The box let go of by Escape: what stood there before the log was turned to for it is back.
    fn leaves_the_log(&mut self, app: &mut App) {
        let said = self.writing.take().is_some_and(|writing| writing.name == log::SAY);
        if std::mem::take(&mut self.turned) && said {
            self.on_table(app, |_, _, duels| {
                if duels.log_open() {
                    duels.toggle_log();
                }
            });
        }
    }
}

/// Whether the table waits for its next player to take the cover off.
fn covered(app: &App) -> bool {
    app.held::<Duels>().is_some_and(|d| d.covered)
}

/// The replay's timeline when a point of the window is on it: left, top, right and bottom, in pixels.
fn over_timeline(drawn: &Drawn<'_>, (x, y): (f32, f32)) -> Option<[f32; 4]> {
    let [left, top, right, bottom] = drawn.placed.whole(replay_bar::TIMELINE)?;
    (x >= left && x < right && y >= top && y < bottom).then_some([left, top, right, bottom])
}

/// `LpPad`'s change: `lp -1000` on a line, for the seat whose pad is open.
fn change_lp(app: &App, duels: &mut Duels, change: &str) {
    let Some(seat) = duels.lp_pad.filter(|_| !kotlin::trim(change).is_empty()) else { return };
    let whose = if seat == duels.bottom { "" } else { "opp " };
    if duels.run_line(app, &format!("lp {whose}{change}")).ok() {
        duels.lp_pad = None;
    }
}

/// Whether an answer is typed on a phone lying down: the window's bar and the page's own rows give up their room for it, since
/// the soft keyboard takes two thirds of the screen there (B1060).
fn answering(app: &App) -> bool {
    let lying = app.builder.form == crate::builder::Form::Phone { tall: false };
    lying && app.ime > 0 && app.held::<Duels>().is_some_and(|d| shortcut_window::beside_the_table(app, d))
}

/// Whether a point of the page is over the Shortcut window.
fn over_window(drawn: &Drawn<'_>, (x, y): (f32, f32)) -> bool {
    let at = drawn.placed.whole("duel:shortcut");
    at.is_some_and(|[left, top, right, bottom]| (left..right).contains(&x) && (top..bottom).contains(&y))
}

impl Page for Duel {
    fn id(&self) -> PageId {
        PageId::Duel
    }

    fn takes_the_bar(&self, app: &App) -> bool {
        answering(app)
    }

    /// The line typed and a seat's life points stand over the table where they stand: on a phone lying down that is under the soft
    /// keyboard, and the page is raised (B1298); as it is for the log's box, where the log is low in its column (B1342). Not while the
    /// keys are a question's, which makes its own room: a pad left open under it would lift the question off the screen (B1349).
    fn raised_for(&self, app: &App) -> Option<&str> {
        if self.typing_over(app).is_some() {
            return None;
        }
        let duels = app.held::<Duels>()?;
        let line = duels.spot.open.is_some().then_some(spotlight::FIELD);
        let says = || self.writing.as_ref().is_some_and(|w| w.name == log::SAY).then_some(log::SAY);
        line.or(duels.lp_pad.is_some().then_some(chrome::LP_FIELD)).or_else(says)
    }

    /// The Shortcut window's own fields: it makes room for the keyboard by itself, and the table stays as it is.
    fn typing_over<'a>(&'a self, _app: &'a App) -> Option<Cow<'a, str>> {
        self.writing
            .as_ref()
            .map(|w| w.name.as_str())
            .filter(|name| name.starts_with(shortcut_window::WINDOW))
            .map(Cow::from)
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        let duels = app.held::<Duels>();
        if self.waits.is_some() && duels.is_none() {
            let words = kit.label(READING, true);
            return Node::stack((Bias::CENTER, Bias::CENTER), vec![words]).with(Modifier::FillMaxSize);
        }
        if let Some(duels) = duels.filter(|d| d.covered) {
            return around::cover(kit, duels, (room.width, room.height));
        }
        let mut rows = Vec::new();
        let mut used = 0;
        let beside = !answering(app) && duels.is_some_and(|d| self.beside(kit, app, d, room));
        if beside {
            // They stand over the card's column.
        } else if let Some(bar) = duels.and_then(|d| self.replay_bar(kit, app, d, room.width, false)) {
            rows.push(bar);
        } else if (app.builder.form.phone() && !answering(app))
            || (!app.builder.form.phone() && bar::crowded(kit, duels, room.left + room.width))
        {
            rows = bar::own_rows(kit, app, duels, room.width);
        }
        if !rows.is_empty() {
            // What is watched never takes the table's place on a phone: its rows scroll past their share (LATER 52).
            let watched = duels.is_some_and(|d| d.replay.is_some() || d.spectating());
            let share = if watched && app.builder.form.phone() { ROWS_SHARE } else { 1.0 };
            let (held, tall) = held(kit, app, rows, room.width, (room.height as f32 * share) as i32);
            (rows, used) = (vec![held], tall);
        }
        let left = Room { top: room.top + used, height: (room.height - used).max(0), ..room };
        rows.push(self.area_with(kit, app, left, beside, || around::empty(kit, app)).weighted(1.0, true));
        Node::column(0, Bias::START, rows).with(Modifier::FillMaxSize)
    }

    fn bar<'a>(&'a self, kit: &'a Kit, app: &'a App, room: Room) -> Bar<'a> {
        let narrow = ((room.left + room.width) as f32) / kit.density < NARROW;
        // Under the cover nothing is done to the table, and nothing says it could be.
        if covered(app) {
            return Bar::Own { edge: None, items: Box::new(|_: f32| Node::space()), switches: false };
        }
        let crowded = bar::crowded(kit, app.held::<Duels>(), room.left + room.width);
        let fit = bar::Fit { narrow, phone: false, crowded };
        let items = Box::new(move |_: f32| bar::bar(kit, app, app.held::<Duels>(), fit));
        Bar::Own { edge: None, items, switches: false }
    }

    fn commands(&self, _app: &App, _here: bool) -> Vec<Command> {
        let title = PageId::Duel.title();
        vec![
            Command::new(title, "Duel Companion \u{b7} life points, timer and cards", |app: &mut App| {
                app.asked.push(Ask::Companion);
            }),
            Command::new(title, "New duel", |app: &mut App| app.go(PageId::Duel, Some(ASK_NEW.into()))),
            Command::new(title, "Test hand: the builder's deck, one player", test_hand),
            Command::new(title, "Replays: keep this duel, watch one again", |app: &mut App| {
                app.go(PageId::Duel, Some(ASK_REPLAYS.into()));
            }),
        ]
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        if covered(app) {
            if name == around::COVER {
                self.uncover(app);
            }
            return Outcome::done();
        }
        if asks::chose(app, name) {
            return Outcome::done();
        }
        if self.waits.is_some() {
            return Outcome::default();
        }
        if name == rails::LOBBY {
            crate::lounge::desk::open(app);
            return Outcome::done();
        }
        let known = self.on_table(app, |page, app, duels| {
            if name == chrome::PHASE_NOW {
                if let Some(s) = duels.state() {
                    app.menu = Some(Menu::new("duelphase", drawn.below(name), chrome::phase_menu(s)));
                }
                return true;
            }
            page.on_replay(app, duels, name)
                || Self::on_bar(app, duels, drawn, name)
                || page.on_chrome(app, duels, name)
        });
        if known { Outcome::done() } else { Outcome::default() }
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        if self.waits.is_some() && first_look::ready::<Files>(app) {
            let about = self.waits.take().filter(|about| !about.is_empty());
            self.open(app, about.as_deref());
            return Outcome::done();
        }
        if !self.on || app.held::<Duels>().is_none() {
            return Outcome::default();
        }
        self.ahead = app.held::<Duels>().map(|d| time - d.now());
        if covered(app) {
            // Nothing under the cover hears a hand, and what was held as the table turned is put down where it was: its press is let go
            // of here, and would have been the next player's. Where the pointer is, it is once the cover is off.
            self.writing = None;
            self.on_table(app, |page, _, duels| page.hands.cut_off(duels));
            match input {
                Input::Moved(x, y) => self.at = Some((x, y)),
                Input::Left => self.at = None,
                _ => {}
            }
            return Outcome::default();
        }
        let down =
            matches!(input, Input::Pressed(..)) || matches!(input, Input::Finger(f) if f.phase == FingerPhase::Down);
        // A press anywhere else lets the field go, and goes on to do what it does.
        let let_go = down && self.writing.take().is_some();
        if let_go {
            self.turned = false;
        }
        if let Some(took) = self.spotted(app, &input).or_else(|| self.typed(app, &input)) {
            return took;
        }
        let redraw = match input {
            Input::Moved(x, y) => self.moved(app, drawn, (x, y), time),
            Input::Pressed(x, y, button, shift) => {
                self.at = Some((x, y));
                let held = Holding { shift, ..app.holding };
                self.pressed(app, drawn, (Who::Mouse, (x, y)), (button == Button::Secondary, held), time);
                self.point(app, drawn);
                true
            }
            Input::Released(x, y, Button::Primary | Button::Secondary) => {
                self.lifted(app, drawn, Who::Mouse, (x, y), time);
                self.point(app, drawn);
                true
            }
            Input::Left => {
                self.at = None;
                let left = !self.hands.busy() && self.on_table(app, |_, _, duels| Hands::leave(duels));
                left | self.point(app, drawn)
            }
            Input::Lost => {
                self.on_table(app, |page, _, duels| page.hands.cut_off(duels));
                true
            }
            Input::Wheel(wheel) => self.at.is_some_and(|at| {
                self.on_table(app, |page, app, duels| {
                    let scene = page.scene(app, duels, drawn);
                    scene.is_some_and(|scene| Hands::wheel(duels, &scene, scene.point(at.0, at.1), wheel.notches))
                })
            }),
            Input::Finger(f) => self.finger(app, drawn, f, time),
            Input::Tick => self.tick(app, drawn, time),
            // A letter that is no key of the duel's opens the command line on it.
            Input::Key(name, false, _, false) if !let_go && self.writing.is_none() => {
                let letter = name.len() == 1 && name.starts_with(|c: char| c.is_ascii_lowercase());
                let on = letter && app.held::<Duels>().is_some_and(|d| d.replay.is_none() && d.shown().is_some());
                if on {
                    self.on_table(app, |_, _, duels| {
                        // While the Shortcut window asks, a letter types its answer, never a command.
                        if !duels.type_in_choice(name) {
                            duels.open_spotlight(name, Mode::Typing);
                        }
                    });
                    // The letter is in the box: what the same key types is not typed into it again.
                    return Outcome::done();
                }
                false
            }
            _ => false,
        };
        Outcome { redraw: redraw || let_go, ..Outcome::default() }
    }

    fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        if !self.on || app.held::<Duels>().is_none() {
            return false;
        }
        if covered(app) {
            return app.desk.caption.take().is_some();
        }
        let mut changed = log::follow(app, drawn, (&mut self.read, &self.log));
        // What a menu's row, the palette or Ai did to the table is followed here first, and what came of it is drawn (B1813).
        let score = |app: &App| app.held::<Duels>().and_then(Duels::match_stands);
        let stood = score(app);
        self.on_table(app, |_, app, duels| duels.effects.look(app));
        changed |= stood != score(app);
        // On a phone another card is read from its name: scrolled as the one before it was, its name was out of sight. Not Kotlin's.
        changed |= app.builder.form.phone()
            && self.on_table(app, |page, app, duels| {
                let reads = duels.reading(app);
                let other = reads.is_some() && reads != page.card_read;
                page.card_read = reads.or(page.card_read);
                other && app.scrolls.remove(rails::READ).is_some_and(|by| by > 0.0)
            });
        changed |= self.on_table(app, |page, app, duels| {
            let shape = duels.layout.borrow().as_ref().map(|l| (l.width, l.height, l.two_sided));
            let now = shape.map(|shape| (duels.turn(), shape));
            let mut moved = false;
            if now != page.made_good {
                page.made_good = now;
                let was = (duels.focus(), duels.picked);
                duels.refocus(app);
                moved = was != (duels.focus(), duels.picked);
            }
            if app.listened {
                let scene = page.scene(app, duels, drawn);
                let viewer =
                    scene.as_ref().and_then(|scene| if let [one] = scene.viewers[..] { Some(one) } else { None });
                log::heard(app, duels, (&page.log, &page.dice), viewer, &mut page.heard);
            } else {
                page.heard = None;
            }
            // What is under a pointer that did not move is another card once the table is.
            if let Some(at) = page.at.filter(|_| !page.hands.busy() && !app.builder.form.touch())
                && let Some(scene) = page.scene(app, duels, drawn)
            {
                let (x, y) = scene.point(at.0, at.1);
                let over = scene.covers(x, y) && duels.spot.open.is_none();
                moved |= if over { page.hands.hover(duels, &scene, (x, y)) } else { Hands::leave(duels) };
            }
            moved
        });
        changed | std::mem::take(&mut self.glides.get_mut().jumped) | self.point(app, drawn)
    }

    fn wakes(&self, app: &App) -> Option<i64> {
        let duels = app.held::<Duels>().filter(|_| self.on)?;
        let moving = (self.glides.borrow().moving() || self.dice.borrow().moving()).then_some(i64::MIN);
        let moment = duels.next_moment(app).map(|at| self.ahead.map_or(i64::MIN, |ahead| at + ahead));
        // The written effects are read a few at a time.
        let reading = duels.effects.reading().then_some(i64::MIN);
        moving.into_iter().chain(reading).chain(moment).chain(self.hands.due()).min()
    }

    fn many_lines(&self) -> bool {
        self.writing.as_ref().is_some_and(Writing::many_lines)
    }

    fn edits(&mut self, app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
            || (self.on && app.with(|duels: &mut Duels, _| duels.spot_edits(change)))
    }

    fn field<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        let spot = || app.held::<Duels>()?.spot.open.as_ref().filter(|_| self.on).map(|st| st.text.as_str());
        self.writing.as_ref().map(|w| w.field.text()).or_else(spot)
    }

    fn stands(&self, app: &App) -> Option<String> {
        let d = app.held::<Duels>().filter(|d| self.on && !d.covered && d.by_keys() && d.drawer.is_none())?;
        if let Some(at) = d.verb_cursor.filter(|_| d.verbs_shown()) {
            return Some(format!("{}{at}", chrome::VERB));
        }
        Some(match (d.focus()?, d.focus_uid(app)) {
            (FocusSlot::Pile(seat, kind), _) => format!("{}{seat}:{}", table::PILE, kind.label()),
            (_, Some(uid)) => format!("{}{uid}", table::CARD),
            (_, None) => table::FOCUS.to_string(),
        })
    }

    fn asked(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str, ask: desk::Ask) -> Option<Outcome> {
        if self.waits.is_some() {
            return None;
        }
        let done = self.on_table(app, |page, app, duels| {
            let scene = page.scene(app, duels, drawn)?;
            let (slot, hit) = if let Some(uid) = name.strip_prefix(table::CARD) {
                let f = scene.shown(uid.parse().ok()?)?;
                let slot = duel_focus::slot_of(&scene.state, f.uid, duels.strip, &duels.eyes(&scene.viewers));
                (slot.ok()??, Hit::Card(*f))
            } else if let Some(pile) = name.strip_prefix(table::PILE) {
                let (seat, kind) = pile.split_once(':')?;
                let seat = seat.parse().ok()?;
                let kind = PileKind::ENTRIES.iter().copied().find(|own| own.label() == kind)?;
                (FocusSlot::Pile(seat, kind), Hit::Pile(seat, kind))
            } else {
                (duels.focus().filter(|_| name == table::FOCUS)?, Hit::Table)
            };
            match (ask, hit) {
                (desk::Ask::Other, Hit::Table) => {}
                (desk::Ask::Other, hit) => Hands::others(app, duels, &scene, &hit),
                _ => wiring::enter_at(app, duels, slot),
            }
            Some(())
        });
        done.map(|()| Outcome { handled: true, ..Outcome::done() })
    }

    fn scope(&self, app: &App, context: &mut DeskContext) {
        context.on_duel = true;
        context.choosing = app.held::<Duels>().is_some_and(|d| d.choosing().is_some());
        context.replaying = app.held::<Duels>().is_some_and(|d| d.replay.is_some());
    }

    fn holds(&self, app: &App, chord: &KeyChord<'_>) -> Option<DeskAction> {
        // In a box that holds words heard, or that listens, M is the voice's key, never an m of the line's.
        let plain = KeyChord { key: "m", ctrl: false, shift: false, alt: false };
        let open = app.held::<Duels>().filter(|_| self.on && self.writing.is_none())?.spot.open.as_ref()?;
        let voiced = open.heard.is_some() || open.mode == Mode::Listening;
        (voiced && *chord == plain).then_some(DeskAction::DuelVoice)
    }

    fn hold(&mut self, app: &mut App, what: Hold<'_>, down: bool) -> Option<Outcome> {
        if covered(app) {
            return Some(Outcome::done());
        }
        let voice = matches!(what, Hold::Key(DeskAction::DuelVoice) | Hold::Press(bar::SPEAK));
        if !voice || app.held::<Duels>().is_none() {
            return None;
        }
        self.on_table(app, |_, app, duels| if down { duels.voice_press(app) } else { duels.voice_release() });
        Some(Outcome::done())
    }

    fn unwinds(&self, app: &App, flags: &mut BackFlags) {
        // Esc in the Shortcut window's own field shuts it at once: what is typed goes first of all.
        flags.focus = self.writing.is_some() && !self.in_window();
        flags.siding = app.held::<Duels>().is_some_and(|d| wiring::dismisses(app, d));
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        if self.waits.is_some() {
            return;
        }
        match what {
            Unwind::Focus => self.leaves_the_log(app),
            _ => {
                self.on_table(app, |_, app, duels| wiring::dismiss(app, duels));
            }
        }
    }

    fn run(&mut self, app: &mut App, _drawn: &Drawn<'_>, action: DeskAction) -> Outcome {
        if !self.on {
            return Outcome::default();
        }
        if covered(app) {
            if action == DeskAction::DuelFocusAct {
                self.uncover(app);
            }
            return Outcome { handled: true, ..Outcome::done() };
        }
        match action {
            DeskAction::Undo => self.on_table(app, |_, app, duels| duels.undo(app)),
            DeskAction::Redo => self.on_table(app, |_, app, duels| duels.redo(app)),
            action if wiring::answers(action) => {
                let asked = self.on_table(app, |_, app, duels| wiring::run(app, duels, action));
                match asked {
                    wiring::Asked::Nothing => {}
                    wiring::Asked::Setup => setup::open(app),
                    wiring::Asked::Chat => self.on_table(app, |page, _, duels| page.write_in_log(duels)),
                }
            }
            _ => return Outcome::default(),
        }
        Outcome { handled: true, ..Outcome::done() }
    }

    fn open(&mut self, app: &mut App, about: Option<&str>) {
        if !first_look::ready::<Files>(app) {
            // Nothing is on the table yet, and nothing of the page is asked of it.
            self.waits = Some(about.unwrap_or_default().to_string());
            return;
        }
        self.on = true;
        self.on_table(app, |_, app, duels| {
            duels.plays_on();
            duels.voice.begins_anew();
            duels.warm_the_voice(app);
            if about == Some(ASK_REPLAYS) {
                library::open(app, duels);
            }
            if about == Some(ASK_TEST) {
                setup::test_hand(app, duels);
            }
        });
        if about == Some(ASK_NEW) {
            setup::open(app);
        }
    }

    fn close(&mut self, app: &mut App) {
        if self.waits.take().is_some() {
            return;
        }
        self.on = false;
        self.at = None;
        self.writing = None;
        self.conceding = false;
        self.on_table(app, |page, _, duels| {
            page.hands.cut_off(duels);
            Hands::leave(duels);
            duels.close_solver();
            duels.stop_review();
            duels.waits_no_more();
            duels.voice_cancel();
            duels.stop_the_search();
        });
        app.desk.caption = None;
        self.glides.get_mut().forget();
        self.dice.get_mut().forget();
    }
}

/// What the pool says of a duel's cards, and of no other.
struct Named(std::collections::HashMap<i32, Option<neue_core::duel::verbs::DuelCardInfo>>);

impl neue_core::duel::verbs::DuelCatalog for Named {
    fn info(&self, code: i32) -> Option<neue_core::duel::verbs::DuelCardInfo> {
        self.0.get(&code).cloned().flatten()
    }
}

/// The replay `id` put on the table at step `at`, as another page asks for it. Whether it was; why not is said.
pub(crate) fn shows(app: &mut App, id: &str, at: Option<usize>) -> bool {
    library::told(app, |duels, _| duels.open_replay(id, at))
}

/// The table as it stands with what its cards are called, when Ai's words are read across it: a duel for two on this device
/// alone.
pub(crate) fn seen_by_both(app: &mut App) -> Option<SeenByBoth> {
    use neue_core::duel::verbs::DuelCatalog as _;
    app.with(|duels: &mut Duels, app| {
        let state =
            duels.game.as_ref().filter(|g| duels.net.role.is_none() && !g.state.solo).map(|g| g.state.clone())?;
        let pool = duels.pool(app);
        let known = state.cards.values().map(|c| (c.code, pool.info(c.code))).collect();
        Some((state, std::rc::Rc::new(Named(known)) as _))
    })
}

/// Words of Ai's from the duel's own conversation as the person may read them: its hidden cards "a card".
pub(crate) fn as_the_log_says(app: &mut App, words: String) -> String {
    let Some((state, catalog)) = seen_by_both(app) else { return words };
    let seat = app.settings().duel.ai_seat;
    neue_core::duel::ai::secrets::redact(&words, &state, 1 - seat, seat, catalog.as_ref()).text
}

/// A table, and what its cards are called.
pub(crate) type SeenByBoth =
    (std::rc::Rc<neue_core::duel::state::DuelState>, std::rc::Rc<dyn neue_core::duel::verbs::DuelCatalog>);
