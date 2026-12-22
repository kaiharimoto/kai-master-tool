//! `core/shootout/bench/Bench.kt`: the deck, and for a matchup the opponent, as the model sees them: cards numbered by
//! canonical passcode, roles from the deck's groups, the strata that can be dealt and those waiting for a siding plan,
//! and the conversion between kept trials and the model's.

use std::collections::HashMap;

use super::shootout_reasons::{self, TrialMarks};
use super::trial_draws::{self, Ordered, SeenDraws};
use crate::ai::evidence::ledger;
use crate::deck::deck_groups::DeckGroups;
use crate::kotlin;
use crate::model::card::{Card, CardId};
use crate::model::card_identity;
use crate::model::deck::Deck;
use crate::shootout::model::decks::Decks;
use crate::shootout::model::hand::{DeckList, Hand};
use crate::shootout::model::model_spec::{CardPair, ModelSpec, OldPlan, Priors, SpecParts};
use crate::shootout::model::trial::{Answer, Compared, Rated, Stratum, Trial};
use crate::shootout::select::proposal::{Compare, Proposal, Rate, Reason};
use crate::shootout::store::plan_print;
use crate::shootout::store::shootout_log::{self as log, AiVerdict, PlanPrints, StoredTrial};
use crate::shootout::store::shootout_priors::{MOST_STEPS, STEP, ShootoutPriors};
use crate::shootout::teach::example_bank::Situation;
use crate::shootout::teach::hand_kinds::{HandKind, HandKinds};
use crate::shootout::{Thrown, double, fnv_name};
use crate::siding::deck_siding::{SidePlan, Turn};

/// `Bench.ALONE`: the deck alone's strata.
pub const ALONE: [Stratum; 2] = [Stratum::AloneFirst, Stratum::AloneSecond];
/// `Bench.MATCHUP`: a matchup's, in the order they stand side by side.
pub const MATCHUP: [Stratum; 4] = [Stratum::G1First, Stratum::G1Second, Stratum::SidedFirst, Stratum::SidedSecond];
/// `Bench.PAIRS`: how many pairs are named for the model.
pub const PAIRS: usize = 12;
/// `Bench.SMALLEST`: a deck a hand of six can be dealt from.
pub const SMALLEST: usize = 6;
/// `Bench.PERSON`: the model's reference judge, the person blind.
pub const PERSON: i32 = 0;
/// `Bench.AI`.
pub const AI: i32 = 1;
/// `Bench.SEEN`: the person after seeing Ai's answer.
pub const SEEN: i32 = 2;
/// `Bench.JUDGES`.
pub const JUDGES: i32 = 3;
/// `Bench.UNGROUPED`.
pub const UNGROUPED: &str = "Ungrouped";
/// `Bench.OTHER`: a card Ai's roles left out.
pub const OTHER: &str = "Other";
/// `Bench.ALL_CARDS`: the one role of a deck with no groups.
pub const ALL_CARDS: &str = "Cards";

/// The card pool's lookup: a passcode's card, an alternate artwork's its card's.
pub type Cards<'c> = &'c dyn Fn(CardId) -> Option<&'c Card>;

/// `Opponent`: the other deck of a matchup, as it stands.
#[derive(Debug, Clone, Copy)]
pub struct Opponent<'c> {
    /// Its id.
    pub id: &'c str,
    /// Its name.
    pub name: &'c str,
    /// Its cards.
    pub deck: &'c Deck,
}

/// `CardSwap`: a card of the main deck, and the card put in every copy's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardSwap {
    /// The deck's.
    pub card: CardId,
    /// The one compared against it.
    pub substitute: CardId,
}

/// `BenchInput`: what a Shootout is built from.
#[derive(Clone, Copy)]
pub struct BenchInput<'c> {
    /// The deck as it stands.
    pub deck: &'c Deck,
    /// The card pool's lookup.
    pub cards: Cards<'c>,
    /// The deck's groups.
    pub groups: &'c DeckGroups,
    /// The other deck.
    pub opponent: Option<Opponent<'c>>,
    /// Your plan going first, and going second.
    pub mine: [Option<&'c SidePlan>; 2],
    /// Theirs, by their turn.
    pub theirs: [Option<&'c SidePlan>; 2],
    /// The trials already kept.
    pub trials: &'c [StoredTrial],
    /// Card against card.
    pub swap: Option<CardSwap>,
    /// Ai's reading of the deck before any hand.
    pub priors: Option<&'c ShootoutPriors>,
}

/// `Swap`: card against card on a bench, both cards as the model numbers them, and the decks with the substitute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swap {
    /// The card.
    pub card: usize,
    /// The substitute.
    pub substitute: usize,
    /// The decks with it in every copy's place.
    pub decks: Decks,
}

impl Swap {
    /// `twin(hand)`: every copy of the card given up for the substitute.
    pub fn twin(&self, hand: &Hand) -> Result<Hand, Thrown> {
        let mut h = hand.clone();
        while h.has(self.card) {
            h = h.swap(self.card, self.substitute)?;
        }
        Ok(h)
    }
}

