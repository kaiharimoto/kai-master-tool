//! `core/duel/text/DuelPreview.kt`: the line's dry run in words, "Summon A from h2 to M3".
//!
//! Built from the line read and the table *before* the move, with nothing stamped: a preview of a shuffle, a coin, a
//! die, a draw, a mill or a look says only that it will happen, so it cannot tell what is coming. A card is named only
//! when the seat can see it before the move, or named it itself; otherwise by where it is.
//!
//! Parity lane: `duel-preview`.

use std::rc::Rc;

use crate::board::board_card::CardPosition;
use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction, Pile, Place};
use crate::duel::ai::cue::AiCue;
use crate::duel::rules::{self, Outcome};
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::verbs::name_of;
use crate::duel::view::DuelSight;
use crate::kotlin;

use super::command::{CUE_CATCH_UP, Moves, Parsed, Ui, UiKind, parse};
use super::shortcut_line::ShortcutAsk;
use super::{Eyes, answer, before, joined, notation, unit_slice, units, without, words};

/// `DuelCommand.Preview`: what Enter would do; the cards it touches and where they go, for the table to outline; and why
/// not, with "Did you mean" choices and `fixes`, the whole line with each put in. `parts` are a `;` line's steps.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct Preview {
    pub ok: bool,
    pub words: String,
    pub actions: Vec<DuelAction>,
    pub touched: Vec<i32>,
    pub dest: Vec<Place>,
    pub problem: Option<String>,
    pub choices: Vec<String>,
    pub parsed: Parsed,
    pub fixes: Vec<String>,
    pub parts: Vec<Vec<DuelAction>>,
}

impl Preview {
    /// Words alone, that hold.
    fn said(words: String, uid: Option<i32>, parsed: Parsed) -> Self {
        Self {
            ok: true,
            words,
            actions: Vec::new(),
            touched: uid.into_iter().collect(),
            dest: Vec::new(),
            problem: None,
            choices: Vec::new(),
            parsed,
            fixes: Vec::new(),
            parts: Vec::new(),
        }
    }
}

/// `DuelCommand.preview(text, s, seat, catalog, secret)`: the line read, then its dry run.
pub fn preview(text: &str, s: &Rc<DuelState>, eyes: Eyes<'_>) -> Result<Preview, Thrown> {
    of(text, parse(text, s, eyes.seat, eyes.catalog, eyes.secret, false)?, s, eyes)
}

/// `DuelPreview.of(text, parsed, s, seat, catalog, secret)`.
pub fn of(text: &str, parsed: Parsed, s: &Rc<DuelState>, eyes: Eyes<'_>) -> Result<Preview, Thrown> {
    let (said, uid) = match &parsed {
        Parsed::Problem(p) => {
            let fixes = match &p.query {
                Some(q) => p.choices.iter().map(|c| replace_words(text, q, &kotlin::lowercase(c))).collect(),
                None => Vec::new(),
            };
            return Ok(Preview {
                ok: false,
                problem: Some(p.text.clone()),
                choices: p.choices.clone(),
                fixes,
                ..Preview::said(String::new(), None, parsed)
            });
        }
        Parsed::Actions(part) => return moves(vec![part.clone()], parsed, s, eyes),
        Parsed::Many { parts, .. } => return moves(parts.clone(), parsed, s, eyes),
        Parsed::Ruling { card, text, .. } => {
            let card = card.as_ref().map(|c| format!("{c} \u{2014} ")).unwrap_or_default();
            (format!("Keep a house ruling: {card}{text}"), None)
        }
        // The engine makes a Shortcut with the choices it asks for: the preview lights the card.
        Parsed::Shortcut { ask, said } => {
            let uid = if let ShortcutAsk::Use { uid, .. } = ask { Some(*uid) } else { None };
            (said.clone(), uid)
        }
        Parsed::Query(q) => (answer::answer(q, s, eyes.seat, eyes.catalog, eyes.secret)?, q.uid),
        Parsed::Ui(ui) => (chrome(ui, s, eyes), ui.uid),
    };
    let dest = match &parsed {
        Parsed::Ui(Ui { kind: UiKind::Open, seat: Some(seat), pile: Some(kind), .. }) => {
            vec![Place::Pile(Pile { seat: *seat, kind: *kind, at: None })]
        }
        _ => Vec::new(),
    };
    Ok(Preview { dest, ..Preview::said(said, uid, parsed) })
}

