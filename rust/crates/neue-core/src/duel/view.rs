//! `core/duel/DuelView.kt`: who can see a card's face ([`DuelSight`]), and the table as one seat sees it
//! ([`DuelView`]) — what the network sends that seat, what Ai is given, what a move's fingerprint is taken of.
//!
//! A card the viewer cannot see is a [`ViewCard`] with no code and a negative ref, a *veil*: stable while the card sits
//! in a hand or on the field, new after every shuffle.
//!
//! Parity lane: `duel-view`.

use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::kotlinx::{Map, Set};
use crate::kotlinx_class;

use super::Thrown;
use super::action::Place;
use super::opening::Opening;
use super::state::{Arrow, Attack, CardInst, ChainLink, Chance, DuelState, Lock, PileKind, Proposal, index_of};

/// `DuelSight`: who can see a card's face.
pub struct DuelSight;

impl DuelSight {
    /// `sees(s, uid, viewer)`: whether `viewer` (none: everything) sees the card's face.
    #[must_use]
    pub fn sees(s: &DuelState, uid: i32, viewer: Option<i32>) -> bool {
        Self::sees_at(s, uid, viewer, s.place_of(uid).as_ref())
    }

    /// `sees`, with the card's place already asked.
    pub(crate) fn sees_at(s: &DuelState, uid: i32, viewer: Option<i32>, at: Option<&Place>) -> bool {
        // Before the opening roll is decided no hand is looked at, its owner's either.
        if s.before_turn_one() && at.is_some_and(|p| p.is_pile(PileKind::Hand)) {
            return false;
        }
        let Some(viewer) = viewer else { return true };
        let Some(card) = s.card(uid) else { return false };
        let Some(place) = at else { return false };
        if let Place::Pile(p) = place
            && p.kind == PileKind::Hand
        {
            return p.seat == viewer || Self::on_chain(s, uid);
        }
        if s.seen.0.iter().any(|(u, seats)| *u == uid && seats.0.contains(&viewer)) {
            return true;
        }
        match place {
            Place::Zone(_) => card.face_up() || card.controller == viewer,
            Place::Pile(p) => match p.kind {
                PileKind::Hand => p.seat == viewer,
                PileKind::Deck => false,
                PileKind::Gy => true,
                PileKind::Extra | PileKind::Banished => card.face_up() || p.seat == viewer,
            },
            Place::Under(_) => true,
            Place::Void => false,
        }
    }

    /// `onChain(s, uid)`: whether the card is a link's of the chain standing, or one of its links already resolved.
    #[must_use]
    pub fn on_chain(s: &DuelState, uid: i32) -> bool {
        !s.chain.is_empty() && (s.chain.iter().any(|l| l.uid == Some(uid)) || s.resolved.contains(&uid))
    }

    /// `knowers(s, uid)`: the seats that can see the card now.
    #[must_use]
    pub fn knowers(s: &DuelState, uid: i32) -> Vec<i32> {
        let at = s.place_of(uid);
        Self::knowers_at(s, uid, at.as_ref())
    }

    /// `knowers`, with the card's place already asked.
    pub(crate) fn knowers_at(s: &DuelState, uid: i32, at: Option<&Place>) -> Vec<i32> {
        let mut out = Vec::with_capacity(s.seats.len());
        out.extend((0..s.seats.len()).map(index_of).filter(|seat| Self::sees_at(s, uid, Some(*seat), at)));
        out
    }
}

kotlinx_class! {
    /// `ViewCard`: a card as the viewer sees it; `ref` its uid, or its veil when hidden, and `code` none then.
    #[derive(Debug, Clone)]
    pub struct ViewCard {
        /// `ref`.
        "ref" => pub reference: i32,
        /// `code`.
        "code" => pub code: Option<i32>,
        /// `pos`.
        "pos" => pub pos: CardPosition,
        /// `owner`.
        "owner" => pub owner: i32,
        /// `controller`.
        "controller" => pub controller: i32,
        /// `counters`.
        "counters" => pub counters: Map<String, i32> = Map::default(),
        /// `token`.
        "token" => pub token: bool = false,
        /// `name`.
        "name" => pub name: Option<String> = None,
        /// `under`.
        "under" => pub under: Vec<ViewCard> = Vec::new(),
        /// `atk`.
        "atk" => pub atk: Option<i32> = None,
        /// `def`.
        "def" => pub def: Option<i32> = None,
        /// `extraDeck`.
        "extraDeck" => pub extra_deck: bool = false,
    }
}

