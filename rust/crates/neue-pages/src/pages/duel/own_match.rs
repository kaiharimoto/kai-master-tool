//! A match at one table (IMPROVEMENTS 105): where a duel of this screen's own ends, the next game, each deck sided first where the person
//! wants it, by the plan its Siding holds for the deck across. The rules are the ones of a table of two devices ([`NetMatch`]), with both
//! seats readied by one hand.
//!
//! - **What was brought** is found again as a game ends, not kept: the builder's deck, or the library's, of the very cards the seat was dealt.
//!   A deck that is neither any more is played on with, and has nothing to side.
//! - **The score lives as long as the app does.** One that starts again with an ended duel on its table counts that as the first.
//! - Prep has each game as it has any duel here, with its number in the match, as one of the deck that was brought (B1802).

use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::lounge::lounge_match::MatchScore;
use neue_core::duel::lounge::lounge_wire::Siding;
use neue_core::duel::net::duel_wire::Next;
use neue_core::duel::net::net_match::{Ended, NetMatch};
use neue_core::duel::net::net_replay;
use neue_core::duel::record::duel_results;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::siding::deck_siding::Turn;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_store::decks;

use super::chrome::action;
use super::duels::Duels;
use super::net_games::stands;
use super::net_siding::{self, Plan};
use super::replays::InItsPlace;
use crate::lounge::sides::{self, AS_IT_CAME, SIDED, Sides};
use crate::shell::{After, App, Dialog};

const NEXT: &str = "duel:match:next";
const SIDE: &str = "duel:match:side";
const FIRST: &str = "duel:match:first:";
const SEAT: &str = "duel:match:seat:";
/// A player takes the screen to side, and is done with it.
const TAKES: &str = "duel:match:takes";
const DONE: &str = "duel:match:done";

/// The match of the duel on the table.
pub struct OwnMatch {
    rules: NetMatch,
    /// Whose duel it is of, by its id.
    id: String,
    /// How the game on the table ended, once it has.
    end: Option<Ended>,
    seats: [Seat; 2],
    /// Whoever chooses goes second.
    second: bool,
}

/// One of its two decks.
#[derive(Default)]
struct Seat {
    brought: Deck,
    /// As it was last sided.
    sides: Option<Sides>,
    /// What its Siding holds for this matchup.
    plans: Vec<Plan>,
    laid: Laid,
}

/// Which of its plans a deck stands on.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Laid {
    /// None, or it was changed by hand since.
    #[default]
    No,
    /// The one for the turn it takes: another turn is another plan.
    ForItsTurn(usize),
    /// The one for the other turn, pressed on purpose.
    Chosen(usize),
}

impl Laid {
    fn at(self) -> Option<usize> {
        match self {
            Laid::No => None,
            Laid::ForItsTurn(at) | Laid::Chosen(at) => Some(at),
        }
    }
}

/// The deck a seat was dealt, as it lies in the builder or the library, its Side Deck with it.
fn brought(app: &App, seat: &SeatSetup) -> Deck {
    let ids = |codes: &[i32]| codes.iter().map(|c| CardId(*c)).collect::<Vec<_>>();
    let dealt = Deck { main: ids(&seat.main), extra: ids(&seat.extra), side: Vec::new() };
    let sorted = |ids: &[CardId]| {
        let mut ids = ids.to_vec();
        ids.sort_unstable();
        ids
    };
    let same = |deck: &Deck| {
        [(&deck.main, &dealt.main), (&deck.extra, &dealt.extra)].iter().all(|(a, b)| sorted(a) == sorted(b))
    };
    let builder = &app.builder;
    let own = (builder.deck_id == seat.deck_id).then_some(&builder.deck);
    if let Some(own) = own.filter(|deck| same(deck)) {
        return own.clone();
    }
    let id = seat.deck_id.as_deref();
    let kept = id.and_then(|id| decks::by_id(app.library.as_deref()?, id).ok()?).map(|stored| stored.entry.deck);
    kept.filter(same).unwrap_or(dealt)
}

