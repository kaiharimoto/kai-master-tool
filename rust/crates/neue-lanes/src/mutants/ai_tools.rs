//! R6.1b's wrong ports: the rest of Ai's harness, each a mistake a careful port could make.

use super::Mutant;

const TOOLS: &str = "crates/neue-core/src/ai/ai_tools.rs";
const BRAIN: &str = "crates/neue-core/src/ai/brain_tools.rs";
const CLAUDE: &str = "crates/neue-core/src/ai/claude_tools.rs";
const COURSE: &str = "crates/neue-core/src/ai/course_tools.rs";
const MAPPER: &str = "crates/neue-core/src/ai/mapper_tools.rs";
const SHOOTOUT: &str = "crates/neue-core/src/ai/shootout_tools.rs";
const INSTRUMENTS: &str = "crates/neue-core/src/world/instruments.rs";
const GUIDE_HOME: &str = "crates/neue-core/src/ai/report/book/guide_home.rs";
const TAGLINE: &str = "crates/neue-core/src/ai/report/book/key_tagline.rs";
const BRIEF: &str = "crates/neue-core/src/duel/ai/brief.rs";

/// R6.1b's wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- ai-catalogue -----------------------------------------------------------------------------------------------
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "        \"Renames the deck open in the builder.\",",
        to: "        \"Renames the deck open in the builder\",",
        what: "a description transcribed with its last stop dropped",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "            b.string(\"name\", \"The new name\", true);",
        to: "            b.string(\"name\", \"The new name\", false);",
        what: "a required field transcribed as optional",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "            b.integer(\"limit\", \"How many (default 12)\", false, Some(1), Some(30));",
        to: "            b.integer(\"limit\", \"How many (default 12)\", false, None, Some(30));",
        what: "an integer's minimum dropped",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "        ToolGroup::Build,\n    );\n    spec.destructive = true;",
        to: "        ToolGroup::Build,\n    );\n    spec.destructive = false;",
        what: "delete_deck not destructive",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "    );\n    spec.phase = 3;\n    spec\n}\n\nfn match_request",
        to: "    );\n    spec\n}\n\nfn match_request",
        what: "a later phase's tool offered from the first",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "b.number(w, &format!(\"The weight of {w}\"), false);",
        to: "b.number(w, &format!(\"The weight of {w}\"), true);",
        what: "the loop over value_propose's weights makes each one required",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "b.enumeration(\"format\", \"Which banlist; defaults to the app's format\", &[\"TCG\", \"OCG\"], false);",
        to: "b.enumeration(\"format\", \"Which banlist; defaults to the app's format\", &[\"OCG\", \"TCG\"], false);",
        what: "an enum's values in another order",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "DeskAction::ENTRIES.iter().filter(|a| a.ai_may_run()).map(|a| a.name()).collect()",
        to: "DeskAction::ENTRIES.iter().map(|a| a.name()).collect()",
        what: "run_action offers every desk action, the person's own among them",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "EffectKind::ENTRIES.iter().map(|k| k.name()).collect()",
        to: "EffectKind::ENTRIES.iter().rev().map(|k| k.name()).collect()",
        what: "the effect kinds offered in another order",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "    out.extend(shootout_tools::all());\n    out.extend(fx_tools::all());",
        to: "    out.extend(fx_tools::all());\n    out.extend(shootout_tools::all());",
        what: "two files' tools joined in another order",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "    out.extend(seminar_tools::all());\n    out.extend(claude_tools::all());\n",
        to: "    out.extend(seminar_tools::all());\n",
        what: "Claude's tool left out of the catalogue",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "    \"field_compare\",\n    \"watch_video\",\n    \"seminar_search\",\n",
        to: "    \"field_compare\",\n    \"seminar_search\",\n",
        what: "watch_video left open to a run from the card text alone",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "    if mode != MODE_COURSE {\n        for name in course_tools::names() {",
        to: "    {\n        for name in course_tools::names() {",
        what: "the course study's own tools closed in the study too",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "            if !out.contains(n) {\n                out.push(n.clone());\n            }",
        to: "            out.push(n.clone());",
        what: "a mode's closed tools joined as a list, so consult is closed twice from first principles",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "    if !ai_modes::tells_claude(mode) || m.blind {",
        to: "    if !ai_modes::tells_claude(mode) && m.blind {",
        what: "Ai's word to Claude closed only where a mode both stays silent and judges blind",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "    if !m.takes_advice {\n        add(&[\"consult\".to_string()]);\n    }\n    if m.blind {",
        to: "    if m.blind {",
        what: "an advisor left open where a mode takes no advice",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "    } else if mode == MODE_PRINCIPLES && has(&first_principles_barred()) {",
        to: "    } else if has(&first_principles_barred()) {",
        what: "first principles' words said in every mode that closes the web",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "    all().iter().filter(|t| t.phase <= phase).collect()",
        to: "    all().iter().filter(|t| t.phase < phase).collect()",
        what: "a phase's own tools not offered by its build",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "    let name = name.strip_prefix(\"mcp__neue__\").unwrap_or(name);",
        to: "    let name = name.trim_start_matches(\"mcp__neue__\");",
        what: "removePrefix read as removing the prefix however often it stands",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "            .chain(train.iter().map(String::as_str))\n            .chain(learn_tools::READING.iter().copied())",
        to: "            .chain(learn_tools::READING.iter().copied())\n            .chain(train.iter().map(String::as_str))",
        what: "readOnly's joined lists in another order",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TOOLS,
        from: "reading.contains(t) || t == \"ask_user\" || t == \"express\"",
        to: "reading.contains(t) || t == \"ask_user\"",
        what: "a word at the table may not show a face",
    },
    Mutant {
        lane: "ai-catalogue",
        file: BRAIN,
        from: "on ${LineReach.HANDS} real ",
        to: "on 40 real ",
        what: "Kotlin's unfilled template filled as a careful port would expect it to be",
    },
    Mutant {
        lane: "ai-catalogue",
        file: CLAUDE,
        from: "pub const WORDS: i32 = 600;",
        to: "pub const WORDS: i32 = 500;",
        what: "the most words of a message to Claude",
    },
    Mutant {
        lane: "ai-catalogue",
        file: COURSE,
        from: "        STEP_DISTIL | STEP_REPLAY_DISTIL => set_of(",
        to: "        STEP_DISTIL => set_of(",
        what: "a replay's distilling offered nothing",
    },
    Mutant {
        lane: "ai-catalogue",
        file: COURSE,
        from: ".chain(learn.iter().map(String::as_str)),",
        to: ".chain(learn.iter().filter(|n| super::learn_tools::READING.contains(&n.as_str())).map(String::as_str)),",
        what: "consolidating offered the playbook's reading tools only, not its writing ones",
    },
    Mutant {
        lane: "ai-catalogue",
        file: COURSE,
        from: "    let learn = super::learn_tools::names();\n    match step {",
        to: "    let learn = super::learn_tools::names();\n    match crate::kotlin::lowercase(step).as_str() {",
        what: "a step's name matched in any case",
    },
    Mutant {
        lane: "ai-catalogue",
        file: INSTRUMENTS,
        from: ".collect::<Vec<_>>().join(\"; \")",
        to: ".collect::<Vec<_>>().join(\", \")",
        what: "the instruments' brief joined with commas",
    },
    Mutant {
        lane: "ai-catalogue",
        file: GUIDE_HOME,
        from: "pub(crate) const CSS_LIMIT: i32 = 6000;",
        to: "pub(crate) const CSS_LIMIT: i32 = 6144;",
        what: "the home's CSS limit borrowed wrong",
    },
    Mutant {
        lane: "ai-catalogue",
        file: TAGLINE,
        from: "&[\"starter_first\", \"starter_second\", \"deck_size\", \"custom\", \"none\"]",
        to: "&[\"custom\", \"deck_size\", \"none\", \"starter_first\", \"starter_second\"]",
        what: "a map's keys read in sorted order rather than Kotlin's insertion order",
    },
    Mutant {
        lane: "ai-catalogue",
        file: BRIEF,
        from: "pub(crate) const PERSPECTIVES: &[&str] = &[FULL, SELF, OPPONENT, AUTO];",
        to: "pub(crate) const PERSPECTIVES: &[&str] = &[SELF, OPPONENT, AUTO, FULL];",
        what: "the perspectives offered in another order",
    },
    Mutant {
        lane: "ai-catalogue",
        file: SHOOTOUT,
        from: "    let y = if x > 1.0 { x / 100.0 } else { x };",
        to: "    let y = if x >= 1.0 { x / 100.0 } else { x };",
        what: "a sureness of exactly 1 read as a percent",
    },
    Mutant {
        lane: "ai-catalogue",
        file: SHOOTOUT,
        from: "    Some(y.clamp(0.0, 1.0))",
        to: "    Some(y.min(1.0))",
        what: "a sureness below 0 let through",
    },
    Mutant {
        lane: "ai-catalogue",
        file: SHOOTOUT,
        from: "kotlin::to_double_or_null(kotlin::trim(t.strip_suffix('%').unwrap_or(t)))",
        to: "kotlin::to_double_or_null(t.strip_suffix('%').unwrap_or(t))",
        what: "the space between a number and its percent sign kept, which Java's trim does not take when it is no ASCII one",
    },
    Mutant {
        lane: "ai-catalogue",
        file: MAPPER,
        from: "    let known = |head: &str| HEADS.contains(&head) || head.starts_with(THROUGH);",
        to: "    let known = |head: &str| HEADS.contains(&head);",
        what: "a stress trait not known as a filter or weight",
    },
    Mutant {
        lane: "ai-catalogue",
        file: MAPPER,
        from: "kotlin::trim(primitive(o.get(\"head\")).and_then(content_or_null).unwrap_or(\"\")).to_string()",
        to: "primitive(o.get(\"head\")).and_then(content_or_null).unwrap_or(\"\").to_string()",
        what: "a filter's head read untrimmed",
    },
    Mutant {
        lane: "ai-catalogue",
        file: MAPPER,
        from: ".or_else(|| content_or_null(p).and_then(|c| kotlin::to_double_or_null(kotlin::trim(c))))",
        to: "",
        what: "a weight read only by Java's grammar, so a no-break space before it fails",
    },
    Mutant {
        lane: "ai-catalogue",
        file: MAPPER,
        from: "                        Some(x) if x.is_finite() => Some((h.to_string(), x)),",
        to: "                        Some(x) if !x.is_nan() => Some((h.to_string(), x)),",
        what: "an infinite weight kept",
    },
    Mutant {
        lane: "ai-catalogue",
        file: MAPPER,
        from: "            Some(e @ (Element::Primitive { .. } | Element::Null)) => vec![e],",
        to: "            Some(e @ Element::Primitive { .. }) => vec![e],",
        what: "uses: null kept the preset's cards, where Kotlin reads it as a list of nothing",
    },
    Mutant {
        lane: "ai-catalogue",
        file: MAPPER,
        from: "    let uses = cards(\"uses\");\n    let avoids = cards(\"avoids\");",
        to: "    let avoids = cards(\"avoids\");\n    let uses = cards(\"uses\");",
        what: "the cards to avoid read before those to use, so the problems are said in another order",
    },
    Mutant {
        lane: "ai-catalogue",
        file: MAPPER,
        from: "        Some(Element::Array(items)) => Some(\n            items\n                .iter()\n                .filter_map(|f| {",
        to: "        Some(Element::Array(items)) => Some(\n            items\n                .iter()\n                .take(2)\n                .filter_map(|f| {",
        what: "only the first two filters read",
    },
];
