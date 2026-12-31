//! The Lounge's lobby (`LoungeLobby.kt`, `SidingStrip.kt`): who is here, every room with its two seats and its watchers, and,
//! in a room, sitting, standing, swapping, getting ready with a deck, siding between a match's games, and the duel ending.
//! The same in a friend's browser and in the app's own window; the host also keeps a room's watchers to the public table,
//! lets Ai into it, closes it and sends people away. Ai sits down with a deck of whoever asks it to, where it is let in.

use neue_core::duel::lounge::lounge_match;
use neue_core::duel::lounge::lounge_wire::{
    AiSeat, Close, Create, DeckInfo, Enter, Kick, LoungeWire, Ready, RoomSet, Say, Side, Siding, Sit, Swap,
};
use neue_core::duel::lounge::rooms::{self, EMPTY, Lounge, Member, Room, SEEN, Seat};
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;

use super::client::Client;
use crate::desk::Input;
use crate::faces::Slot;
use crate::pages::duel::online;
use crate::parts::{self, Writing, Wrote, written};
use crate::shell::{App, Field};

const ALL: &str = "lounge:";
const PUT_AWAY: &str = "lounge:ok";
const DECKS: &str = "lounge:decks";
const TABLE: &str = "lounge:table";
const GO: &str = "lounge:go:";
const TAKE: &str = "lounge:take:";
const NAME: &str = "lounge:name";
const MAKE: &str = "lounge:make";
const BACK: &str = "lounge:back";
const LEAVE: &str = "lounge:leave";
const STAY: &str = "lounge:stay";
const BEST: &str = "lounge:best:";
const SIT: &str = "lounge:sit:";
const STAND: &str = "lounge:stand";
const READY: &str = "lounge:ready:";
const SWAP: &str = "lounge:swap";
const WAITS: &str = "lounge:waits:";
const SWAP_NO: &str = "lounge:swap:no";
const SWAP_YES: &str = "lounge:swap:yes";
const END: &str = "lounge:end";
const AI: &str = "lounge:ai:";
const AI_SITS: &str = "lounge:ai-sits:";
const AI_PLAYS: &str = "lounge:ai-plays:";
const AI_STANDS: &str = "lounge:ai-stands:";
const HARD: &str = "lounge:hard:";
const PUBLIC: &str = "lounge:public:";
const LEGAL: &str = "lounge:legal:";
const CLOSE: &str = "lounge:close";
const LINE: &str = "lounge:line";
const SAY: &str = "lounge:say";
const KICK: &str = "lounge:kick:";
const PILE: &str = "lounge:pile:";
const FIRST: &str = "lounge:first:";
const AS_IT_CAME: &str = "lounge:side:undo";
const SIDED: &str = "lounge:side:done";

/// How hard Ai may think in a room, as the host chooses it (`LoungeRules.STRENGTHS`).
const STRENGTHS: [(&str, &str); 3] = [(rooms::FAST, "Fast"), (rooms::STRONG, "Strong"), (rooms::MAX, "Max")];

/// A card to side, in dp.
const CARD: (f32, f32) = (44.0, 64.0);
/// How wide a seat's number stands.
const SEAT: f32 = 56.0;
/// The longest name of a room, and line to say.
const NAME_MOST: usize = 30;
const LINE_MOST: usize = 500;
/// `CHAT_SHOWN`: how many of the lines said are shown.
const SHOWN: usize = 12;
/// A deck's three parts, as their piles are called.
const PILES: [&str; 3] = ["Main deck", "Extra deck", "Side deck"];

/// What a press in the lobby asks of whoever shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Went {
    /// It was the lobby's own.
    Done,
    /// The room's table is asked for.
    Table,
    /// The member's decks are.
    Decks,
    /// How much of the other player's moves waits is, by its place among them.
    Waits(usize),
    /// It was none of the lobby's.
    Elsewhere,
}

/// A deck being sided: what it is of, and its three piles as they stand.
#[derive(Clone)]
struct Sides {
    of: Siding,
    piles: [Vec<CardId>; 3],
    first: bool,
}

impl Sides {
    fn of(siding: &Siding) -> Self {
        let cards = |codes: &[i32]| codes.iter().map(|code| CardId(*code)).collect();
        let piles = [cards(&siding.main), cards(&siding.extra), cards(&siding.side)];
        Sides { of: siding.clone(), piles, first: true }
    }

    fn deck(&self) -> Deck {
        let [main, extra, side] = self.piles.clone();
        Deck { main, extra, side }
    }

    /// Why it cannot be played so.
    fn problem(&self, app: &App) -> Option<String> {
        let extra = |id: CardId| app.builder.cards.by_id(id).map(neue_core::model::card::Card::is_extra_deck);
        lounge_match::check(&Sides::of(&self.of).deck(), &self.deck(), &extra)
    }

