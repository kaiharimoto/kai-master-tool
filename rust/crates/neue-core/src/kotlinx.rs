//! kotlinx.serialization's typed JSON: what a `@Serializable` class reads and writes under a `Json { … }`
//! configuration.
//!
//! Every document the Kotlin app stores is a class written through one of 138 configurations (`docs/rust/STORED.md`),
//! and a Rust reader of those documents has to accept what Kotlin accepts and refuse what it refuses: a quoted number
//! for a whole number, `2e1` and `05` but not `21.0` or `+5`, `True` for a Boolean, a key given twice read twice (the
//! last value stands and a bad first one still fails), and each setting's own rules. `serde` answers differently on
//! each of those, so the stored documents are read here, on [`json::Element`], held to Kotlin by the
//! `kotlinx-typed` lane.
//!
//! A class is declared with [`kotlinx_class!`], an enum with [`kotlinx_enum!`]; lists, sets, maps, nullable values and
//! the primitives are [`Typed`] already. A document fails whole, as Kotlin's decoder throws.

pub mod samples;

use crate::json::{self, Element, Object};
use crate::kotlin;

/// The settings of a `Json { … }` configuration that change what a typed document reads or writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Config {
    /// `ignoreUnknownKeys`: a key with no property is skipped, at any depth; off, it fails the document.
    pub ignore_unknown_keys: bool,
    /// `encodeDefaults`: every property is written; off, one equal to its default is left out.
    pub encode_defaults: bool,
    /// `explicitNulls`: a null is written, and a nullable property with no default is required; off, a null is left
    /// out and a missing nullable property reads as null.
    pub explicit_nulls: bool,
    /// `isLenient`: an unquoted value reads as a string, and an unquoted key is accepted.
    pub is_lenient: bool,
    /// `coerceInputValues`: a null for a non-nullable property, or an enum name this build does not know, reads as the
    /// property's default where it has one.
    pub coerce_input_values: bool,
    /// `prettyPrint`: four spaces a level and `"key": value`.
    pub pretty_print: bool,
    /// `classDiscriminator`: the key that names a sealed class's subclass.
    pub class_discriminator: &'static str,
    /// `allowSpecialFloatingPointValues`: a number that is not finite is read and written, as `NaN` or `Infinity`.
    pub special_floats: bool,
    /// Read from a tree (`decodeFromJsonElement`, see [`from_tree`]), not from the text: a whole number may have white
    /// space round it in its quotes, and an enum's name needs none.
    pub tree: bool,
}

impl Config {
    /// The library's defaults: `Json { }`.
    pub const DEFAULT: Self = Self {
        ignore_unknown_keys: false,
        encode_defaults: false,
        explicit_nulls: true,
        is_lenient: false,
        coerce_input_values: false,
        pretty_print: false,
        class_discriminator: "type",
        special_floats: false,
        tree: false,
    };
}

/// Why a document does not read or does not write. Kotlin throws, and its callers read the document as nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// What was wrong, in words.
    pub what: String,
}

impl Failure {
    /// A failure saying `what`.
    pub fn new(what: impl Into<String>) -> Self {
        Self { what: what.into() }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.what)
    }
}

/// Its words, for who says why nothing was written.
impl From<Failure> for String {
    fn from(why: Failure) -> Self {
        why.to_string()
    }
}

impl std::error::Error for Failure {}

/// A type kotlinx reads and writes.
pub trait Typed: Sized {
    /// Reads a value from a JSON value under `config`.
    ///
    /// # Errors
    ///
    /// The value is not one kotlinx reads as this type.
    fn read(element: &Element, config: &Config) -> Result<Self, Failure>;

    /// Writes the value.
    ///
    /// # Errors
    ///
    /// A float that is not finite, which kotlinx refuses to write.
    fn write(&self, config: &Config) -> Result<Element, Failure>;

    /// Whether `coerceInputValues` reads `element` as a property's default: a null for a type that is not nullable,
    /// and for an enum a name it does not declare.
    fn coercible(element: &Element, _config: &Config) -> bool {
        matches!(element, Element::Null)
    }

    /// The value a missing nullable property reads as when `explicitNulls` is off; none for a type that is not
    /// nullable, whose property is then required.
    fn absent() -> Option<Self> {
        None
    }

    /// Whether this value is a null, which `explicitNulls` off leaves out.
    fn is_null(&self) -> bool {
        false
    }

    /// Whether two values are equal as Kotlin decides whether a property is at its default: a float by
    /// `Float.compare`, so NaN is NaN and -0.0 is not 0.0; everything else by its parts.
    fn same(&self, other: &Self) -> bool;

    /// Values of this type as a document holds them, each with every property set to something that is not its default,
    /// and between them every kind and choice there is. For asking an older build what it reads of them; the app makes none.
    #[must_use]
    fn samples<M: samples::Maker>(maker: &mut M) -> Vec<Element> {
        maker.without(std::any::type_name::<Self>());
        Vec::new()
    }
}

