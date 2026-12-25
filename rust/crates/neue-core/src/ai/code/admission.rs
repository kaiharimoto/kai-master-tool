//! `core/ai/code/Admission.kt`: admission by code (W.4b). Gates 0 to 5 in order, each named and kept, the first that
//! fails ending it; the critic comes after and may only veto. What runs a script is handed in: the World's sandbox is a
//! later slice.
//!
//! Parity lane: `ai-code`.

use std::sync::LazyLock;

use crate::ai::{distinct, take, units};
use crate::json::Element;
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::kotlinx_class;

use super::agent_recipe;
use super::code_package::CodePackage;
use super::{mutants, package_harness};
use crate::duel::effects::goldfish::goldfish_result;

/// `Admission.SAME_MODEL`.
pub const SAME_MODEL: &str = "checked by the same model that wrote it";

/// `Admit.REFERENCES`: the app's own references a real test checks against.
pub const REFERENCES: &[&str] = &[
    "ygo.comb",
    "ygo.hypergeo",
    "ygo.atLeast",
    "ygo.atMost",
    "ygo.handOdds",
    "ygo.simulate",
    "ygo.rate",
    "ygo.stats",
    "ygo.use",
    "ygo.duel",
    "ygo.deal",
];

/// `Admit.MUTANTS_DESK`.
pub const MUTANTS_DESK: usize = 20;
/// `Admit.MUTANTS_PHONE`.
pub const MUTANTS_PHONE: usize = 10;
/// `Admit.BUDGET_DESK_MS`.
pub const BUDGET_DESK_MS: i64 = 180_000;
/// `Admit.BUDGET_PHONE_MS`.
pub const BUDGET_PHONE_MS: i64 = 60_000;

kotlinx_class! {
    /// `Admission.Gate`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Gate {
        /// `name`.
        "name" => pub name: String,
        /// `ok`.
        "ok" => pub ok: bool,
        /// `words`.
        "words" => pub words: String,
    }
}

kotlinx_class! {
    /// `Admission`: each gate's result, the mutants, and the words of why.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Admission {
        /// `gates`.
        "gates" => pub gates: Vec<Gate>,
        /// `killed`.
        "killed" => pub killed: i32 = 0,
        /// `mutants`.
        "mutants" => pub mutants: i32 = 0,
        /// `survivors`.
        "survivors" => pub survivors: Vec<String> = Vec::new(),
        /// `flags`: for the critic, what code saw but does not refuse alone.
        "flags" => pub flags: Vec<String> = Vec::new(),
        /// `at`.
        "at" => pub at: i64 = 0,
        /// `author`: the model that wrote the package.
        "author" => pub author: String = String::new(),
        /// `critic`: the critic's.
        "critic" => pub critic: String = String::new(),
    }
}

impl Admission {
    /// `passed`.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.gates.iter().all(|g| g.ok)
    }

    /// `sameModel`: the critic ran on the very model that wrote it.
    #[must_use]
    pub fn same_model(&self) -> bool {
        !kotlin::is_blank(&self.author) && self.author == self.critic
    }

    /// `sameModelWords`.
    #[must_use]
    pub fn same_model_words(&self) -> String {
        if self.same_model() { format!(" — {SAME_MODEL}") } else { String::new() }
    }
}

fn gate(name: &str, ok: bool, words: String) -> Gate {
    Gate { name: name.to_string(), ok, words }
}

/// `Admit.Ran`: a run's last value as data, or why it failed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ran {
    /// `data`.
    pub data: Option<Element>,
    /// `err`.
    pub err: String,
    /// `timedOut`.
    pub timed_out: bool,
}

/// What the gates came to so far.
struct Gates {
    kept: Admission,
}

impl Gates {
    /// Keeps the gate; whether it passed.
    fn pass(&mut self, name: &str, ok: bool, words: String) -> bool {
        self.kept.gates.push(gate(name, ok, words));
        ok
    }
}

