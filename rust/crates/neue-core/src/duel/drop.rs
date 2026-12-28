//! `core/duel/DuelDrop.kt`: what letting go of a carried card will do. The words under the card while it is carried are
//! this same answer, so what is shown is what the release commits.
//!
//! Parity lane: `duel-drop`.

use std::rc::Rc;

use crate::board::board_card::CardPosition;

use super::Thrown;
use super::action::{self, DuelAction, Place, Zone};
use super::state::{CardInst, DuelState, PileKind, ZoneKind};
use super::verbs::{self, Cancels, CardKind, DuelCatalog, DuelVerb, With, name_of};
use super::word::Word;

/// `DeckPart`: where on a Deck a card is put, by the third of the pile it is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckPart {
    /// The upper third.
    Top,
    /// The middle: shuffled in.
    Shuffle,
    /// The lower third.
    Bottom,
}

impl DeckPart {
    /// `label`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Top => "Top of the Deck",
            Self::Shuffle => "Shuffle into the Deck",
            Self::Bottom => "Bottom of the Deck",
        }
    }

    /// `DeckPart.at(y, h)`: the part at `y` of a pile `h` tall.
    #[must_use]
    pub fn at(y: f32, h: f32) -> Self {
        if h <= 0.0 || y < h / 3.0 {
            Self::Top
        } else if y < h * 2.0 / 3.0 {
            Self::Shuffle
        } else {
            Self::Bottom
        }
    }
}

/// `DropSpot`: where a carried card is over, as the table's geometry found it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropSpot {
    /// A zone.
    Zone(Zone),
    /// A pile, on a Deck by the part of it.
    Pile(i32, PileKind, Option<DeckPart>),
    /// A hand, before the card at a place; its length is the right end.
    Hand(i32, i32),
    /// The chain's well.
    Chain,
    /// A player's name and life points: in the Battle Phase, a direct attack.
    Score(i32),
}

/// `DuelDrop.Intent`: the actions a release makes, and the words for them.
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(missing_docs)]
pub struct Intent {
    pub actions: Vec<DuelAction>,
    pub label: String,
}

impl Intent {
    fn of(actions: Vec<DuelAction>, label: impl Into<String>) -> Self {
        Self { actions, label: label.into() }
    }

    /// `none`: a release here does nothing.
    #[must_use]
    pub fn none(&self) -> bool {
        self.actions.is_empty()
    }
}

/// What is held down, and who drags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    /// `alt`: sets, shuffles in, banishes face-down.
    pub alt: bool,
    /// `shift`: a Deck's bottom.
    pub shift: bool,
    /// `actor`: the seat dragging, where it is known to be another than the card's.
    pub actor: Option<i32>,
    /// `unseen`: whoever carries it cannot see it, so neither the words nor the moves say what it is: it is read as a monster,
    /// as a guest's own table reads a card it was not shown.
    pub unseen: bool,
}

/// One card carried over one spot.
struct Carried<'a> {
    s: &'a Rc<DuelState>,
    uid: i32,
    card: &'a CardInst,
    from: Place,
    kind: CardKind,
    /// The card's controller on the field, else its owner.
    seat: i32,
    catalog: &'a dyn DuelCatalog,
    held: Held,
}

fn monster_zone(kind: ZoneKind) -> bool {
    matches!(kind, ZoneKind::Monster | ZoneKind::Emz)
}

fn position(uid: i32, pos: CardPosition) -> DuelAction {
    DuelAction::Position(action::Position { uid, pos })
}

/// `DuelDrop.intent(s, uid, spot, catalog, alt, shift, actor)`.
///
/// # Errors
///
/// Where Kotlin throws: a zone that names a card the table does not hold.
pub fn intent(
    s: &Rc<DuelState>,
    uid: i32,
    spot: Option<DropSpot>,
    catalog: &dyn DuelCatalog,
    held: Held,
) -> Result<Intent, Thrown> {
    let (Some(card), Some(from), Some(spot)) = (s.card(uid), s.place_of(uid), spot) else {
        return Ok(Intent::default());
    };
    let kind = if held.unseen { CardKind::Monster } else { verbs::kind_of(card, catalog) };
    let seat = if matches!(from, Place::Zone(_)) { card.controller } else { card.owner };
    let carried = Carried { s, uid, card, from, kind, seat, catalog, held };
    // An Extra Deck monster let go over a hand or the Deck goes back to the Extra Deck, as the verbs send it.
    let back = match spot {
        DropSpot::Pile(_, kind, _) => matches!(kind, PileKind::Hand | PileKind::Deck),
        DropSpot::Hand(to, _) => !carried.attacks(to),
        _ => false,
    };
    if back && card.extra_deck && !held.unseen {
        return Ok(carried.on_pile(PileKind::Extra, None));
    }
    match spot {
        DropSpot::Chain => carried.on_chain(),
        DropSpot::Zone(z) => carried.on_zone(z),
        DropSpot::Pile(_, kind, part) => Ok(carried.on_pile(kind, part)),
        DropSpot::Score(to) => Ok(if carried.attacks(to) { carried.direct() } else { Intent::default() }),
        DropSpot::Hand(to, index) => Ok(carried.on_hand(to, index)),
    }
}

