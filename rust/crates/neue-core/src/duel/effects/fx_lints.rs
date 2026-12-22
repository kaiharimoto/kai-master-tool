//! `core/duel/effects/FxLints.kt`: a script held against its card's printed text: what the text says that the script
//! does not, and the other way about. Each is a warning, which a person may accept.
//!
//! Parity lane: `fx-check`.

use std::sync::LazyLock;

use crate::kotlin::{self, regex::Regex};
use crate::model::card::{Card, CardCategory};

use super::card_script::{
    CardAttribute, CardScript, Effect, Filter, FxTag, Kind, Opt, Proc, Span, Timing, Where, opt::ByName,
};
use super::fx_check::{self, FxFinding, FxLevel};
use super::fx_codec::FxCodec;

/// `TEXT_CHANGED`.
pub const TEXT_CHANGED: &str = "lint-text-changed";

/// `TYPES`: the monster types the text may name.
pub const TYPES: [&str; 26] = [
    "Aqua",
    "Beast",
    "Beast-Warrior",
    "Creator God",
    "Cyberse",
    "Dinosaur",
    "Divine-Beast",
    "Dragon",
    "Fairy",
    "Fiend",
    "Fish",
    "Illusion",
    "Insect",
    "Machine",
    "Plant",
    "Psychic",
    "Pyro",
    "Reptile",
    "Rock",
    "Sea Serpent",
    "Spellcaster",
    "Thunder",
    "Warrior",
    "Winged Beast",
    "Wyrm",
    "Zombie",
];

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text, false));
    };
}

pattern!(
    ONE_EFFECT,
    "only use 1 \"[^\"]+\" effect per turn|only use 1 effect of \"[^\"]+\" per turn|only use 1 of the following effects"
);
pattern!(ONE_CARD, "only activate 1 \"[^\"]+\" per turn");
pattern!(ONCE_PER_TURN, "(?m)(^|[.\n:;]\\s*|\\(|\\s)Once per turn");
pattern!(WHEN, "(?m)(^|[.\n]\\s*|\\)\\s*|\\s)When [^:.;]*:");
pattern!(IF, "(?m)(^|[.\n]\\s*|\\)\\s*|\\s)If [^:.;]*:");
pattern!(TRIGGERISH, "during the (standby|end) phase|at the (start|end) of");
pattern!(COST, ":[^:;]*;");
pattern!(TARGET, "\\btarget(s|ed|ing)?\\b");
pattern!(CANNOT_NORMAL, "cannot be normal summoned(/set)?");
pattern!(MUST_FIRST, "must (first )?be ((fusion|synchro|xyz|link|ritual|special) )?summoned");
pattern!(QUOTED, "\"([^\"]{1,80})\"");
pattern!(LEVEL_OR_LOWER, "level (\\d{1,2}) or lower");
pattern!(LEVEL_OR_HIGHER, "level (\\d{1,2}) or higher");
pattern!(EFFECT_COLON, ":(?=\\s)");

static ATTRIBUTES: LazyLock<Vec<(CardAttribute, Regex)>> = LazyLock::new(|| {
    let named = CardAttribute::ENTRIES.iter().filter(|a| **a != CardAttribute::Unknown);
    named.map(|a| (*a, Regex::new(&format!("\\b{}\\b", a.serial_name()), false))).collect()
});
static RACES: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
    let reads = |t: &str| Regex::new(&format!("\\b\\Q{t}\\E (monster|monsters|-type)\\b"), true);
    TYPES.iter().map(|t| (*t, reads(t))).collect()
});

struct Lints(Vec<FxFinding>);

impl Lints {
    fn warn(&mut self, code: &str, message: impl Into<String>, effect: Option<&str>) {
        self.0.push(FxFinding {
            level: FxLevel::Warning,
            code: format!("lint-{code}"),
            message: message.into(),
            effect: effect.map(str::to_string),
        });
    }
}

