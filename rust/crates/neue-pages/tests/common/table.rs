//! The duel's table in a window over a folder of its own, with two decks of made-up cards on it, and what presses it: a mouse,
//! a finger, the keys and a line typed.

use std::cell::Cell;
use std::path::Path;

use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{DuelAction, Move, Pile, Place, Zone};
use neue_core::duel::log::{DuelCodec, DuelHeader, SeatSetup};
use neue_core::duel::state::{DuelState, PileKind, ZoneKind};
use neue_core::layout::duel_focus::FocusSlot;
use neue_core::layout::duel_layout::DuelSpot;
use neue_core::layout::slot::Slot;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_kit::kit::Role;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Holding, Input, Wheel, WheelSystem};
use neue_pages::fingers::FingerPhase;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;
use serde_json::Value;

use super::hands::Hands;
use super::window::Window;

/// The moment every duel of a test is played in, so the logs of two are the same to the byte.
pub const MOMENT: i64 = 1_800_000_000_000;

pub const NAMES: [&str; 2] = ["Robin", "Sam"];

pub struct Table {
    pub window: Window,
}

thread_local! {
    /// The wall's clock, which moves only when a test says so ([`Table::pass`]).
    static NOW: Cell<i64> = const { Cell::new(MOMENT) };
}

/// A zone of a seat's own.
pub fn zone(seat: i32, kind: ZoneKind, index: i32) -> Place {
    Place::Zone(Zone { seat, kind, index })
}

/// A seat's pile, on top.
pub fn onto(seat: i32, kind: PileKind) -> Place {
    Place::Pile(Pile { seat, kind, at: None })
}

/// A case of a parity lane, its input and what Kotlin answered.
pub fn lane_case(lane: &str, name: &str) -> (Value, Value) {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../../fixtures/parity/{lane}.json"));
    let lane: Value = serde_json::from_str(&std::fs::read_to_string(file).expect("the lane")).expect("JSON");
    let cases = lane["cases"].as_array().expect("cases");
    let case = cases.iter().find(|case| case["name"] == name).unwrap_or_else(|| panic!("no case {name:?}"));
    (case["input"].clone(), case["expect"].clone())
}

/// A card a lane's catalogue tells of, as the pool holds it.
fn card_of(code: i32, says: &Value) -> Card {
    let kind = says["kind"].as_str().expect("a kind");
    let frame = match kind {
        "SPELL" | "FIELD_SPELL" => "spell",
        "TRAP" => "trap",
        "TOKEN" => "token",
        "EXTRA_MONSTER" if says["link"] == true => "link",
        "EXTRA_MONSTER" if says["pendulum"] == true => "fusion_pendulum",
        "EXTRA_MONSTER" => "fusion",
        _ if says["pendulum"] == true => "effect_pendulum",
        _ => "effect",
    };
    let number = |of: &str| says[of].as_i64().and_then(|n| i32::try_from(n).ok());
    let description = match says["handCost"].as_str() {
        Some("GY") => "You can discard this card; it is made up.",
        Some(_) => "You can banish this card from your hand; it is made up.",
        None => "A made-up card.",
    };
    Card {
        id: CardId(code),
        name: says["name"].as_str().expect("a name").into(),
        frame_type: frame.into(),
        description: description.into(),
        race: says["sub"].as_str().map(str::to_string),
        atk: number("atk"),
        def: number("def"),
        ..Card::default()
    }
}

/// The wall's clock put to a moment, for two tables that live through the same time; the moment it stood at.
pub fn clock_at(moment: i64) -> i64 {
    NOW.replace(moment)
}

fn at_one_moment() -> i64 {
    NOW.get()
}

