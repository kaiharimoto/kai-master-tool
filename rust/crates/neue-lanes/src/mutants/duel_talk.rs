//! R7.3a's wrong ports: the line's completions, the Spotlight's box, what is said aloud, and a whole duel typed.

use super::Mutant;

const COMMAND: &str = "crates/neue-core/src/duel/text/command.rs";
const COMPLETE: &str = "crates/neue-core/src/duel/text/complete.rs";
const READER: &str = "crates/neue-core/src/duel/text/reader.rs";
const SPEECH: &str = "crates/neue-core/src/duel/voice/duel_speech.rs";
const SPOTLIGHT: &str = "crates/neue-core/src/duel/text/spotlight.rs";

/// These lanes' wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- duel-complete
    Mutant {
        lane: "duel-complete",
        file: COMPLETE,
        from: "let name = if self.sees(uid) || listed(self.s, uid, self.eyes.seat) { self.name(uid) } else { None };",
        to: "let name = self.name(uid);",
        what: "a hidden card found by its name",
    },
    Mutant {
        lane: "duel-complete",
        file: COMPLETE,
        from: "        let name = if self.sees(uid) { self.name(uid) } else { None };\n        format!",
        to: "        let name = self.name(uid);\n        format!",
        what: "a face-down card's zone offered with its name",
    },
    Mutant {
        lane: "duel-complete",
        file: COMPLETE,
        from: "out.extend(notation::hand_order(s, other, seat, secret));",
        to: "out.extend(theirs.hand.iter());",
        what: "the other hand offered in its real order",
    },
    Mutant {
        lane: "duel-complete",
        file: COMPLETE,
        from: "        uids.sort_by(|a, b| kotlin::compare(&name(*a), &name(*b)));\n",
        to: "",
        what: "the seat's own Deck offered top first",
    },
    Mutant {
        lane: "duel-complete",
        file: COMPLETE,
        from: "let kind = card.filter(|u| self.sees(*u)).and_then(",
        to: "let kind = card.and_then(",
        what: "a hidden card's zones offered by what it is",
    },
    Mutant {
        lane: "duel-complete",
        file: COMPLETE,
        from: "!self.scored.iter().any(|(s, _)| s.insert == insert && s.kind == kind)",
        to: "!self.scored.iter().any(|(s, _)| s.insert == insert)",
        what: "a word offered once though it is a verb and a question",
    },
    Mutant {
        lane: "duel-complete",
        file: COMPLETE,
        from: "let step = line.rsplit_once(';').map_or(line.as_str(), |(_, step)| step);",
        to: "let step = line.as_str();",
        what: "a line's second move completed as its first",
    },
    Mutant {
        lane: "duel-complete",
        file: COMPLETE,
        from: "(!letter || notation::coord_of(s, u, seat, secret).is_some())\n                && ",
        to: "",
        what: "a card with no coordinate offered after a letter",
    },
    Mutant {
        lane: "duel-complete",
        file: COMPLETE,
        from: r#"let space = if tail.starts_with(' ') { "" } else { " " };"#,
        to: r#"let space = " ";"#,
        what: "a second space before the rest of the line",
    },
    // ---- duel-spotlight
    Mutant {
        lane: "duel-spotlight",
        file: SPOTLIGHT,
        from: "return Ok(battle(&state, a, eyes));",
        to: "return Ok(battle(s, a, eyes));",
        what: "an attack weighed on the table before its attacker came",
    },
    Mutant {
        lane: "duel-spotlight",
        file: SPOTLIGHT,
        from: "if !target.face_up() {\n                format!(\"{power} vs a face-down monster\")",
        to: "if !target.face_up() && !target.defense() {\n                format!(\"{power} vs a face-down monster\")",
        what: "a face-down defender's DEF shown",
    },
    Mutant {
        lane: "duel-spotlight",
        file: SPOTLIGHT,
        from: "s.card(uid).filter(|_| seen(s, uid, eyes.seat))",
        to: "s.card(uid)",
        what: "an attacked face-down monster named in the sentence",
    },
    Mutant {
        lane: "duel-spotlight",
        file: SPOTLIGHT,
        from: "t.starts_with('?') || (t.ends_with('?') && !moves)",
        to: "t.starts_with('?') || t.ends_with('?')",
        what: "a move with a question mark a question",
    },
    Mutant {
        lane: "duel-spotlight",
        file: SPOTLIGHT,
        from: "if !rows.iter().any(|r| r.words == row.words) {",
        to: "if !rows.iter().any(|r| r.line == row.line) {",
        what: "one move offered twice under two lines",
    },
    Mutant {
        lane: "duel-spotlight",
        file: SPOTLIGHT,
        from: "history.iter().filter(|h| *h != t).cloned().collect()",
        to: "history.to_vec()",
        what: "a line typed again kept twice",
    },
    Mutant {
        lane: "duel-spotlight",
        file: SPOTLIGHT,
        from: "let next = st.history_at.map_or(0, |at| at + 1);",
        to: "let next = st.history_at.unwrap_or(-1).max(0) + 1;",
        what: "the first press of the up arrow past the newest line",
    },
    Mutant {
        lane: "duel-spotlight",
        file: SPOTLIGHT,
        from: "Some(c) => c.len_utf16() == 1 && kotlin::is_letter_code_point(u32::from(c)) && !COORD_HEAD.matches(&word),",
        to: "Some(_) => !COORD_HEAD.matches(&word),",
        what: "a digit after a number a choice",
    },
    Mutant {
        lane: "duel-spotlight",
        file: SPOTLIGHT,
        from: "                if let Ok(next) = rules::apply_all(&state, &part.actions, Some(eyes.seat))? {\n                    state = next;\n                }\n",
        to: "",
        what: "a second step's place read on the table before the first",
    },
    Mutant {
        lane: "duel-spotlight",
        file: SPOTLIGHT,
        from: r#"parts.push(format!("lp {}-{}", if damaged == eyes.seat { "" } else { "o " }, o.damage));"#,
        to: r#"parts.push(format!("lp o -{}", o.damage));"#,
        what: "damage to the seat itself taken from the other",
    },
    // ---- duel-speech
    Mutant {
        lane: "duel-speech",
        file: SPEECH,
        from: "if any && (current % 10 != 0 || (u >= 10 && current % 100 != 0)) {",
        to: "if any && current % 10 != 0 {",
        what: r#""twenty ten" one number"#,
    },
    Mutant {
        lane: "duel-speech",
        file: SPEECH,
        from: "let times = |n: i32, by: i32| if n == 0 { by } else { n.wrapping_mul(by) };",
        to: "let times = |n: i32, by: i32| n.wrapping_mul(by);",
        what: r#""hundred" alone nothing"#,
    },
    Mutant {
        lane: "duel-speech",
        file: SPEECH,
        from: "if t.len() > 1 && !t.starts_with('?') { unasked(t).to_string() } else { t.to_string() }",
        to: "t.to_string()",
        what: "a question mark a rule left kept",
    },
    Mutant {
        lane: "duel-speech",
        file: SPEECH,
        from: r#"if COMMANDS.contains(&before(t, " ")) || t.starts_with('?') || AT_COORD.contains_match_in(t) =>"#,
        to: r#"if COMMANDS.contains(&before(t, " ")) || t.starts_with('?') =>"#,
        what: "a coordinate the line cannot read given to Ai",
    },
    Mutant {
        lane: "duel-speech",
        file: SPEECH,
        from: "Parsed::Problem(_) if ai_at_table => Spoken::ToAi(t.to_string()),",
        to: "Parsed::Problem(_) if ai_at_table => command(),",
        what: "talk to Ai taken for a move",
    },
    Mutant {
        lane: "duel-speech",
        file: SPEECH,
        from: "table.retain(|u| DuelSight::sees(s, *u, Some(seat)));",
        to: "table.retain(|u| s.card(*u).is_some());",
        what: "a face-down card's name in the transcriber's hint",
    },
    Mutant {
        lane: "duel-speech",
        file: SPEECH,
        from: "    listed.sort_by(|a, b| kotlin::compare(a, b));\n",
        to: "",
        what: "the Deck's order in the transcriber's hint",
    },
    Mutant {
        lane: "duel-speech",
        file: SPEECH,
        from: r#"if kotlin::trim(whose) == "their" { "o" } else { "" }"#,
        to: r#"if whose == "their" { "o" } else { "" }"#,
        what: r#""their third monster" your own"#,
    },
    Mutant {
        lane: "duel-speech",
        file: SPEECH,
        from: r#"to(r"^banish (.+) face down$", "bfd $1"),"#,
        to: r#"to(r"^banish (.+) face down$", "banish $1"),"#,
        what: "a card banished face-up that was said face down",
    },
    Mutant {
        lane: "duel-speech",
        file: SPEECH,
        from: r#"to(r"^($COORD) attack (.+)$", "$1 attacks $2"),"#,
        to: r#"to(r"^($COORD) attack (.+)$", "$2 attacks $1"),"#,
        what: "the attacker and the attacked turned round",
    },
    // ---- duel-typed
    Mutant {
        lane: "duel-typed",
        file: COMMAND,
        from: "match rules::apply_all(&state, &p.actions, Some(seat))? {",
        to: "match rules::apply_all(start, &p.actions, Some(seat))? {",
        what: "a line's later move made on the table the line began at",
    },
    Mutant {
        lane: "duel-typed",
        file: READER,
        from: "fn end_turn(&self) -> Parsed {\n        if !self.s.solo && self.seat != self.s.active {",
        to: "fn end_turn(&self) -> Parsed {\n        if !self.s.solo && self.seat == self.s.active {",
        what: "the turn player asking to end their own turn",
    },
    Mutant {
        lane: "duel-typed",
        file: READER,
        from: "let s = self.s;\n        let shortcut = by_shortcut(rest);",
        to: "let s = self.s;\n        let shortcut = by_shortcut(rest).filter(|all| *all);",
        what: "one link resolved by Shortcut read as something else",
    },
    Mutant {
        lane: "duel-command",
        file: READER,
        from: "unwrap_or(i32::MAX)",
        to: "unwrap_or(0)",
        what: "a link past an Int the newest",
    },
    Mutant {
        lane: "duel-command",
        file: READER,
        from: "if n == i32::MAX {",
        to: "if n < 0 {",
        what: "a link past an Int said by another number",
    },
];