/// Reads a document: the whole text one value of `T`, with white space round it and nothing else.
///
/// # Errors
///
/// The text is not JSON kotlinx reads under `config`, or not a `T`.
pub fn decode<T: Typed>(text: &str, config: &Config) -> Result<T, Failure> {
    let parsed = json::parse_skipping(text, !config.is_lenient);
    let element = parsed.map_err(|error| Failure::new(error.to_string()))?;
    T::read(&element, config)
}

/// A stored class's default that is no plain literal (a nested class, or a list or a map with something in it): its
/// text as Kotlin encodes it, which `cargo xtask stored` copies from the `stored-schema` lane, read as the app reads.
///
/// # Panics
///
/// The text does not read as `T`: the generator wrote it wrong, which the `stored-docs` lane finds on its first case.
#[must_use]
pub fn constant<T: Typed>(text: &str) -> T {
    decode(text, &Config::DEFAULT)
        .unwrap_or_else(|failure| panic!("a generated default does not read ({failure}): {text}"))
}

/// Writes a document, compact or pretty as `config` says.
///
/// # Errors
///
/// A float that is not finite.
pub fn encode<T: Typed>(value: &T, config: &Config) -> Result<String, Failure> {
    let element = value.write(config)?;
    if config.special_floats {
        return Ok(json::to_text(&element));
    }
    let text = if config.pretty_print { json::write_pretty(&element) } else { json::write(&element) };
    text.map_err(|error| Failure::new(error.to_string()))
}

/// The object a class reads from.
///
/// # Errors
///
/// The value is not an object, or one of its keys is the word `null`, not quoted.
pub fn object(element: &Element) -> Result<&Object, Failure> {
    keyed(any_object(element)?)
}

fn any_object(element: &Element) -> Result<&Object, Failure> {
    match element {
        Element::Object(object) if object.is_broken() => Err(Failure::new("a value that is not JSON")),
        Element::Object(object) => Ok(object),
        _ => Err(Failure::new("expected an object")),
    }
}

/// An object whose reader reads its keys as text, where `null` alone is none.
fn keyed(object: &Object) -> Result<&Object, Failure> {
    if object.has_null_key() { Err(Failure::new("a key that is null")) } else { Ok(object) }
}

/// A key the class does not have, under `config`.
///
/// # Errors
///
/// `ignoreUnknownKeys` is off.
pub fn unknown(key: &str, config: &Config) -> Result<(), Failure> {
    if config.ignore_unknown_keys { Ok(()) } else { Err(Failure::new(format!("{key:?} is no property"))) }
}

/// `json.decodeFromJsonElement(serializer, element)`.
///
/// # Errors
///
/// What kotlinx's own refuses.
pub fn from_tree<T: Typed>(element: &Element, config: &Config) -> Result<T, Failure> {
    T::read(&as_tree(element)?, &Config { tree: true, ..*config })
}

/// A whole number as kotlinx's reader is handed it: from a tree, without the white space round it.
fn whole<'a>(element: &'a Element, config: &Config) -> Result<std::borrow::Cow<'a, Element>, Failure> {
    let content = token(element)?;
    let inner = if config.tree { content.trim_matches([' ', '\n', '\r', '\t']) } else { content };
    Ok(if inner.len() == content.len() {
        std::borrow::Cow::Borrowed(element)
    } else {
        std::borrow::Cow::Owned(Element::literal(inner))
    })
}

/// The text of a primitive kotlinx reads as a number or a Boolean, quoted or not.
fn token(element: &Element) -> Result<&str, Failure> {
    match element {
        Element::Primitive { content, .. } => Ok(content),
        Element::Null => Err(Failure::new("null where a value is expected")),
        _ => Err(Failure::new("a list or an object where a value is expected")),
    }
}

impl Typed for String {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        match element {
            Element::Primitive { content, is_string } if *is_string || config.is_lenient => Ok(content.clone()),
            Element::Primitive { .. } => Err(Failure::new("an unquoted value where a string is expected")),
            _ => Err(Failure::new("expected a string")),
        }
    }

    fn write(&self, _: &Config) -> Result<Element, Failure> {
        Ok(Element::string(self.clone()))
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: samples::Maker>(maker: &mut M) -> Vec<Element> {
        vec![Element::string(maker.word())]
    }
}

impl Typed for i64 {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        json::decode_long(&*whole(element, config)?).map_err(|error| Failure::new(error.to_string()))
    }

    fn write(&self, _: &Config) -> Result<Element, Failure> {
        Ok(Element::literal(self.to_string()))
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: samples::Maker>(_: &mut M) -> Vec<Element> {
        vec![Element::literal("1"), Element::literal("2")]
    }
}