kotlinx_class! {
    /// `SeatView`: a seat as the viewer sees it; its deck a count, with the positions the viewer knows.
    #[derive(Debug, Clone)]
    pub struct SeatView {
        /// `name`.
        "name" => pub name: String,
        /// `lp`.
        "lp" => pub lp: i32,
        /// `hand`.
        "hand" => pub hand: Vec<ViewCard>,
        /// `deck`.
        "deck" => pub deck: i32,
        /// `deckKnown`.
        "deckKnown" => pub deck_known: Map<i32, ViewCard> = Map::default(),
        /// `extra`.
        "extra" => pub extra: Vec<ViewCard>,
        /// `gy`.
        "gy" => pub gy: Vec<ViewCard>,
        /// `banished`.
        "banished" => pub banished: Vec<ViewCard>,
        /// `monsters`.
        "monsters" => pub monsters: Vec<Option<ViewCard>>,
        /// `spells`.
        "spells" => pub spells: Vec<Option<ViewCard>>,
        /// `field`.
        "field" => pub field: Option<ViewCard>,
    }
}

kotlinx_class! {
    /// `DuelView`: the table as `viewer` sees it; none sees everything.
    #[derive(Debug, Clone)]
    pub struct DuelView {
        /// `viewer`.
        "viewer" => pub viewer: Option<i32> = None,
        /// `seats`.
        "seats" => pub seats: Vec<SeatView>,
        /// `emz`.
        "emz" => pub emz: Vec<Option<ViewCard>>,
        /// `turn`.
        "turn" => pub turn: i32,
        /// `active`.
        "active" => pub active: i32,
        /// `phase`.
        "phase" => pub phase: DuelPhase,
        /// `chain`.
        "chain" => pub chain: Vec<ChainLink>,
        /// `arrows`.
        "arrows" => pub arrows: Vec<Arrow>,
        /// `thinking`.
        "thinking" => pub thinking: Set<i32>,
        /// `solo`.
        "solo" => pub solo: bool,
        /// `proposal`.
        "proposal" => pub proposal: Option<Proposal> = None,
        /// `locks`.
        "locks" => pub locks: Vec<Lock> = Vec::new(),
        /// `resolved`.
        "resolved" => pub resolved: Vec<i32> = Vec::new(),
        /// `attacks`.
        "attacks" => pub attacks: Vec<Attack> = Vec::new(),
        /// `opening`.
        "opening" => pub opening: Option<Opening> = None,
        /// `chance`.
        "chance" => pub chance: Vec<Chance> = Vec::new(),
        /// `conceded`.
        "conceded" => pub conceded: Option<i32> = None,
    }
}

/// `VEIL_FLOOR`: veils start below the guest's deck references.
const VEIL_FLOOR: i32 = 2_200_001;

/// The view's cards, read off one table for one viewer.
struct Viewing<'a> {
    s: &'a DuelState,
    viewer: Option<i32>,
    secret: i64,
}

impl Viewing<'_> {
    fn epoch(&self, uid: i32) -> i32 {
        self.s.epoch.0.iter().find(|(u, _)| *u == uid).map_or(0, |(_, e)| *e)
    }

    /// `card(uid)`, held to the stack Kotlin's recursion would overflow on a card that is its own material.
    fn card(&self, uid: i32, path: &mut Vec<i32>) -> Result<ViewCard, Thrown> {
        if path.contains(&uid) {
            return Err(Thrown::STACK);
        }
        let c: CardInst = (**self.s.card_value(uid)?).clone();
        // Whether the viewer sees it is asked before its materials are, as Kotlin builds the card.
        let sees = DuelSight::sees(self.s, uid, self.viewer);
        path.push(uid);
        let under = c.under.iter().map(|u| self.card(*u, path)).collect::<Result<Vec<_>, _>>();
        path.pop();
        let under = under?;
        Ok(if sees {
            ViewCard {
                reference: uid,
                code: Some(c.code),
                pos: c.pos,
                owner: c.owner,
                controller: c.controller,
                counters: c.counters,
                token: c.token,
                name: c.name,
                under,
                atk: c.atk,
                def: c.def,
                extra_deck: c.extra_deck,
            }
        } else {
            ViewCard {
                reference: DuelView::veil(self.secret, uid, self.epoch(uid)),
                code: None,
                pos: c.pos,
                owner: c.owner,
                controller: c.controller,
                counters: c.counters,
                token: c.token,
                name: None,
                under,
                atk: None,
                def: None,
                extra_deck: false,
            }
        })
    }

    fn of(&self, uid: i32) -> Result<ViewCard, Thrown> {
        self.card(uid, &mut Vec::new())
    }

    fn hide(&self, uid: i32) -> i32 {
        if DuelSight::sees(self.s, uid, self.viewer) { uid } else { DuelView::veil(self.secret, uid, self.epoch(uid)) }
    }

    fn all(&self, uids: &[i32]) -> Result<Vec<ViewCard>, Thrown> {
        uids.iter().map(|u| self.of(*u)).collect()
    }

    fn zones(&self, uids: &[Option<i32>]) -> Result<Vec<Option<ViewCard>>, Thrown> {
        uids.iter().map(|u| u.map(|u| self.of(u)).transpose()).collect()
    }
}

