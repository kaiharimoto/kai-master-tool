//! Wrong ports, each of which its lane must catch.
//!
//! [`crate::controls`] changes Kotlin's answers and requires the comparison to notice. That proves the comparison
//! works; it does not prove a lane asks enough. A lane with no case on U+001C would pass a port that trims with
//! Rust's whitespace. So each lane lists the wrong ports it was written to refuse, as one changed line of the ported
//! code, and `cargo xtask mutants` builds each one and requires the lane to fail.
//!
//! A lane's author adds its mutants with it: the mistakes a careful port could make and Kotlin's answers would not
//! forgive. One that survives is a missing case in the Kotlin exporter, not a mutant to delete.

/// One wrong port: a line of the ported code, and what it is changed to.
#[derive(Debug, Clone, Copy)]
pub struct Mutant {
    /// The lane that must fail.
    pub lane: &'static str,
    /// The file, from `rust/`.
    pub file: &'static str,
    /// The text as it is. It must be there exactly once.
    pub from: &'static str,
    /// The text it becomes.
    pub to: &'static str,
    /// The mistake, in words.
    pub what: &'static str,
}

const KOTLIN: &str = "crates/neue-core/src/kotlin.rs";
const BASE45: &str = "crates/neue-core/src/ydk/base45.rs";
const HAND: &str = "crates/neue-core/src/hand/mod.rs";
const VERSION: &str = "crates/neue-core/src/update/app_version.rs";
const SHA256: &str = "crates/neue-core/src/sync/sha256.rs";