/// `Admit.EXAMPLE`: the gate that a package's own example is answered.
pub const EXAMPLE: &str = "its example runs";
const SECOND_WAY: &str = "checked a second way";
const NO_NUMBER: &str = "its answer is not a number";
const HELD: &str = "its number is held to the app's own";
/// `Admit.ALONE`: said with what a package answers when it does not vouch ([`vouches`]), in the person's words.
pub const ALONE: &str = "Not checked a second way: Ai's code worked this out, and nothing else confirmed it.";
/// `SHAPED`: the kinds whose answer has a shape of its own to be read as ([`decodes`]).
const SHAPED: [&str; 4] = ["agent", "target", "classifier", "prior"];

/// `Admit.onNothing(a, kind)`: whether `a` let a package in on nothing: admitted before [`EXAMPLE`] was a gate, when an example
/// that failed and an answer that is no number read the same. Of a kind whose shape is checked, a failed run was refused as
/// answering nothing; of the others such an admission is no longer one, and the package is judged again.
#[must_use]
pub fn on_nothing(a: &Admission, kind: Option<&str>) -> bool {
    !a.gates.iter().any(|g| g.name == EXAMPLE)
        && a.gates.iter().any(|g| g.name == SECOND_WAY && g.ok && g.words == NO_NUMBER)
        && !kind.is_some_and(|kind| SHAPED.contains(&kind))
}

/// `Admit.vouches(a)`: whether a number of the package `a` let in may prove anything: only where its own example answered a
/// number a test holds to the app's maths. One that answers nothing for its example and a number for other arguments, or its
/// numbers inside an object or in its lines alone, passed the gates with no number ever checked.
#[must_use]
pub fn vouches(a: &Admission) -> bool {
    a.passed() && a.gates.iter().any(|g| g.name == SECOND_WAY && g.words == HELD)
}

/// `Admit.admit(p, run, phone, now, clock)`.
pub fn admit(
    p: &CodePackage,
    mut run: impl FnMut(&str) -> Ran,
    phone: bool,
    now: i64,
    clock: impl FnMut() -> i64,
) -> Admission {
    let mut g = Gates {
        kept: Admission {
            gates: Vec::new(),
            killed: 0,
            mutants: 0,
            survivors: Vec::new(),
            flags: Vec::new(),
            at: now,
            author: String::new(),
            critic: String::new(),
        },
    };
    // 0. Deterministic: the harness seeds Math.random and fixes Date; said so.
    g.pass("deterministic", true, "Math.random seeded and Date fixed for every run".to_string());
    // 1. Its tests pass, twice, the same.
    let script = package_harness::tests(&p.main, &p.tests, package_harness::SEED);
    let first = run(&script);
    let second = run(&script);
    let report = cases(&first);
    let failed = if !first.err.is_empty() {
        Some(format!("its tests did not run: {}", take(&first.err, 200)))
    } else if report.is_empty() {
        Some("it has no tests (ygo.test.case)".to_string())
    } else if let Some((name, _)) = report.iter().find(|(_, ok)| !ok) {
        Some(format!("a test failed: {name}"))
    } else if first.data != second.data {
        Some("its tests gave a different report the second time: it is not deterministic".to_string())
    } else {
        None
    };
    let passed = failed.is_none();
    let words = failed.unwrap_or_else(|| format!("{} tests passed, twice, the same", report.len()));
    if !g.pass("tests pass twice", passed, words) {
        return g.kept;
    }
    // 2. Its tests are real: at least one checks against the app's own maths, instruments or engine.
    let refs: Vec<&str> = REFERENCES.iter().copied().filter(|r| p.tests.contains(r)).collect();
    g.kept.flags = shared_literals(p);
    let words = if refs.is_empty() {
        format!(
            "no test checks against the app's own maths, instruments or engine ({} …): a test that only repeats main's \
             answer proves nothing",
            REFERENCES[..5].join(", ")
        )
    } else {
        format!("checked against {}", refs.join(", "))
    };
    if !g.pass("tests are real", !refs.is_empty(), words) {
        return g.kept;
    }
    // 3. Its tests catch mutants.
    if !catch_mutants(&mut g, p, &mut run, phone, clock) {
        return g.kept;
    }
    // 4. It answers its own example: the two gates after this read that answer, and a run that failed gave them nothing to
    // refuse.
    let answer = if package_harness::is_json(&p.example) {
        run(&package_harness::run(&p.main, &p.example, package_harness::SEED))
    } else {
        Ran { err: "they are not JSON".to_string(), ..Ran::default() }
    };
    let broke = if answer.timed_out {
        Some("it ran out of time on its example arguments".to_string())
    } else if answer.err.is_empty() {
        None
    } else {
        Some(format!("it failed on its example arguments: {}", take(&answer.err, 200)))
    };
    let ran = broke.is_none();
    if !g.pass(EXAMPLE, ran, broke.unwrap_or_else(|| "main answered its example arguments".to_string())) {
        return g.kept;
    }
    // 5. A number it answers is checked a second way.
    // One in quotes is a word, "NaN" too: no test holds it to a number.
    let number = |a: &Element| matches!(a, Element::Primitive { content, is_string: false } if kotlin::to_double_or_null(content).is_some());
    let numeric = answered(answer.data.as_ref()).is_some_and(number);
    let referred = |a: &String| a.contains("main(") && REFERENCES.iter().any(|r| a.contains(r));
    let second_way = !numeric || assertions(&p.tests).iter().any(referred);
    let words = if !numeric {
        NO_NUMBER
    } else if second_way {
        HELD
    } else {
        "it answers a number no test works out a second way with the app's maths or instruments"
    };
    if !g.pass(SECOND_WAY, second_way, words.to_string()) {
        return g.kept;
    }
    // 6. Typed outputs decode.
    let wrong = decodes(&p.kind, answer.data.as_ref());
    let ok = wrong.is_none();
    g.pass("its output decodes", ok, wrong.unwrap_or_else(|| format!("its answer has the shape a {} gives", p.kind)));
    g.kept
}

