//! What the app has counted of how a deck is played: the openings the Mapper found and how often a hand holds each, the person's own
//! decisions the misplay finder judged, and their games. It weighs the parts ([`Counted::weigh`]), rates what a game measures
//! ([`Counted::readings`]) and tells a unit where to begin ([`Counted::facts`]). Nothing of an exam is in it.
//!
//! What was not counted is left as it was: a deck nobody has mapped or played is weighed by its field's shares alone.

use super::competency::Reading;
use super::parts::{DECISIONS, FIELD, GUIDE, LINES, MATCHUP, Part, SIDING, Starter};
use super::proved;
use super::worth::{self, Mistakes, RARE};
use crate::ai::long_to_double;
use crate::ai::playbook::playbook::{Kind, Play};
use crate::ai::round_to_int;
use crate::kotlin;

/// So many openings are parts of their own, those a hand holds most often.
pub const OPENINGS: usize = 8;
/// So many of the person's dearest mistakes a unit is shown.
pub const SHOWN: usize = 5;

/// An opening: cards that reach a board from a hand by themselves.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Opening {
    /// Its cards, by their printed names.
    pub cards: Vec<String>,
    /// The share of hands that hold it.
    pub share: f64,
    /// Whether the cards reach something together that neither reaches alone.
    pub together: bool,
}

impl Opening {
    /// Its cards as one word for a part's id: their names, in their own order whatever order they came in.
    #[must_use]
    pub fn id(&self) -> String {
        let mut names: Vec<String> = self.cards.iter().map(|c| kotlin::lowercase(kotlin::trim(c))).collect();
        names.sort_by(|a, b| kotlin::compare(a, b));
        names.join(" + ")
    }

    /// Whether `p` is a line of this deck's own that begins with it: its hand holds all its cards.
    #[must_use]
    pub fn begins(&self, p: &Play) -> bool {
        let needs = |c: &String| p.needs.iter().any(|n| kotlin::equals_ignore_case(kotlin::trim(n), kotlin::trim(c)));
        p.kind == Kind::Line
            && kotlin::is_blank(&p.against_id)
            && !self.cards.is_empty()
            && self.cards.iter().all(needs)
    }
}

/// A decision of the person's own that the misplay finder judged.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Decided {
    /// The game.
    pub game: String,
    /// The deck across, by its id; empty where it is no deck of the field.
    pub against: String,
    /// The points of win chance it gave up, where it was a mistake; none where it was not.
    pub gave_up: Option<f64>,
    /// What was played, and what was better.
    pub words: String,
    /// When it was played.
    pub at: i64,
}

/// A game of the person's.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Game {
    /// The deck across, by its id.
    pub against: String,
    /// Whether it was won.
    pub won: bool,
    /// Whether it was played after siding.
    pub sided: bool,
    /// When.
    pub at: i64,
}

/// All of it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Counted {
    /// The openings.
    pub openings: Vec<Opening>,
    /// The judged decisions.
    pub decisions: Vec<Decided>,
    /// The games.
    pub games: Vec<Game>,
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

fn percent(x: f64) -> String {
    format!("{} %", round_to_int(x * 100.0))
}

impl Counted {
    /// The openings that are parts: the most frequent first, none that hardly ever comes up, and no pair whose one card opens by
    /// itself unless they do more together.
    #[must_use]
    pub fn parts(&self) -> Vec<&Opening> {
        let alone = |c: &String| self.openings.iter().any(|o| o.cards.len() == 1 && o.cards.contains(c));
        let more = |o: &&Opening| o.cards.len() == 1 || o.together || !o.cards.iter().any(alone);
        let mut out: Vec<&Opening> =
            self.openings.iter().filter(|o| o.share.is_finite() && o.share >= RARE).filter(more).collect();
        out.sort_by(|a, b| b.share.total_cmp(&a.share).then_with(|| kotlin::compare(&a.id(), &b.id())));
        out.truncate(OPENINGS);
        out
    }

    /// The same, as the parts are derived from them.
    #[must_use]
    pub fn starters(&self) -> Vec<Starter> {
        let one = |o: &Opening| Starter { id: o.id(), name: o.cards.join(" and "), share: o.share.min(1.0) };
        self.parts().into_iter().map(one).collect()
    }

    /// The opening a part is of.
    #[must_use]
    pub fn opening(&self, part: &Part) -> Option<&Opening> {
        self.openings.iter().find(|o| part.kind == LINES && o.id() == part.target)
    }

    fn against<'a>(&'a self, id: Option<&'a str>) -> impl Iterator<Item = &'a Decided> {
        self.decisions.iter().filter(move |d| id.is_none_or(|id| d.against == id))
    }

