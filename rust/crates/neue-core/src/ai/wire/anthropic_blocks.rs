//! What Kotlin's Anthropic library makes of a message's content when it is sent back (`toParam()`): of each block the
//! keys the API takes, in the library's order, and whatever else came with it let go. A block or a part of one that the
//! library does not know is refused, as the library refuses it.
//!
//! The advisor's wire knows two blocks more. The library also knows blocks for `MCP` servers and for compaction, which
//! neither wire ever asks for: here they are blocks it does not know.
//!
//! Parity lane: `anthropic-stream`.

use super::jackson;
use crate::json::{Element, Object};

/// Which of the library's two wires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Which {
    /// `client.messages()`.
    Plain,
    /// `client.beta().messages()`, which the advisor needs.
    Beta,
}

impl Which {
    /// A class's name on this wire.
    #[must_use]
    pub(crate) fn named(self, class: &str) -> String {
        match self {
            Self::Plain => class.to_string(),
            Self::Beta => format!("Beta{class}"),
        }
    }
}

/// What a key holds.
#[derive(Clone, Copy)]
enum Holds {
    /// Whatever it is, as it is.
    Any,
    /// Whatever it is, as it is; it should be this.
    Is(&'static str),
    /// Words.
    Words,
    /// Words the library has names of its own for: those that count as such where the shape is told by them.
    Named(&'static [&'static str]),
    /// A whole number.
    Whole,
    /// Yes or no.
    Yes,
    /// The block's kind, written as the library names it.
    Kind(&'static str),
    One(&'static Shape),
    Many(&'static Shape),
    Of(&'static Union),
    ManyOf(&'static Union),
}

/// A block, or a part of one.
struct Shape {
    keys: &'static [(&'static str, Holds)],
    /// Sent back as it came, keys the library does not know among them.
    whole: bool,
}

/// A key that holds one of several shapes.
struct Union {
    class: &'static str,
    /// Its class has the wire's name before it, as one of the library's own files has and a class within one has not.
    top: bool,
    by: By,
}

enum By {
    /// By the word under `type`.
    Kind(&'static [(&'static str, &'static Shape)]),
    /// The shape that most of it fits.
    Fit(&'static [&'static Shape]),
    /// A list of the one, or the other alone.
    List(&'static Shape, &'static Shape),
}

use Holds::{Any, Is, Kind, Many, ManyOf, Named, Of, One, Whole, Words, Yes};

const fn shape(keys: &'static [(&'static str, Holds)]) -> Shape {
    Shape { keys, whole: false }
}

const fn kept(keys: &'static [(&'static str, Holds)]) -> Shape {
    Shape { keys, whole: true }
}

const fn part(class: &'static str, by: By) -> Union {
    Union { class, top: false, by }
}

static CHAR_LOCATION: Shape = shape(&[
    ("cited_text", Words),
    ("document_index", Whole),
    ("document_title", Words),
    ("end_char_index", Whole),
    ("start_char_index", Whole),
    ("type", Kind("char_location")),
]);
static PAGE_LOCATION: Shape = shape(&[
    ("cited_text", Words),
    ("document_index", Whole),
    ("document_title", Words),
    ("end_page_number", Whole),
    ("start_page_number", Whole),
    ("type", Kind("page_location")),
]);
static BLOCK_LOCATION: Shape = shape(&[
    ("cited_text", Words),
    ("document_index", Whole),
    ("document_title", Words),
    ("end_block_index", Whole),
    ("start_block_index", Whole),
    ("type", Kind("content_block_location")),
]);
static SEARCH_LOCATION: Shape = shape(&[
    ("cited_text", Words),
    ("end_block_index", Whole),
    ("search_result_index", Whole),
    ("source", Words),
    ("start_block_index", Whole),
    ("title", Words),
    ("type", Kind("search_result_location")),
]);
static WEB_LOCATION: Shape = shape(&[
    ("cited_text", Words),
    ("encrypted_index", Words),
    ("title", Words),
    ("type", Kind("web_search_result_location")),
    ("url", Words),
]);
static LOCATIONS: &[(&str, &Shape)] = &[
    ("char_location", &CHAR_LOCATION),
    ("page_location", &PAGE_LOCATION),
    ("content_block_location", &BLOCK_LOCATION),
    ("web_search_result_location", &WEB_LOCATION),
    ("search_result_location", &SEARCH_LOCATION),
];
static CITATION: Union = Union { class: "TextCitation", top: true, by: By::Kind(LOCATIONS) };