impl Typed for i32 {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        json::decode_int(&*whole(element, config)?).map_err(|error| Failure::new(error.to_string()))
    }

    fn write(&self, _: &Config) -> Result<Element, Failure> {
        Ok(Element::literal(self.to_string()))
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: samples::Maker>(_: &mut M) -> Vec<Element> {
        vec![Element::literal("1"), Element::literal("2")]
    }
}

impl Typed for f64 {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        let value = kotlin::to_double_or_null(token(element)?).ok_or_else(|| Failure::new("not a number"))?;
        if value.is_finite() || config.special_floats {
            Ok(value)
        } else {
            Err(Failure::new("a number that is not finite"))
        }
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        if self.is_finite() || config.special_floats {
            Ok(Element::literal(kotlin::double_to_string(*self)))
        } else {
            Err(Failure::new("a number that is not finite cannot be written"))
        }
    }

    fn same(&self, other: &Self) -> bool {
        // `Double.compare`: NaN is NaN, and -0.0 is not 0.0.
        (self.is_nan() && other.is_nan()) || self.to_bits() == other.to_bits()
    }

    fn samples<M: samples::Maker>(_: &mut M) -> Vec<Element> {
        vec![Element::literal("0.5"), Element::literal("0.25")]
    }
}

impl Typed for f32 {
    fn read(element: &Element, _: &Config) -> Result<Self, Failure> {
        let value = kotlin::to_float_or_null(token(element)?).ok_or_else(|| Failure::new("not a number"))?;
        if value.is_finite() { Ok(value) } else { Err(Failure::new("a number that is not finite")) }
    }

    fn write(&self, _: &Config) -> Result<Element, Failure> {
        if self.is_finite() {
            Ok(Element::literal(kotlin::float_to_string(*self)))
        } else {
            Err(Failure::new("a number that is not finite cannot be written"))
        }
    }

    fn same(&self, other: &Self) -> bool {
        // `Float.compare`: NaN is NaN, and -0.0 is not 0.0.
        (self.is_nan() && other.is_nan()) || self.to_bits() == other.to_bits()
    }

    fn samples<M: samples::Maker>(_: &mut M) -> Vec<Element> {
        vec![Element::literal("0.5"), Element::literal("0.25")]
    }
}

impl Typed for bool {
    fn read(element: &Element, _: &Config) -> Result<Self, Failure> {
        let text = token(element)?;
        if text.eq_ignore_ascii_case("true") {
            Ok(true)
        } else if text.eq_ignore_ascii_case("false") {
            Ok(false)
        } else {
            Err(Failure::new("not true or false"))
        }
    }

    fn write(&self, _: &Config) -> Result<Element, Failure> {
        Ok(Element::literal(if *self { "true" } else { "false" }))
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: samples::Maker>(_: &mut M) -> Vec<Element> {
        vec![Element::literal("true"), Element::literal("false")]
    }
}

/// `decodeJsonElement()`: `element` as kotlinx's tree keeps it: a key given twice, anywhere in it, kept once, its first
/// place and its last value.
///
/// # Errors
///
/// A comma is missing somewhere in it, which only a class's own reader lets by, or a value in it is no JSON, which that
/// reader passes over under a key it does not know.
pub(crate) fn as_tree(element: &Element) -> Result<Element, Failure> {
    Ok(match element {
        Element::Object(object) => {
            let mut out = Object::default();
            for (key, value) in commas(object)?.entries() {
                out.put(key, as_tree(value)?);
            }
            Element::Object(out)
        }
        Element::Array(items) => Element::Array(items.iter().map(as_tree).collect::<Result<_, _>>()?),
        other => other.clone(),
    })
}

/// An object whose reader wants a comma between every two entries.
fn commas(object: &Object) -> Result<&Object, Failure> {
    if object.is_broken() {
        Err(Failure::new("a value that is not JSON"))
    } else if object.is_loose() {
        Err(Failure::new("a comma is missing"))
    } else {
        Ok(object)
    }
}

/// `JsonObject`: whatever object stands there, kept as JSON (a deck's `#ydkx-extended` payload in a backup).
impl Typed for Object {
    fn read(element: &Element, _: &Config) -> Result<Self, Failure> {
        match as_tree(element)? {
            Element::Object(object) => Ok(object),
            _ => Err(Failure::new("not an object")),
        }
    }

    fn write(&self, _: &Config) -> Result<Element, Failure> {
        Ok(Element::Object(self.clone()))
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: samples::Maker>(maker: &mut M) -> Vec<Element> {
        let mut object = Self::default();
        object.put(maker.word(), Element::string(maker.word()));
        object.put(maker.word(), Element::literal("1"));
        vec![Element::Object(object)]
    }
}

impl<T: Typed> Typed for Option<T> {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        match element {
            Element::Null => Ok(None),
            _ => T::read(element, config).map(Some),
        }
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        match self {
            None => Ok(Element::Null),
            Some(value) => value.write(config),
        }
    }