impl Duels {
    /// The duel on the table, where a match may be played of it: two decks on this screen, dealt from their start.
    fn matchable(&self) -> Option<&DuelGame> {
        let g = self.game.as_ref()?;
        let own = !self.networked() && !net_replay::networked(g) && !self.spectating() && self.origin.is_none();
        let two = g.header.seats.len() == 2 && g.header.seats.iter().all(|s| !s.main.is_empty());
        let dealt = g.header.start.is_none() && two;
        (own && dealt && !crate::GUESTS_ALONE).then_some(g)
    }

    /// The duel the match on the table is at, and how it ended, once it has.
    pub(super) fn match_stands(&self) -> Option<(String, Option<Ended>)> {
        self.own_match.as_ref().map(|own| (own.id.clone(), own.end))
    }

    /// The table looked at after anything was done to it: a game that ended is counted, and one taken back is not.
    pub(super) fn follow_the_match(&mut self, app: &App) {
        let Some(g) = self.matchable() else {
            self.own_match = None;
            return;
        };
        let first = duel_results::first_seat(&g.header, &g.state);
        let end = duel_results::ending(&g.state).map(|(winner, _)| Ended { winner, first });
        if self.own_match.as_ref().is_some_and(|own| own.id == g.header.id && own.end == end) {
            return;
        }
        if self.own_match.as_ref().is_none_or(|own| own.id != g.header.id) {
            let (id, dealt) = (g.header.id.clone(), &g.header.seats);
            let made = end.map(|ended| {
                let decks = [0, 1].map(|i| dealt.get(i).map(|seat| brought(app, seat)).unwrap_or_default());
                let mut rules = NetMatch::new(decks.clone(), true);
                rules.ends(ended);
                let seats = decks.map(|brought| Seat { brought, ..Seat::default() });
                OwnMatch { rules, id, end, seats, second: false }
            });
            self.own_match = made;
        } else if let Some(own) = &mut self.own_match {
            own.rules.taken_back(end);
            own.end = end;
            // Whoever chooses now has not chosen yet: it may be the other player.
            own.second = false;
        }
        self.reads_the_plans(app);
        self.plans_follow_their_turns(app);
    }

    /// What each deck's Siding holds for the other, as it stands there now. One that lies on a plan that is no longer there lies on none.
    fn reads_the_plans(&mut self, app: &App) {
        let dealt = self.game.as_ref().map(|g| g.header.seats.clone()).unwrap_or_default();
        let (Some(own), [one, two]) = (&mut self.own_match, &dealt[..]) else { return };
        for (seat, (mine, theirs)) in own.seats.iter_mut().zip([(one, two), (two, one)]) {
            let now = mine.deck_id.as_deref().map(|id| net_siding::plans(app, id, Some(theirs))).unwrap_or_default();
            let was = std::mem::replace(&mut seat.plans, now);
            let same = |at: usize| {
                let of = was.get(at)?;
                seat.plans.iter().position(|p| p.turn == of.turn && p.cards == of.cards)
            };
            seat.laid = match seat.laid {
                Laid::No => Laid::No,
                Laid::ForItsTurn(at) => same(at).map_or(Laid::No, Laid::ForItsTurn),
                Laid::Chosen(at) => same(at).map_or(Laid::No, Laid::Chosen),
            };
        }
    }

    /// The turn a seat's player takes in the next game, as it is chosen now.
    fn turn_of(&self, seat: usize) -> Turn {
        if self.goes_first() == Some(i32::from(seat == 1)) { Turn::First } else { Turn::Second }
    }

    /// The plan a deck has for the turn it takes.
    fn plan_of(&self, seat: usize) -> Option<usize> {
        let turn = self.turn_of(seat);
        self.own_match.as_ref()?.seats.get(seat)?.plans.iter().position(|p| p.turn == turn)
    }

