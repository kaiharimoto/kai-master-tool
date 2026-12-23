//! `core/world/GoldfishInstrument.kt`: the goldfish run as a study, so its answer comes through `world_tool` and the
//! evidence ledger traces a number to it: the question first, the method, the finding with its interval, every warning.
//!
//! Parity lane: `world-goldfish`.

use crate::ai::evidence::ledger::fingerprint;
use crate::duel::ai::combos::Combo;
use crate::duel::effects::card_script::FxVocab;
use crate::duel::effects::fx_trust::FxTrust;
use crate::duel::effects::goldfish::deck::GoldfishDeck;
use crate::duel::effects::goldfish::end_board::{self, EndBoard};
use crate::duel::effects::goldfish::goldfish::{DESK_HANDS, GoldfishSetup, MOST_HANDS, refusal, run_here};
use crate::duel::effects::goldfish::goldfish_result::{self, GoldfishDoc, GoldfishResult};
use crate::duel::effects::goldfish::goldfish_search::DEFAULT_BUDGET;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::effects::goldfish::words;
use crate::json::{Element, Object};
use crate::kotlin;

use super::instruments::{Answer, deck_for, int, long};
use super::study::{Study, Tabled, obj, owned, real, said, strs, whole};
use super::world_api::{WorldHost, str_of};

/// `EndBoard.AI`: whose a target given whole is.
const AI: &str = "ai";

/// `GoldfishHost`: what the goldfish needs of the app: what it trusts, and each deck's file.
pub trait GoldfishHost {
    /// `trust`.
    fn trust(&self) -> FxTrust;

    /// `doc(deckId)`: the deck's targets and kept results, empty when it has none.
    fn doc(&self, deck: &str) -> GoldfishDoc;

    /// `defaultHands`: hands a run deals when it names no number.
    fn default_hands(&self) -> i32 {
        DESK_HANDS
    }
}

fn names<'a>(all: impl Iterator<Item = &'a str>, none: &str) -> String {
    let said = all.collect::<Vec<_>>().join(", ");
    if said.is_empty() { none.to_string() } else { said }
}

/// The target asked for: a kept one by id or name, or one given whole.
fn target_of(args: &Object, kept: &[EndBoard], deck: &str) -> Result<EndBoard, String> {
    let all = |none: &str| names(kept.iter().map(|t| t.name.as_str()), none);
    match args.get("target") {
        None => Err(format!(
            "give target: a kept target's name ({}) or {{\"name\": \"Two Example monsters\", \"all\": [{{\"t\": \"controls\", \"where\": {{\"t\": \"name-has\", \"word\": \"Example\"}}, \"n\": 2}}]}}",
            all("this deck has none yet: fx_target names one")
        )),
        Some(Element::Object(o)) => {
            let name = str_of(o, "name").unwrap_or("Given target");
            goldfish_result::target("given", name, deck, o.get("all"), AI, 0)
        }
        Some(Element::Array(_)) => Err("target is a kept target's name or {name, all: [conditions]}".to_string()),
        Some(one) => {
            let w = one.content().filter(|_| *one != Element::Null).unwrap_or_default();
            let found = kept
                .iter()
                .find(|t| t.id == w)
                .or_else(|| kept.iter().find(|t| kotlin::equals_ignore_case(&t.name, w)));
            found.cloned().ok_or_else(|| {
                format!(
                    "no target \u{201c}{w}\u{201d} kept for this deck: {}",
                    all("none yet \u{2014} fx_target names one, or give it whole")
                )
            })
        }
    }
}

fn combo_of(w: &str, all: &[Combo], deck: &str) -> Result<Combo, String> {
    let found = all
        .iter()
        .find(|c| c.id == w || kotlin::equals_ignore_case(&c.name, w))
        .or_else(|| all.iter().find(|c| kotlin::contains_ignore_case(&c.name, w)));
    found.cloned().ok_or_else(|| {
        format!(
            "no combo \u{201c}{w}\u{201d} for {deck}: {} \u{2014} or leave combo out to search",
            names(all.iter().map(|c| c.name.as_str()), "it has none saved")
        )
    })
}