    fn coercible(element: &Element, config: &Config) -> bool {
        !matches!(element, Element::Null) && T::coercible(element, config)
    }

    fn absent() -> Option<Self> {
        Some(None)
    }

    fn is_null(&self) -> bool {
        self.is_none()
    }

    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (None, None) => true,
            (Some(a), Some(b)) => a.same(b),
            _ => false,
        }
    }

    fn samples<M: samples::Maker>(maker: &mut M) -> Vec<Element> {
        T::samples(maker)
    }
}

impl<T: Typed> Typed for Vec<T> {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        match element {
            Element::Array(items) => items.iter().map(|item| T::read(item, config)).collect(),
            _ => Err(Failure::new("expected a list")),
        }
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        self.iter().map(|item| item.write(config)).collect::<Result<Vec<_>, _>>().map(Element::Array)
    }

    fn same(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().zip(other).all(|(a, b)| a.same(b))
    }

    fn samples<M: samples::Maker>(maker: &mut M) -> Vec<Element> {
        // A list of each, and not one of all: a document holding every kind of everything inside it is megabytes.
        T::samples(maker).into_iter().map(|made| Element::Array(vec![made])).collect()
    }
}

/// A value shared by every copy of what holds it, as a Kotlin object is: written and compared as the value itself.
impl<T: Typed> Typed for std::rc::Rc<T> {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        T::read(element, config).map(std::rc::Rc::new)
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        (**self).write(config)
    }

    fn coercible(element: &Element, config: &Config) -> bool {
        T::coercible(element, config)
    }

    fn absent() -> Option<Self> {
        T::absent().map(std::rc::Rc::new)
    }

    fn is_null(&self) -> bool {
        (**self).is_null()
    }

    /// The very same object is equal to itself, as Kotlin's `equals` begins (`this === other`).
    fn same(&self, other: &Self) -> bool {
        Self::ptr_eq(self, other) || (**self).same(other)
    }

    fn samples<M: samples::Maker>(maker: &mut M) -> Vec<Element> {
        T::samples(maker)
    }
}

impl<T: Typed> Typed for std::sync::Arc<T> {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        T::read(element, config).map(std::sync::Arc::new)
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        (**self).write(config)
    }

    fn coercible(element: &Element, config: &Config) -> bool {
        T::coercible(element, config)
    }

    fn absent() -> Option<Self> {
        T::absent().map(std::sync::Arc::new)
    }

    fn is_null(&self) -> bool {
        (**self).is_null()
    }

    /// The very same object is equal to itself, as Kotlin's `equals` begins (`this === other`).
    fn same(&self, other: &Self) -> bool {
        Self::ptr_eq(self, other) || (**self).same(other)
    }

    fn samples<M: samples::Maker>(maker: &mut M) -> Vec<Element> {
        T::samples(maker)
    }
}

/// A `Set`: a list kept in the order first read, each value once. Equal to another as Kotlin's sets are, in any
/// order (`AbstractSet.equals`): the order is only what it is written in.
#[derive(Debug, Clone, Default)]
pub struct Set<T>(pub Vec<T>);

impl<T: PartialEq> PartialEq for Set<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len() && self.0.iter().all(|a| other.0.contains(a))
    }
}

impl<T: Eq> Eq for Set<T> {}

impl<T: Typed + PartialEq> Typed for Set<T> {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        let mut out: Vec<T> = Vec::new();
        for item in Vec::<T>::read(element, config)? {
            if !out.contains(&item) {
                out.push(item);
            }
        }
        Ok(Self(out))
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        self.0.write(config)
    }

    /// `AbstractSet.equals`: as many values, each in the other, in whatever order.
    fn same(&self, other: &Self) -> bool {
        self.0.len() == other.0.len() && self.0.iter().all(|a| other.0.iter().any(|b| a.same(b)))
    }

    fn samples<M: samples::Maker>(maker: &mut M) -> Vec<Element> {
        Vec::<T>::samples(maker)
    }
}

/// A map's key: a string, or a whole number written as a quoted one.
pub trait Key: Sized + PartialEq {
    /// Reads the key's text.
    ///
    /// # Errors
    ///
    /// The text is not such a key.
    fn read_key(text: &str) -> Result<Self, Failure>;

    /// Reads the key's text from a tree ([`Config::tree`]).
    ///
    /// # Errors
    ///
    /// The text is not such a key.
    fn read_tree_key(text: &str) -> Result<Self, Failure> {
        Self::read_key(text)
    }

    /// The key as text.
    fn write_key(&self) -> String;
}

impl Key for String {
    fn read_key(text: &str) -> Result<Self, Failure> {
        Ok(text.to_string())
    }

    fn write_key(&self) -> String {
        self.clone()
    }
}

impl Key for i32 {
    fn read_tree_key(text: &str) -> Result<Self, Failure> {
        Self::read_key(text.trim_matches([' ', '\n', '\r', '\t']))
    }

