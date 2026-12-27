//! Values with everything set: what a build can write of a type, made from the type's own declaration, so that an older build
//! can be asked to read it (`cargo xtask older`). A field joins a class here by being declared, and needs no line of its own.
//!
//! Every method is generic over its [`Maker`], and the app names none: nothing of this is compiled into it.

use super::{Config, Typed};
use crate::json::{Element, Object};

/// What samples are made with.
pub trait Maker {
    /// The settings the document is written under.
    fn config(&self) -> Config;

    /// A word given to nothing else.
    fn word(&mut self) -> String;

    /// Begins a type, and says how many samples of it to make: every one the first time, one afterwards, and none when it
    /// is being made inside itself already. A type begun is left again by [`Maker::leave`].
    fn enter(&mut self, name: &'static str) -> Option<usize>;

    /// Ends the type begun last.
    fn leave(&mut self);

    /// Told of a type that has no samples of its own.
    fn without(&mut self, name: &'static str);
}

/// The samples of each of a class's properties, in their order: what [`pick`] picks from.
pub type Made = Vec<Vec<Element>>;

/// The `n`th sample of a property that reads as a value `other`: not its default. With it, the value.
pub fn pick<T: Typed>(
    made: Option<&Vec<Element>>,
    n: usize,
    config: &Config,
    other: impl Fn(&T) -> bool,
) -> Option<(Element, T)> {
    let made = made?;
    (0..made.len()).filter_map(|i| made.get((n + i) % made.len())).find_map(|element| {
        let value = T::read(element, config).ok().filter(|value| other(value))?;
        Some((element.clone(), value))
    })
}

/// A sealed class's samples: `each` adds a kind's, as long as more are wanted.
pub fn sealed<T, M: Maker>(maker: &mut M, kinds: &[fn(&mut M) -> Vec<Element>]) -> Vec<Element> {
    let Some(most) = maker.enter(std::any::type_name::<T>()) else { return Vec::new() };
    let mut out = Vec::new();
    for kind in kinds {
        if out.len() < most {
            out.extend(kind(maker));
        }
    }
    out.truncate(most);
    maker.leave();
    out
}

/// The samples of the kind `serial`, whose class is `T`.
pub fn kind<T: Typed, M: Maker>(maker: &mut M, serial: &str) -> Vec<Element> {
    let config = maker.config();
    let samples = T::samples(maker);
    samples.into_iter().filter_map(|made| super::with_discriminator(serial, made, &config).ok()).collect()
}

/// The one sample of the kind `serial`, an `object`.
pub fn bare<M: Maker>(maker: &M, serial: &str) -> Vec<Element> {
    super::with_discriminator(serial, Element::Object(Object::default()), &maker.config()).into_iter().collect()
}

/// A sealed class's samples from its kinds, each its serial name and its class when it has one.
#[macro_export]
macro_rules! kotlinx_kinds {
    ($maker:ident, $( $serial:literal $(: $class:ty)? ),* $(,)?) => {
        $crate::kotlinx::samples::sealed::<Self, _>($maker, &[$( $crate::kotlinx_kinds!(@one $serial $(: $class)?) ),*])
    };
    (@one $serial:literal) => { |maker| $crate::kotlinx::samples::bare(maker, $serial) };
    (@one $serial:literal : $class:ty) => { |maker| $crate::kotlinx::samples::kind::<$class, _>(maker, $serial) };
}