/// `Bench`.
#[derive(Clone)]
pub struct Bench<'c> {
    /// The model.
    pub spec: ModelSpec,
    /// The decks each stratum deals from.
    pub decks: Decks,
    /// The numbering: card `i` of the model is `own[i]`.
    pub own: Vec<i32>,
    /// The opponent's.
    pub theirs: Vec<i32>,
    /// Each role's name.
    pub role_names: Vec<String>,
    /// The strata that can be dealt.
    pub strata: Vec<Stratum>,
    /// Those that cannot yet, and why.
    pub waiting: Vec<(Stratum, String)>,
    /// The plans each sided stratum is dealt under, in the strata's order.
    pub prints: Vec<(Stratum, PlanPrints)>,
    /// The opponent's name.
    pub opponent_name: Option<String>,
    /// Sorts hands into kinds.
    pub kinds: HandKinds,
    /// The decks as they stand, as a short name.
    pub print: String,
    /// Card against card.
    pub swap: Option<Swap>,
    /// Your deck's print, stamped on every trial kept.
    pub deck_print: Option<String>,
    /// The roles are Ai's, the deck having no groups of its own.
    pub ai_roles: bool,
    cards: Cards<'c>,
    own_at: HashMap<i32, usize>,
    their_at: HashMap<i32, usize>,
    old_plans: Vec<(Stratum, PlanPrints, i32)>,
}

/// What a person gave with an answer, and what they were shown.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Given<'a> {
    /// The trial's id.
    pub id: &'a str,
    /// When.
    pub at: i64,
    /// How long it took.
    pub ms: Option<i64>,
    /// The session.
    pub session: Option<&'a str>,
    /// They had seen Ai's answer first.
    pub saw_ai: bool,
    /// The teaching mode.
    pub mode: Option<&'a str>,
    /// What was shown beyond the hands.
    pub draws: SeenDraws,
    /// What they marked before answering.
    pub marks: TrialMarks,
}

fn stratum_named(name: &str) -> Option<Stratum> {
    Stratum::ENTRIES.into_iter().find(|s| s.name() == name)
}

fn numbered(ids: &[i32]) -> HashMap<i32, usize> {
    ids.iter().enumerate().map(|(i, id)| (*id, i)).collect()
}

/// A list with a value put in once.
fn add_once(list: &mut Vec<i32>, id: i32) {
    if !list.contains(&id) {
        list.push(id);
    }
}

/// Each number of a list, once.
fn add_each(out: &mut Vec<i32>, ids: &[i32]) {
    for id in ids {
        add_once(out, *id);
    }
}

impl<'c> Bench<'c> {
    /// `canonical(passcode)`: an alternate artwork kept in a trial is the same card.
    #[must_use]
    pub fn canonical(&self, passcode: i32) -> i32 {
        card_identity::canonical(CardId(passcode), self.cards).0
    }

    /// `alone`: the deck on its own.
    #[must_use]
    pub fn alone(&self) -> bool {
        self.opponent_name.is_none()
    }

    /// `roleOf(card)`: none when it is not in the numbering.
    #[must_use]
    pub fn role_of(&self, card: i32) -> Option<&str> {
        self.own_at.get(&card).map(|i| self.role_names[self.role(*i)].as_str())
    }

    /// The role's number of card `i` of the model.
    pub(crate) fn role(&self, i: usize) -> usize {
        usize::try_from(self.spec.roles[i]).expect("a role's number")
    }

    /// `copies(card, stratum)`.
    pub fn copies(&self, card: i32, stratum: Stratum) -> Result<i32, Thrown> {
        match self.own_at.get(&card) {
            Some(i) => Ok(self.decks.own(stratum)?.get(*i)),
            None => Ok(0),
        }
    }

    fn counts(&self, ids: &[i32], at: &HashMap<i32, usize>, size: usize) -> Option<Hand> {
        let mut counts = vec![0; size];
        for id in ids {
            counts[*at.get(&self.canonical(*id))?] += 1;
        }
        Hand::new(&counts, Hand::NONE).ok()
    }

    /// `hand(ids, draw)`: a hand kept as passcodes, over the numbering; none when a card is not in it.
    #[must_use]
    pub fn hand(&self, ids: &[i32], draw: Option<i32>) -> Option<Hand> {
        let hand = self.counts(ids, &self.own_at, self.own.len())?;
        let drawn = draw.and_then(|d| self.own_at.get(&self.canonical(d))).filter(|d| hand.has(**d));
        match drawn {
            Some(d) => hand.with_draw(i32::try_from(*d).expect("a card's number")).ok(),
            None => Some(hand),
        }
    }

    /// `opponentHand(ids)`.
    #[must_use]
    pub fn opponent_hand(&self, ids: &[i32]) -> Option<Hand> {
        self.counts(ids, &self.their_at, self.theirs.len())
    }

    /// `ids(hand)`: as passcodes, one a copy, in the numbering's order.
    #[must_use]
    pub fn ids(&self, hand: &Hand) -> Vec<i32> {
        spread(hand, &self.own)
    }

