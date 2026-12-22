//! R7.3a's wrong ports: the verbs of a card, and of a selection of them.

use super::Mutant;

const SELECTION: &str = "crates/neue-core/src/duel/selection.rs";
const VERBS: &str = "crates/neue-core/src/duel/verbs.rs";

/// These lanes' wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- duel-verbs
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "} else if (s.solo || s.active == seat) && can_attack(s, seat, uid) {",
        to: "} else if monster_zone(p.kind) && card.face_up() && s.phase == DuelPhase::Battle {",
        what: "a Defense Position monster attacking by a right-click",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "                && !s.chain.iter().any(|l| l.uid == Some(uid))\n",
        to: "",
        what: "a Normal Trap set again while it stands on the chain",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "if p.kind != PileKind::Deck && kind != CardKind::ExtraMonster {",
        to: "if p.kind != PileKind::Deck {",
        what: "an Extra Deck monster offered the Deck",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "if p.kind != PileKind::Extra && extra {",
        to: "if extra {",
        what: "an Extra Deck card offered the Extra Deck",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "                DuelVerb::Set if monster_zone(named.kind) => Some(CardPosition::FaceDownDef),\n",
        to: "",
        what: "a Spell Set in a Monster Zone in face-down Attack Position",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "monster_zone(named.kind) || spellish(kind),",
        to: "monster_zone(named.kind),",
        what: r#"a Spell "summoned" to a Spell & Trap Zone placed, not activated"#,
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "let prefer = kind == CardKind::ExtraMonster && link(card, catalog);",
        to: "let prefer = kind == CardKind::ExtraMonster;",
        what: "a Fusion sent to the Extra Monster Zone first",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "if !card.face_up() && !monster_zone(z.kind) {",
        to: "if !card.face_up() {",
        what: "a Set monster turned up as its effect is activated",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "for index in [0, 4] {",
        to: "for index in [4, 0] {",
        what: "the right Pendulum Zone filled first",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "let face = (cost == PileKind::Banished).then_some(CardPosition::FaceUpAtk);",
        to: "let face = Some(CardPosition::FaceUpAtk);",
        what: "a card discarded as its own cost given a face",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "r.actions.push(DuelAction::Reveal(action::Reveal { seat: owner, uids: vec![uid], to: None }));",
        to: "r.actions.push(DuelAction::Reveal(action::Reveal { seat, uids: vec![uid], to: None }));",
        what: "a card searched from the other Deck shown by the wrong seat",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "Some(a) => action::Target { seat, from: None, to: a.to.clone(), on: false },",
        to: "Some(_) => action::Target { seat, from: None, to: vec![uid], on: false },",
        what: "one card taken off an arrow drawn to several",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "if from.is_pile(kind) && kind != PileKind::Deck {",
        to: "if from.is_pile(kind) {",
        what: "a Deck card not put on top of its Deck",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "for index in [2, 1, 3, 0, 4] {",
        to: "for index in 0..5 {",
        what: "the first free zone for the one nearest the middle",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: r#"card.level.filter(|_| monster && card.link_value.is_none() && !frame.contains("link"))"#,
        to: "card.level.filter(|_| monster)",
        what: "a Link Monster with a Level",
    },
    Mutant {
        lane: "duel-verbs",
        file: VERBS,
        from: "        self.known.borrow_mut().insert(code, info.clone());",
        to: "        if info.is_some() {\n            self.known.borrow_mut().insert(code, info.clone());\n        }",
        what: "a passcode the pool lacks asked again and again",
    },
    // ---- duel-selection
    Mutant {
        lane: "duel-selection",
        file: SELECTION,
        from: "PileKind::Deck | PileKind::Extra => DuelVerb::Target,",
        to: "PileKind::Deck => DuelVerb::DeckTop,\n                PileKind::Extra => DuelVerb::Target,",
        what: "a hidden Deck card pointed at",
    },
    Mutant {
        lane: "duel-selection",
        file: SELECTION,
        from: "        } else if !sees(u) {\n            blind_verbs(s, u)\n",
        to: "",
        what: "a hidden card offered the verbs of what it is",
    },
    Mutant {
        lane: "duel-selection",
        file: SELECTION,
        from: "if live.len() < 2 {",
        to: "if live.is_empty() {",
        what: "one card a selection",
    },
    Mutant {
        lane: "duel-selection",
        file: SELECTION,
        from: "!sees(**u) || (!c.token && verbs::kind_of(c, catalog) != CardKind::ExtraMonster)",
        to: "!c.token && verbs::kind_of(c, catalog) != CardKind::ExtraMonster",
        what: "a hidden card kept out of the Deck, which tells what it is",
    },
    Mutant {
        lane: "duel-selection",
        file: SELECTION,
        from: "    if !bottom {\n        placed.reverse();\n    }\n",
        to: "",
        what: "cards put on top of the Deck last first",
    },
    Mutant {
        lane: "duel-selection",
        file: SELECTION,
        from: "out.extend(distinct(&owners).into_iter().map(verbs::shuffle));",
        to: "out.extend(owners.into_iter().map(verbs::shuffle));",
        what: "a Deck shuffled once a card",
    },
    Mutant {
        lane: "duel-selection",
        file: SELECTION,
        from: "            st = next;\n",
        to: "            let _ = next;\n",
        what: "every card's verb made on the table the first began at",
    },
    Mutant {
        lane: "duel-selection",
        file: SELECTION,
        from: "    if a > b {\n        run.reverse();\n    }\n",
        to: "",
        what: "a range drawn backwards added forwards",
    },
    Mutant {
        lane: "duel-selection",
        file: SELECTION,
        from: ".filter(|u| *u != host)",
        to: "",
        what: "a card attached to itself",
    },
    Mutant {
        lane: "duel-selection",
        file: SELECTION,
        from: "    if sees {\n        return Label",
        to: "    if sees || coord.is_some() {\n        return Label",
        what: "a hidden card labelled with its name",
    },
];
