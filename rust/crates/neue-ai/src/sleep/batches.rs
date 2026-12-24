//! Message Batches (`SleepBatches`, `AnthropicBatches`): many single messages at half price, answered within a day.
//! Anthropic's API only. Results are read by the key each was asked under, never by where they stand.

use std::time::Duration;

use neue_core::ai::chat::Usage;
use neue_core::ai::providers::providers::{self, Wire};
use neue_core::ai::wire::anthropic;
use neue_core::json::{self, Element, Object};
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;

use super::deep::Answers;
use crate::anthropic::AnthropicBackend;

/// What an answer may hold.
const MAX_TOKENS: i64 = 1_024;
/// How long before each try again: the library's client tries twice more.
const WAITS: [Duration; 2] = [Duration::from_millis(500), Duration::from_secs(1)];

/// `SleepBatches`.
pub trait Batches {
    /// `create(model, system, asks)`: each ask under its key; the batch's id.
    ///
    /// # Errors
    ///
    /// Why it was not made, in words.
    fn create(&self, model: &str, system: &str, asks: &[(String, String)]) -> Result<String, String>;

    /// `ended(id)`: whether every ask of it was answered, errored or expired.
    ///
    /// # Errors
    ///
    /// It would not say: why.
    fn ended(&self, id: &str) -> Result<bool, String>;

    /// `results(id)`: each ask's text, none when it errored, expired or was cancelled; and what it used.
    ///
    /// # Errors
    ///
    /// They could not be read: why.
    fn results(&self, id: &str) -> Result<Answers, String>;
}

/// `AnthropicBatches`.
#[derive(Debug)]
pub struct AnthropicBatches {
    api: AnthropicBackend,
    base: Option<String>,
    stop: Stop,
}

/// `batchesFor(connection)`: the batches of `connection`, asked with `key`, where its provider has them.
#[must_use]
pub fn of(connection: &AiConnection, key: Option<&str>, stop: &Stop) -> Option<Box<dyn Batches>> {
    let wire = providers::by_id(Some(&connection.provider)).map(|p| p.wire);
    let key = key.filter(|_| wire == Some(Wire::Anthropic))?;
    let api = AnthropicBackend::new(key, connection.base_url.as_deref(), stop.clone(), Box::new(|| 0));
    Some(Box::new(AnthropicBatches { api, base: connection.base_url.clone(), stop: stop.clone() }))
}

fn object(entries: Vec<(&str, Element)>) -> Element {
    let mut out = Object::default();
    for (key, value) in entries {
        out.put(key, value);
    }
    Element::Object(out)
}

fn text<'a>(of: &'a Object, key: &str) -> Option<&'a str> {
    of.get(key).and_then(Element::content)
}

impl AnthropicBatches {
    fn at(&self, path: &str) -> String {
        // Beside where the models are listed, under the same base.
        let models = anthropic::models_address(self.base.as_deref(), None);
        format!("{}messages/batches{path}", models.strip_suffix("models").unwrap_or(&models))
    }

    fn asked(&self, url: &str, body: Option<&str>) -> Result<String, String> {
        for wait in WAITS {
            match self.api.said(url, body) {
                Err(why) if why.again => {
                    if self.stop.wait(wait) {
                        return Err("Stopped.".to_string());
                    }
                }
                end => return end.map_err(|why| why.words),
            }
        }
        self.api.said(url, body).map_err(|why| why.words)
    }

    fn read(&self, url: &str, body: Option<&str>) -> Result<Object, String> {
        let said = self.asked(url, body)?;
        match json::parse(&said) {
            Ok(Element::Object(o)) => Ok(o),
            _ => Err("The batch's answer could not be read.".to_string()),
        }
    }
}

impl Batches for AnthropicBatches {
    fn create(&self, model: &str, system: &str, asks: &[(String, String)]) -> Result<String, String> {
        let words = |s: &str| Element::string(s);
        let one = |(id, user): &(String, String)| {
            let message = object(vec![("role", words("user")), ("content", words(user))]);
            let params = object(vec![
                ("max_tokens", Element::literal(MAX_TOKENS.to_string())),
                ("messages", Element::Array(vec![message])),
                ("model", words(model)),
                ("system", words(system)),
            ]);
            object(vec![("custom_id", words(id)), ("params", params)])
        };
        let body = object(vec![("requests", Element::Array(asks.iter().map(one).collect()))]);
        let made = self.read(&self.at(""), Some(&json::to_text(&body)))?;
        text(&made, "id").map(str::to_string).ok_or_else(|| "The batch has no id.".to_string())
    }

    fn ended(&self, id: &str) -> Result<bool, String> {
        let batch = self.read(&self.at(&format!("/{id}")), None)?;
        Ok(text(&batch, "processing_status") == Some("ended"))
    }

    fn results(&self, id: &str) -> Result<Answers, String> {
        let said = self.asked(&self.at(&format!("/{id}/results")), None)?;
        let mut out = Answers::new();
        for line in said.lines().filter(|line| !line.trim_ascii().is_empty()) {
            let Ok(Element::Object(one)) = json::parse(line) else {
                return Err("The batch's results could not be read.".to_string());
            };
            let Some(key) = text(&one, "custom_id") else { continue };
            let result = one.get("result").and_then(Element::as_object);
            let message = result
                .filter(|r| text(r, "type") == Some("succeeded"))
                .and_then(|r| r.get("message"))
                .and_then(Element::as_object);
            out.insert(key.to_string(), message.map_or((None, Usage::default()), answered));
        }
        Ok(out)
    }
}

/// A message's words, and what it used.
fn answered(message: &Object) -> (Option<String>, Usage) {
    let blocks = match message.get("content") {
        Some(Element::Array(blocks)) => blocks.as_slice(),
        _ => &[],
    };
    let words = blocks.iter().filter_map(Element::as_object).filter(|b| text(b, "type") == Some("text"));
    let said: Vec<&str> = words.filter_map(|b| text(b, "text")).collect();
    let used = message.get("usage").and_then(Element::as_object);
    let of = |key: &str| used.and_then(|u| u.get(key)).and_then(Element::long_or_null).unwrap_or(0);
    (Some(said.join("\n")), Usage { input: of("input_tokens"), output: of("output_tokens"), ..Usage::default() })
}
