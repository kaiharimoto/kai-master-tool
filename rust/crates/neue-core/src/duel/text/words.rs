//! `core/duel/text/DuelWords.kt`: the log in words, written for one viewer ([`say`]): a card that viewer could not see
//! before or after is "a card", so the same entry reads right in the hot-seat's log, over the network, in a replay and
//! to Ai with one seat's knowledge. And the names the rest of the duel speaks in: a seat's, a zone's, a place's.
//!
//! Parity lanes: `duel-words`; `duel-rules` for a seat's name.

use crate::board::board_card::CardPosition;
use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction, Place, Zone};
use crate::duel::battle::DuelBattle;
use crate::duel::effects::card_script::FxTag;
use crate::duel::effects::script_book::ScriptBook;
use crate::duel::log::DuelEntry;
use crate::duel::rules;
use crate::duel::shortcuts;
use crate::duel::state::{DuelState, PileKind, UNTIL_CHAIN, UNTIL_DUEL, ZoneKind};
use crate::duel::verbs::{DuelCatalog, name_of};
use crate::duel::view::DuelSight;
use crate::kotlin;

use super::{capital, pile_words, without};

/// `seatName(s, seat)`: the seat's name, or "Player 1" and "Player 2" for a blank one and the old "You" and
/// "Opponent".
#[must_use]
pub fn seat_name(s: &DuelState, seat: i32) -> String {
    let name = usize::try_from(seat).ok().and_then(|i| s.seats.get(i)).map_or("", |seat| kotlin::trim(&seat.name));
    if kotlin::is_blank(name) || kotlin::equals_ignore_case(name, "You") || kotlin::equals_ignore_case(name, "Opponent")
    {
        if seat == 0 { "Player 1" } else { "Player 2" }.to_string()
    } else {
        name.to_string()
    }
}

/// `untilWords(until)`: how long a lock lasts, in words.
#[must_use]
pub fn until_words(until: &str) -> &'static str {
    match until {
        UNTIL_CHAIN => "for this chain",
        UNTIL_DUEL => "for the duel",
        _ => "until the end of the turn",
    }
}

/// `possessive(name)`: "Example's", "Marcus'".
#[must_use]
pub fn possessive(name: &str) -> String {
    if name.ends_with(['s', 'S']) { format!("{name}'") } else { format!("{name}'s") }
}

/// `seatLabel(s, seat)`: a seat as Ai reads it, its number and its name together.
#[must_use]
pub fn seat_label(s: &DuelState, seat: i32) -> String {
    format!("Seat {seat} ({})", seat_name(s, seat))
}

/// `zoneName(z, s)`: a zone's name; with the table at hand an Extra Monster Zone is named from both seats.
#[must_use]
pub fn zone_name(z: &Zone, s: Option<&DuelState>) -> String {
    match z.kind {
        ZoneKind::Monster => format!("M{}", z.index.wrapping_add(1)),
        ZoneKind::Spell => format!("S/T {}", z.index.wrapping_add(1)),
        ZoneKind::Field => "the Field Zone".to_string(),
        ZoneKind::Emz => {
            let (a, b) = if z.index == 0 { ("left", "right") } else { ("right", "left") };
            match s.filter(|s| !s.solo) {
                None => format!("the {a} Extra Monster Zone"),
                Some(s) => {
                    let (one, two) = (possessive(&seat_name(s, 0)), possessive(&seat_name(s, 1)));
                    format!("the Extra Monster Zone on {one} {a} ({two} {b})")
                }
            }
        }
    }
}

/// `placeName(p, s)`.
#[must_use]
pub fn place_name(p: &Place, s: &DuelState) -> String {
    match p {
        Place::Zone(z) => zone_name(z, Some(s)),
        Place::Pile(p) => format!("{} {}", possessive(&seat_name(s, p.seat)), p.kind.label()),
        Place::Under(_) => "materials".to_string(),
        Place::Void => "nowhere".to_string(),
    }
}

/// `shortcutTag(card, label, verified)`: a Shortcut's mark in the log.
#[must_use]
pub fn shortcut_tag(card: Option<&str>, label: Option<&str>, verified: bool) -> String {
    let mut out = String::new();
    if let Some(card) = card {
        out.push_str(card);
        if let Some(label) = label {
            out.push_str(" \u{00b7} ");
            out.push_str(label);
        }
        out.push(' ');
    }
    out.push_str(if verified { "(Shortcut)" } else { "(Shortcut, unverified)" });
    out
}