/// Two decks of monsters and traps by turns, five cards to a hand, and no roll for who goes first.
pub fn header(window: &Window) -> DuelHeader {
    let cards = window.hands.app.builder.cards.cards();
    let of = |frame: &str| cards.iter().filter(|c| c.type_name == frame).map(|c| c.id.0).collect::<Vec<i32>>();
    let (monsters, traps) = (of("Effect Monster"), of("Trap Card"));
    let main = |from: usize| -> Vec<i32> {
        (0..40)
            .map(|i| if i % 2 == 0 { monsters[(from + i) % monsters.len()] } else { traps[i % traps.len()] })
            .collect()
    };
    let extra: Vec<i32> = of("Link Monster");
    let seat =
        |i: usize| SeatSetup { name: NAMES[i].into(), main: main(i), extra: extra.clone(), ..SeatSetup::default() };
    DuelHeader { id: "made-up".into(), seed: 41, seats: vec![seat(0), seat(1)], ..DuelHeader::default() }
}

impl Table {
    /// The page with a duel dealt.
    pub fn new(form: Form, size: (i32, i32), density: f32) -> Self {
        Self::bare(form, size, density).begun()
    }

    /// The page with nothing on it.
    pub fn bare(form: Form, size: (i32, i32), density: f32) -> Self {
        Self::over(Window::bare(form, size, density))
    }

    /// The same in a window made ready for it.
    pub fn over(mut window: Window) -> Self {
        window.go(PageId::Duel);
        let mut table = Table { window };
        table.duels(|d, _| d.clock = at_one_moment);
        table
    }

    /// The duel begun there.
    #[must_use]
    pub fn begun(mut self) -> Self {
        let header = header(&self.window);
        self.duels(|d, app| d.start(app, &header));
        self
    }