    /// How many cards went out, for as many that came in.
    fn out(&self) -> usize {
        let played = |s: &Sides| [s.piles[0].clone(), s.piles[1].clone()].concat();
        let (was, mut now) = (played(&Sides::of(&self.of)), played(self));
        was.iter().filter(|id| now.iter().position(|n| n == *id).map(|at| now.swap_remove(at)).is_none()).count()
    }

    /// The card at a place of a pile, moved: out of the deck played, or into it.
    fn moves(&mut self, app: &App, pile: usize, at: usize) {
        if self.piles.get(pile).is_none_or(|cards| at >= cards.len()) {
            return;
        }
        let id = self.piles[pile].remove(at);
        let extra = app.builder.cards.by_id(id).is_some_and(neue_core::model::card::Card::is_extra_deck);
        let to = if pile < 2 { 2 } else { usize::from(extra) };
        self.piles[to].push(id);
    }
}

/// The lobby as somebody uses it: what they are writing, and the deck they are siding.
#[derive(Default)]
pub struct Lobby {
    writing: Option<Writing>,
    name: String,
    line: String,
    sides: Option<Sides>,
    /// The room and the seat of it Ai is being sat down at, while its deck is chosen.
    ai_at: Option<(String, usize)>,
}

fn quiet(kit: &Kit, words: &str) -> Node {
    kit.words(words, false, true)
}

fn plain() -> ActionStyle {
    ActionStyle::default()
}

fn primary() -> ActionStyle {
    ActionStyle { primary: true, ..ActionStyle::default() }
}

/// An action called `name`, which cannot be pressed for a reason, when there is one.
fn does(kit: &Kit, name: impl Into<String>, words: &str, style: ActionStyle, off: Option<&str>) -> Node {
    let style = ActionStyle { disabled: off.is_some(), ..style };
    kit.action(words, style).pressing(Press::new(name).unless(off.is_some(), off))
}

/// A line of a list, `pad` dp over it and under: what it is of, and its presses at its end.
fn row(kit: &Kit, pad: f32, parts: Vec<Node>) -> Node {
    let pad = kit.px(pad);
    line(kit, 12.0, parts).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, pad, 0, pad)])
}

/// A line by itself, `gap` dp between its parts.
fn line(kit: &Kit, gap: f32, parts: Vec<Node>) -> Node {
    Node::row(kit.px(gap), Bias::CENTER, parts).with(Modifier::FillMaxWidth)
}