fn count(n: i32, noun: &str) -> String {
    if n == 1 { format!("a {noun}") } else { format!("{n} {noun}s") }
}

/// One entry said for one viewer, with the table either side of it.
struct Say<'a> {
    before: &'a DuelState,
    after: &'a DuelState,
    viewer: Option<i32>,
    catalog: &'a dyn DuelCatalog,
    actor: Option<i32>,
    who: Option<String>,
}

/// `say(before, after, e, viewer, catalog, book)`: `before` and `after` the table either side of `e`; a `viewer` of none
/// knows everything. An entry a Shortcut made says so after its words, `book` giving the effect's short name.
pub fn say(
    before: &DuelState,
    after: &DuelState,
    e: &DuelEntry,
    viewer: Option<i32>,
    catalog: &dyn DuelCatalog,
    book: &ScriptBook,
) -> Result<String, Thrown> {
    let say = Say { before, after, viewer, catalog, actor: e.seat, who: e.seat.map(|seat| seat_name(before, seat)) };
    let line = say.plain(&e.action)?;
    let Some(tag) = &e.fx else { return Ok(line) };
    let c = before.card(tag.uid).or_else(|| after.card(tag.uid)).filter(|_| say.known(tag.uid));
    let name = c.filter(|_| tag.effect != FxTag::RULE).map(|c| (c, name_of(catalog, c)));
    let label = name.as_ref().map(|(c, _)| {
        if tag.effect == FxTag::PROC {
            return "its summoning procedure".to_string();
        }
        let effects = book.script(c.code).map_or(&[][..], |sc| &sc.effects);
        match effects.iter().position(|x| x.id == tag.effect) {
            Some(i) => shortcuts::label(&effects[i], i),
            None => format!("Effect {}", without(&tag.effect, "e")),
        }
    });
    let mark = shortcut_tag(name.as_ref().map(|(_, n)| n.as_str()), label.as_deref(), tag.verified);
    Ok(format!("{line} \u{2014} {mark}"))
}