impl Carried<'_> {
    fn in_pile(&self, kind: PileKind) -> bool {
        self.from.is_pile(kind)
    }

    fn pendulum(&self) -> bool {
        !self.held.unseen && self.catalog.info(self.card.code).is_some_and(|i| i.pendulum)
    }

    /// Whether the card could attack `to`'s seat directly from here.
    fn attacks(&self, to: i32) -> bool {
        to != self.seat && verbs::can_attack(self.s, self.seat, self.uid)
    }

    fn attack(&self, target: Option<i32>) -> DuelAction {
        DuelAction::Attack(action::Attack { seat: self.seat, attacker: self.uid, target })
    }

    fn direct(&self) -> Intent {
        Intent::of(vec![self.attack(None)], "Attack directly")
    }

    fn link(&self) -> DuelAction {
        DuelAction::ChainAdd(action::ChainAdd {
            seat: self.seat,
            uid: Some(self.uid),
            note: Word::default(),
            targets: Vec::new(),
        })
    }

    fn moved(&self, to: Place, pos: Option<CardPosition>, how: Option<&'static str>, over: bool) -> DuelAction {
        DuelAction::Move(action::Move { uid: self.uid, to, pos, how: how.map(Word::Known), over })
    }

    /// `searched(how, uid, owner)`: a card searched from the Deck is shown to the other player.
    fn searched(&self, how: &str) -> Option<DuelAction> {
        (how == "search")
            .then(|| DuelAction::Reveal(action::Reveal { seat: self.card.owner, uids: vec![self.uid], to: None }))
    }

    /// What a label says of one's old Field Spell, sent to the GY as another takes its place; nothing where none is.
    fn gone(&self, actions: &[DuelAction]) -> String {
        let old = match actions.first() {
            Some(DuelAction::Move(m)) if m.uid != self.uid => self.s.card(m.uid),
            _ => None,
        };
        let name = |c: &CardInst| if c.face_up() { name_of(self.catalog, c) } else { "the Set card".to_string() };
        old.map(|c| format!(", {} to the GY", name(c))).unwrap_or_default()
    }

    fn on_chain(&self) -> Result<Intent, Thrown> {
        // From the hand, activated as the verb would: a hand trap goes to the GY and onto the chain.
        if self.in_pile(PileKind::Hand) && !self.held.unseen {
            let r = verbs::actions(
                self.s,
                self.seat,
                self.uid,
                DuelVerb::Activate,
                self.catalog,
                &With { over: true, ..With::default() },
                &mut Cancels,
            )?;
            return Ok(if r.problem.is_some() || r.actions.is_empty() {
                Intent::default()
            } else {
                let label = format!("Activate{}", self.gone(&r.actions));
                Intent::of(r.actions, label)
            });
        }
        // A Set card is activated face-up, as the verb does: never a Chain Link with a hidden name.
        let set = matches!(self.from, Place::Zone(z) if !monster_zone(z.kind)) && !self.card.face_up();
        let own = self.held.actor.is_none_or(|a| a == self.card.controller);
        let mut actions = Vec::new();
        if set && own {
            actions.push(position(self.uid, CardPosition::FaceUpAtk));
        }
        actions.push(self.link());
        Ok(Intent::of(actions, "Activate"))
    }

    fn on_zone(&self, z: Zone) -> Result<Intent, Thrown> {
        let Some(there) = self.s.at(&z)? else { return Ok(self.on_empty(z)) };
        // Nothing lights under a card the Field Zone does not take.
        if there == self.uid || self.barred(z) {
            return Ok(Intent::default());
        }
        let host = self.s.card(there);
        let name = |c: &CardInst| {
            if c.face_up() { name_of(self.catalog, c) } else { "the set monster".to_string() }
        };
        // In the Battle Phase a monster dropped on one the other player controls attacks it.
        if verbs::can_attack(self.s, self.seat, self.uid)
            && host.is_none_or(|c| c.controller != self.seat)
            && monster_zone(z.kind)
        {
            let target = host.ok_or(Thrown::NO_SUCH_ELEMENT)?;
            return Ok(Intent::of(vec![self.attack(Some(there))], format!("Attack {}", name(target))));
        }
        let host = host.ok_or(Thrown::NO_SUCH_ELEMENT)?;
        let host_name = name(host);
        // Another Field Spell over one's own, which goes to the GY first.
        let another = self.kind == CardKind::FieldSpell && !matches!(self.from, Place::Zone(_));
        if let Some(first) = verbs::replaced(self.s, self.seat, &z)?.filter(|_| another && !self.held.unseen) {
            let on = self.on_empty(z);
            let actions: Vec<DuelAction> = std::iter::once(first).chain(on.actions).collect();
            let label = format!("{}{}", on.label, self.gone(&actions));
            return Ok(Intent { actions, label });
        }
        if !monster_zone(z.kind) || host.under.contains(&self.uid) {
            return Ok(Intent::default());
        }
        let monster = matches!(self.kind, CardKind::Monster | CardKind::ExtraMonster);
        // A monster put on a monster goes on top, the one there and its materials beneath it.
        if monster && !matches!(self.from, Place::Under(_)) {
            let on_field = matches!(self.from, Place::Zone(_));
            let (pos, how) = if on_field { (None, None) } else { (Some(CardPosition::FaceUpAtk), Some("special")) };
            return Ok(Intent::of(vec![self.moved(Place::Zone(z), pos, how, true)], format!("On top of {host_name}")));
        }
        let under = Place::Under(action::Under { host: there, index: -1 });
        Ok(Intent::of(vec![self.moved(under, None, Some("attach"), false)], format!("Attach to {host_name}")))
    }

    /// Whether what it is taken for is what it is, or nobody may say.
    fn known(&self) -> bool {
        self.held.unseen || verbs::known(self.card, self.catalog)
    }

    /// Whether the zone is the Field Zone, and takes no such card.
    fn barred(&self, z: Zone) -> bool {
        z.kind == ZoneKind::Field && verbs::field_zone((!self.held.unseen).then_some(self.card), self.catalog).is_some()
    }

    fn on_empty(&self, z: Zone) -> Intent {
        if self.barred(z) {
            return Intent::default();
        }
        let alt = self.held.alt;
        let monsters = monster_zone(z.kind);
        let on_field = matches!(self.from, Place::Zone(_));
        // A Trap from the hand is Set there without Alt, as a right-click sets it; Activate is in its menu.
        let trap = self.kind == CardKind::Trap && z.kind == ZoneKind::Spell && self.in_pile(PileKind::Hand);
        let set = alt || trap;
        let pos = match (on_field && !alt, monsters, set) {
            (true, ..) => None,
            (_, true, true) => Some(CardPosition::FaceDownDef),
            (_, false, true) => Some(CardPosition::FaceDownAtk),
            (.., false) => Some(CardPosition::FaceUpAtk),
        };
        let how = if on_field {
            None
        } else if set {
            Some("set")
        } else if monsters {
            let summoned = matches!(self.kind, CardKind::Spell | CardKind::Trap) || self.in_pile(PileKind::Hand);
            (!summoned).then_some("special")
        } else if z.kind == ZoneKind::Spell && self.pendulum() && (z.index == 0 || z.index == 4) {
            Some("pendulum")
        } else if matches!(self.kind, CardKind::Monster | CardKind::ExtraMonster) && !self.pendulum() && self.known() {
            // A monster is only put there: Activate is a step of its own. A Pendulum Monster is as it was, and so is a card the
            // library does not know, which may be a Spell.
            Some("place")
        } else {
            Some("activate")
        };
        let name = zone_words(&z);
        let label = if on_field {
            format!("Move to {name}")
        } else if set {
            format!("Set in {name}")
        } else if monsters && how == Some("special") {
            format!("Special Summon to {name}")
        } else if monsters {
            format!("Summon to {name}")
        } else if matches!(how, Some("pendulum" | "place")) {
            format!("Place in {name}")
        } else {
            format!("Activate in {name}")
        };
        let mut actions = vec![self.moved(Place::Zone(z), pos, how, false)];
        // A Spell played face-up onto its zone is activated: a Chain Link too.
        if !monsters && how == Some("activate") {
            actions.push(self.link());
        }
        Intent::of(actions, label)
    }

    fn on_pile(&self, target: PileKind, part: Option<DeckPart>) -> Intent {
        if self.in_pile(target) && target != PileKind::Deck {
            return Intent::default();
        }
        // A Main Deck card is no Extra Deck's but as a face-up Pendulum Monster: no target, no highlight.
        // Nor is one its carrier cannot see: the pile lighting up would say where it was dealt.
        let extra = self.card.extra_deck && !self.held.unseen;
        if target == PileKind::Extra && !self.card.token && !extra && !self.pendulum() {
            return Intent::default();
        }
        let (alt, owner) = (self.held.alt, self.card.owner);
        let part = part.unwrap_or(if self.held.shift {
            DeckPart::Bottom
        } else if alt {
            DeckPart::Shuffle
        } else {
            DeckPart::Top
        });
        if target == PileKind::Deck && part == DeckPart::Shuffle {
            // One gesture, so the card's place is never seen.
            let shuffle = DuelAction::Shuffle(action::Shuffle { seat: owner, pile: PileKind::Deck, salt: 0 });
            if self.in_pile(PileKind::Deck) {
                return Intent::of(vec![shuffle], "Shuffle the Deck");
            }
            let onto = self.moved(Place::pile(owner, PileKind::Deck, Some(Place::TOP)), None, Some("shuffle"), false);
            return Intent::of(vec![onto, shuffle], part.label());
        }
        let (pos, at, label) = match target {
            PileKind::Deck => {
                (None, Some(if part == DeckPart::Bottom { Place::BOTTOM } else { Place::TOP }), part.label())
            }
            PileKind::Gy => (None, None, "To the GY"),
            PileKind::Banished if alt => (Some(CardPosition::FaceDownDef), None, "Banish face-down"),
            PileKind::Banished => (Some(CardPosition::FaceUpAtk), None, "Banish"),
            PileKind::Extra => (self.pendulum().then_some(CardPosition::FaceUpAtk), None, "To the Extra Deck"),
            PileKind::Hand => (None, None, "To the hand"),
        };
        let how = match target {
            PileKind::Gy if matches!(self.from, Place::Under(_)) => "detach",
            PileKind::Gy => "send",
            PileKind::Banished => "banish",
            PileKind::Hand if self.in_pile(PileKind::Deck) => "search",
            _ => "return",
        };
        let mut actions = vec![self.moved(Place::pile(owner, target, at), pos, Some(how), false)];
        actions.extend(self.searched(how));
        Intent::of(actions, label)
    }

    fn on_hand(&self, to: i32, index: i32) -> Intent {
        if self.attacks(to) {
            return self.direct();
        }
        let owner = self.card.owner;
        // The Deck's top card carried to its owner's hand is a draw.
        if let Place::Pile(p) = self.from
            && p.kind == PileKind::Deck
            && p.at == Some(0)
            && to == owner
        {
            return Intent::of(vec![DuelAction::Draw(action::Draw { seat: owner, n: 1 })], "Draw");
        }
        if to != owner && !matches!(self.from, Place::Pile(_)) {
            let home = self.moved(Place::pile(owner, PileKind::Hand, None), None, None, false);
            return Intent::of(vec![home], "To the hand");
        }
        if let Place::Pile(p) = self.from
            && p.kind == PileKind::Hand
        {
            let Some(now) = p.at else { return Intent::default() };
            // Taking it out first shifts everything after it one along.
            let index = if index > now { index - 1 } else { index };
            if index == now {
                return Intent::default();
            }
            let along = self.moved(Place::pile(owner, PileKind::Hand, Some(index)), None, None, false);
            return Intent::of(vec![along], "Move in the hand");
        }
        let how = if self.in_pile(PileKind::Deck) { "search" } else { "return" };
        let at = (to == owner).then_some(index);
        let mut actions = vec![self.moved(Place::pile(owner, PileKind::Hand, at), None, Some(how), false)];
        actions.extend(self.searched(how));
        Intent::of(actions, "To the hand")
    }
}

/// `zoneWords(z)`.
#[must_use]
pub fn zone_words(z: &Zone) -> String {
    match z.kind {
        ZoneKind::Monster => format!("M{}", z.index.wrapping_add(1)),
        ZoneKind::Spell => format!("S/T {}", z.index.wrapping_add(1)),
        ZoneKind::Field => "the Field Zone".to_string(),
        ZoneKind::Emz => "the Extra Monster Zone".to_string(),
    }
}