/// Gate 3: at least half the wrong versions of `main` caught, a run past the budget counted as survived.
fn catch_mutants(
    g: &mut Gates,
    p: &CodePackage,
    run: &mut impl FnMut(&str) -> Ran,
    phone: bool,
    mut clock: impl FnMut() -> i64,
) -> bool {
    let (most, budget) = if phone { (MUTANTS_PHONE, BUDGET_PHONE_MS) } else { (MUTANTS_DESK, BUDGET_DESK_MS) };
    let all = mutants::pick(&p.main, most);
    let started = clock();
    let mut killed: usize = 0;
    let mut survivors = Vec::new();
    for m in &all {
        let out = if clock() - started > budget {
            Ran { timed_out: true, ..Ran::default() }
        } else {
            run(&package_harness::tests(&m.code, &p.tests, package_harness::SEED))
        };
        if !out.timed_out && (!out.err.is_empty() || cases(&out).iter().any(|(_, ok)| !ok)) {
            killed += 1;
        } else {
            survivors.push(format!("{}: {}{}", m.kind, m.words, if out.timed_out { " (out of time)" } else { "" }));
        }
    }
    let enough = killed * 2 >= all.len();
    let words = if all.is_empty() {
        "main has nothing to mutate".to_string()
    } else {
        let lived = survivors.iter().take(5).cloned().collect::<Vec<_>>().join("; ");
        let lived = if enough { String::new() } else { format!("; these lived: {lived}") };
        format!("{killed} of {} mutants caught{lived}", all.len())
    };
    g.kept.killed = i32::try_from(killed).unwrap_or(i32::MAX);
    g.kept.mutants = i32::try_from(all.len()).unwrap_or(i32::MAX);
    g.kept.survivors = survivors;
    g.pass("tests catch mutants", enough, words)
}

fn answered(data: Option<&Element>) -> Option<&Element> {
    data.and_then(Element::as_object).and_then(|o| o.get("answer"))
}

/// `Admit.cases(r)`: a test's report read as (name, passed). Kotlin throws on a name or a result that is an object or a
/// list, which the harness never writes; here it reads as no name, and as failed.
#[must_use]
pub fn cases(r: &Ran) -> Vec<(String, bool)> {
    let Some(Element::Array(all)) = &r.data else { return Vec::new() };
    all.iter()
        .filter_map(Element::as_object)
        .map(|o| {
            let said = |key: &str| o.get(key).filter(|e| **e != Element::Null).and_then(Element::content);
            let ok = said("ok").is_some_and(|w| kotlin::equals_ignore_case(w, "true"));
            (said("name").unwrap_or_default().to_string(), ok)
        })
        .collect()
}

