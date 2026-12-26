//! `kotlinx-typed`'s runner: the lane's made-up types, declared as the port declares a stored document's, read and
//! written under each setting `ParityTyped.kt` names.

use neue_core::json::Element;
use neue_core::kotlinx::{self, Config, Failure, Map, Set, Typed};
use neue_core::{kotlinx_class, kotlinx_enum};
use serde_json::{Value, json};

kotlinx_enum! {
    /// `ParityTone`.
    pub enum Tone { Paper = "PAPER", Ink = "INK", Night = "night" }
}

kotlinx_class! {
    /// `ParityInner`.
    #[derive(Debug, Clone)]
    pub struct Inner {
        "name" => pub name: String,
        "size" => pub size: i32 = 3,
    }
}

impl Inner {
    fn named(name: &str, size: i32) -> Self {
        Self { name: name.to_string(), size }
    }
}

kotlinx_class! {
    /// `ParitySample`.
    #[derive(Debug, Clone)]
    pub struct Sample {
        "required" => pub required: String,
        "count" => pub count: i32 = 7,
        "big" => pub big: i64 = 0,
        "scale" => pub scale: f32 = 1.15,
        "ratio" => pub ratio: f64 = 0.5,
        "on" => pub on: bool = false,
        "tone" => pub tone: Tone = Tone::Paper,
        "maybe" => pub maybe: Option<String> = None,
        "said" => pub said: Option<String>,
        "inner" => pub inner: Inner = Inner::named("x", 3),
        "list" => pub list: Vec<i32> = Vec::new(),
        "tags" => pub tags: Set<String> = Set::default(),
        "byName" => pub by_name: Map<String, i32> = Map::default(),
        "byNumber" => pub by_number: Map<i32, String> = Map::default(),
        "always" always => pub always: i32 = 1,
        "renamed" => pub old_name: String = "old".to_string(),
        "tones" => pub tones: Vec<Tone> = Vec::new(),
        "nested" => pub nested: Option<Inner> = None,
        "maybeTone" => pub maybe_tone: Option<Tone> = None,
        "never" never => pub never: i32 = 0,
    }
}

impl Sample {
    fn plain(required: &str, said: Option<&str>) -> Self {
        Self {
            required: required.to_string(),
            count: 7,
            big: 0,
            scale: 1.15,
            ratio: 0.5,
            on: false,
            tone: Tone::Paper,
            maybe: None,
            said: said.map(str::to_string),
            inner: Inner::named("x", 3),
            list: Vec::new(),
            tags: Set::default(),
            by_name: Map::default(),
            by_number: Map::default(),
            always: 1,
            old_name: "old".to_string(),
            tones: Vec::new(),
            nested: None,
            maybe_tone: None,
            never: 0,
        }
    }
}

kotlinx_class! {
    /// `ParityShape.Circle`.
    #[derive(Debug, Clone)]
    pub struct Circle {
        "r" => pub r: f64 = 1.0,
        "label" => pub label: String = String::new(),
    }
}

kotlinx_class! {
    /// `ParityShape.Square`.
    #[derive(Debug, Clone)]
    pub struct Square {
        "side" => pub side: i32,
        "on" => pub on: bool = false,
    }
}

/// `ParityShape`, a sealed class.
#[derive(Debug, Clone)]
pub enum Shape {
    /// `circle`.
    Circle(Circle),
    /// `square`.
    Square(Square),
}

impl Typed for Shape {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        let (kind, rest, config) = &kotlinx::discriminated(element, config)?;
        match kind.as_str() {
            "circle" => Circle::read(rest, config).map(Self::Circle),
            "square" => Square::read(rest, config).map(Self::Square),
            other => Err(Failure::new(format!("{other:?} is no subclass"))),
        }
    }

    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Circle(a), Self::Circle(b)) => a.same(b),
            (Self::Square(a), Self::Square(b)) => a.same(b),
            _ => false,
        }
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        match self {
            Self::Circle(circle) => kotlinx::with_discriminator("circle", circle.write(config)?, config),
            Self::Square(square) => kotlinx::with_discriminator("square", square.write(config)?, config),
        }
    }
}

kotlinx_class! {
    /// `ParityComputed`: a default computed from the property before it.
    #[derive(Debug, Clone)]
    pub struct Computed {
        "size" => pub size: String = "STANDARD".to_string(),
        "overview" => pub overview: bool = size.as_str() == "STANDARD",
    }
}

kotlinx_class! {
    /// `ParityDrawing`.
    #[derive(Debug, Clone)]
    pub struct Drawing {
        "shapes" => pub shapes: Vec<Shape> = Vec::new(),
        "main" => pub main: Option<Shape> = None,
        "title" => pub title: String = String::new(),
    }
}

