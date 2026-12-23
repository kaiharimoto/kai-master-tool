//! `core/world/InstrumentForm.kt`: an instrument as a form: every argument it declares, a field of the right kind, and
//! what was typed turned into the JSON the instrument takes. A blank field is left out, so the instrument's own default
//! holds.
//!
//! Parity lane: `world-forms`.

use std::sync::LazyLock;

use crate::ai::{distinct, double_to_long};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlin::regex::Regex;

use super::instruments::Spec;
use super::study::strs;

/// `FieldKind`: what an argument is drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// The library's decks, the open deck by default.
    Deck,
    /// A condition, one line.
    Condition,
    /// Conditions, one a line.
    Conditions,
    /// A card's name.
    Card,
    /// A group's name.
    Group,
    /// Cards, one a line.
    Cards,
    /// A whole number between the field's bounds.
    Number,
    /// One of the field's options.
    Choice,
    /// Several of them.
    Choices,
    /// On or off.
    Switch,
    /// A JSON object or list.
    Json,
    /// A number, a range or a list.
    Numbers,
}

/// `FormField`: one argument as a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormField {
    /// The argument's key.
    pub name: &'static str,
    /// Its label.
    pub label: &'static str,
    /// Its kind.
    pub kind: FieldKind,
    /// What it takes.
    pub hint: &'static str,
    /// What it holds before anything is typed.
    pub default: &'static str,
    /// The least a number may be.
    pub min: i32,
    /// The most.
    pub max: i32,
    /// What may be chosen.
    pub options: &'static [&'static str],
}

/// `InstrumentForm`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstrumentForm {
    /// The instrument's name.
    pub instrument: &'static str,
    /// What it answers.
    pub question: &'static str,
    /// Its arguments.
    pub fields: &'static [FormField],
}

const fn field(name: &'static str, label: &'static str, kind: FieldKind, hint: &'static str) -> FormField {
    FormField { name, label, kind, hint, default: "", min: 0, max: i32::MAX, options: &[] }
}

const fn number(
    name: &'static str,
    label: &'static str,
    hint: &'static str,
    default: &'static str,
    (min, max): (i32, i32),
) -> FormField {
    FormField { default, min, max, ..field(name, label, FieldKind::Number, hint) }
}

const DECK: FormField = field("deck", "Deck", FieldKind::Deck, "the open deck by default");
const GROUPS: FormField = field(
    "groups",
    "Groups",
    FieldKind::Json,
    "{\"Starters\": [\"Card A\", \"Card B\"]}; the deck's own groups by default",
);
const CONDITIONS: FormField = field(
    "conditions",
    "Conditions",
    FieldKind::Conditions,
    "one a line: Starters>=1 & Hand traps>=1; one per group by default",
);
const SEED: FormField = number("seed", "Seed", "the same seed, the same hands", "1", (0, i32::MAX));

