//! `core/duel/effects/goldfish/TargetDraft.kt`: a target as the target editor holds it, a section a place with the
//! cards, kinds and words it needs, and what the editor cannot show kept as it was written.
//!
//! Parity lane: `goldfish-board`.

use crate::ai::take;
use crate::duel::effects::card_script::{CardFrame, CardType, Filter, filter};
use crate::kotlin;

use super::end_board::{BoardCond, EndBoard, board_cond};
use super::goldfish_result::MOST_CONDITIONS;

/// What a card is called.
pub type Name<'a> = &'a dyn Fn(i32) -> String;

/// `BoardPlace`: where a section's cards end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardPlace {
    /// `FIELD`.
    Field,
    /// `HAND`.
    Hand,
    /// `GY`.
    Gy,
    /// `BANISHED`.
    Banished,
}

impl BoardPlace {
    /// Every place, in its declared order.
    pub const ENTRIES: [Self; 4] = [Self::Field, Self::Hand, Self::Gy, Self::Banished];

    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Field => "On the field",
            Self::Hand => "Held in hand",
            Self::Gy => "In the GY",
            Self::Banished => "Banished",
        }
    }
}

/// `NeedKind`: a kind of card the editor offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeedKind {
    /// `EXTRA_MONSTER`.
    ExtraMonster,
    /// `FUSION`.
    Fusion,
    /// `SYNCHRO`.
    Synchro,
    /// `XYZ`.
    Xyz,
    /// `LINK`.
    Link,
    /// `MONSTER`.
    Monster,
    /// `SPELL`.
    Spell,
    /// `TRAP`.
    Trap,
    /// `ANY`.
    Any,
}

impl NeedKind {
    /// Every kind, in its declared order.
    pub const ENTRIES: [Self; 9] = [
        Self::ExtraMonster,
        Self::Fusion,
        Self::Synchro,
        Self::Xyz,
        Self::Link,
        Self::Monster,
        Self::Spell,
        Self::Trap,
        Self::Any,
    ];

    /// `EXTRA_FRAMES`.
    pub const EXTRA_FRAMES: [CardFrame; 4] = [CardFrame::Fusion, CardFrame::Synchro, CardFrame::Xyz, CardFrame::Link];

    /// `words` for one, `plural` for more.
    #[must_use]
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::ExtraMonster => ("Extra Deck monster", "Extra Deck monsters"),
            Self::Fusion => ("Fusion Monster", "Fusion Monsters"),
            Self::Synchro => ("Synchro Monster", "Synchro Monsters"),
            Self::Xyz => ("Xyz Monster", "Xyz Monsters"),
            Self::Link => ("Link Monster", "Link Monsters"),
            Self::Monster => ("monster", "monsters"),
            Self::Spell => ("Spell", "Spells"),
            Self::Trap => ("Trap", "Traps"),
            Self::Any => ("card", "cards"),
        }
    }

    /// `filter`.
    #[must_use]
    pub fn filter(self) -> Filter {
        let frame = |frame| Filter::Frame(filter::Frame { frame });
        let kind = |type_| Filter::Kind(filter::Kind { type_, sub: None });
        match self {
            Self::ExtraMonster => {
                Filter::AnyOf(filter::AnyOf { any: Self::EXTRA_FRAMES.iter().map(|f| frame(*f)).collect() })
            }
            Self::Fusion => frame(CardFrame::Fusion),
            Self::Synchro => frame(CardFrame::Synchro),
            Self::Xyz => frame(CardFrame::Xyz),
            Self::Link => frame(CardFrame::Link),
            Self::Monster => kind(CardType::Monster),
            Self::Spell => kind(CardType::Spell),
            Self::Trap => kind(CardType::Trap),
            Self::Any => Filter::Any,
        }
    }

    /// `offered(place)`.
    #[must_use]
    pub fn offered(place: BoardPlace) -> &'static [Self] {
        match place {
            BoardPlace::Field => &[
                Self::ExtraMonster,
                Self::Fusion,
                Self::Synchro,
                Self::Xyz,
                Self::Link,
                Self::Monster,
                Self::Spell,
                Self::Trap,
            ],
            BoardPlace::Hand | BoardPlace::Gy | BoardPlace::Banished => {
                &[Self::Monster, Self::Spell, Self::Trap, Self::Any]
            }
        }
    }

    /// `of(f)`: the kind a filter is, if it is one.
    #[must_use]
    pub fn of(f: &Filter) -> Option<Self> {
        Self::ENTRIES.into_iter().find(|k| k.filter() == *f)
    }
}

