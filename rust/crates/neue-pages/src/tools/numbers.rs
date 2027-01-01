//! Exact numbers, a plan the person watches and a face for a moment (`AiHarness`): `calculate`, `hand_odds`, `todo_write`,
//! `express`.

use neue_core::ai::calc::calc;
use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::crew::run_profile;
use neue_core::ai::tool_spec;
use neue_core::deck::deck_groups::DeckGroup;
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::deck::legality;
use neue_core::duel::effects::goldfish::kit::BLANK;
use neue_core::hand::further::{self, Further};
use neue_core::hand::goal_count::{self, Over};
use neue_core::hand::hand_goal::HandGoal;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId, Format};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::world::goals;

use super::decks::{Dated, list_on, open, stored};
use super::odds::{self, Need};
use super::{Answer, Desk, Group, Reply, must};
use crate::saved_groups;
use crate::shell::App;

/// The most cards `hand_odds` counts a deck to.
const DECK_MOST: usize = 1_000;

/// The tools of numbers, plans and faces.
pub(super) struct Numbers;

/// `MoodTracker.expressible`: the faces nothing in the app sets, by their names, their titles and as they are typed.
const FACES: [(&str, &str, &str); 5] = [
    ("wink", "Wink", "(\u{ff3e}_\u{2212})\u{2606}"),
    ("surprised", "Surprised", "(\u{2299}_\u{2299})\u{ff01}"),
    ("delighted", "Delighted", "(\u{2605}\u{25bd}\u{2605})"),
    ("love", "Love", "(\u{2661}\u{25bd}\u{2661})"),
    ("angry", "Angry", "(\u{ff40}\u{3078}\u{b4})\u{ff91}\u{ff76}\u{ff6f}"),
];

impl Group for Numbers {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        Some(match name {
            "calculate" => must(i, "expression").map(calculate).into(),
            "hand_odds" => hand_odds(desk, i),
            "todo_write" => todo(desk, &tool_spec::strings(i, "items")).into(),
            "express" => {
                must(i, "face").map(|face| express(desk, face, tool_spec::int(i, "seconds").unwrap_or(3))).into()
            }
            _ => return None,
        })
    }
}

fn calculate(expression: &str) -> Answer {
    match calc::eval(expression) {
        Ok(v) => {
            let share = v > 0.0 && v < 1.0;
            let percent = if share { format!(" ({}%)", calc::format(v * 100.0)) } else { String::new() };
            let said = format!("{expression} = {}{percent}", calc::format(v));
            Answer::ok(&said, format!("Worked out {said}"))
        }
        Err(why) => Answer::fail(format!("Could not work out \u{201c}{expression}\u{201d}: {why}")),
    }
}

/// The most items a plan keeps: every part a crew may be given, and room for its own.
pub(crate) const PLAN_MAX: usize = run_profile::PARTS_MAX + 20;

fn todo(desk: &mut Desk<'_>, items: &[String]) -> Answer {
    let kept = items.iter().map(|i| kotlin::trim(i)).filter(|i| !i.is_empty()).take(PLAN_MAX);
    let todos: Vec<String> = kept.map(String::from).collect();
    let done = todos.iter().filter(|t| t.get(..3).is_some_and(|t| kotlin::equals_ignore_case(t, "[x]"))).count();
    let all = todos.len();
    desk.talk.todos = todos;
    Answer::ok(format!("Plan shown: {done} of {all} done."), format!("Plan: {done} of {all} done"))
}

fn express(desk: &mut Desk<'_>, face: &str, seconds: i32) -> Answer {
    let Some((id, title, typed)) = FACES.iter().find(|(id, ..)| *id == face) else {
        return Answer::fail(format!("No face \u{201c}{face}\u{201d}: wink, surprised, delighted, love or angry."));
    };
    desk.talk.face = Some(((*id).to_string(), seconds));
    Answer::ok(format!("Showing {id} for {} s.", seconds.clamp(1, 8)), format!("{title} {typed}"))
}

// ---- the odds of a hand --------------------------------------------------------------------------------------------

fn percent(p: f64) -> String {
    format!("{}%", calc::format(p * 100.0))
}

fn card<'a>(cards: &'a CardIndex, word: &str) -> Option<&'a Card> {
    match card_words::resolve(word, cards) {
        Resolved::Found { card, .. } => Some(card),
        Resolved::Unknown { .. } => None,
    }
}

/// `trim()` of each, the empty ones left out.
fn trimmed(i: &Object, key: &str) -> Vec<String> {
    let all = tool_spec::strings(i, key);
    all.iter().map(|w| kotlin::trim(w).to_string()).filter(|w| !w.is_empty()).collect()
}

