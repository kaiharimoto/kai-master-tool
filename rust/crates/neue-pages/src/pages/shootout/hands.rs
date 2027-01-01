//! A hand on the table (`ShootoutPage.kt`'s `RateHands`, `CompareHands`, `Hand`, `HandCard`): theirs above and smaller, yours
//! below, each card as large as the room lets it be; the turn's draw marked, the cards an effect drew apart from the rated
//! ones, and the card that decided it said on its foot.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::model::card::CardId;
use neue_core::shootout::bench::trial_draws::{Ordered, Shown as Hand};
use neue_kit::grounds::Ground;
use neue_kit::kit::Role;
use neue_kit::layout::{Bias, INFINITY, Modifier, Node, kotlin_round};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::{PLAIN, Sheet};
use crate::builder::CARD_RATIO;
use crate::cursor;
use crate::faces::{self, Shown, Slot};
use crate::shootout::Dealt;

/// A card of a hand: which hand, its place, what a press on it does, and its passcode.
pub(super) const CARD: &str = "shootout:card:";
/// One of a comparison's two hands, `l` or `r`.
pub(super) const CHOICE: &str = "shootout:choose:";
pub(super) const DRAW_MINE: &str = "shootout:draw:mine";
pub(super) const DRAW_THEIRS: &str = "shootout:draw:theirs";

/// The words over cards drawn by effects. Off the top of the second player's deck the first is their marked sixth, which is
/// rated, and the turn's draw follows the drawn ones, so those words say what the cards are instead.
const DRAWN: (&str, &str) = ("Drawn by effects · not rated", "Drawn · not rated");
const TOP: (&str, &str) = ("Off the top · drawn by effects, then the turn's draw", "Off the top");

/// Sizes in dp: the drawn cards' label, a group's name under a card, a hand's label, and the least a card is.
const DRAWN_LABEL: f32 = 18.0;
const ROLE_LINE: f32 = 16.0;
const HEAD: f32 = 28.0;
/// The same under a finger, whose button it holds (B130).
const HEAD_TOUCHED: f32 = 48.0;
const LEAST: f32 = 24.0;
/// Under this a card wears the short form of its marks.
const SMALL: f32 = 72.0;

/// What each of two hands is called beside a word both have, whether they stand side by side or one over the other.
pub(super) const FIRST_HAND: &str = "the first hand";
pub(super) const SECOND_HAND: &str = "the second hand";

/// What a press on a card of a hand does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tap {
    /// Nothing: it is read.
    Reads,
    /// It is marked as the one that decided the hand.
    Marks,
    /// Its hand is chosen, the left or the right.
    Chooses(bool),
}

impl Tap {
    /// Which of two hands a card of it is in, to whoever hears them one after the other.
    fn hand(self) -> Option<&'static str> {
        match self {
            Tap::Reads | Tap::Marks => None,
            Tap::Chooses(true) => Some(FIRST_HAND),
            Tap::Chooses(false) => Some(SECOND_HAND),
        }
    }

    fn word(self) -> char {
        match self {
            Tap::Reads => 'n',
            Tap::Marks => 'm',
            Tap::Chooses(true) => 'l',
            Tap::Chooses(false) => 'r',
        }
    }
}

/// What a card's name says: what a press on it does, and its passcode.
pub(super) fn card_of(name: &str) -> Option<(Tap, i32)> {
    let mut parts = name.strip_prefix(CARD)?.split(':').skip(2);
    let tap = match parts.next()? {
        "m" => Tap::Marks,
        "l" => Tap::Chooses(true),
        "r" => Tap::Chooses(false),
        _ => Tap::Reads,
    };
    Some((tap, parts.next()?.parse().ok()?))
}

/// How a hand is shown.
#[derive(Debug, Clone, Copy)]
pub(super) struct How {
    /// Which hand on the page it is.
    pub which: usize,
    /// Whether each card's group stands under it.
    pub roles: bool,
    pub deciding: Option<i32>,
    pub tap: Tap,
}

impl How {
    /// The hand `which`, only read.
    pub fn read(which: usize) -> Self {
        How { which, roles: false, deciding: None, tap: Tap::Reads }
    }
}

/// A card in a row, and what it is marked with.
type Marked = (i32, Option<String>);

/// One row of a hand: the rated cards, those an effect drew, and whether the drawn ones' words go over them.
#[derive(Debug, PartialEq)]
struct Line {
    rated: Vec<Marked>,
    drawn: Vec<Marked>,
    labelled: bool,
}

