//! R7.3a's wrong ports: the Shortcuts of a table, a line's answers to them, and their window.

use super::Mutant;

const ASKING: &str = "crates/neue-core/src/duel/shortcut_asking.rs";
const LINE: &str = "crates/neue-core/src/duel/text/shortcut_line.rs";
const SHORTCUTS: &str = "crates/neue-core/src/duel/shortcuts.rs";
const WINDOW: &str = "crates/neue-core/src/duel/text/shortcut_window.rs";

/// These lanes' wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- duel-shortcuts
    Mutant {
        lane: "duel-shortcuts",
        file: SHORTCUTS,
        from: "        if !DuelSight::sees(s, uid, Some(seat)) {\n            return false;\n        }\n",
        to: "",
        what: "a Shortcut offered on a card the seat cannot see",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: SHORTCUTS,
        from: "{ card.controller == seat } else { card.owner == seat }",
        to: "{ card.owner == seat } else { card.owner == seat }",
        what: "a monster taken over used by its owner",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: SHORTCUTS,
        from: "x.effects.iter().any(|e| e.kind != Kind::Continuous)",
        to: "!x.effects.is_empty()",
        what: "a card of Continuous effects alone offered a Shortcut",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: SHORTCUTS,
        from: "self.resolve_at_once.unwrap_or(s.solo)",
        to: "self.resolve_at_once.unwrap_or(true)",
        what: "a use resolved before the other seat could respond",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: SHORTCUTS,
        from: "                (_, [one]) => one,\n",
        to: "",
        what: "the one Shortcut of a card refused in a list",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: SHORTCUTS,
        from: "                out.tags.extend(by_hand.iter().map(|_| None));\n",
        to: "",
        what: "the tags of a chain part by hand out of step",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: SHORTCUTS,
        from: "        (Some((e, _)), None) => Some(e),",
        to: "        (Some((e, _)), _) => Some(e),",
        what: "a beginning two short names share taken for the first",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: LINE,
        from: "if score < 70 {",
        to: "if score < 60 {",
        what: "the first letters of a name's words an answer",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: LINE,
        from: "            if score > top {\n                top = score;\n                tops.clear();\n            }\n",
        to: "            top = top.max(score);\n",
        what: "a name that only begins with the word asked back beside the exact one",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: LINE,
        from: "        card.owner == self.seat && own",
        to: "        own",
        what: "a choice in the other Deck named to the seat",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: LINE,
        from: "                if from_zone { None } else { take(&mut self.positions, at) }",
        to: "                take(&mut self.positions, at)",
        what: "a zone's position taking the next summon's word",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: LINE,
        from: "exact.or_else(|| if *open { None } else { best_word(w, among, ambiguous) })",
        to: "exact.or_else(|| best_word(w, among, ambiguous))",
        what: "an open declaration settled by a near name on the table",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: LINE,
        from: "let order: Vec<i32> = self.order.iter().map(|i| i.wrapping_sub(1)).collect();",
        to: "let order: Vec<i32> = self.order.clone();",
        what: "an order counted from 0",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: LINE,
        from: "                if position_of(next) == Some(*only) {\n                    self.positions.remove(0);\n                }\n",
        to: "                let _ = (next, only);\n",
        what: "a word that says the only position left for the next monster",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: ASKING,
        from: "            Given::Name(_) => CANCEL.to_vec(),",
        to: "            Given::Name(code) => vec![code],",
        what: "a name given where an index was asked taken for one",
    },
    Mutant {
        lane: "duel-shortcuts",
        file: ASKING,
        from: "matches!(q, Decision::Option { effect: None, .. })\n            && asked.is_empty()",
        to: "matches!(q, Decision::Option { .. })",
        what: r#"a choice inside an effect taken for "which Shortcut""#,
    },
    Mutant {
        lane: "duel-shortcuts",
        file: ASKING,
        from: "self.0.name(d).or_else(|| self.0.fallback_name(d))",
        to: "self.0.name(d)",
        what: "a name given in the window lost when the line gave answers",
    },
    // ---- duel-shortcut-window
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: "(DuelSight::sees(s, uid, Some(seat)) || c.owner == seat).then(",
        to: "(s.place_of(uid).is_some()).then(",
        what: "the other seat's hidden card named in the window's head",
    },
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: "    } else if d.min <= 1 {\n        format!(\"up to {}\", d.max)",
        to: "    } else if d.min == 0 {\n        format!(\"up to {}\", d.max)",
        what: r#""1 to 3" for up to 3"#,
    },
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: "if field.contains(&Rel::Any) || (you && them) {",
        to: "if field.contains(&Rel::Any) {",
        what: r#"both fields said as "they control""#,
    },
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: r#"if target || !field.is_empty() { "in" } else { "from" }"#,
        to: r#"if target { "in" } else { "from" }"#,
        what: r#"a pile after the field said "from""#,
    },
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: "        indices.sort_by_key(|i| depth(d.among[*i]));\n",
        to: "",
        what: "a pile's candidates out of the pile's order",
    },
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: "key_of(given(i).or_else(|| s.place_of(*u)))",
        to: "key_of(s.place_of(*u))",
        what: "a card costs moved grouped where it is now",
    },
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: "p == CardPosition::FaceUpDef && allowed == [CardPosition::FaceUpAtk]",
        to: "p == CardPosition::FaceUpDef",
        what: "Defense refused with Attack the reason where only Set is allowed",
    },
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: "z.kind == kind && (kind == ZoneKind::Field || z.index == index)",
        to: "z.kind == kind && z.index == index",
        what: "the 0 key finding no Field Zone",
    },
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: "if table { [near_edge, far_edge, far_half, near_half] }",
        to: "if table { [far_edge, near_edge, far_half, near_half] }",
        what: "the band over the far hand before the near one",
    },
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: "if covered(p) < covered(&least) {",
        to: "if covered(p) <= covered(&least) {",
        what: "the last of the places that cover least",
    },
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: "if w > 0.01 && h > 0.01 { w * h } else { 0.0 }",
        to: "if w > 0.0 && h > 0.0 { w * h } else { 0.0 }",
        what: "a hair shared an overlap",
    },
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: "right + width <= l.width - 4.0 || anchor.left - gap - width < 0.0",
        to: "right + width <= l.width || anchor.left - gap - width < 0.0",
        what: "no margin kept at the right of the table",
    },
    Mutant {
        lane: "duel-shortcut-window",
        file: WINDOW,
        from: r#"Decision::Cards(c) if c.min == c.max => format!("{picked} / {}", c.max),"#,
        to: r#"Decision::Cards(c) if c.min == c.max => format!("{picked} of {}", c.max),"#,
        what: "the count of cards picked said as targets",
    },
];