/// `InstrumentForm.ALL`.
pub const ALL: &[InstrumentForm] = &[
    InstrumentForm {
        instrument: "openings",
        question: "How often does the deck open what it needs?",
        fields: &[
            DECK,
            CONDITIONS,
            GROUPS,
            number("goal", "Break down", "which condition, from 1", "1", (1, 50)),
            number("trials", "Trials", "simulated hands each way; 0 for exact only", "50000", (0, 1_000_000)),
            SEED,
            number("samples", "Sample hands", "hands shown", "3", (0, 6)),
        ],
    },
    InstrumentForm {
        instrument: "ratios",
        question: "What is a card's or a group's copies worth?",
        fields: &[
            DECK,
            field("condition", "Condition", FieldKind::Condition, "Starters>=1"),
            field("card", "Card", FieldKind::Card, "a Main Deck card, swept 0 to 3 copies"),
            field("group", "Or a group", FieldKind::Group, "swept around its count"),
            number("grow", "Or blanks to add", "the deck growing", "", (0, 20)),
            number("from", "From", "copies or count", "", (0, 60)),
            number("to", "To", "copies or count", "", (0, 60)),
            field("cut", "Cut", FieldKind::Card, "a card or group that makes room"),
            field("also", "Also watch", FieldKind::Condition, "a second condition"),
            FormField { default: "true", ..field("keep_size", "Keep the size", FieldKind::Switch, "") },
            GROUPS,
        ],
    },
    InstrumentForm {
        instrument: "optimize",
        question: "Which role counts open best?",
        fields: &[
            field("roles", "Roles", FieldKind::Json, "{\"Starters\": [8, 15], \"Hand traps\": [9, 12], \"Bricks\": 2}"),
            field("goal", "Goal", FieldKind::Condition, "a condition over the roles"),
            field("versus", "Versus", FieldKind::Condition, "a second goal: the frontier between the two"),
            FormField { default: "40", ..field("size", "Deck size", FieldKind::Numbers, "40, or 40-42") },
            FormField {
                default: "both",
                options: &["first", "second", "both"],
                ..field("turn", "Turn", FieldKind::Choice, "")
            },
            number("top", "Rows", "", "10", (1, 100)),
            DECK,
        ],
    },
    InstrumentForm {
        instrument: "draws",
        question: "How likely is it seen by turn N?",
        fields: &[
            DECK,
            field("target", "Card or group", FieldKind::Card, "at least one"),
            FormField { hint: "or conditions, one a line", ..CONDITIONS },
            number("turns", "Turns", "", "5", (1, 20)),
            field("extra", "Extra seen", FieldKind::Numbers, "beyond the draw each turn: a number, or a list per turn"),
            GROUPS,
        ],
    },
    InstrumentForm {
        instrument: "combos",
        question: "How often does each combo open?",
        fields: &[
            DECK,
            field(
                "combos",
                "Combos",
                FieldKind::Json,
                "[{\"name\": \"\u{2026}\", \"needs\": [\"Card A\", \"Starters\"]}]; the deck's saved combos by default",
            ),
            GROUPS,
        ],
    },
    InstrumentForm {
        instrument: "siding",
        question: "What does a side plan do to the odds?",
        fields: &[
            DECK,
            field("out", "Out", FieldKind::Cards, "one a line: 2 Called by the Grave"),
            field("in", "In", FieldKind::Cards, "one a line, from the Side Deck"),
            CONDITIONS,
            GROUPS,
        ],
    },
    InstrumentForm {
        instrument: "card_web",
        question: "Who searches or summons whom?",
        fields: &[
            DECK,
            FormField {
                default: "main, extra",
                options: &["main", "extra", "side"],
                ..field("include", "Include", FieldKind::Choices, "")
            },
        ],
    },
    InstrumentForm { instrument: "composition", question: "What is the deck made of?", fields: &[DECK] },
    InstrumentForm {
        instrument: "matchups",
        question: "How do the logged games read?",
        fields: &[
            field("deck", "Deck", FieldKind::Deck, "whose games; all for every deck"),
            field(
                "shares",
                "Field",
                FieldKind::Json,
                "{\"Snake-Eye\": 30, \"Tenpai\": 20}; the event's field by default",
            ),
        ],
    },
    InstrumentForm {
        instrument: "goldfish",
        question: "How often do the written effects reach an end board?",
        fields: &[
            DECK,
            field("target", "Target", FieldKind::Condition, "a kept target's name (fx_target names one)"),
            FormField {
                default: "first",
                options: &["first", "second"],
                ..field("going", "Going", FieldKind::Choice, "")
            },
            number("hands", "Hands", "dealt from the seed", "2000", (1, 20_000)),
            SEED,
            number("budget", "Budget", "engine moves a hand", "20000", (100, 1_000_000)),
            field("combo", "This line", FieldKind::Condition, "a saved combo's name: that line only; empty to search"),
        ],
    },
];

/// `InstrumentForm.of(name)`.
#[must_use]
pub fn of(name: &str) -> Option<&'static InstrumentForm> {
    ALL.iter().find(|f| f.instrument == name)
}