    /// The mistakes made against a deck, or all of them.
    #[must_use]
    pub fn mistakes(&self, id: Option<&str>) -> Mistakes {
        self.against(id).filter_map(|d| d.gave_up).fold(Mistakes::default(), Mistakes::and)
    }

    /// Of the reviewed games, the share a mistake was made in; none where none was reviewed.
    #[must_use]
    pub fn erring(&self) -> Option<f64> {
        let games = crate::ai::distinct(self.decisions.iter().map(|d| d.game.clone()));
        let erred = |g: &&String| self.decisions.iter().any(|d| d.game == **g && d.gave_up.is_some());
        let n = i64::from(count(games.len()));
        (n > 0).then(|| long_to_double(i64::from(count(games.iter().filter(erred).count()))) / long_to_double(n))
    }

    /// `parts` weighed: how often it comes up, by the matchup's share, by what a mistake there costs. A chapter weighs what the
    /// part it teaches does, `chapters` saying which.
    #[must_use]
    pub fn weigh(&self, parts: &[Part], chapters: &[(String, String)]) -> Vec<Part> {
        let of = |p: &Part| match p.kind.as_str() {
            FIELD | MATCHUP | SIDING => worth::weight(1.0, p.weight, self.mistakes(Some(&p.target))),
            DECISIONS => self.erring().map_or(p.weight, |often| worth::weight(often, 1.0, self.mistakes(None))),
            _ => p.weight,
        };
        let mut out: Vec<Part> = parts.iter().map(|p| Part { weight: of(p), ..p.clone() }).collect();
        let weights: Vec<(String, f64)> = out.iter().map(|p| (p.id.clone(), p.weight)).collect();
        for p in out.iter_mut().filter(|p| p.kind == GUIDE) {
            let teaches = chapters.iter().find(|(chapter, _)| *chapter == p.target).map(|(_, part)| part);
            if let Some((_, w)) = weights.iter().find(|(id, _)| Some(id) == teaches) {
                p.weight = *w;
            }
        }
        out
    }