    /// `opponentIds(hand)`.
    #[must_use]
    pub fn opponent_ids(&self, hand: &Hand) -> Vec<i32> {
        spread(hand, &self.theirs)
    }

    /// `drawId(hand)`: its turn's draw, when it names one.
    #[must_use]
    pub fn draw_id(&self, hand: &Hand) -> Option<i32> {
        hand.draw().map(|d| self.own[d])
    }

    /// `situation(p)`: what the example bank compares a hand by.
    #[must_use]
    pub fn situation(&self, p: &Proposal) -> Situation {
        let opponent = p.opponent().map(|o| self.opponent_ids(o));
        let (left, right) = match p {
            Proposal::Rate(r) => (&r.hand, None),
            Proposal::Compare(c) => (&c.left, Some(&c.right)),
        };
        Situation {
            stratum: p.stratum(),
            hand: self.ids(left),
            opponent,
            draw: self.draw_id(left),
            other: right.map(|h| self.ids(h)),
            other_draw: right.and_then(|h| self.draw_id(h)),
        }
    }

    /// `shown(hand)`: the five, then the turn's draw.
    #[must_use]
    pub fn shown(&self, hand: &Hand) -> Ordered {
        Ordered { opening: self.ids(hand), draw: None }.drawing(self.draw_id(hand))
    }

    /// `theirShown(hand, seed)`: one naming no draw has it chosen by the seed.
    #[must_use]
    pub fn their_shown(&self, hand: &Hand, seed: i64) -> Ordered {
        let ids = self.opponent_ids(hand);
        match hand.draw() {
            Some(d) => Ordered { opening: ids, draw: None }.drawing(Some(self.theirs[d])),
            None => trial_draws::ordered(&ids, seed),
        }
    }

    /// `restIds(stratum, hand, substituted)`: your deck after a hand, one passcode a copy.
    pub fn rest_ids(&self, stratum: Stratum, hand: &Hand, substituted: bool) -> Result<Vec<i32>, Thrown> {
        let decks = self.swap.as_ref().filter(|_| substituted).map_or(&self.decks, |s| &s.decks);
        Ok(copied(&decks.own(stratum)?.rest(hand), &self.own))
    }

    /// `theirRestIds(stratum, hand)`: empty for the deck alone.
    #[must_use]
    pub fn their_rest_ids(&self, stratum: Stratum, hand: Option<&Hand>) -> Vec<i32> {
        let Some(deck) = self.decks.theirs(stratum) else { return Vec::new() };
        let rest = match hand {
            Some(h) => deck.rest(h),
            None => (0..deck.universe()).map(|c| deck.get(c)).collect(),
        };
        copied(&rest, &self.theirs)
    }

    /// `trial(t)`: a kept trial as the model reads it, or none when it does not.
    #[must_use]
    pub fn trial(&self, t: &StoredTrial) -> Option<Trial> {
        self.read(t, t.answer.as_deref(), t.prefer.as_deref(), judge_of(t))
    }

    /// `observations(t, withAi)`: its own answer, and Ai's verdict when an old log kept one on the person's trial.
    #[must_use]
    pub fn observations(&self, t: &StoredTrial, with_ai: bool) -> Vec<Trial> {
        let own = if !with_ai && judge_of(t) == AI { None } else { self.trial(t) };
        let kept =
            t.ai.as_ref()
                .filter(|_| with_ai && t.judge == log::PERSON)
                .and_then(|v| self.read(t, v.answer.as_deref(), v.prefer.as_deref(), AI));
        own.into_iter().chain(kept).collect()
    }

    fn read(&self, t: &StoredTrial, answer: Option<&str>, prefer: Option<&str>, judge: i32) -> Option<Trial> {
        let stratum = stratum_named(&t.stratum).filter(|s| self.spec.strata.contains(s))?;
        let opponent = if self.alone() { None } else { Some(self.opponent_hand(t.opponent.as_deref()?)?) };
        // A sided hand dealt under an older plan is read as that plan's; one kept before plans were stamped is today's.
        let plan = t.plans.as_ref().filter(|_| stratum.sided()).map_or(-1, |was| {
            self.old_plans.iter().find(|(s, p, _)| *s == stratum && p == was).map_or(-1, |(_, _, i)| *i)
        });
        let hand = |ids: &[i32], sixth: Option<i32>| self.hand(ids, sixth).filter(|h| h.size() > 0);
        match t.kind.as_str() {
            log::RATE => {
                let answer = Answer::ENTRIES.into_iter().find(|a| Some(a.name()) == answer)?;
                let at_random = t.reason == Reason::Plain.word() && judge == PERSON;
                let hand = hand(&t.hand, sixth_of(t))?;
                Some(Trial::Rated(Rated { hand, opponent, stratum, answer, judge, plain: at_random, plan }))
            }
            log::COMPARE => {
                let left = hand(&t.left, t.left_sixth)?;
                let right = hand(&t.right, t.right_sixth)?;
                let left_preferred = prefer? == log::LEFT;
                Some(Trial::Compared(Compared { left, right, opponent, stratum, left_preferred, judge, plan }))
            }
            _ => None,
        }
    }

