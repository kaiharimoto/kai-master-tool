//! R6.7a's `field-words`, in the shapes `ParityFieldWords.kt` wrote Kotlin's answers.

use neue_core::ai::meta::deck_analysis;
use neue_core::ai::meta::field_store::{self, Key};
use neue_core::ai::meta::field_words;
use neue_core::ai::meta::strategy_ratios::StrategyRatios;
use neue_core::ai::meta::{field_builder, field_profile, field_shares};
use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::deck::deck_rules::DeckRules;
use neue_core::kotlin::double_to_string as dec;
use neue_core::model::card::{CardId, Format};
use neue_core::model::deck::Deck;
use neue_core::remote::tournament_decks::TournamentDeck;
use neue_core::search::card_index::CardIndex;
use serde_json::{Value, json};

use crate::field::{decks_at, ids, pool};
use crate::input::text;
use crate::prep::near;
use crate::search;
use crate::world_desk::{int, many, or_null, steps, words};
use crate::world_library;

fn deck(input: &Value, key: &str) -> Deck {
    let w = words(input, key);
    Deck { main: ids(w[0]), extra: ids(w[1]), side: ids(w[2]) }
}

fn key(k: Option<Key>) -> String {
    or_null(k.map(|k| format!("Key(day={}, format={}, tier={}, days={})", k.day, k.format, k.tier, k.days)))
}

/// `field-words`.
pub fn field_words(input: &Value) -> Value {
    match text(input, "op") {
        "words" => in_words(input),
        "trend" => trend(input),
        "keys" => {
            assert_eq!(text(input, "folder"), field_store::FOLDER);
            words(input, "of").iter().map(|n| key(field_store::key(n))).collect()
        }
        "pick" => {
            let names: Vec<String> = words(input, "names").iter().map(ToString::to_string).collect();
            let number = |w: &str| w.parse::<i32>().ok();
            let one = |w: &Vec<&str>| key(field_store::pick(&names, w[0], w[1], number(w[2]), number(w[3])));
            steps(input, "asked").iter().map(one).collect()
        }
        "describe" => describe(input),
        "hands" => steps(input, "of")
            .iter()
            .map(|w| dec(deck_analysis::at_least_one(int(w[0]), int(w[1]), int(w[2]))))
            .collect(),
        op => panic!("no such question {op}"),
    }
}

fn in_words(input: &Value) -> Value {
    let index = CardIndex::build(pool());
    let find = |id: CardId| index.by_id(id);
    let name = |id: CardId| index.by_id(id).map_or_else(|| format!("#{}", id.0), |c| c.name.clone());
    let decks = decks_at(input, "decks");
    let by_event = text(input, "budget") == "true";
    let budget = field_shares::budget(&decks);
    let weigh = |d: &TournamentDeck| if by_event { budget(d) } else { d.weight() };
    let half = if decks.len() == 6 { 0 } else { 10 };
    let aged = field_shares::budget_at(&decks, half, &|d| d.days_ago - 7);
    let clusters = field_builder::build(&decks, 12, &find, &weigh);
    let profile = field_profile::of(&clusters, &find, &weigh);
    let seen = field_shares::presence(&clusters, &weigh);
    // A share or an age's weight goes through `powf`, whose last digit is the processor's (R4): held by value.
    let row = |p: &field_shares::Presence| {
        json!([p.name, p.lists.to_string(), near(p.share), near(p.presence), near(p.conversion())])
    };
    let shares = field_shares::shares(&clusters, &weigh);
    let shares = shares.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", ");
    let mut out = vec![
        field_words::profile(&profile, &name, 6),
        field_words::profile(&profile, &name, 1),
        field_words::presence(&seen),
        format!("{{{shares}}}"),
        many(field_shares::presence(&clusters, &|_| 0.0).iter().map(|p| p.name.clone())),
        if by_event { field_shares::BUDGET_WORDS } else { field_shares::RESULTS_WORDS }.to_string(),
    ];
    for c in clusters.iter().take(2) {
        let against = [(deck(input, "yours"), 0.25), (Deck::default(), 0.0), (c.decks[0].deck.clone(), 0.5)];
        for (i, (d, alike)) in against.into_iter().enumerate() {
            let r = StrategyRatios::of(&c.name, &c.decks, Some(&d), &find, &weigh);
            out.push(field_words::compare(&r, "Mine", (i != 1).then_some(alike), &name));
        }
    }
    let mut out: Vec<Value> = out.into_iter().map(Value::String).collect();
    out.push(seen.iter().map(row).collect());
    out.push(decks.iter().map(|d| near(if by_event { aged(d) } else { d.weight() })).collect());
    Value::Array(out)
}

