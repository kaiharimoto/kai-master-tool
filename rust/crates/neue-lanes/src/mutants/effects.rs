//! R4.2's wrong ports: the effects engine's vocabulary, book, facts, filters, rules, state and moves, each a mistake a
//! careful port could make.

use super::Mutant;

const SCRIPT: &str = "crates/neue-core/src/duel/effects/card_script.rs";
const CODEC: &str = "crates/neue-core/src/duel/effects/fx_codec.rs";
const BOOK: &str = "crates/neue-core/src/duel/effects/script_book.rs";
const WALK: &str = "crates/neue-core/src/duel/effects/fx_walk.rs";
const FACTS: &str = "crates/neue-core/src/duel/effects/fx_facts.rs";
const FILTERS: &str = "crates/neue-core/src/duel/effects/fx_filters.rs";
const RULES: &str = "crates/neue-core/src/duel/effects/fx_rules.rs";
const PROCS: &str = "crates/neue-core/src/duel/effects/fx_procs.rs";
const STATE: &str = "crates/neue-core/src/duel/effects/fx_state.rs";
const FOLD: &str = "crates/neue-core/src/duel/effects/fx_fold.rs";
const ENGINE: &str = "crates/neue-core/src/duel/effects/fx_engine.rs";
const CHAIN: &str = "crates/neue-core/src/duel/effects/fx_chain.rs";
const STEPS: &str = "crates/neue-core/src/duel/effects/fx_steps.rs";
const SUMMONS: &str = "crates/neue-core/src/duel/effects/fx_summons.rs";
const SCRIBE: &str = "crates/neue-core/src/duel/effects/fx_scribe.rs";