/// `GoldfishInstrument.run`.
///
/// # Errors
///
/// No library, no deck, no target, a number out of its bounds, or what the goldfish cannot work out.
pub fn run(args: &Object, host: &dyn WorldHost) -> Result<Answer, String> {
    let gf =
        host.goldfish().ok_or("the goldfish needs the library of written effects, which this host does not give")?;
    let read = deck_for(args, host)?;
    let entry = &read.entry;
    let target = target_of(args, &gf.doc(&entry.id).targets, &entry.id)?;
    let second = |w: &str| ["false", "second"].iter().any(|s| kotlin::equals_ignore_case(w, s));
    let turn = || str_of(args, "first").map(|w| if second(w) { "second" } else { "first" });
    let going = str_of(args, "going").or_else(turn).unwrap_or("first");
    if going != "first" && going != "second" {
        return Err(format!("going is 'first' or 'second' (it was \u{201c}{going}\u{201d})"));
    }
    let hands = int(args, "hands").unwrap_or_else(|| gf.default_hands());
    if !(1..=MOST_HANDS).contains(&hands) {
        return Err(format!("hands must be from 1 to {MOST_HANDS} (it was {hands}): try hands: 2000"));
    }
    let seed = long(args, "seed").unwrap_or(1);
    let budget = int(args, "budget").unwrap_or(DEFAULT_BUDGET);
    if !(100..=1_000_000).contains(&budget) {
        return Err(format!(
            "budget is engine moves a hand, from 100 to 1000000 (it was {budget}): the default is 20000"
        ));
    }
    let combo = str_of(args, "combo").map(|w| combo_of(w, &host.combos(&entry.id), &entry.name)).transpose()?;
    let kit = GoldfishKit::over(gf.trust(), host.pool());
    let by_id = |id: crate::model::card::CardId| host.card_by_id(id.0);
    let codes = |ids: &[crate::model::card::CardId]| ids.iter().map(|id| id.0).collect::<Vec<i32>>();
    let deck = GoldfishDeck {
        id: Some(entry.id.clone()),
        fingerprint: fingerprint(&entry.deck, Some(&by_id)),
        name: entry.name.clone(),
        ..GoldfishDeck::new(codes(&entry.deck.main), codes(&entry.deck.extra))
    };
    let setup = GoldfishSetup {
        first: going == "first",
        hands,
        seed,
        budget,
        combo: combo.clone(),
        ..GoldfishSetup::new(deck.clone(), target.clone())
    };
    if let Some(nc) = refusal(&setup, &kit) {
        let ask = " Ask for them with fx_request; the person's Write starts it.";
        return Err(nc.why + if nc.cards.is_empty() { "" } else { ask });
    }
    let r = run_here(&setup, &kit, host.now())?;
    let name = |c: i32| kit.name(c);
    let mut s = Study::default();
    let question = combo.as_ref().map_or_else(
        || "can the written effects reach it".to_string(),
        |c| format!("how often does \u{201c}{}\u{201d} get there", c.name),
    );
    s.say(format!(
        "goldfish: {} \u{2014} \u{201c}{}\u{201d} ({}): {question} in one turn, going {going}?",
        entry.name,
        target.name,
        end_board::words(&target, &name)
    ));
    let method = if combo.is_some() {
        "the line played through the engine"
    } else {
        "depth-first search over the engine's moves"
    };
    let dealt = if r.ordered {
        ", every hand on its own (the scripts read the Deck's order)"
    } else {
        ", hands with one engine part searched once"
    };
    s.say(format!(
        "  method: {method}, {} hands from seed {}, at most {} engine moves a hand and {} a line{dealt}; library {} (engine {}); {} ms",
        words::count(r.hands),
        r.seed,
        r.budget,
        r.depth,
        r.library,
        FxVocab::ENGINE,
        r.ms
    ));
    let copies =
        |c: i32| i32::try_from(deck.main.iter().filter(|m| kit.canonical(**m) == c).count()).unwrap_or(i32::MAX);
    for line in words::all(&r, &name, &copies) {
        s.say(format!("  {line}"));
    }
    findings(&mut s, &r, going, &name);
    Ok(s.done(answer(&r)))
}