    /// Plan `at` laid out on a seat's deck.
    fn lays(&mut self, app: &App, seat: usize, at: usize) {
        let (turn, sides) = (self.turn_of(seat), self.own_sides(seat));
        let own = self.own_match.as_mut().and_then(|own| own.seats.get_mut(seat));
        let (Some(own), Some(mut sides)) = (own, sides) else { return };
        let Some(plan) = own.plans.get(at) else { return };
        sides.plans(app, &plan.cards.out, &plan.cards.into);
        own.laid = if plan.turn == turn { Laid::ForItsTurn(at) } else { Laid::Chosen(at) };
        own.sides = Some(sides);
    }

    /// A deck that lies on the plan for its turn takes the one for the other, once that is its turn, where there is one. One changed by hand,
    /// or put on the other's plan on purpose, is left as it is.
    fn plans_follow_their_turns(&mut self, app: &App) {
        for seat in [0, 1] {
            let turn = self.turn_of(seat);
            let own = self.own_match.as_ref().and_then(|own| own.seats.get(seat));
            let other = own.is_some_and(|own| match own.laid {
                Laid::ForItsTurn(at) => own.plans.get(at).is_some_and(|p| p.turn != turn),
                _ => false,
            });
            if let Some(at) = self.plan_of(seat).filter(|_| other) {
                self.lays(app, seat, at);
            }
        }
    }

    /// A deck sided by hand, or put back as it came.
    fn sided_by_hand(&mut self, seat: usize, sides: Sides) {
        if let Some(own) = self.own_match.as_mut().and_then(|own| own.seats.get_mut(seat)) {
            (own.sides, own.laid) = (Some(sides), Laid::No);
        }
    }

    fn own_score(&self) -> Option<MatchScore> {
        self.own_match.as_ref()?.rules.score()
    }

    /// The number in its match of the game on the table, once it has ended.
    pub(super) fn game_of_the_match(&self, g: &DuelGame) -> i32 {
        let own = self.own_match.as_ref().filter(|own| own.id == g.header.id);
        own.and_then(|own| own.rules.score()).map_or(1, |s| s.games.max(1))
    }

    /// The decks brought to the match that the game on the table is of: what a sided game is counted for; none where there is no match.
    pub(super) fn brought_to_the_match(&self, g: &DuelGame) -> Vec<Deck> {
        let own = self.own_match.as_ref().filter(|own| own.id == g.header.id);
        own.map(|own| own.seats.iter().map(|seat| seat.brought.clone()).collect()).unwrap_or_default()
    }

    fn name_at(&self, seat: i32) -> String {
        let at = usize::try_from(seat).unwrap_or(0);
        self.game.as_ref().and_then(|g| g.header.seats.get(at)).map(|s| s.name.clone()).unwrap_or_default()
    }

    /// How the match stands: "1–0 to Player 1, game 2 of 3"; none before its first game has ended.
    pub(super) fn own_match_words(&self) -> Option<String> {
        let score = self.own_score()?;
        let name = |seat: i32| (self.name_at(seat), self.name_at(seat));
        stands(&score, score.games + 1, &name)
    }

    /// Who goes first in the next game, as it is chosen now.
    fn goes_first(&self) -> Option<i32> {
        let (score, own) = (self.own_score()?, self.own_match.as_ref()?);
        score.chooser.map(|chooser| if own.second { 1 - chooser } else { chooser })
    }

    /// A seat's deck for the next game, as it was last sided; none where there is none to side for.
    fn own_sides(&self, seat: usize) -> Option<Sides> {
        let own = self.own_match.as_ref()?;
        let game = own.rules.waits_for().filter(|game| *game > 1)?;
        let codes = |ids: &[CardId]| ids.iter().map(|id| id.0).collect::<Vec<_>>();
        let seat = own.seats.get(seat)?;
        let of = &seat.brought;
        let [main, extra, side] = [&of.main, &of.extra, &of.side].map(|ids| codes(ids));
        let siding = Siding { room: String::new(), game, main, extra, side, choose: false };
        let last = seat.sides.as_ref();
        Some(last.map_or_else(|| Sides::of(&siding), |s| if s.is_of(&siding) { s.clone() } else { s.again(&siding) }))
    }