/// `Needed`: a card by name, a kind, or a word names hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Needed {
    /// `Card`.
    Card(i32),
    /// `Kind`.
    Kind(NeedKind),
    /// `Word`.
    Word(String),
}

impl Needed {
    /// `filter`.
    #[must_use]
    pub fn filter(&self) -> Filter {
        match self {
            Self::Card(card) => Filter::Name(filter::Name { card: *card }),
            Self::Kind(k) => k.filter(),
            Self::Word(word) => Filter::NameHas(filter::NameHas { word: word.clone() }),
        }
    }

    /// `of(f)`: none for a filter the editor has no control for.
    #[must_use]
    pub fn of(f: &Filter) -> Option<Self> {
        match f {
            Filter::Name(n) => Some(Self::Card(n.card)),
            Filter::NameHas(w) => Some(Self::Word(w.word.clone())),
            _ => NeedKind::of(f).map(Self::Kind),
        }
    }
}

/// `Need`: what, and how many.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    /// `what`.
    pub what: Needed,
    /// `n`.
    pub n: i32,
}

/// `DraftSection`: a place's needs, all of them or any one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DraftSection {
    /// `needs`.
    pub needs: Vec<Need>,
    /// `anyOne`.
    pub any_one: bool,
}

/// `TargetDraft`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TargetDraft {
    /// `name`.
    pub name: String,
    /// `field`.
    pub field: DraftSection,
    /// `hand`.
    pub hand: DraftSection,
    /// `gy`.
    pub gy: DraftSection,
    /// `banished`.
    pub banished: DraftSection,
    /// `set`.
    pub set: i32,
    /// `interruptions`.
    pub interruptions: i32,
    /// `kept`: conditions the editor cannot show, kept as they are.
    pub kept: Vec<BoardCond>,
}

/// `TargetDraft.MOST`: the most of one thing a target asks for.
pub const MOST: i32 = 5;

impl TargetDraft {
    /// `section(p)`.
    #[must_use]
    pub fn section(&self, p: BoardPlace) -> &DraftSection {
        match p {
            BoardPlace::Field => &self.field,
            BoardPlace::Hand => &self.hand,
            BoardPlace::Gy => &self.gy,
            BoardPlace::Banished => &self.banished,
        }
    }

    /// `with(p, s)`.
    #[must_use]
    pub fn with(mut self, p: BoardPlace, s: DraftSection) -> Self {
        *match p {
            BoardPlace::Field => &mut self.field,
            BoardPlace::Hand => &mut self.hand,
            BoardPlace::Gy => &mut self.gy,
            BoardPlace::Banished => &mut self.banished,
        } = s;
        self
    }

    /// `add(p, what)`: one more of it, never past [`MOST`].
    #[must_use]
    pub fn add(&self, p: BoardPlace, what: &Needed) -> Self {
        let mut s = self.section(p).clone();
        match s.needs.iter_mut().find(|n| n.what == *what) {
            Some(n) => n.n = n.n.wrapping_add(1).min(MOST),
            None => s.needs.push(Need { what: what.clone(), n: 1 }),
        }
        self.clone().with(p, s)
    }