/// What the lints read of a card's text and its script.
struct Read<'a> {
    text: String,
    low: String,
    script: &'a CardScript,
    card: &'a Card,
    /// Every effect that is activated.
    active: Vec<&'a Effect>,
    /// The costs of the card's own inherent summons, and their once per turns.
    inherent: Vec<&'a super::card_script::proc_::Inherent>,
}

/// `lint(script, card, nameOf)`.
#[must_use]
pub fn lint(script: &CardScript, card: &Card, name_of: &dyn Fn(i32) -> Option<String>) -> Vec<FxFinding> {
    let mut out = Lints(Vec::new());
    if !kotlin::is_blank(&script.text) && script.text != FxCodec::text_of(&card.description) {
        let what = "The card's text changed since this was written: read it again.";
        out.warn(TEXT_CHANGED.trim_start_matches("lint-"), what, None);
    }
    let text = card.description.replace("\r\n", "\n");
    if kotlin::is_blank(&text) {
        return out.0;
    }
    let procs = script.summon.as_ref().map_or(&[][..], |s| &s.procs);
    let inherent = procs.iter().filter_map(|p| if let Proc::Inherent(p) = p { Some(p) } else { None }).collect();
    let active = script.effects.iter().filter(|e| e.kind != Kind::Continuous).collect();
    let r = Read { low: kotlin::lowercase(&text), text, script, card, active, inherent };
    once_per_turn(&r, &mut out);
    quick(&r, &mut out);
    timing(&r, &mut out);
    cost_and_target(&r, &mut out);
    summon(&r, &mut out);
    names(&r, name_of, &mut out);
    counted(&r, &mut out);
    out.0
}

fn once_per_turn(r: &Read<'_>, out: &mut Lints) {
    let by_name: Vec<&ByName> =
        r.active.iter().filter_map(|e| if let Some(Opt::ByName(o)) = &e.opt { Some(o) } else { None }).collect();
    if r.low.contains("only use this effect of \"") && by_name.is_empty() {
        let what = "The text limits an effect to once per turn by name (\"only use this effect of …\"); no effect has \
                    fx.opt.byName().";
        out.warn("opt-name", what, None);
    }
    if r.low.contains("only use each effect of \"") {
        for e in r.active.iter().filter(|e| !matches!(e.opt, Some(Opt::ByName(_)))) {
            let what = "The text limits each effect to once per turn by name; this one has no fx.opt.byName().";
            out.warn("opt-each", what, Some(&e.id));
        }
    }
    if ONE_EFFECT.contains_match_in(&r.low) {
        let one = by_name.first().is_some_and(|o| o.group.is_some() && by_name.iter().all(|x| x.group == o.group));
        if by_name.len() < r.active.len() || !one {
            let what = "The text allows only 1 of its effects a turn: every effect needs fx.opt.byName({group: …}) \
                        with one shared group.";
            out.warn("opt-shared", what, None);
        }
    }
    if ONE_CARD.contains_match_in(&r.low) && !by_name.iter().any(|o| o.group.as_deref() == Some(Opt::CARD)) {
        let what = "The text allows activating only 1 of this card a turn: fx.opt.oneCardPerTurn() (group \"card\").";
        out.warn("opt-card", what, None);
    }
    let said = ONCE_PER_TURN.contains_match_in(&r.text);
    let written = r.active.iter().any(|e| matches!(e.opt, Some(Opt::PerCopy)))
        || r.inherent.iter().any(|p| matches!(p.opt, Some(Opt::PerCopy)));
    if said && !written {
        out.warn("opt-copy", "The text says \"Once per turn\"; no effect has fx.opt.perCopy().", None);
    }
    if !said && written && !r.low.contains("once per turn") {
        let what = "An effect is once per turn (fx.opt.perCopy()) where the text says nothing of it.";
        out.warn("opt-copy", what, None);
    }
}

