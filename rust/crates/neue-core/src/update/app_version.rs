//! A released version as it appears in a git tag, ported from `core/update/AppVersion.kt`.
//!
//! Lenient on purpose: tags are typed by hand and turn up as `v1.2.3`, `1.2.3`, `1.2` or `1.2.3-beta.1`. Anything
//! unreadable is [`AppVersion::unknown`], which [`AppVersion::is_newer`] never offers, so a malformed tag cannot
//! pass for an update. That is `is_newer`'s own check and not the order's: by [`AppVersion::compare`] unknown is
//! the same as `0` and after `0.0.0-dev`, the development build's own version.
//!
//! Parity lane: `app-version`.

use std::cmp::Ordering;

use crate::kotlin::{self, NumberFormatError};

/// A version: its numbers, what follows a `-` or a `+`, and the text it was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppVersion {
    /// `1.2.3` is `[1, 2, 3]`. Empty only for [`AppVersion::unknown`].
    pub numbers: Vec<i32>,
    /// What follows the first `-` or `+`, when anything does.
    pub pre_release: Option<String>,
    /// The text it was read from, trimmed. Empty for [`AppVersion::unknown`].
    pub raw: String,
}

impl AppVersion {
    /// `AppVersion.UNKNOWN`: what an unreadable tag is.
    #[must_use]
    pub fn unknown() -> Self {
        Self { numbers: Vec::new(), pre_release: None, raw: String::new() }
    }

    /// Whether this is [`AppVersion::unknown`].
    #[must_use]
    pub fn is_unknown(&self) -> bool {
        *self == Self::unknown()
    }

    /// `isPreRelease`.
    #[must_use]
    pub fn is_pre_release(&self) -> bool {
        self.pre_release.is_some()
    }

    /// `AppVersion.parse`.
    ///
    /// A segment counts only when the whole of it is digits: `3ds-v1.0.0` once read as major version 3, newer than
    /// every release the app has had, and that tag shape is still on GitHub.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws `NumberFormatException`: a segment of digits that is more than an `Int` holds, anywhere
    /// in the numbers, even after a segment that is not a number.
    pub fn parse(raw: &str) -> Result<Self, NumberFormatError> {
        let whole = kotlin::trim(raw);
        // One `v`, then one `V`, in that order, as `removePrefix("v").removePrefix("V")` does.
        let trimmed = whole.strip_prefix('v').unwrap_or(whole);
        let trimmed = trimmed.strip_prefix('V').unwrap_or(trimmed);
        if trimmed.is_empty() {
            return Ok(Self::unknown());
        }

        let (numeric, pre_release) = match trimmed.find(['-', '+']) {
            Some(at) => (&trimmed[..at], Some(&trimmed[at + 1..]).filter(|rest| !rest.is_empty())),
            None => (trimmed, None),
        };

        // Kotlin maps every segment before it looks at the first, so a segment too large for an Int throws
        // wherever it stands. Read the same way here, the error is the same.
        let mut numbers = Vec::new();
        for part in kotlin::split(numeric, '.') {
            let digits = !part.is_empty() && part.encode_utf16().all(kotlin::is_digit);
            numbers.push(if digits { Some(kotlin::to_int(part)?) } else { None });
        }

        // A version is usable only when it starts with a number.
        if numbers.first().copied().flatten().is_none() {
            return Ok(Self::unknown());
        }
        Ok(Self {
            numbers: numbers.into_iter().map_while(|number| number).collect(),
            pre_release: pre_release.map(str::to_string),
            raw: whole.to_string(),
        })
    }

    /// `compareTo`: missing numbers are zero, so 1.2 and 1.2.0 are the same version; a release is after its own
    /// pre-releases; two pre-releases are in the order of their text ([`kotlin::compare`]).
    ///
    /// Not `Ord`: 1.2 and 1.2.0 compare as equal and are not equal values, which `Ord` does not allow.
    #[must_use]
    pub fn compare(&self, other: &Self) -> Ordering {
        for i in 0..self.numbers.len().max(other.numbers.len()) {
            let mine = self.numbers.get(i).copied().unwrap_or(0);
            let theirs = other.numbers.get(i).copied().unwrap_or(0);
            if mine != theirs {
                return mine.cmp(&theirs);
            }
        }
        match (&self.pre_release, &other.pre_release) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(mine), Some(theirs)) => kotlin::compare(mine, theirs),
        }
    }

    /// `AppVersion.isNewer`: whether `candidate` is a strictly newer release than `current`. Never, when either is
    /// unreadable: not offering an update is always safer than offering a wrong one.
    ///
    /// # Errors
    ///
    /// Where [`AppVersion::parse`] does, on `current` first.
    pub fn is_newer(current: &str, candidate: &str) -> Result<bool, NumberFormatError> {
        let current = Self::parse(current)?;
        let candidate = Self::parse(candidate)?;
        if current.is_unknown() || candidate.is_unknown() {
            return Ok(false);
        }
        Ok(candidate.compare(&current) == Ordering::Greater)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(raw: &str) -> AppVersion {
        AppVersion::parse(raw).expect("a version that parses")
    }

    #[test]
    fn the_shapes_tags_come_in() {
        assert_eq!(version("v1.2.3").numbers, [1, 2, 3]);
        assert_eq!(version(" 1.2 ").raw, "1.2");
        let beta = version("1.2.3-beta.1");
        assert_eq!((beta.numbers.as_slice(), beta.pre_release.as_deref()), ([1, 2, 3].as_slice(), Some("beta.1")));
        assert!(beta.is_pre_release());
        assert_eq!(version("1.2.3rc").numbers, [1, 2], "a trailing oddity ends the numbers");
        assert_eq!(version("1.2-").pre_release, None);
    }

    #[test]
    fn another_tracks_tag_is_not_a_version() {
        for tag in ["3ds-v1.0.0", "neue-v1.2.3", "", "  ", "v", "x.1", ".1", "vv1.0", "Vv1.0"] {
            assert!(version(tag).is_unknown(), "{tag}");
        }
        assert_eq!(version("vV1.0").numbers, [1, 0]);
        assert_eq!(AppVersion::is_newer("1.2.3", "3ds-v1.0.0"), Ok(false));
    }

    #[test]
    fn a_number_too_large_is_an_error_wherever_it_stands() {
        assert_eq!(AppVersion::parse("2147483648.0"), Err(NumberFormatError));
        assert_eq!(AppVersion::parse("x.99999999999"), Err(NumberFormatError));
        assert_eq!(AppVersion::is_newer("1.0", "99999999999"), Err(NumberFormatError));
        assert!(version("1.0-99999999999").numbers == [1, 0], "a pre-release is text, not a number");
    }

    #[test]
    fn the_order_of_versions() {
        assert_eq!(version("1.2").compare(&version("1.2.0")), Ordering::Equal);
        assert_ne!(version("1.2"), version("1.2.0"));
        assert_eq!(version("1.10").compare(&version("1.9")), Ordering::Greater);
        assert_eq!(version("1.0").compare(&version("1.0-beta")), Ordering::Greater);
        assert_eq!(version("1.0-alpha").compare(&version("1.0-beta")), Ordering::Less);
        assert_eq!(AppVersion::is_newer("1.2.24", "1.2.25"), Ok(true));
        assert_eq!(AppVersion::is_newer("1.2.25", "1.2.25"), Ok(false));
    }
}