    /// `kindOf(p)`: the kind of hand a proposal shows, a comparison's left.
    #[must_use]
    pub fn kind_of(&self, p: &Proposal) -> HandKind {
        // Their sixth as it is shown for this situation: not in hand on your turn when you go first.
        let draw = p.opponent().and_then(|o| self.their_shown(o, trial_draws::seed_for(p, trial_draws::THEIRS)).draw);
        let hand = match p {
            Proposal::Rate(r) => &r.hand,
            Proposal::Compare(c) => &c.left,
        };
        let theirs = p.opponent().map(|o| self.opponent_ids(o));
        self.kinds.of(p.stratum(), &self.ids(hand), theirs.as_deref(), draw)
    }

    /// `kindOf(t)`: a kept trial's; none when its stratum is not one this build knows.
    #[must_use]
    pub fn kind_of_trial(&self, t: &StoredTrial) -> Option<HandKind> {
        let stratum = stratum_named(&t.stratum)?;
        let canonical = |ids: &[i32]| -> Vec<i32> { ids.iter().map(|c| self.canonical(*c)).collect() };
        let hand = canonical(if t.kind == log::COMPARE { &t.left } else { &t.hand });
        // Their marked sixth: the first card an effect drew for them, else the turn's draw kept.
        let draw = t.they_drew.first().copied().or(t.their_turn_draw).map(|c| self.canonical(c));
        let theirs = t.opponent.as_deref().map(canonical);
        Some(self.kinds.of(stratum, &hand, theirs.as_deref(), draw))
    }

    /// `proposal(t)`: a kept trial shown again; none if it will not read.
    #[must_use]
    pub fn proposal(&self, t: &StoredTrial) -> Option<Proposal> {
        let answer = t.answer.as_deref().unwrap_or(Answer::CoinFlip.name());
        let prefer = t.prefer.as_deref().unwrap_or(log::LEFT);
        Some(match self.read(t, Some(answer), Some(prefer), PERSON)? {
            Trial::Rated(r) => Proposal::Rate(Rate {
                hand: r.hand,
                opponent: r.opponent,
                stratum: r.stratum,
                reason: if t.reason == Reason::Plain.word() { Reason::Plain } else { Reason::Chosen },
            }),
            Trial::Compared(c) => Proposal::Compare(Compare {
                left: c.left,
                right: c.right,
                opponent: c.opponent,
                stratum: c.stratum,
                reason: Reason::Chosen,
            }),
        })
    }

    /// Everything a kept trial says of the hand itself.
    fn kept(&self, p: &Proposal, id: &str, at: i64) -> StoredTrial {
        let blank = StoredTrial {
            at,
            opponent: p.opponent().map(|o| self.opponent_ids(o)),
            reason: p.reason().word().to_string(),
            plans: self.prints.iter().find(|(s, _)| *s == p.stratum()).map(|(_, p)| p.clone()),
            deck_print: self.deck_print.clone(),
            ..StoredTrial::new(id, p.stratum().name())
        };
        match p {
            Proposal::Rate(r) => StoredTrial { hand: self.ids(&r.hand), sixth: self.draw_id(&r.hand), ..blank },
            Proposal::Compare(c) => StoredTrial {
                kind: log::COMPARE.to_string(),
                left: self.ids(&c.left),
                right: self.ids(&c.right),
                left_sixth: self.draw_id(&c.left),
                right_sixth: self.draw_id(&c.right),
                ..blank
            },
        }
    }

    /// `aiAnswer(p, verdict, id, at, of, mode, session)`: Ai's answer as a trial of its own.
    #[must_use]
    pub fn ai_answer(
        &self,
        p: &Proposal,
        verdict: AiVerdict,
        (id, at): (&str, i64),
        of: Option<&str>,
        mode: &str,
        session: Option<&str>,
    ) -> StoredTrial {
        let rating = matches!(p, Proposal::Rate(_));
        StoredTrial {
            answer: verdict.answer.clone().filter(|_| rating),
            prefer: verdict.prefer.clone().filter(|_| !rating),
            judge: log::AI.to_string(),
            ai: Some(verdict),
            session: session.map(ToString::to_string),
            of: of.map(ToString::to_string),
            mode: Some(mode.to_string()),
            ..self.kept(p, id, at)
        }
    }

    fn given(&self, p: &Proposal, given: &Given<'_>, surprised: Option<f64>) -> StoredTrial {
        let kept = self.kept(p, given.id, given.at);
        StoredTrial {
            their_turn_draw: given.draws.their_turn_draw,
            they_drew: given.draws.they_drew.clone(),
            ms: given.ms,
            session: given.session.map(ToString::to_string),
            saw_ai: given.saw_ai,
            mode: given.mode.map(ToString::to_string),
            tags: shootout_reasons::clean(&given.marks.tags),
            decisive: given.marks.decisive.map(|d| self.canonical(d)).filter(|d| kept.holds(*d)),
            surprised,
            ..kept
        }
    }