// The codes a tool of Anthropic's fails with, each tool's own.
const RUN: &[&str] = &["invalid_tool_input", "unavailable", "too_many_requests", "execution_time_exceeded"];
const BASHED: &[&str] =
    &["invalid_tool_input", "unavailable", "too_many_requests", "execution_time_exceeded", "output_file_too_large"];
const EDITED: &[&str] =
    &["invalid_tool_input", "unavailable", "too_many_requests", "execution_time_exceeded", "file_not_found"];
const READ: &[&str] = &[
    "invalid_tool_input",
    "url_too_long",
    "url_not_allowed",
    "url_not_in_prior_context",
    "url_not_accessible",
    "unsupported_content_type",
    "too_many_requests",
    "max_uses_exceeded",
    "unavailable",
    "content_too_large",
];
const ASKED: &[&str] = &[
    "max_uses_exceeded",
    "prompt_too_long",
    "too_many_requests",
    "overloaded",
    "unavailable",
    "execution_time_exceeded",
    "model_not_found",
];

static DIRECT: Shape = kept(&[("type", Any)]);
static BY_CODE: Shape = kept(&[("tool_id", Any), ("type", Any)]);
static CALLER: Union = part(
    "Caller",
    By::Kind(&[("direct", &DIRECT), ("code_execution_20250825", &BY_CODE), ("code_execution_20260120", &BY_CODE)]),
);

static WEB_RESULT: Shape = shape(&[
    ("encrypted_content", Words),
    ("title", Words),
    ("type", Kind("web_search_result")),
    ("url", Words),
    ("page_age", Words),
]);
static WEB_ERROR: Shape = shape(&[("error_code", Named(&[])), ("type", Kind("web_search_tool_result_error"))]);
static WEB_FOUND: Union =
    Union { class: "WebSearchToolResultBlockContent", top: true, by: By::List(&WEB_RESULT, &WEB_ERROR) };

static PDF: Shape = kept(&[("data", Words), ("media_type", Is("application/pdf")), ("type", Is("base64"))]);
static PLAIN: Shape = kept(&[("data", Words), ("media_type", Is("text/plain")), ("type", Is("text"))]);
static SOURCE: Union = part("Source", By::Kind(&[("base64", &PDF), ("text", &PLAIN)]));
static CITES: Shape = shape(&[("enabled", Yes)]);
static DOCUMENT: Shape =
    shape(&[("source", Of(&SOURCE)), ("type", Kind("document")), ("citations", One(&CITES)), ("title", Words)]);
static PAGE: Shape =
    shape(&[("content", One(&DOCUMENT)), ("type", Kind("web_fetch_result")), ("url", Words), ("retrieved_at", Words)]);
static PAGE_ERROR: Shape = shape(&[("error_code", Named(READ)), ("type", Kind("web_fetch_tool_result_error"))]);
static FETCHED: Union = part("Content", By::Fit(&[&PAGE_ERROR, &PAGE]));

static CODE_FILE: Shape = shape(&[("file_id", Words), ("type", Kind("code_execution_output"))]);
static CODE_RAN: Shape = shape(&[
    ("content", Many(&CODE_FILE)),
    ("return_code", Whole),
    ("stderr", Words),
    ("stdout", Words),
    ("type", Kind("code_execution_result")),
]);
static CODE_SEALED: Shape = shape(&[
    ("content", Many(&CODE_FILE)),
    ("encrypted_stdout", Words),
    ("return_code", Whole),
    ("stderr", Words),
    ("type", Kind("encrypted_code_execution_result")),
]);
static CODE_ERROR: Shape = shape(&[("error_code", Named(RUN)), ("type", Kind("code_execution_tool_result_error"))]);
static CODE: Union = Union {
    class: "CodeExecutionToolResultBlockContent",
    top: true,
    by: By::Fit(&[&CODE_ERROR, &CODE_RAN, &CODE_SEALED]),
};

static BASH_FILE: Shape = shape(&[("file_id", Words), ("type", Kind("bash_code_execution_output"))]);
static BASH_RAN: Shape = shape(&[
    ("content", Many(&BASH_FILE)),
    ("return_code", Whole),
    ("stderr", Words),
    ("stdout", Words),
    ("type", Kind("bash_code_execution_result")),
]);
static BASH_ERROR: Shape =
    shape(&[("error_code", Named(BASHED)), ("type", Kind("bash_code_execution_tool_result_error"))]);