    /// Whether either deck has anything to side.
    fn may_side(&self) -> bool {
        [0, 1].iter().any(|seat| {
            let brought = self.own_match.as_ref().and_then(|own| Some(&own.seats.get(*seat)?.brought));
            self.own_sides(*seat).is_some() && brought.is_some_and(|deck| !deck.side.is_empty())
        })
    }

    /// The next game dealt, both decks as they are sided.
    fn deals_the_next_of_its_own(&mut self, app: &App) {
        let decks = [self.own_sides(0), self.own_sides(1)].map(|sides| sides.map(|s| s.side()));
        let (first, names) = (self.goes_first(), [self.name_at(0), self.name_at(1)]);
        let chance = (self.net.chance)().cast_signed();
        let (seed, now) = ((self.net.chance)().cast_signed(), self.now());
        let Some(last) = self.game.as_ref().map(|g| g.header.clone()) else { return };
        // Before the match goes on: the duel would stay on the table, and the match be a game further.
        if !self.makes_way(app, InItsPlace::Later) {
            return;
        }
        let Some(own) = &mut self.own_match else { return };
        let Some(game) = own.rules.waits_for() else { return };
        let is_extra = |id: CardId| app.builder.cards.by_id(id).map(Card::is_extra_deck);
        for ((seat, sided), name) in (0..).zip(decks).zip(names) {
            let (main, extra, side) = sided.map(|of| (of.main, of.extra, of.side)).unwrap_or_default();
            // Each says it as if it were the one who chooses; the rules know who is.
            let next = Next { game, ready: true, main, extra, side, first: first.map(|first| first == seat) };
            if let Err(why) = own.rules.next(seat, &next, &is_extra) {
                self.problem = Some(format!("{name}: {why}"));
                return;
            }
        }
        let Some(deal) = own.rules.deals(true, chance) else { return };
        // No two games have one name, whatever this device's clock does.
        let at = now.max(last.created.saturating_add(1));
        let dealt = last.seats.iter().zip(deal.decks);
        let seats = dealt.map(|(seat, (main, extra))| SeatSetup { main, extra, ..seat.clone() }).collect();
        let header = DuelHeader {
            id: format!("d{at}"),
            seed,
            seats,
            created: at,
            first: deal.first.unwrap_or(0),
            opening_roll: deal.first.is_none() && app.settings().duel.opening_roll,
            ..DuelHeader::default()
        };
        let mut own = self.own_match.take();
        self.start(app, &header);
        if let Some(own) = &mut own {
            (own.id, own.end, own.second) = (header.id, None, false);
            if deal.first.is_none() {
                for seat in &mut own.seats {
                    (seat.sides, seat.laid) = (None, Laid::No);
                }
            }
        }
        self.own_match = own;
    }
}