/// What the chrome's own words come to.
fn chrome(ui: &Ui, s: &DuelState, eyes: Eyes<'_>) -> String {
    match ui.kind {
        UiKind::Open => {
            let whose = if ui.seat == Some(eyes.seat) { "your" } else { "their" };
            format!("Open {whose} {}", ui.pile.map_or("pile", pile))
        }
        UiKind::Close => "Close the open pile".to_string(),
        UiKind::Read => format!("Read {}", ui.uid.map_or_else(|| ui.arg.clone(), |u| card(s, u, eyes, false, true))),
        UiKind::Cue => {
            let cue = match ui.cue {
                Some(AiCue::NoResponse) => "No response",
                Some(AiCue::Pass) => "Over to you",
                Some(AiCue::YourMove) => "Your move",
                Some(AiCue::Done) => "Done responding",
                Some(AiCue::DontWait) => "Don't wait",
                Some(AiCue::Busy) => "Stop",
                None if ui.arg == CUE_CATCH_UP => "Catch up",
                None => "Respond",
            };
            format!("Ai: {cue}")
        }
        UiKind::Swap => "Sit at the other seat".to_string(),
        UiKind::Undo => "Undo".to_string(),
        UiKind::Redo => "Redo".to_string(),
    }
}

/// The last place `q` stands in `text`, whatever its case, with `with` put there.
///
/// # Errors
/// Where lower case has more letters than the text, Kotlin's cut runs past its end.
fn replace_words(text: &str, q: &str, with: &str) -> String {
    // Letter by letter, never on a text made lower case: "\u{130}" is two letters then, and the place found another's.
    let (whole, needle) = (units(text), units(q));
    let same = |i: &usize| whole[*i..].iter().zip(&needle).all(|(a, b)| kotlin::unit_equals_ignore_case(*a, *b));
    let last = whole.len().checked_sub(needle.len()).and_then(|most| (0..=most).rev().find(same));
    let Some(i) = last else { return text.to_string() };
    format!("{}{with}{}", unit_slice(&whole, 0, i), unit_slice(&whole, i + needle.len(), whole.len()))
}

/// The heads whose move says what it was read as, nothing of the cards it reads.
const BLIND: [&str; 5] = ["Mill", "Look", "Peek", "Top", "Excavate"];

fn moves(parts: Vec<Moves>, parsed: Parsed, s: &Rc<DuelState>, eyes: Eyes<'_>) -> Result<Preview, Thrown> {
    let mut state = s.clone();
    let mut said: Vec<String> = Vec::new();
    let mut lit = Lit::default();
    let mut problem: Option<String> = None;
    for (k, p) in parts.iter().enumerate() {
        if problem.is_some() {
            break;
        }
        let chance = |a: &DuelAction| {
            matches!(
                a,
                DuelAction::Draw(_)
                    | DuelAction::Shuffle(_)
                    | DuelAction::Coin(_)
                    | DuelAction::Dice(_)
                    | DuelAction::OpeningRoll(_)
            )
        };
        let blind = p.actions.iter().any(chance) || BLIND.contains(&before(&p.said, " "));
        let mut phrases: Vec<String> = Vec::new();
        for (i, a) in p.actions.iter().enumerate() {
            if !blind {
                phrases.extend(phrase(a, &p.actions[..i], &state, eyes, &p.named)?);
            }
            lit.touch(a, &state, eyes.seat);
            match rules::apply(&state, a, Some(eyes.seat))? {
                Outcome::Ok(next) => state = next,
                Outcome::Refused(why) => {
                    let step = if parts.len() > 1 { format!("Move {}: ", k + 1) } else { String::new() };
                    problem.get_or_insert(format!("{step}{why}"));
                }
            }
        }
        said.push(if blind || phrases.is_empty() || p.whole { p.said.clone() } else { phrases.join(", then ") });
    }
    Ok(Preview {
        ok: problem.is_none(),
        words: said.join("; "),
        actions: parts.iter().flat_map(|p| p.actions.iter().cloned()).collect(),
        touched: lit.touched,
        dest: lit.dest,
        problem,
        choices: Vec::new(),
        parsed,
        fixes: Vec::new(),
        parts: parts.into_iter().map(|p| p.actions).collect(),
    })
}

/// The cards to outline and the places to mark.
#[derive(Default)]
struct Lit {
    touched: Vec<i32>,
    dest: Vec<Place>,
}

impl Lit {
    /// Never a Deck's hidden card, whose place in the Deck is no one's.
    fn card(&mut self, s: &DuelState, seat: i32, uid: i32) {
        let Some(p) = s.place_of(uid) else { return };
        if p.is_pile(PileKind::Deck) && !DuelSight::sees(s, uid, Some(seat)) {
            return;
        }
        if !self.touched.contains(&uid) {
            self.touched.push(uid);
        }
    }

