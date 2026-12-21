//! `core/world/Instruments.kt`, borrowed: each instrument's name and its one line, in `ALL`'s order, which
//! `run_instrument` and `world_tool` offer and describe. The instruments themselves are a later slice.

/// Each `Instruments.Spec`'s `name` and `short`, the goldfish's (`GoldfishInstrument.SPEC`) last.
const ALL: &[(&str, &str)] = &[
    ("openings", "opening odds, bricks, each card's worth"),
    ("ratios", "a card's or group's copies swept"),
    ("optimize", "best role counts and the frontier"),
    ("draws", "odds of seeing it by turn N"),
    ("combos", "odds of opening each combo"),
    ("siding", "a side plan's effect on the odds"),
    ("card_web", "who searches or summons whom"),
    ("composition", "what the deck is made of"),
    ("matchups", "logged games, how sure, the field"),
    ("goldfish", "how often the written effects reach an end board"),
];

/// `Instruments.ALL.map { it.name }`.
pub(crate) fn names() -> Vec<&'static str> {
    ALL.iter().map(|(name, _)| *name).collect()
}

/// `Instruments.brief()`: one short line each, for a tool's description.
pub(crate) fn brief() -> String {
    ALL.iter().map(|(name, short)| format!("{name} ({short})")).collect::<Vec<_>>().join("; ")
}