/// `AiBanlist.region(word)`: "tcg" or "ocg"; none for anything else, the format played for nothing at all.
pub(super) fn region(app: &App, word: Option<&str>) -> Option<Format> {
    match word.map(|w| kotlin::lowercase(kotlin::trim(w))).as_deref() {
        None | Some("") => Some(app.builder.format),
        Some("tcg") => Some(Format::Tcg),
        Some("ocg") => Some(Format::Ocg),
        Some(_) => None,
    }
}

fn hand_odds(desk: &mut Desk<'_>, i: &Object) -> Reply {
    // A course study's odds are its own deck's, whatever the builder shows meanwhile.
    let id = tool_spec::string(i, "deck_id").or(desk.caller.study.as_ref().map(|s| s.deck.as_str()));
    let app = &mut *desk.app;
    let (name, list, groups) = if open(app, id) {
        let b = &app.builder;
        (b.named(), b.deck.clone(), b.groups.groups.clone())
    } else {
        let id = id.unwrap_or_default();
        match stored(app, id) {
            Ok(Some(s)) => {
                let groups = saved_groups::of(&app.builder.cards, &s.entry.deck, s.extended.as_ref());
                (s.entry.named(), s.entry.deck, groups)
            }
            Ok(None) => return Answer::fail(format!("No deck {id}. list_decks shows the ids.")).into(),
            Err(why) => return Reply::Threw(why),
        }
    };
    if list.main.is_empty() {
        return Answer::fail(format!("\u{201c}{name}\u{201d} has no Main Deck yet.")).into();
    }
    let i = i.clone();
    // "Odds as of the March list": the deck with the copies that list does not allow taken out.
    let day = tool_spec::string(&i, "as_of").map(|d| kotlin::trim(d).to_string());
    let Some(day) = day else {
        let main = list.main;
        return counted(&app.builder.cards, &Asked { i: &i, name: &name, groups: &groups, dated: "" }, main);
    };
    let region = region(app, tool_spec::string(&i, "format")).unwrap_or(app.builder.format);
    let on = day.clone();
    list_on(app, region, &day, desk.caller.within.kept_lists, move |app, dated| {
        let cards = &app.builder.cards;
        let dated = match dated {
            Ok(dated) => dated,
            Err(why) => return Answer::fail(why).into(),
        };
        let (main, words) = match as_of(&list, &name, cards, &on, &dated) {
            Ok(cut) => cut,
            Err(why) => return Answer::fail(why).into(),
        };
        counted(cards, &Asked { i: &i, name: &name, groups: &groups, dated: &words }, main)
    })
}

/// The deck as a day's list lets it be played, and what is said of that.
fn as_of(
    deck: &Deck,
    name: &str,
    cards: &CardIndex,
    day: &str,
    dated: &Dated,
) -> Result<(Vec<CardId>, String), String> {
    let title = &dated.list.list.title;
    let (main, removed) = odds::legalised(deck, cards, &dated.list);
    if main.is_empty() {
        return Err(format!("On the {title} nothing of \u{201c}{name}\u{201d}'s Main Deck is allowed."));
    }
    let went = if removed.is_empty() {
        "every copy allowed.".to_string()
    } else {
        let each: Vec<String> = removed.iter().map(|(name, n)| format!("{n} \u{d7} {name}")).collect();
        format!("taken out first: {}.", each.join(", "))
    };
    let note = dated.note.as_ref().map(|n| format!(" {n}")).unwrap_or_default();
    let day = legality::readable(day);
    Ok((main, format!("\nAs of {day}, on the {title} (Yugipedia, CC BY-SA): {went}{note}")))
}

struct Asked<'a> {
    i: &'a Object,
    name: &'a str,
    groups: &'a DeckGroups,
    /// What is said of the list it is counted on.
    dated: &'a str,
}

