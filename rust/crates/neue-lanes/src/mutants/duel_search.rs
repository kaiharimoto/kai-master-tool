//! R4.3's wrong ports: the duel's search (its moves, value, battle, turn search, worlds, regret, versions, players
//! and ladder), each a mistake a careful port could make.

use super::Mutant;

const MAP_MOVES: &str = "crates/neue-core/src/duel/mapper/map_moves.rs";
const TABLE_KEY: &str = "crates/neue-core/src/duel/effects/goldfish/table_key.rs";
const KIT: &str = "crates/neue-core/src/duel/effects/goldfish/kit.rs";
const TURN_VALUE: &str = "crates/neue-core/src/duel/search/turn_value.rs";
const END_BOARD: &str = "crates/neue-core/src/duel/effects/goldfish/end_board.rs";
const BOARD_READ: &str = "crates/neue-core/src/duel/mapper/board_read.rs";
const BATTLE_PLAN: &str = "crates/neue-core/src/duel/search/battle_plan.rs";
const TURN_SEARCH: &str = "crates/neue-core/src/duel/search/turn_search.rs";
const DECIDERS: &str = "crates/neue-core/src/duel/search/deciders.rs";
const SEEN: &str = "crates/neue-core/src/duel/search/seen.rs";
const WORLDS: &str = "crates/neue-core/src/duel/search/worlds.rs";
const REGRET: &str = "crates/neue-core/src/duel/search/regret.rs";
const SEARCH_VERSION: &str = "crates/neue-core/src/duel/search/search_version.rs";
const SEARCH_PLAYER: &str = "crates/neue-core/src/duel/search/search_player.rs";
const GREEDY_PLAYER: &str = "crates/neue-core/src/duel/search/ladder/greedy_player.rs";
const CARRY: &str = "crates/neue-core/src/duel/search/carry.rs";
const NOTATION: &str = "crates/neue-core/src/duel/text/notation.rs";
const LADDER: &str = "crates/neue-core/src/duel/search/ladder/ladder.rs";
const LADDER_RATINGS: &str = "crates/neue-core/src/duel/search/ladder/ladder_ratings.rs";

