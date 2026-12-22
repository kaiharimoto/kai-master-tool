//! R7.3a's wrong ports: a card's coordinate, each a mistake a careful port could make.

use super::Mutant;

const NOTATION: &str = "crates/neue-core/src/duel/text/notation.rs";

/// These lanes' wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- duel-notation
    Mutant {
        lane: "duel-notation",
        file: NOTATION,
        from: r#"Some(i) if self.kind != Kind::Field => write!(f, "{}", i + 1),"#,
        to: r#"Some(i) => write!(f, "{}", i + 1),"#,
        what: "the Field Zone numbered: fz1",
    },
    Mutant {
        lane: "duel-notation",
        file: NOTATION,
        from: "Kind::Monster | Kind::Spell => Some(n.filter(|n| (1..=5).contains(n))? - 1),",
        to: "Kind::Monster | Kind::Spell => Some(n.filter(|n| *n >= 1)? - 1),",
        what: "a sixth Monster Zone read",
    },
    Mutant {
        lane: "duel-notation",
        file: NOTATION,
        from: "if DuelSight::sees(s, *uid, Some(viewer)) { *uid } else { DuelView::veil(secret, *uid, epoch(*uid)) }",
        to: "if DuelSight::sees(s, *uid, Some(viewer)) { *uid } else { DuelView::veil(secret, *uid, 0) }",
        what: "a hidden hand's order kept through a shuffle: the veil's epoch left out",
    },
    Mutant {
        lane: "duel-notation",
        file: NOTATION,
        from: "        if pile.kind == PileKind::Deck && !DuelSight::sees(s, uid, Some(viewer)) {\n            return None;\n        }\n",
        to: "",
        what: "a Deck card's place told to a seat that cannot see it",
    },
    Mutant {
        lane: "duel-notation",
        file: NOTATION,
        from: "if c.mine || c.kind == Kind::Emz { base }",
        to: "if c.mine { base }",
        what: "an Extra Monster Zone called theirs",
    },
    Mutant {
        lane: "duel-notation",
        file: NOTATION,
        from: r#"let ordinal = nth_word(&ORDINALS, n).unwrap_or_else(|| format!("number {n}"));"#,
        to: "let ordinal = nth_word(&ORDINALS, n).unwrap_or_else(|| n.to_string());",
        what: r#"an eleventh card said without "number""#,
    },
];
