//! `core/ai/ToolSpec.kt`: one thing Ai can do in the app (a name, what it is for, the JSON Schema of its input,
//! whether it destroys something), the builder its schema is written with, and how a tool's input is read leniently.
//!
//! The catalogue of specs (`AiTools` and the other `*Tools`) is R6.1b's.
//!
//! Parity lane: `ai-tiers`.

use crate::json::{self, Element, Object};
use crate::kotlin;

/// `ToolGroup`: which part of the app a tool reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolGroup {
    /// `LOOK`.
    Look,
    /// `CARDS`.
    Cards,
    /// `BUILD`.
    Build,
    /// `FORMAT`.
    Format,
    /// `APP`.
    App,
    /// `MEMORY`.
    Memory,
    /// `ASK`.
    Ask,
    /// `META`.
    Meta,
}

/// `ToolSpec`.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    /// Its name.
    pub name: String,
    /// What it is for.
    pub description: String,
    /// The JSON Schema of its input.
    pub schema: Object,
    /// The part of the app it reaches.
    pub group: ToolGroup,
    /// Whether it deletes something that cannot be undone.
    pub destructive: bool,
    /// The release phase that brings it.
    pub phase: i32,
    /// It only reads (the operator's tools).
    pub read_only: bool,
}

impl ToolSpec {
    /// `ToolSpec(name, description, schema, group)`, the rest at their defaults.
    #[must_use]
    pub fn new(name: &str, description: &str, schema: Object, group: ToolGroup) -> Self {
        Self {
            name: name.to_string(),
            description: description.to_string(),
            schema,
            group,
            destructive: false,
            phase: 1,
            read_only: false,
        }
    }
}

/// `schema { … }`: an object schema built by `build`.
pub fn schema(build: impl FnOnce(&mut SchemaBuilder)) -> Object {
    let mut builder = SchemaBuilder::default();
    build(&mut builder);
    builder.build()
}

/// `SchemaBuilder`: a property a call, in the order declared; one declared twice keeps its first place.
#[derive(Debug, Clone, Default)]
pub struct SchemaBuilder {
    properties: Object,
    required: Vec<String>,
}

fn described(kind: Option<&str>, description: &str) -> Object {
    let mut out = Object::default();
    if let Some(kind) = kind {
        out.put("type", Element::string(kind));
    }
    out.put("description", Element::string(description));
    out
}

fn names(values: &[&str]) -> Element {
    Element::Array(values.iter().map(|v| Element::string(*v)).collect())
}

impl SchemaBuilder {
    fn prop(&mut self, name: &str, required: bool, body: Object) {
        self.properties.put(name, Element::Object(body));
        if required {
            self.required.push(name.to_string());
        }
    }

    /// `string(name, description, required)`.
    pub fn string(&mut self, name: &str, description: &str, required: bool) {
        self.prop(name, required, described(Some("string"), description));
    }

    /// `integer(name, description, required, min, max)`.
    pub fn integer(&mut self, name: &str, description: &str, required: bool, min: Option<i32>, max: Option<i32>) {
        let mut body = described(Some("integer"), description);
        if let Some(min) = min {
            body.put("minimum", Element::literal(min.to_string()));
        }
        if let Some(max) = max {
            body.put("maximum", Element::literal(max.to_string()));
        }
        self.prop(name, required, body);
    }

    /// `boolean(name, description, required)`.
    pub fn boolean(&mut self, name: &str, description: &str, required: bool) {
        self.prop(name, required, described(Some("boolean"), description));
    }

    /// `number(name, description, required)`: a number that may have a fraction.
    pub fn number(&mut self, name: &str, description: &str, required: bool) {
        self.prop(name, required, described(Some("number"), description));
    }

    /// `enum(name, description, values, required)`.
    pub fn enumeration(&mut self, name: &str, description: &str, values: &[&str], required: bool) {
        let mut body = described(Some("string"), description);
        body.put("enum", names(values));
        self.prop(name, required, body);
    }

    /// `strings(name, description, required, values)`.
    pub fn strings(&mut self, name: &str, description: &str, required: bool, values: Option<&[&str]>) {
        let mut body = described(Some("array"), description);
        let mut items = Object::default();
        items.put("type", Element::string("string"));
        if let Some(values) = values {
            items.put("enum", names(values));
        }
        body.put("items", Element::Object(items));
        self.prop(name, required, body);
    }

