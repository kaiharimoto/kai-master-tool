//! `core/ai/code/PriorPackage.kt`: a `prior` package's answer as a search's guess at the other seat's hidden cards, only
//! from a package admitted on this device for its exact file.
//!
//! Parity lane: `ai-code`.

use crate::duel::search::worlds::Prior;
use crate::json::Element;
use crate::kotlin;

/// `PriorPackage.MOST`.
pub const MOST: usize = 300;

/// `PriorPackage.read(answer, admitted, card)`.
///
/// # Errors
///
/// Why there is no guess to read (`Read.why`).
pub fn read(answer: Option<&Element>, admitted: bool, card: impl Fn(&str) -> Option<i32>) -> Result<Prior, String> {
    if !admitted {
        return Err("the package is not admitted on this device: a prior feeds a search seat only once admitted here"
            .to_string());
    }
    let o = answer.and_then(Element::as_object).ok_or("a prior answers each card's chance of being held")?;
    let size = o.keys().count();
    if size == 0 {
        return Err("it names no card".to_string());
    }
    if size > MOST {
        return Err(format!("it names {size} cards; a prior holds at most {MOST}"));
    }
    let mut chance: Vec<(i32, f64)> = Vec::new();
    for (name, v) in o.entries() {
        let p = v
            .content()
            .and_then(kotlin::to_double_or_null)
            .ok_or_else(|| format!("{name}'s chance is not a number"))?;
        if !(0.0..=1.0).contains(&p) {
            return Err(format!("{name}'s chance {} is not between 0 and 1", kotlin::double_to_string(p)));
        }
        let code = card(name).ok_or_else(|| format!("no card is called {name}"))?;
        match chance.iter_mut().find(|(c, _)| *c == code) {
            Some(held) => held.1 = p,
            None => chance.push((code, p)),
        }
    }
    Ok(Prior::Interaction(chance))
}