    /// `rated(p, answer, …)`: a rating answered by the person, ready to keep.
    #[must_use]
    pub fn rated(&self, p: &Rate, answer: Answer, given: &Given<'_>, surprised: Option<f64>) -> StoredTrial {
        StoredTrial {
            answer: Some(answer.name().to_string()),
            turn_draw: given.draws.turn_draw,
            drew: given.draws.drew.clone(),
            ..self.given(&Proposal::Rate(p.clone()), given, surprised)
        }
    }

    /// `compared(p, leftPreferred, …)`: a comparison answered by the person, ready to keep.
    #[must_use]
    pub fn compared(&self, p: &Compare, left: bool, given: &Given<'_>, surprised: Option<f64>) -> StoredTrial {
        StoredTrial {
            prefer: Some((if left { log::LEFT } else { log::RIGHT }).to_string()),
            ..self.given(&Proposal::Compare(p.clone()), given, surprised)
        }
    }

    /// `underOlderPlan(t)`: a kept sided trial dealt under plans other than today's.
    #[must_use]
    pub fn under_older_plan(&self, t: &StoredTrial) -> bool {
        let Some(stratum) = stratum_named(&t.stratum).filter(|s| s.sided()) else { return false };
        let now = self.prints.iter().find(|(s, _)| *s == stratum).map(|(_, p)| p);
        t.plans.is_some() && t.plans.as_ref() != now
    }

    /// `problem(input)`: why it cannot be run yet, in words.
    #[must_use]
    pub fn problem(input: &BenchInput<'_>) -> Option<String> {
        if input.deck.main.len() < SMALLEST {
            return Some(format!("The main deck needs at least {SMALLEST} cards to deal a hand from."));
        }
        if let Some(o) = input.opponent.filter(|o| o.deck.main.len() < SMALLEST) {
            return Some(format!("{}'s main deck needs at least {SMALLEST} cards to deal a hand from.", o.name));
        }
        let swap = input.swap?;
        let canonical = |id: CardId| card_identity::canonical(id, input.cards);
        let card = canonical(swap.card);
        if !input.deck.main.iter().any(|id| canonical(*id) == card) {
            let name = (input.cards)(swap.card).map_or("That card", |c| c.name.as_str());
            return Some(format!("{name} is not in the main deck."));
        }
        if canonical(swap.substitute) == card {
            return Some("Choose a different card to compare it with.".to_string());
        }
        let extra = (input.cards)(swap.substitute).is_some_and(Card::is_extra_deck);
        extra.then(|| "An Extra Deck card never opens in a hand.".to_string())
    }