    /// `integers(name, description, required)`.
    pub fn integers(&mut self, name: &str, description: &str, required: bool) {
        let mut body = described(Some("array"), description);
        let mut items = Object::default();
        items.put("type", Element::string("integer"));
        body.put("items", Element::Object(items));
        self.prop(name, required, body);
    }

    /// `objects(name, description, required) { … }`: a list of objects of `item`'s schema.
    pub fn objects(&mut self, name: &str, description: &str, required: bool, item: impl FnOnce(&mut SchemaBuilder)) {
        let mut body = described(Some("array"), description);
        body.put("items", Element::Object(schema(item)));
        self.prop(name, required, body);
    }

    /// `obj(name, description, required) { … }`: an object of `body`'s schema, its description last.
    pub fn obj(&mut self, name: &str, description: &str, required: bool, body: impl FnOnce(&mut SchemaBuilder)) {
        let mut built = schema(body);
        built.put("description", Element::string(description));
        self.prop(name, required, built);
    }

    /// `any(name, description, required)`: a value of any JSON type.
    pub fn any(&mut self, name: &str, description: &str, required: bool) {
        self.prop(name, required, described(None, description));
    }

    /// `build()`.
    #[must_use]
    pub fn build(self) -> Object {
        let mut out = Object::default();
        out.put("type", Element::string("object"));
        out.put("properties", Element::Object(self.properties));
        if !self.required.is_empty() {
            out.put("required", Element::Array(self.required.iter().map(|r| Element::string(r.as_str())).collect()));
        }
        out.put("additionalProperties", Element::literal("false"));
        out
    }
}

/// `(element as? JsonPrimitive)?.contentOrNull`: a primitive's text, none for null, a list or an object.
pub(crate) fn content_or_null(e: &Element) -> Option<&str> {
    match e {
        Element::Primitive { content, .. } => Some(content),
        _ => None,
    }
}

/// `p.intOrNull ?: p.contentOrNull?.trim()?.toIntOrNull()`.
fn lenient_int(e: &Element) -> Option<i32> {
    e.int_or_null().or_else(|| content_or_null(e).and_then(|c| kotlin::to_int_or_null(kotlin::trim(c))))
}

/// `ToolArgs.string(input, key)`: a primitive's text that is not blank, a number's or a Boolean's as written.
#[must_use]
pub fn string<'a>(input: &'a Object, key: &str) -> Option<&'a str> {
    input.get(key).and_then(content_or_null).filter(|c| !kotlin::is_blank(c))
}

/// `ToolArgs.int(input, key)`: a whole number, a double cut to one, or a text read as one.
#[must_use]
pub fn int(input: &Object, key: &str) -> Option<i32> {
    let p = input.get(key).filter(|e| matches!(e, Element::Primitive { .. } | Element::Null))?;
    p.int_or_null()
        .or_else(|| content_or_null(p).and_then(kotlin::to_double_or_null).map(crate::layout::double_to_int))
        .or_else(|| content_or_null(p).and_then(|c| kotlin::to_int_or_null(kotlin::trim(c))))
}

/// `ToolArgs.double(input, key)`.
#[must_use]
pub fn double(input: &Object, key: &str) -> Option<f64> {
    match input.get(key)? {
        Element::Primitive { content, .. } => kotlin::to_double_or_null(content),
        _ => None,
    }
}

/// `ToolArgs.bool(input, key)`: `true` or `false` in any case, else yes, on and 1, or no, off and 0, trimmed, in any
/// case.
#[must_use]
pub fn bool(input: &Object, key: &str) -> Option<bool> {
    let p = input.get(key).filter(|e| matches!(e, Element::Primitive { .. } | Element::Null))?;
    let content = content_or_null(p);
    // `booleanOrNull` is kotlinx's own `toBooleanStrictOrNull`, which ignores case.
    if let Some(c) = content {
        if kotlin::equals_ignore_case(c, "true") {
            return Some(true);
        }
        if kotlin::equals_ignore_case(c, "false") {
            return Some(false);
        }
    }
    match content.map(|c| kotlin::lowercase(kotlin::trim(c))).as_deref() {
        Some("yes" | "on" | "1") => Some(true),
        Some("no" | "off" | "0") => Some(false),
        _ => None,
    }
}

