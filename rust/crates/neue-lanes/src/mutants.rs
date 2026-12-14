//! Wrong ports, each of which its lane must catch.
//!
//! [`crate::controls`] changes Kotlin's answers and requires the comparison to notice. That proves the comparison
//! works; it does not prove a lane asks enough. A lane with no case on U+001C would pass a port that trims with
//! Rust's whitespace. So each lane lists the wrong ports it was written to refuse, each as one replacement in the
//! ported code, and `cargo xtask mutants` builds each one and requires the lane to fail.
//!
//! A lane's author adds its mutants with it: the mistakes a careful port could make and Kotlin's answers would not
//! forgive. One that survives is a missing case in the Kotlin exporter, not a mutant to delete.
//!
//! A case is held by the wrong ports that fail on it. Take the case out and the wrong port survives, which fails the
//! build, so a lane cannot be thinned to its floor without this list saying which mistake is let back in. A case no
//! wrong port hangs on is held by its count alone.

/// One wrong port: a piece of the ported code, and what it is changed to.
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
        from: "pub const ALPHABET: &str = \"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:\";",
        to: "pub const ALPHABET: &str = \"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ %$*+-./:\";",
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
    // Wrong ports that every case once passed. An attack on the lanes as they first stood wrote 166 more wrong
    // ports, and 45 of them passed. These are the mistakes among those that fit one replacement, each with a case in
    // `ParityLanes.kt` that now tells it from Kotlin.
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "    u16::try_from(u32::from(c)).is_ok_and(is_whitespace)",
        to: "    is_whitespace(c as u16)",
        what: "a character cut to sixteen bits before it is asked whether it is a space: U+12000 trims as U+2000",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "    u16::try_from(u32::from(c)).is_ok_and(is_whitespace)",
        to: concat!(
            "    matches!(\n",
            "        c,\n",
            "        '\\t'..='\\r'\n",
            "            | '\\u{1c}'..=' '\n",
            "            | '\\u{a0}'\n",
            "            | '\\u{1680}'\n",
            "            | '\\u{2000}'..='\\u{2009}'\n",
            "            | '\\u{2028}'\n",
            "            | '\\u{2029}'\n",
            "            | '\\u{202f}'\n",
            "            | '\\u{205f}'\n",
            "            | '\\u{3000}'\n",
            "    )",
        ),
        what: "whitespace in text from a list of its own, one short at the hair space U+200A",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "    left.encode_utf16().cmp(right.encode_utf16())",
        to: concat!(
            "    let first = |c: char| c.encode_utf16(&mut [0; 2])[0];\n",
            "    left.chars().map(first).cmp(right.chars().map(first))",
        ),
        what: "order by each character's first UTF-16 unit alone: two emoji of one block are equal",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "    left.encode_utf16().cmp(right.encode_utf16())",
        to: concat!(
            "    if left.len() == right.len() {\n",
            "        return left.cmp(right);\n",
            "    }\n",
            "    left.encode_utf16().cmp(right.encode_utf16())",
        ),
        what: "a fast path: texts of one length in bytes ordered as bytes",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: concat!(
            "    let limit = if negative { i64::from(i32::MIN) } else { -i64::from(i32::MAX) };\n",
            "    let mut result: i64 = 0;\n",
            "    for unit in units {\n",
            "        let value = digit(unit).ok_or(NumberFormatError)?;\n",
            "        result = result * 10 - i64::from(value);\n",
            "        if result < limit {\n",
            "            return Err(NumberFormatError);\n",
            "        }\n",
            "    }\n",
            "    i32::try_from(if negative { result } else { -result })",
        ),
        to: concat!(
            "    let mut result: i64 = 0;\n",
            "    for unit in units {\n",
            "        let value = digit(unit).ok_or(NumberFormatError)?;\n",
            "        result = result.wrapping_mul(10).wrapping_sub(i64::from(value));\n",
            "    }\n",
            "    i32::try_from(if negative { result } else { result.wrapping_neg() })",
        ),
        what: "the number summed in a wrapping i64 and checked once at the end: 2^64 + 1 reads as 1",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: concat!(
            "    if first < u16::from(b'0') {\n",
            "        match first {\n",
            "            0x002d => negative = true,\n",
        ),
        to: concat!(
            "    if first < u16::from(b'0') || first == 0x2212 {\n",
            "        match first {\n",
            "            0x002d | 0x2212 => negative = true,\n",
        ),
        what: "the minus sign U+2212 taken as a minus",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: concat!(
            "    if first < u16::from(b'0') {\n",
            "        match first {\n",
            "            0x002d => negative = true,\n",
            "            0x002b => {}\n",
        ),
        to: concat!(
            "    if first < u16::from(b'0') || first == 0xff0d || first == 0xff0b {\n",
            "        match first {\n",
            "            0x002d | 0xff0d => negative = true,\n",
            "            0x002b | 0xff0b => {}\n",
        ),
        what: "the fullwidth plus and minus taken as signs, as the fullwidth digits are digits",
    },
    Mutant {
        lane: "kotlin-int-parse",
        file: KOTLIN,
        from: "    let mut units = text.encode_utf16().peekable();",
        to: "    let mut units = text.chars().map(|c| c as u16).peekable();",
        what: "a digit read from a character cut to sixteen bits: U+10037 reads as 7",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "text.bytes().map(value).collect::<Option<_>>()?",
        to: "text.chars().map(|c| value(c as u8)).collect::<Option<_>>()?",
        what: "each character cut to a byte before it is looked up: U+0142 reads as B",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: "let digits: Vec<u32> = text.bytes()",
        to: "let digits: Vec<u32> = text.trim_matches(['\\t', '\\n', '\\r']).bytes()",
        what: "tabs and line ends round the text let through",
    },
    Mutant {
        lane: "base45",
        file: BASE45,
        from: concat!(
            "    let mut out = Vec::with_capacity(digits.len() / 3 * 2 + usize::from(digits.len() % 3 == 2));\n",
            "    let mut threes = digits.chunks_exact(3);\n",
            "    for three in &mut threes {\n",
            "        let n = three[0] + three[1] * 45 + three[2] * 2025;\n",
            "        let [high, low] = u16::try_from(n).ok()?.to_be_bytes();\n",
            "        out.push(high);\n",
            "        out.push(low);\n",
            "    }\n",
            "    if let [first, second] = threes.remainder() {\n",
            "        out.push(u8::try_from(first + second * 45).ok()?);\n",
            "    }\n",
            "    Some(out)\n",
        ),
        to: concat!(
            "    thread_local! {\n",
            "        static OUT: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };\n",
            "    }\n",
            "    OUT.with(|kept| {\n",
            "        let mut out = kept.borrow_mut();\n",
            "        let mut threes = digits.chunks_exact(3);\n",
            "        for three in &mut threes {\n",
            "            let n = three[0] + three[1] * 45 + three[2] * 2025;\n",
            "            let [high, low] = u16::try_from(n).ok()?.to_be_bytes();\n",
            "            out.push(high);\n",
            "            out.push(low);\n",
            "        }\n",
            "        if let [first, second] = threes.remainder() {\n",
            "            out.push(u8::try_from(first + second * 45).ok()?);\n",
            "        }\n",
            "        Some(std::mem::take(&mut *out))\n",
            "    })\n",
        ),
        what: "decode's bytes gathered in a buffer kept between calls, which a refused text leaves half filled",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: concat!(
            "        for part in kotlin::split(numeric, '.') {\n",
            "            let digits = !part.is_empty() && part.encode_utf16().all(kotlin::is_digit);\n",
            "            numbers.push(if digits { Some(kotlin::to_int(part)?) } else { None });\n",
            "        }\n",
        ),
        to: concat!(
            "        for part in kotlin::split(numeric, '.') {\n",
            "            let digits = !part.is_empty() && part.encode_utf16().all(kotlin::is_digit);\n",
            "            if !digits && numbers.is_empty() {\n",
            "                return Ok(Self::unknown());\n",
            "            }\n",
            "            numbers.push(if digits { Some(kotlin::to_int(part)?) } else { None });\n",
            "        }\n",
        ),
        what: "unknown as soon as the first segment is no number, before a later segment too large for an Int is read",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: concat!(
            "        let current = Self::parse(current)?;\n",
            "        let candidate = Self::parse(candidate)?;\n",
            "        if current.is_unknown() || candidate.is_unknown() {\n",
            "            return Ok(false);\n",
            "        }\n",
        ),
        to: concat!(
            "        let current = Self::parse(current)?;\n",
            "        if current.is_unknown() {\n",
            "            return Ok(false);\n",
            "        }\n",
            "        let candidate = Self::parse(candidate)?;\n",
            "        if candidate.is_unknown() {\n",
            "            return Ok(false);\n",
            "        }\n",
        ),
        what: "isNewer answers false for an unknown current version before it reads the candidate",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "            (Some(mine), Some(theirs)) => kotlin::compare(mine, theirs),\n",
        to: concat!(
            "            (Some(mine), Some(theirs)) => {\n",
            "                let identifiers = |text: &str| -> Vec<(bool, i32, String)> {\n",
            "                    text.split('.')\n",
            "                        .map(|part| match kotlin::to_int_or_null(part) {\n",
            "                            Some(number) => (false, number, String::new()),\n",
            "                            None => (true, 0, part.to_string()),\n",
            "                        })\n",
            "                        .collect()\n",
            "                };\n",
            "                identifiers(mine).cmp(&identifiers(theirs))\n",
            "            }\n",
        ),
        what: "two pre-releases in semver's order: numbers by value, so beta.2 before beta.10",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "match trimmed.find(['-', '+']) {",
        to: "match trimmed.chars().position(|c| c == '-' || c == '+') {",
        what: "the pre-release cut at a character index used as a byte index",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "part.encode_utf16().all(kotlin::is_digit);",
        to: "part.chars().all(char::is_numeric);",
        what: "a segment counted as a number when Rust calls its characters numeric: superscripts and Roman numerals",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "part.encode_utf16().all(kotlin::is_digit);",
        to: "part.chars().all(|c| kotlin::is_digit(c as u16));",
        what: "a segment's digits asked of each character cut to sixteen bits",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "if current.is_unknown() || candidate.is_unknown() {",
        to: "if current.is_unknown() {",
        what: "isNewer does not ask whether the candidate is unknown: the development build is offered an unreadable tag",
    },
    Mutant {
        lane: "app-version",
        file: VERSION,
        from: "        let current = Self::parse(current)?;\n",
        to: concat!(
            "        if current == candidate {\n",
            "            return Ok(false);\n",
            "        }\n",
            "        let current = Self::parse(current)?;\n",
        ),
        what: "isNewer answers false for the same text twice before it reads either",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "    if deck_size <= 0 {",
        to: "    if deck_size < 0 {",
        what: "an empty deck let through: only a deck of less than none is refused",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: concat!(
            "    if deck_size <= 0 {\n",
            "        return 0.0;\n",
            "    }\n",
            "    // `coerceIn(0, deckSize)`.\n",
            "    let hand = hand_size.clamp(0, deck_size);\n",
            "    if hand == 0 {\n",
            "        return if query.constraints.iter().all(|c| c.min <= 0) { 1.0 } else { 0.0 };\n",
            "    }\n",
        ),
        to: concat!(
            "    if hand_size <= 0 {\n",
            "        return if query.constraints.iter().all(|c| c.min <= 0) { 1.0 } else { 0.0 };\n",
            "    }\n",
            "    if deck_size <= 0 {\n",
            "        return 0.0;\n",
            "    }\n",
            "    // `coerceIn(0, deckSize)`.\n",
            "    let hand = hand_size.min(deck_size);\n",
        ),
        what: "the empty hand answered before the empty deck",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "    if hand == 0 {",
        to: "    if hand_size == 0 {",
        what: "the empty hand's answer only for a hand of exactly none",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: concat!(
            "    if hand == 0 {\n",
            "        return if query.constraints.iter().all(|c| c.min <= 0) { 1.0 } else { 0.0 };\n",
            "    }\n",
        ),
        to: "",
        what: "no answer of its own for the empty hand: it goes through the sum",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: concat!(
            "    let mut keys: Vec<&str> = Vec::new();\n",
            "    let mut merged: Vec<Merged> = Vec::new();\n",
            "    for constraint in &query.constraints {\n",
            "        if let Some(at) = keys.iter().position(|key| *key == constraint.group_key) {\n",
            "            merged[at].min = merged[at].min.max(constraint.min);\n",
            "            merged[at].max = merged[at].max.min(constraint.max);\n",
            "        } else {\n",
            "            keys.push(&constraint.group_key);\n",
            "            let size = group_sizes.get(&constraint.group_key).copied().unwrap_or(0).max(0);\n",
            "            merged.push(Merged { min: constraint.min, max: constraint.max, size });\n",
            "        }\n",
            "    }\n",
        ),
        to: concat!(
            "    let mut by_key: BTreeMap<&str, Merged> = BTreeMap::new();\n",
            "    for constraint in &query.constraints {\n",
            "        if let Some(group) = by_key.get_mut(constraint.group_key.as_str()) {\n",
            "            group.min = group.min.max(constraint.min);\n",
            "            group.max = group.max.min(constraint.max);\n",
            "        } else {\n",
            "            let size = group_sizes.get(&constraint.group_key).copied().unwrap_or(0).max(0);\n",
            "            by_key.insert(&constraint.group_key, Merged { min: constraint.min, max: constraint.max, size });\n",
            "        }\n",
            "    }\n",
            "    let mut merged: Vec<Merged> = by_key.into_values().collect();\n",
        ),
        what: "the groups visited in the order of their keys, not in the order they were first named",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: concat!("    for group in &mut merged {\n", "        group.min = group.min.max(0);\n", "    }\n",),
        to: concat!(
            "    merged.reverse();\n",
            "    for group in &mut merged {\n",
            "        group.min = group.min.max(0);\n",
            "    }\n",
        ),
        what: "the groups visited last named first",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "    for k in group.min..=high {",
        to: "    for k in (group.min..=high).rev() {",
        what: "each group's copies counted downward",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "        *favourable += product * binomial(rest, from_rest);",
        to: "        *favourable = product.mul_add(binomial(rest, from_rest), *favourable);",
        what: "the sum with a fused multiply-add",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "    (favourable / denominator).clamp(0.0, 1.0)",
        to: "    (favourable / denominator).max(0.0).min(1.0)",
        what: "coerceIn as max then min, which turns not-a-number into 0",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "deck_size.wrapping_sub(constrained_total)",
        to: "deck_size.saturating_sub(constrained_total)",
        what: "the rest of the deck by a subtraction that saturates where Kotlin's wraps",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "deck_size.wrapping_sub(constrained_total)",
        to: "deck_size - constrained_total",
        what: "the rest of the deck by a plain subtraction: a panic where Kotlin wraps",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: concat!("        if from_rest < 0 || from_rest > rest {\n", "            return;\n", "        }\n",),
        to: "",
        what: "no guard on the cards drawn from the rest: an infinite product times zero is not-a-number",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "keys.iter().position(|key| *key == constraint.group_key)",
        to: "keys.iter().position(|key| key.eq_ignore_ascii_case(&constraint.group_key))",
        what: "group keys matched ignoring case when constraints are merged",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: concat!(
            "    let kk = k.min(n - k);\n",
            "    let mut result = 1.0;\n",
            "    for i in 1..=kk {\n",
            "        result = result * f64::from(n - kk + i) / f64::from(i);\n",
            "    }\n",
            "    result\n",
        ),
        to: concat!(
            "    let kk = k.min(n - k);\n",
            "    // Rows of Pascal's triangle are asked for again and again.\n",
            "    thread_local! {\n",
            "        static MEMO: std::cell::RefCell<std::collections::HashMap<(u16, u16), f64>> = std::cell::RefCell::default();\n",
            "    }\n",
            "    let key = (n as u16, kk as u16);\n",
            "    if let Some(known) = MEMO.with(|memo| memo.borrow().get(&key).copied()) {\n",
            "        return known;\n",
            "    }\n",
            "    let mut result = 1.0;\n",
            "    for i in 1..=kk {\n",
            "        result = result * f64::from(n - kk + i) / f64::from(i);\n",
            "    }\n",
            "    MEMO.with(|memo| memo.borrow_mut().insert(key, result));\n",
            "    result\n",
        ),
        what: "binomials remembered under a sixteen-bit key: C(65541, 2) answers as C(5, 2) once that was asked",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "        if let Some(at) = keys.iter().position(|key| *key == constraint.group_key) {",
        to: "        if let Some(at) = keys.len().checked_sub(1).filter(|last| keys[*last] == constraint.group_key) {",
        what: "constraints on one group merged only when they follow one another",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: ".all(|c| c.min <= 0)",
        to: ".all(|c| c.min == 0)",
        what: "the empty hand meets a constraint only when its least is exactly none",
    },
    Mutant {
        lane: "hand-odds",
        file: HAND,
        from: "    if hand == 0 {\n",
        to: concat!(
            "    if query.constraints.is_empty() {\n",
            "        return 1.0;\n",
            "    }\n",
            "    if hand == 0 {\n",
        ),
        what: "a question with no constraints answered 1 at once, where Kotlin's division is not-a-number",
    },
    Mutant {
        lane: "sha256",
        file: SHA256,
        from: "    hex(text.as_bytes())",
        to: "    hex(text.strip_prefix('\\u{feff}').unwrap_or(text).as_bytes())",
        what: "a byte order mark at the start of the text left out",
    },
    Mutant {
        lane: "sha256",
        file: SHA256,
        from: "    let digest = Sha256::digest(bytes);",
        to: "    let digest = Sha256::digest(&bytes[..bytes.len().min(1 << 20)]);",
        what: "only the first mebibyte hashed",
    },
    Mutant {
        lane: "kotlin-strings",
        file: KOTLIN,
        from: "    text.split(delimiter)",
        to: "    text.split_terminator(delimiter)",
        what: "a last empty part dropped, as split_terminator drops it",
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