static BASH: Union = part("Content", By::Fit(&[&BASH_ERROR, &BASH_RAN]));

static EDIT_ERROR: Shape = shape(&[
    ("error_code", Named(EDITED)),
    ("type", Kind("text_editor_code_execution_tool_result_error")),
    ("error_message", Words),
]);
static EDIT_VIEW: Shape = shape(&[
    ("content", Words),
    ("file_type", Named(&["text", "image", "pdf"])),
    ("type", Kind("text_editor_code_execution_view_result")),
    ("num_lines", Whole),
    ("start_line", Whole),
    ("total_lines", Whole),
]);
static EDIT_MADE: Shape = shape(&[("is_file_update", Yes), ("type", Kind("text_editor_code_execution_create_result"))]);
static EDIT_CHANGED: Shape = shape(&[
    ("type", Kind("text_editor_code_execution_str_replace_result")),
    ("lines", Any),
    ("new_lines", Whole),
    ("new_start", Whole),
    ("old_lines", Whole),
    ("old_start", Whole),
]);
static EDIT: Union = part("Content", By::Fit(&[&EDIT_ERROR, &EDIT_VIEW, &EDIT_MADE, &EDIT_CHANGED]));

static TOOL_NAMED: Shape = shape(&[("tool_name", Words), ("type", Kind("tool_reference"))]);
static TOOLS_FOUND: Shape =
    shape(&[("tool_references", Many(&TOOL_NAMED)), ("type", Kind("tool_search_tool_search_result"))]);
static TOOLS_ERROR: Shape =
    shape(&[("error_code", Named(RUN)), ("type", Kind("tool_search_tool_result_error")), ("error_message", Words)]);
static TOOLS: Union = part("Content", By::Fit(&[&TOOLS_ERROR, &TOOLS_FOUND]));

static ADVICE: Shape = shape(&[("text", Words), ("type", Kind("advisor_result")), ("stop_reason", Words)]);
static ADVICE_SEALED: Shape =
    shape(&[("encrypted_content", Words), ("type", Kind("advisor_redacted_result")), ("stop_reason", Words)]);
static ADVICE_ERROR: Shape = shape(&[("error_code", Named(ASKED)), ("type", Kind("advisor_tool_result_error"))]);
static ADVISED: Union = part("Content", By::Fit(&[&ADVICE_ERROR, &ADVICE, &ADVICE_SEALED]));
static MODEL: Shape = shape(&[("model", Named(&[]))]);

static TEXT: Shape = shape(&[("text", Words), ("type", Kind("text")), ("citations", ManyOf(&CITATION))]);
static THINKING: Shape = shape(&[("signature", Words), ("thinking", Words), ("type", Kind("thinking"))]);
static REDACTED: Shape = shape(&[("data", Words), ("type", Kind("redacted_thinking"))]);
static TOOL_USE: Shape = shape(&[
    ("id", Words),
    ("input", Any),
    ("name", Words),
    ("type", Kind("tool_use")),
    ("caller", Of(&CALLER)),
    ("toolset_name", Words),
]);
static SERVER_USE: Shape = shape(&[
    ("id", Words),
    ("input", Any),
    ("name", Named(&[])),
    ("type", Kind("server_tool_use")),
    ("caller", Of(&CALLER)),
]);
static WEB_SEARCHED: Shape = shape(&[
    ("content", Of(&WEB_FOUND)),
    ("tool_use_id", Words),
    ("type", Kind("web_search_tool_result")),
    ("caller", Of(&CALLER)),
]);
static WEB_READ: Shape = shape(&[
    ("content", Of(&FETCHED)),
    ("tool_use_id", Words),
    ("type", Kind("web_fetch_tool_result")),
    ("caller", Of(&CALLER)),
]);
static CODE_RESULT: Shape =
    shape(&[("content", Of(&CODE)), ("tool_use_id", Words), ("type", Kind("code_execution_tool_result"))]);
static BASH_RESULT: Shape =
    shape(&[("content", Of(&BASH)), ("tool_use_id", Words), ("type", Kind("bash_code_execution_tool_result"))]);
static EDIT_RESULT: Shape =
    shape(&[("content", Of(&EDIT)), ("tool_use_id", Words), ("type", Kind("text_editor_code_execution_tool_result"))]);