impl Say<'_> {
    /// Whether the viewer saw the card before the entry, or sees it after.
    fn known(&self, uid: i32) -> bool {
        DuelSight::sees(self.before, uid, self.viewer)
            || (self.after.card(uid).is_some() && DuelSight::sees(self.after, uid, self.viewer))
    }

    fn card(&self, uid: i32) -> String {
        match self.before.card(uid).or_else(|| self.after.card(uid)) {
            Some(c) if self.known(uid) => name_of(self.catalog, c),
            Some(c) if c.token => "a token".to_string(),
            _ => "a card".to_string(),
        }
    }

    fn cards(&self, uids: &[i32]) -> String {
        uids.iter().map(|u| self.card(*u)).collect::<Vec<_>>().join(", ")
    }

    /// The card as it is seen now alone: one Set from the hand is not named to who saw it in the hand.
    fn card_now(&self, uid: i32) -> String {
        match self.after.card(uid) {
            Some(c) if DuelSight::sees(self.after, uid, self.viewer) => name_of(self.catalog, c),
            _ => "a card".to_string(),
        }
    }

    fn subject(&self, verb: &str) -> String {
        self.who.as_ref().map_or_else(|| capital(verb), |who| format!("{who} {verb}"))
    }

    /// A zone, and whose it is where it is not on the side of whoever acts: a monster that goes over, a Token put there.
    fn zone(&self, z: &Zone) -> String {
        let name = zone_name(z, Some(self.before));
        if z.kind == ZoneKind::Emz || self.before.solo || self.actor.is_none_or(|seat| seat == z.seat) {
            return name;
        }
        format!("{} {}", possessive(&self.seat(z.seat)), name.strip_prefix("the ").unwrap_or(&name))
    }

    fn seat(&self, seat: i32) -> String {
        seat_name(self.before, seat)
    }

    #[allow(clippy::too_many_lines)] // One action after another, as Kotlin has them.
    fn plain(&self, action: &DuelAction) -> Result<String, Thrown> {
        let before = self.before;
        let after = self.after;
        let link_card = |uid: Option<i32>| uid.map(|u| format!(": {}", self.card(u))).unwrap_or_default();
        Ok(match action {
            DuelAction::Move(a) => self.moved(a)?,
            DuelAction::Pick(a) => self.picked(a),
            DuelAction::Draw(a) => {
                let deck = &before.seat(a.seat)?.deck;
                let drawn = &deck[..usize::try_from(a.n).map_err(|_| Thrown::NEGATIVE)?.min(deck.len())];
                let actor = self.seat(a.seat);
                if !drawn.is_empty() && drawn.iter().all(|u| DuelSight::sees(after, *u, self.viewer)) {
                    format!("{actor} draws {}", self.cards(drawn))
                } else {
                    format!("{actor} draws {}", count(a.n, "card"))
                }
            }
            DuelAction::Shuffle(a) => {
                let pile = if a.pile == PileKind::Hand { "hand" } else { a.pile.label() };
                format!("{} shuffles their {pile}", self.seat(a.seat))
            }
            DuelAction::Position(a) => {
                let name = self.card(a.uid);
                let was_up = before.card(a.uid).map(|c| c.face_up());
                let monster = matches!(before.place_of(a.uid), Some(Place::Zone(z)) if monsters(z.kind));
                self.subject(&if was_up == Some(false) && a.pos == CardPosition::FaceUpAtk && monster {
                    format!("Flip Summons {name}")
                } else if was_up.is_some_and(|up| up != a.pos.face_up()) {
                    if a.pos.face_up() { format!("flips {name} face-up") } else { format!("sets {name} face-down") }
                } else {
                    let defense = matches!(a.pos, CardPosition::FaceUpDef | CardPosition::FaceDownDef);
                    format!("changes {name} to {} Position", if defense { "Defense" } else { "Attack" })
                })
            }
            DuelAction::Counter(a) => {
                let kind =
                    if kotlin::is_blank(&a.kind) { "counter".to_string() } else { format!("{} Counter", a.kind) };
                let counters = after.card(a.uid).map(|c| &c.counters);
                let n = counters.and_then(|m| m.0.iter().find(|(k, _)| *k == a.kind)).map_or(0, |(_, n)| *n);
                let on = self.card(a.uid);
                self.subject(&if a.delta > 0 {
                    format!("puts {} on {on} ({n})", count(a.delta, &kind))
                } else {
                    format!("removes {} from {on} ({n})", count(a.delta.wrapping_neg(), &kind))
                })
            }
            DuelAction::Token(a) => {
                let stat = |n: Option<i32>| n.map_or_else(|| "?".to_string(), |n| n.to_string());
                let stats = if a.atk.is_some() || a.def.is_some() {
                    format!(" (ATK {} / DEF {})", stat(a.atk), stat(a.def))
                } else {
                    String::new()
                };
                let pos = if a.pos == CardPosition::FaceUpAtk { " in Attack Position" } else { "" };
                let what = if kotlin::is_blank(&a.name) { "a Token".to_string() } else { format!("a {}", a.name) };
                self.subject(&format!("Special Summons {what}{stats} to {}{pos}", self.zone(&a.to)))
            }
            DuelAction::Lp(a) => {
                let name = self.seat(a.seat);
                let was = before.seat(a.seat)?.lp;
                let now = after.seat(a.seat)?.lp;
                if a.set.is_some() {
                    format!("{} LP become {now}", possessive(&name))
                } else if now < was {
                    format!("{name} loses {} LP ({now})", was.wrapping_sub(now))
                } else {
                    format!("{name} gains {} LP ({now})", now.wrapping_sub(was))
                }
            }
            DuelAction::Phase(a) => format!("{} Phase", a.phase.label()),
            DuelAction::EndTurn => {
                format!("{} ends the turn \u{00b7} Turn {}", self.seat(before.active), after.turn)
            }
            DuelAction::Propose(a) => {
                let what = if a.end {
                    "end the turn".to_string()
                } else {
                    a.phase.map_or_else(|| "go to another phase".into(), |p| format!("go to the {} Phase", p.label()))
                };
                format!("{} asks to {what}", self.seat(a.seat))
            }
            DuelAction::Decline(a) => format!("{} says not yet", self.seat(a.seat)),
            DuelAction::Lock(a) => {
                format!("{} is locked: {} ({})", self.seat(a.seat), a.text, until_words(&a.until))
            }
            DuelAction::Unlock(a) => {
                let text = before.locks.iter().find(|l| l.id == a.id).map(|l| format!(": {}", l.text));
                format!("Lock {} lifted{}", a.id, text.unwrap_or_default())
            }
            DuelAction::ChainAdd(a) => {
                let what = a.uid.map_or_else(|| "an effect".to_string(), |u| self.card(u));
                let note = if kotlin::is_blank(&a.note) { String::new() } else { format!(" \u{2014} {}", a.note) };
                let targets = if a.targets.is_empty() {
                    String::new()
                } else {
                    format!(", targeting {}", self.cards(&a.targets))
                };
                let n = after.chain.len();
                format!("{} activates {what} (Chain Link {n}){targets}{note}", self.seat(a.seat))
            }
            DuelAction::ChainResolve => {
                let link = before.chain.last().and_then(|l| l.uid);
                format!("Chain Link {} resolves{}", before.chain.len(), link_card(link))
            }
            DuelAction::ChainClear => "The chain is cleared".to_string(),
            DuelAction::Negate(a) => {
                let nth = a.link.checked_sub(1).and_then(|i| usize::try_from(i).ok());
                let link = nth.and_then(|i| before.chain.get(i)).and_then(|l| l.uid);
                format!("{} negates Chain Link {}{}", self.seat(a.seat), a.link, link_card(link))
            }
            DuelAction::Attack(a) => {
                let by = format!("{} {}", possessive(&self.seat(a.seat)), self.card(a.attacker));
                match a.target.map(|t| self.card(t)) {
                    None => format!("{by} attacks directly"),
                    Some(t) if t == "a card" => format!("{by} attacks a face-down monster"),
                    Some(t) => format!("{by} attacks {t}"),
                }
            }
            DuelAction::Keep(a) => format!("{} stays on the field", capital(&self.card(a.uid))),
            DuelAction::Target(a) => {
                let names = self.cards(&a.to);
                let with = a.from.map(|u| format!(" with {}", self.card(u))).unwrap_or_default();
                if a.on {
                    format!("{} targets {names}{with}", self.seat(a.seat))
                } else {
                    format!("{} takes back the arrow to {names}", self.seat(a.seat))
                }
            }
            DuelAction::Reveal(a) => {
                let shown = |uid: &i32| {
                    let knows = self.viewer.is_none()
                        || a.to.is_none()
                        || a.to == self.viewer
                        || DuelSight::sees(before, *uid, self.viewer);
                    before
                        .card(*uid)
                        .filter(|_| knows)
                        .map_or_else(|| "a card".to_string(), |c| name_of(self.catalog, c))
                };
                let names = a.uids.iter().map(shown).collect::<Vec<_>>().join(", ");
                let who = self.seat(a.seat);
                match a.to {
                    None => format!("{who} reveals {names}"),
                    Some(to) if to == a.seat => format!("{who} looks at {names}"),
                    Some(to) => format!("{who} shows {names} to {}", self.seat(to)),
                }
            }
            DuelAction::Coin(a) => {
                format!("{} tosses a coin: {}", self.seat(a.seat), if a.heads { "heads" } else { "tails" })
            }
            DuelAction::Dice(a) => format!("{} rolls a die: {}", self.seat(a.seat), a.value),
            DuelAction::Stow(a) => {
                let what = match a.coin {
                    None => "the die and the coin",
                    Some(true) => "the coin",
                    Some(false) => "the die",
                };
                format!("{} puts {what} back", self.seat(a.seat))
            }
            DuelAction::OpeningRoll(a) => opening(before, after, a),
            DuelAction::GoFirst(a) => {
                format!("{} wins the roll and goes {}", self.seat(a.seat), if a.first { "first" } else { "second" })
            }
            DuelAction::Chat(a) => format!("{}: {}", self.seat(a.seat), a.text),
            DuelAction::Ping(a) => {
                let on = a.uid.map(|u| self.card(u)).or_else(|| {
                    a.place.as_ref().map(|p| match p {
                        Place::Zone(z) => self.zone(z),
                        p => place_name(p, before),
                    })
                });
                let name = self.seat(a.seat);
                let said = |word: &str| {
                    format!("{name}: {word}{}", on.as_ref().map(|o| format!(" ({o})")).unwrap_or_default())
                };
                match a.kind.as_str() {
                    action::PING_OK => said("OK"),
                    action::PING_NO => said("No"),
                    action::PING_WAIT => {
                        format!("{name}: Wait{}", on.as_ref().map(|o| format!(" \u{2014} {o}")).unwrap_or_default())
                    }
                    _ => format!("{name} points at {}", on.as_deref().unwrap_or("the table")),
                }
            }
            DuelAction::Thinking(a) => {
                format!("{} is {}", self.seat(a.seat), if a.on { "thinking" } else { "ready" })
            }
            DuelAction::Answer(a) => {
                format!("{} {}", self.seat(a.seat), if a.respond { "responds" } else { "passes" })
            }
            // A player's note says whose it is, so it is never read as the table's own words.
            DuelAction::Note(a) => {
                a.seat.map_or_else(|| a.text.clone(), |seat| format!("{}'s note: {}", self.seat(seat), a.text))
            }
            DuelAction::Concede(a) => format!("{} concedes", self.seat(a.seat)),
            DuelAction::Unknown(_) => "Something this version cannot read".to_string(),
        })
    }

    /// Named as each card can be seen where it went: a discard from a hand is named, a card put on the bottom of the
    /// Deck only to whoever saw it before.
    fn picked(&self, a: &action::Pick) -> String {
        let picked = rules::picked(self.before, a);
        let names = self.cards(&picked);
        let in_hand = |u: &i32| self.before.place_of(*u).is_some_and(|p| p.is_pile(PileKind::Hand));
        let from_hand = a.from.is_some_and(|f| f.kind == PileKind::Hand) || picked.iter().all(in_hand);
        let whose = match a.from {
            None => String::new(),
            Some(f) if f.kind != PileKind::Hand => format!(" from {}", pile_words::prose(f.kind)),
            Some(f) if f.seat == a.seat => " from their hand".to_string(),
            Some(f) => format!(" from {}'s hand", self.seat(f.seat)),
        };
        let ordered = !a.among.is_empty() && usize::try_from(a.n).is_ok_and(|n| n == a.among.len());
        let what = format!("{} {}{whose}", count(a.n, "card"), if ordered { "in a random order" } else { "at random" });
        self.subject(&match a.to.kind {
            PileKind::Gy if from_hand => format!("discards {what}: {names}"),
            PileKind::Gy => format!("sends {what} to the GY: {names}"),
            PileKind::Banished => {
                let down = if a.pos.is_some_and(|p| !p.face_up()) { " face-down" } else { "" };
                format!("banishes {what}{down}: {names}")
            }
            PileKind::Deck => {
                let end = if a.to.at == Some(Place::BOTTOM) { "bottom" } else { "top" };
                format!("puts {what} on the {end} of the Deck: {names}")
            }
            PileKind::Hand => format!("adds {what} to the hand: {names}"),
            PileKind::Extra => format!("returns {what} to the Extra Deck: {names}"),
        })
    }

    fn moved(&self, a: &action::Move) -> Result<String, Thrown> {
        let from = self.before.place_of(a.uid);
        let to = self.after.place_of(a.uid).unwrap_or(a.to);
        let how = a.how.as_deref();
        // Set from the hand: named only to those who see it now, not those who saw it in the hand.
        let set = self.after.card(a.uid).is_some_and(|c| rules::hides_on_set(from.as_ref(), &to, c.pos));
        let name = if set { self.card_now(a.uid) } else { self.card(a.uid) };
        let up = self.after.card(a.uid).or_else(|| self.before.card(a.uid)).map(|c| c.face_up());
        let from_pile = match &from {
            Some(Place::Pile(p)) => Some(p.kind),
            _ => None,
        };
        let whence = match &from {
            Some(Place::Pile(p)) => format!(" from {}", pile_words::prose(p.kind)),
            Some(Place::Under(u)) => format!(" from {}", self.card(u.host)),
            _ => String::new(),
        };
        let zoned = matches!(from, Some(Place::Zone(_)));
        Ok(match to {
            Place::Zone(z) => {
                let up = up == Some(true);
                let under = if a.over { self.before.at(&z)?.filter(|u| *u != a.uid) } else { None };
                let on_top = under.map(|u| format!(" on top of {}", self.card(u)));
                let to = self.zone(&z);
                self.subject(&match on_top {
                    Some(on_top) if zoned => format!("moves {name} to {to}{on_top}"),
                    Some(on_top) => format!("Special Summons {name}{whence} to {to}{on_top}"),
                    None if zoned => format!("moves {name} to {to}"),
                    None if how == Some("place") => {
                        format!("places {name} face-{} in {to}", if up { "up" } else { "down" })
                    }
                    None if !up => format!("sets {name} in {to}"),
                    None if monsters(z.kind) => match how {
                        Some("normal") => format!("Normal Summons {name} to {to}"),
                        Some("tribute") => format!("Tribute Summons {name} to {to}"),
                        None if from_pile == Some(PileKind::Hand) => format!("summons {name} to {to}"),
                        _ => format!("Special Summons {name}{whence} to {to}"),
                    },
                    None => {
                        let scale = z.kind == ZoneKind::Spell && matches!(z.index, 0 | 4) && how != Some("activate");
                        let placed = how == Some("pendulum") || scale;
                        format!("{} {name} in {to}", if placed { "places" } else { "activates" })
                    }
                })
            }
            Place::Pile(p) => match p.kind {
                PileKind::Gy => match how {
                    Some("resolve") => format!("{name} goes to the GY as it resolves"),
                    Some("negate") => format!("{} goes to the GY, negated", capital(&name)),
                    Some(DuelBattle::HOW) => format!("{} is destroyed by battle", capital(&name)),
                    Some("tribute") => self.subject(&format!("Tributes {name}")),
                    _ if how == Some("detach") || matches!(from, Some(Place::Under(_))) => {
                        self.subject(&format!("detaches {name}{whence}"))
                    }
                    Some("activate") if from_pile == Some(PileKind::Hand) => {
                        self.subject(&format!("discards {name} to activate it"))
                    }
                    _ if from_pile == Some(PileKind::Hand) => self.subject(&format!("discards {name}")),
                    _ if from_pile == Some(PileKind::Deck) => {
                        self.subject(&format!("sends {name} from the Deck to the GY"))
                    }
                    _ => self.subject(&format!("sends {name}{whence} to the GY")),
                },
                PileKind::Hand => self.subject(&match from_pile {
                    Some(PileKind::Deck) => format!("adds {name} from the Deck to the hand"),
                    Some(PileKind::Hand) => format!("moves {name} in the hand"),
                    None => format!("returns {name} to the hand"),
                    _ => format!("adds {name}{whence} to the hand"),
                }),
                PileKind::Deck => {
                    let bottom = matches!(a.to, Place::Pile(p) if p.at == Some(Place::BOTTOM));
                    let end = if bottom { "bottom" } else { "top" };
                    self.subject(&format!("puts {name}{whence} on the {end} of the Deck"))
                }
                PileKind::Extra => self.subject(&if up == Some(true) {
                    format!("adds {name}{whence} to the Extra Deck face-up")
                } else {
                    format!("returns {name}{whence} to the Extra Deck")
                }),
                PileKind::Banished => {
                    let down = if up == Some(false) { " face-down" } else { "" };
                    self.subject(&format!("banishes {name}{whence}{down}"))
                }
            },
            Place::Under(u) => self.subject(&format!("attaches {name}{whence} to {}", self.card(u.host))),
            Place::Void => format!("{name} leaves the field"),
        })
    }
}

fn monsters(kind: ZoneKind) -> bool {
    matches!(kind, ZoneKind::Monster | ZoneKind::Emz)
}

/// `opening(before, after, a)`: "Example rolls 4 and 6 (10)", and what the round came to once both have thrown.
#[must_use]
pub fn opening(before: &DuelState, after: &DuelState, a: &action::OpeningRoll) -> String {
    let who = seat_name(before, a.seat);
    let [one, two] = a.values[..] else { return format!("{who} throws the dice") };
    let head = format!("{who} rolls {one} and {two} ({})", one.wrapping_add(two));
    let was = before.opening.as_ref();
    match &after.opening {
        Some(o) if o.winner.is_some() && was.is_none_or(|b| b.winner.is_none()) => {
            let winner = seat_name(after, o.winner.unwrap_or_default());
            format!("{head} \u{00b7} {winner} wins the roll and chooses")
        }
        Some(o) if o.tied && !was.is_some_and(|b| b.tied) => format!("{head} \u{00b7} a tie: both roll again"),
        _ => head,
    }
}