    fn read_key(text: &str) -> Result<Self, Failure> {
        json::decode_int(&Element::literal(text)).map_err(|error| Failure::new(error.to_string()))
    }

    fn write_key(&self) -> String {
        self.to_string()
    }
}

/// A `Map`: its entries in the order first read, a key given twice keeping its first place and its last value.
/// Equal to another as Kotlin's maps are, in any order (`AbstractMap.equals`): the order is only what it is written in.
/// Neither is hashed: nothing in the port keys a table of them, so there is no `AbstractMap.hashCode` to copy.
#[derive(Debug, Clone)]
pub struct Map<K, V>(pub Vec<(K, V)>);

impl<K: PartialEq, V: PartialEq> PartialEq for Map<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self.0.iter().all(|(k, v)| other.0.iter().find(|(kb, _)| kb == k).is_some_and(|(_, vb)| vb == v))
    }
}

impl<K: Eq, V: Eq> Eq for Map<K, V> {}

impl<K, V> Default for Map<K, V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K: Key, V: Typed> Typed for Map<K, V> {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        let mut out: Vec<(K, V)> = Vec::new();
        // Where each key stands, as it is written: looked for one by one, a map of a hundred thousand would take minutes.
        let mut places = std::collections::HashMap::<String, usize>::new();
        for (key, value) in commas(object(element)?)?.entries() {
            let key = if config.tree { K::read_tree_key(key)? } else { K::read_key(key)? };
            let value = V::read(value, config)?;
            match places.entry(key.write_key()) {
                std::collections::hash_map::Entry::Occupied(at) => out[*at.get()].1 = value,
                std::collections::hash_map::Entry::Vacant(at) => {
                    at.insert(out.len());
                    out.push((key, value));
                }
            }
        }
        Ok(Self(out))
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        // Each entry as it stands: a map holds a key once, so nothing here needs merging.
        let mut object = Object::default();
        for (key, value) in &self.0 {
            object.push(key.write_key(), value.write(config)?);
        }
        Ok(Element::Object(object))
    }

    /// `AbstractMap.equals`: as many entries, each key in the other with an equal value, in whatever order. A table's
    /// `seen` gains its keys in the order its cards were seen, so two orders of attacks reach equal tables whose maps
    /// differ only in order: Kotlin's `HashMap` of tables finds one from the other, and so must the port's.
    fn same(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self.0.iter().all(|(k, v)| other.0.iter().find(|(kb, _)| kb == k).is_some_and(|(_, vb)| v.same(vb)))
    }

    fn samples<M: samples::Maker>(maker: &mut M) -> Vec<Element> {
        let mut object = Object::default();
        for (n, value) in V::samples(maker).into_iter().enumerate() {
            // A name, or a number where names are none of its keys.
            let word = maker.word();
            object.put(if K::read_key(&word).is_ok() { word } else { (n + 1).to_string() }, value);
        }
        vec![Element::Object(object)]
    }
}

/// A `Map` kept by its keys: read as [`Map`] is, equal in any order as it is, and written in the keys' order, where Kotlin
/// writes the order they came in. For one whose order nothing shows.
impl<K: Key + Ord + Clone, V: Typed + Clone> Typed for std::collections::BTreeMap<K, V> {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        Map::read(element, config).map(|m| m.0.into_iter().collect())
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        Map(self.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).write(config)
    }

    fn same(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().all(|(k, v)| other.get(k).is_some_and(|o| v.same(o)))
    }

    fn samples<M: samples::Maker>(maker: &mut M) -> Vec<Element> {
        Map::<K, V>::samples(maker)
    }
}

/// An enum's value by its serial name, as kotlinx's `decodeEnum` reads it: a quoted name (any text when lenient),
/// matched exactly.
///
/// # Errors
///
/// Not a name of `names`.
pub fn enum_index(element: &Element, config: &Config, names: &[&str]) -> Result<usize, Failure> {
    let name = String::read(element, &Config { is_lenient: config.is_lenient || config.tree, ..*config })?;
    names.iter().position(|n| *n == name).ok_or_else(|| Failure::new(format!("{name:?} is no value of the enum")))
}

/// Whether `element` is a name `coerceInputValues` reads as an enum property's default: a null, or a string that is
/// no name of `names`.
#[must_use]
pub fn enum_coercible(element: &Element, config: &Config, names: &[&str]) -> bool {
    match element {
        Element::Null => true,
        Element::Primitive { content, is_string } if *is_string || config.is_lenient || config.tree => {
            !names.contains(&content.as_str())
        }
        _ => false,
    }
}

