//! A slide of the deck or its guide put with the rest (`ProfileSlideDialog.kt`): a card, a group, a pile, a pair in the opening
//! hand, a payment, a swap, a play in steps, a chapter or a link, seen as it will be before it is added.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::kotlin;
use neue_core::kotlin::random::Random;
use neue_core::kotlinx::Map;
use neue_core::model::card::Card;
use neue_core::present::edit::present_edits;
use neue_core::present::guide_profile;
use neue_core::present::present_model::{DeckSnapshot, Presentation, Slide};
use neue_core::present::profile_examples::PriorCannons;
use neue_core::present::profile_plan::{ProfileInputs, ProfilePage, ProfilePoint, zone_name};
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::tokens::tokens;

use super::asked::{self, Asks, Foot, Kept};
use super::form::{Choice, Form, Hold, Wide};
use crate::library::now;
use crate::present::holder::Presentations;
use crate::present::marks;
use crate::present::service;
use crate::present::stand::{self, Cards, Look, Place};
use crate::shell::{After, App};

/// What a slide may show, by its words.
const CARD: &str = "Card choice";
const GROUP: &str = "Group";
const SPREAD: &str = "Deck spread";
const PAIR: &str = "Opening pair";
const CANNONS: &str = "Equation Cannons";
const TOTALS: &str = "Cannons totals";
const SLOT: &str = "Extra Deck example";
const SIDE: &str = "Side swap";
const SEQUENCE: &str = "Play sequence";
const CHAPTER: &str = "Guide chapter";
const LINK: &str = "Guide link";
const OPPOSING: &str = "Opposing Level or Rank";
const CANNONS_CARD: &str = "Simultaneous Equation Cannons";

/// The most a swap takes from a pile, a play has steps, and a pair has partners.
const SWAPPED: usize = 10;
const STEPS: usize = 4;
const PARTNERS: usize = 4;

/// The slide the choices make, for the page it was made from.
type Made = (ProfilePage, Result<Arc<Presentation>, String>);