/// The settings, by the names `ParityTyped.kt` gives them.
fn configs() -> Vec<(&'static str, Config)> {
    let base = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
    vec![
        ("default", Config::DEFAULT),
        ("ignoreUnknownKeys", base),
        ("encodeDefaults", Config { encode_defaults: true, ..base }),
        ("coerceInputValues", Config { coerce_input_values: true, ..base }),
        ("isLenient", Config { is_lenient: true, ..base }),
        ("explicitNullsOff", Config { explicit_nulls: false, ..base }),
        ("explicitNullsOffDefaults", Config { explicit_nulls: false, encode_defaults: true, ..base }),
        ("prettyPrint", Config { encode_defaults: true, pretty_print: true, ..base }),
        ("discriminatorT", Config { class_discriminator: "t", ..base }),
        ("lenientCoercing", Config { is_lenient: true, coerce_input_values: true, encode_defaults: true, ..base }),
    ]
}

/// How a decoded value is reported: every property written.
const REPORT: Config = Config { encode_defaults: true, ..Config::DEFAULT };

fn outcome<T: Typed>(read: Result<T, Failure>) -> Value {
    match read.and_then(|value| kotlinx::encode(&value, &REPORT)) {
        Ok(text) => json!({ "value": text }),
        Err(_) => json!({ "fails": true }),
    }
}

fn written<T: Typed>(value: &T, config: &Config) -> Value {
    kotlinx::encode(value, config).map_or_else(|_| json!({ "fails": true }), Value::String)
}

fn samples() -> Vec<Sample> {
    vec![
        Sample::plain("r", None),
        Sample {
            count: 1,
            big: -5,
            scale: 0.3,
            ratio: 1e7,
            on: true,
            tone: Tone::Night,
            maybe: Some("m".to_string()),
            ..Sample::plain("r", Some("s"))
        },
        Sample {
            inner: Inner::named("i", 3),
            list: vec![1, 2],
            tags: Set(vec!["b".to_string(), "a".to_string()]),
            by_name: Map(vec![("z".to_string(), 1), ("a".to_string(), 2)]),
            ..Sample::plain("r\n\"q\"", None)
        },
        Sample {
            by_number: Map(vec![(8, "x".to_string()), (-1, "y".to_string())]),
            always: 2,
            old_name: "new".to_string(),
            tones: vec![Tone::Ink, Tone::Night],
            ..Sample::plain("r", None)
        },
        Sample {
            nested: Some(Inner::named("n", 9)),
            maybe_tone: Some(Tone::Ink),
            inner: Inner::named("x", 4),
            ..Sample::plain("r", None)
        },
        Sample { scale: 1.677_721_6e7, ratio: 1e-5, ..Sample::plain("r", None) },
        Sample { scale: f32::NAN, ..Sample::plain("r", None) },
        Sample { ratio: f64::INFINITY, ..Sample::plain("r", None) },
        Sample { list: Vec::new(), inner: Inner::named("", 0), ..Sample::plain("", Some("")) },
        Sample { never: 4, ..Sample::plain("r", None) },
    ]
}

fn drawings() -> Vec<Drawing> {
    vec![
        Drawing { shapes: Vec::new(), main: None, title: String::new() },
        Drawing {
            shapes: vec![
                Shape::Circle(Circle { r: 2.5, label: "c".to_string() }),
                Shape::Square(Square { side: 3, on: true }),
            ],
            main: Some(Shape::Circle(Circle { r: 1.0, label: String::new() })),
            title: "t".to_string(),
        },
        Drawing { shapes: Vec::new(), main: Some(Shape::Square(Square { side: 1, on: false })), title: String::new() },
    ]
}

fn computed() -> Vec<Computed> {
    let size = |s: &str| s.to_string();
    vec![
        Computed { size: size("STANDARD"), overview: true },
        Computed { size: size("SMALL"), overview: false },
        Computed { size: size("SMALL"), overview: true },
        Computed { size: size("STANDARD"), overview: false },
    ]
}

/// `kotlinx-typed`: documents read and values written under each setting.
pub fn kotlinx_typed(input: &Value) -> Value {
    let op = input.get("op").and_then(Value::as_str).expect("an op");
    let text = || input.get("text").and_then(Value::as_str).expect("a text");
    let which = || usize::try_from(input.get("which").and_then(Value::as_u64).expect("which")).expect("an index");
    let mut out = serde_json::Map::new();
    for (name, config) in configs() {
        let answer = match op {
            "readSample" => outcome(kotlinx::decode::<Sample>(text(), &config)),
            "readDrawing" => outcome(kotlinx::decode::<Drawing>(text(), &config)),
            "writeSample" => written(&samples()[which()], &config),
            "writeDrawing" => written(&drawings()[which()], &config),
            "readComputed" => outcome(kotlinx::decode::<Computed>(text(), &config)),
            "readNamed" => outcome(kotlinx::decode::<kotlinx::Map<String, Computed>>(text(), &config)),
            "writeComputed" => written(&computed()[which()], &config),
            other => panic!("no op {other:?}"),
        };
        out.insert(name.to_string(), answer);
    }
    Value::Object(out)
}
