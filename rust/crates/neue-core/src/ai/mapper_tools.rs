//! `core/ai/MapperTools.kt`: Gameplay Mapper's tools for Ai, and how a query is read from a tool's input ([`query`]).
//!
//! Parity lane: `ai-catalogue`.

use crate::duel::mapper::board_query::{BoardFilter, BoardPreset};
use crate::duel::mapper::board_read::{HEADS, THROUGH};
use crate::json::{Element, Object};
use crate::kotlin;

use super::tool_spec::{ToolGroup, ToolSpec, schema};

const TRAITS: &str = "interruptions, negates, removal, bodies, set, hand, gy, banished, handInterruptions";

fn library() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "mapper_library",
        &["Gameplay Mapper (10), read-only: a deck's board library going first (or second) — every distinct end board the runs ", "found, measured, never ranked in advance. Choose with filters ({head, min, max}) and weights ({head: number}, ", "negative prefers less) over the traits (", TRAITS, "), cards it must use or avoid, or a saved preset by name; the ", "answer ranks what passes, marks the Pareto front (nothing beats it on every weighted trait), and gives each ", "board's share of dealt hands that make at least as much, with its 95 % range, when a run has counted them. With ", "board (a key from a list), that board in full: its cards, every trait, its lines and starters."].concat(),
        schema(|b| {
            b.string("deck_id", "A deck's id, or 'open' for the builder's deck (the default)", false);
            b.boolean("second", "The library going second (default: going first)", false);
            b.objects("filters", "Bounds on traits", false, |b| {
                b.string("head", &["A trait: ", TRAITS].concat(), true);
                b.integer("min", "At least", false, None, None);
                b.integer("max", "At most", false, None, None);
            });
            b.any("weights", "Weights by trait, an object: {\"negates\": 2, \"hand\": 0.5}", false);
            b.strings("uses", "Cards the board or its starter must hold, by name or passcode", false, None);
            b.strings("avoids", "Cards it must not", false, None);
            b.string("preset", "A saved preset's name, used for whatever is not given", false);
            b.integer("limit", "Boards to list (default 8)", false, Some(1), Some(40));
            b.string("board", "A board's key, for that board in full", false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn starters() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "mapper_starters",
        &["Gameplay Mapper (10): a deck's starter table — every engine card alone and every pair, each mapped beside the deck's ", "cards that do nothing, with the boards it reaches, the chance of opening it, and for a pair the boards neither ", "card makes alone (its real extenders). Reads the kept table; with run: true maps it again into the library, ", "shown on page 10 with its progress (minutes on a large deck; the person can stop it). With card, that card's rows."].concat(),
        schema(|b| {
            b.string("deck_id", "A deck's id, or 'open' for the builder's deck (the default)", false);
            b.boolean("second", "Going second (default: going first)", false);
            b.boolean("run", "Map the table now (default: read the kept one)", false);
            b.boolean("pairs", "With run: map the pairs too (default true)", false);
            b.string("card", "A card by name or passcode: its rows only", false);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn map() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "mapper_map",
        &["Gameplay Mapper (10): maps hands dealt from a seed as the goldfish deals them — each hand's end boards found by ", "searching every line of its written effects — and counts how many hands reach each kind of board; the best board ", "of each kind joins the library. Shown on page 10 with its progress (the person can stop it; a stopped run keeps ", "what it mapped). Runs on the builder's deck. Give hands (default 100, at most 2000) and seed; with cards, maps that ", "one hand instead and lists its boards (the library is not changed). Only cards with written effects play (fx_state ", "says which)."].concat(),
        schema(|b| {
            b.string("deck_id", "A deck's id, or 'open' for the builder's deck (the default)", false);
            b.boolean("second", "Going second, six cards (default: going first, five)", false);
            b.integer("hands", "Hands to deal (default 100)", false, Some(1), Some(2000));
            b.integer("seed", "The seed (default 1): the same seed deals the same hands", false, None, None);
            b.strings("cards", "One hand to map, by name or passcode", false, None);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn preset() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "mapper_preset",
        &["Gameplay Mapper (10): saves filters and weights as a preset of the deck's, marked as yours (Ai's) with your reason, ", "and puts it on the page — the person sees its weights like any other and keeps or deletes it. Give name, why and ", "the query (filters, weights, uses, avoids, as mapper_library takes them). With remove, deletes one of yours."].concat(),
        schema(|b| {
            b.string("name", "The preset's name: \"Ash-proof negates\"", false);
            b.string("why", "One line: what it is for", false);
            b.objects("filters", "Bounds on traits", false, |b| {
                b.string("head", &["A trait: ", TRAITS].concat(), true);
                b.integer("min", "At least", false, None, None);
                b.integer("max", "At most", false, None, None);
            });
            b.any("weights", "Weights by trait, an object", false);
            b.strings("uses", "Cards the board or its starter must hold", false, None);
            b.strings("avoids", "Cards it must not", false, None);
            b.string("remove", "One of your presets, by name, to delete", false);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn compare() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "deck_compare",
        &["Gameplay Mapper (10): is a change better? The builder's deck against a change (changes: cut, add or swap a card's ", "copies — each new copy dealt where a cut one was) or against another saved deck (variant_deck_id), on the same hands: ", "hand k is dealt both ways from the same keys, so only the hands the change touches can differ, and the run stops once ", "the answer is known (the interval clear of zero, or within a point). Each hand is asked whether it reaches at least ", "`interruptions` interruptions (default 1), or a board passing `filters`. Returns both shares, the difference in points ", "with its paired 95 % interval, the exact McNemar test, the hands that changed, and undecided hands counted both ways. ", "Refused, naming the cards to write, when a differing card has no trusted script yet something could pick it; an engine ", "card swapped for a hand trap is said to be a stress test's or Shootout's question. Shown on page 10 with its progress ", "and the person's Stop. Only cards with written effects play (fx_state says which)."].concat(),
        schema(|b| {
            b.objects("changes", "The change: each a cut, an add or a swap", false, |b| {
                b.string("out", "A card to cut, by name or passcode", false);
                b.string("into", "A card to add, by name or passcode", false);
                b.integer("copies", "How many copies (default 1)", false, Some(1), Some(3));
            });
            b.string("variant_deck_id", "Another saved deck to compare against instead", false);
            b.integer("interruptions", "Ask: at least this many interruptions (default 1)", false, Some(1), Some(5));
            b.objects("filters", "Ask instead: a board passing these bounds", false, |b| {
                b.string("head", &["A trait: ", TRAITS].concat(), true);
                b.integer("min", "At least", false, None, None);
                b.integer("max", "At most", false, None, None);
            });
            b.boolean("second", "Going second, six cards (default: going first)", false);
            b.integer("hands", "At most this many hands (default 2000)", false, Some(100), Some(4000));
            b.integer("seed", "The seed (default 1)", false, None, None);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn ablate() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "mapper_ablate",
        &["Gameplay Mapper (10): a card's worth to the builder's deck — the deck against itself with one copy (or all) of the card ", "replaced by a blank, on the same hands — as the share of hands that lose the ask without it, with its paired 95 % ", "interval and the kinds of board no hand reaches without it. card: \"engine\" measures every engine card in turn (the ", "Starters tab's Without it column). Shown on page 10 with its progress and the person's Stop."].concat(),
        schema(|b| {
            b.string("card", "A card by name or passcode, or \"engine\" for every engine card", true);
            b.enumeration("copies", "One copy or all of them (default one)", &["one", "all"], false);
            b.integer("interruptions", "Ask: at least this many interruptions (default 1)", false, Some(1), Some(5));
            b.boolean("second", "Going second (default: going first)", false);
            b.integer("hands", "Hands each (default 300)", false, Some(50), Some(2000));
            b.integer("seed", "The seed (default 1)", false, None, None);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn stress() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "mapper_stress",
        &["Gameplay Mapper (10), stress tests (Phase E): what the builder's deck keeps when the other seat holds a set of ", "interruptions in hand — nothing else — and answers at the worst moment for it, knowing its hand: the worst case. With ", "no cards, reads the deck's suite and what each set's boards keep. With cards (one, or several held together), tests ", "that set: the library's first boards (each board's kept lines answered at their worst point; what it keeps is written ", "into the library as the trait through:<passcodes>, which mapper_library's filters and weights read) and every starter ", "of the starter table (the most each hand can guarantee, its line, where they answer, and what playing around costs ", "when they do not have it). A set you test joins the suite as yours; with propose, it joins without a test. Only cards ", "with written effects play: a card of the set with none is named and nothing is tested (offer it with fx_request). ", "Shown on page 10 with its progress and the person's Stop."].concat(),
        schema(|b| {
            b.strings("cards", "The set the other seat holds, by name or passcode", false, None);
            b.boolean("second", "Going second (default: going first)", false);
            b.boolean("propose", "Add the set to the suite as yours, without testing it", false);
            b.string("why", "One line on why the set matters (kept with it in the suite)", false);
            b.integer("boards", "Boards of the library to test, in its order (default 30)", false, Some(1), Some(60));
            b.string("card", "A starter's line in full: a card of that starter, by name or passcode", false);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn ratios() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "deck_ratios",
        &["Gameplay Mapper (10), the ratios searched (Phase G part two): one more copy of an engine card for one fewer of another, ", "each swap compared with the builder's deck as it is on the same hands (as deck_compare does), and — with field, the ", "default when the deck's stress suite holds the field's interruptions — the other seat holding one of them on as many ", "hands as the field opens it, a hand counting only if it reaches the ask through it (a stress test). Every swap gets the ", "same hands, fixed before it runs; the swaps are called better or worse by Holm's step-down at 95 % over all of them, so ", "a call is never one lucky swap among many. Without run, reads the last search. With run: true, searches now (shown on ", "page 10 with its progress and the person's Stop; minutes, longer against the field). Only cards with written effects play."].concat(),
        schema(|b| {
            b.boolean("run", "Search now (default: read the last search)", false);
            b.objects("swaps", &["The swaps to ask (default: the classic ratio questions first, up to `most`). Each is held to the default's rules — an ", "engine card for an engine card, within the copies the rules in force allow, at most 24 — and one that breaks them is refused and said"].concat(), false, |b| {
                b.string("add", "One more copy of this card, by name or passcode", true);
                b.string("cut", "One fewer of this card, by name or passcode", true);
            });
            b.integer("most", "Swaps when none are given (default 12)", false, Some(1), Some(24));
            b.integer("interruptions", "Ask: at least this many interruptions (default 1)", false, Some(1), Some(5));
            b.boolean("field", "The other seat holds the field's interruptions (default: yes when the suite has them)", false);
            b.boolean("second", "Going second (default: going first)", false);
            b.integer("hands", "Hands each swap is compared on (default 400)", false, Some(100), Some(2000));
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn solve() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "mapper_solve",
        &["Gameplay Mapper (10), puzzles (Phase M, M4): positions the person saved from the Duel page, each with a goal for the ", "seat whose turn it is (lethal, their field clear, no answer left, a board to end on), kept on the Puzzles tab. With ", "no id, lists them with their goal and last answer. With id, solves that one now and keeps the answer on it: the ", "turn searched by the written effects, valued by the goal, every card of theirs the solver could see answering at the ", "worst moment. Three answers: solved (the line, their answers in it), no solution (every line searched — a proof ", "within what the search plays, as the assumptions given with it say), not found (the budget ran out; it proves ", "nothing). Shown on page 10 with the person's Stop. A puzzle is the person's: never made or deleted here."].concat(),
        schema(|b| {
            b.string("id", "A puzzle's id, from the list", false);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

/// `MapperTools.all`.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![library(), starters(), map(), preset(), compare(), ablate(), stress(), ratios(), solve()]
}
/// `MapperTools.query(input, base, card)`: the query in `input` (filters, weights, uses, avoids) over `base`, what is
/// given replacing `base`'s; `card` reads a card by name or passcode. Each thing that could not be read is said in the
/// second list, and left out.
pub fn query(input: &Object, base: &BoardPreset, card: impl Fn(&str) -> Option<i32>) -> (BoardPreset, Vec<String>) {
    let mut problems: Vec<String> = Vec::new();
    let known = |head: &str| HEADS.contains(&head) || head.starts_with(THROUGH);
    let filters = match input.get("filters") {
        Some(Element::Array(items)) => Some(
            items
                .iter()
                .filter_map(|f| {
                    let o = f.as_object()?;
                    let head =
                        kotlin::trim(primitive(o.get("head")).and_then(content_or_null).unwrap_or("")).to_string();
                    if !known(&head) {
                        problems.push(format!("No trait \u{201c}{head}\u{201d}: {TRAITS}."));
                        return None;
                    }
                    let bound = |k: &str| primitive(o.get(k)).and_then(double_or_null);
                    Some(BoardFilter { min: bound("min"), max: bound("max"), head })
                })
                .collect(),
        ),
        _ => None,
    };
    let weights = match input.get("weights") {
        Some(Element::Object(o)) => Some(crate::kotlinx::Map(
            o.entries()
                .filter_map(|(h, v)| {
                    if !known(h) {
                        problems.push(format!("No trait \u{201c}{h}\u{201d}: {TRAITS}."));
                        return None;
                    }
                    let x = primitive(Some(v)).and_then(|p| {
                        double_or_null(p)
                            .or_else(|| content_or_null(p).and_then(|c| kotlin::to_double_or_null(kotlin::trim(c))))
                    });
                    match x {
                        Some(x) if x.is_finite() => Some((h.to_string(), x)),
                        _ => {
                            problems.push(format!("The weight of {h} is not a number."));
                            None
                        }
                    }
                })
                .collect(),
        )),
        _ => None,
    };
    let mut cards = |key: &str| -> Option<Vec<i32>> {
        let items: Vec<&Element> = match input.get(key) {
            Some(Element::Array(items)) => items.iter().collect(),
            Some(e @ (Element::Primitive { .. } | Element::Null)) => vec![e],
            _ => return None,
        };
        Some(
            items
                .into_iter()
                .filter_map(|e| primitive(Some(e)).and_then(content_or_null))
                .filter_map(|w| {
                    card(w).or_else(|| {
                        problems.push(format!("No card \u{201c}{w}\u{201d}."));
                        None
                    })
                })
                .collect(),
        )
    };
    let uses = cards("uses");
    let avoids = cards("avoids");
    let out = BoardPreset {
        filters: filters.unwrap_or_else(|| base.filters.clone()),
        weights: weights.unwrap_or_else(|| base.weights.clone()),
        uses: uses.unwrap_or_else(|| base.uses.clone()),
        avoids: avoids.unwrap_or_else(|| base.avoids.clone()),
        ..base.clone()
    };
    (out, problems)
}

/// `as? JsonPrimitive`: a primitive, null among them.
fn primitive(e: Option<&Element>) -> Option<&Element> {
    e.filter(|e| matches!(e, Element::Primitive { .. } | Element::Null))
}

/// `contentOrNull`: a primitive's text, none for null.
fn content_or_null(e: &Element) -> Option<&str> {
    match e {
        Element::Primitive { content, .. } => Some(content),
        _ => None,
    }
}

/// `doubleOrNull`: the content, null's `null` too, read by `toDoubleOrNull`.
fn double_or_null(e: &Element) -> Option<f64> {
    e.content().and_then(kotlin::to_double_or_null)
}