static TOOLS_RESULT: Shape =
    shape(&[("content", Of(&TOOLS)), ("tool_use_id", Words), ("type", Kind("tool_search_tool_result"))]);
static UPLOADED: Shape = shape(&[("file_id", Words), ("type", Kind("container_upload"))]);
static ADVISOR_RESULT: Shape =
    shape(&[("content", Of(&ADVISED)), ("tool_use_id", Words), ("type", Kind("advisor_tool_result"))]);
static FALLBACK: Shape = shape(&[("from", One(&MODEL)), ("to", One(&MODEL)), ("type", Kind("fallback"))]);

static BLOCKS: &[(&str, &Shape)] = &[
    ("text", &TEXT),
    ("thinking", &THINKING),
    ("redacted_thinking", &REDACTED),
    ("tool_use", &TOOL_USE),
    ("server_tool_use", &SERVER_USE),
    ("web_search_tool_result", &WEB_SEARCHED),
    ("web_fetch_tool_result", &WEB_READ),
    ("code_execution_tool_result", &CODE_RESULT),
    ("bash_code_execution_tool_result", &BASH_RESULT),
    ("text_editor_code_execution_tool_result", &EDIT_RESULT),
    ("tool_search_tool_result", &TOOLS_RESULT),
    ("container_upload", &UPLOADED),
];
static BETA_BLOCKS: &[(&str, &Shape)] = &[("advisor_tool_result", &ADVISOR_RESULT), ("fallback", &FALLBACK)];

fn found(all: &'static [(&'static str, &'static Shape)], kind: &str) -> Option<&'static Shape> {
    all.iter().find(|(name, _)| *name == kind).map(|(_, shape)| *shape)
}

fn block(which: Which, kind: &str) -> Option<&'static Shape> {
    found(BLOCKS, kind).or_else(|| found(BETA_BLOCKS, kind).filter(|_| which == Which::Beta))
}

/// The word under `type`, when the value is an object with one.
#[must_use]
pub(crate) fn kind(value: &Element) -> &str {
    match value.as_object().and_then(|o| o.get("type")) {
        Some(Element::Primitive { content, is_string: true }) => content,
        _ => "",
    }
}

/// The block's kind when this wire knows it, and nothing when it does not.
#[must_use]
pub(crate) fn known(which: Which, value: &Element) -> &str {
    let kind = kind(value);
    if block(which, kind).is_some() { kind } else { "" }
}

/// A class's refusal of a value it does not know.
#[must_use]
pub(crate) fn unknown(class: &str, value: &Element) -> String {
    format!("Unknown {class}: {}", jackson::said(value))
}

/// `block.toParam()`.
///
/// # Errors
///
/// The library does not know it, or a part of it, in the library's words.
pub(crate) fn to_param(which: Which, value: &Element) -> Result<Element, String> {
    match (block(which, kind(value)), value) {
        (Some(shape), Element::Object(object)) => made(which, object, shape),
        _ => Err(unknown(&which.named("ContentBlock"), value)),
    }
}

/// A block that was kept, as the library sends it again: as it came, but that a word it has names of its own for is nothing
/// where an object that holds nothing stands for it.
pub(crate) fn sent_again(which: Which, value: &mut Element) {
    if let (Some(shape), Element::Object(object)) = (block(which, kind(value)), value) {
        unnamed(object, shape);
    }
}

fn unnamed(object: &mut Object, shape: &Shape) {
    for (key, holds) in shape.keys {
        let Some(value) = object.get(key) else { continue };
        let mut value = value.clone();
        match (holds, &mut value) {
            (Named(_), Element::Object(nothing)) if nothing.entries().next().is_none() => value = Element::Null,
            (One(shape), Element::Object(object)) => unnamed(object, shape),
            (Of(union), Element::Object(object)) => {
                let kind = kind(&Element::Object(object.clone())).to_string();
                let shape = match union.by {
                    By::List(_, alone) => Some(alone),
                    By::Kind(all) => found(all, &kind),
                    By::Fit(all) => fitting(object, all),
                };
                if let Some(shape) = shape {
                    unnamed(object, shape);
                }
            }
            _ => continue,
        }
        object.put(*key, value);
    }
}

/// The shape most of whose keys hold what they should, the first of them.
fn fitting(object: &Object, all: &'static [&'static Shape]) -> Option<&'static Shape> {
    let best = all.iter().map(|s| fit(object, s)).max().unwrap_or(0);
    all.iter().find(|s| fit(object, s) == best).copied()
}

