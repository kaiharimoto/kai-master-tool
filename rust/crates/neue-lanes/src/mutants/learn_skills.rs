//! The wrong ports of `ai-skills`: each a change that would lose a skill the person wrote, or teach Ai something other than
//! what Kotlin's app does.

use super::Mutant;

const SKILLS: &str = "crates/neue-core/src/ai/skills/skills.rs";
const BUILT_IN: &str = "crates/neue-core/src/ai/skills/built_in_skills.rs";
const DECK: &str = "crates/neue-core/src/ai/skills/deck_skills.rs";
const COURSE: &str = "crates/neue-core/src/ai/skills/course_skills.rs";
const EFFECTS: &str = "crates/neue-core/src/ai/skills/effects_skills.rs";
const MAPPER: &str = "crates/neue-core/src/ai/skills/mapper_skills.rs";
const SHOOTOUT: &str = "crates/neue-core/src/ai/skills/shootout_skills.rs";
const GAME_RULES: &str = "crates/neue-core/src/ai/rules/game_rules_skill.rs";
const PRIMER: &str = "crates/neue-core/src/ai/rules/rules_primer.rs";
const STYLE: &str = "crates/neue-core/src/ai/report/book/book_style.rs";

/// Its wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- ai-skills -----------------------------------------------------------------------------------------------------
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "kotlin::trim(&self.body))",
        to: "self.body)",
        what: "a skill's file written with its loose ends",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "if s.built_in { \"\" } else { \" (yours)\" }",
        to: "if s.built_in { \" (built in)\" } else { \"\" }",
        what: "the person's own skills not marked in the list",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "sorted(skills.to_vec()).into_iter()",
        to: "skills.to_vec().into_iter()",
        what: "the list in the order given",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: ".filter(|s| own.iter().all(|o| o.name != s.name))",
        to: "",
        what: "a skill the person changed listed beside the app's",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "path.starts_with(\"skills/\") && path.ends_with(\"/SKILL.md\")",
        to: "path.ends_with(\"/SKILL.md\")",
        what: "a file elsewhere taken for a skill",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "path.ends_with(\"/SKILL.md\")",
        to: "path.ends_with(\"SKILL.md\")",
        what: "a file whose name only ends like a skill's taken for one",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: " && path.len() > \"skills//SKILL.md\".len()",
        to: "",
        what: "a file with no folder of its own taken for a skill",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "\"[^a-z0-9]+\"",
        to: "\"[^a-z0-9]\"",
        what: "two dashes for two spaces",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "take(dashed.trim_matches('-'), 60)",
        to: "dashed.trim_matches('-').to_string()",
        what: "a folder's name of any length",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "take(dashed.trim_matches('-'), 60)",
        to: "take(&dashed, 60)",
        what: "a folder's name with a dash at its end",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "let normalized = text.replace(\"\\r\\n\", \"\\n\");",
        to: "let normalized = text.to_string();",
        what: "a file saved on Windows read as having no name",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "let value = kotlin::trim(value).trim_matches('\"');",
        to: "let value = kotlin::trim(value);",
        what: "a quoted description kept with its quotes",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "\"name\" if !kotlin::is_blank(value) =>",
        to: "\"name\" =>",
        what: "an empty name over the folder's",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "let value = line.find(':').map_or(\"\", |at| &line[at + 1..]);",
        to: "let value = line.rfind(':').map_or(\"\", |at| &line[at + 1..]);",
        what: "a description cut at its last colon",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "kotlin::lowercase(kotlin::trim(line.split(':').next().unwrap_or(line)))",
        to: "line.split(':').next().unwrap_or(line).to_string()",
        what: "a key read only as the app writes it",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "if kotlin::is_blank(&description) { first_line(&body) } else { description }",
        to: "description",
        what: "a skill with no description listed with none",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "take(kotlin::trim(l).trim_start_matches(['#', ' ']), 120)",
        to: "kotlin::trim(l).to_string()",
        what: "a heading's marks in the list",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "let mut name = fallback_name.map(str::to_string);",
        to: "let mut name = None::<String>.or_else(|| fallback_name.filter(|_| false).map(str::to_string));",
        what: "a file with no name lost though its folder has one",
    },
    Mutant {
        lane: "ai-skills",
        file: SKILLS,
        from: "body: kotlin::trim(&body).to_string(), built_in }",
        to: "body: kotlin::trim(&body).to_string(), built_in: false }",
        what: "the app's skills called the person's",
    },
    Mutant {
        lane: "ai-skills",
        file: BUILT_IN,
        from: ".filter(|(p, _)| *p <= phase)",
        to: ".filter(|(p, _)| *p == phase)",
        what: "a build with only its own phase's skills",
    },
    Mutant {
        lane: "ai-skills",
        file: BUILT_IN,
        from: "body: kotlin::trim(&body).to_string(), built_in: true }",
        to: "body, built_in: true }",
        what: "a shipped skill's body with its loose ends",
    },
    Mutant {
        lane: "ai-skills",
        file: BUILT_IN,
        from: "Another deck: `list_decks` → `open_deck`",
        to: "Another deck: `open_deck`",
        what: "one word of the app-control skill missing",
    },
    Mutant {
        lane: "ai-skills",
        file: DECK,
        from: "Search first (`playbook_search`, by the cards)",
        to: "Search first (`playbook_search`)",
        what: "the playbook step losing a word in every skill that carries it",
    },
    Mutant {
        lane: "ai-skills",
        file: DECK,
        from: "the Side Deck is what they bring against you in games 2 and 3",
        to: "the Side Deck is what they bring against you in games 2 and 3 ",
        what: "the matchup step with a space more",
    },
    Mutant {
        lane: "ai-skills",
        file: COURSE,
        from: "Be thorough, not brief.",
        to: "Be brief.",
        what: "a course studied briefly",
    },
    Mutant {
        lane: "ai-skills",
        file: EFFECTS,
        from: "that click is the only thing that lets you write a card",
        to: "a click lets you write a card",
        what: "an effect written for a card nobody asked for",
    },
    Mutant {
        lane: "ai-skills",
        file: MAPPER,
        from: "every number is a lower bound, and says so",
        to: "every number is exact",
        what: "a lower bound said to be exact",
    },
    Mutant {
        lane: "ai-skills",
        file: SHOOTOUT,
        from: "the rubric is the person's own rules for this matchup",
        to: "the rubric is a guide",
        what: "the person's rubric taken lightly",
    },
    Mutant {
        lane: "ai-skills",
        file: GAME_RULES,
        from: "**Never invent a ruling.**",
        to: "**Invent no ruling.**",
        what: "the rules skill in other words",
    },
    Mutant {
        lane: "ai-skills",
        file: PRIMER,
        from: "at most 3 copies of a name across all three",
        to: "at most 3 copies of a name",
        what: "the rules primer without where copies are counted",
    },
    Mutant {
        lane: "ai-skills",
        file: STYLE,
        from: "Preserve the author's spelling of their name",
        to: "Preserve the spelling of names",
        what: "the guide's style in other words",
    },
];
