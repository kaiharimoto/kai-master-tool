//! Which model a connection asks, chosen by Claude at the desk: all that a settings patch may name of `ai.connections` (IMPROVEMENTS 2, kai's word of
//! 31 December). Kotlin refuses every patch that names them. What the desk does with it is `neue-operator`'s `operate/prefs.rs`.

use crate::ai::cli::CliWeb;
use crate::ai::web::one_line;
use crate::json::{Element, Object};
use crate::stored::generated::AiConnection;

/// The one thing of a connection that a patch may name, kai's word of 31 December (IMPROVEMENTS 2): which model it asks.
const MODEL: &str = "model";
/// What a patch of a connection is told when it asks for anything else.
pub const CONNECTIONS: &str = "Of ai.connections only the model of a connection that is there may change, by its id: {\"ai\":{\"connections\":{\"<id>\":{\"model\":\"<model>\"}}}}. Its address, key, provider, name and limit, a new connection and one taken away are the person's alone; how hard the model thinks is ai.effort.";
/// The longest name of a model.
const MODEL_MOST: usize = 120;

/// The connections' models a patch asks for, each by its connection's id, and the patch without them. A list in their place is left in it, and
/// is refused with it as it ever was ([`operator_reach::refusal`](super::operator_reach::refusal)).
///
/// # Errors
///
/// [`CONNECTIONS`], where it names anything else of a connection; or why the name is no model's.
pub fn models(patch: &Object) -> Result<(Object, Vec<(String, String)>), String> {
    let named = patch.get("ai").and_then(Element::as_object).and_then(|ai| ai.get("connections"));
    let Some(Element::Object(named)) = named else { return Ok((patch.clone(), Vec::new())) };
    let mut out = Vec::new();
    for (id, of) in named.entries() {
        let of = of.as_object().filter(|of| of.keys().eq([MODEL])).ok_or(CONNECTIONS)?;
        match of.get(MODEL) {
            Some(Element::Primitive { content, is_string: true }) if is_model(content) => {
                out.push((id.to_string(), content.clone()));
            }
            _ => return Err(format!("The model of {} is not one a connection can ask.", one_line::called(id, 60))),
        }
    }
    if out.is_empty() {
        return Err(CONNECTIONS.to_string());
    }
    let without = |of: &Object, key: &str| {
        let mut rest = Object::default();
        for (k, v) in of.entries().filter(|(k, _)| *k != key) {
            rest.put(k, v.clone());
        }
        rest
    };
    let ai = patch.get("ai").and_then(Element::as_object).map(|ai| without(ai, "connections")).unwrap_or_default();
    let mut rest = without(patch, "ai");
    if !ai.is_empty() {
        rest.put("ai", Element::Object(ai));
    }
    Ok((rest, out))
}

/// Whether `name` can be a model's: it goes to a program as an argument and into an address, so it is one word, no flag and no way up.
fn is_model(name: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-:/@+[]".contains(c);
    !name.is_empty()
        && name.len() <= MODEL_MOST
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(plain)
        && !name.contains("..")
}

/// Whether a connection called `called` that asks `was` may be made to ask `model`. A model that reads the web by itself does so whatever
/// the web tier says, and is only chosen where the person had such a one already.
///
/// # Errors
///
/// Why not.
pub fn may_ask(called: &str, was: &str, model: &str) -> Result<(), String> {
    if CliWeb::by_itself(was) || !CliWeb::by_itself(model) {
        return Ok(());
    }
    let (model, called) = (one_line::quoted(model, MODEL_MOST), one_line::quoted(called, 60));
    Err(format!(
        "{model} reads the web by itself, whatever Ai's web setting says, and the model {called} asks now does not. Only the owner can choose such a model for it, in Settings \u{203a} Assistant \u{203a} Connections."
    ))
}

/// A connection's model as the 30-day law and the record of Claude's settings name it.
#[must_use]
pub fn model_path(id: &str) -> String {
    format!("ai.connections.{id}.{MODEL}")
}

/// The model the connection called `id` asks. None where no connection is called so, or more than one.
#[must_use]
pub fn model_of<'a>(all: &'a [AiConnection], id: &str) -> Option<&'a str> {
    let mut of = all.iter().filter(|c| c.id == id);
    let one = of.next()?;
    of.next().is_none().then_some(one.model.as_str())
}