struct Profile {
    p: Arc<Presentation>,
    deck: DeckSnapshot,
    book: Option<GuideBook>,
    cards: HashMap<i32, Card>,
    /// What there is to show, each with the pages it may be of.
    pages: Vec<(&'static str, Vec<ProfilePage>)>,
    /// Every payment the Extra Deck makes.
    rounds: Vec<(i32, i32)>,
    kind: usize,
    page: usize,
    base: i32,
    partners: Vec<i32>,
    hand: i32,
    /// Whether the cards' movement is shown, or the equations.
    destinations: bool,
    round: Option<(i32, i32)>,
    after: Option<(i32, i32)>,
    /// The payments a second resolution may be, for the first chosen.
    next: Vec<(i32, i32)>,
    /// The Extra Deck's cards that pay, each with the payments it is in.
    slots: Vec<(i32, Vec<(i32, i32)>)>,
    slot: usize,
    comparison: usize,
    target: i32,
    address: String,
    out: Vec<i32>,
    into: Vec<i32>,
    points: Vec<ProfilePoint>,
    /// What is written over the page's own; none while nothing is.
    title: String,
    body: Option<String>,
    cue: Option<String>,
    reveal: Option<bool>,
    made: RefCell<Option<Made>>,
}

/// Opens it over the presentation's own copy of the deck.
pub(super) fn open(app: &mut App) {
    let Some(p) = app.held::<Presentations>().and_then(Presentations::open).cloned() else { return };
    let deck = p.deck.clone().unwrap_or_else(DeckSnapshot::new);
    let book = service::book(app, deck.deck_id.as_deref());
    let cards = service::cards(app, deck.distinct());
    let mut profile = Profile {
        base: 0,
        partners: Vec::new(),
        p,
        deck,
        book,
        cards,
        pages: Vec::new(),
        rounds: Vec::new(),
        kind: 0,
        page: 0,
        hand: 5,
        destinations: false,
        round: None,
        after: None,
        next: Vec::new(),
        slots: Vec::new(),
        slot: 0,
        comparison: 0,
        target: 8,
        address: String::new(),
        out: Vec::new(),
        into: Vec::new(),
        points: Vec::new(),
        title: String::new(),
        body: None,
        cue: None,
        reveal: None,
        made: RefCell::default(),
    };
    match profile.fill() {
        Ok(()) => asked::open(app, profile),
        Err(why) => app.note(why),
    }
}

fn add(kept: &Kept<Profile>, app: &mut App) -> After {
    let profile = kept.0.borrow();
    let Ok(made) = profile.made() else { return After::Stays };
    let Some(slide) = made.slides.first().cloned() else { return After::Stays };
    let origin = profile.with(|data| data.origin(false)).ok();
    app.with(|present: &mut Presentations, _| {
        if !present.open().is_some_and(|open| Arc::ptr_eq(open, &profile.p)) {
            return;
        }
        let (at, id) = (i32::try_from(present.slide_index()).ok(), slide.id.clone());
        present.edit("Add profile slide", None, |p, _| {
            let mut p = present_edits::add_slide(p, slide, at);
            if p.deck.is_some() {
                p.profile = p.profile.or(origin);
            }
            p
        });
        present.seal();
        present.turn_to(Some(&id));
        present.selection.clear();
        present.picked.clear();
        present.writing = None;
    });
    After::Closes
}

/// Each once, in the order they come.
fn once(ids: &[i32]) -> Vec<i32> {
    let mut all = Vec::new();
    for id in ids {
        if !all.contains(id) {
            all.push(*id);
        }
    }
    all
}

fn prior((total, target): (i32, i32)) -> PriorCannons {
    PriorCannons::new(total, target)
}

fn round_name((total, target): (i32, i32)) -> String {
    format!("{total} cards   /   Level or Rank {target}")
}

impl Profile {
    /// Asked of the deck and its guide as they were kept.
    fn with<R>(&self, ask: impl FnOnce(&ProfileInputs<'_>) -> R) -> Result<R, String> {
        self.of(self.book.as_ref(), ask)
    }

    /// Asked of the deck alone, which costs nothing: a guide is stamped a chapter at a time.
    fn counted<R>(&self, ask: impl FnOnce(&ProfileInputs<'_>) -> R) -> Result<R, String> {
        self.of(None, ask)
    }

    fn of<R>(&self, book: Option<&GuideBook>, ask: impl FnOnce(&ProfileInputs<'_>) -> R) -> Result<R, String> {
        let card = |id: i32| self.cards.get(&id);
        let data = ProfileInputs::new(self.deck.clone(), book, &card).map_err(|why| why.to_string())?;
        Ok(ask(&data))
    }

    /// `shelf(data)`: what there is to show.
    fn fill(&mut self) -> Result<(), String> {
        let deck = &self.deck;
        let whole = !deck.is_empty() && deck.distinct().iter().all(|id| self.cards.contains_key(id));
        let (pages, rounds, slots, chapters) = self.with(|data| {
            let pages = if whole {
                guide_profile::outline(data, &guide_profile::Asked::new("Profile")).map(|plan| plan.pages)
            } else {
                Ok(Vec::new())
            };
            let paid = |target: i32| {
                let all = data.counts_against(target).into_iter();
                all.filter(|(_, example)| example.is_some()).map(move |(total, _)| (total, target))
            };
            let rounds: Vec<(i32, i32)> = (1..=13).flat_map(paid).collect();
            let slots = once(&data.deck.extra).into_iter().map(|card| {
                let shows = |(total, target): &&(i32, i32)| data.example(*total, *target, None, Some(card)).is_some();
                (card, rounds.iter().filter(shows).copied().collect::<Vec<_>>())
            });
            let slots: Vec<_> = slots.filter(|(_, rounds)| !rounds.is_empty()).collect();
            let chapters = data.book.iter().flat_map(|book| &book.chapters);
            let chapters: Vec<_> = chapters.filter_map(|c| guide_profile::chapter(data, &c.id).ok()).collect();
            (pages, rounds, slots, chapters)
        })?;
        let pages = pages.map_err(|(guide_profile::Unmade::Argument(why) | guide_profile::Unmade::State(why))| why)?;
        let mut kinds = Vec::new();
        for (label, layout) in [(CARD, "card"), (GROUP, "group"), (SPREAD, "spread")] {
            let own: Vec<_> = pages.iter().filter(|page| page.layout == layout).cloned().collect();
            if !own.is_empty() {
                kinds.push((label, own));
            }
        }
        if whole && deck.main.len() >= 5 && once(&deck.main).len() > 1 {
            kinds.push((PAIR, Vec::new()));
        }
        if whole {
            kinds.push((SEQUENCE, Vec::new()));
        }
        if whole && !deck.side.is_empty() && !deck.main.is_empty() {
            kinds.push((SIDE, Vec::new()));
        }
        if !rounds.is_empty() {
            kinds.extend([(CANNONS, Vec::new()), (TOTALS, Vec::new()), (SLOT, Vec::new())]);
        }
        if !chapters.is_empty() {
            kinds.push((CHAPTER, chapters));
        }
        kinds.push((LINK, vec![ProfilePage { title: "Read the guide".into(), ..ProfilePage::new("link") }]));
        (self.pages, self.rounds, self.slots) = (kinds, rounds, slots);
        self.begin();
        Ok(())
    }

    /// Every choice as each kind of slide begins with it.
    fn begin(&mut self) {
        let main = once(&self.deck.main);
        self.base = main.first().copied().unwrap_or(0);
        self.partners = main.into_iter().skip(1).take(1).collect();
        self.round = self.rounds.iter().find(|round| **round == (12, 8)).or(self.rounds.first()).copied();
        self.target = self.round.map_or(8, |(_, target)| target);
        (self.page, self.slot, self.comparison, self.hand, self.destinations) = (0, 0, 0, 5, false);
        (self.out, self.into, self.address) = (Vec::new(), Vec::new(), String::new());
        self.points = vec![ProfilePoint::new(""), ProfilePoint::new("")];
        self.follow_round();
        self.turned();
    }

    /// What a second resolution may be, for the first one chosen: those against the same Level first.
    fn follow_round(&mut self) {
        let Some(first) = self.round else { return };
        let next = self.counted(|data| {
            let all = (1..=13).flat_map(|target| (1..=100).map(move |total| (total, target)));
            let pays =
                |(total, target): &(i32, i32)| data.example(*total, *target, Some(&prior(first)), None).is_some();
            all.filter(pays).collect::<Vec<_>>()
        });
        self.next = next.unwrap_or_default();
        self.next.sort_by_key(|(_, target)| *target != first.1);
        self.after = None;
    }

    fn kind(&self) -> &'static str {
        self.pages.get(self.kind).map_or(LINK, |(kind, _)| kind)
    }

    fn name(&self, id: i32) -> String {
        self.cards.get(&id).map_or_else(|| id.to_string(), |card| card.name.clone())
    }

    /// The page the choices make, before anything is written over it.
    fn chosen(&self) -> Result<ProfilePage, String> {
        let own = |layout: &str, title: &str, label: &str| ProfilePage {
            title: title.to_string(),
            label: label.to_string(),
            ..ProfilePage::new(layout)
        };
        let page = match self.kind() {
            PAIR => {
                let cards: Vec<i32> = std::iter::once(self.base).chain(self.partners.iter().copied()).collect();
                let math = self.counted(|data| data.opening_pair(&cards, self.hand))??;
                let with = self.partners.iter().map(|id| self.name(*id)).collect::<Vec<_>>().join(" or ");
                let notes = format!(
                    "{} in the first {} of {}. {} alongside {with}. This counts the cards together, before effects.",
                    math.percent,
                    self.hand,
                    math.deck_size,
                    self.name(self.base),
                );
                let page = own("pair", "Opening both pieces", "Main Deck");
                ProfilePage { cards, zone: "M".into(), hand: Some(self.hand), notes, ..page }
            }
            CANNONS => {
                let first = self.round.ok_or("Choose an example")?;
                let asked = self.after.unwrap_or(first);
                let before = self.after.map(|_| prior(first));
                let example = self.counted(|data| data.example(asked.0, asked.1, before.as_ref(), None))?;
                let example = example.ok_or("Choose an example")?;
                let one = if self.after.is_none() { "one" } else { "the earlier" };
                let notes = format!(
                    "{} across both hands and fields at resolution. Banish two Rank {} Xyz and a Level {} Fusion. Return \
                     {one} Rank {} and the Fusion for {}.",
                    asked.0, example.rank, example.level, example.return_rank, asked.1
                );
                let (layout, title) = match (self.destinations, self.after) {
                    (true, _) => ("resolution", "Which two come back?"),
                    (false, None) => ("cannons", "Two subtractions"),
                    (false, Some(_)) => ("cannons", "A second Cannons"),
                };
                ProfilePage {
                    target: Some(asked.1),
                    total: Some(asked.0),
                    prior: before,
                    reveal: true,
                    notes,
                    ..own(layout, title, CANNONS_CARD)
                }
            }
            TOTALS => ProfilePage {
                target: Some(self.target),
                notes: "Count both hands and fields at resolution. This assumes an untouched Extra Deck.".into(),
                ..own("totals", &format!("Against Level or Rank {}", self.target), CANNONS_CARD)
            },
            SLOT => {
                let slot = self.slots.get(self.slot);
                let comparison = slot.and_then(|(_, rounds)| rounds.get(self.comparison)).copied();
                let notes = comparison
                    .map(|(total, target)| format!("Fresh Extra Deck. {total} cards against Level or Rank {target}."));
                ProfilePage {
                    cards: slot.map(|(card, _)| *card).into_iter().collect(),
                    zone: "E".into(),
                    total: comparison.map(|(total, _)| total),
                    target: comparison.map(|(_, target)| target),
                    notes: notes.unwrap_or_default(),
                    ..own("slot", &slot.map(|(card, _)| self.name(*card)).unwrap_or_default(), CANNONS_CARD)
                }
            }
            SIDE => ProfilePage {
                cards: self.into.clone(),
                points: self.out.iter().map(|id| ProfilePoint { card: Some(*id), ..ProfilePoint::new("") }).collect(),
                reveal: true,
                ..own("side", "After siding", "Side Deck")
            },
            SEQUENCE => ProfilePage { points: self.points.clone(), reveal: true, ..own("sequence", "The play", "") },
            kind => {
                let page = self.pages.get(self.kind).and_then(|(_, pages)| pages.get(self.page));
                let page = page.cloned().ok_or("Choose an example")?;
                if kind == LINK {
                    ProfilePage { address: kotlin::trim(&self.address).to_string(), ..page }
                } else {
                    page
                }
            }
        };
        Ok(page)
    }

    /// Whether its parts may come one at a time.
    fn builds(page: &ProfilePage, body: &str) -> bool {
        const ALWAYS: [&str; 7] = ["cannons", "resolution", "card", "index", "slot", "side", "sequence"];
        ALWAYS.contains(&page.layout.as_str())
            || ["group", "row", "totals"].contains(&page.layout.as_str()) && !kotlin::is_blank(body)
    }

    /// The page as it was written over.
    fn edited(&self) -> Result<ProfilePage, String> {
        let page = self.chosen()?;
        let body = self.body.clone().unwrap_or_else(|| page.body.clone());
        Ok(ProfilePage {
            title: if kotlin::is_blank(&self.title) { page.title.clone() } else { self.title.clone() },
            reveal: Self::builds(&page, &body) && self.reveal.unwrap_or(page.reveal),
            notes: self.cue.clone().unwrap_or_else(|| page.notes.clone()),
            body,
            section: String::new(),
            ..page
        })
    }

    /// The slide it makes, alone in a presentation like this one, or why it cannot be made.
    fn made(&self) -> Result<Arc<Presentation>, String> {
        let page = self.edited()?;
        let kept = self.made.borrow().as_ref().filter(|(of, _)| *of == page).map(|(_, made)| made.clone());
        if let Some(made) = kept {
            return made;
        }
        let mut random = Random::new(now());
        let slide = self.with(|data| data.make(&page, &self.p.webcam, &Map::default(), &mut random));
        let made = slide
            .and_then(|slide| slide)
            .map(|slide: Slide| Arc::new(Presentation { slides: vec![slide], ..(*self.p).clone() }));
        *self.made.borrow_mut() = Some((page, made.clone()));
        made
    }

    /// Another page chosen: what was written over the last one goes with it.
    fn turned(&mut self) {
        self.title.clear();
        (self.body, self.cue, self.reveal) = (None, None, None);
    }

    /// Something of the page chosen. Notes that say another thing for it take the place of those written.
    fn choose(&mut self, put: impl FnOnce(&mut Self)) {
        let notes = |profile: &Self| profile.chosen().map(|page| page.notes).ok();
        let before = notes(self);
        put(self);
        if self.cue.is_some() && notes(self) != before {
            self.cue = None;
        }
    }

    // ---- what each kind asks

    /// One of `all`, each by its words.
    fn menu<T: Clone + PartialEq + 'static>(
        (form, kept): (&mut Form, &Kept<Self>),
        name: &str,
        (all, now): (&[T], Option<&T>),
        words: impl Fn(&T) -> String,
        put: impl Fn(&mut Self, &T) + 'static,
    ) -> Hold {
        let put = Rc::new(put);
        let one = |value: &T| {
            let (put, own) = (Rc::clone(&put), value.clone());
            let deed = kept.does(move |profile: &mut Self| profile.choose(|profile| put(profile, &own)));
            Choice { label: words(value), chosen: Some(value) == now, deed: Rc::new(deed) }
        };
        form.menu(name, all.iter().map(one).collect())
    }

    fn pair(&self, form: &mut Form, kept: &Kept<Self>) {
        let main = once(&self.deck.main);
        let name = |id: &i32| self.name(*id);
        let own = main.clone();
        let first = Self::menu((form, kept), "First card", (&main, Some(&self.base)), name, move |profile, id| {
            profile.base = *id;
            profile.partners.retain(|it| it != id);
            if profile.partners.is_empty() {
                profile.partners.extend(own.iter().find(|it| *it != id));
            }
        });
        form.part("First card", None, vec![first]);
        let mut holds = Vec::new();
        for (i, partner) in self.partners.iter().enumerate() {
            let free = |id: &&i32| **id != self.base && (*id == partner || !self.partners.contains(id));
            let others: Vec<i32> = main.iter().filter(free).copied().collect();
            let menu = Self::menu((form, kept), "Partner", (&others, Some(partner)), name, move |profile, id| {
                profile.partners[i] = *id;
            });
            let mut line = vec![(menu, Wide::Rest)];
            if self.partners.len() > 1 {
                let gone = form.word(
                    "Remove",
                    kept.does(move |profile: &mut Self| profile.choose(|profile| _ = profile.partners.remove(i))),
                );
                line.push((Hold::Flow(vec![gone]), Wide::Own));
            }
            holds.push(Hold::Along(line));
        }
        let other = main.iter().find(|id| **id != self.base && !self.partners.contains(id)).copied();
        if let Some(other) = other.filter(|_| self.partners.len() < PARTNERS) {
            let add = form.word(
                "Add partner",
                kept.does(move |profile: &mut Self| profile.choose(|profile| profile.partners.push(other))),
            );
            holds.push(Hold::Flow(vec![add]));
        }
        form.part("With any of", None, holds);
        if self.deck.main.len() >= 6 {
            let one = |hand: i32| {
                let deed = kept.does(move |profile: &mut Self| profile.choose(|profile| profile.hand = hand));
                Choice { label: hand.to_string(), chosen: self.hand == hand, deed: Rc::new(deed) }
            };
            let seen = form.one(vec![one(5), one(6)]);
            form.part("Cards seen", None, vec![seen]);
        }
    }

    fn cannons(&self, form: &mut Form, kept: &Kept<Self>) {
        let one = |on: bool, label: &str| {
            let deed = kept.does(move |profile: &mut Self| profile.choose(|profile| profile.destinations = on));
            Choice { label: label.to_string(), chosen: self.destinations == on, deed: Rc::new(deed) }
        };
        let ways = form.one(vec![one(false, "Equations"), one(true, "Card movement")]);
        form.part("Show", None, vec![ways]);
        let name = |round: &(i32, i32)| round_name(*round);
        let rounds = (&self.rounds[..], self.round.as_ref());
        let first = Self::menu((form, kept), "First resolution", rounds, name, |profile, round| {
            profile.round = Some(*round);
            profile.follow_round();
        });
        form.part("First resolution", None, vec![first]);
        if self.next.is_empty() {
            return;
        }
        let all: Vec<_> = std::iter::once(None).chain(self.next.iter().copied().map(Some)).collect();
        let name = |round: &Option<(i32, i32)>| round.map_or("Show only the first".to_string(), round_name);
        let second =
            Self::menu((form, kept), "Second resolution", (&all, Some(&self.after)), name, |profile, round| {
                profile.after = *round;
            });
        form.part("With one Xyz still banished", None, vec![second]);
    }

    fn slots(&self, form: &mut Form, kept: &Kept<Self>) {
        let all: Vec<usize> = (0..self.slots.len()).collect();
        let name = |at: &usize| self.name(self.slots[*at].0);
        let card = Self::menu((form, kept), "Extra Deck card", (&all, Some(&self.slot)), name, |profile, at| {
            if profile.slot != *at {
                (profile.slot, profile.comparison) = (*at, 0);
            }
        });
        form.part("Extra Deck card", None, vec![card]);
        let rounds = self.slots.get(self.slot).map_or(&[][..], |(_, rounds)| rounds);
        let all: Vec<usize> = (0..rounds.len()).collect();
        let name = |at: &usize| round_name(rounds[*at]);
        let now = (&all[..], Some(&self.comparison));
        let paid = Self::menu((form, kept), "Payment and return", now, name, |profile, at| profile.comparison = *at);
        form.part("Payment and return", None, vec![paid]);
    }

    /// The cards a swap takes from one pile.
    fn swapped(
        &self,
        (form, kept): (&mut Form, &Kept<Self>),
        label: &str,
        pile: &[i32],
        of: fn(&mut Self) -> &mut Vec<i32>,
        taken: &[i32],
    ) {
        let mut rest = pile.to_vec();
        for id in taken {
            if let Some(at) = rest.iter().position(|it| it == id) {
                rest.remove(at);
            }
        }
        let rest = once(&rest);
        let name = |id: &i32| self.name(*id);
        let mut holds = Vec::new();
        for (i, id) in taken.iter().enumerate() {
            let all = once(&[&[*id], &rest[..]].concat());
            let menu = Self::menu((form, kept), label, (&all, Some(id)), name, move |profile, id| of(profile)[i] = *id);
            let gone = form.word("Remove", kept.does(move |profile: &mut Self| _ = of(profile).remove(i)));
            holds.push(Hold::Along(vec![(menu, Wide::Rest), (Hold::Flow(vec![gone]), Wide::Own)]));
        }
        if !rest.is_empty() && taken.len() < SWAPPED {
            let one = |id: &i32| {
                let id = *id;
                let deed = kept.does(move |profile: &mut Self| of(profile).push(id));
                Choice { label: self.name(id), chosen: false, deed: Rc::new(deed) }
            };
            holds.push(form.valued(label, "Add a card".into(), rest.iter().map(one).collect()));
        }
        form.part(&format!("{label}    {}", taken.len()), None, holds);
    }

    fn sequence(&self, form: &mut Form, kept: &Kept<Self>) {
        let cards: Vec<Option<i32>> = std::iter::once(None).chain(self.deck.distinct().into_iter().map(Some)).collect();
        for (i, point) in self.points.iter().enumerate() {
            let name = |id: &Option<i32>| id.map_or("No picture".to_string(), |id| self.name(id));
            let label = format!("Card in step {}", i + 1);
            let card = Self::menu((form, kept), &label, (&cards, Some(&point.card)), name, move |profile, id| {
                profile.points[i].card = *id;
            });
            let mut field = |said: &str, none: &'static str, set: fn(&mut ProfilePoint, &str)| {
                form.field(
                    None,
                    said,
                    none,
                    kept.puts(move |profile: &mut Self, words: &str| {
                        set(&mut profile.points[i], words);
                    }),
                )
            };
            let mut holds = vec![
                card,
                field(&point.title, "Short heading", |p, v| p.title = v.into()),
                field(&point.detail, "What changes", |p, v| p.detail = v.into()),
                field(&point.value, "Optional figure", |p, v| p.value = v.into()),
            ];
            if self.points.len() > 2 {
                let gone = kept.does(move |profile: &mut Self| _ = profile.points.remove(i));
                holds.push(Hold::Flow(vec![form.word("Remove step", gone)]));
            }
            form.part(&format!("Step {}", i + 1), None, holds);
        }
        if self.points.len() < STEPS {
            let add = kept.does(|profile: &mut Self| profile.points.push(ProfilePoint::new("")));
            let add = form.word("Add step", add);
            form.alone(vec![Hold::Flow(vec![add])]);
        }
    }