fn quick(r: &Read<'_>, out: &mut Lints) {
    if r.card.category() != CardCategory::Monster {
        return;
    }
    let mut quick = r.script.effects.iter().filter(|e| e.kind == Kind::Quick);
    if r.low.contains("(quick effect)") {
        if quick.next().is_none() {
            out.warn("quick", "The text has a (Quick Effect); no effect is fx.quick(…).", None);
        }
    } else if let Some(e) = quick.find(|e| !e.from.0.contains(&Where::Hand)) {
        out.warn("quick", "An effect is quick where the text says no (Quick Effect).", Some(&e.id));
    }
}

fn timing(r: &Read<'_>, out: &mut Lints) {
    let (when, if_) = (WHEN.contains_match_in(&r.text), IF.contains_match_in(&r.text));
    let triggers: Vec<&Effect> = r.script.effects.iter().filter(|e| e.kind == Kind::Trigger).collect();
    let is_when = |e: &&&Effect| e.trigger.as_ref().is_some_and(|t| t.timing == Timing::When);
    if !when {
        for e in triggers.iter().filter(is_when) {
            let what = "A WHEN trigger (it can miss the timing) where the text opens no effect with \"When …:\".";
            out.warn("timing-when", what, Some(&e.id));
        }
    }
    if when && !triggers.is_empty() && triggers.iter().filter(is_when).count() == 0 {
        let what = "The text opens an effect with \"When …:\"; every trigger here is IF (timing: 'when' can miss the \
                    timing).";
        out.warn("timing-if", what, None);
    }
    if !if_
        && !when
        && let Some(first) = triggers.first()
        && !TRIGGERISH.contains_match_in(&r.low)
    {
        let what = "A trigger effect where the text opens none with \"If …:\" or \"When …:\".";
        out.warn("timing", what, Some(&first.id));
    }
    if !r.low.contains("you can") {
        for e in triggers.iter().filter(|e| e.trigger.as_ref().is_some_and(|t| t.optional)) {
            let what = "An optional trigger (\"you can\") where the text never says \"you can\": optional: false.";
            out.warn("optional", what, Some(&e.id));
        }
    }
}

fn cost_and_target(r: &Read<'_>, out: &mut Lints) {
    let effects = &r.script.effects;
    if !COST.contains_match_in(&r.text) {
        for e in effects.iter().filter(|e| !e.cost.is_empty()) {
            out.warn("cost", "A cost where the text has no \"…: cost; effect\" clause.", Some(&e.id));
        }
    } else if effects.iter().all(|e| e.cost.is_empty() && e.targets.is_empty())
        && r.inherent.iter().all(|p| p.cost.is_empty())
    {
        let what = "The text has a \"…: …; …\" clause (a cost or a target before the semicolon); no effect has a cost \
                    or targets.";
        out.warn("cost", what, None);
    }
    let said = TARGET.contains_match_in(&r.low);
    let mut targeting = effects.iter().filter(|e| !e.targets.is_empty()).peekable();
    if said {
        if targeting.peek().is_none() {
            out.warn("target", "The text targets; no effect has targets.", None);
        }
        return;
    }
    for e in targeting {
        let what = "Targets where the text never says \"target\": a pick that does not target goes in does.";
        out.warn("target", what, Some(&e.id));
    }
}

fn summon(r: &Read<'_>, out: &mut Lints) {
    let rule = r.script.summon.as_ref();
    if CANNOT_NORMAL.contains_match_in(&r.low) && rule.is_none_or(|s| s.normal) && !r.card.is_extra_deck() {
        let what = "The text says it cannot be Normal Summoned/Set: fx.summon({normal: false}).";
        out.warn("summon-normal", what, Some(FxTag::PROC));
    }
    if let Some(m) = MUST_FIRST.find(&r.low)
        && rule.is_none_or(|s| s.must_first_be.is_none())
    {
        let how = if kotlin::is_blank(&m.groups[3]) { "special" } else { &m.groups[3] };
        let title = format!("{}{}", how[..1].to_uppercase(), &how[1..]);
        let what = format!("The text says it must first be {title} Summoned: fx.summon({{mustFirstBe: '{how}'}}).");
        out.warn("summon-first", what, Some(FxTag::PROC));
    }
}