fn parts<'t>(items: impl Iterator<Item = &'t str>) -> Vec<String> {
    items.map(kotlin::trim).filter(|x| !x.is_empty()).map(str::to_string).collect()
}

fn long(n: i64) -> Element {
    Element::literal(n.to_string())
}

fn numbers(f: &FormField, raw: &str) -> Result<Element, String> {
    static RANGE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^(\\d+)\\s*[-\u{2013}]\\s*(\\d+)$", false));
    if let Some(n) = kotlin::to_double_or_null(raw) {
        return Ok(long(double_to_long(n)));
    }
    if let Some(m) = RANGE.find(raw) {
        let end = |i: usize| {
            kotlin::to_long_or_null(m.group(i)).map(long).ok_or_else(|| format!("For input string: \"{}\"", m.group(i)))
        };
        return Ok(Element::Array(vec![end(1)?, end(2)?]));
    }
    let one = |p: &String| {
        kotlin::to_long_or_null(p)
            .map(long)
            .ok_or_else(|| format!("{}: a number, a range like 40-42, or a list like 1, 1, 2", f.label))
    };
    Ok(Element::Array(parts(raw.split(',')).iter().map(one).collect::<Result<_, _>>()?))
}

impl FormField {
    fn read(&self, raw: &str) -> Result<Element, String> {
        Ok(match self.kind {
            FieldKind::Deck | FieldKind::Condition | FieldKind::Card | FieldKind::Group | FieldKind::Choice => {
                Element::string(raw)
            }
            FieldKind::Conditions | FieldKind::Cards => strs(&parts(kotlin::lines(raw).into_iter())),
            FieldKind::Choices => strs(&parts(raw.split(','))),
            FieldKind::Switch => {
                let on = ["true", "yes", "on", "1"].contains(&kotlin::lowercase(raw).as_str());
                Element::literal(on.to_string())
            }
            FieldKind::Number => {
                let n = kotlin::to_long_or_null(raw).ok_or_else(|| format!("{}: a whole number", self.label))?;
                if n < i64::from(self.min) || n > i64::from(self.max) {
                    return Err(format!("{}: from {} to {}", self.label, self.min, self.max));
                }
                long(n)
            }
            FieldKind::Numbers => numbers(self, raw)?,
            FieldKind::Json => {
                let Ok(e @ (Element::Object(_) | Element::Array(_))) = json::parse(raw) else {
                    let like = self.hint.split(';').next().filter(|h| !h.is_empty()).unwrap_or("{\"a\": 1}");
                    return Err(format!("{}: JSON, like {like}", self.label));
                };
                e
            }
        })
    }
}

impl InstrumentForm {
    /// `args(values)`: the arguments from what was typed in each field.
    ///
    /// # Errors
    ///
    /// A field that will not read says so.
    pub fn args(&self, values: &[(String, String)]) -> Result<Object, String> {
        let mut out = Object::default();
        for f in self.fields {
            let typed = values.iter().rfind(|(k, _)| k == f.name).map_or("", |(_, v)| kotlin::trim(v));
            if !typed.is_empty() {
                out.put(f.name, f.read(typed)?);
            }
        }
        Ok(out)
    }
}

/// `InstrumentForm.declared(spec)`: the argument names an instrument's words declare.
#[must_use]
pub fn declared(spec: &Spec) -> Vec<String> {
    let mut clauses = vec![String::new()];
    let mut depth = 0_i32;
    for c in spec.args.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => clauses.push(String::new()),
            _ if depth == 0 => clauses.last_mut().expect("a clause").push(c),
            _ => {}
        }
    }
    let plain = |w: &&str| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    let words = clauses
        .iter()
        .flat_map(|c| kotlin::trim(c).split(" or ").flat_map(|alt| kotlin::trim(alt).split(" and ")).map(kotlin::trim));
    distinct(words.filter(plain).map(str::to_string))
}