impl DuelView {
    /// `DuelView.of(s, viewer, secret)`: the table as `viewer` sees it; `secret` (the duel's seed) keys the veils.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws: a uid in a list with no card, or a card that is its own material.
    pub fn of(s: &DuelState, viewer: Option<i32>, secret: i64) -> Result<Self, Thrown> {
        let v = Viewing { s, viewer, secret };
        let mut seats = Vec::with_capacity(s.seats.len());
        for (i, seat) in s.seats.iter().enumerate() {
            let mut hand = v.all(&seat.hand)?;
            // Another seat's hand in no order of its own: which card came in last is not theirs to see.
            if viewer.is_some_and(|w| Some(w) != i32::try_from(i).ok()) {
                hand.sort_by_key(|c| c.reference);
            }
            let mut deck_known = Vec::new();
            for (k, u) in seat.deck.iter().enumerate() {
                if DuelSight::sees(s, *u, viewer) {
                    deck_known.push((index_of(k), v.of(*u)?));
                }
            }
            seats.push(SeatView {
                name: seat.name.clone(),
                lp: seat.lp,
                hand,
                deck: index_of(seat.deck.len()),
                deck_known: Map(deck_known),
                extra: v.all(&seat.extra)?,
                gy: v.all(&seat.gy)?,
                banished: v.all(&seat.banished)?,
                monsters: v.zones(&seat.monsters)?,
                spells: v.zones(&seat.spells)?,
                field: seat.field.map(|u| v.of(u)).transpose()?,
            });
        }
        Ok(Self {
            viewer,
            seats,
            emz: v.zones(&s.emz)?,
            turn: s.turn,
            active: s.active,
            phase: s.phase,
            chain: s
                .chain
                .iter()
                .map(|l| ChainLink {
                    uid: l.uid.map(|u| v.hide(u)),
                    targets: l.targets.iter().map(|t| v.hide(*t)).collect(),
                    ..l.clone()
                })
                .collect(),
            arrows: s
                .arrows
                .iter()
                .map(|a| Arrow {
                    from: a.from.map(|u| v.hide(u)),
                    to: a.to.iter().map(|t| v.hide(*t)).collect(),
                    ..a.clone()
                })
                .collect(),
            thinking: Rc::unwrap_or_clone(s.thinking.clone()),
            solo: s.solo,
            proposal: s.proposal.clone(),
            locks: s.locks.to_vec(),
            resolved: s.resolved.iter().map(|u| v.hide(*u)).collect(),
            attacks: s
                .attacks
                .iter()
                .map(|a| Attack { attacker: v.hide(a.attacker), target: a.target.map(|t| v.hide(t)), ..a.clone() })
                .collect(),
            opening: s.opening.clone(),
            chance: s.chance.to_vec(),
            conceded: s.conceded,
        })
    }

    /// `veil(secret, uid, epoch)`: a hidden card's handle for one epoch, negative, below every guest's deck reference.
    #[must_use]
    pub fn veil(secret: i64, uid: i32, epoch: i32) -> i32 {
        let ushr = |x: i64, by: u32| (x.cast_unsigned() >> by).cast_signed();
        let mut x = secret
            ^ i64::from(uid).wrapping_mul(-0x61c8_8646_80b5_83eb)
            ^ i64::from(epoch).wrapping_mul(0x2545_f491_4f6c_dd1d);
        x = (x ^ ushr(x, 33)).wrapping_mul(-0x00ae_5028_12aa_7333);
        x = (x ^ ushr(x, 33)).wrapping_mul(-0x3b31_4601_e57a_13ad);
        x ^= ushr(x, 33);
        -(i32::try_from(x & 0x3fff_ffff).expect("30 bits") + VEIL_FLOOR)
    }
}