/// How a hand's cards stand in rows (`handRows`): one on the desk; on a phone up to three in a row, else rows of up to four,
/// the drawn cards after the rated ones in the last of them.
fn lines(rated: Vec<Marked>, drawn: Vec<Marked>, phone: bool) -> Vec<Line> {
    if !phone {
        let labelled = !drawn.is_empty();
        return vec![Line { rated, drawn, labelled }];
    }
    let total = rated.len() + drawn.len();
    let across = match total {
        _ if !drawn.is_empty() => 4,
        0..=3 => total.max(1),
        n => n.div_ceil(2).min(4),
    };
    lines_of(&rated, drawn, across)
}

/// The same in rows of `across`.
fn lines_of(rated: &[Marked], drawn: Vec<Marked>, across: usize) -> Vec<Line> {
    let mut rows: Vec<Line> =
        rated.chunks(across).map(|row| Line { rated: row.to_vec(), drawn: Vec::new(), labelled: false }).collect();
    let mut left = drawn;
    if let Some(last) = rows.last_mut() {
        let fits = (across - last.rated.len()).min(left.len());
        last.drawn = left.drain(..fits).collect();
        last.labelled = fits > 0;
    }
    for (i, row) in left.chunks(across).enumerate() {
        let labelled = i == 0 && rows.iter().all(|r| !r.labelled);
        rows.push(Line { rated: Vec::new(), drawn: row.to_vec(), labelled });
    }
    rows
}

/// How wide a card is, dp, in `rows` that fill `room`, words of Label being `scale` times their size.
fn large(rows: &[Line], roles: bool, room: Room, gap: f32, scale: f32) -> f32 {
    let across = rows.iter().map(|r| r.rated.len() + r.drawn.len()).max().unwrap_or(0).max(1) as f32;
    let apart = rows.iter().any(|r| !r.rated.is_empty() && !r.drawn.is_empty());
    let labels = if rows.iter().any(|r| r.labelled) { DRAWN_LABEL * scale } else { 0.0 };
    let role = if roles { ROLE_LINE * scale } else { 0.0 };
    let by_width = (room.0 - if apart { gap * 3.0 } else { 0.0 } - gap * (across - 1.0)) / across;
    let by_height = ((room.1 - labels - gap * (rows.len() as f32 - 1.0)) / rows.len() as f32 - role) * CARD_RATIO;
    by_width.min(by_height)
}

/// `1st`, `2nd`, `3rd`, `4th`.
fn ordinal(n: usize) -> String {
    match n {
        1 => "1st".into(),
        2 => "2nd".into(),
        3 => "3rd".into(),
        n => format!("{n}th"),
    }
}

/// A hand's words (`handWords`): "Their hand · 6 cards · the 6th is their draw".
pub(super) fn words(yours: bool, hand: &Hand) -> String {
    let (whose, who, their) = if yours { ("Your hand", "you", "your") } else { ("Their hand", "they", "their") };
    if hand.shifted {
        let (n, k) = (hand.opening.len(), hand.drawn.len());
        let then =
            if hand.draw.is_some() { format!(" before {their} draw") } else { "; no card is left to draw".into() };
        return format!("{whose} · {n} cards · {who} drew {k} by effects{then}");
    }
    let n = hand.opening.len() + usize::from(hand.draw.is_some());
    let draw = if hand.draw.is_some() { format!(" · the {} is {their} draw", ordinal(n)) } else { String::new() };
    format!("{whose} · {n} cards{draw}")
}

/// A dp length across a hand, not rounded: Kotlin works a card's size out in dp and rounds it once.
type Room = (f32, f32);