    /// `of(input)`: Kotlin requires that [`Self::problem`] finds none.
    #[allow(clippy::too_many_lines)] // Kotlin's one function, kept whole so the two read side by side.
    pub fn of(input: &BenchInput<'c>) -> Result<Self, Thrown> {
        if let Some(problem) = Self::problem(input) {
            return Err(Thrown::argument(problem));
        }
        let cards = input.cards;
        let canon = |id: CardId| card_identity::canonical(id, cards).0;
        let is_extra = |id: CardId| cards(id).is_some_and(Card::is_extra_deck);
        let main: Vec<i32> = input.deck.main.iter().map(|id| canon(*id)).collect();
        let their_main: Vec<i32> = input.opponent.iter().flat_map(|o| &o.deck.main).map(|id| canon(*id)).collect();

        // The numbering: the main deck's cards in deck order, a substitute, the cards a plan brings in, then those only
        // kept trials hold.
        let mut own: Vec<i32> = Vec::new();
        let mut theirs: Vec<i32> = Vec::new();
        add_each(&mut own, &main);
        add_each(&mut theirs, &their_main);
        let swapped = input.swap.map(|s| (canon(s.card), canon(s.substitute)));
        if let Some((_, substitute)) = swapped {
            add_once(&mut own, substitute);
        }
        let mut waiting: Vec<(Stratum, String)> = Vec::new();
        let mut sided_decks: Vec<(Stratum, Vec<i32>, Vec<i32>)> = Vec::new();
        let mut prints: Vec<(Stratum, PlanPrints)> = Vec::new();
        if let Some(opponent) = input.opponent.filter(|_| swapped.is_none()) {
            for (at, turn) in Turn::ENTRIES.into_iter().enumerate() {
                let stratum = [Stratum::SidedFirst, Stratum::SidedSecond][at];
                let mine = input.mine[at].filter(|p| !p.is_empty());
                let answering = input.theirs[1 - at].filter(|p| !p.is_empty());
                let (mine, answering) = match (mine, answering) {
                    (Some(mine), Some(answering)) => (mine, answering),
                    (None, None) => {
                        let name = opponent.name;
                        waiting.push((stratum, format!("No siding plan for this turn yet, yours or {name}'s.")));
                        continue;
                    }
                    (None, _) => {
                        waiting.push((stratum, format!("Waiting for your plan {}.", turn_words(turn))));
                        continue;
                    }
                    (_, None) => {
                        let turn = turn_words(turn.theirs());
                        waiting.push((stratum, format!("Waiting for {}'s plan {turn}.", opponent.name)));
                        continue;
                    }
                };
                let me = sided(&main, mine, canon, is_extra);
                let them = sided(&their_main, answering, canon, is_extra);
                if me.len() < SMALLEST || them.len() < SMALLEST {
                    waiting.push((stratum, format!("A plan leaves a main deck under {SMALLEST} cards.")));
                    continue;
                }
                add_each(&mut own, &me);
                add_each(&mut theirs, &them);
                sided_decks.push((stratum, me, them));
                let print = |p: &SidePlan| plan_print::of(p, |id| CardId(canon(id)));
                prints.push((stratum, PlanPrints { mine: print(mine), theirs: print(answering) }));
            }
        }
        for t in input.trials {
            t.hands().into_iter().flatten().for_each(|id| add_once(&mut own, canon(CardId(*id))));
            if input.opponent.is_some() {
                t.opponent.iter().flatten().for_each(|id| add_once(&mut theirs, canon(CardId(*id))));
            }
        }
        let own_at = numbered(&own);
        let their_at = numbered(&theirs);
        let list = |cards: &[i32], at: &HashMap<i32, usize>| {
            let mut copies = vec![0; at.len()];
            for id in cards {
                copies[at[id]] += 1;
            }
            DeckList::new(&copies)
        };
        let main_list = list(&main, &own_at);
        let alone = input.opponent.is_none();
        let their_list = list(&their_main, &their_at);
        let two = |mine: &DeckList| {
            if alone { Decks::alone(mine) } else { Decks::matchup(mine, &their_list, None, None) }
        };

        let mut swap = None;
        let strata: Vec<Stratum>;
        let decks: Decks;
        if let Some((card, substitute)) = swapped {
            let other: Vec<i32> = main.iter().map(|id| if *id == card { substitute } else { *id }).collect();
            strata = if alone { ALONE.to_vec() } else { MATCHUP.into_iter().filter(|s| !s.sided()).collect() };
            decks = two(&main_list);
            swap =
                Some(Swap { card: own_at[&card], substitute: own_at[&substitute], decks: two(&list(&other, &own_at)) });
        } else if alone {
            strata = ALONE.to_vec();
            decks = two(&main_list);
        } else {
            let mut mine_by = vec![(Stratum::G1First, main_list.clone()), (Stratum::G1Second, main_list.clone())];
            let mut theirs_by = vec![(Stratum::G1First, their_list.clone()), (Stratum::G1Second, their_list.clone())];
            for (stratum, me, them) in &sided_decks {
                mine_by.push((*stratum, list(me, &own_at)));
                theirs_by.push((*stratum, list(them, &their_at)));
            }
            strata = MATCHUP.into_iter().filter(|s| mine_by.iter().any(|(m, _)| m == s)).collect();
            decks = Decks::new(&mine_by, &theirs_by);
        }

        let roles = Roles::of(input, &own, swapped, canon);
        // Each role's lean, where Ai's reading or the person put one: where the ratings start, never an answer.
        let role_means: Vec<f64> = roles
            .names
            .iter()
            .map(|name| {
                let lean = input.priors.iter().flat_map(|p| &p.leans).filter(|l| l.on);
                let step = lean
                    .into_iter()
                    .find(|l| kotlin::equals_ignore_case(kotlin::trim(&l.role), name))
                    .map_or(0, |l| l.step);
                double(step.clamp(-MOST_STEPS, MOST_STEPS)) * STEP
            })
            .collect();
        // The pairs Ai named come first, then the commonest.
        let mut named: Vec<CardPair> = Vec::new();
        for pick in input.priors.iter().flat_map(|p| &p.pairs).filter(|p| p.on) {
            let at = |id: i32| own_at.get(&canon(CardId(id))).copied().filter(|i| main_list.get(*i) != 0);
            if let (Some(a), Some(b)) = (at(pick.a), at(pick.b))
                && a != b
            {
                let pair = pair_of(a, b)?;
                if !named.contains(&pair) {
                    named.push(pair);
                }
            }
        }
        // The older plans the sided trials were dealt under, each read apart for the cards it changed.
        let mut plans: Vec<OldPlan> = Vec::new();
        let mut old_plans: Vec<(Stratum, PlanPrints, i32)> = Vec::new();
        for t in input.trials {
            let Some(stratum) = stratum_named(&t.stratum).filter(|s| s.sided() && strata.contains(s)) else {
                continue;
            };
            let Some(now) = prints.iter().find(|(s, _)| *s == stratum).map(|(_, p)| p) else { continue };
            let Some(was) = &t.plans else { continue };
            if was == now || old_plans.iter().any(|(s, p, _)| *s == stratum && p == was) {
                continue;
            }
            let (then, today) = (plan_print::delta(&was.mine), plan_print::delta(&now.mine));
            let moved = |delta: &[(i32, i32)], card: i32| delta.iter().find(|(c, _)| *c == card).map_or(0, |(_, n)| *n);
            let mut changed: Vec<i32> = then
                .iter()
                .chain(&today)
                .map(|(card, _)| *card)
                .filter(|card| moved(&then, *card) != moved(&today, *card))
                .filter_map(|card| own_at.get(&canon(CardId(card))))
                .map(|i| i32::try_from(*i).expect("a card's number"))
                .collect();
            changed.sort_unstable();
            changed.dedup();
            old_plans.push((stratum, was.clone(), i32::try_from(plans.len()).expect("a few plans")));
            plans.push(OldPlan { stratum, cards: changed, label: was.mine.clone() });
        }
        let pairs = match &swap {
            Some(swap) => swap_pairs(swap, &main_list)?,
            None => pairs(&main_list, &named)?,
        };
        let spec = ModelSpec::new(SpecParts {
            roles: Some(roles.of.iter().map(|r| i32::try_from(*r).expect("a few roles")).collect()),
            opponent_cards: if alone { 0 } else { i32::try_from(theirs.len()).expect("a deck's cards") },
            pairs,
            judges: if swap.is_some() { 1 } else { JUDGES },
            priors: if role_means.iter().any(|m| *m != 0.0) {
                Priors { role_means, ..Priors::default() }
            } else {
                Priors::default()
            },
            plans,
            ..SpecParts::of(i32::try_from(own.len()).expect("a deck's cards"), strata.clone())
        })?;
        // The kinds of hand Ai's agreement is counted by; a card sided in is one of either's.
        let role_by = |id: i32| own_at.get(&id).map(|i| roles.names[roles.of[*i]].as_str());
        let lookup = |id: i32| cards(CardId(id));
        let kinds = HandKinds {
            starters: starters(&own, &role_by, &lookup),
            interaction: HandKinds::interaction_of(&theirs, lookup),
        };
        let print = {
            let sorted = |cards: &[i32]| {
                let mut cards = cards.to_vec();
                cards.sort_unstable();
                cards.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
            };
            let plans: Vec<String> =
                prints.iter().map(|(s, p)| format!("{}:{}/{}", s.name(), p.mine, p.theirs)).collect();
            let swap = swapped.map_or_else(String::new, |(a, b)| format!("|{a}>{b}"));
            fnv_name(&format!("{}|{}|{}{swap}", sorted(&main), sorted(&their_main), plans.join(";")))
        };
        Ok(Self {
            spec,
            decks,
            role_names: roles.names,
            strata,
            waiting,
            prints,
            opponent_name: input.opponent.map(|o| o.name.to_string()),
            kinds,
            print,
            swap,
            deck_print: Some(ledger::fingerprint(input.deck, Some(cards))),
            ai_roles: roles.by_ai,
            cards,
            own,
            theirs,
            own_at,
            their_at,
            old_plans,
        })
    }
}