fn section(parts: Vec<Node>) -> Node {
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// One of several words, each called `prefix` and its place.
fn choice(kit: &Kit, prefix: &str, words: &[String], chosen: usize) -> Node {
    let one = |(i, word): (usize, &String)| {
        kit.chosen_word(word, i == chosen, i == chosen).pressing(Press::new(format!("{prefix}{i}")))
    };
    kit.across(0, words.iter().enumerate().map(one).collect())
}

fn seat_name<'a>(lounge: &'a Lounge, seat: &'a Seat) -> &'a str {
    match &seat.member {
        _ if seat.ai => "Ai",
        Some(id) => lounge.member(id).map_or("Someone", |m| m.nick.as_str()),
        None => "Empty",
    }
}

/// `LegalMark`: legal or not under the host's rules, its problems in the tip; none where nothing is checked.
pub(crate) fn legal_mark(kit: &Kit, deck: &DeckInfo, rules: &str) -> Option<Node> {
    if rules.is_empty() {
        return None;
    }
    let words = if deck.legal {
        format!("Legal in {rules}")
    } else {
        format!("Not legal in {rules}: {}", deck.issues.join("; "))
    };
    let said = kit.label(if deck.legal { "Legal" } else { "Not legal" }, deck.legal);
    Some(said.outside(vec![Modifier::Describes(words)]))
}

fn best_of(n: i32) -> String {
    if n == 1 { "One game".into() } else { format!("Best of {n}") }
}

impl Lobby {
    /// The lobby, or the room the member is in. `decks`: whether there is a page of their decks to go to.
    pub fn body(&self, kit: &Kit, app: &App, client: &Client, decks: bool) -> Node {
        let lounge = &client.lounge;
        let here = lounge.members.iter().filter(|m| m.online).count();
        let mut head = vec![
            kit.label("The Lounge", false),
            kit.label(&format!("{here} here"), true),
            Node::space().weighted(1.0, true),
        ];
        let goes = ActionStyle { goes: true, ..plain() };
        head.extend(decks.then(|| does(kit, DECKS, "Your decks", goes, None)));
        let mut parts = vec![line(kit, 12.0, head)];
        if let Some(why) = &client.problem {
            let words = kit.words(why, true, false).weighted(1.0, true);
            parts.push(line(kit, 0.0, vec![words, does(kit, PUT_AWAY, "OK", plain(), None)]));
        }
        let me = client.member();
        match (client.room(), me) {
            (Some(room), Some(me)) => parts.push(self.room(kit, app, client, room, me)),
            _ => parts.push(self.rooms(kit, client, me)),
        }
        parts.extend(me.map(|_| self.chat(kit, client)));
        parts.push(people(kit, lounge, me));
        Node::column(kit.px(24.0), Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    fn rooms(&self, kit: &Kit, client: &Client, me: Option<&Member>) -> Node {
        let lounge = &client.lounge;
        let mut parts = vec![kit.label("Rooms", false)];
        if lounge.rooms.is_empty() {
            parts.push(quiet(kit, "No rooms yet. Make one, and the others can sit down or watch."));
        }
        for (i, r) in lounge.rooms.iter().enumerate() {
            let mut named = vec![kit.words(&r.name, true, false)];
            named.extend(r.playing.then(|| kit.label("Dueling", false)));
            named.extend(r.siding().then(|| kit.label("Siding", false)));
            named.extend((r.best_of > 1).then(|| kit.label(&best_of(r.best_of), true)));
            named.extend(r.legal_only.then(|| kit.label("Legal decks", true)));
            named.extend((r.ai && lounge.ai_off.is_none()).then(|| kit.label("Ai", true)));
            let seats: Vec<&str> = r.seats.iter().map(|s| seat_name(lounge, s)).collect();
            let watching = |m: &&Member| m.room.as_ref() == Some(&r.id) && r.seated(&m.id).is_none();
            let watching = match lounge.members.iter().filter(watching).count() {
                0 => String::new(),
                n => format!(" \u{b7} {n} watching"),
            };
            let line = quiet(kit, &format!("{}{watching}", seats.join("  v  ")));
            let gap = kit.px(8.0);
            let mut said = vec![Node::flow(gap, Along::Start, 0, named), line];
            // Said before anyone goes in: going in is seeing both hands.
            let open = me.is_some_and(|me| r.open(&me.id).is_some());
            said.extend(open.then(|| quiet(kit, EMPTY)));
            let words = if r.seats.iter().any(Seat::empty) && !r.playing { "Go in" } else { "Watch" };
            let goes = ActionStyle { goes: true, ..plain() };
            let mut one = vec![Node::column(0, Bias::START, said).weighted(1.0, true)];
            one.extend(open.then(|| does(kit, format!("{TAKE}{i}"), "Take the seat", plain(), None)));
            one.push(does(kit, format!("{GO}{i}"), words, goes, None));
            parts.push(row(kit, 6.0, one));
        }
        if me.is_some() {
            let none = kotlin::is_blank(&self.name);
            let make = does(kit, MAKE, "Make a room", primary(), none.then_some("Name the room first"));
            parts.push(line(kit, 8.0, vec![self.field(kit, NAME, &self.name, "A room's name", 280.0), make]));
        }
        section(parts)
    }

    fn field(&self, kit: &Kit, name: &str, kept: &str, empty: &str, most: f32) -> Node {
        let (said, caret) = written(self.writing.as_ref(), name, kept);
        kit.dense_typed(said, empty, caret)
            .pressing(Press::field(name))
            .outside(vec![Modifier::WidthIn(0, kit.px(most)), Modifier::FillMaxWidth])
            .named(name)
            .weighted(1.0, false)
    }

    fn room(&self, kit: &Kit, app: &App, client: &Client, room: &Room, me: &Member) -> Node {
        let lounge = &client.lounge;
        let mine = room.seated(&me.id);
        let mut head = vec![
            kit.glyph("\u{2190}", false, false).pressing(Press::labelled(BACK, "Back to the lobby")),
            kit.words(&room.name, true, false).weighted(1.0, true),
        ];
        if room.playing {
            let words = if mine.is_some() { "To the table" } else { "Watch the duel" };
            head.push(does(kit, TABLE, words, ActionStyle { goes: true, ..primary() }, None));
        }
        let mut parts = vec![line(kit, 12.0, head)];
        if let Some(words) = client.asks_first().filter(|_| client.leaving) {
            // The answer that keeps the duel last.
            let presses =
                vec![does(kit, LEAVE, "Leave the duel", plain(), None), does(kit, STAY, "Stay", primary(), None)];
            let presses = kit.across(0, presses).outside(vec![kit.flush_start()]);
            parts.push(section(vec![kit.words(words, true, false), presses]));
        }
        parts.push(match_row(kit, client, room, me));
        parts.push(ai_row(kit, lounge, room, me));
        for (i, seat) in room.seats.iter().enumerate() {
            let off = room.barred(&me.id).then_some(SEEN);
            parts.push(seat_row(kit, lounge, room, (i, seat), mine, off));
            let chosen = self.ai_at.as_ref().is_some_and(|(of, at)| *of == room.id && *at == i);
            if chosen && seat.empty() && !room.playing {
                parts.push(ai_decks(kit, client));
            }
        }
        parts.extend(swap_row(kit, lounge, room, me, mine));
        match (mine, client.siding.as_ref().filter(|s| s.room == room.id && room.siding())) {
            (Some(_), Some(siding)) => parts.push(self.siding(kit, app, siding)),
            _ if room.siding() => parts.push(quiet(kit, &siding_words(lounge, room))),
            (Some(mine), None) if !room.playing => {
                parts.push(ready_rows(kit, client, &room.seats[mine], room.legal_only));
            }
            _ => {}
        }
        // Theirs alone, and kept for the next duel: nobody else is told how much waits for them.
        if mine.is_some() {
            let waits = online::waits_in_a_room(kit, app, WAITS);
            parts.push(Node::column(0, Bias::START, vec![kit.label("When the other player moves", false), waits]));
        }
        if (room.playing || room.siding()) && (mine.is_some() || me.host) {
            let of_match = room.siding() || room.score.as_ref().is_some_and(|m| m.best_of > 1 && !m.over());
            let mut presses = Vec::new();
            if mine.is_some() && room.playing {
                presses.push(does(kit, SWAP, "Ask to swap seats", plain(), None));
            }
            let words = if of_match { "End the match" } else { "End the duel" };
            presses.push(does(kit, END, words, plain(), None));
            parts.push(kit.across(0, presses).outside(vec![kit.flush_start()]));
        }
        let watching = |m: &&Member| m.room.as_ref() == Some(&room.id) && room.seated(&m.id).is_none();
        let watching: Vec<&str> = lounge.members.iter().filter(watching).map(|m| m.nick.as_str()).collect();
        let watching = if watching.is_empty() { "no one".to_string() } else { watching.join(", ") };
        parts.push(quiet(kit, &format!("Watching: {watching}")));
        parts.extend(me.host.then(|| hosts(kit, client, room)));
        Node::column(kit.px(12.0), Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    fn sided(&self, siding: &Siding) -> Sides {
        self.sides.clone().filter(|sides| sides.of == *siding).unwrap_or_else(|| Sides::of(siding))
    }

    /// `SidingStrip`: the player's deck as it was registered or last sided, a card pressed going out of it or coming in.
    fn siding(&self, kit: &Kit, app: &App, siding: &Siding) -> Node {
        let sides = self.sided(siding);
        let (out, problem) = (sides.out(), sides.problem(app));
        let counted = if out == 0 { "No changes".to_string() } else { format!("{out} out \u{b7} {out} in") };
        let undo = (sides.deck() == Sides::of(siding).deck()).then_some("Nothing is sided yet");
        let mut parts = vec![
            line(
                kit,
                12.0,
                vec![
                    kit.label(&format!("Side for game {}", siding.game), false),
                    kit.label(&counted, true),
                    Node::space().weighted(1.0, true),
                    does(kit, AS_IT_CAME, "As it came", plain(), undo),
                ],
            ),
            quiet(
                kit,
                &format!(
                    "{} a card in the Main or Extra Deck to side it out, and one in the Side Deck to bring it in.",
                    if app.builder.form.touch() { "Tap" } else { "Click" }
                ),
            ),
        ];
        for (i, title) in PILES.iter().enumerate() {
            let cards = &sides.piles[i];
            if i == 1 && cards.is_empty() && siding.extra.is_empty() {
                continue;
            }
            let head = vec![kit.label(title, false), kit.label(&cards.len().to_string(), true)];
            let caption = if i == 2 { "Bring in" } else { "Side out" };
            let card = |(at, id): (usize, &CardId)| {
                let face = match app.builder.cards.by_id(*id) {
                    Some(card) => parts::small(kit, app, Slot::Side(id.0), card, CARD),
                    None => Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.label(&format!("#{}", id.0), true)]),
                };
                let press = Press::new(format!("{PILE}{i}:{at}")).caption(caption);
                let sized = [Modifier::Width(kit.px(CARD.0)), Modifier::Height(kit.px(CARD.1))];
                face.outside(sized.into_iter().chain([Modifier::Press(press)]).collect())
            };
            let gap = kit.px(4.0);
            let cards = Node::flow(gap, Along::Start, gap, cards.iter().enumerate().map(card).collect());
            let title = Node::row(kit.px(8.0), Bias::CENTER, head);
            parts.push(Node::column(kit.px(8.0), Bias::START, vec![title, cards]));
        }
        if siding.choose {
            let ways = choice(kit, FIRST, &["Go first".into(), "Go second".into()], usize::from(!sides.first));
            parts.push(line(kit, 12.0, vec![kit.words("You lost the last game: you choose", false, false), ways]));
        }
        let words = format!("Ready for game {}", siding.game);
        let mut last = vec![does(kit, SIDED, &words, primary(), problem.as_deref())];
        last.extend(problem.as_deref().map(|why| kit.words(why, true, false).weighted(1.0, false)));
        parts.push(line(kit, 12.0, last));
        Node::column(kit.px(12.0), Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    fn chat(&self, kit: &Kit, client: &Client) -> Node {
        let title = client.room().map_or("Said in the lobby".to_string(), |room| format!("Said in {}", room.name));
        let mut parts = vec![kit.label(&title, false)];
        if client.said.is_empty() {
            parts.push(quiet(kit, "Nothing yet."));
        }
        for said in client.said.iter().skip(client.said.len().saturating_sub(SHOWN)) {
            // Whoever said it in a label, quiet for the others, as the log's other seat is.
            let who = kit.label(&said.nick, Some(&said.from) != client.me.as_ref());
            let words = kit.words(&said.text, false, false).weighted(1.0, true);
            parts.push(Node::row(kit.px(8.0), Bias::CENTER, vec![who, words]).with(Modifier::FillMaxWidth));
        }
        let none = kotlin::is_blank(&self.line).then_some("Nothing to say yet");
        let field = self.field(kit, LINE, &self.line, "Say something", 420.0);
        parts.push(line(kit, 8.0, vec![field, does(kit, SAY, "Say", plain(), none)]));
        section(parts)
    }
}

fn wide(kit: &Kit, node: Node) -> Node {
    node.outside(vec![Modifier::Width(kit.px(SEAT))])
}

/// `MatchRow`: one game or the best of three, which the room's maker or the host chooses between matches, and the score.
fn match_row(kit: &Kit, client: &Client, room: &Room, me: &Member) -> Node {
    let names: Vec<String> = room.seats.iter().map(|s| seat_name(&client.lounge, s).to_string()).collect();
    let mut parts = Vec::new();
    if (me.host || room.by == me.id) && !room.playing && !room.siding() {
        let now = lounge_match::BEST_OF.iter().position(|n| *n == room.best_of).unwrap_or(0);
        parts.push(choice(kit, BEST, &lounge_match::BEST_OF.map(best_of), now).outside(vec![kit.flush_start()]));
    } else {
        parts.push(kit.label(&best_of(room.best_of), true));
    }
    let score = room.score.as_ref().filter(|m| m.games > 0 || m.best_of > 1);
    parts.extend(score.map(|m| kit.words(&lounge_match::words(m, &names), false, false)));
    if room.legal_only {
        let theirs = format!("{}'s rules", client.lounge.host());
        let rules = if client.rules.is_empty() { &theirs } else { &client.rules };
        parts.push(quiet(kit, &format!("Only decks legal in {rules}")));
    }
    Node::flow(kit.px(12.0), Along::Start, 0, parts)
}

/// `off`: why this member may not sit down here, when they may not.
fn seat_row(
    kit: &Kit,
    lounge: &Lounge,
    room: &Room,
    (i, seat): (usize, &Seat),
    mine: Option<usize>,
    off: Option<&str>,
) -> Node {
    let game = room.score.as_ref().map_or(1, lounge_match::MatchScore::game);
    let sided = room.score.as_ref().and_then(|m| m.sided.get(i).copied()).unwrap_or(false);
    let state = if seat.held_until.is_some() {
        Some("Away: the seat waits for them".to_string())
    } else if room.siding() {
        Some(if sided { format!("Ready for game {game}") } else { format!("Siding for game {game}") })
    } else if seat.ai {
        Some(format!("Ai, on {}'s connection \u{b7} plays {}", lounge.host(), seat.deck_name))
    } else if seat.ready {
        Some(format!("Ready with {}", seat.deck_name))
    } else {
        (seat.member.is_some() && !room.playing).then(|| "Choosing a deck".to_string())
    };
    let mut said = vec![kit.words(seat_name(lounge, seat), mine == Some(i), false)];
    said.extend(state.map(|state| quiet(kit, &state)));
    // The seat says why it is not theirs, before it is pressed and after.
    said.extend(off.filter(|_| seat.empty() && mine.is_none()).map(|why| quiet(kit, why)));
    let mut parts = vec![
        wide(kit, kit.label(&format!("Seat {}", i + 1), true)),
        Node::column(0, Bias::START, said).weighted(1.0, true),
    ];
    let name = format!("{SIT}{i}");
    parts.extend(match mine {
        Some(at) if at == i => (!room.playing && !room.siding()).then(|| does(kit, STAND, "Stand", plain(), None)),
        None if seat.empty() => {
            Some(does(kit, name, if room.playing { "Take the seat" } else { "Sit" }, primary(), off))
        }
        Some(_) if seat.empty() && !room.playing => Some(does(kit, name, "Move here", plain(), None)),
        _ if seat.ai && !room.playing => Some(does(kit, format!("{AI_STANDS}{i}"), "Stand Ai up", plain(), None)),
        _ => None,
    });
    // Ai across the table, or at both seats for the room to watch: where it is let in.
    if seat.empty() && room.ai && !room.playing {
        let opens = ActionStyle { opens: true, ..plain() };
        parts.push(does(kit, format!("{AI_SITS}{i}"), "Ai sits here", opens, lounge.ai_off.as_deref()));
    }
    row(kit, 6.0, parts)
}

/// `AiDeckRow`: the deck Ai plays, chosen from the member's own: it sits down with it, ready.
fn ai_decks(kit: &Kit, client: &Client) -> Node {
    let mut parts = vec![kit.label("The deck Ai plays", false)];
    if client.decks.is_empty() {
        parts.push(quiet(kit, "No decks here yet: bring one in Your decks, and Ai can play it."));
    }
    for (i, d) in client.decks.iter().enumerate() {
        let none = (d.main == 0).then_some("An empty Main Deck");
        let one = vec![
            kit.words(&d.name, false, false).weighted(1.0, true),
            kit.label(&format!("{} \u{b7} {} \u{b7} {}", d.main, d.extra, d.side), true),
            does(kit, format!("{AI_PLAYS}{i}"), "Ai plays this", plain(), none),
        ];
        parts.push(line(kit, 12.0, one));
    }
    section(parts).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(kit.px(SEAT + 12.0), 0, 0, 0)])
}

/// `AiRow`: Ai in a room, said where everyone looks: whether it is here, how to use it, and why not when it cannot be; and the
/// host's switch for it.
fn ai_row(kit: &Kit, lounge: &Lounge, room: &Room, me: &Member) -> Node {
    let words = match &lounge.ai_off {
        _ if !room.ai && me.host => {
            "Let Ai into this room: anyone here can then sit it across from them, or ask it things in the duel's log. It runs on \
             your connection, within today's budget."
                .to_string()
        }
        _ if !room.ai => format!("Ai is not in this room. {} can let it in.", rooms::beginning(lounge.host())),
        Some(why) => format!("Ai is allowed here, but cannot play now: {why}."),
        None => "Ai is here. Ask it anything in the duel's log (to everyone, or just you from a seat), or press Ai sits here on \
                 an empty seat to play against it."
            .to_string(),
    };
    let words = kit.words(&words, false, !room.ai || lounge.ai_off.is_some()).weighted(1.0, true);
    let mut parts = vec![wide(kit, kit.label("Ai", true)), words];
    if me.host {
        let ways = choice(kit, AI, &["On".into(), "Off".into()], usize::from(!room.ai));
        parts.push(ways.outside(vec![Modifier::Describes("Ai in this room".into())]));
    }
    line(kit, 12.0, parts)
}

fn swap_row(kit: &Kit, lounge: &Lounge, room: &Room, me: &Member, mine: Option<usize>) -> Option<Node> {
    let asker = room.swap_ask.as_ref()?;
    let nick = |id: &str, or: &str| lounge.member(id).map_or(or.to_string(), |m| m.nick.clone());
    if *asker == me.id {
        let other = room.seats.iter().filter_map(|s| s.member.as_ref()).find(|id| **id != me.id);
        let them = other.map_or("them".to_string(), |id| nick(id, "them"));
        return Some(quiet(kit, &format!("Asked {them} to swap seats\u{2026}")));
    }
    mine?;
    let words = kit.words(&format!("{} asks to swap seats", nick(asker, "Someone")), true, false).weighted(1.0, true);
    let no = does(kit, SWAP_NO, "No", plain(), None);
    Some(line(kit, 0.0, vec![words, no, does(kit, SWAP_YES, "Swap", primary(), None)]))
}

fn siding_words(lounge: &Lounge, room: &Room) -> String {
    let score = room.score.as_ref();
    let one = |(i, seat): (usize, &Seat)| {
        let sided = score.and_then(|m| m.sided.get(i).copied()).unwrap_or(false);
        format!("{} {}", seat_name(lounge, seat), if sided { "is ready" } else { "is siding" })
    };
    let all: Vec<String> = room.seats.iter().enumerate().map(one).collect();
    format!("Siding for game {}. {}.", score.map_or(1, lounge_match::MatchScore::game), all.join(", "))
}

/// `ReadyRow`: one of the member's own decks, each said to be legal or not.
fn ready_rows(kit: &Kit, client: &Client, seat: &Seat, legal_only: bool) -> Node {
    let head = if seat.ready {
        format!("Ready with {}. Choose again to change.", seat.deck_name)
    } else {
        "Choose your deck".to_string()
    };
    let mut parts = vec![kit.label(&head, false)];
    if client.decks.is_empty() {
        parts.push(quiet(kit, "No decks here yet: bring one in Your decks."));
    }
    for (i, d) in client.decks.iter().enumerate() {
        let chosen = seat.ready && seat.deck.as_ref() == Some(&d.id);
        let mut said = vec![kit.words(&d.name, chosen, false)];
        said.extend(d.issues.first().map(|issue| quiet(kit, issue)));
        let mut one = vec![Node::column(0, Bias::START, said).weighted(1.0, true)];
        one.extend(legal_mark(kit, d, &client.rules));
        one.push(kit.label(&format!("{} \u{b7} {} \u{b7} {}", d.main, d.extra, d.side), true));
        let off = if d.main == 0 {
            Some("An empty Main Deck")
        } else {
            (!d.legal && legal_only).then_some("This room takes only legal decks")
        };
        let words = if chosen { "Ready" } else { "Use" };
        one.push(does(kit, format!("{READY}{i}"), words, ActionStyle { primary: chosen, ..plain() }, off));
        parts.push(row(kit, 4.0, one));
    }
    section(parts)
}

/// `HostRoom`: the host's settings for a room.
fn hosts(kit: &Kit, client: &Client, room: &Room) -> Node {
    let rules = if client.rules.is_empty() { "your builder's rules" } else { &client.rules };
    let switch = |words: &str, called: &str, name: &str, on: bool| {
        let ways = choice(kit, name, &["On".into(), "Off".into()], usize::from(!on));
        let ways = ways.outside(vec![Modifier::Describes(called.into())]);
        line(kit, 12.0, vec![kit.words(words, false, false).weighted(1.0, true), ways])
    };
    let mut parts = vec![kit.label("Your settings for this room", false)];
    if room.ai {
        let words = "How hard Ai thinks here: a stronger Ai is slower, and reads more of your budget";
        let now = STRENGTHS.iter().position(|(kept, _)| *kept == room.ai_strength).unwrap_or(1);
        let ways = choice(kit, HARD, &STRENGTHS.map(|(_, said)| said.to_string()), now);
        parts.push(line(kit, 12.0, vec![kit.words(words, false, false).weighted(1.0, true), ways]));
    }
    parts.extend([
        switch("Watchers see only what is face-up", "Watchers see only what is face-up", PUBLIC, room.public_only),
        switch(&format!("Only decks legal in {rules}"), "Only legal decks", LEGAL, room.legal_only),
        does(kit, CLOSE, "Close the room", plain(), None).outside(vec![kit.flush_start()]),
    ]);
    section(parts)
}

fn people(kit: &Kit, lounge: &Lounge, me: Option<&Member>) -> Node {
    let mut parts = vec![kit.label("Here", false)];
    for (i, m) in lounge.members.iter().enumerate() {
        let at = match lounge.room(m.room.as_deref()) {
            Some(room) if room.seated(&m.id).is_some() => format!("at {}", room.name),
            Some(room) => format!("watching {}", room.name),
            None => "in the lobby".to_string(),
        };
        let name = format!("{}{}", m.nick, if m.host { " (host)" } else { "" });
        let mut line = vec![kit.words(&name, false, !m.online), quiet(kit, &at).weighted(1.0, true)];
        if me.is_some_and(|me| me.host) && !m.host {
            line.push(does(kit, format!("{KICK}{i}"), "Send away", plain(), None));
        }
        parts.push(Node::row(kit.px(8.0), Bias::CENTER, line).with(Modifier::FillMaxWidth));
    }
    section(parts)
}

fn set(room: &Room) -> RoomSet {
    let room = room.id.clone();
    RoomSet { room, ai: None, public_only: None, best_of: None, legal_only: None, ai_strength: None }
}

/// Using it.
impl Lobby {
    /// Something in it was pressed, by its name.
    pub fn chose(&mut self, app: &App, client: &mut Client, name: &str) -> Went {
        if !name.starts_with(ALL) {
            return Went::Elsewhere;
        }
        self.writing = None;
        client.leaving = false;
        let at = |prefix: &str| name.strip_prefix(prefix).and_then(|i| i.parse::<usize>().ok());
        let room = client.room().cloned();
        let asked = match name {
            DECKS => return Went::Decks,
            TABLE => return Went::Table,
            PUT_AWAY => {
                client.problem = None;
                None
            }
            NAME | LINE => {
                let kept = if name == NAME { &self.name } else { &self.line };
                self.writing = Some(Writing::new(name, kept, false));
                None
            }
            MAKE => self.make(),
            SAY => self.say(),
            // A duel is left by a second press: it cannot be undone.
            BACK if client.asks_first().is_some() => {
                client.leaving = true;
                None
            }
            STAY => None,
            BACK | LEAVE => Some(LoungeWire::Enter(Enter { room: None })),
            STAND => Some(LoungeWire::Stand),
            SWAP => Some(LoungeWire::Swap(Swap { yes: None })),
            SWAP_NO => Some(LoungeWire::Swap(Swap { yes: Some(false) })),
            SWAP_YES => Some(LoungeWire::Swap(Swap { yes: Some(true) })),
            END => Some(LoungeWire::End),
            CLOSE => room.map(|room| LoungeWire::Close(Close { room: room.id })),
            AS_IT_CAME => {
                self.sides = None;
                None
            }
            SIDED => client.siding.as_ref().map(|siding| self.sides_out(siding)),
            _ => {
                if let Some(i) = at(WAITS) {
                    return Went::Waits(i);
                } else if let Some(i) = at(GO) {
                    client.lounge.rooms.get(i).map(|r| LoungeWire::Enter(Enter { room: Some(r.id.clone()) }))
                } else if let Some(i) = at(TAKE) {
                    let me = client.me.as_deref().unwrap_or_default();
                    let open = client.lounge.rooms.get(i).and_then(|r| Some((r.open(me)?, r.id.clone())));
                    open.map(|(seat, room)| {
                        LoungeWire::Sit(Sit { seat: i32::try_from(seat).unwrap_or(-1), room: Some(room) })
                    })
                } else if let Some(i) = at(SIT) {
                    Some(LoungeWire::Sit(Sit { seat: i32::try_from(i).unwrap_or(-1), room: None }))
                } else if let Some(i) = at(READY) {
                    client.decks.get(i).map(|d| LoungeWire::Ready(Ready { deck: d.id.clone() }))
                } else if let Some(i) = at(KICK) {
                    client.lounge.members.get(i).map(|m| LoungeWire::Kick(Kick { who: m.id.clone() }))
                } else if let (Some(i), Some(room)) = (at(AI), &room) {
                    Some(LoungeWire::RoomSet(RoomSet { ai: Some(i == 0), ..set(room) }))
                } else if let (Some(i), Some(room)) = (at(HARD), &room) {
                    let ai_strength = STRENGTHS.get(i).map(|(kept, _)| (*kept).to_string());
                    Some(LoungeWire::RoomSet(RoomSet { ai_strength, ..set(room) }))
                } else if let (Some(i), Some(room)) = (at(AI_SITS), &room) {
                    let there = (room.id.clone(), i);
                    self.ai_at = (self.ai_at.as_ref() != Some(&there)).then_some(there);
                    None
                } else if let Some(i) = at(AI_PLAYS) {
                    let (seat, deck) = (self.ai_at.take(), client.decks.get(i).map(|d| d.id.clone()));
                    let seat = seat.and_then(|(_, seat)| i32::try_from(seat).ok()).filter(|_| deck.is_some());
                    seat.map(|seat| LoungeWire::AiSeat(AiSeat { seat, on: true, deck }))
                } else if let Some(i) = at(AI_STANDS) {
                    let seat = i32::try_from(i).unwrap_or(-1);
                    Some(LoungeWire::AiSeat(AiSeat { seat, on: false, deck: None }))
                } else if let (Some(i), Some(room)) = (at(BEST), &room) {
                    let best_of = lounge_match::BEST_OF.get(i).copied();
                    Some(LoungeWire::RoomSet(RoomSet { best_of, ..set(room) }))
                } else if let (Some(i), Some(room)) = (at(PUBLIC), &room) {
                    Some(LoungeWire::RoomSet(RoomSet { public_only: Some(i == 0), ..set(room) }))
                } else if let (Some(i), Some(room)) = (at(LEGAL), &room) {
                    Some(LoungeWire::RoomSet(RoomSet { legal_only: Some(i == 0), ..set(room) }))
                } else {
                    self.sides_a_card(app, client, name);
                    None
                }
            }
        };
        if let Some(wire) = asked {
            client.ask(wire);
        }
        Went::Done
    }

    fn make(&mut self) -> Option<LoungeWire> {
        let name = std::mem::take(&mut self.name);
        (!kotlin::is_blank(&name)).then_some(LoungeWire::Create(Create { name }))
    }

    fn say(&mut self) -> Option<LoungeWire> {
        let text = kotlin::trim(&std::mem::take(&mut self.line)).to_string();
        (!text.is_empty()).then_some(LoungeWire::Say(Say { text }))
    }

    fn sides_out(&self, siding: &Siding) -> LoungeWire {
        let sides = self.sided(siding);
        let [main, extra, side] = sides.piles.map(|pile| pile.iter().map(|id| id.0).collect());
        LoungeWire::Side(Side { main, extra, side, first: siding.choose.then_some(sides.first) })
    }

    /// A card of the deck being sided, or who goes first.
    fn sides_a_card(&mut self, app: &App, client: &Client, name: &str) {
        let Some(siding) = &client.siding else { return };
        let mut sides = self.sided(siding);
        if let Some(way) = name.strip_prefix(FIRST) {
            sides.first = way == "0";
        } else if let Some((pile, at)) = name.strip_prefix(PILE).and_then(|rest| rest.split_once(':'))
            && let (Ok(pile), Ok(at)) = (pile.parse(), at.parse())
        {
            sides.moves(app, pile, at);
        } else {
            return;
        }
        self.sides = Some(sides);
    }

    /// The field being written, for the window's own keys and presses in it. Whether there is one.
    pub fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    /// Whether a field of it has the keys, and what it says.
    pub fn field_says(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    /// An input, while a field of it has the keys; Enter does what stands beside it. Whether it was the field's.
    pub fn takes(&mut self, client: &mut Client, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        let wrote = writing.takes(input);
        let (kept, most) = if writing.name == NAME { (&mut self.name, NAME_MOST) } else { (&mut self.line, LINE_MOST) };
        match wrote {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Changed => {
                *kept = writing.field.text().chars().take(most).collect();
                writing.kept(kept.clone());
            }
            Wrote::Done => {
                let name = writing.name.clone();
                let asked = if name == NAME { self.make() } else { self.say() };
                // Another line may be said at once; a room is made once.
                self.writing = (name == LINE).then(|| Writing::new(LINE, "", false));
                if let Some(wire) = asked {
                    client.ask(wire);
                }
            }
        }
        true
    }
}