fn trend(input: &Value) -> Value {
    let index = CardIndex::build(pool());
    let days: Vec<String> = words(input, "days").iter().map(ToString::to_string).collect();
    let (older, newer) = (decks_at(input, "older"), decks_at(input, "newer"));
    let top = text(input, "top").parse().expect("a few");
    let t = field_shares::trend(&older, &newer, &|id| index.by_id(id), top, &days);
    let row = |r: &field_shares::TrendRow| {
        let (low, high) = r.range();
        let counts = format!("{} {} {} {} {}", r.name, r.before, r.before_of, r.after, r.after_of);
        let rates = [r.was(), r.now(), r.moved_by()].map(dec).join(" ");
        format!("{counts} {rates} ({}, {}) {}", dec(low), dec(high), r.moved())
    };
    t.rows.iter().map(row).chain(t.banlists.iter().cloned()).collect()
}

fn describe(input: &Value) -> Value {
    let mut cards = world_library::studied().to_vec();
    let newt = cards.iter_mut().find(|c| c.name == "Pond Newt").expect("a made-up card");
    newt.alternate_ids = vec![CardId(900_008_888)];
    for c in &mut cards {
        match c.name.as_str() {
            "Quiet Bell" => c.description = format!("(Quick Effect): {}", c.description),
            "Reed Otter" => c.description = "(Quick Effect): You can discard this card; draw 1 card.".to_string(),
            "Marsh Tuner" | "Pond Warden" => c.frame_type = "normal".to_string(),
            "Reed Dancer" => c.description = "A dancer of the reeds.".to_string(),
            "Pond Heron" => {
                c.frame_type = "normal".to_string();
                c.description = "A quiet heron.".to_string();
            }
            _ => {}
        }
        if c.archetype.is_none() && !c.name.contains("Quiet") {
            c.archetype = Some(c.name.clone());
        }
        // Kotlin counts a lock among the Special Summons, and we do not.
        if search::only_kotlin_summons(c) {
            c.description.push_str(" Special Summon.");
        }
    }
    let index = CardIndex::build(cards);
    let groups = steps(input, "groups");
    let group = |w: &Vec<&str>| DeckGroup { id: w[0].to_string(), name: w[1].to_string(), color: 0, order: int(w[2]) };
    let groups = DeckGroups {
        groups: groups.iter().map(group).collect(),
        assignments: steps(input, "in").iter().map(|w| (CardId(int(w[0])), w[1].to_string())).collect(),
        fitted: Vec::new(),
    };
    let rules = match text(input, "rules") {
        "tcg" => Some(DeckRules::default()),
        "ocg" => Some(DeckRules { format: Format::Ocg, ..DeckRules::default() }),
        "noted" => Some(DeckRules {
            as_of: Some("2026-01-02".to_string()),
            note: Some("The list of that day is not known.".to_string()),
            ..DeckRules::default()
        }),
        "genesys" => Some(DeckRules { genesys_cap: Some(100), ..DeckRules::default() }),
        _ => None,
    };
    let format = if text(input, "format") == "OCG" { Format::Ocg } else { Format::Tcg };
    let find = |id: CardId| index.by_id(id);
    json!(deck_analysis::describe(&deck(input, "deck"), &find, format, &groups, rules.as_ref(), "2026-10-10"))
}