    fn asks(&self, form: &mut Form, kept: &Kept<Self>) {
        match self.kind() {
            PAIR => self.pair(form, kept),
            CANNONS => self.cannons(form, kept),
            TOTALS => {
                let targets = once(&self.rounds.iter().map(|(_, target)| *target).collect::<Vec<_>>());
                let now = (&targets[..], Some(&self.target));
                let menu =
                    Self::menu((form, kept), OPPOSING, now, ToString::to_string, |profile, v| profile.target = *v);
                form.part(OPPOSING, None, vec![menu]);
            }
            SLOT => self.slots(form, kept),
            SIDE => {
                self.swapped((form, kept), "Out of Main", &self.deck.main, |profile| &mut profile.out, &self.out);
                self.swapped((form, kept), "In from Side", &self.deck.side, |profile| &mut profile.into, &self.into);
            }
            SEQUENCE => self.sequence(form, kept),
            LINK => {
                let set = kept.puts(|profile: &mut Self, words: &str| profile.address = words.to_string());
                let field = form.field(Some("Link for the QR code"), &self.address, "https://", set);
                form.alone(vec![field]);
            }
            kind => {
                let pages = self.pages.get(self.kind).map_or(&[][..], |(_, pages)| pages);
                let all: Vec<usize> = (0..pages.len()).collect();
                let name = |at: &usize| {
                    let page = &pages[*at];
                    match kind {
                        SPREAD => zone_name(&page.zone).to_string(),
                        CARD => format!("{}   /   {}", zone_name(&page.zone), page.title),
                        GROUP => format!("{}   /   {}", page.title, page.label),
                        _ => page.title.clone(),
                    }
                };
                let menu = Self::menu((form, kept), "Source", (&all, Some(&self.page)), name, |profile, at| {
                    if profile.page != *at {
                        profile.page = *at;
                        profile.turned();
                    }
                });
                form.part(if kind == CHAPTER { "Chapter" } else { "From the deck" }, None, vec![menu]);
            }
        }
    }
}

impl Asks for Profile {
    fn title(&self) -> String {
        "Profile slide".into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let line = if self.p.deck.is_none() {
            "Add a scannable link. A deck profile also includes cards, groups and examples."
        } else {
            "Using the list saved with this presentation."
        };
        Some(line.into())
    }