/// Whether the library knows a citation that comes on its own.
///
/// # Errors
///
/// It does not, in its words.
pub(crate) fn citation(value: &Element) -> Result<(), String> {
    if found(LOCATIONS, kind(value)).is_some() { Ok(()) } else { Err(unknown("Citation", value)) }
}

fn made(which: Which, object: &Object, shape: &Shape) -> Result<Element, String> {
    let mut out = Object::default();
    for (key, holds) in shape.keys {
        if let Kind(kind) = holds {
            out.push(*key, Element::string(*kind));
        } else if let Some(value) = object.get(key) {
            out.push(*key, held(which, value, *holds)?);
        }
    }
    if shape.whole {
        for (key, value) in object.entries().filter(|(key, _)| shape.keys.iter().all(|(known, _)| known != key)) {
            out.push(key, value.clone());
        }
    }
    Ok(Element::Object(out))
}

fn all_objects(items: &[Element]) -> bool {
    items.iter().all(|i| matches!(i, Element::Object(_)))
}

/// A key's value made: one that is not what the key holds goes back as it came.
fn held(which: Which, value: &Element, holds: Holds) -> Result<Element, String> {
    match (holds, value) {
        (One(shape), Element::Object(object)) => made(which, object, shape),
        (Many(shape), Element::Array(items)) if all_objects(items) => many(which, items, shape),
        (Of(_), Element::Null) => Ok(Element::Null),
        (Of(union), value) => one_of(which, value, union),
        (ManyOf(union), Element::Array(items)) => {
            items.iter().map(|i| one_of(which, i, union)).collect::<Result<_, _>>().map(Element::Array)
        }
        _ => Ok(value.clone()),
    }
}

fn many(which: Which, items: &[Element], shape: &Shape) -> Result<Element, String> {
    let of = items.iter().filter_map(Element::as_object).map(|o| made(which, o, shape));
    of.collect::<Result<_, _>>().map(Element::Array)
}

fn one_of(which: Which, value: &Element, union: &Union) -> Result<Element, String> {
    let refused = || {
        let class = if union.top { which.named(union.class) } else { union.class.to_string() };
        unknown(&class, value)
    };
    match (&union.by, value) {
        (By::List(items, _), Element::Array(of)) if all_objects(of) => many(which, of, items),
        (By::List(_, alone), Element::Object(object)) => made(which, object, alone),
        (By::Kind(all), Element::Object(object)) => match found(all, kind(value)) {
            Some(shape) => made(which, object, shape),
            None => Err(refused()),
        },
        (By::Fit(all), Element::Object(object)) => {
            fitting(object, all).map_or_else(|| Err(refused()), |shape| made(which, object, shape))
        }
        _ => Err(refused()),
    }
}

/// `validity()`: how many of its keys hold what they should.
fn fit(object: &Object, shape: &Shape) -> usize {
    let one = |(key, holds): &(&'static str, Holds)| -> usize {
        let Some(value) = object.get(key) else { return 0 };
        match (holds, value) {
            (Words, Element::Primitive { is_string: true, .. }) => 1,
            (Named(known), Element::Primitive { content, is_string: true }) => {
                usize::from(known.contains(&content.as_str()))
            }
            (Kind(kind) | Is(kind), Element::Primitive { content, is_string: true }) => usize::from(content == kind),
            (Of(Union { by: By::Kind(all), .. }), Element::Object(inner)) => {
                found(all, self::kind(value)).map_or(0, |shape| fit(inner, shape))
            }
            (Whole, Element::Primitive { is_string: false, .. }) => usize::from(value.long_or_null().is_some()),
            (Yes, Element::Primitive { content, is_string: false }) => {
                usize::from(matches!(content.as_str(), "true" | "false"))
            }
            (One(shape), Element::Object(object)) => fit(object, shape),
            (Many(shape), Element::Array(items)) if all_objects(items) => {
                items.iter().filter_map(Element::as_object).map(|o| fit(o, shape)).sum()
            }
            // A list of words, each counted, and nothing of one that holds anything else.
            (Any, Element::Array(items))
                if items.iter().all(|i| matches!(i, Element::Primitive { is_string: true, .. })) =>
            {
                items.len()
            }
            _ => 0,
        }
    };
    shape.keys.iter().map(one).sum()
}
