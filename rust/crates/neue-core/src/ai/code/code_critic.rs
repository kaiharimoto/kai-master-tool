//! `core/ai/code/CodeCritic.kt`: the critic (W.4c): after the gates pass, a model reads the package and may only veto
//! it. It never admits what the gates refused, and it fails closed: no verdict, one that does not parse, an error or no
//! connection, and the package is not admitted.
//!
//! Parity lane: `ai-code`.

use crate::ai::take;
use crate::ai::tool_spec::{self, ToolGroup, ToolSpec, schema};
use crate::json::Object;
use crate::kotlin;

use super::admission::{Admission, Gate};
use super::code_package::CodePackage;

/// `CodeCritic.TOOL`.
pub const TOOL: &str = "critic_verdict";
/// `CodeCritic.GATE`.
pub const GATE: &str = "a critic found nothing wrong";
/// `CodeCritic.MAX`: the most of main and of its tests a critic reads: a longer package is refused, never read in part.
pub const MAX: usize = 12_000;

/// `CodeCritic.SYSTEM`.
pub const SYSTEM: &str = "\
You are the critic of a package of code another assistant wrote for a Yu-Gi-Oh! deck's library. The app has already
run its tests twice, against its own maths, against mutants, and checked its output's shape; it passed. You look for
what tests miss, and you may only veto:
- it answers a different question than its summary says, or quietly assumes what the deck does not hold;
- a number it reports is not what its code computes, or is copied in rather than computed;
- its tests check its code against itself, so they would pass whatever it computed;
- it reads the time, keeps state between runs, or depends on the order of anything unordered.
Veto only for a fault you can point at in the code shown, and say where. If you find none, pass.
Answer with one call of critic_verdict, and nothing else.";

/// `CodeCritic.SPEC`.
#[must_use]
pub fn spec() -> ToolSpec {
    let mut spec = ToolSpec::new(
        TOOL,
        "Your verdict on the package shown: pass, or veto with why. One call; nothing else is yours to do.",
        schema(|b| {
            b.enumeration("verdict", "pass, or veto", &["pass", "veto"], true);
            b.string("why", "Why, in a sentence or two the person will read", true);
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

/// `CodeCritic.brief(p, a)`.
#[must_use]
pub fn brief(p: &CodePackage, a: &Admission) -> String {
    let mut out = format!("Package {}@{}, a {}: {}\n\n", p.name, p.version, p.kind, p.summary);
    out += &format!("## main\n```js\n{}\n```\n\n## tests\n```js\n{}\n```\n\n## the app's gates\n", p.main, p.tests);
    for g in &a.gates {
        let words = if kotlin::is_blank(&g.words) { String::new() } else { format!(" — {}", g.words) };
        out += &format!("- {}: {}{words}\n", g.name, if g.ok { "passed" } else { "failed" });
    }
    if a.mutants > 0 {
        let missed = a.survivors.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
        let missed = if missed.is_empty() { missed } else { format!("; missed: {missed}") };
        out += &format!("- mutants caught: {} of {}{missed}\n", a.killed, a.mutants);
    }
    if !a.flags.is_empty() {
        out += &format!("- noticed: {}\n", a.flags.join(", "));
    }
    out + &format!("\nExample arguments: {}", p.example)
}

fn gate(ok: bool, words: String) -> Gate {
    Gate { name: GATE.to_string(), ok, words }
}

/// `CodeCritic.read(input)`: a pass, a veto with its why, and anything else a veto.
#[must_use]
pub fn read(input: Option<&Object>) -> Gate {
    let said = |key: &str| input.and_then(|i| tool_spec::string(i, key)).map(kotlin::trim);
    let why = take(said("why").unwrap_or_default(), 600);
    match said("verdict").map(kotlin::lowercase).as_deref() {
        Some("pass") => gate(true, why),
        Some("veto") => {
            gate(false, format!("vetoed: {}", if kotlin::is_blank(&why) { "no reason given" } else { &why }))
        }
        _ => closed("the critic gave no verdict"),
    }
}

/// `CodeCritic.closed(why)`: the critic could not judge it: refused, never let through.
#[must_use]
pub fn closed(why: &str) -> Gate {
    gate(false, format!("not judged ({why}): a package goes in only past the critic"))
}

/// `CodeCritic.Verdict`: the critic's gate and the model it ran on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// `gate`.
    pub gate: Gate,
    /// `model`: empty when none ran.
    pub model: String,
}

/// `CodeCritic.judged(a, v, author)`: both models recorded.
#[must_use]
pub fn judged(a: &Admission, v: &Verdict, author: &str) -> Admission {
    Admission { author: author.to_string(), critic: v.model.clone(), ..with_verdict(a, &v.gate) }
}

/// `CodeCritic.withVerdict(a, gate)`: only ever made stricter by it.
#[must_use]
pub fn with_verdict(a: &Admission, gate: &Gate) -> Admission {
    let mut gates: Vec<Gate> = a.gates.iter().filter(|g| g.name != GATE).cloned().collect();
    gates.push(gate.clone());
    Admission { gates, ..a.clone() }
}

/// `CodeCritic.tooLong(p)`: why it is too long for the critic to read whole.
#[must_use]
pub fn too_long(p: &CodePackage) -> Option<String> {
    let (main, tests) = (kotlin::length(&p.main), kotlin::length(&p.tests));
    if main > MAX {
        return Some(format!("main is {main} characters; the critic reads at most {MAX} whole"));
    }
    (tests > MAX).then(|| format!("the tests are {tests} characters; the critic reads at most {MAX} whole"))
}