/// `ToolArgs.strings(input, key)`: a list's texts that are not blank, or one text, a line each when it has lines.
#[must_use]
pub fn strings(input: &Object, key: &str) -> Vec<String> {
    match input.get(key) {
        Some(Element::Array(items)) => {
            items.iter().filter_map(content_or_null).filter(|c| !kotlin::is_blank(c)).map(str::to_string).collect()
        }
        Some(e @ Element::Primitive { .. }) => match content_or_null(e).filter(|c| !kotlin::is_blank(c)) {
            Some(s) if s.contains('\n') => {
                kotlin::lines(s).into_iter().map(kotlin::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
            }
            Some(s) => vec![s.to_string()],
            None => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// `ToolArgs.ints(input, key)`.
#[must_use]
pub fn ints(input: &Object, key: &str) -> Vec<i32> {
    match input.get(key) {
        Some(Element::Array(items)) => items
            .iter()
            .filter(|e| matches!(e, Element::Primitive { .. } | Element::Null))
            .filter_map(lenient_int)
            .collect(),
        Some(e @ (Element::Primitive { .. } | Element::Null)) => lenient_int(e).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// `ToolArgs.objects(input, key)`: a list's objects, or one object.
#[must_use]
pub fn objects<'a>(input: &'a Object, key: &str) -> Vec<&'a Object> {
    match input.get(key) {
        Some(Element::Array(items)) => items.iter().filter_map(Element::as_object).collect(),
        Some(Element::Object(o)) => vec![o],
        _ => Vec::new(),
    }
}

/// `ToolArgs.obj(input, key)`.
#[must_use]
pub fn obj<'a>(input: &'a Object, key: &str) -> Option<&'a Object> {
    input.get(key).and_then(Element::as_object)
}

/// `ToolArgs.element(input, key)`.
#[must_use]
pub fn element<'a>(input: &'a Object, key: &str) -> Option<&'a Element> {
    input.get(key)
}

/// `ToolArgs.problem(spec, input)`: a required field missing, or a field the spec does not name; none when it will do.
#[must_use]
pub fn problem(spec: &ToolSpec, input: &Object) -> Option<String> {
    let Some(Element::Object(props)) = spec.schema.get("properties") else { return None };
    let required: Vec<&str> = match spec.schema.get("required") {
        Some(Element::Array(items)) => items.iter().filter_map(content_or_null).collect(),
        _ => Vec::new(),
    };
    let missing: Vec<&str> =
        required.into_iter().filter(|r| matches!(input.get(r), None | Some(Element::Null))).collect();
    if !missing.is_empty() {
        return Some(format!("Missing {} for {}.", missing.join(", "), spec.name));
    }
    let unknown: Vec<&str> = input.keys().filter(|k| props.get(k).is_none()).collect();
    if !unknown.is_empty() {
        let takes: Vec<&str> = props.keys().collect();
        return Some(format!("{} takes no {}. It takes: {}.", spec.name, unknown.join(", "), takes.join(", ")));
    }
    let long = |v: &Element| match v {
        Element::Primitive { content, is_string: true } => kotlin::length(content) > NAME_MOST,
        _ => false,
    };
    let key = input.entries().find(|(key, v)| {
        (NAMES.contains(key) || key.ends_with("_id"))
            && match v {
                Element::Array(all) => all.iter().any(long),
                one => long(one),
            }
    })?;
    Some(format!("{} is too long for {}: {NAME_MOST} characters at most.", key.0, spec.name))
}

/// `ToolArgs.NAME_MOST`: the most characters of a name, an id or a search. One of a megabyte held the window for seconds, and a
/// deck kept it (B828).
pub const NAME_MOST: usize = 1_000;

/// `ToolArgs.NAMES`: the fields that hold a name or a search, whatever the tool; an id is known by its ending.
pub const NAMES: &[&str] = &[
    "id",
    "ids",
    "name",
    "title",
    "query",
    "card",
    "cards",
    "and_cards",
    "key_cards",
    "main",
    "extra",
    "side",
    "in",
    "out",
    "with",
    "without",
    "add",
    "cut",
    "group",
    "and_group",
    "archetype",
    "archetypes",
    "player",
    "author",
    "event",
    "strategy",
    "against",
    "combo_id",
    "course",
    "key",
    "date",
    "as_of",
    "deadline",
    "check_in",
    "released_after",
    "path",
    "slug",
];

/// A schema's text as `JsonObject.toString()` writes it.
#[must_use]
pub fn schema_text(schema: &Object) -> String {
    json::to_text(&Element::Object(schema.clone()))
}
