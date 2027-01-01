//! A deck sided between two games of a match (`SidingStrip.kt`): its three piles, a card pressed going out of the deck played or coming
//! in, and who goes first where its player chooses. In a room of the Lounge and at a table of two devices alike.

use neue_core::duel::lounge::lounge_match::MatchScore;
use neue_core::duel::lounge::lounge_wire::{Side, Siding};
use neue_core::duel::net::net_match;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_kit::kit::Kit;
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;

use super::lobby::{choice, does, line, plain, primary, quiet};
use crate::faces::Slot;
use crate::parts;
use crate::shell::App;

const PILE: &str = "lounge:pile:";
const FIRST: &str = "lounge:first:";
/// Said where the next game of a match is thrown for.
pub(crate) const DRAWN: &str = "The last game was drawn: throw again for who chooses.";
pub(crate) const AS_IT_CAME: &str = "lounge:side:undo";
pub(crate) const SIDED: &str = "lounge:side:done";

/// A card to side, in dp.
const CARD: (f32, f32) = (44.0, 64.0);
/// A deck's three parts, as their piles are called.
const PILES: [&str; 3] = ["Main deck", "Extra deck", "Side deck"];

/// A deck being sided: what it is of, and its three piles as they stand.
#[derive(Debug, Clone)]
pub(crate) struct Sides {
    of: Siding,
    piles: [Vec<CardId>; 3],
    /// Whether they go first, where they choose.
    pub first: bool,
}

impl Sides {
    pub(crate) fn of(siding: &Siding) -> Self {
        let cards = |codes: &[i32]| codes.iter().map(|code| CardId(*code)).collect();
        let piles = [cards(&siding.main), cards(&siding.extra), cards(&siding.side)];
        Sides { of: siding.clone(), piles, first: true }
    }

    pub(crate) fn deck(&self) -> Deck {
        let [main, extra, side] = self.piles.clone();
        Deck { main, extra, side }
    }

    /// Why it cannot be played so.
    pub(crate) fn problem(&self, app: &App) -> Option<String> {
        let extra = |id: CardId| app.builder.cards.by_id(id).map(Card::is_extra_deck);
        net_match::check(&Sides::of(&self.of).deck(), &self.deck(), &extra)
    }

    /// How many cards went out, for as many that came in.
    pub(crate) fn out(&self) -> usize {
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
        let extra = app.builder.cards.by_id(id).is_some_and(Card::is_extra_deck);
        let to = if pile < 2 { 2 } else { usize::from(extra) };
        self.piles[to].push(id);
    }

    /// Whether it is this siding's.
    pub(crate) fn is_of(&self, siding: &Siding) -> bool {
        self.of == *siding
    }

    /// Nothing sided.
    pub(crate) fn as_it_came(&self) -> Self {
        Sides { first: self.first, ..Sides::of(&self.of) }
    }

    /// The same three piles for another game of the match.
    pub(crate) fn again(&self, siding: &Siding) -> Self {
        Sides { of: siding.clone(), piles: self.piles.clone(), first: true }
    }

    /// `out` moved into the Side Deck and `into` out of it, a copy each, as far as they are there: a plan laid out.
    pub(crate) fn plans(&mut self, app: &App, out: &[CardId], into: &[CardId]) {
        *self = self.as_it_came();
        for (cards, piles) in [(out, &[0, 1][..]), (into, &[2][..])] {
            for id in cards {
                let at = piles.iter().find_map(|p| Some((*p, self.piles[*p].iter().position(|c| c == id)?)));
                if let Some((pile, at)) = at {
                    self.moves(app, pile, at);
                }
            }
        }
    }

    /// The deck as it is said to be sided.
    pub(crate) fn side(&self) -> Side {
        let [main, extra, side] = self.piles.each_ref().map(|pile| pile.iter().map(|id| id.0).collect());
        Side { main, extra, side, first: self.of.choose.then_some(self.first) }
    }

    /// What was pressed on the strip: a card, or who goes first. Whether it was one of these.
    pub(crate) fn takes(&mut self, app: &App, name: &str) -> bool {
        if let Some(way) = name.strip_prefix(FIRST) {
            self.first = way == "0";
        } else if let Some((pile, at)) = name.strip_prefix(PILE).and_then(|rest| rest.split_once(':'))
            && let (Ok(pile), Ok(at)) = (pile.parse(), at.parse())
        {
            self.moves(app, pile, at);
        } else {
            return false;
        }
        true
    }
}

/// Whether a match waits for a game that is thrown for, since nobody lost the last one.
pub(crate) fn is_thrown_for(score: &MatchScore) -> bool {
    score.siding && score.chooser.is_none()
}

/// `SidingStrip`: a player's deck as it is being sided, a card pressed going out of it or coming in. `chooses` is said to whoever
/// chooses who goes first.
pub(crate) fn strip(kit: &Kit, app: &App, sides: &Sides, chooses: &str, thrown: bool) -> Node {
    let mut parts = vec![counts(kit, sides, Some(kit.label(&format!("Side for game {}", sides.of.game), false)))];
    parts.extend(piles(kit, app, sides, chooses));
    parts.extend(thrown.then(|| kit.words(DRAWN, false, false)));
    parts.push(line(kit, 12.0, ready(kit, app, sides)));
    Node::column(kit.px(12.0), Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// How much is sided, after whatever `leads`, and the way back.
pub(crate) fn counts(kit: &Kit, sides: &Sides, leads: Option<Node>) -> Node {
    let out = sides.out();
    let counted = if out == 0 { "No changes".to_string() } else { format!("{out} out \u{b7} {out} in") };
    let undo = (sides.piles == Sides::of(&sides.of).piles).then_some("Nothing is sided yet");
    let mut parts: Vec<Node> = leads.into_iter().collect();
    parts.extend([
        kit.label(&counted, true),
        Node::space().weighted(1.0, true),
        does(kit, AS_IT_CAME, "As it came", plain(), undo),
    ]);
    line(kit, 12.0, parts)
}

/// The three piles, each card a press, and who goes first.
pub(crate) fn piles(kit: &Kit, app: &App, sides: &Sides, chooses: &str) -> Vec<Node> {
    let siding = &sides.of;
    let mut parts = vec![quiet(
        kit,
        &format!(
            "{} a card in the Main or Extra Deck to side it out, and one in the Side Deck to bring it in.",
            if app.builder.form.touch() { "Tap" } else { "Click" }
        ),
    )];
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
        parts.push(line(kit, 12.0, vec![kit.words(chooses, false, false), ways]));
    }
    parts
}

/// The press that says a player is ready with it, and why it cannot be played so.
pub(crate) fn ready(kit: &Kit, app: &App, sides: &Sides) -> Vec<Node> {
    let problem = sides.problem(app);
    let words = format!("Ready for game {}", sides.of.game);
    let mut last = vec![does(kit, SIDED, &words, primary(), problem.as_deref())];
    last.extend(problem.as_deref().map(|why| kit.words(why, true, false).weighted(1.0, false)));
    last
}