fn starters<'a>(
    own: &[i32],
    role_by: &dyn Fn(i32) -> Option<&'a str>,
    lookup: &dyn Fn(i32) -> Option<&'a Card>,
) -> Vec<i32> {
    HandKinds::starters_of(own, role_by, lookup)
}

/// The roles of the numbered cards.
struct Roles {
    names: Vec<String>,
    of: Vec<usize>,
    by_ai: bool,
}

impl Roles {
    /// From the deck's groups, in their order, a card no group holds Ungrouped; for a deck with none, Ai's, else one.
    fn of(input: &BenchInput<'_>, own: &[i32], swapped: Option<(i32, i32)>, canon: impl Fn(CardId) -> i32) -> Self {
        let mut group_of: HashMap<i32, &str> = HashMap::new();
        for (id, group) in &input.groups.assignments {
            if input.groups.groups.iter().any(|g| g.id == *group) {
                group_of.entry(canon(*id)).or_insert(group);
            }
        }
        // A substitute no group holds stands in the card's group: it is played in that slot.
        if let Some((card, substitute)) = swapped
            && !group_of.contains_key(&substitute)
            && let Some(group) = group_of.get(&card).copied()
        {
            group_of.insert(substitute, group);
        }
        let used: Vec<(&str, &str)> = input
            .groups
            .ordered()
            .into_iter()
            .filter(|g| own.iter().any(|id| group_of.get(id) == Some(&g.id.as_str())))
            .map(|g| (g.id.as_str(), g.name.as_str()))
            .collect();
        let mut by_ai: HashMap<i32, &str> = HashMap::new();
        if used.is_empty() && swapped.is_none() {
            for pick in input.priors.iter().flat_map(|p| &p.roles) {
                by_ai.insert(canon(CardId(pick.card)), kotlin::trim(&pick.role));
            }
            by_ai.retain(|_, role| !role.is_empty());
        }
        let mut names: Vec<String> = Vec::new();
        let of: Vec<Option<usize>> = if by_ai.is_empty() {
            names.extend(used.iter().map(|(_, name)| (*name).to_string()));
            let role = |id: &i32| group_of.get(id).and_then(|g| used.iter().rposition(|(used, _)| used == g));
            own.iter().map(role).collect()
        } else {
            for role in own.iter().filter_map(|id| by_ai.get(id)) {
                if !names.iter().any(|n| n == role) {
                    names.push((*role).to_string());
                }
            }
            own.iter().map(|id| by_ai.get(id).and_then(|r| names.iter().position(|n| n == r))).collect()
        };
        let rest = names.len();
        if of.iter().any(Option::is_none) {
            names.push(
                match (by_ai.is_empty(), used.is_empty()) {
                    (false, _) => OTHER,
                    (true, true) => ALL_CARDS,
                    (true, false) => UNGROUPED,
                }
                .to_string(),
            );
        }
        Self { names, of: of.into_iter().map(|r| r.unwrap_or(rest)).collect(), by_ai: !by_ai.is_empty() }
    }
}

