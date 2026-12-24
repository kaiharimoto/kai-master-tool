//! `core/ai/wire/FallbackBlocks.kt`: an answer another of Anthropic's models took over, which its safety check stopped
//! part-way. A `fallback` block stands where the first model ended and the other began: what the first one left unfinished is
//! neither run nor sent back, and the block keeps its place.
//!
//! Parity lanes: `anthropic-stream`, `anthropic-request`.

use crate::json::{self, Element, Object};
use crate::kotlin;

/// `FallbackBlocks.TYPE`.
pub const TYPE: &str = "fallback";

const CALL: &str = "server_tool_use";
const RESULT: &str = "_tool_result";

fn word<'a>(block: &'a Object, key: &str) -> Option<&'a str> {
    match block.get(key) {
        Some(Element::Primitive { content, is_string: true }) => Some(content),
        _ => None,
    }
}

fn is(block: &Object, kind: &str) -> bool {
    word(block, "type") == Some(kind)
}

fn result(block: &Object) -> bool {
    word(block, "type").is_some_and(|t| t.ends_with(RESULT))
}

/// `FallbackBlocks.last(content)`: where the last model took over; none in an answer of one model's own.
#[must_use]
pub fn last(content: &[Object]) -> Option<usize> {
    content.iter().rposition(|b| is(b, TYPE))
}

/// `FallbackBlocks.sentBack(content)`: a whole answer's blocks, as the next request sends them back.
#[must_use]
pub fn sent_back(content: Vec<Object>) -> Vec<Object> {
    let Some(last) = last(&content) else { return content };
    let has = |of: fn(&Object) -> bool, key: &str, id: Option<&str>| {
        id.is_some_and(|id| content.iter().any(|b| of(b) && word(b, key) == Some(id)))
    };
    let stays = |i: usize, block: &Object| {
        i > last
            || match word(block, "type") {
                Some("text" | TYPE) => true,
                Some(CALL) => has(result, "tool_use_id", word(block, "id")),
                _ => result(block) && has(|b| is(b, CALL), "id", word(block, "tool_use_id")),
            }
    };
    let kept: Vec<bool> = content.iter().enumerate().map(|(i, b)| stays(i, b)).collect();
    content.into_iter().zip(kept).filter_map(|(b, stays)| stays.then_some(b)).collect()
}

/// `FallbackBlocks.servedBy(content)`: the model that ended the answer, when another took over from the one asked.
#[must_use]
pub fn served_by(content: &[Object]) -> Option<&str> {
    let to = content[last(content)?].get("to")?.as_object()?;
    word(to, "model").filter(|m| !kotlin::is_blank(m))
}

/// `FallbackBlocks.plain(block)`: a `fallback` block as it is sent back: whose words end and whose begin there, and no more.
#[must_use]
pub fn plain(block: &Object) -> Object {
    let mut out = Object::default();
    out.push("type", Element::string(TYPE));
    for key in ["from", "to"] {
        if let Some(model) = block.get(key).and_then(Element::as_object).and_then(|o| o.get("model")) {
            let mut of = Object::default();
            of.push("model", model.clone());
            out.push(key, Element::Object(of));
        }
    }
    out
}

/// `FallbackBlocks.holds(json)`: whether a turn's kept blocks hold one, which Anthropic takes back only under
/// [`super::anthropic_models::FALLBACK_BETA`].
#[must_use]
pub fn holds(kept: &str) -> bool {
    kept.contains("\"fallback\"")
        && matches!(json::parse(kept), Ok(Element::Array(blocks)) if blocks.iter().any(|b| b.as_object().is_some_and(|b| is(b, TYPE))))
}

/// `FallbackBlocksTest`, by name.
#[cfg(test)]
mod tests {
    use super::{holds, last, plain, sent_back, served_by};
    use crate::json::{self, Element, Object};

    const OVER: &str = r#"{"type":"fallback","from":{"model":"made-up-1"},"to":{"model":"made-up-2"}}"#;
    const BEGUN: [&str; 10] = [
        r#"{"type":"thinking","thinking":"a"}"#,
        r#"{"type":"text","text":"b"}"#,
        r#"{"type":"redacted_thinking","data":"c"}"#,
        r#"{"type":"server_tool_use","id":"s1"}"#,
        r#"{"type":"web_search_tool_result","tool_use_id":"s1"}"#,
        r#"{"type":"server_tool_use","id":"s2"}"#,
        r#"{"type":"web_fetch_tool_result","tool_use_id":"s9"}"#,
        r#"{"type":"connector_text","text":"d"}"#,
        r#"{"type":"tool_use","id":"t1"}"#,
        r#"{"type":"made_up"}"#,
    ];

    fn blocks(of: &[&str]) -> Vec<Object> {
        let Ok(Element::Array(all)) = json::parse(&format!("[{}]", of.join(","))) else { panic!("{of:?}") };
        all.iter().map(|b| b.as_object().expect("a block").clone()).collect()
    }

    #[test]
    fn what_stood_before_another_model_took_over_is_left_out_but_its_words_and_its_whole_searches() {
        let rest = r#"{"type":"thinking","thinking":"e"},{"type":"server_tool_use","id":"s3"},{"type":"tool_use","id":"t2"},{"type":"made_up"}"#;
        let whole = blocks(&[&BEGUN.join(","), OVER, rest]);
        assert_eq!(last(&whole), Some(10));
        assert_eq!(sent_back(whole), blocks(&[BEGUN[1], BEGUN[3], BEGUN[4], OVER, rest]));
        // Two take over: what the second model left unfinished goes too, and each block keeps its place.
        assert_eq!(sent_back(blocks(&[OVER, BEGUN[0], BEGUN[1], BEGUN[8], OVER])), blocks(&[OVER, BEGUN[1], OVER]));
    }

    #[test]
    fn an_answer_of_one_models_own_is_sent_back_whole() {
        let whole = blocks(&BEGUN);
        assert_eq!((last(&whole), served_by(&whole)), (None, None));
        assert_eq!(sent_back(whole.clone()), whole);
    }

    #[test]
    fn the_last_one_to_take_over_answered() {
        assert_eq!(served_by(&blocks(&[OVER, &OVER.replace("made-up-2", "made-up-3")])), Some("made-up-3"));
        assert_eq!(served_by(&blocks(&[r#"{"type":"fallback","to":"made-up"}"#])), None);
        let said = r#"{"type":"fallback","trigger":{"type":"refusal"},"from":{"model":"made-up-1","more":1},"to":{"model":"made-up-2"}}"#;
        assert_eq!(plain(&blocks(&[said])[0]), blocks(&[OVER])[0]);
    }

    #[test]
    fn a_kept_turn_is_asked_whether_it_holds_one() {
        assert!(holds(&format!("[{}, {OVER}]", BEGUN[1])));
        for not in [
            "",
            "[]",
            "not \"fallback\" json",
            r#"[{"type":"text","text":"\"fallback\""}]"#,
            r#"[{"type":"text","text":"fallback"}]"#,
            r#"{"type":"fallback"}"#,
            r#"[["fallback"]]"#,
        ] {
            assert!(!holds(not), "{not}");
        }
    }
}