/// The duel search's wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- search-moves: the moves the search tries, the tables' keys and who answers a choice -----------------------
    Mutant {
        lane: "search-moves",
        file: MAP_MOVES,
        from: "if *set { \"5n\" } else { \"3n\" }",
        to: "if *set { \"3n\" } else { \"5n\" }",
        what: "a Set tried before a Normal Summon",
    },
    Mutant {
        lane: "search-moves",
        file: MAP_MOVES,
        from: "        if !out.iter().any(|(o, _)| *o == k) {\n            out.push((k, m));",
        to: "        {\n            out.push((k, m));",
        what: "two copies of a card kept as two moves",
    },
    Mutant {
        lane: "search-moves",
        file: MAP_MOVES,
        from: "for k in (0..=left.min(by_card[i].len())).rev() {",
        to: "for k in 0..=left.min(by_card[i].len()) {",
        what: "the ways of Setting tried fewest copies first",
    },
    Mutant {
        lane: "search-moves",
        file: TABLE_KEY,
        from: "        self.a ^= ushr(self.a, 32);",
        to: "        self.a ^= ushr(self.a, 31);",
        what: "the key's first lane folded at the wrong bit",
    },
    Mutant {
        lane: "search-moves",
        file: TABLE_KEY,
        from: "if c.face_up() { \"+\" } else { \"-\" }, ordinal",
        to: "if c.face_up() { \"-\" } else { \"+\" }, ordinal",
        what: "a card's face written the other way round",
    },
    Mutant {
        lane: "search-moves",
        file: TABLE_KEY,
        from: "                        if !kinds.contains(&z.kind) {",
        to: "                        if true {",
        what: "every zone tried, though no rule reads which",
    },
    Mutant {
        lane: "search-moves",
        file: TABLE_KEY,
        from: "        groups.sort_by(|x, y| kotlin::compare(&x.0, &y.0));\n",
        to: "",
        what: "a pick's groups in the order met, not by their key",
    },
    Mutant {
        lane: "search-moves",
        file: KIT,
        from: "self.book.has(code) || self.facts.get(code).is_some_and(|f| f.normal())",
        to: "self.book.has(code)",
        what: "a Normal Monster played as inert",
    },
    Mutant {
        lane: "search-moves",
        file: DECIDERS,
        from: "        _ => vec![0],",
        to: "        _ => vec![1],",
        what: "the first answer to a zone, a position or a choice read as the second",
    },
    Mutant {
        lane: "search-moves",
        file: DECIDERS,
        from: "Decision::Cards(c) => (0..c.min.max(1).min(n(c.among.len()))).collect(),",
        to: "Decision::Cards(c) => (0..c.min.min(n(c.among.len()))).collect(),",
        what: "the first answer taking no card where one is allowed",
    },
    // ---- search-value: what a table is worth to a seat -------------------------------------------------------------
    Mutant {
        lane: "search-value",
        file: TURN_VALUE,
        from: "            - w.taken * f64::from(p.taken) / 1000.0",
        to: "            + w.taken * f64::from(p.taken) / 1000.0",
        what: "life points paid counted for the seat",
    },
    Mutant {
        lane: "search-value",
        file: TURN_VALUE,
        from: "if m.bodies == 1 { \"body\" } else { \"bodies\" }",
        to: "if m.bodies == 1 { \"bodies\" } else { \"body\" }",
        what: "the words' plural the wrong way round",
    },
    Mutant {
        lane: "search-value",
        file: END_BOARD,
        from: "        consider(u, Where::SpellZone, !face_up);",
        to: "        consider(u, Where::SpellZone, face_up);",
        what: "a Set card read as face-up",
    },
    Mutant {
        lane: "search-value",
        file: END_BOARD,
        from: "        consider(u, Where::Gy, false);",
        to: "        consider(u, Where::Gy, true);",
        what: "the GY's effects read as Set",
    },
    Mutant {
        lane: "search-value",
        file: BOARD_READ,
        from: "        hand: count(side.hand.iter().filter(|u| !fodder.contains(u)).count()),",
        to: "        hand: count(side.hand.len()),",
        what: "fodder counted in the hand kept",
    },
    Mutant {
        lane: "search-value",
        file: BOARD_READ,
        from: "if fx_walk::steps(&e.does).iter().any(|st| negates_op(&st.op)) {",
        to: "if fx_walk::steps(&e.cost).iter().any(|st| negates_op(&st.op)) {",
        what: "a negation read off the cost",
    },
    // ---- search-battle: the Battle Phase planned -------------------------------------------------------------------
    Mutant {
        lane: "search-battle",
        file: BATTLE_PLAN,
        from: "actions.push(DuelAction::Position(action::Position { uid: t, pos: CardPosition::FaceUpDef }));",
        to: "actions.push(DuelAction::Position(action::Position { uid: t, pos: CardPosition::FaceUpAtk }));",
        what: "a face-down target flipped into Attack Position",
    },
    Mutant {
        lane: "search-battle",
        file: BATTLE_PLAN,
        from: "                    if got.value > best.value {",
        to: "                    if got.value >= best.value {",
        what: "a plan's ties going to the later order of attacks",
    },
    Mutant {
        lane: "search-battle",
        file: BATTLE_PLAN,
        from: "            if self.visited <= self.most {",
        to: "            if self.visited < self.most {",
        what: "one position fewer planned from than the limit",
    },
    Mutant {
        lane: "search-battle",
        file: BATTLE_PLAN,
        from: "            if targets.is_empty() { vec![None] } else { targets.iter().map(|t| Some(*t)).collect() };",
        to: "            targets.iter().map(|t| Some(*t)).chain(std::iter::once(None)).collect();",
        what: "a direct attack offered past the other seat's monsters",
    },
    // ---- search-turn: a turn searched, and the ways of the seat that may answer ------------------------------------
    Mutant {
        lane: "search-turn",
        file: TURN_SEARCH,
        from: "is_none_or(|x| if mine { b.value > x.value } else { b.value < x.value });",
        to: "is_none_or(|x| if mine { b.value >= x.value } else { b.value < x.value });",
        what: "the seat's ties inside a move going to its later answer",
    },
    Mutant {
        lane: "search-turn",
        file: TURN_SEARCH,
        from: "        let value = (1.0 - h) * answer.value + h * let_go.value;",
        to: "        let value = h * answer.value + (1.0 - h) * let_go.value;",
        what: "the hold read as the chance of answering",
    },
    Mutant {
        lane: "search-turn",
        file: TURN_SEARCH,
        from: "        if self.set.soft && open && self.spent >= self.limit {",
        to: "        if self.set.soft && open && self.spent > self.limit {",
        what: "a soft search's share overrun by one move",
    },
    Mutant {
        lane: "search-turn",
        file: TURN_SEARCH,
        from: "let key = (TableKey::new(t, false).key(), !theirs.is_empty());",
        to: "let key = (TableKey::new(t, false).key(), false);",
        what: "a table with their moment to come kept as one without",
    },
    Mutant {
        lane: "search-turn",
        file: TURN_SEARCH,
        from: "        if d >= self.set.depth || self.on_path.contains(&key) {",
        to: "        if d > self.set.depth || self.on_path.contains(&key) {",
        what: "one step deeper than the depth",
    },
    Mutant {
        lane: "search-turn",
        file: TURN_SEARCH,
        from: "                self.limit = self.spent + share;",
        to: "                self.limit = share;",
        what: "each way's share counted from the search's start, not from where it is",
    },
    Mutant {
        lane: "search-turn",
        file: TURN_SEARCH,
        from: "        let line = if h < 0.5 { answer } else { let_go };",
        to: "        let line = if h < 0.5 { let_go } else { answer };",
        what: "the less likely line kept for the other seat's moment",
    },
    Mutant {
        lane: "search-turn",
        file: TURN_SEARCH,
        from: "        if let Some(b) = self.memo.get(&key) {\n            return Ok(Some(b.clone()));\n        }\n",
        to: "",
        what: "a table reached again searched again",
    },
    Mutant {
        lane: "search-turn",
        file: TURN_SEARCH,
        from: "if self.set.soft { self.set.budget.wrapping_mul(2) } else { self.set.budget }",
        to: "self.set.budget",
        what: "a soft search not resolving past its budget",
    },
    Mutant {
        lane: "search-turn",
        file: TURN_SEARCH,
        from: "            all.push(let_go);\n",
        to: "",
        what: "the other seat never letting a moment go while it holds an answer",
    },
    Mutant {
        lane: "search-turn",
        file: TURN_SEARCH,
        from: "        self.makers.push(deciders::of(d, &self.t.state, self.mover));",
        to: "        self.makers.push(self.mover);",
        what: "every choice inside a move taken as the mover's",
    },
    Mutant {
        lane: "search-turn",
        file: TURN_SEARCH,
        from: ".find(|m| *m == FxMove::Pass || *m == FxMove::Resolve)\n",
        to: ".find(|m| *m == FxMove::Pass)\n",
        what: "the other seat never resolving what it would let go",
    },
    // ---- search-worlds: what a seat sees, the worlds dealt from it, and the choice across them ---------------------
    Mutant {
        lane: "search-worlds",
        file: SEEN,
        from: "            if a.seat != them || a.respond {",
        to: "            if a.respond {",
        what: "the seat's own passes counted with the other's",
    },
    Mutant {
        lane: "search-worlds",
        file: SEEN,
        from: "u64::from_str_radix(&hex[..16], 16)",
        to: "u64::from_str_radix(&hex[1..17], 16)",
        what: "the fingerprint read from the wrong digits",
    },
    Mutant {
        lane: "search-worlds",
        file: SEEN,
        from: "    out.lives.retain(|u, _| sees(*u));\n",
        to: "",
        what: "the instances of cards the seat cannot see kept",
    },
    Mutant {
        lane: "search-worlds",
        file: WORLDS,
        from: "let fork = DuelFork::table(src, random.next_long(), &format!(\"world-{n}\"));",
        to: "let fork = DuelFork::table(src, seen.seed, &format!(\"world-{n}\"));",
        what: "every world forked from the view's seed",
    },
    Mutant {
        lane: "search-worlds",
        file: WORLDS,
        from: "            let mut pool = random.shuffled(&pool);",
        to: "            let mut pool = pool.clone();",
        what: "their decklist dealt unshuffled",
    },
    Mutant {
        lane: "search-worlds",
        file: WORLDS,
        from: "        weight *= hold;",
        to: "        weight *= 1.0 - hold;",
        what: "a world weighed by the chance of using an answer",
    },
    Mutant {
        lane: "search-worlds",
        file: WORLDS,
        from: "            entries.sort_by_key(|(k, _)| *k);\n",
        to: "",
        what: "the interaction's cards in the map's order, not by passcode",
    },
    Mutant {
        lane: "search-worlds",
        file: WORLDS,
        from: "    let order = hash_map_copy_order(s.cards.uids());",
        to: "    let order = crate::duel::fork::hash_map_order(s.cards.uids());",
        what: "a world's cards in the order a map grows, not a copy's",
    },
    Mutant {
        lane: "search-worlds",
        file: REGRET,
        from: "if mine { jmax(a, v) } else { jmin(a, v) }",
        to: "if mine { jmin(a, v) } else { jmax(a, v) }",
        what: "the best way in a world taken as the worst",
    },
    Mutant {
        lane: "search-worlds",
        file: REGRET,
        from: "    for w in all.iter().filter(|w| w.worlds * 2 >= searched) {",
        to: "    for w in all.iter().filter(|w| w.worlds * 2 > searched) {",
        what: "a way valued in exactly half the worlds left out",
    },
    Mutant {
        lane: "search-worlds",
        file: REGRET,
        from: ".then_with(|| crate::kotlin::compare(&key(&w.root), &key(&o.root)))",
        to: ".then_with(|| crate::kotlin::compare(&key(&o.root), &key(&w.root)))",
        what: "canonical ties to the greatest key",
    },
    Mutant {
        lane: "search-worlds",
        file: REGRET,
        from: "if width >= 6 { text } else { \"0\".repeat(6 - width) + &text }",
        to: "if width >= 5 { text } else { \"0\".repeat(5 - width) + &text }",
        what: "a way's key padded to five digits",
    },
    Mutant {
        lane: "search-worlds",
        file: SEEN,
        from: "    out.set_cards.retain(|u| sees(*u));\n",
        to: "",
        what: "the Sets of cards the seat cannot see kept",
    },
    Mutant {
        lane: "search-worlds",
        file: REGRET,
        from: "            let r = if mine { best - o.value } else { o.value - best };",
        to: "            let r = best - o.value;",
        what: "the answering seat's regret with the turn player's sign",
    },
    Mutant {
        lane: "search-worlds",
        file: SEEN,
        from: "    out.deeds.retain(|x| sees(x.uid));\n",
        to: "",
        what: "the deeds of cards the seat cannot see kept",
    },
    // ---- search-versions: the search's versions and their tuning ---------------------------------------------------
    Mutant {
        lane: "search-versions",
        file: SEARCH_VERSION,
        from: "        return i32::try_from(((signed >> shift) + 1) >> 1).expect(\"within an Int\");",
        to: "        return i32::try_from((signed >> shift) >> 1).expect(\"within an Int\");",
        what: "a weight's thousandths truncated, not rounded",
    },
    Mutant {
        lane: "search-versions",
        file: SEARCH_VERSION,
        from: ".clamp(0.05, 0.95)",
        to: ".clamp(0.05, 0.9)",
        what: "the hold held below 0.9",
    },
    Mutant {
        lane: "search-versions",
        file: SEARCH_VERSION,
        from: "filter(|x| ((last + 1)..=v.n).contains(&x.n) && x.parent.is_some())",
        to: "filter(|x| (last..=v.n).contains(&x.n) && x.parent.is_some())",
        what: "the last promotion counted among the attempts",
    },
    Mutant {
        lane: "search-versions",
        file: SEARCH_VERSION,
        from: "    rest.sort_by_key(|v| v.n);\n",
        to: "",
        what: "the versions' files in the order given, not by number",
    },
    // ---- search-ladder: the players' games, move for move ----------------------------------------------------------
    Mutant {
        lane: "search-ladder",
        file: SEARCH_PLAYER,
        from: "pub const MOVES_A_CUE: i32 = 40;",
        to: "pub const MOVES_A_CUE: i32 = 4;",
        what: "a cue's moves stopped at four",
    },
    Mutant {
        lane: "search-ladder",
        file: SEARCH_PLAYER,
        from: "        DuelPhase::Main2 => \"m2\",",
        to: "        DuelPhase::Main2 => \"next\",",
        what: "Main Phase 2 typed as the next phase",
    },
    Mutant {
        lane: "search-ladder",
        file: SEARCH_PLAYER,
        from: "    if door.kind() == CueKind::Play && turn {\n        door.ops(&[\"end\"]);",
        to: "    if door.kind() == CueKind::Play || turn {\n        door.ops(&[\"end\"]);",
        what: "the turn ended where a pass was asked",
    },
    Mutant {
        lane: "search-ladder",
        file: GREEDY_PLAYER,
        from: "best.cmp(&power).then(uid.cmp(bu)).is_lt()",
        to: "best.cmp(&power).then(bu.cmp(&uid)).is_lt()",
        what: "the strongest summon's tie to the higher uid",
    },
    Mutant {
        lane: "search-ladder",
        file: GREEDY_PLAYER,
        from: "        if s.turn > 1 && them > 0 {",
        to: "        if them > 0 {",
        what: "a Battle Phase asked for on the first turn",
    },
    Mutant {
        lane: "search-ladder",
        file: CARRY,
        from: "                if deciders::of(d, &self.world.state, self.mover) == self.seat {",
        to: "                if deciders::of(d, &self.world.state, self.mover) != self.seat {",
        what: "the other seat's choices carried, not the seat's own",
    },
    Mutant {
        lane: "search-ladder",
        file: NOTATION,
        from: "        out.push_str(&(i + 1).to_string());",
        to: "        out.push_str(&i.to_string());",
        what: "a coordinate counted from 0",
    },
    Mutant {
        lane: "search-ladder",
        file: LADDER,
        from: "        Some(0)\n    } else {\n        Some(1)\n    };",
        to: "        Some(1)\n    } else {\n        Some(0)\n    };",
        what: "the seat behind on life points winning at the limit",
    },
    // ---- search-ratings: the ladder's seeds, ratings and verdicts --------------------------------------------------
    Mutant {
        lane: "search-ratings",
        file: LADDER_RATINGS,
        from: "        won[0] += 0.5;",
        to: "        won[0] += 1.0;",
        what: "the anchor's prior draw counted as a win",
    },
    Mutant {
        lane: "search-ratings",
        file: LADDER_RATINGS,
        from: "            let w = count[i][j] * p * (1.0 - p);",
        to: "            let w = count[i][j] * p;",
        what: "the information's weight without its second chance",
    },
    Mutant {
        lane: "search-ratings",
        file: LADDER_RATINGS,
        from: "    let sum = (wins..=m).fold(",
        to: "    let sum = ((wins + 1)..=m).fold(",
        what: "the sign test's tail from one win more",
    },
    Mutant {
        lane: "search-ratings",
        file: LADDER_RATINGS,
        from: "        if pts > 1.0 {\n            wins += 1;",
        to: "        if pts >= 1.0 {\n            wins += 1;",
        what: "an even deal counted as ahead",
    },
    Mutant {
        lane: "search-ratings",
        file: LADDER_RATINGS,
        from: "        if m[p][c].abs() < 1e-12 {",
        to: "        if m[p][c].abs() < 1e-14 {",
        what: "a near-singular matrix inverted",
    },
    Mutant {
        lane: "search-ratings",
        file: LADDER_RATINGS,
        from: "    ratings.sort_by(|a, b| jcompare(b.elo, a.elo));",
        to: "    ratings.sort_by(|a, b| jcompare(a.elo, b.elo));",
        what: "the ratings lowest first",
    },
    Mutant {
        lane: "search-ratings",
        file: LADDER,
        from: "            seed: 7_919_i64 * i64::from(i + 1) + 104_729,",
        to: "            seed: 7_919_i64 * i64::from(i) + 104_729,",
        what: "a deal's seed counted from 0",
    },
    Mutant {
        lane: "search-ratings",
        file: LADDER,
        from: "            pair(STRONG, FAST, COUNT / 2),",
        to: "            pair(STRONG, FAST, COUNT),",
        what: "Strong against Fast on every deal",
    },
    Mutant {
        lane: "search-ratings",
        file: LADDER,
        from: ".filter(|g| g.bench == bench && (1..=COUNT).contains(&g.seed) && g.pairing == PAIRING)",
        to: ".filter(|g| g.bench == bench && (1..COUNT).contains(&g.seed) && g.pairing == PAIRING)",
        what: "the last deal's games left out",
    },
];