/// Declares an enum kotlinx reads and writes by its serial names.
#[macro_export]
macro_rules! kotlinx_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident { $( $(#[$vmeta:meta])* $variant:ident = $serial:literal ),* $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $vis enum $name { $( $(#[$vmeta])* $variant ),* }

        impl $name {
            /// Every value, in its declared order.
            pub const ENTRIES: &'static [Self] = &[$(Self::$variant),*];
            /// Every serial name, in the same order.
            pub const NAMES: &'static [&'static str] = &[$($serial),*];

            /// The value's serial name.
            #[must_use]
            pub fn serial_name(self) -> &'static str {
                match self { $( Self::$variant => $serial ),* }
            }
        }

        impl $crate::kotlinx::Typed for $name {
            fn read(
                element: &$crate::json::Element,
                config: &$crate::kotlinx::Config,
            ) -> Result<Self, $crate::kotlinx::Failure> {
                let i = $crate::kotlinx::enum_index(element, config, Self::NAMES)?;
                Self::ENTRIES.get(i).copied().ok_or_else(|| $crate::kotlinx::Failure::new("no such value"))
            }

            fn write(&self, _: &$crate::kotlinx::Config) -> Result<$crate::json::Element, $crate::kotlinx::Failure> {
                Ok($crate::json::Element::string(self.serial_name()))
            }

            fn coercible(element: &$crate::json::Element, config: &$crate::kotlinx::Config) -> bool {
                $crate::kotlinx::enum_coercible(element, config, Self::NAMES)
            }

            fn same(&self, other: &Self) -> bool {
                self == other
            }

            fn samples<M: $crate::kotlinx::samples::Maker>(_: &mut M) -> Vec<$crate::json::Element> {
                Self::NAMES.iter().map(|name| $crate::json::Element::string(*name)).collect()
            }
        }
    };
}