/// The effects engine's wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- fx-codec: the vocabulary read and written ----------------------------------------------------------
    Mutant {
        lane: "fx-codec",
        file: CODEC,
        from: "if text.len() > Self::MAX_BYTES {",
        to: "if text.len() >= Self::MAX_BYTES {",
        what: "a script of exactly the most bytes refused",
    },
    Mutant {
        lane: "fx-codec",
        file: CODEC,
        from: "Ok(script) if kotlinx::encode(&script, &Self::JSON).is_ok() => FxRead::Script(script),",
        to: "Ok(script) if script.vocab > 0 => FxRead::Script(script),",
        what: "a script read that cannot be written",
    },
    Mutant {
        lane: "fx-codec",
        file: CODEC,
        from: "Self::encode(&CardScript { source: String::new(), ..s.clone() })",
        to: "Self::encode(s)",
        what: "where a script came from counted in its hash",
    },
    Mutant {
        lane: "fx-codec",
        file: SCRIPT,
        from: "Self::Const(n) => Ok(Element::literal(n.to_string())),",
        to: r#"Self::Const(n) => written("const", num::Const { n: *n }.write(config)?, config),"#,
        what: "a constant number written as an object, not a bare number",
    },
    // ---- fx-book: the book, the walk and the vocabulary's numbers -------------------------------------------
    Mutant {
        lane: "fx-book",
        file: SCRIPT,
        from: "(900_000_000..=900_000_999).contains(&code)",
        to: "(900_000_000..900_000_999).contains(&code)",
        what: "the last reserved passcode not reserved",
    },
    Mutant {
        lane: "fx-book",
        file: BOOK,
        from: "            if !out.iter().any(|(c, _)| *c == card) {",
        to: "            out.retain(|(c, _)| *c != card);\n            {",
        what: "a card's later script standing over its first",
    },
    Mutant {
        lane: "fx-book",
        file: WALK,
        from: "        d > DEEPEST\n            || match x {\n                Filter::All",
        to: "        d >= DEEPEST\n            || match x {\n                Filter::All",
        what: "a filter nested exactly to the deepest read as too deep",
    },
    // ---- fx-facts: a card's facts ---------------------------------------------------------------------------
    Mutant {
        lane: "fx-facts",
        file: FACTS,
        from: r#".replace(['_', ' '], "-")"#,
        to: r#".replace('_', "-")"#,
        what: "a Link Arrow written with a space not read",
    },
    Mutant {
        lane: "fx-facts",
        file: FACTS,
        from: "def: info.def.filter(|_| !info.link),",
        to: "def: info.def,",
        what: "a Link Monster's DEF from the catalog kept",
    },
    Mutant {
        lane: "fx-facts",
        file: FACTS,
        from: r#"inst.name.as_deref().unwrap_or("Token")"#,
        to: r#"inst.name.as_deref().unwrap_or("")"#,
        what: "a token with no name of its own named nothing",
    },
    // ---- fx-filters: filters and conditions -----------------------------------------------------------------
    Mutant {
        lane: "fx-filters",
        file: FILTERS,
        from: "Cmp::Ge => a >= b,",
        to: "Cmp::Ge => a > b,",
        what: "at least read as more than",
    },
    Mutant {
        lane: "fx-filters",
        file: FILTERS,
        from: "(1.min(n), pick.n.min(n))",
        to: "(1, pick.n.min(n))",
        what: "an up-to pick with nothing to pick still needing one",
    },
    Mutant {
        lane: "fx-filters",
        file: FILTERS,
        from: "Filter::Not(n) => !matches!(*n.not, Filter::Unknown(_)) && !self.matches(&n.not, scope),",
        to: "Filter::Not(n) => !self.matches(&n.not, scope),",
        what: "not over a filter a newer build wrote matched by every card",
    },
    Mutant {
        lane: "fx-filters",
        file: FILTERS,
        from: "Filter::Lowest(e) | Filter::Highest(e) => !hidden && numeric(e.stat)",
        to: "Filter::Lowest(e) | Filter::Highest(e) => numeric(e.stat)",
        what: "a face-down card the lowest or highest of its stat",
    },
    // ---- fx-rules: the rules ------------------------------------------------------------------------------------
    Mutant {
        lane: "fx-rules",
        file: RULES,
        from: "} else if to == DuelPhase::Battle && s.turn == 1 {",
        to: "} else if to == DuelPhase::Battle && s.turn == 0 {",
        what: "a Battle Phase in the duel's first turn",
    },
    Mutant {
        lane: "fx-rules",
        file: RULES,
        from: "unwrap_or(if level >= 7 { 2 } else { i32::from(level >= 5) })",
        to: "unwrap_or(if level > 7 { 2 } else { i32::from(level >= 5) })",
        what: "a Level 7 monster Summoned with one Tribute",
    },
    Mutant {
        lane: "fx-rules",
        file: RULES,
        from: r#"(i64::try_from(used).expect("a count") >= i64::from(times))"#,
        to: r#"(i64::try_from(used).expect("a count") > i64::from(times))"#,
        what: "a once-a-turn effect usable a second time",
    },
    Mutant {
        lane: "fx-rules",
        file: PROCS,
        from: "if x <= target && !next.contains(&x) {",
        to: "if x < target && !next.contains(&x) {",
        what: "a Link Monster's rating never reached by its materials",
    },
    // ---- fx-state: what the engine folds beside the table ---------------------------------------------------
    Mutant {
        lane: "fx-state",
        file: STATE,
        from: "matches!(p.kind, PileKind::Hand | PileKind::Deck | PileKind::Extra)",
        to: "matches!(p.kind, PileKind::Hand | PileKind::Deck)",
        what: "a card back in the Extra Deck still properly Summoned",
    },
    Mutant {
        lane: "fx-state",
        file: STATE,
        from: "uses: self.uses.iter().filter(|u| u.duel).cloned().collect(),",
        to: "uses: self.uses.clone(),",
        what: "a once-a-turn use kept into the next turn",
    },
    Mutant {
        lane: "fx-state",
        file: FOLD,
        from: "                    self.event(Event::SentToGy, uid, seat, from, where_, cause, mk);\n                    if how == Some(HOW_DESTROY) {",
        to: "                    self.event(Event::SentToGy, uid, seat, from, where_, cause, mk);\n                    if how != Some(HOW_DISCARD) {",
        what: "every card sent to the GY but a discard read as destroyed",
    },
    // ---- fx-moves: the moves listed and made ----------------------------------------------------------------
    Mutant {
        lane: "fx-moves",
        file: ENGINE,
        from: "    let mut out = fx_summons::moves(&now, seat);\n    out.extend(fx_chain::moves(&now, seat));",
        to: "    let mut out = fx_chain::moves(&now, seat);\n    out.extend(fx_summons::moves(&now, seat));",
        what: "the chain's moves listed before the Summons and phases",
    },
    Mutant {
        lane: "fx-moves",
        file: CHAIN,
        from: "        side.hand.to_vec(),\n        filters::area(super::card_script::Area::Field, seat, s),",
        to: "        filters::area(super::card_script::Area::Field, seat, s),\n        side.hand.to_vec(),",
        what: "the field's effects listed before the hand's",
    },
    Mutant {
        lane: "fx-moves",
        file: CHAIN,
        from: "[(tp, true), (1 - tp, true), (tp, false), (1 - tp, false)]",
        to: "[(tp, true), (tp, false), (1 - tp, true), (1 - tp, false)]",
        what: "the turn player's optional triggers before the other player's mandatory ones",
    },
    Mutant {
        lane: "fx-moves",
        file: SUMMONS,
        from: ".filter(|z| fx_rules::at(s, z).is_none_or(|u| tributes.contains(&u)))",
        to: ".filter(|z| fx_rules::at(s, z).is_none())",
        what: "a Tribute's own zone not offered to the monster Summoned with it",
    },
    Mutant {
        lane: "fx-moves",
        file: STEPS,
        from: "if !pick.top {",
        to: "if pick.top {",
        what: "a Deck searched not shuffled",
    },
    Mutant {
        lane: "fx-moves",
        file: STEPS,
        from: r#"let how = if searched.contains(u) { "search" } else { "add" };"#,
        to: r#"let how = "add";"#,
        what: "a card searched from the Deck written as merely added",
    },
    Mutant {
        lane: "fx-moves",
        file: SCRIBE,
        from: "DuelRandom::for_roll(self.t.seed, self.t.fx.rolls)",
        to: "DuelRandom::for_roll(self.t.seed, 0)",
        what: "every shuffle of a duel stamped with its first roll",
    },
    Mutant {
        lane: "fx-moves",
        file: SCRIBE,
        from: "if let Some(only) = single(d) {",
        to: "if let Some(only) = single(d).filter(|_| false) {",
        what: "a decision with one legal answer put to the chooser, not told",
    },
    // ---- the review's: each a mistake it found the lanes did not yet ask, held by the lane it was run against ----
    Mutant {
        lane: "fx-moves",
        file: RULES,
        from: "if level >= 7 { 2 } else { i32::from(level >= 5) }",
        to: "if level > 7 { 2 } else { i32::from(level >= 5) }",
        what: "a Level 7 monster's Tribute Summon asking one Tribute",
    },
    Mutant {
        lane: "fx-moves",
        file: RULES,
        from: "to == DuelPhase::Battle && s.turn == 1",
        to: "to == DuelPhase::Battle && s.turn == 2",
        what: "the Battle Phase refused in the second turn, not the first",
    },
    Mutant {
        lane: "fx-moves",
        file: CHAIN,
        from: "sc.t.fx.passes >= 2 || s.solo",
        to: "sc.t.fx.passes >= 1 || s.solo",
        what: "a chain resolved after one player passes, not both",
    },
    Mutant {
        lane: "fx-moves",
        file: PROCS,
        from: "if sum == level {",
        to: "if sum >= level {",
        what: "a Synchro Summoned with materials whose Levels pass its own",
    },
    Mutant {
        lane: "fx-rules",
        file: PROCS,
        from: "sum >= level && levels.iter().all(|l| sum.wrapping_sub(*l) < level)",
        to: "sum >= level && levels.iter().all(|l| sum.wrapping_sub(*l) <= level)",
        what: "a Ritual Summon with a material to spare",
    },
    Mutant {
        lane: "fx-moves",
        file: CHAIN,
        from: "let ordered: Vec<Pending> = if group.len() > 1 {",
        to: "let ordered: Vec<Pending> = if group.len() > 2 {",
        what: "two of one player's simultaneous triggers put on the chain unordered",
    },
    Mutant {
        lane: "fx-moves",
        file: RULES,
        from: "linked.sort_by_key(|z| z.index);",
        to: "linked.sort_by_key(|z| std::cmp::Reverse(z.index));",
        what: "the zones Link Monsters point to listed in reverse",
    },
    Mutant {
        lane: "fx-rules",
        file: CHAIN,
        from: ".map_or(2, |l| l.speed);",
        to: ".map_or(3, |l| l.speed);",
        what: "a hand-made chain link taken as spell speed 3",
    },
    Mutant {
        lane: "fx-rules",
        file: RULES,
        from: "Some(c) if c.type_ == CardType::Trap => 2,",
        to: "Some(c) if c.type_ == CardType::Trap => 3,",
        what: "a Normal Trap as fast as a Counter Trap",
    },
    Mutant {
        lane: "fx-codec",
        file: SCRIPT,
        from: "bare.filter(|bare| !matches!(bare, Element::Object(_)))",
        to: "bare.filter(|_| false)",
        what: "a word this build cannot read stored in a shape of the app's own",
    },
];