/// Every wrong port.
pub const MUTANTS: &[Mutant] = &[
    // The JVM's characters.
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "| 0x001c..=0x0020",
        to: "| 0x0020",
        what: "whitespace without the JVM's four separators",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "| 0x00a0",
        to: "| 0x00a0 | 0x0085",
        what: "U+0085 counted as whitespace, as Rust counts it",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "0xabf0, 0xff10,",
        to: "0xabf0, 0xff11,",
        what: "the fullwidth digits begun one late",
    },
    Mutant {
        lane: "kotlin-chars",
        file: KOTLIN,
        from: "(value <= 9).then_some(value)",
        to: "(value <= 8).then_some(value)",
        what: "nine is not a digit",
    },
    // Kotlin's strings.
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "text.encode_utf16().count()",
        to: "text.chars().count()",
        what: "a length in characters, not UTF-16 units",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "text.trim_matches(is_whitespace_char)",
        to: "text.trim_matches(char::is_whitespace)",
        what: "trim by Rust's whitespace",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "text.trim_start_matches(is_whitespace_char)",
        to: "text.trim_start_matches(char::is_whitespace)",
        what: "trimStart by Rust's whitespace",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "text.trim_end_matches(is_whitespace_char)",
        to: "text.trim_end_matches(char::is_whitespace)",
        what: "trimEnd by Rust's whitespace",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "text.chars().all(is_whitespace_char)",
        to: "text.chars().all(char::is_whitespace)",
        what: "isBlank by Rust's whitespace",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "left.encode_utf16().cmp(right.encode_utf16())",
        to: "left.cmp(right)",
        what: "strings ordered by code point, not by UTF-16 unit",
    },
    // Kotlin's toInt.
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: "0x002b => {}",
        to: "0x002b => return Err(NumberFormatError),",
        what: "a plus sign refused",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: "let value = digit(unit).ok_or(NumberFormatError)?;",
        to: "let value = char::from_u32(u32::from(unit)).and_then(|c| c.to_digit(10)).ok_or(NumberFormatError)?;",
        what: "ASCII digits only",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: "let limit = if negative { i64::from(i32::MIN) } else { -i64::from(i32::MAX) };",
        to: "let limit = -i64::from(i32::MAX);",
        what: "the least Int refused",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: "        if units.peek().is_none() {\n            return Err(NumberFormatError);\n        }\n",
        to: "",
        what: "a sign alone read as zero",
    },
    // Base45.
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "const SYMBOLS: &[u8; 45] = b\"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:\";",
        to: "const SYMBOLS: &[u8; 45] = b\"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ %$*+-./:\";",
        what: "two symbols of the alphabet changed places",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "let n = usize::from(pair[0]) * 256 + usize::from(pair[1]);",
        to: "let n = usize::from(pair[1]) * 256 + usize::from(pair[0]);",
        what: "a pair's bytes in the other order",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "if digits.len() % 3 == 1 {",
        to: "if false {",
        what: "a lone last character let through",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "let [high, low] = u16::try_from(n).ok()?.to_be_bytes();",
        to: "let [high, low] = (n as u16).to_be_bytes();",
        what: "three characters above two bytes wrapped, not refused",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "out.push(u8::try_from(first + second * 45).ok()?);",
        to: "out.push((first + second * 45) as u8);",
        what: "a last two characters above one byte wrapped, not refused",
    },
    // The hand odds.
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "sum.wrapping_add(group.size)",
        to: "sum.saturating_add(group.size)",
        what: "a sum of group sizes that stops at the largest Int instead of wrapping",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: ".all(|c| c.min <= 0)",
        to: ".all(|c| c.min < 0)",
        what: "an empty hand that fails \"at least none\"",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "merged[at].max = merged[at].max.min(constraint.max);",
        to: "merged[at].max = constraint.max;",
        what: "a second constraint on a group replacing the first's most",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "merged[at].min = merged[at].min.max(constraint.min);",
        to: "merged[at].min = constraint.min;",
        what: "a second constraint on a group replacing the first's least",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: ".unwrap_or(0).max(0);",
        to: ".unwrap_or(0);",
        what: "a group of fewer than no cards kept as it is",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "if constrained_total > deck_size {",
        to: "if constrained_total >= deck_size {",
        what: "a deck that is all constrained groups refused",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "let hand = hand_size.clamp(0, deck_size);",
        to: "let hand = hand_size.max(0);",
        what: "a hand larger than the deck",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "let kk = k.min(n - k);",
        to: "let kk = k;",
        what: "the binomial's product taken the long way round, which rounds differently",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "result = result * f64::from(n - kk + i) / f64::from(i);",
        to: "result *= f64::from(n - kk + i) / f64::from(i);",
        what: "the binomial divided before it is multiplied, which rounds differently",
    },
    // The version.
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "let whole = kotlin::trim(raw);",
        to: "let whole = raw.trim();",
        what: "the tag trimmed by Rust's whitespace",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "let trimmed = trimmed.strip_prefix('V').unwrap_or(trimmed);",
        to: "let trimmed = trimmed.strip_prefix('v').unwrap_or(trimmed);",
        what: "a second small v taken, and a capital one never",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "match trimmed.find(['-', '+']) {",
        to: "match trimmed.find('-') {",
        what: "build metadata after a plus read as part of the numbers",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "part.encode_utf16().all(kotlin::is_digit);",
        to: "part.bytes().all(|b| b.is_ascii_digit());",
        what: "ASCII digits only in a version",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "Some(kotlin::to_int(part)?)",
        to: "kotlin::to_int(part).ok()",
        what: "a number too large for an Int read as a word, where Kotlin throws",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "numbers.into_iter().map_while(|number| number).collect(),",
        to: "numbers.into_iter().flatten().collect(),",
        what: "the numbers after a word still counted",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "(None, Some(_)) => Ordering::Greater,",
        to: "(None, Some(_)) => Ordering::Less,",
        what: "a release put before its own pre-release",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "(Some(mine), Some(theirs)) => kotlin::compare(mine, theirs),",
        to: "(Some(mine), Some(theirs)) => mine.cmp(theirs),",
        what: "two pre-releases ordered by code point",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "let theirs = other.numbers.get(i).copied().unwrap_or(0);",
        to: "let theirs = other.numbers.get(i).copied().unwrap_or(-1);",
        what: "a missing number less than zero, so 1.2.0 is newer than 1.2",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "Ok(candidate.compare(&current) == Ordering::Greater)",
        to: "Ok(candidate.compare(&current) != Ordering::Less)",
        what: "the same version offered as an update",
    },
    // SHA-256.
    Mutant {
        lane: "sha256",
        file: SHA256,
        from: "const DIGITS: &[u8; 16] = b\"0123456789abcdef\";",
        to: "const DIGITS: &[u8; 16] = b\"0123456789ABCDEF\";",
        what: "the digest in capitals",
    },
    Mutant {
        lane: "sha256",
        file: SHA256,
        from: "out.push(char::from(DIGITS[usize::from(byte >> 4)]));",
        to: "out.push(char::from(DIGITS[usize::from(byte & 0xf)]));",
        what: "a byte's low half written twice",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LANES;

    #[test]
    fn every_lane_names_wrong_ports_it_must_catch() {
        for lane in LANES {
            let count = MUTANTS.iter().filter(|mutant| mutant.lane == lane.name).count();
            assert!(
                count >= 2,
                "lane {} lists {count} wrong ports: a lane says what it was written to refuse",
                lane.name
            );
        }
        for mutant in MUTANTS {
            assert!(LANES.iter().any(|lane| lane.name == mutant.lane), "{}: no such lane", mutant.lane);
            assert_ne!(mutant.from, mutant.to, "{}", mutant.what);
        }
    }
}