    fn touch(&mut self, a: &DuelAction, s: &DuelState, seat: i32) {
        let one = match a {
            DuelAction::Move(a) => Some(a.uid),
            DuelAction::Position(a) => Some(a.uid),
            DuelAction::Counter(a) => Some(a.uid),
            DuelAction::ChainAdd(a) => a.uid,
            DuelAction::Attack(a) => Some(a.attacker),
            DuelAction::Target(a) => a.from,
            _ => None,
        };
        if let Some(uid) = one {
            self.card(s, seat, uid);
        }
        match a {
            DuelAction::Move(a) => match a.to {
                Place::Zone(_) | Place::Pile(_) => self.dest.push(a.to),
                Place::Under(u) => self.dest.extend(s.place_of(u.host)),
                Place::Void => {}
            },
            DuelAction::Attack(action::Attack { target: Some(target), .. }) => {
                self.card(s, seat, *target);
                self.dest.extend(s.place_of(*target));
            }
            DuelAction::Target(a) => a.to.iter().for_each(|u| self.card(s, seat, *u)),
            DuelAction::Reveal(a) => a.uids.iter().for_each(|u| self.card(s, seat, *u)),
            DuelAction::Token(a) => self.dest.push(Place::Zone(a.to)),
            DuelAction::Draw(a) => {
                self.dest.push(Place::Pile(Pile { seat: a.seat, kind: PileKind::Hand, at: None }));
            }
            _ => {}
        }
    }
}

/// A card in words, as the seat may say it: its name when seen (or named by the seat), else where it is.
fn card(s: &DuelState, uid: i32, eyes: Eyes<'_>, named: bool, with_coord: bool) -> String {
    let Some(c) = s.card(uid) else { return "a card".to_string() };
    let coord = notation::coord_of(s, uid, eyes.seat, eyes.secret);
    if named || DuelSight::sees(s, uid, Some(eyes.seat)) {
        let name = name_of(eyes.catalog, c);
        return match coord.filter(|_| with_coord) {
            Some(at) => format!("{name} ({at})"),
            None => name,
        };
    }
    match s.place_of(uid) {
        Some(Place::Zone(_)) => format!("the face-down card in {}", coord.as_deref().unwrap_or("that zone")),
        Some(Place::Pile(p)) if p.kind == PileKind::Deck => {
            format!("the top card of {} Deck", if p.seat == eyes.seat { "your" } else { "their" })
        }
        Some(Place::Pile(_)) => format!("the card at {}", coord.as_deref().unwrap_or("that place")),
        _ => "a hidden card".to_string(),
    }
}

/// A pile named bare, after "your", "their" or "the". Not [`super::pile_words`]: the log's prose is a destination's.
fn pile(kind: PileKind) -> &'static str {
    match kind {
        PileKind::Gy => "GY",
        PileKind::Banished => "banished cards",
        PileKind::Extra => "Extra Deck",
        PileKind::Deck => "Deck",
        PileKind::Hand => "hand",
    }
}

fn place_words(p: &Place, s: &DuelState, eyes: Eyes<'_>) -> String {
    match p {
        Place::Zone(z) => {
            let coord = notation::slot_coord(p, eyes.seat).and_then(|c| notation::parse(&c));
            coord.map_or_else(|| words::zone_name(z, Some(s)), |c| notation::label(&c))
        }
        Place::Pile(Pile { seat, kind, at }) => {
            let mine = *seat == eyes.seat;
            let whose = if mine { "your" } else { "their" };
            match (kind, at) {
                (PileKind::Deck, Some(Place::BOTTOM)) => format!("the bottom of {whose} Deck"),
                (PileKind::Deck, _) => format!("the top of {whose} Deck"),
                (PileKind::Hand, Some(at)) => format!("{}h{}", if mine { "" } else { "o" }, at.wrapping_add(1)),
                _ => format!("{whose} {}", pile(*kind)),
            }
        }
        Place::Under(u) => format!("under {}", card(s, u.host, eyes, false, true)),
        Place::Void => "out of the duel".to_string(),
    }
}

