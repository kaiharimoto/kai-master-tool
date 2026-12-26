//! [`Word`]: a short text the engine carries about and never changes, an effect's id or the part of it a tag names.
//!
//! In Kotlin a copy of such a text is a reference. The engine tags every action it makes with three of them and binds
//! its picks by name, so the port keeps them as references too: a word the engine itself says is the program's own
//! text, any other is shared by all who hold it, on any thread. It reads, compares and is written as the `String` it stands for.

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use crate::json::Element;
use crate::kotlinx::{Config, Failure, Key, Typed};

/// A text held by reference.
#[derive(Clone)]
pub enum Word {
    /// One the engine says itself.
    Known(&'static str),
    /// One read from a script or a file.
    Read(Arc<str>),
}

impl Word {
    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Known(text) => text,
            Self::Read(text) => text,
        }
    }
}

impl Default for Word {
    fn default() -> Self {
        Self::Known("")
    }
}

impl Deref for Word {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl From<&str> for Word {
    fn from(text: &str) -> Self {
        Self::Read(text.into())
    }
}

impl From<&Word> for Word {
    fn from(word: &Word) -> Self {
        word.clone()
    }
}

impl From<String> for Word {
    fn from(text: String) -> Self {
        Self::Read(text.into())
    }
}

impl PartialEq for Word {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Word {}

impl PartialEq<str> for Word {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Word {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for Word {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other
    }
}

impl fmt::Debug for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}

impl Typed for Word {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        String::read(element, config).map(Self::from)
    }

    fn write(&self, _: &Config) -> Result<Element, Failure> {
        Ok(Element::string(self.as_str()))
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: crate::kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        String::samples(maker)
    }
}

impl Key for Word {
    fn read_key(text: &str) -> Result<Self, Failure> {
        Ok(Self::from(text))
    }

    fn write_key(&self) -> String {
        self.to_string()
    }
}