impl Asked<'_> {
    fn group_names(&self) -> String {
        let names: Vec<String> = self.groups.groups.iter().map(DeckGroup::named).collect();
        let names = names.join(", ");
        if kotlin::is_blank(&names) { "it has none".into() } else { names }
    }

    /// The two lines, or the one asked for.
    fn lines(&self, first: f64, second: f64) -> String {
        let turn = tool_spec::string(self.i, "turn").unwrap_or("both");
        let mut lines = Vec::new();
        if turn != "second" {
            lines.push(format!("going first (5 cards): {}", percent(first)));
        }
        if turn != "first" {
            lines.push(format!("going second (6 cards): {}", percent(second)));
        }
        lines.join("\n")
    }

    /// A change to the deck asked about, saved nowhere: a copy cut a name in `without`, one added a name in `with`, then
    /// blanks to `deck_size`; and what is said of it.
    fn changed(&self, cards: &CardIndex, main: &mut Vec<CardId>) -> Result<String, String> {
        let mut changed = Vec::new();
        let unfound = |w: &str, of: &str| format!("Could not find a card named \u{201c}{w}\u{201d} ({of}).");
        for w in trimmed(self.i, "without") {
            let card = card(cards, &w).ok_or_else(|| unfound(&w, "without"))?;
            let mine = |id: &CardId| *id == card.id || card.alternate_ids.contains(id);
            let at = main.iter().rposition(mine);
            let at = at.ok_or_else(|| format!("\u{201c}{}\u{201d} holds no {} to cut.", self.name, card.name))?;
            main.remove(at);
            changed.push(format!("\u{2212}1 {}", card.name));
        }
        for w in trimmed(self.i, "with") {
            let card = card(cards, &w).ok_or_else(|| unfound(&w, "with"))?;
            main.push(card.id);
            changed.push(format!("+1 {}", card.name));
        }
        if let Some(size) = tool_spec::int(self.i, "deck_size") {
            let has = main.len();
            let Some(size) = usize::try_from(size).ok().filter(|size| *size >= has) else {
                return Err(format!("deck_size {size} is below the deck's {has}: cut cards with without instead."));
            };
            // Kotlin takes any size, and a huge one all the memory there is (B663).
            if size > DECK_MOST {
                return Err("deck_size goes to 1,000 cards.".into());
            }
            if size > has {
                let more = size - has;
                changed.push(format!("{more} blank{} to {size} cards", if more == 1 { "" } else { "s" }));
                main.resize(size, CardId(BLANK));
            }
        }
        if changed.is_empty() {
            return Ok(String::new());
        }
        Ok(format!(" with {} (saved nowhere)", changed.join(", ")))
    }

    /// The odds of a hand that answers `goal`, and of more cards after it where they are asked for.
    fn by_condition(&self, goal: &HandGoal, over: Over<'_>, changes: &str) -> Reply {
        let (name, dated, many, words) = (self.name, self.dated, over.main.len(), goals::words(&goal.condition));
        // A card of the pool that the deck has no copy of counts as nought, and is said.
        let gone = || match goal_count::absent(goal, over) {
            none if none.is_empty() => String::new(),
            gone => format!("\nNo copy in the deck: {}.", gone.join(", ")),
        };
        let did = format!("Worked out the odds of {words}");
        let more = |key: &str| tool_spec::int(self.i, key).unwrap_or(0);
        let more = Further { draws: more("draws"), look: more("look") };
        // What asks of cards beyond the hand is read there alone: elsewhere `look(X)` is no group and no card.
        if more != Further::default() || further::beyond(goal) {
            return match further::further(goal, over, more) {
                Err(why) => Answer::fail(format!("{why} Groups: {}.", self.group_names())).into(),
                Ok(odds) => {
                    let of = |n: i32, what: &str| (n > 0).then(|| format!("{n} {what}"));
                    let then: Vec<String> = [of(more.draws, "drawn after it"), of(more.look, "looked at next")]
                        .into_iter()
                        .flatten()
                        .collect();
                    let lines = self.lines(odds.first, odds.second);
                    let head = format!("\u{201c}{name}\u{201d}{changes}, {many} cards, {words}, {}:", then.join(", "));
                    Answer::ok(format!("{head}\n{lines}{}{dated}", gone()), did).into()
                }
            };
        }
        if let Some(why) = goal_count::problem(goal, over) {
            return Answer::fail(format!("{why} Groups: {}.", self.group_names())).into();
        }
        goal_count::odds(goal, over).map_or_else(Reply::Threw, |odds| {
            let lines = self.lines(odds.first, odds.second);
            let head = format!("\u{201c}{name}\u{201d}{changes}, {many} cards, {words}:");
            Answer::ok(format!("{head}\n{lines}{}{dated}", gone()), did).into()
        })
    }
}