fn findings(s: &mut Study, r: &GoldfishResult, going: &str, name: &dyn Fn(i32) -> String) {
    let said_all = |cs: &[i32]| cs.iter().map(|c| name(*c)).collect::<Vec<_>>().join(", ");
    let share = |n: i32| words::pct(f64::from(n) / f64::from(r.hands));
    if !r.unknown.is_empty() {
        s.warn(&format!(
            "played as inert (no written effect the goldfish trusts): {} \u{2014} fx_request offers them to write",
            said_all(&r.unknown)
        ));
    }
    if !r.warned.is_empty() {
        s.warn(&format!(
            "open warnings on {}: accept or repair them in the Effects app; the next run says so",
            said_all(&r.warned)
        ));
    }
    if r.undecided > 0 {
        s.warn(&format!(
            "{} of hands were undecided (the budget ran out): the number is a lower bound; a larger budget may settle them",
            share(r.undecided)
        ));
    }
    s.stat(
        "goldfish-rate",
        "Gets there",
        [
            &words::pct(r.rate()),
            &format!("of {} hands, going {going}", words::count(r.hands)),
            &format!(
                "95 %: {}; no line {}; undecided {}",
                words::interval(r.reached, r.hands),
                share(r.no_line),
                share(r.undecided)
            ),
        ],
        &format!(
            "Searched: {} hands, seed {}, Wilson 95 % interval; a lower bound. Library {}.",
            r.hands, r.seed, r.library
        ),
    );
    if !r.lines.is_empty() {
        // The line's first card stands in a card column, drawn with its art: a player knows a line by its first card.
        s.table(
            &Tabled {
                id: "goldfish-lines",
                title: "Lines found",
                note: &format!("Each reached hand's line as its activations and summons, grouped. Seed {}.", r.seed),
                cards: &[0],
            },
            owned(&["Starts with", "Line", "Hands", "Share"]),
            r.lines
                .iter()
                .take(20)
                .map(|l| {
                    let first = l.cards.first().map(|c| name(*c)).unwrap_or_default();
                    vec![first, l.skeleton.clone(), l.count.to_string(), share(l.count)]
                })
                .collect(),
        );
    }
}

/// `GoldfishInstrument.answer(r)`: the counts, the fingerprints and the lines, to build on.
#[must_use]
pub fn answer(r: &GoldfishResult) -> Element {
    let codes = |cs: &[i32]| Some(Element::Array(cs.iter().map(|c| Element::literal(c.to_string())).collect()));
    let lines = r.lines.iter().take(20).map(|l| obj([("line", said(&l.skeleton)), ("hands", whole(l.count))]));
    obj([
        ("rate", real(r.rate())),
        ("reached", whole(r.reached)),
        ("hands", whole(r.hands)),
        ("noLine", whole(r.no_line)),
        ("undecided", whole(r.undecided)),
        ("seed", whole(r.seed)),
        ("first", whole(r.first)),
        ("deck", said(&r.deck)),
        ("library", said(&r.library)),
        ("target", said(&r.target.name)),
        ("combo", r.combo.as_deref().and_then(said)),
        ("heldUnknown", whole(r.held_unknown)),
        ("touchedUnknown", whole(r.touched_unknown)),
        ("unknown", codes(&r.unknown)),
        ("used", codes(&r.used)),
        ("warned", codes(&r.warned)),
        ("playedByYou", whole(r.played_by_you)),
        ("lines", Some(Element::Array(lines.collect()))),
        ("notComputable", Some(strs(&r.not_computable.iter().map(|n| n.why.clone()).collect::<Vec<_>>()))),
    ])
}