/// `Admit.assertions(tests)`: each `eq(…)` and `near(…)`'s own arguments.
#[must_use]
pub fn assertions(tests: &str) -> Vec<String> {
    static OPENS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:eq|near)\(", false));
    let all = units(tests);
    let mut out = Vec::new();
    for m in OPENS.find_all(tests) {
        let from = m.units(tests).1 - 1;
        let mut depth = 0;
        for (k, c) in all.iter().enumerate().skip(from) {
            if *c == u16::from(b'(') {
                depth += 1;
            }
            if *c == u16::from(b')') {
                depth -= 1;
                if depth == 0 {
                    out.push(crate::ai::text_of(&all[from + 1..k]));
                    break;
                }
            }
        }
    }
    out
}

/// Numbers written both in main and as an expected value: for the critic, never a refusal alone.
fn shared_literals(p: &CodePackage) -> Vec<String> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?<![\w.])\d+\.\d+|(?<![\w.])\d{2,}", false));
    static EXPECTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:eq|near)\([^,]*,\s*([0-9.]+)", false));
    let in_main: Vec<String> = NUMBER.find_all(&p.main).iter().map(|m| m.value().to_string()).collect();
    let expected = EXPECTED.find_all(&p.tests).into_iter().map(|m| m.group(1).to_string());
    distinct(expected.filter(|n| in_main.contains(n)))
        .iter()
        .map(|n| format!("{n} is in main and expected by a test: is the answer written in?"))
        .collect()
}

/// `Admit.decodes(kind, data)`: why `data` is not the shape `kind` answers, or none.
#[must_use]
pub fn decodes(kind: &str, data: Option<&Element>) -> Option<String> {
    let Some(answer) = answered(data) else {
        return (!["instrument", "evaluator"].contains(&kind)).then(|| "it answers nothing".to_string());
    };
    let of = answer.as_object();
    let wrong = |ok: bool, words: &str| (!ok).then(|| words.to_string());
    match kind {
        // W.4f: an agent's answer is its recipe, read as spawning reads it.
        "agent" => agent_recipe::read(Some(answer)).err(),
        "target" => target(answer),
        "classifier" => {
            let named = |v: &Element| matches!(v, Element::Primitive { is_string: true, .. });
            wrong(of.is_some_and(|o| o.entries().all(|(_, v)| named(v))), "a classifier answers hands → class names")
        }
        "prior" => {
            let chance = |v: &Element| v.content().and_then(kotlin::to_double_or_null);
            let fits = |v: &Element| chance(v).is_some_and(|p| (0.0..=1.0).contains(&p));
            wrong(
                of.is_some_and(|o| !o.is_empty() && o.entries().all(|(_, v)| fits(v))),
                "a prior answers each card's chance of being held, each between 0 and 1",
            )
        }
        _ => None,
    }
}

/// W.4e: a name, with the goldfish's own conditions, a Mapper preset, or both.
fn target(answer: &Element) -> Option<String> {
    let of = answer.as_object();
    let named = of.and_then(|o| o.get("name")).and_then(|n| match n {
        Element::Primitive { content, is_string: true } if !kotlin::is_blank(content) => Some(content),
        _ => None,
    });
    let (Some(of), Some(name)) = (of, named) else {
        return Some("a target answers {name, goldfish: [conditions], mapper: {preset}}".to_string());
    };
    let (goldfish, mapper) = (of.get("goldfish"), of.get("mapper"));
    if goldfish.is_none() && mapper.is_none() {
        return Some("a target answers a goldfish end board, a Mapper preset, or both".to_string());
    }
    if let Some(all) = goldfish
        && let Err(why) = goldfish_result::target("check", name, "", Some(all), "ai", 0)
    {
        return Some(format!("its goldfish conditions do not read: {why}"));
    }
    mapper
        .filter(|m| m.as_object().is_none())
        .map(|_| "its Mapper preset is an object of the preset's fields".to_string())
}