fn counted(cards: &CardIndex, asked: &Asked<'_>, mut main: Vec<CardId>) -> Reply {
    let changes = match asked.changed(cards, &mut main) {
        Ok(changes) => changes,
        Err(why) => return Answer::fail(why).into(),
    };
    let condition = tool_spec::string(asked.i, "condition").map(kotlin::trim);
    if let Some(condition) = condition {
        let goal = HandGoal {
            id: "q".into(),
            name: String::new(),
            hand_size: 5,
            asks: Vec::new(),
            condition: condition.into(),
        };
        let searchers = |targets: &[CardId]| odds::searchers(&main, cards, targets);
        return saved_groups::asked(cards, &main, asked.groups, Some(&searchers), |over| {
            asked.by_condition(&goal, over, &changes)
        });
    }
    of_sets(cards, asked, &main, &changes).unwrap_or_else(|why| Answer::fail(why).into())
}

/// A set to count: its words, its cards, and the names that found no card, said and never dropped in silence.
struct Set {
    label: String,
    ids: Vec<CardId>,
    missing: Vec<String>,
}

/// The set some names or a group stand for; none when neither is given; in words when it names nothing.
fn set(cards: &CardIndex, asked: &Asked<'_>, (of, group, which): (&str, &str, &str)) -> Result<Option<Set>, String> {
    let quoted = |all: &[String]| all.iter().map(|w| format!("\u{201c}{w}\u{201d}")).collect::<Vec<_>>().join(", ");
    if let Some(group) = tool_spec::string(asked.i, group).map(kotlin::trim) {
        let Some(g) = asked.groups.groups.iter().find(|g| kotlin::equals_ignore_case(&g.name, group)) else {
            return Err(format!(
                "\u{201c}{}\u{201d} has no group \u{201c}{group}\u{201d}. Its groups: {}.",
                asked.name,
                asked.group_names()
            ));
        };
        let ids = asked.groups.assignments.iter().filter(|(_, of)| **of == g.id).map(|(id, _)| *id).collect();
        return Ok(Some(Set { label: g.named(), ids, missing: Vec::new() }));
    }
    let named = trimmed(asked.i, of);
    if named.is_empty() {
        return Ok(None);
    }
    let found: Vec<Option<CardId>> = named.iter().map(|w| card(cards, w).map(|c| c.id)).collect();
    let missing: Vec<String> =
        named.iter().zip(&found).filter(|(_, id)| id.is_none()).map(|(w, _)| w.clone()).collect();
    // None of a set found is no question to answer: refused, never worked out over nothing.
    if missing.len() == named.len() {
        return Err(format!(
            "Could not find {} {} (the {which}). search_cards finds a card's exact name.",
            if named.len() == 1 { "a card named" } else { "any of" },
            quoted(&named)
        ));
    }
    Ok(Some(Set { label: named.join(", "), ids: found.into_iter().flatten().collect(), missing }))
}

fn of_sets(cards: &CardIndex, asked: &Asked<'_>, main: &[CardId], changes: &str) -> Result<Reply, String> {
    let i = asked.i;
    let Some(first) = set(cards, asked, ("cards", "group", "cards"))? else {
        return Err(format!(
            "Name the cards that count, one of the deck's groups ({}), or a condition.",
            asked.group_names()
        ));
    };
    let second = set(cards, asked, ("and_cards", "and_group", "and_cards"))?;
    let at_least = tool_spec::int(i, "at_least").unwrap_or(1);
    let and = tool_spec::int(i, "and_at_least").unwrap_or(1);
    let mut needs = vec![Need { cards: &first.ids, at_least }];
    needs.extend(second.as_ref().map(|s| Need { cards: &s.ids, at_least: and }));
    let odds = match odds::of(main, &needs, cards) {
        Ok(odds) => odds,
        Err(why) => return Ok(Reply::Threw(why)),
    };
    let mut what = format!("at least {at_least} of {} ({} in {})", first.label, odds.copies[0], main.len());
    if let Some(second) = &second {
        let copies = odds.copies[1];
        let counts = if odds.shared == 0 {
            format!("({copies} more)")
        } else {
            format!("({copies}, {} of them in both sets: a card in both counts for each)", odds.shared)
        };
        what += &format!(" and at least {and} of {} {counts}", second.label);
    }
    let missing: Vec<String> = first.missing.into_iter().chain(second.into_iter().flat_map(|s| s.missing)).collect();
    let missing: Vec<String> = missing.iter().map(|w| format!("\u{201c}{w}\u{201d}")).collect();
    let unfound = if missing.is_empty() {
        String::new()
    } else {
        format!("\nNot found, so not counted: {}.", missing.join(", "))
    };
    let lines = asked.lines(odds.first, odds.second);
    let said = format!("\u{201c}{}\u{201d}{changes}, {what}:\n{lines}{unfound}{}", asked.name, asked.dated);
    Ok(Answer::ok(said, format!("Worked out the odds of {what}")).into())
}