    /// The page with the duel of a parity case dealt: its header, over the cards its catalogue names. `case` is the case's
    /// input.
    pub fn of_the_lanes(form: Form, size: (i32, i32), density: f32, case: &Value) -> Self {
        let mut table = Self::bare(form, size, density);
        let catalog = case["catalog"].as_object().expect("a catalogue");
        let mut cards = table.window.hands.app.builder.cards.cards().to_vec();
        cards.extend(catalog.iter().map(|(code, says)| card_of(code.parse().expect("a passcode"), says)));
        table.window.hands.app.builder.cards = CardIndex::build(cards).into();
        let text = format!(r#"{{"header":{}}}"#, case["header"].as_str().expect("a header"));
        let header = DuelCodec::decode(&text).expect("a duel").header;
        // Each line of a case is one move, and nothing is drawn but by a line.
        table.window.hands.app.update_settings(|s| s.duel.auto_draw = false);
        table.duels(|d, app| d.start(app, &header));
        table
    }

    pub fn desk() -> Self {
        Self::new(Form::Desk, (1920, 1080), 1.0)
    }

    pub fn tablet() -> Self {
        Self::new(Form::Tablet, (2560, 1600), 2.0)
    }

    pub fn phone() -> Self {
        Self::new(Form::Phone { tall: true }, (1080, 2400), 2.625)
    }

    /// Whether `words`, in `role`, stand on one line with the width they ask for.
    pub fn whole(&self, words: &str, role: Role) -> bool {
        let read = self.window.hands.page.readings();
        let wide = read.iter().filter(|r| r.value == words).map(|r| r.exact[2] - r.exact[0]).fold(0.0, f32::max);
        wide + 1.0 >= self.window.hands.kit.width_of(words, role) as f32
    }

    /// The app closed and opened again over the same folder, on the desk: the page finds what it kept.
    pub fn opened_again(&mut self) {
        let root = self.window.hands.app.folder.clone();
        let settings = self.window.hands.app.settings().clone();
        let mut hands = Hands::new(Form::Desk, 1920, 1080, 1.0);
        hands.app.folder = root;
        hands.app.update_settings(|s| *s = settings);
        self.window.hands = hands;
        self.window.go(PageId::Duel);
        self.still();
    }

    /// Something done to the duel by its own hands, and the page laid out after it.
    pub fn duels<R>(&mut self, does: impl FnOnce(&mut Duels, &mut neue_pages::shell::App) -> R) -> R {
        let answer = self.window.hands.app.with(does);
        self.window.settled();
        self.still();
        answer
    }

    pub fn duel(&self) -> &Duels {
        self.window.hands.app.held::<Duels>().expect("the duel page")
    }

    pub fn state(&self) -> DuelState {
        (**self.duel().state().expect("a duel")).clone()
    }

    pub fn bottom(&self) -> i32 {
        self.duel().bottom
    }

    pub fn hand(&self, seat: i32) -> Vec<i32> {
        self.pile(seat, PileKind::Hand)
    }

    pub fn pile(&self, seat: i32, kind: PileKind) -> Vec<i32> {
        self.state().seat(seat).expect("a seat").pile(kind).to_vec()
    }

    pub fn zone(&self, seat: i32, kind: ZoneKind, index: i32) -> Option<i32> {
        self.state().at(&Zone { seat, kind, index }).expect("a zone")
    }

    /// Whether a card stands in one of its seat's own Main Monster Zones.
    pub fn stands(&self, seat: i32, uid: i32) -> bool {
        (0..5).any(|i| self.zone(seat, ZoneKind::Monster, i) == Some(uid))
    }

    /// The row of the open menu that says `words`, pressed.
    pub fn choose(&mut self, words: &str) {
        let menu = self.window.hands.app.menu.as_ref().expect("a menu");
        let row = menu.rows.iter().find(|row| row.entry.label == words).unwrap_or_else(|| panic!("no row {words:?}"));
        let name = format!("menu:{}:{}", menu.name, row.key);
        self.window.click(&name);
        self.still();
    }

    /// The wheel turned over a point.
    pub fn wheel(&mut self, at: (f32, f32), notches: f32) {
        self.window.point(at);
        let wheel = Wheel { notches, shift: false, system: WheelSystem::Windows, lines: 3.0 };
        self.window.hands.dispatch(Input::Wheel(wheel));
        self.still();
    }

    /// The dialog standing over the page turned until a press of its is in view: its box, as laid out.
    pub fn reach(&mut self, name: &str) -> [f32; 4] {
        let size = self.window.hands.size;
        let (w, h) = (size.0 as f32, size.1 as f32);
        for notches in std::iter::once(-60.0).chain(std::iter::repeat_n(1.0, 60)) {
            self.wheel((w / 2.0, h / 2.0), notches);
            let whole = |at: &[f32; 4]| at[1] >= 0.0 && at[3] <= h && at[3] - at[1] >= 8.0;
            if let Some(at) = self.window.hands.page.press_at(name).filter(whole) {
                return at;
            }
        }
        panic!("no {name}: {:?}", self.window.set())
    }

    /// Every word of the window: what is drawn and read aloud, every caption, tip and reason, the menu open, the caption by
    /// the pointer and the last note.
    pub fn everything(&self) -> Vec<String> {
        let page = &self.window.hands.page;
        let mut out: Vec<String> = page.readings().into_iter().map(|r| r.value).collect();
        for (press, _) in page.presses() {
            out.extend([&press.caption, &press.label, &press.tip, &press.reason].into_iter().flatten().cloned());
        }
        out.extend(self.window.menu());
        out.extend([self.caption(), self.note()]);
        out
    }

    /// What a card is called.
    pub fn name(&self, uid: i32) -> String {
        let code = self.state().card(uid).expect("a card").code;
        let cards = self.window.hands.app.builder.cards.cards();
        cards.iter().find(|c| c.id.0 == code).expect("a card of the pool").name.clone()
    }

    pub fn is_monster(&self, uid: i32) -> bool {
        let name = self.name(uid);
        let cards = self.window.hands.app.builder.cards.cards();
        cards.iter().any(|c| c.name == name && c.type_name.contains("Monster"))
    }

    /// The `n`th monster, or the `n`th other card, of a hand.
    pub fn held(&self, seat: i32, monster: bool, n: usize) -> i32 {
        self.hand(seat).into_iter().filter(|u| self.is_monster(*u) == monster).nth(n).expect("such a card in the hand")
    }

    /// A monster of the near seat's hand, put face-up in the middle of its zones.
    pub fn zone_card(&mut self) -> i32 {
        let uid = self.held(0, true, 0);
        self.put(uid, zone(0, ZoneKind::Monster, 2));
        uid
    }

    /// The duel as it is written, its log to the last byte.
    pub fn log(&self) -> String {
        let game = self.duel().game.as_ref().expect("a duel");
        DuelCodec::encode(&game.record("", None, None, 0)).expect("a log")
    }

    /// A line played by the duel's own command line, for a test whose hands do something else.
    pub fn played(&mut self, line: &str) {
        let ran = self.duels(|d, app| d.run_line(app, line));
        assert!(ran.ok(), "{line:?}: {:?}", ran.words());
    }

    /// A card put somewhere by the table's own hand, face-up and in attack in a zone.
    pub fn put(&mut self, uid: i32, to: Place) {
        let pos = matches!(to, Place::Zone(_)).then_some(CardPosition::FaceUpAtk);
        let put = Move { uid, to, pos, how: pos.map(|_| "special".into()), over: false };
        let done = self.duels(|d, app| d.act(app, &[DuelAction::Move(put)], Some(d.seat_for(uid))));
        assert!(done, "card {uid} is put there");
    }

    /// How many entries the log has.
    pub fn entries(&self) -> usize {
        self.duel().game.as_ref().map_or(0, |g| g.entries.len())
    }

    /// What the last note says.
    pub fn note(&self) -> String {
        self.window.hands.app.notes.said().map(|note| note.words().to_string()).unwrap_or_default()
    }

    /// The caption beside the pointer.
    pub fn caption(&self) -> String {
        // As the window shows it, and not only as the table has it ready.
        let hands = &self.window.hands;
        hands.shell.caption(&hands.app).map(|c| c.words.clone()).unwrap_or_default()
    }

    /// The cards come to rest and the page as it then stands.
    pub fn still(&mut self) {
        self.window.hands.wait(2_000);
        self.window.hands.lay_out();
    }

    /// Time goes by on the wall's clock and the window's alike.
    pub fn pass(&mut self, ms: i64) {
        for _ in 0..ms / 50 {
            NOW.set(NOW.get() + 50);
            self.window.hands.wait(50);
            self.window.hands.dispatch(Input::Tick);
        }
    }

    /// The table's own box in the window.
    pub fn felt(&self) -> [f32; 4] {
        self.window.hands.page.whole("duel:table").expect("a table")
    }

    /// The middle of a slot of the layout, in the window's pixels.
    fn middle(&self, slot: Slot) -> (f32, f32) {
        let ([left, top, ..], d) = (self.felt(), self.window.hands.kit.density);
        (left + slot.center_x() * d, top + slot.center_y() * d)
    }

    pub fn spot(&self, spot: DuelSpot) -> (f32, f32) {
        let place = self.duel().layout.borrow().as_ref().and_then(|l| l.get(spot)).expect("a place of the layout");
        self.middle(place)
    }

    pub fn at_zone(&self, seat: i32, kind: ZoneKind, index: i32) -> (f32, f32) {
        let layout = self.duel().layout.borrow();
        let slot = layout.as_ref().and_then(|l| l.zone(Zone { seat, kind, index })).expect("a zone of the layout");
        self.middle(slot)
    }

    /// The middle of an empty zone nothing else stands over.
    pub fn bare_felt(&self) -> (f32, f32) {
        let zones = (0..2).flat_map(|seat| [ZoneKind::Spell, ZoneKind::Monster].map(|kind| (seat, kind)));
        let mut places = zones.flat_map(|(seat, kind)| (0..5).map(move |i| (seat, kind, i)));
        let bare = places.find(|(seat, kind, i)| {
            let at = self.at_zone(*seat, *kind, *i);
            self.zone(*seat, *kind, *i).is_none() && self.window.hands.page.pressed(at.0, at.1).is_none()
        });
        let (seat, kind, i) = bare.expect("a zone in sight");
        self.at_zone(seat, kind, i)
    }

    /// Where the keys' focus is.
    pub fn spot_of_focus(&self) -> (f32, f32) {
        match self.duel().focus().expect("a focus") {
            FocusSlot::Zone(z) => self.at_zone(z.seat, z.kind, z.index),
            FocusSlot::Pile(seat, kind) | FocusSlot::PileCard(seat, kind, _) => self.at_pile(seat, kind),
            FocusSlot::HandCard(seat, _) => self.at_pile(seat, PileKind::Hand),
            FocusSlot::Link(_) => self.spot(DuelSpot::Chain),
        }
    }

    pub fn at_pile(&self, seat: i32, kind: PileKind) -> (f32, f32) {
        let layout = self.duel().layout.borrow();
        let slot = layout.as_ref().and_then(|l| l.pile(seat, kind)).expect("a pile of the layout");
        self.middle(slot)
    }

    /// Where a card is drawn: the part of it no other lies on, near its left edge in a hand.
    pub fn card(&self, uid: i32) -> (f32, f32) {
        let name = format!("duel:card:{uid}");
        let [left, top, right, foot] = self.window.hands.page.whole(&name).unwrap_or_else(|| panic!("no {name}"));
        (left + (right - left) * 0.2, f32::midpoint(top, foot))
    }

    pub fn has_card(&self, uid: i32) -> bool {
        self.window.hands.page.whole(&format!("duel:card:{uid}")).is_some()
    }

    // ---- a mouse

    pub fn click_at(&mut self, at: (f32, f32), button: Button) {
        self.window.click_at(at, button);
        self.still();
    }

    /// The pointer goes to what is called `name` and presses it where it then is: a hand closes behind a pointer that leaves
    /// it, and the verbs over its card come down with it.
    pub fn click(&mut self, name: &str) {
        self.window.point(self.window.at(name));
        self.still();
        self.window.click(name);
        self.still();
    }

    /// The modifiers go down, or come up.
    pub fn hold(&mut self, held: Holding) {
        self.window.hands.dispatch(Input::Holding(held));
    }

    /// A click with Shift held.
    pub fn shift_click(&mut self, at: (f32, f32)) {
        let hands = &mut self.window.hands;
        hands.dispatch(Input::Moved(at.0, at.1));
        hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, true));
        hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
        hands.clock += 1_000;
        self.still();
    }

    /// The mouse from one place to another with its button down.
    pub fn carry(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.lift(from, to);
        self.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
        self.window.hands.clock += 1_000;
        self.still();
    }

    /// The same, and not yet let go.
    pub fn lift(&mut self, from: (f32, f32), to: (f32, f32)) {
        let hands = &mut self.window.hands;
        hands.dispatch(Input::Moved(from.0, from.1));
        hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
        for step in 1..=8_u8 {
            hands.clock += 16;
            let part = f32::from(step) / 8.0;
            hands.dispatch(Input::Moved(from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part));
        }
    }

    // ---- a finger

    pub fn tap_at(&mut self, at: (f32, f32)) {
        self.window.hands.tap(at);
        self.window.hands.clock += 1_000;
        self.still();
    }

    pub fn tap(&mut self, name: &str) {
        self.tap_at(self.window.at(name));
    }

    pub fn double_tap(&mut self, at: (f32, f32)) {
        self.window.hands.double_tap(at, at);
        self.window.hands.clock += 1_000;
        self.still();
    }

    pub fn slide(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.window.hands.drag(from, to, 10);
        self.window.hands.clock += 1_000;
        self.still();
    }

    /// A finger put down and held there past the hold; it is still down.
    pub fn rest(&mut self, id: i32, at: (f32, f32)) {
        self.window.hands.finger(id, FingerPhase::Down, at);
        self.window.hands.wait(900);
    }

    /// Two fingers tapped together.
    pub fn two_tap(&mut self, a: (f32, f32), b: (f32, f32)) {
        let hands = &mut self.window.hands;
        hands.finger(1, FingerPhase::Down, a);
        hands.finger(2, FingerPhase::Down, b);
        hands.clock += 60;
        hands.finger(1, FingerPhase::Up, a);
        hands.finger(2, FingerPhase::Up, b);
        hands.clock += 1_000;
        self.still();
    }

    // ---- the keys

    /// A key with its modifiers pressed and let go of, written as the help writes it: `shift n`, `ctrl z`.
    pub fn key(&mut self, press: &str) {
        let name = press.rsplit(' ').next().unwrap_or(press);
        let with = |m: &str| press.split(' ').rev().skip(1).any(|p| p == m);
        self.window.hands.dispatch(Input::Key(name, with("ctrl"), with("shift"), with("alt")));
        self.window.hands.dispatch(Input::LetGo(Some(name)));
        self.still();
    }

    /// The focus walked to a card by the arrows alone.
    pub fn walk_to(&mut self, uid: i32) {
        self.walk(|t| t.duel().focus_uid(&t.window.hands.app) == Some(uid), &format!("card {uid}"));
    }

    pub fn walk(&mut self, there: impl Fn(&Self) -> bool, what: &str) {
        for _ in 0..12 {
            self.window.key("down");
        }
        for _ in 0..12 {
            self.window.hands.dispatch(Input::Key("left", false, true, false));
            for _ in 0..16 {
                if there(self) {
                    self.still();
                    return;
                }
                self.window.key("right");
            }
            self.window.key("up");
        }
        panic!("the arrows never came to {what}");
    }

    // ---- a line typed

    /// A line typed into the log's box and sent.
    pub fn line(&mut self, line: &str) {
        if self.duel_writing().is_none() {
            self.key("ctrl enter");
        }
        assert!(self.duel_writing().is_some(), "the log's box has the keys");
        self.window.typed(line);
        self.window.key("enter");
        let kept = self.duel().chat.clone();
        assert!(kept.is_empty(), "{line:?} was refused: {:?}", self.window.said().last());
        self.still();
    }

    /// The Spotlight opened by its key, a line typed into it a letter at a time and Enter pressed.
    pub fn spot_line(&mut self, line: &str) {
        self.key("slash");
        assert_eq!(self.duel_writing().as_deref(), Some(""), "the box is open and empty");
        self.spot_types(line);
        self.key("enter");
    }

    /// A line typed as a keyboard types it: each key first, which is the box's or nobody's, then its letter.
    pub fn spot_types(&mut self, line: &str) {
        for letter in line.chars() {
            let name = letter.to_ascii_lowercase().to_string();
            let known = letter.is_ascii_alphanumeric();
            let shift = letter.is_ascii_uppercase();
            let key = if known { name.as_str() } else { "space" };
            if (known || letter == ' ') && self.window.hands.dispatch(Input::Key(key, false, shift, false)).handled {
                continue;
            }
            self.window.typed(&letter.to_string());
        }
        self.still();
    }

    /// What the field with the keys holds.
    pub fn duel_writing(&self) -> Option<String> {
        self.window.hands.shell.field(&self.window.hands.app).map(str::to_string)
    }

    /// The verb called `words` among those beside the card read, by the name it is pressed by.
    pub fn verb(&self, words: &str) -> String {
        let presses = self.window.hands.page.presses();
        let verbs: Vec<(String, String)> = presses
            .iter()
            .filter(|(press, _)| press.name.starts_with("duel:verb:"))
            .map(|(press, _)| (press.name.clone(), self.read_in(&press.name)))
            .collect();
        let found = verbs.iter().find(|(_, said)| said == words);
        found.unwrap_or_else(|| panic!("no {words:?} among {verbs:?}")).0.clone()
    }

    /// The first words that stand in a named box.
    pub fn read_in(&self, name: &str) -> String {
        let page = &self.window.hands.page;
        let [left, top, right, foot] = page.press_at(name).unwrap_or_else(|| panic!("no {name}"));
        let inside =
            |b: &[f32; 4]| b[0] >= left - 1.0 && b[1] >= top - 1.0 && b[2] <= right + 1.0 && b[3] <= foot + 1.0;
        let mut found = page.readings().into_iter().filter(|r| inside(&r.exact) && !r.value.is_empty());
        found.next().map(|r| r.value).unwrap_or_default()
    }
}
