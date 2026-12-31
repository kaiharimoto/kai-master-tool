//! R3's wrong ports of the builder's card search and filters: the query, the text, the effect kinds, the filter, the
//! index and the likeness, and the fuzzy half of `TextMatching`.

use super::Mutant;

const MATCHING: &str = "crates/neue-core/src/search/text_matching.rs";
const QUERY: &str = "crates/neue-core/src/search/search_query.rs";
const EFFECTS: &str = "crates/neue-core/src/search/effect_matching.rs";
const KINDS: &str = "crates/neue-core/src/search/effect_kinds.rs";
const FILTER: &str = "crates/neue-core/src/search/card_filter.rs";
const INDEX: &str = "crates/neue-core/src/search/card_index.rs";
const LIKENESS: &str = "crates/neue-core/src/search/card_likeness.rs";

/// The search's wrong ports, lane by lane.
pub const MUTANTS: &[Mutant] = &[
    // text-matching: the bounded distance and the score.
    Mutant {
        lane: "text-matching",
        file: MATCHING,
        from: "if length >= 8 { 2 }",
        to: "if length > 8 { 2 }",
        what: "a query of eight units given a typo budget of one, not two",
    },
    Mutant {
        lane: "text-matching",
        file: MATCHING,
        from: "let to = b_len.min(i.wrapping_add(max));",
        to: "let to = b_len.min(i.saturating_add(max));",
        what: "the band's end computed without an Int's wrap, so a bound near Int.MAX_VALUE never throws",
    },
    Mutant {
        lane: "text-matching",
        file: MATCHING,
        from: "if int(word.len()) + allowance < int(query.len()) {",
        to: "if int(word.len()) + allowance <= int(query.len()) {",
        what: "a word just long enough for the typo budget skipped",
    },
    // search-query: the scope, the trim and the order of the words.
    Mutant {
        lane: "search-query",
        file: QUERY,
        from: "kotlin::equals_ignore_case(head, prefix).then(",
        to: "(head == prefix).then(",
        what: "a scope prefix matched case-sensitively: TEXT: is no scope",
    },
    Mutant {
        lane: "search-query",
        file: QUERY,
        from: "let mut rest = kotlin::trim_start(raw);",
        to: "let mut rest = raw.trim_start();",
        what: "the query trimmed by Rust's white space: U+001C kept and U+0085 taken",
    },
    Mutant {
        lane: "search-query",
        file: QUERY,
        from: "words.sort_by_key(|word| Reverse(kotlin::length(word)));",
        to: "words.sort_by_key(|word| Reverse(word.len()));",
        what: "the words ordered by their length in bytes, not UTF-16 units",
    },
    Mutant {
        lane: "search-query",
        file: QUERY,
        from: "rest.encode_utf16().last().is_some_and(kotlin::is_letter_or_digit)",
        to: "rest.chars().last().is_some_and(char::is_alphanumeric)",
        what: "the last word left open after a superscript or a letter past U+FFFF, which Kotlin reads as a break",
    },
    // effect-matching: the length and the words.
    Mutant {
        lane: "effect-matching",
        file: EFFECTS,
        from: "kotlin::length(&query.normalized) < MIN_LENGTH",
        to: "query.normalized.len() < MIN_LENGTH",
        what: "the query's least length counted in bytes",
    },
    Mutant {
        lane: "effect-matching",
        file: EFFECTS,
        from: "    unit(c).is_some_and(kotlin::is_letter_or_digit)\n",
        to: "    c.is_alphanumeric()\n",
        what: "a word read by Rust's letters: a superscript or a letter past U+FFFF joins a word",
    },
    Mutant {
        lane: "effect-matching",
        file: EFFECTS,
        from: "contains_run(text, &query.normalized, query.partial.is_some())",
        to: "contains_run(text, &query.normalized, false)",
        what: "the whole query's last word never a prefix, though it is still being typed",
    },
    // effect-kinds: java.util.regex's word boundary, and what is removed before a word is looked for.
    Mutant {
        lane: "effect-kinds",
        file: KINDS,
        from: "let right = s.get(at).is_some_and(|c| ascii_word(*c) || (mark(*c) && based(s, at)));",
        to: "let right = s.get(at).is_some_and(|c| ascii_word(*c));",
        what: "the word boundary blind to a mark on the letter before it",
    },
    Mutant {
        lane: "effect-kinds",
        file: KINDS,
        from: "(mark(*c) && u16::try_from(u32::from(*c)).is_ok() && based(s, at - 1))",
        to: "(mark(*c) && based(s, at - 1))",
        what: "a mark past U+FFFF read whole before the boundary, which the JDK meets as half a pair",
    },
    Mutant {
        lane: "effect-kinds",
        file: KINDS,
        from: "    c.is_ascii_alphanumeric() || c == '_'\n",
        to: "    c.is_alphanumeric() || c == '_'\n",
        what: "the word boundary read with Unicode's letters, not JDK 19's ASCII",
    },
    Mutant {
        lane: "effect-kinds",
        file: KINDS,
        from: "lit(s, at, \"cannot be\")",
        to: "lit(s, at, \"cannot\")",
        what: "\"cannot be Special Summoned\" read as a card that Special Summons",
    },
    Mutant {
        lane: "effect-kinds",
        file: KINDS,
        from: "        if at - from == most {\n",
        to: "        if s[from..at].iter().map(|c| c.len_utf16()).sum::<usize>() >= most {\n",
        what: "a run of [^.] counted in UTF-16 units, not code points",
    },
    Mutant {
        lane: "effect-kinds",
        file: KINDS,
        from: "        let text = kotlin::lowercase(&card.description);\n",
        to: "        let text: String = card.description.chars().map(|c| char::from_u32(kotlin::lowercase_code_point(u32::from(c))).unwrap_or(c)).collect();\n",
        what: "the text lowered a character at a time, so a dotted capital I is one code point, not two",
    },
    // card-filter: frames, abilities, and what clearing keeps.
    Mutant {
        lane: "card-filter",
        file: FILTER,
        from: "let frame = kotlin::lowercase(&card.frame_type);",
        to: "let frame: String = card.frame_type.encode_utf16().map(kotlin::lowercase_char).map(|u| char::from_u32(u32::from(u)).unwrap_or(' ')).collect();",
        what: "the frame lowered a unit at a time, so a dotted capital I lowers to i alone",
    },
    Mutant {
        lane: "card-filter",
        file: FILTER,
        from: "kotlin::equals_ignore_case(word, self.label())",
        to: "word.eq_ignore_ascii_case(self.label())",
        what: "an ability matched ignoring ASCII case only: a long s or a dotless i is no letter of it",
    },
    Mutant {
        lane: "card-filter",
        file: FILTER,
        from: "            only_ids: self.only_ids.clone(),\n",
        to: "            only_ids: None,\n",
        what: "clearing the filter forgets the list of cards it was kept to",
    },
    Mutant {
        lane: "card-filter",
        file: FILTER,
        from: "Self::Name => cards.sort_by(|a, b| kotlin::compare(&a.name, &b.name)),",
        to: "Self::Name => cards.sort_by(|a, b| a.name.cmp(&b.name)),",
        what: "names ordered by code point, not UTF-16 unit",
    },
    Mutant {
        lane: "card-filter",
        file: FILTER,
        from: "!self.properties.is_empty() && card.category() != CardCategory::Monster && race_in(&self.properties)",
        to: "!self.properties.is_empty() && race_in(&self.properties)",
        what: "a property let through a monster whose type has the same word",
    },
    Mutant {
        lane: "card-filter",
        file: FILTER,
        from: "!self.races.is_empty() && card.category() == CardCategory::Monster && race_in(&self.races);",
        to: "!self.races.is_empty() && race_in(&self.races);",
        what: "a monster's type let through a Spell whose property has the same word",
    },
    // card-index: ranking ties, the question asked while searching, and names.
    Mutant {
        lane: "card-index",
        file: INDEX,
        from: ".then_with(|| kotlin::length(&a.card.name).cmp(&kotlin::length(&b.card.name)))",
        to: ".then_with(|| a.card.name.len().cmp(&b.card.name.len()))",
        what: "a tie broken by the name's length in bytes, not UTF-16 units",
    },
    Mutant {
        lane: "card-index",
        file: INDEX,
        from: "if at % 256 == 0 && cancelled() {",
        to: "if at % 256 == 255 && cancelled() {",
        what: "a search nobody waits for asked after each 256 cards, not before the first",
    },
    Mutant {
        lane: "card-index",
        file: INDEX,
        from: "by_normalized_name.entry(key.clone()).or_insert(at);",
        to: "by_normalized_name.insert(key.clone(), at);",
        what: "a name given to the last card that has it, not the first",
    },
    Mutant {
        lane: "card-index",
        file: INDEX,
        from: "ranked.iter().enumerate().map(|(place, id)| (*id, place)).collect()",
        to: "ranked.iter().enumerate().rev().map(|(place, id)| (*id, place)).collect()",
        what: "a card ranked twice placed by its first place, where Kotlin's associate keeps the last",
    },
    // card-likeness: the Int arithmetic, the hash and the order.
    Mutant {
        lane: "card-likeness",
        file: LIKENESS,
        from: "x.wrapping_sub(y).wrapping_abs() <= 1",
        to: "x.abs_diff(y) <= 1",
        what: "two Levels' distance without an Int's wrap: the least Int is then far from zero",
    },
    Mutant {
        lane: "card-likeness",
        file: LIKENESS,
        from: "wrapping_add(i64::from(hash_code(word)))",
        to: "wrapping_add(i64::from(hash_code(word).cast_unsigned()))",
        what: "a word's hash widened to a Long without its sign",
    },
    Mutant {
        lane: "card-likeness",
        file: LIKENESS,
        from: "    likes.sort_by(|a, b| b.score.total_cmp(&a.score));\n",
        to: "    likes.sort_by(|a, b| a.score.total_cmp(&b.score));\n    likes.reverse();\n",
        what: "the most alike first by sorting up and turning round, which turns ties round too",
    },
    Mutant {
        lane: "card-likeness",
        file: LIKENESS,
        from: "text.split('\"').skip(1).step_by(2)",
        to: "text.split('\"')",
        what: "an archetype met in what a text does not say in quotation marks",
    },
    Mutant {
        lane: "card-likeness",
        file: LIKENESS,
        from: ".filter(|a| !kotlin::is_blank(a))",
        to: ".filter(|a| !a.is_empty())",
        what: "an archetype of spaces kept, where Kotlin's isNotBlank drops it",
    },
    Mutant {
        lane: "card-likeness",
        file: LIKENESS,
        from: "form: kotlin::lowercase(if monster { &card.frame_type } else { card.race.as_deref().unwrap_or_default() }),",
        to: "form: (if monster { card.frame_type.as_str() } else { card.race.as_deref().unwrap_or_default() }).to_lowercase(),",
        what: "the form lowered by Rust's newer Unicode, which lowers a letter JDK 21 does not know",
    },
];