/// What stands under who won: how the match is, who goes first, and the next game.
pub(super) fn offers(kit: &Kit, duels: &Duels) -> Vec<Node> {
    let Some(game) = duels.own_match.as_ref().and_then(|own| own.rules.waits_for()) else { return Vec::new() };
    let quiet = |words: &str| kit.words(words, false, true);
    let mut said: Vec<Node> =
        duels.own_match_words().into_iter().map(|words| kit.words(&words, false, false)).collect();
    for (at, seat) in duels.own_match.iter().flat_map(|own| own.seats.iter().enumerate()) {
        let out = duels.own_sides(at).map_or(0, |sides| sides.out());
        let deck = format!("{}'s deck", duels.name_at(i32::from(at == 1)));
        if out > 0 {
            let by = seat.laid.at().and_then(|at| seat.plans.get(at));
            let by = by.map(|p| format!(", by its plan for {}", net_siding::going(p.turn))).unwrap_or_default();
            said.push(quiet(&format!("{deck} is sided: {out} out, {out} in{by}")));
        } else if game > 1 && seat.sides.is_none() && duels.plan_of(at).is_some() {
            said.push(quiet(&format!("{deck} has a plan for {} here", net_siding::going(duels.turn_of(at)))));
        }
    }
    let plain = ActionStyle::default;
    let mut does = Vec::new();
    if let Some((first, chooser)) = duels.goes_first().zip(duels.own_score().and_then(|s| s.chooser)) {
        said.push(quiet(&format!("{} chooses who goes first", duels.name_at(chooser))));
        for (i, seat) in [chooser, 1 - chooser].into_iter().enumerate() {
            let now = seat == first;
            let words = format!("{} first", duels.name_at(seat));
            does.push(kit.chosen_word(&words, now, now).pressing(Press::new(format!("{FIRST}{i}"))));
        }
    }
    if duels.may_side() {
        does.push(action(kit, SIDE, "Side first", ActionStyle { opens: true, ..plain() }, None));
    }
    let words = if game == 1 { "Another match" } else { "Next game" };
    does.push(action(kit, NEXT, words, ActionStyle { primary: true, ..plain() }, None));
    said.push(Node::flow(0, Along::Start, 0, does).outside(vec![kit.flush_start()]));
    said
}

/// What is pressed there is done; whether it was one of these.
pub(super) fn chose(app: &mut App, duels: &mut Duels, name: &str) -> bool {
    match name {
        NEXT => duels.deals_the_next_of_its_own(app),
        SIDE => open(app, duels),
        _ => match (name.strip_prefix(FIRST), &mut duels.own_match) {
            (Some(way), Some(own)) => {
                own.second = way == "1";
                duels.plans_follow_their_turns(app);
            }
            (Some(_), None) => {}
            (None, _) => return false,
        },
    }
    true
}

/// The board both decks are sided on, one at a time.
struct Board {
    seat: usize,
    /// At a screen two people share, each sides behind the cover, one after the other; none elsewhere.
    shared: Option<Behind>,
}

/// Where the two who share a screen are with their siding.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Behind {
    /// The cover is on until the deck's player takes the screen. Whether it is the second of the two decks.
    Cover(bool),
    /// The deck is open, and the same.
    Open(bool),
}

/// It opens over the table, on the deck of whoever sits at the bottom. A deck not sided yet has the plan for this matchup laid out, for
/// the turn its player takes, where its Siding holds one.
fn open(app: &mut App, duels: &mut Duels) {
    duels.reads_the_plans(app);
    for seat in [0, 1] {
        let untouched = duels.own_match.as_ref().is_some_and(|own| own.seats[seat].sides.is_none());
        if let Some(at) = duels.plan_of(seat).filter(|_| untouched) {
            duels.lays(app, seat, at);
        }
    }
    let shared = duels.shares_the_screen(app).then_some(Behind::Cover(false));
    app.open_dialog(Board { seat: usize::from(duels.bottom == 1), shared });
}

/// The board's way on, off while a deck cannot be played, and why beside it.
fn may(kit: &Kit, words: &str, name: &'static str, why: Option<&str>) -> Vec<Node> {
    let style = ActionStyle { primary: true, disabled: why.is_some(), ..ActionStyle::default() };
    let press = Press::new(name).unless(why.is_some(), why);
    let mut parts: Vec<Node> = why.iter().map(|why| kit.words(why, true, false).weighted(1.0, false)).collect();
    parts.push(kit.action(words, style).pressing(press));
    parts
}

fn sides_of(app: &App, seat: usize) -> Option<Sides> {
    app.held::<Duels>()?.own_sides(seat)
}

impl Dialog for Board {
    fn title(&self, app: &App) -> String {
        let game = app.held::<Duels>().and_then(|d| d.own_match.as_ref()?.rules.waits_for());
        game.map_or("Side the decks".into(), |game| format!("Side for game {game}"))
    }