/// Every one of `xs` once, in its first place.
fn distinct<T: PartialEq>(xs: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut out = Vec::new();
    for x in xs {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

fn names(r: &Read<'_>, name_of: &dyn Fn(i32) -> Option<String>, out: &mut Lints) {
    let mut filters: Vec<&Filter> = r.script.effects.iter().flat_map(fx_check::filters).collect();
    filters.extend(fx_check::summon_filters(r.script.summon.as_ref()));
    let mut words: Vec<String> = Vec::new();
    let mut named: Vec<String> = Vec::new();
    let mut spans: Vec<Span> = Vec::new();
    let mut attributes: Vec<CardAttribute> = Vec::new();
    let mut races: Vec<String> = Vec::new();
    for f in filters {
        match f {
            Filter::NameHas(f) => words.push(kotlin::lowercase(&f.word)),
            Filter::Name(f) => named.extend(name_of(f.card).map(|n| kotlin::lowercase(&n))),
            Filter::Level(f) => spans.push(f.span),
            Filter::Attribute(f) => attributes.extend(&f.any.0),
            Filter::Race(f) => races.extend(f.any.0.iter().map(|t| kotlin::lowercase(t))),
            _ => {}
        }
    }
    words.extend(r.script.also_named.iter().map(|n| kotlin::lowercase(n)));
    let quoted = QUOTED.find_all(&r.text);
    let quoted = quoted.iter().map(|m| kotlin::trim(&m.groups[1]));
    for q in distinct(quoted.filter(|q| !q.is_empty() && !kotlin::equals_ignore_case(q, &r.card.name))) {
        let low = kotlin::lowercase(q);
        if !named.contains(&low) && !words.iter().any(|w| low.contains(w.as_str()) || w.contains(&low)) {
            let what =
                format!("The text names \"{q}\"; nothing in the script reads that name (fx.name or fx.nameHas).");
            out.warn("names", what, None);
        }
    }
    let levels = |of: &Regex| {
        distinct(of.find_all(&r.low).into_iter().map(|m| m.groups[1].parse::<i32>().expect("one or two digits")))
    };
    for n in levels(&LEVEL_OR_LOWER) {
        if !spans.iter().any(|s| s.max == Some(n)) {
            let what = format!("The text says \"Level {n} or lower\"; no filter says fx.level(null, {n}).");
            out.warn("level", what, None);
        }
    }
    for n in levels(&LEVEL_OR_HIGHER) {
        if !spans.iter().any(|s| s.min == Some(n)) {
            let what = format!("The text says \"Level {n} or higher\"; no filter says fx.level({n}, null).");
            out.warn("level", what, None);
        }
    }
    for (a, _) in ATTRIBUTES.iter().filter(|(a, said)| said.contains_match_in(&r.text) && !attributes.contains(a)) {
        let name = a.serial_name();
        let what = format!("The text names {name}; no filter says fx.attribute('{}').", name.to_lowercase());
        out.warn("attribute", what, None);
    }
    for (t, _) in RACES.iter().filter(|(_, said)| said.contains_match_in(&r.text)) {
        if !races.contains(&t.to_lowercase()) {
            out.warn("race", format!("The text names {t} monsters; no filter says fx.race('{t}')."), None);
        }
    }
}

fn counted(r: &Read<'_>, out: &mut Lints) {
    let counted = EFFECT_COLON.find_all(&r.text).len();
    let written = r.active.len() + r.inherent.len();
    if counted > 0 && written > 0 && counted != written && r.script.unsupported.is_empty() {
        let s = if counted == 1 { "" } else { "s" };
        let what = format!("The text reads as {counted} effect{s} with a \":\"; the script writes {written}.");
        out.warn("count", what, None);
    }
}