    /// `count(p, what, n)`: `n` of it, none taking it out; one need left is no choice.
    #[must_use]
    pub fn count(&self, p: BoardPlace, what: &Needed, n: i32) -> Self {
        let mut s = self.section(p).clone();
        if n <= 0 {
            s.needs.retain(|x| x.what != *what);
        } else {
            for x in s.needs.iter_mut().filter(|x| x.what == *what) {
                x.n = n.min(MOST);
            }
        }
        s.any_one = s.any_one && s.needs.len() >= 2;
        self.clone().with(p, s)
    }

    /// `remove(p, what)`.
    #[must_use]
    pub fn remove(&self, p: BoardPlace, what: &Needed) -> Self {
        self.count(p, what, 0)
    }

    /// `anyOne(p, on)`.
    #[must_use]
    pub fn any_one(&self, p: BoardPlace, on: bool) -> Self {
        let mut s = self.section(p).clone();
        s.any_one = on && s.needs.len() >= 2;
        self.clone().with(p, s)
    }

    /// `conditions`: how many the target would hold.
    #[must_use]
    pub fn conditions(&self) -> usize {
        let each = BoardPlace::ENTRIES.iter().map(|p| {
            let s = self.section(*p);
            if s.any_one && s.needs.len() >= 2 { 1 } else { s.needs.len() }
        });
        each.sum::<usize>() + usize::from(self.set > 0) + usize::from(self.interruptions > 0) + self.kept.len()
    }

    /// `problem()`: why it cannot be kept.
    #[must_use]
    pub fn problem(&self) -> Option<String> {
        let n = self.conditions();
        if n == 0 {
            return Some(
                "Say what the end board must hold: a card on the field, a set card, an interruption…".to_string(),
            );
        }
        (n > MOST_CONDITIONS).then(|| format!("At most {MOST_CONDITIONS} conditions a target ({n} here)."))
    }

    /// `conds()`: the target's conditions.
    #[must_use]
    pub fn conds(&self) -> Vec<BoardCond> {
        let mut out: Vec<BoardCond> = Vec::new();
        for p in BoardPlace::ENTRIES {
            let s = self.section(p);
            let each: Vec<BoardCond> = s.needs.iter().map(|n| cond(p, n)).collect();
            if s.any_one && each.len() >= 2 {
                out.push(BoardCond::AnyOf(board_cond::AnyOf { any: each }));
            } else {
                out.extend(each);
            }
        }
        if self.set > 0 {
            out.push(BoardCond::SetCards(board_cond::Count { n: self.set }));
        }
        if self.interruptions > 0 {
            out.push(BoardCond::Interruptions(board_cond::Count { n: self.interruptions }));
        }
        out.extend(self.kept.iter().cloned());
        out
    }

    /// `board(id, deck, by, at, cardName)`: the target to keep, named for what it asks when it has no name.
    #[must_use]
    pub fn board(&self, id: &str, deck: &str, by: &str, at: i64, card_name: Name<'_>) -> EndBoard {
        let name = kotlin::trim(&self.name);
        let name = if kotlin::is_blank(name) { self.suggested_name(card_name) } else { name.to_string() };
        EndBoard {
            id: id.to_string(),
            name: take(&name, 120),
            deck: deck.to_string(),
            all: self.conds(),
            by: by.to_string(),
            at,
        }
    }

    /// `suggestedName(cardName)`.
    #[must_use]
    pub fn suggested_name(&self, card_name: Name<'_>) -> String {
        let mut parts: Vec<String> = self.field.needs.iter().map(|n| need_words(n, card_name)).collect();
        if self.interruptions > 0 {
            parts.push(format!(
                "{} interruption{}",
                self.interruptions,
                if self.interruptions == 1 { "" } else { "s" }
            ));
        }
        if self.set > 0 {
            parts.push(format!("{} set", self.set));
        }
        for (s, end) in [(&self.hand, " in hand"), (&self.gy, " in GY"), (&self.banished, " banished")] {
            parts.extend(s.needs.iter().map(|n| need_words(n, card_name) + end));
        }
        let joint = if self.field.any_one { " or " } else { " + " };
        let more = if parts.len() > 3 { " …" } else { "" };
        parts.truncate(3);
        let said = parts.join(joint);
        (if kotlin::is_blank(&said) { "End board".to_string() } else { said }) + more
    }

