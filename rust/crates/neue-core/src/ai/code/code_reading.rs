//! `core/ai/code/CodeReading.kt`: a classifier package's answer kept as a reading of its own (W.4e), labelled Ai's code
//! wherever it shows, never folded into the event's odds.
//!
//! Parity lane: `ai-code`.

use crate::json::{Element, Object};
use crate::kotlinx::{self, Config, Map};
use crate::kotlinx_class;

use super::code_package::{self, CodePackage};

const JSON: Config = Config { ignore_unknown_keys: true, pretty_print: true, ..Config::DEFAULT };

kotlinx_class! {
    /// `CodeReading`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CodeReading {
        /// `name`.
        "name" => pub name: String,
        /// `version`.
        "version" => pub version: i32,
        /// `code`: the package and file that computed it, as proofs name them.
        "code" => pub code: String,
        /// `summary`.
        "summary" => pub summary: String = String::new(),
        /// `at`.
        "at" => pub at: i64 = 0,
        /// `classes`: each hand to its class.
        "classes" => pub classes: Map<String, String> = Map(Vec::new()),
    }
}

impl CodeReading {
    /// `counts`: how many hands in each class, the largest first.
    #[must_use]
    pub fn counts(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        for (_, class) in &self.classes.0 {
            match out.iter_mut().find(|(k, _)| k == class) {
                Some(counted) => counted.1 += 1,
                None => out.push((class.clone(), 1)),
            }
        }
        out.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        out
    }

    /// `words()`.
    #[must_use]
    pub fn words(&self) -> String {
        let counts: Vec<String> = self.counts().iter().take(6).map(|(k, n)| format!("{n} {k}")).collect();
        let code = self.code.split('#').next().unwrap_or_default();
        format!("Ai's code ({code}): {} hands — {}.", self.classes.0.len(), counts.join(", "))
    }
}

/// `CodeReading.dir(deck)`.
#[must_use]
pub fn dir(deck: &str) -> String {
    format!("{}/readings", code_package::dir(deck))
}

/// `CodeReading.path(deck, name)`.
#[must_use]
pub fn path(deck: &str, name: &str) -> String {
    format!("{}/{name}.json", dir(deck))
}

/// `CodeReading.read(text)`.
#[must_use]
pub fn read(text: Option<&str>) -> Option<CodeReading> {
    text.and_then(|t| kotlinx::decode(t, &JSON).ok())
}

/// `CodeReading.write(r)`.
#[must_use]
pub fn write(r: &CodeReading) -> String {
    kotlinx::encode(r, &JSON).unwrap_or_default()
}

/// `CodeReading.of(p, code, answer, at)`: a classifier's answer as a reading, or none when it is not hands to class
/// names.
#[must_use]
pub fn of(p: &CodePackage, code: &str, answer: &Object, at: i64) -> Option<CodeReading> {
    let class = |(hand, v): (&str, &Element)| match v {
        Element::Primitive { content, is_string: true } => Some((hand.to_string(), content.clone())),
        _ => None,
    };
    Some(CodeReading {
        name: p.name.clone(),
        version: p.version,
        code: code.to_string(),
        summary: p.summary.clone(),
        at,
        classes: Map(answer.entries().map(class).collect::<Option<_>>()?),
    })
}