    fn width(&self) -> f32 {
        net_siding::WIDTH
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let (duels, sides) = (app.held::<Duels>()?, sides_of(app, self.seat)?);
        if let Some(Behind::Cover(_)) = self.shared {
            let name = duels.name_at(i32::from(self.seat == 1));
            let parts = vec![
                kit.words(&format!("{name}, take the screen to side."), false, false),
                kit.words("The other player looks away until you are done.", false, true),
            ];
            return Some(Node::column(kit.px(12.0), Bias::START, parts).with(Modifier::FillMaxWidth));
        }
        let own = duels.own_match.as_ref()?.seats.get(self.seat)?;
        let seat = |i: usize| {
            let (now, name) = (self.seat == i, duels.name_at(i32::from(i == 1)));
            kit.chosen_word(&format!("{name}'s deck"), now, now).pressing(Press::new(format!("{SEAT}{i}")))
        };
        let mut parts = match self.shared {
            Some(_) => vec![kit.words(&format!("{}'s deck", duels.name_at(i32::from(self.seat == 1))), true, false)],
            None => {
                vec![Node::flow(0, Along::Start, 0, vec![seat(0), seat(1)]).outside(vec![kit.flush_start()])]
            }
        };
        parts.extend(net_siding::chips(kit, "Its plans for this matchup", &own.plans, own.laid.at()));
        parts.push(sides::counts(kit, &sides, None));
        parts.extend(sides::piles(kit, app, &sides, ""));
        Some(Node::column(kit.px(12.0), Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let Some(duels) = app.held::<Duels>() else { return Vec::new() };
        let first = ActionStyle { primary: true, ..ActionStyle::default() };
        match self.shared {
            Some(Behind::Cover(_)) => return vec![kit.action("Side my deck", first).pressing(Press::new(TAKES))],
            // Nobody comes back to this deck once the other player has the screen.
            Some(Behind::Open(false)) => {
                let why = sides_of(app, self.seat).and_then(|sides| sides.problem(app));
                return may(kit, "Done", DONE, why.as_deref());
            }
            Some(Behind::Open(true)) | None => {}
        }
        let both = [0, 1].map(|i| Some((i, sides_of(app, i)?.problem(app)?)));
        let why = both.into_iter().flatten().next();
        let why = why.map(|(i, why)| format!("{}: {why}", duels.name_at(i32::from(i == 1))));
        may(kit, "Deal the next game", SIDED, why.as_deref())
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if let Some(behind) = self.shared {
            match (behind, name) {
                (Behind::Cover(second), TAKES) => {
                    self.shared = Some(Behind::Open(second));
                    return After::Stays;
                }
                (Behind::Open(false), DONE) if sides_of(app, self.seat).is_none_or(|s| s.problem(app).is_none()) => {
                    (self.seat, self.shared) = (1 - self.seat, Some(Behind::Cover(true)));
                    return After::Stays;
                }
                // What is behind the cover is pressed by nobody.
                (Behind::Cover(_), _) | (Behind::Open(false), SIDED | DONE) => return After::Stays,
                _ => {}
            }
        }
        if let Some(i) = name.strip_prefix(SEAT).filter(|_| self.shared.is_none()) {
            self.seat = usize::from(i == "1");
            return After::Stays;
        }
        if name == SIDED {
            app.with(|duels: &mut Duels, app| {
                duels.deals_the_next_of_its_own(app);
                if let Some(why) = duels.problem.take() {
                    app.note(why);
                }
            });
            return After::Closes;
        }
        let seat = self.seat;
        let Some(mut sides) = sides_of(app, seat) else { return After::Stays };
        if let Some(at) = net_siding::plan_pressed(name) {
            app.with(|duels: &mut Duels, app| duels.lays(app, seat, at));
            return After::Stays;
        }
        if name == AS_IT_CAME {
            sides = sides.as_it_came();
        } else if !sides.takes(app, name) {
            return After::Stays;
        }
        app.with(|duels: &mut Duels, _| duels.sided_by_hand(seat, sides));
        After::Stays
    }
}