    /// `of(b)`: a target opened in the editor, what no control shows kept.
    #[must_use]
    pub fn of(board: &EndBoard) -> Self {
        let mut d = Self { name: board.name.clone(), ..Self::default() };
        let mut kept: Vec<BoardCond> = Vec::new();
        for c in &board.all {
            match c {
                BoardCond::SetCards(x) if d.set == 0 && (1..=MOST).contains(&x.n) => d.set = x.n,
                BoardCond::Interruptions(x) if d.interruptions == 0 && (1..=MOST).contains(&x.n) => {
                    d.interruptions = x.n;
                }
                BoardCond::AnyOf(a) => match any_of(&a.any) {
                    Some((place, needs)) if d.section(place).needs.is_empty() => {
                        d = d.with(place, DraftSection { needs, any_one: true });
                    }
                    _ => kept.push(c.clone()),
                },
                _ => match need(c) {
                    Some((p, n)) if !d.section(p).any_one && d.section(p).needs.iter().all(|x| x.what != n.what) => {
                        let mut s = d.section(p).clone();
                        s.needs.push(n);
                        d = d.with(p, s);
                    }
                    _ => kept.push(c.clone()),
                },
            }
        }
        Self { kept, ..d }
    }
}

/// A choice of needs all in one place, each once: what one section can show.
fn any_of(any: &[BoardCond]) -> Option<(BoardPlace, Vec<Need>)> {
    let each: Vec<(BoardPlace, Need)> = any.iter().map(need).collect::<Option<_>>()?;
    let place = each.first()?.0;
    let needs: Vec<Need> = each.iter().map(|(_, n)| n.clone()).collect();
    let apart = needs.iter().enumerate().all(|(i, n)| needs[..i].iter().all(|x| x.what != n.what));
    (each.len() >= 2 && each.iter().all(|(p, _)| *p == place) && apart).then_some((place, needs))
}

/// `cond(p, need)`.
#[must_use]
pub fn cond(p: BoardPlace, need: &Need) -> BoardCond {
    let m = board_cond::Matched { where_: need.what.filter(), n: need.n };
    match p {
        BoardPlace::Field => BoardCond::Controls(m),
        BoardPlace::Hand => BoardCond::Holds(m),
        BoardPlace::Gy => BoardCond::InGy(m),
        BoardPlace::Banished => BoardCond::Banished(m),
    }
}

/// `need(c)`: a condition as a need of a place, none for one the editor cannot show.
#[must_use]
pub fn need(c: &BoardCond) -> Option<(BoardPlace, Need)> {
    let (p, m) = match c {
        BoardCond::Controls(m) => (BoardPlace::Field, m),
        BoardCond::Holds(m) => (BoardPlace::Hand, m),
        BoardCond::InGy(m) => (BoardPlace::Gy, m),
        BoardCond::Banished(m) => (BoardPlace::Banished, m),
        _ => return None,
    };
    let what = Needed::of(&m.where_)?;
    (1..=MOST).contains(&m.n).then_some((p, Need { what, n: m.n }))
}

/// `needWords(need, cardName)`.
#[must_use]
pub fn need_words(need: &Need, card_name: Name<'_>) -> String {
    let n = need.n;
    match &need.what {
        Needed::Card(c) if n == 1 => card_name(*c),
        Needed::Card(c) => format!("{n} × {}", card_name(*c)),
        Needed::Kind(k) => format!("{n} {}", if n == 1 { k.words().0 } else { k.words().1 }),
        Needed::Word(w) => format!("{n} “{w}” card{}", if n == 1 { "" } else { "s" }),
    }
}