/// Declares a class kotlinx reads and writes. Each property is its serial name, an optional `always`
/// (`@EncodeDefault`) or `never` (`@EncodeDefault(NEVER)`: left out at its default even when defaults are written),
/// the field, its type and its default when it has one:
///
/// ```ignore
/// kotlinx_class! {
///     pub struct Inner {
///         "name" => pub name: String,
///         "size" => pub size: i32 = 3,
///     }
/// }
/// ```
///
/// A property with no default is required; a nullable one with none is required while `explicitNulls` is on. A
/// default may name the properties declared before it, as a Kotlin default may (`phone_card_size.as_str() ==
/// "STANDARD"`).
#[macro_export]
macro_rules! kotlinx_class {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $(#[$fmeta:meta])*
                $key:literal $($always:ident)? => $fvis:vis $field:ident : $ty:ty $(= $default:expr)?
            ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        $vis struct $name { $( $(#[$fmeta])* $fvis $field: $ty, )* }

        impl $crate::kotlinx::Typed for $name {
            fn read(
                element: &$crate::json::Element,
                config: &$crate::kotlinx::Config,
            ) -> Result<Self, $crate::kotlinx::Failure> {
                let object = $crate::kotlinx::object(element)?;
                $( let mut $field: Option<$ty> = None; )*
                for (key, value) in object.entries() {
                    match key {
                        $(
                            $key => {
                                let has_default = $crate::kotlinx_class!(@has $($default)?);
                                $field = if config.coerce_input_values
                                    && has_default
                                    && <$ty as $crate::kotlinx::Typed>::coercible(value, config)
                                {
                                    None
                                } else {
                                    Some(<$ty as $crate::kotlinx::Typed>::read(value, config)?)
                                };
                            }
                        )*
                        _ => $crate::kotlinx::unknown(key, config)?,
                    }
                }
                // Settled in their order, as Kotlin evaluates defaults: a default may read the properties before it.
                $(
                    let $field: $ty = match $field {
                        Some(value) => value,
                        None => $crate::kotlinx_class!(@missing $key, $ty, config $(, $default)?)?,
                    };
                )*
                Ok(Self { $( $field ),* })
            }

            fn write(&self, config: &$crate::kotlinx::Config) -> Result<$crate::json::Element, $crate::kotlinx::Failure> {
                let mut object = $crate::json::Object::default();
                // Every property by its name, so a default that reads another property is computed as Kotlin does.
                let Self { $( $field ),* } = self;
                $(
                    {
                        let value = $field;
                        let left_out = !config.encode_defaults
                            && !$crate::kotlinx_class!(@always $($always)?)
                            && $crate::kotlinx_class!(@is_default value, $ty $(, $default)?);
                        // `@EncodeDefault(NEVER)`: left out at its default whatever the setting.
                        let never_left_out = $crate::kotlinx_class!(@never $($always)?)
                            && $crate::kotlinx_class!(@is_default value, $ty $(, $default)?);
                        let null_left_out = !config.explicit_nulls && <$ty as $crate::kotlinx::Typed>::is_null(value);
                        if !left_out && !never_left_out && !null_left_out {
                            object.put($key, <$ty as $crate::kotlinx::Typed>::write(value, config)?);
                        }
                    }
                )*
                Ok($crate::json::Element::Object(object))
            }

            fn same(&self, other: &Self) -> bool {
                true $( && <$ty as $crate::kotlinx::Typed>::same(&self.$field, &other.$field) )*
            }

            fn samples<M: $crate::kotlinx::samples::Maker>(maker: &mut M) -> Vec<$crate::json::Element> {
                let Some(most) = maker.enter(std::any::type_name::<Self>()) else { return Vec::new() };
                let made: $crate::kotlinx::samples::Made =
                    vec![ $( <$ty as $crate::kotlinx::Typed>::samples(maker) ),* ];
                maker.leave();
                let config = &maker.config();
                let count = made.iter().map(Vec::len).max().unwrap_or_default().clamp(1, most);
                let mut out = Vec::new();
                for n in 0..count {
                    let mut object = $crate::json::Object::default();
                    let mut each = made.iter();
                    $(
                        let picked = $crate::kotlinx::samples::pick::<$ty>(each.next(), n, config, |value| {
                            let _ = value;
                            !$crate::kotlinx_class!(@is_default value, $ty $(, $default)?)
                        });
                        // Settled in their order, as they are read: a default may name the properties before it.
                        let $field: $ty = match picked {
                            Some((element, value)) => {
                                object.put($key, element);
                                value
                            }
                            None => match $crate::kotlinx_class!(@missing $key, $ty, config $(, $default)?) {
                                Ok(value) => value,
                                Err(_) => return Vec::new(),
                            },
                        };
                        let _ = &$field;
                    )*
                    out.push($crate::json::Element::Object(object));
                }
                out
            }
        }
    };
    (@has) => { false };
    (@has $default:expr) => { true };
    (@always) => { false };
    (@always always) => { true };
    (@always never) => { false };
    (@never) => { false };
    (@never always) => { false };
    (@never never) => { true };
    (@is_default $value:ident, $ty:ty) => { false };
    (@is_default $value:ident, $ty:ty, $default:expr) => {{
        let default: $ty = $default;
        <$ty as $crate::kotlinx::Typed>::same($value, &default)
    }};
    (@missing $key:literal, $ty:ty, $config:ident) => {
        match <$ty as $crate::kotlinx::Typed>::absent() {
            Some(null) if !$config.explicit_nulls => Ok(null),
            _ => Err($crate::kotlinx::Failure::new(concat!("\"", $key, "\" is required"))),
        }
    };
    (@missing $key:literal, $ty:ty, $config:ident, $default:expr) => {
        Ok::<$ty, $crate::kotlinx::Failure>($default)
    };
}

/// A sealed class's kinds as Kotlin writes them, each a class of its own or an `object`, told apart by the document's
/// `classDiscriminator`.
///
/// ```ignore
/// kotlinx_sealed! {
///     pub enum Message { Hello(Hello) = "hello", Bye = "bye" }
/// }
/// ```
#[macro_export]
macro_rules! kotlinx_sealed {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident { $( $(#[$vmeta:meta])* $variant:ident $(($class:ty))? = $serial:literal ),* $(,)? }
    ) => {
        $(#[$meta])*
        $vis enum $name { $( $(#[$vmeta])* $variant $(($class))?, )* }

        impl $crate::kotlinx::Typed for $name {
            fn read(
                element: &$crate::json::Element,
                config: &$crate::kotlinx::Config,
            ) -> Result<Self, $crate::kotlinx::Failure> {
                let (kind, rest, config) = &$crate::kotlinx::discriminated(element, config)?;
                match kind.as_str() {
                    $( $serial => $crate::kotlinx_sealed!(@read $variant $(($class))?, rest, config), )*
                    other => Err($crate::kotlinx::Failure::new(format!("{other:?} is no kind of this"))),
                }
            }

            fn write(
                &self,
                config: &$crate::kotlinx::Config,
            ) -> Result<$crate::json::Element, $crate::kotlinx::Failure> {
                $( $crate::kotlinx_sealed!(@write self, $variant $(($class))?, $serial, config); )*
                Err($crate::kotlinx::Failure::new("no kind"))
            }

            fn same(&self, other: &Self) -> bool {
                $( $crate::kotlinx_sealed!(@same self, other, $variant $(($class))?); )*
                false
            }

            fn samples<M: $crate::kotlinx::samples::Maker>(maker: &mut M) -> Vec<$crate::json::Element> {
                $crate::kotlinx_kinds!(maker, $( $serial $(: $class)? ),*)
            }
        }
    };
    (@read $variant:ident, $rest:ident, $config:ident) => {
        $crate::kotlinx::no_fields($rest, $config).map(|()| Self::$variant)
    };
    (@read $variant:ident($class:ty), $rest:ident, $config:ident) => {
        <$class as $crate::kotlinx::Typed>::read($rest, $config).map(Self::$variant)
    };
    (@write $self:ident, $variant:ident, $serial:literal, $config:ident) => {
        if matches!($self, Self::$variant) {
            let none = $crate::json::Element::Object($crate::json::Object::default());
            return $crate::kotlinx::with_discriminator($serial, none, $config);
        }
    };
    (@write $self:ident, $variant:ident($class:ty), $serial:literal, $config:ident) => {
        if let Self::$variant(held) = $self {
            let written = $crate::kotlinx::Typed::write(held, $config)?;
            return $crate::kotlinx::with_discriminator($serial, written, $config);
        }
    };
    (@same $self:ident, $other:ident, $variant:ident) => {
        if matches!(($self, $other), (Self::$variant, Self::$variant)) {
            return true;
        }
    };
    (@same $self:ident, $other:ident, $variant:ident($class:ty)) => {
        if let (Self::$variant(a), Self::$variant(b)) = ($self, $other) {
            return $crate::kotlinx::Typed::same(a, b);
        }
    };
}

/// An `object` read: whatever keys it holds are unknown ones.
///
/// # Errors
///
/// No object, or a key where unknown ones are refused.
pub fn no_fields(rest: &Element, config: &Config) -> Result<(), Failure> {
    for key in object(rest)?.keys() {
        unknown(key, config)?;
    }
    Ok(())
}

/// A sealed class's subclass read from an object, by its discriminator under `config`: the subclass's name, and the
/// object it is read from.
///
/// kotlinx reads the object two ways. When the discriminator is its first key, as a stream: that first value names the
/// subclass, and every other key is the subclass's to read, a later discriminator key included (an unknown key to
/// it). When it stands anywhere else, through a tree: each key once with its last value, the discriminator's last
/// value naming the subclass and the key left out. Its third answer is the settings the rest is read under.
///
/// # Errors
///
/// No discriminator, or one that is not a value.
pub fn discriminated(element: &Element, config: &Config) -> Result<(String, Element, Config), Failure> {
    let source = any_object(element)?;
    let mut rest = Object::default();
    let mut entries = source.entries();
    let named = |value: &Element| String::read(value, &Config { is_lenient: true, ..*config });
    if let Some((_, value)) = entries.next().filter(|(key, _)| *key == config.class_discriminator) {
        keyed(source)?;
        let kind = named(value)?;
        for (key, value) in entries {
            rest.push(key, value.clone());
        }
        return Ok((kind, Element::Object(rest), *config));
    }
    let mut kind: Option<&Element> = None;
    for (key, value) in commas(source)?.entries() {
        if key == config.class_discriminator {
            kind = Some(value);
        } else {
            rest.put(key, as_tree(value)?);
        }
    }
    let kind = kind.ok_or_else(|| Failure::new("no class discriminator"))?;
    Ok((named(kind)?, Element::Object(rest), Config { tree: true, ..*config }))
}

/// A subclass written with its discriminator first.
///
/// # Errors
///
/// The subclass did not write an object.
pub fn with_discriminator(kind: &str, written: Element, config: &Config) -> Result<Element, Failure> {
    let Element::Object(fields) = written else { return Err(Failure::new("a subclass that is no object")) };
    let mut object = Object::default();
    object.put(config.class_discriminator, Element::string(kind));
    for (key, value) in fields.entries() {
        object.put(key, value.clone());
    }
    Ok(Element::Object(object))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kotlin's `Map.equals` and `Set.equals` (`AbstractMap`, `AbstractSet`) read no order: a table whose `seen` gained
    /// its keys in another order is an equal table, and the battle plan's map of tables finds one from the other.
    #[test]
    fn maps_and_sets_are_the_same_in_any_order() {
        let a = Map(vec![(1, Set(vec![0, 1])), (2, Set(vec![1]))]);
        let b = Map(vec![(2, Set(vec![1])), (1, Set(vec![1, 0]))]);
        assert!(a.same(&b) && b.same(&a));
        assert!(!a.same(&Map(vec![(1, Set(vec![0, 1])), (3, Set(vec![1]))])));
        assert!(!a.same(&Map(vec![(1, Set(vec![0])), (2, Set(vec![1]))])));
        assert!(!a.same(&Map(vec![(1, Set(vec![0, 1]))])));
        assert!(!Set(vec![1, 2]).same(&Set(vec![1, 3])));
        assert!(!Set(vec![1, 2]).same(&Set(vec![2])));

        // And so is `==`, which every class's derived equality reads (`DuelEntry`, a card's script, the settings).
        assert_eq!(a, b);
        assert_ne!(a, Map(vec![(1, Set(vec![0, 1])), (3, Set(vec![1]))]));
        assert_ne!(a, Map(vec![(1, Set(vec![0])), (2, Set(vec![1]))]));
        assert_ne!(Set(vec![1, 2]), Set(vec![1, 3]));
        assert_eq!(Set(vec![2, 1]), Set(vec![1, 2]));
    }
}