    /// What the person's own play says of a part: games against a deck, those after siding for its siding, and the decisions
    /// played without a mistake.
    #[must_use]
    pub fn readings(&self, part: &Part) -> Vec<Reading> {
        let games = |which: &dyn Fn(&Game) -> bool| {
            let of: Vec<&Game> = self.games.iter().filter(|g| which(g)).collect();
            let at = of.iter().map(|g| g.at).max().unwrap_or(0);
            proved::games(count(of.iter().filter(|g| g.won).count()), count(of.len()), at)
        };
        let decided = |id: Option<&str>| {
            let of: Vec<&Decided> = self.against(id).collect();
            let at = of.iter().map(|d| d.at).max().unwrap_or(0);
            proved::played(count(of.iter().filter(|d| d.gave_up.is_some()).count()), count(of.len()), at)
        };
        let id = part.target.as_str();
        match part.kind.as_str() {
            DECISIONS => decided(None).into_iter().collect(),
            MATCHUP => games(&|g| g.against == id).into_iter().chain(decided(Some(id))).collect(),
            SIDING => games(&|g| g.against == id && g.sided).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The person's dearest mistakes against a deck, or of all, in words.
    #[must_use]
    pub fn dearest(&self, id: Option<&str>) -> Vec<String> {
        let mut of: Vec<(&Decided, f64)> = self.against(id).filter_map(|d| Some((d, d.gave_up?))).collect();
        of.retain(|(_, points)| points.is_finite());
        of.sort_by(|(a, x), (b, y)| y.total_cmp(x).then(b.at.cmp(&a.at)));
        let one = |(d, points): &(&Decided, f64)| {
            format!("{} (about {} points of win chance)", d.words, round_to_int(*points))
        };
        of.iter().take(SHOWN).map(one).collect()
    }

    /// What was counted of a part, each a line for its unit.
    #[must_use]
    pub fn facts(&self, part: &Part) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(o) = self.opening(part) {
            out.push(format!("A hand holds {} in {} of opening hands.", o.cards.join(" and "), percent(o.share)));
        }
        let id = match part.kind.as_str() {
            DECISIONS => None,
            MATCHUP | SIDING | FIELD => Some(part.target.as_str()),
            _ => return out,
        };
        out.extend(self.mistakes(id).words().map(|w| format!("The owner made {w}.")));
        if part.kind != FIELD {
            out.extend(self.readings(part).into_iter().map(|r| format!("{}.", r.source)));
            out.extend(self.dearest(id).into_iter().map(|w| format!("A mistake to learn from: {w}")));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::parts::{self, WebDeck};
    use super::*;

    fn opening(cards: &[&str], share: f64, together: bool) -> Opening {
        Opening { cards: cards.iter().map(ToString::to_string).collect(), share, together }
    }

    fn decided(game: &str, against: &str, gave_up: Option<f64>) -> Decided {
        Decided {
            game: game.into(),
            against: against.into(),
            gave_up,
            words: format!("{game} against {against}"),
            at: 4,
        }
    }

    fn counted() -> Counted {
        Counted {
            openings: vec![
                opening(&["Made B", "Made A"], 0.3, false),
                opening(&["Made C"], 0.4, false),
                opening(&["Made C", "Made D"], 0.2, false),
                opening(&["Made C", "Made E"], 0.1, true),
                opening(&["Made F"], 0.005, false),
            ],
            decisions: vec![
                decided("g1", "d2", Some(30.0)),
                decided("g1", "d2", None),
                decided("g2", "d3", None),
                decided("g2", "d2", Some(12.0)),
            ],
            games: vec![
                Game { against: "d2".into(), won: true, sided: false, at: 1 },
                Game { against: "d2".into(), won: false, sided: true, at: 2 },
            ],
        }
    }

    fn web(id: &str, share: f64) -> WebDeck {
        WebDeck { id: id.into(), name: id.into(), share, mine: false }
    }

    #[test]
    fn the_openings_a_hand_holds_most_are_the_parts() {
        let ids: Vec<String> = counted().starters().into_iter().map(|s| s.id).collect();
        assert_eq!(ids, ["made c", "made a + made b", "made c + made e"], "one that opens alone needs no second card");
        let many = Counted {
            openings: (0..20).map(|n| opening(&[&format!("Made {n}")], 0.1, false)).collect(),
            ..Counted::default()
        };
        assert_eq!(many.starters().len(), OPENINGS);
    }

    #[test]
    fn a_matchup_the_person_errs_in_weighs_more_than_one_as_common() {
        let of = parts::Inputs {
            web: vec![web("d2", 0.3), web("d3", 0.3)],
            chapters: vec![("against-d2".into(), "matchup:d2".into())],
            ..parts::Inputs::new("d1")
        };
        let before = parts::derive(&of);
        let after = counted().weigh(&before, &of.chapters);
        let w = |parts: &[Part], id: &str| parts.iter().find(|p| p.id == id).expect("a part").weight;
        assert!(w(&after, "matchup:d2") > w(&after, "matchup:d3"));
        assert!((w(&after, "guide:against-d2") - w(&after, "matchup:d2")).abs() < 1e-9);
        assert!(w(&after, "decisions") > w(&before, "decisions"), "a mistake in every reviewed game");
        assert_eq!(Counted::default().weigh(&before, &of.chapters), before, "nothing counted moves nothing");
    }

    #[test]
    fn the_persons_play_rates_the_matchup_and_the_decisions() {
        let c = counted();
        let part = |kind: &str| Part {
            id: format!("{kind}:d2"),
            kind: kind.into(),
            target: "d2".into(),
            weight: 0.3,
            words: String::new(),
        };
        let said = |kind: &str| c.readings(&part(kind)).into_iter().map(|r| r.source).collect::<Vec<_>>();
        assert_eq!(said(MATCHUP), ["1 of 2 logged games won", "1 of 3 judged decisions played without a mistake"]);
        assert_eq!(said(SIDING), ["0 of 1 logged games won"]);
        assert_eq!(said(DECISIONS), ["2 of 4 judged decisions played without a mistake"]);
        assert_eq!(said(FIELD), Vec::<String>::new());
        let facts = c.facts(&part(MATCHUP)).join("\n");
        assert!(facts.contains("The owner made 2 mistakes there, about 21 points of win chance each."), "{facts}");
        let first = facts.find("g1 against d2 (about 30 points").expect("the dearest");
        assert!(first < facts.find("g2 against d2 (about 12 points").expect("the other"));
    }

    #[test]
    fn a_line_begins_with_an_opening_its_hand_holds() {
        let c = counted();
        let line = |needs: &[&str]| Play {
            needs: needs.iter().map(ToString::to_string).collect(),
            ..Play::new("line-1", Kind::Line, "One")
        };
        let two = &c.openings[0];
        assert!(two.begins(&line(&["made a ", "Made B", "Made Z"])));
        assert!(!two.begins(&line(&["Made A"])));
        assert!(!two.begins(&Play { against_id: "d2".into(), ..line(&["Made A", "Made B"]) }));
        let of = Part { target: two.id(), kind: LINES.into(), ..parts::derive(&parts::Inputs::new("d1"))[0].clone() };
        assert_eq!(c.opening(&of), Some(two));
        assert_eq!(c.facts(&of), ["A hand holds Made B and Made A in 30 % of opening hands."]);
    }
}