impl Sheet<'_> {
    /// Between a hand's cards, in dp.
    pub fn between(&self) -> f32 {
        if self.phone { 6.0 } else { 12.0 }
    }

    /// `HandHead`: a hand's label, and a card turned up off that side's deck for an effect that draws.
    pub fn hand_head(&self, words: &str, theirs: bool, alone: bool) -> Node {
        let (draw, name, action) = match (theirs, alone) {
            (true, _) => ("Draw for them", DRAW_THEIRS, DeskAction::ShootoutDrawTheirs),
            (false, true) => ("Draw a card", DRAW_MINE, DeskAction::ShootoutDrawMine),
            (false, false) => ("Draw for you", DRAW_MINE, DeskAction::ShootoutDrawMine),
        };
        let lines = if self.phone { 2 } else { 1 };
        let label = self.kit.nu_text(words, Role::Label, self.kit.colors.ink, Some(lines), TextAlign::Left);
        let mut row = vec![label.weighted(1.0, true), self.act(draw, PLAIN, name)];
        row.extend(self.key(action));
        Node::row(self.px(8.0), Bias::CENTER, row).with(Modifier::FillMaxWidth)
    }

    /// `headHeight()`: how high a hand's head stands; the cards have what is left.
    pub fn head_height(&self) -> f32 {
        // Two lines of large letters are taller than a finger's line.
        let least = if self.touch { HEAD_TOUCHED } else { HEAD };
        if !self.kit.large() {
            return least;
        }
        let lines = if self.phone { 32.0 } else { 16.0 };
        least.max(lines * self.kit.sp(Role::Label))
    }

    /// `RateHands`: a rating's hands in `room` dp, theirs above.
    pub fn rated(&self, mine: &Hand, theirs: Option<&Hand>, how: How, room: Room) -> Node {
        let (gap, head) = (self.between(), self.head_height());
        let mut parts = Vec::new();
        let over = |theirs: bool, alone: bool, hand: &Hand| self.hand_head(&words(!theirs, hand), theirs, alone);
        if self.lying() {
            // Every line counts there: a head is as tall as its press, and the hands share what is left as Compose shares it
            // between two weights, in whole pixels.
            let tall = |head: &Node| super::tall(head, self.px(room.0)) + self.px(gap);
            let dp = |px: i32| px.max(0) as f32 / self.kit.density;
            let all = self.px(room.1);
            if let Some(theirs) = theirs {
                let heads = (over(true, false, theirs), over(false, false, mine));
                let left = (all - tall(&heads.0) - tall(&heads.1) - self.px(gap)).max(0);
                let mine_tall = kotlin_round(left as f32 * 0.62);
                parts.push(heads.0);
                parts.push(self.hand(theirs, How::read(1), (room.0, dp(left - mine_tall)), gap));
                parts.push(heads.1);
                parts.push(self.hand(mine, how, (room.0, dp(mine_tall)), gap));
            } else {
                let head = over(false, true, mine);
                let left = all - tall(&head);
                parts.push(head);
                parts.push(self.hand(mine, how, (room.0, dp(left)), gap));
            }
        } else if let Some(theirs) = theirs {
            let tall = room.1 - head * 2.0 - gap * 3.0;
            parts.push(over(true, false, theirs));
            parts.push(self.hand(theirs, How::read(1), (room.0, tall * 0.38), gap));
            parts.push(over(false, false, mine));
            parts.push(self.hand(mine, how, (room.0, tall * 0.62), gap));
        } else {
            parts.push(over(false, true, mine));
            parts.push(self.hand(mine, how, (room.0, room.1 - head - gap), gap));
        }
        Node::column(self.px(gap), Bias::START, parts).with(Modifier::FillMaxSize)
    }

    /// `CompareHands`: two of your hands, the same opponent and turn; a press on either chooses it.
    pub fn compared(&self, dealt: &Dealt, (width, height): Room) -> Node {
        let gap = self.between();
        let Some((left, right)) = dealt.pair() else { return Node::space() };
        let theirs = dealt.theirs(self.s.drawn.1);
        // Their hand's head is taller under a finger, and the hands share what is left; lying down the shares below leave it
        // that room.
        let height = if theirs.is_some() && !self.lying() { height - (self.head_height() - HEAD) } else { height };
        let room = if theirs.is_some() { height * 0.72 } else { height };
        let mut parts = Vec::new();
        if let Some(theirs) = &theirs {
            parts.push(self.hand_head(&words(false, theirs), true, false));
            parts.push(self.hand(theirs, How::read(1), (width, height * 0.22), gap));
        }
        let pair = [(true, left), (false, right)];
        parts.push(if self.lying() && theirs.is_some() {
            // Three hands one over another are too many for that height: the two to choose from stand side by side.
            let each = ((width - gap) / 2.0 - 8.0, room - gap - 36.0);
            let two = pair.map(|(left, hand)| self.choice(left, hand, each, 2.0).weighted(1.0, true));
            Node::row(self.px(gap), Bias::START, two.into()).with(Modifier::FillMaxWidth).weighted(1.0, true)
        } else if self.phone || width < 900.0 {
            let around = if self.lying() { 36.0 } else { 48.0 };
            let each = (width - 24.0, room / 2.0 - around);
            let two = pair.map(|(left, hand)| {
                self.choice(left, hand, each, gap).outside(vec![Modifier::FillMaxWidth]).weighted(1.0, true)
            });
            Node::column(self.px(gap), Bias::START, two.into()).with(Modifier::FillMaxWidth).weighted(1.0, true)
        } else {
            let each = (width / 2.0 - gap * 2.0 - 24.0, room - 64.0);
            let two = pair.map(|(left, hand)| {
                self.choice(left, hand, each, gap / 2.0).outside(vec![Modifier::FillMaxSize]).weighted(1.0, true)
            });
            Node::row(self.px(gap * 2.0), Bias::START, two.into()).with(Modifier::FillMaxWidth).weighted(1.0, true)
        });
        Node::column(self.px(gap), Bias::START, parts).with(Modifier::FillMaxSize)
    }

    /// `HandChoice`: one of the two, with nothing round it.
    fn choice(&self, left: bool, hand: &Ordered, room: Room, gap: f32) -> Node {
        let mut head = vec![self.kit.label(if left { "This hand" } else { "Or this hand" }, false).weighted(1.0, true)];
        head.extend(self.cap(if left { "←" } else { "→" }));
        let shown = Hand { opening: hand.opening.clone(), drawn: Vec::new(), draw: hand.draw, shifted: false };
        let how = How { which: if left { 2 } else { 3 }, roles: true, deciding: None, tap: Tap::Chooses(left) };
        let press = Press::new(format!("{CHOICE}{}", if left { 'l' } else { 'r' }));
        let (pad, under) = if self.lying() { (self.px(4.0), self.px(4.0)) } else { (self.px(12.0), self.px(8.0)) };
        let parts = vec![
            Node::row(self.px(8.0), Bias::CENTER, head).with(Modifier::FillMaxWidth),
            self.hand(&shown, how, room, gap),
        ];
        Node::column(under, Bias::START, parts).outside(vec![
            Modifier::Press(press.caption("Open with this").unless(self.s.thinking, None)),
            Modifier::Padding(pad, pad, pad, pad),
        ])
    }

    /// A hand's cards: those rated, and those drawn apart from them.
    fn marked(hand: &Hand) -> (Vec<Marked>, Vec<Marked>) {
        let turn = hand.draw.map(|id| (id, Some("Draw".to_string())));
        let mut rated: Vec<Marked> = hand.opening.iter().map(|id| (*id, None)).collect();
        let mut drawn: Vec<Marked> =
            hand.drawn.iter().enumerate().map(|(i, id)| (*id, Some(format!("+{}", i + 1)))).collect();
        if hand.shifted {
            drawn.extend(turn);
        } else {
            rated.extend(turn);
        }
        (rated, drawn)
    }

    /// Whether `room` is too low for the rows a phone's hand stands in, its cards as small as they are ever drawn (B1054).
    fn loses_a_row(&self, hand: &Hand, roles: bool, (_, height): Room) -> bool {
        let (rated, drawn) = Self::marked(hand);
        let rows = lines(rated, drawn, self.phone);
        self.phone
            && large(&rows, roles && self.s.grouped(), (f32::INFINITY, height), self.between(), self.kit.text_scale)
                < LEAST
    }

    /// Whether a rating's hands lose a row in `room` dp ([`Self::rated`]).
    pub fn short(&self, mine: &Hand, theirs: Option<&Hand>, room: Room) -> bool {
        let (gap, head) = (self.between(), self.head_height());
        let Some(theirs) = theirs else { return self.loses_a_row(mine, true, (room.0, room.1 - head - gap)) };
        let tall = room.1 - head * 2.0 - gap * 3.0;
        self.loses_a_row(theirs, false, (room.0, tall * 0.38)) || self.loses_a_row(mine, true, (room.0, tall * 0.62))
    }

    /// `Hand`: a hand as card art, each card as large as `room` allows. Where a phone has no room for its rows it stands in as many
    /// as leave the cards the largest, and never loses one (B1054).
    pub fn hand(&self, hand: &Hand, how: How, room: Room, gap: f32) -> Node {
        // A deck with no groups has no line under its cards, nor room kept for one (B1151).
        let how = How { roles: how.roles && self.s.grouped(), ..how };
        let (rated, drawn) = Self::marked(hand);
        // Lying down a phone is wide enough for a hand in one row, and has no height for two.
        let mut rows = lines(rated.clone(), drawn.clone(), self.phone && !self.lying());
        let mut width = large(&rows, how.roles, room, gap, self.kit.text_scale);
        if self.phone && width < LEAST {
            for across in 1..=rated.len() + drawn.len() {
                let other = lines_of(&rated, drawn.clone(), across);
                let wide = large(&other, how.roles, room, gap, self.kit.text_scale);
                if wide > width {
                    (rows, width) = (other, wide);
                }
            }
        }
        let width = width.max(LEAST);
        let between = self.px(gap);
        let mut place = 0;
        let mut cards = |row: &[Marked]| -> Vec<Node> {
            row.iter()
                .map(|(id, mark)| {
                    place += 1;
                    self.hand_card(*id, width, mark.as_deref(), how, place - 1)
                })
                .collect()
        };
        let (long, short) = if hand.shifted { TOP } else { DRAWN };
        let rows = rows.iter().map(|row| {
            let mut parts = cards(&row.rated);
            if !row.rated.is_empty() && !row.drawn.is_empty() {
                parts.push(Node::space().with(Modifier::WidthIn(between, INFINITY)));
            }
            if !row.drawn.is_empty() {
                let mut apart = Vec::new();
                if row.labelled {
                    let words = self.kit.label(if self.phone { short } else { long }, true);
                    apart.push(words.with(Modifier::Height(self.px(DRAWN_LABEL * self.kit.text_scale - 2.0))));
                }
                apart.push(Node::row(between, Bias::START, cards(&row.drawn)));
                parts.push(Node::column(self.px(2.0), Bias::START, apart));
            }
            Node::row(between, Bias::END, parts)
        });
        Node::column(between, Bias::CENTER, rows.collect()).with(Modifier::FillMaxWidth)
    }

    /// `HandCard`: one card `width` dp wide, its mark, and its group under it.
    pub fn hand_card(&self, id: i32, width: f32, mark: Option<&str>, how: How, place: usize) -> Node {
        let face = self.hand_face(id, width, mark, how, place);
        let Some(role) = self.s.role_of(id).filter(|_| how.roles) else { return face };
        let role = self.kit.nu_text(role, Role::Label, self.kit.colors.quiet, Some(1), TextAlign::Center);
        let role = role
            .outside(vec![Modifier::FillMaxWidth, Modifier::Height(self.px(ROLE_LINE * self.kit.text_scale - 2.0))]);
        Node::column(self.px(2.0), Bias::START, vec![face, role]).with(Modifier::Width(self.px(width)))
    }

    /// A card in words: its name, its group and its text.
    fn card_aloud(&self, id: i32, how: How) -> String {
        let card = self.app.builder.cards.by_id(CardId(id));
        let (name, text) =
            card.map_or_else(Default::default, |card| (&*card.name, card.description.replace('\n', " ")));
        let role = self.s.role_of(id).filter(|_| how.roles).map(|role| format!(", {role}")).unwrap_or_default();
        let hand = how.tap.hand().map(|hand| format!(", {hand}")).unwrap_or_default();
        format!("{name}{hand}{role}. {text}")
    }

    fn hand_face(&self, id: i32, width: f32, mark: Option<&str>, how: How, place: usize) -> Node {
        let (kit, decided) = (self.kit, how.deciding == Some(id));
        let size = (kit.px(width), kit.px(width / CARD_RATIO));
        let name = format!("{CARD}{}:{place}:{}:{id}", how.which, how.tap.word());
        let marks = Press::new(name.clone()).caption(if decided { "Unmark" } else { "Decided it" });
        let mut on = Vec::new();
        if let Some(card) = self.app.builder.cards.by_id(CardId(id)) {
            // The deck's legality is not the question, and Forbidden's "0" in the same corner read as one more draw's mark.
            let face = faces::face(
                kit,
                &self.app.faces,
                Slot::Hand(how.which, place, id),
                card,
                size.0,
                size.1,
                Shown { shines: true, ..Shown::default() },
            );
            let press = match how.tap {
                Tap::Marks => marks,
                _ => Press { emphasis: true, ..Press::new(name).caption("Read") },
            };
            // Whoever listens has no pointer to rest on it: what it is and does is said as the keys come to it.
            let press = if self.app.listened {
                press.told(self.card_aloud(id, how))
            } else if let Some(hand) = how.tap.hand() {
                press.told(format!("{}, {hand}", card.name))
            } else {
                press
            };
            // A finger held on it reads it; a hover does at a desk.
            on.push(face.pressing(Press { menu: self.touch, ..press }));
        } else {
            let said = Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.label(&id.to_string(), true)]);
            let mut chain = vec![Modifier::Width(size.0), Modifier::Height(size.1)];
            chain.extend((how.tap == Tap::Marks).then_some(Modifier::Press(marks)));
            on.push(said.outside(chain));
        }
        let small = width < SMALL;
        let over = |words: &str, across: f32| {
            let across = kit.px(across);
            kit.label(words, false).outside(vec![
                Modifier::Ground(Ground::Over(kit.colors.paper)),
                Modifier::Padding(across, 0, across, 0),
            ])
        };
        let placed = |at: (Bias, Bias), node: Node| {
            Node::stack(at, vec![node]).outside(vec![Modifier::Width(size.0), Modifier::Height(size.1)])
        };
        if let Some(mark) = mark {
            let words = if small && mark == "Draw" { "D" } else { mark };
            on.push(placed((Bias::START, Bias::START), over(words, if small { 3.0 } else { 6.0 })));
        }
        if decided {
            on.push(placed(
                (Bias::CENTER, Bias::END),
                if small {
                    cursor::focus_mark_on_card(kit).outside(vec![Modifier::Padding(0, 0, 0, kit.px(4.0))])
                } else {
                    over("Decided it", 6.0)
                },
            ));
        }
        if on.len() == 1 { on.remove(0) } else { Node::stack((Bias::START, Bias::START), on) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marked(n: usize) -> Vec<Marked> {
        (0..n).map(|i| (i32::try_from(i).expect("small"), None)).collect()
    }

    fn sizes(rated: usize, drawn: usize, phone: bool) -> Vec<(usize, usize, bool)> {
        lines(marked(rated), marked(drawn), phone).iter().map(|r| (r.rated.len(), r.drawn.len(), r.labelled)).collect()
    }

    #[test]
    fn a_hand_is_one_row_at_a_desk_and_two_on_a_phone() {
        assert_eq!(sizes(6, 2, false), [(6, 2, true)]);
        assert_eq!(sizes(6, 0, false), [(6, 0, false)]);
        assert_eq!(sizes(3, 0, true), [(3, 0, false)]);
        assert_eq!(sizes(5, 0, true), [(3, 0, false), (2, 0, false)]);
        assert_eq!(sizes(6, 0, true), [(3, 0, false), (3, 0, false)]);
        assert_eq!(sizes(9, 0, true), [(4, 0, false), (4, 0, false), (1, 0, false)]);
        assert_eq!(sizes(6, 2, true), [(4, 0, false), (2, 2, true)]);
        assert_eq!(sizes(6, 5, true), [(4, 0, false), (2, 2, true), (0, 3, false)]);
        assert_eq!(sizes(4, 5, true), [(4, 0, false), (0, 4, true), (0, 1, false)]);
    }

    #[test]
    fn a_hand_says_which_card_is_the_turn_s_draw() {
        let hand = |n: i32, drawn: i32, draw, shifted| Hand {
            opening: (0..n).collect(),
            drawn: (0..drawn).collect(),
            draw,
            shifted,
        };
        assert_eq!(words(true, &hand(5, 0, None, false)), "Your hand · 5 cards");
        assert_eq!(words(false, &hand(5, 0, Some(9), false)), "Their hand · 6 cards · the 6th is their draw");
        assert_eq!(words(true, &hand(2, 0, Some(9), false)), "Your hand · 3 cards · the 3rd is your draw");
        assert_eq!(
            words(false, &hand(5, 2, Some(9), true)),
            "Their hand · 5 cards · they drew 2 by effects before their draw"
        );
        assert_eq!(
            words(true, &hand(5, 1, None, true)),
            "Your hand · 5 cards · you drew 1 by effects; no card is left to draw"
        );
    }

    #[test]
    fn a_card_s_name_says_what_a_press_on_it_does() {
        for (tap, word) in [(Tap::Reads, 'n'), (Tap::Marks, 'm'), (Tap::Chooses(true), 'l'), (Tap::Chooses(false), 'r')]
        {
            assert_eq!(tap.word(), word);
            assert_eq!(card_of(&format!("{CARD}0:3:{word}:900000001")), Some((tap, 900_000_001)));
        }
        assert_eq!(card_of("shootout:card:0:3:m"), None);
        assert_eq!(card_of("shootout:other"), None);
    }
}