    fn width(&self) -> f32 {
        970.0
    }

    fn form(&self, kept: &Kept<Self>, _: &App) -> Form {
        let mut form = Form::default();
        let all: Vec<usize> = (0..self.pages.len()).collect();
        let name = |at: &usize| self.pages[*at].0.to_string();
        let kinds = Self::menu((&mut form, kept), "Profile slide", (&all, Some(&self.kind)), name, |profile, at| {
            if profile.kind != *at {
                profile.kind = *at;
                profile.begin();
            }
        });
        form.part("Show", None, vec![kinds]);
        self.asks(&mut form, kept);
        let Ok(page) = self.chosen() else { return form };
        let title = kept.puts(|profile: &mut Self, words: &str| profile.title = words.to_string());
        let title = form.field(Some("Title"), &self.title, &page.title, title);
        form.alone(vec![title]);
        let body = self.body.clone().unwrap_or_else(|| page.body.clone());
        if page.layout != "index" {
            let set = kept.puts(|profile: &mut Self, words: &str| profile.body = Some(words.to_string()));
            let body = form.notes(&body, "One decision or reason", set);
            form.part("On the slide", None, vec![body]);
        }
        if Self::builds(&page, &body) {
            let on = self.reveal.unwrap_or(page.reveal);
            let set = kept.sets(|profile: &mut Self, on: bool| profile.reveal = Some(on));
            let steps = form.switch("Reveal in steps", None, on, set);
            form.alone(vec![steps]);
        }
        form.beneath();
        let cue = self.cue.clone().unwrap_or_else(|| page.notes.clone());
        let set = kept.puts(|profile: &mut Self, words: &str| profile.cue = Some(words.to_string()));
        let cue = form.notes(&cue, "What to say or show", set);
        form.part("Speaker notes", None, vec![cue]);
        form
    }

    fn foot(&self, _: &App) -> Vec<Foot<Self>> {
        let why = self.made().err();
        vec![Foot::new("Cancel", None), Foot::new("Add slide", Some(add)).first(why.as_deref())]
    }

    fn beside(&self, kit: &Kit, app: &App, width: i32) -> Option<Node> {
        let made = match self.made() {
            Ok(made) => made,
            Err(why) => return Some(kit.words(&why, false, true).outside(vec![Modifier::Width(width)])),
        };
        Some(preview(kit, app, &made, width))
    }
}

/// The one slide of `p`, `width` pixels wide, with its edge.
pub(super) fn preview(kit: &Kit, app: &App, p: &Arc<Presentation>, width: i32) -> Node {
    let Some(present) = app.held::<Presentations>() else { return Node::space() };
    let size = (width, stand::high(width));
    let cards = Cards::new(kit, app, present, Place::Dialog, p);
    let slide = marks::edged(kit, stand::node(&cards, p, 0, size, &Look::default()), size, false);
    Node::column(kit.px(tokens().grid.line as f32), Bias::START, vec![slide])
}