fn move_verb(a: &action::Move) -> &'static str {
    match a.how.as_deref() {
        Some("normal") => "Summon",
        Some("special") => "Special Summon",
        Some("set") => "Set",
        Some("activate") => "Activate",
        Some("pendulum" | "place") => "Place",
        Some("move") => "Move",
        Some("send" | "resolve" | "negate") => "Send",
        Some("banish") if a.pos == Some(CardPosition::FaceDownDef) => "Banish face-down",
        Some("banish") => "Banish",
        Some("search") => "Add",
        Some("attach") => "Attach",
        Some("detach") => "Detach",
        Some("battle") => "Destroy",
        Some("tribute") if a.to.is_pile(PileKind::Gy) || a.to.is_pile(PileKind::Banished) => "Tribute",
        Some("flip") => "Turn over",
        _ if matches!(a.to, Place::Zone(_)) => "Move",
        _ => "Return",
    }
}

fn plural(n: i32, noun: &str) -> String {
    if n == 1 { format!("{n} {noun}") } else { format!("{n} {noun}s") }
}

/// One action as the preview says it, after `done`, the ones before it in its group.
#[allow(clippy::too_many_lines)] // One arm an action, as Kotlin has it.
fn phrase(
    a: &DuelAction,
    done: &[DuelAction],
    s: &DuelState,
    eyes: Eyes<'_>,
    named: &[i32],
) -> Result<Option<String>, Thrown> {
    let name = |uid: i32| card(s, uid, eyes, named.contains(&uid), false);
    let from = |uid: i32| {
        notation::coord_of(s, uid, eyes.seat, eyes.secret).unwrap_or_else(|| match s.place_of(uid) {
            Some(Place::Under(_)) => "under a card".to_string(),
            Some(p) => without(&place_words(&p, s, eyes), "the top of ").to_string(),
            None => "nowhere".to_string(),
        })
    };
    let at = |uid: i32| format!("{} ({})", name(uid), from(uid));
    let mine = |seat: i32| seat == eyes.seat;
    Ok(Some(match a {
        DuelAction::Move(a) => {
            format!("{} {} from {} to {}", move_verb(a), name(a.uid), from(a.uid), place_words(&a.to, s, eyes))
        }
        DuelAction::Draw(a) if !mine(a.seat) => format!("They draw {}", a.n),
        DuelAction::Draw(a) if a.n == 1 => "Draw".to_string(),
        DuelAction::Draw(a) => format!("Draw {}", a.n),
        DuelAction::Shuffle(a) => format!("Shuffle the {}", pile(a.pile)),
        // Chance, said as chance: which cards is decided only as it is made.
        DuelAction::Pick(a) => {
            let end = match a.to.kind {
                PileKind::Gy => "to the GY",
                PileKind::Banished if a.pos.is_some_and(|p| !p.face_up()) => "banished face-down",
                PileKind::Banished => "banished",
                PileKind::Deck if a.to.at == Some(Place::BOTTOM) => "to the bottom of the Deck",
                PileKind::Deck => "to the top of the Deck",
                PileKind::Hand => "to the hand",
                PileKind::Extra => "to the Extra Deck",
            };
            if a.among.is_empty() {
                let src = a.from.map_or_else(
                    || "nowhere".to_string(),
                    |p| format!("{} {}", if mine(p.seat) { "your" } else { "their" }, pile(p.kind)),
                );
                format!("{} at random from {src} {end}", plural(a.n, "card"))
            } else {
                format!("{} {end} in a random order", joined(&a.among, ", ", |u| name(*u)))
            }
        }
        DuelAction::Position(a) => {
            let coord = notation::coord_of(s, a.uid, eyes.seat, eyes.secret);
            let coord = coord.as_deref().unwrap_or("null");
            let zone = matches!(s.place_of(a.uid),
                Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz));
            let up = s.card(a.uid).map(|c| c.face_up());
            let who = name(a.uid);
            match (up, a.pos) {
                (Some(false), CardPosition::FaceUpAtk) if zone => format!("Flip Summon {who} in {coord}"),
                (Some(up), pos) if up != pos.face_up() => {
                    if pos.face_up() {
                        format!("Turn {who} in {coord} face-up")
                    } else {
                        format!("Set {who} in {coord} face-down")
                    }
                }
                (_, CardPosition::FaceUpDef | CardPosition::FaceDownDef) => {
                    format!("Change {who} in {coord} to Defense Position")
                }
                _ => format!("Change {who} in {coord} to Attack Position"),
            }
        }
        DuelAction::Counter(a) if a.delta > 0 => format!("Put {} on {}", plural(a.delta, "counter"), at(a.uid)),
        DuelAction::Counter(a) => {
            format!("Remove {} from {}", plural(a.delta.wrapping_neg(), "counter"), at(a.uid))
        }
        DuelAction::Token(a) => format!("{} to {}", a.name, place_words(&Place::Zone(a.to), s, eyes)),
        DuelAction::Lp(a) => {
            let now = s.seat(a.seat)?.lp;
            let next = a.set.unwrap_or(now.wrapping_add(a.delta)).max(0);
            let change = match a.set {
                Some(n) => format!("={n}"),
                None if a.delta >= 0 => format!("+{}", a.delta),
                None => format!("\u{2212}{}", a.delta.wrapping_neg()),
            };
            format!("{} LP {change} ({now} \u{2192} {next})", if mine(a.seat) { "Your" } else { "Their" })
        }
        DuelAction::Phase(a) => format!("{} Phase", a.phase.label()),
        DuelAction::EndTurn => "End the turn".to_string(),
        DuelAction::Propose(a) if a.end => "Ask to end the turn".to_string(),
        DuelAction::Propose(a) => {
            a.phase.map_or_else(|| "Ask for another phase".into(), |p| format!("Ask for the {} Phase", p.label()))
        }
        DuelAction::Decline(_) => "Not yet".to_string(),
        DuelAction::Lock(a) => format!("Lock: {}", a.text),
        DuelAction::Unlock(a) => format!("Unlock {}", a.id),
        DuelAction::ChainAdd(a) => {
            let n = s.chain.len() + 1;
            // "Activate A … to S3" already said which card: the link only adds its number.
            let said = done.iter().any(|d| match d {
                DuelAction::Move(m) => Some(m.uid) == a.uid,
                DuelAction::Position(p) => Some(p.uid) == a.uid,
                _ => false,
            });
            let what = match a.uid {
                _ if said => String::new(),
                Some(uid) => format!(": {}", at(uid)),
                None if kotlin::is_blank(&a.note) => ": an effect".to_string(),
                None => format!(": {}", a.note.as_str()),
            };
            format!("Chain Link {n}{what}")
        }
        DuelAction::ChainResolve => format!("Resolve Chain Link {}", s.chain.len()),
        DuelAction::ChainClear => "Clear the chain".to_string(),
        DuelAction::Negate(a) => {
            let link = usize::try_from(a.link.wrapping_sub(1)).ok().and_then(|i| s.chain.get(i));
            let what = link.and_then(|l| l.uid).map(|u| format!(": {}", at(u))).unwrap_or_default();
            format!("Negate Chain Link {}{what}", a.link)
        }
        DuelAction::Keep(a) => format!("keep {} on the field", name(a.uid)),
        DuelAction::Attack(a) => match a.target {
            Some(target) => format!("Attack {} with {}", at(target), at(a.attacker)),
            None => format!("Attack directly with {}", at(a.attacker)),
        },
        DuelAction::Target(a) => {
            let to = joined(&a.to, ", ", |u| at(*u));
            match a.from {
                _ if !a.on => format!("Take the arrow off {to}"),
                Some(from) => format!("Target {to} with {}", at(from)),
                None => format!("Target {to}"),
            }
        }
        DuelAction::Reveal(a) => {
            // A search's reveal goes with its move.
            let searched = |d: &DuelAction| matches!(d, DuelAction::Move(m) if m.how.as_deref() == Some("search") && a.uids.contains(&m.uid));
            if done.iter().any(searched) {
                "shown to both players".to_string()
            } else {
                format!("Reveal {}", joined(&a.uids, ", ", |u| at(*u)))
            }
        }
        DuelAction::Coin(_) => "Flip a coin".to_string(),
        DuelAction::Dice(_) => "Roll a die".to_string(),
        DuelAction::Stow(a) => match a.coin {
            None => "Put the die and the coin back",
            Some(true) => "Put the coin back",
            Some(false) => "Put the die back",
        }
        .to_string(),
        DuelAction::OpeningRoll(_) => "Throw your dice for who goes first".to_string(),
        DuelAction::GoFirst(a) => if a.first { "Go first" } else { "Go second" }.to_string(),
        DuelAction::Chat(a) => format!("Say \u{201c}{}\u{201d}", a.text),
        DuelAction::Ping(_) => "Ping".to_string(),
        DuelAction::Thinking(a) => if a.on { "Thinking" } else { "Ready" }.to_string(),
        DuelAction::Answer(a) => if a.respond { "Respond" } else { "No response" }.to_string(),
        DuelAction::Note(a) => format!("Note: {}", a.text),
        DuelAction::Concede(_) => "Concede".to_string(),
        DuelAction::Unknown(_) => return Ok(None),
    }))
}