impl Ordered {
    /// The hand with one copy of its draw taken out of the opening and put last.
    fn drawing(mut self, draw: Option<i32>) -> Self {
        if let Some(at) = draw.and_then(|d| self.opening.iter().position(|c| *c == d)) {
            self.opening.remove(at);
            self.draw = draw;
        }
        self
    }
}

fn spread(hand: &Hand, numbering: &[i32]) -> Vec<i32> {
    hand.cards().iter().flat_map(|c| copies_of(numbering[*c], hand.get(*c))).collect()
}

fn copied(rest: &[i32], numbering: &[i32]) -> Vec<i32> {
    rest.iter().zip(numbering).flat_map(|(n, id)| copies_of(*id, *n)).collect()
}

fn copies_of(id: i32, n: i32) -> impl Iterator<Item = i32> {
    std::iter::repeat_n(id, usize::try_from(n).unwrap_or(0))
}

/// `Bench.judgeOf(t)`: the model's judge for a kept trial.
#[must_use]
pub fn judge_of(t: &StoredTrial) -> i32 {
    if t.judge == log::AI {
        AI
    } else if t.saw_ai {
        SEEN
    } else {
        PERSON
    }
}

/// `Bench.sixthOf(t)`: a rating's turn's draw, on an old trial read off what was kept of the marked sixth when that says
/// which card it was.
fn sixth_of(t: &StoredTrial) -> Option<i32> {
    if t.sixth.is_some() {
        return t.sixth;
    }
    if t.hand.len() != trial_draws::OPENING + 1 {
        return None;
    }
    let turn = t.turn_draw?;
    let holds = |c: i32| t.hand.contains(&c);
    match t.drew.first().copied() {
        None => Some(turn).filter(|c| holds(*c)),
        // The marked sixth is the first drawn from 1.1.7 on, and the turn's draw before: only one of them is in the hand,
        // unless both are.
        Some(first) if !holds(turn) && holds(first) => Some(first),
        Some(first) if holds(turn) && !holds(first) => Some(turn),
        Some(_) => None,
    }
}

fn pair_of(a: usize, b: usize) -> Result<CardPair, Thrown> {
    let int = |i: usize| i32::try_from(i).expect("a card's number");
    CardPair::new(int(a.min(b)), int(a.max(b)))
}

fn held(deck: &DeckList) -> Vec<usize> {
    (0..deck.universe()).filter(|c| deck.get(*c) > 0).collect()
}

/// `Bench.pairs(deck, named)`: the named first, then the pairs most often in an opening hand together, in order.
fn pairs(deck: &DeckList, named: &[CardPair]) -> Result<Vec<CardPair>, Thrown> {
    let held = held(deck);
    let mut all: Vec<(CardPair, f64)> = Vec::new();
    for (i, a) in held.iter().enumerate() {
        for b in &held[i + 1..] {
            all.push((pair_of(*a, *b)?, deck.both_share(*a, *b, 5)));
        }
    }
    all.sort_by(|x, y| y.1.total_cmp(&x.1).then((x.0.a, x.0.b).cmp(&(y.0.a, y.0.b))));
    let mut out: Vec<CardPair> = named.iter().copied().take(PAIRS).collect();
    let common: Vec<CardPair> = all.into_iter().map(|(p, _)| p).filter(|p| !out.contains(p)).collect();
    out.extend(common);
    out.truncate(PAIRS);
    out.sort_by_key(|p| (p.a, p.b));
    Ok(out)
}

/// `Bench.swapPairs(swap, deck)`: the card and the substitute each with every other card of the deck.
fn swap_pairs(swap: &Swap, deck: &DeckList) -> Result<Vec<CardPair>, Thrown> {
    let mut out: Vec<CardPair> = Vec::new();
    for c in held(deck).into_iter().filter(|c| *c != swap.card && *c != swap.substitute) {
        out.push(pair_of(c, swap.card)?);
        out.push(pair_of(c, swap.substitute)?);
    }
    out.sort_by_key(|p| (p.a, p.b));
    Ok(out)
}

/// `Bench.sided`: a main deck after a plan, its outs taken out where it holds them, its Main Deck ins put in.
fn sided(main: &[i32], plan: &SidePlan, canon: impl Fn(CardId) -> i32, is_extra: impl Fn(CardId) -> bool) -> Vec<i32> {
    let mut cards = main.to_vec();
    for out in &plan.out {
        let id = canon(*out);
        if let Some(at) = cards.iter().position(|c| *c == id) {
            cards.remove(at);
        }
    }
    cards.extend(plan.into.iter().filter(|id| !is_extra(**id)).map(|id| canon(*id)));
    cards
}

fn turn_words(turn: Turn) -> &'static str {
    match turn {
        Turn::First => "going first",
        Turn::Second => "going second",
    }
}
