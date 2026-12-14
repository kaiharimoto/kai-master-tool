# What the port has to reproduce

> **An unchecked draft.** Written on 14 December 2026 from R0's research notes; the second reading against the
> code was stopped before it ran. Check a claim against the code before relying on it ([R0.md](R0.md)).

The Kotlin app is the behavioural reference for the Rust rewrite (`docs/perf/RUST-PLAN.md`). What Kotlin answers on an
input is what the port answers on it. This is what that means for `app/core`: the Kotlin and JVM rules that Rust's own
methods do not follow, and each surface of `:core` with the rules a careful porter would still get wrong.

To port one function:

1. Find its surface in the table under "The surfaces, in port order" and read its entry.
2. Read the rules the entry names under "Kotlin's rules that are not Rust's".
3. Write its lane in the same commit as the port. `fixtures/README.md` says how fixtures are written, and "The lanes"
   says which exist.

What the app stores is in `docs/rust/STORED.md`: the database, the settings documents, every `Json { }` configuration,
what a JSON value does, `OldDataTest` and backups. It is named here where a reader should go there, and not repeated.

## How to read this

`core/` is short for `app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/`. A test is named by its class and
is in `app/core/src/commonTest/` under the same package, unless it says `jvmTest`. Line numbers are those of commit
`cb9e139e` (14 December 2026). A character that does not show is written as an escape: `"﻿"`, U+00A0.

Four words say where an answer comes from.

- **Fixture.** The answer is a case in `fixtures/parity/`, written by Kotlin and compared with the port in CI.
- **Run.** The compiled `:core` classes answered on 2026-12-14, on OpenJDK 21.0.13.1 (an Ubuntu build) with the Kotlin
  standard library 2.4.10 and `kotlinx-serialization-json` 1.11.0. A run is evidence for a trap. It is not a fixture:
  the lane that holds the surface records the answer again on CI's JDK.
- **Rust run.** Rust's own method answered on 2026-12-14: one file, no crates, built by `rustc` 1.97.0, the compiler
  `rust/rust-toolchain.toml` pins.
- **Read.** The file and declaration named say so.

The reference runtime:

| What | Version | Pinned in |
| --- | --- | --- |
| JDK | 21, whose character tables are Unicode 15.0 | `jdk` in `app/gradle/libs.versions.toml`, `jvmToolchain` in `app/core/build.gradle.kts`, Temurin 21 in the `kotlin` job of `.github/workflows/rust.yml` |
| Kotlin | 2.4.10 | `kotlinVersion` in `app/settings.gradle.kts` |
| `kotlinx-serialization-json` | 1.11.0 | `serialization` in `app/gradle/libs.versions.toml` |
| Rust | 1.97.0, whose `char` tables are Unicode 17.0.0 | `rust/rust-toolchain.toml`. `char::UNICODE_VERSION` (rust run) |

The two Unicode versions differ, so a Rust method can answer differently from Kotlin on a character assigned after
Unicode 15.0 even where the two rules are the same. The JDK's version is said in the header of
`rust/crates/neue-core/src/kotlin.rs` and shown by a run: `Character.isDefined` is true for U+0CF3, U+1F6DC and U+1E030
(assigned in 15.0) and false for U+2FFC and U+31EF (15.1) and for U+1C89 and U+A7CB (16.0). Android answers from its own
ICU, which can differ from the JVM on characters newer than the device. The port follows the JVM and has one table
everywhere.

## Kotlin's rules that are not Rust's

Ported code calls `neue_core::kotlin` (`rust/crates/neue-core/src/kotlin.rs`) and never the std method of the same
name. `rust/clippy.toml` refuses five std methods: `str::trim`, `str::trim_start`, `str::trim_end`,
`char::is_whitespace` and `char::is_numeric`. `neue-core` also denies every `as` cast (`#![deny(clippy::as_conversions)]`
in `rust/crates/neue-core/src/lib.rs`). Nothing else in this table is refused by a lint. A reviewer has to know it.

"Lines" counts the lines of `core/` that use the Kotlin method, which says how soon a port meets the rule.

| Rule | Kotlin on the reference runtime | Input that Rust's own method answers differently | The port calls | Lane | Lines |
| --- | --- | --- | --- | --- | --- |
| Length, index, `take`, `substring` | UTF-16 units | U+1F0CF: 2 units, 1 `char`, 4 bytes | `kotlin::length`. No `take` or `substring` yet | `kotlin-strings` | 581 with `.length` |
| String order | unit by unit | `""` against U+10000 | `kotlin::compare` | `kotlin-strings` | 134 that sort by a key |
| Whitespace, `trim`, `isBlank` | 28 units | U+001C to U+001F, U+0085 | `kotlin::trim`, `trim_start`, `trim_end`, `is_blank`, `is_whitespace`, `is_whitespace_char` | `kotlin-chars`, `kotlin-strings` | 896 that trim |
| `isDigit` | 370 units | U+00B2, U+FF11 | `kotlin::is_digit`, `kotlin::digit` | `kotlin-chars` | 31 |
| `toInt`, `toIntOrNull` | those digits, one ASCII sign | `"１２"` is 12 | `kotlin::to_int`, `kotlin::to_int_or_null` | `kotlin-int-parse` | 110 with `toIntOrNull` |
| `toDoubleOrNull` | Java's grammar after Java's trim | `" 5 "`, `"5f"`, `"0x1p3"`, `"inf"` | not written | none | 25 |
| `isLetter`, `isLetterOrDigit` | 48,965 and 49,335 units | U+00B2, U+0345, every character past U+FFFF | not written | none | 94 |
| `lowercaseChar`, `lowercase()`, `ignoreCase` | three different rules | U+0130, U+017F | not written | none | 9, 505 and 201 |
| `round`, `roundToInt` | ties to even, and half up | 2.5, −0.5, not-a-number | `f64::round_ties_even` for `round`. `roundToInt` not written | none | 46 and 101 |
| `Int` arithmetic | wraps | a product past 2^31 | `wrapping_add`, `wrapping_sub`, `wrapping_mul`, `rem_euclid` | `hand-odds` | everywhere |
| Maps, sets, sorts | insertion order, stable sorts | any map that is iterated | a container that keeps the order | `hand-odds` | everywhere |
| `Double.toString` | Java's notation | 100.0, 1e21 | not written | none | every `"$double"` |
| `String.hashCode` | 31 times the hash plus the unit, wrapping | any text | not written | none | 7 |
| Text to UTF-8 | half a surrogate pair becomes `?` | `"a\uD83Cb"` | decided where UTF-16 is read | `sha256` (a note) | 47 |
| UTF-8 to text | one U+FFFD for an encoded surrogate | the bytes `ED A0 80` | not written | none | 30 |
| Lines | `split('\n')`, `lines()` and `lineSequence()` differ | `"a\rb"` | `kotlin::split`. No `lines` yet | `kotlin-strings` (`split`) | 93 |
| Regular expressions | ASCII classes, Unicode-aware `IGNORE_CASE` | U+212A against `k` | no engine chosen | none | 426 |
| Exceptions | thrown | a number too large for an `Int` | a `Result`, never a panic | every lane | |

### Length, index and cutting

A Kotlin `String` is UTF-16. `length`, an index, `take`, `drop`, `substring` and `indexOf` count 16-bit units. A
character past U+FFFF is two units.

- **Count with `kotlin::length`,** never `str::len` (bytes) or `chars().count()` (characters). Fixture: `kotlin-strings`
  records `length` for 131 texts. Rust run: U+1F0CF is 4 bytes, 2 units and 1 `char`.
- **`kotlin.rs` has no `take` and no `substring` yet.** The first port that cuts text adds one with cases in
  `kotlin-strings`. `YdkCodec.parse` cuts with `line.take(60)` (`core/ydk/YdkCodec.kt:108`) and `GuideReview.hash`
  prefixes each part with its `length` (`core/ai/report/book/GuideReview.kt:41`).
- **A cut can leave half a pair.** Run: a line of 59 `x` and one character past U+FFFF gives a warning that ends in a
  lone high surrogate. A Rust `String` cannot hold one. The port says what it does there, and no fixture can carry the
  text: `ParityJson.quote` refuses an unpaired surrogate, so a lane records UTF-16 units as numbers instead.
- **Never cut a `char` to 16 bits.** `c as u16` compiles and answers for another character: U+12000 becomes U+2000, a
  space. `neue-core` refuses `as`, and the wrong ports in `rust/crates/neue-lanes/src/mutants.rs` include four of this
  kind.

### Order

`String.compareTo` compares unit by unit. Code point order, which is what `str`'s `Ord` gives, differs for a character
from U+E000 to U+FFFF against one past U+FFFF: UTF-16 puts the second first, because its first unit is a surrogate
below U+E000.

- **Compare with `kotlin::compare`,** never `<`, `cmp` or `sort` on a `str`. Fixture: `kotlin-strings` holds 30
  `compare` cases, and `app-version` holds `isNewer("1.0-𐀀", "1.0-")` as true. Rust run:
  `"\u{E000}".cmp("\u{1F0CF}")` is `Less`.
- **`compareTo` returns a difference, not −1, 0 or 1.** Run: the pre-release `Z` against `a` is −7. The lanes record
  the sign and `kotlin::compare` returns an `Ordering`.
- **Sorting by a string key uses this order.** `CardSort.NAME` (`cards.sortedBy { it.name }`), `DeckGroups.ordered`,
  `GenesysRules.check` and `CardSetReleases.latest` all do, and `Legality.release` compares ISO dates as text
  (`date > asOf`).

### Whitespace and trimming

`Char.isWhitespace` is true for 28 units: U+0009 to U+000D, U+001C to U+0020, U+00A0, U+1680, U+2000 to U+200A, U+2028,
U+2029, U+202F, U+205F and U+3000 (fixture: `kotlin-chars`, `isWhitespace`). `trim`, `trimStart`, `trimEnd` and
`isBlank` use that set.

- **Rust's set differs on five characters.** `char::is_whitespace` says no to U+001C, U+001D, U+001E and U+001F and yes
  to U+0085 (rust run against the fixture's table). So `str::trim` keeps `"\u{1C}3\u{1C}"` whole, where Kotlin's `trim`
  gives `3`, and strips U+0085, which Kotlin keeps. Fixture: `AppVersion.parse("\u001C1.0")` reads `[1, 0]` and
  `AppVersion.parse("\u00851.0")` is unknown.
- **Neither side trims U+FEFF, U+200B or U+180E.** A byte order mark is removed only where the code removes it by
  name.
- **`trim(chars)` and `trimEnd(chars)` strip only the characters named.** `DeckQr.read` uses
  `trimEnd('\n', '\r')` because a space is a Base45 digit (`core/ydk/DeckQr.kt:119`). Rust run:
  `"x \n\r\n".trim_end_matches(['\n', '\r'])` is `"x "`.
- **A second trim hides inside `toDoubleOrNull`.** It is Java's: every unit up to U+0020 and nothing else. See
  "Parsing a decimal number".
- **A character past U+FFFF is never whitespace.** Neither of its units is.

### Digits

`Char.isDigit` is the Unicode category Nd asked of one unit: 370 units in 37 runs of ten (fixture: `kotlin-chars`,
`isDigit`, and `DIGIT_ZEROS` in `kotlin.rs`). `kotlin::digit` gives the value.

- **`char::is_numeric` is wider and is refused.** It says yes to 365 more characters below U+10000: superscripts,
  fractions and Roman numerals, the first of them U+00B2 (rust run).
- **`char::is_ascii_digit` is narrower and is not refused.** It says no to the 360 digits that are not ASCII (rust
  run). Fixture: `CardId`-style text `"１２"` reads as 12 in `kotlin-int-parse`.
- **A digit past U+FFFF is not a digit.** Fixture: `"𝟎".toInt()` (U+1D7CE) throws. Rust run:
  `'\u{1D7CE}'.is_numeric()` is true.

### Parsing an integer

`toInt` and `toIntOrNull` read an optional `+` or `-`, then one or more digits of any of the 37 runs, mixed freely.
`toInt` throws `NumberFormatException` where `toIntOrNull` gives null. The port calls `kotlin::to_int`, which returns
`Result<i32, NumberFormatError>`, and `kotlin::to_int_or_null`.

Fixture, `kotlin-int-parse` (56 numerals, each through both functions):

| Text | Kotlin |
| --- | --- |
| `"+5"`, `"-0"`, `"00012"`, 24 zeros then `1` | 5, 0, 12, 1 |
| `"１２"`, `"١٢٣"`, `"1٢"`, `"-٣"` | 12, 123, 12, −3 |
| `"-2147483648"`, `"2147483647"` | read |
| `"2147483648"`, `"-2147483649"`, `"18446744073709551617"` | fails |
| `""`, `"+"`, `"-"`, `"+-1"`, `" 1"`, `"1 "`, `"1_000"`, `"1e3"`, `"0x10"`, `"1.0"` | fails |
| `"−5"`, `"－5"`, `"＋5"` (signs that are not ASCII) | fails |
| `"²"`, `"Ⅷ"`, `"𝟎"` | fails |

Rust run: `parse::<i32>` agrees on every ASCII row above and refuses the digits that are not ASCII.

Two callers test `all(Char::isDigit)` before they parse, so a sign never reaches `toInt` there: `CardId.parseOrNull`
and `AppVersion.parse`.

### Parsing a decimal number

`toDoubleOrNull` is Java's `Double.parseDouble` grammar, after Java's own trim. Nothing in `kotlin.rs` ports it and no
lane holds it. `core/` calls it on 25 lines. Stage R1 meets it once, in `WebCodec.share` (`core/web/WebCodec.kt:92`).

| Text | Kotlin (run) | Rust `parse::<f64>` (rust run) |
| --- | --- | --- |
| `" 5 "` | 5.0 | none |
| `"5f"`, `"1d"`, `"1F"` | 5.0, 1.0, 1.0 | none |
| `"0x1p3"` | 8.0 | none |
| `"inf"`, `"+inf"`, `"infinity"`, `"nan"`, `"-nan"` | null | a value |
| `"Infinity"`, `"-Infinity"`, `"NaN"`, `"+NaN"` | a value | a value |
| `"5."`, `".5"`, `"1.e1"`, `"1E-1"` | 5.0, 0.5, 10.0, 0.1 | the same |
| `"1e400"`, `"1e-400"`, `"-0"` | infinity, 0.0, −0.0 | the same |
| `""`, `"+"`, `"."`, `"1e"`, `"1e+"`, `"e1"`, `"0x10"`, `"1_0"`, `"５"`, `"1L"` | null | none |

Run, Kotlin only: `"\u00015\u0000"` is 5.0, and `" 5"`, `"5\u0085"` and `"　5"` are null. So the trim inside is
not Kotlin's `trim`: it takes every unit up to U+0020 and no other.

### Letters

`Char.isLetter` is true for 48,965 units and `Char.isLetterOrDigit` for 49,335 (run, over all 65,536). Nothing in
`kotlin.rs` ports them. `EffectMatching.containsRun`, `TextMatching.normalize`, `SearchQuery.parse`, `NameMatch.normal`
and `Calc` decide word boundaries with them.

- **`char::is_alphabetic` and `char::is_alphanumeric` are wider.** Below U+10000 they say yes to 965 and 1,265 more
  characters, and never no where Kotlin says yes (rust run against the JVM's table). The first extras are U+00B2,
  U+00B3, U+00B9, U+00BC to U+00BE, U+0345 and U+0363. Run: `containsRun("²x", "x")` is true, because the
  superscript is a word break in Kotlin.
- **Every character past U+FFFF is a word break.** Kotlin asks each unit, and a surrogate is not a letter. Run:
  `containsRun("𝐀bc", "bc")` is true and `NameMatch.normal` of the same text is `bc`. Rust run:
  `'\u{1D400}'.is_alphanumeric()` is true.
- **Not letters or digits in Kotlin:** U+00B2, U+00BC, U+2163 (a Roman numeral), U+0345, U+0307, `_`, `-`, U+3007,
  U+24B6, U+200D, U+0E31 and U+093E (run). Letters or digits: U+00AA, U+01C5, U+FF10, U+0660 and U+0E01.

### Lowercasing and ignoring case

Kotlin has three rules and the code uses all three. Nothing in `kotlin.rs` ports any of them.

| Kotlin | Rule | Run |
| --- | --- | --- |
| `Char.lowercaseChar()` | One unit to one unit. It changes 1,173 units. A surrogate is unchanged, so a letter past U+FFFF keeps its case. | U+0130 gives `i`. U+03A3 gives U+03C3. U+212A gives `k`. U+017F is unchanged. |
| `String.lowercase()` | The whole text, by code point, with the final sigma rule. A character can become two. | U+0130 gives `i` and U+0307. `"ΣΑΣ"` gives `"σας"`. U+1E9E gives U+00DF. |
| `ignoreCase = true` | Character by character, with no change of length. | U+212A equals `k`, U+017F equals `s`, U+0130 equals `i`, U+0131 equals `I`, U+03A3 equals U+03C2, U+1E9E equals U+00DF, U+10400 equals U+10428. `SS` does not equal U+00DF. |

The only unit whose one-character `lowercase()` differs from its `lowercaseChar()` is U+0130 (run).

Rust's methods against them:

- **`char::to_lowercase` is not `lowercaseChar`.** It gives two characters for U+0130, and it changes eight units that
  Unicode 15.0 does not know: U+1C89, U+A7CB, U+A7CC, U+A7CE, U+A7D2, U+A7D4, U+A7DA and U+A7DC (rust run against the
  JVM's table).
- **`str::to_lowercase` is close to `lowercase()` and not equal.** Over single code points it differs on 55, all
  assigned after Unicode 15.0: the eight above, U+10D50 to U+10D65 and U+16EA0 to U+16EB8. On eight texts with a sigma
  or U+0130 it gives Kotlin's answer (rust run). Where the lowered text is only compared with an ASCII word (the `.ydk`
  markers, `BanStatus.fromApi`), those 55 cannot change the answer.
- **Lowering both sides is not `ignoreCase`.** It answers false where Kotlin answers true on `"lİnk"` against
  `link`, `"Monſter"` against `Monster`, U+0131 against `I` and U+03A3 against U+03C2 (run). Every row of the run
  fits one rule: two characters are equal when their upper cases are equal, or when the lower cases of those are. That
  rule is inferred from the rows, not read in the JDK's source.
- **`eq_ignore_ascii_case` is not `ignoreCase` either.** Rust run: U+212A against `k` is false.

Which function folds case how. They look alike and give different text:

| Function | What it does to each character | Run |
| --- | --- | --- |
| `EffectMatching.containsRun` (`matchesAt`, `core/search/EffectMatching.kt:119`) | Tests the raw unit with `isLetterOrDigit`, then compares its `lowercaseChar()` with the needle's unit. The needle is not lowered here: the caller passes normalised text. | `containsRun("İstanbul", "istanbul")` is true. With the needle `"i̇stanbul"` it is false. |
| `TextMatching.normalize` (`core/search/TextMatching.kt:14`) | `lowercaseChar()` first, then `isLetterOrDigit` on the result. Anything else is one space. Kotlin's `trim` last. | `"İstanbul"` gives `istanbul`. `"ΣΑΣ"` gives `"σασ"`. |
| `NameMatch.normal` (`core/ai/vision/NameMatch.kt:16`) | `lowercase()` on the whole text first, then `isLetterOrDigit` on each unit. Anything else is one space, and none at the start. | `"İstanbul"` gives `"i stanbul"`: the U+0307 is not a letter. `"ΣΑΣ"` gives `"σας"`. |
| `SearchQuery.parse` (`core/search/SearchQuery.kt:69`) | The scope prefix by `startsWith(prefix, ignoreCase = true)`. The words through `TextMatching.normalize`. | |
| `YdkCodec.parse`, `BanStatus.fromApi`, `DeckCodes.read`, `WebCodec`'s `mine` | `lowercase()`, then equality with an ASCII word. | |
| `Attribute.fromApi`, `Card.category`, `Card.isExtraDeck`, `Card.isPlayable`, `GenesysRules.barredKind` | `ignoreCase = true` against an ASCII word. | `"Monſter".contains("Monster", ignoreCase = true)` is true. |

### Rounding and converting

- **`kotlin.math.round` rounds a tie to the even neighbour.** Run: 0.5 gives 0.0, 1.5 gives 2.0, 2.5 gives 2.0 and −2.5
  gives −2.0. `f64::round` rounds a tie away from zero: 2.5 gives 3.0 (rust run). The port calls
  `f64::round_ties_even`, which gave Kotlin's answer on all seven ties tried (rust run). `WebCodec.share` and
  `Calc.format` use it.
- **`roundToInt` rounds a tie up, and throws on not-a-number.** Run: 0.5, 1.5 and 2.5 give 1, 2 and 3. −0.5, −1.5 and
  −2.5 give 0, −1 and −2. 0.49999999999999994 gives 0. 1e10 gives 2147483647. Not-a-number throws
  `IllegalArgumentException`. Rust has no such method. `(x + 0.5).floor()` gives 1 for 0.49999999999999994 (rust run).
  A port writes it once in `kotlin.rs` with a lane. `core/` calls it on 101 lines, none of them in stage R1's files.
- **`Double.toInt()` cuts toward zero and saturates.** Not-a-number gives 0, and 1e10 gives 2147483647 (run). Rust's
  `as i32` does the same (rust run), but `neue-core` refuses `as`: the conversion is written out.
- **`Int.mod` is the floor modulo.** `(-1).mod(3)` is 2 where `-1 % 3` is −1 (run). The port calls `rem_euclid` (rust
  run: 2). `DeckWeb.neighbour` wraps backwards with it (`core/web/DeckWeb.kt:84`, held by `DeckWebTest`).

### Integer arithmetic

A Kotlin `Int` wraps. A Rust `i32` panics on overflow in a debug build and wraps in a release build (rust run: the
same multiplication panics with "attempt to multiply with overflow" without `-O` and gives 1506862956 with it). So an
unported overflow passes in one profile and fails in the other.

- **Write every sum that can overflow as `wrapping_add`, `wrapping_sub` or `wrapping_mul`.** `DeckQr.tag` multiplies
  by `0x01000193` on every unit. `HandOdds.probability` sums group sizes that the caller chooses
  (`core/hand/HandOdds.kt:72`). Fixture: `hand-odds`, "group sizes that wrap to the least Int".
- **`0x811C9DC5.toInt()` is a negative `Int`.** The port keeps the value as a `u32` or converts with `from_ne_bytes`,
  not `as`.

### Order of maps, sets and sorts

Kotlin's `mapOf`, `mutableMapOf`, `groupBy`, `associateBy`, `toSet`, `distinct` and `LinkedHashMap` keep insertion
order, and `sortedBy` and `sortedWith` are stable. Results depend on it wherever a map is iterated.

- **Use a container that keeps insertion order** wherever Kotlin iterates one. `CardIdentity.counts`,
  `DeckText.write`, `GenesysRules.check` and `DeckGroups.projectedOnto` return maps in first-seen order, and a JSON
  object keeps the order of its keys.
- **The order of a sum of doubles is part of the answer.** `HandOdds.probability` visits groups in the order their
  constraints were first named (`groupBy`). Fixture: `hand-odds`, "sums past exact doubles", in three orders.
- **A sort is stable.** `WebCodec.read` sorts blocks by their place in the header and leaves unlisted ones in file
  order (`core/web/WebCodec.kt:113`).
- **A plain `HashMap` appears only for lookups** in the files read for this document: `byCard` in
  `DeckGroups.projectedOnto`, `marked` in `SidingMarks.of`, `kinds` in `GenesysRules.check` and `byName` in
  `LimitationList`. None is iterated.

### Numbers as text

- **`Double.toString` is Java's.** It always writes a digit after the point and switches to `E` notation below 0.001
  and from 10,000,000 up. Run: 100.0 is `100.0`, 1e7 is `1.0E7`, 9999999.0 is `9999999.0`, 0.001 is `0.001`, 1e-4 is
  `1.0E-4`, 1e21 is `1.0E21`, −0.0 is `-0.0`, and the smallest double is `4.9E-324`. Rust's `{}` gives `100`,
  `10000000`, `0.0001`, `1000000000000000000000` and `-0`, and `{:?}` gives `100.0`, `10000000.0`, `0.0001`, `1e21` and
  `5e-324` (rust run). Neither is Java's. The port writes its own, and `docs/rust/STORED.md` ("The JSON value") has the
  table a JSON writer needs.
- **`Float.toString` is in the same style.** Run: 0.1f is `0.1`, 16777216f is `1.6777216E7`, a third is `0.33333334`.
- **`toString(36)` writes lower-case digits.** `DeckQr.tag` writes an unsigned 32-bit value that way and upper-cases
  it.

### `String.hashCode`

Kotlin's `hashCode` on a `String` is Java's: start at 0, and for each UTF-16 unit multiply by 31 and add the unit,
wrapping. Run: `"ab"` is 3105, U+1F0CF is 1772563 and a 43-character sentence is −2082818701. Rust's `Hash` gives no
such number. Seven lines of `core/` call `hashCode()`. Two decide something a person sees: `MisplayDrills.order` sorts
a drill's choices by it (`core/duel/coach/MisplayDrills.kt:56`), and `CardLikeness` builds a word hash from it
(`core/search/CardLikeness.kt:134`). Both are after stage R1. The port of either writes the function and a lane holds
it.

### Text to bytes and back

- **`encodeToByteArray` writes half a surrogate pair as `?`,** the one byte `3F`, on the JVM. Fixture: the note of the
  `sha256` case "a question mark" keeps the digest of `"\uD800"`, which is the digest of `"?"`, beside the digest of
  U+FFFD. A Rust `&str` cannot hold half a pair, so the case ends where UTF-16 is read. `String::from_utf16_lossy`
  gives U+FFFD there (rust run: `[0x61, 0xD83C, 0x62]` becomes the bytes `61 EF BF BD 62`), which would give one text
  two hashes.
- **`decodeToString` replaces bad bytes, and counts them differently from Rust on an encoded surrogate.**

  | Bytes | U+FFFD written by Kotlin (run) | By `String::from_utf8_lossy` (rust run) |
  | --- | --- | --- |
  | `ED A0 80` | 1 | 3 |
  | `ED A0 80 ED B0 80` | 2 | 6 |
  | `F0 9F 83`, `FF`, `C2`, `E2 82` | 1 each | 1 each |
  | `C0 80` | 2 | 2 |
  | `E0 80 80` | 3 | 3 |
  | `F4 90 80 80`, `F0 80 80 80` | 4 each | 4 each |

  `DeckQr.read` decodes the inflated body this way (`core/ydk/DeckQr.kt:121`).

### Lines and splitting

- **`split('\n')` keeps every part,** the empty ones too, and a `\r` stays on its line. Run: `"a\rb\r\nc\n"` gives
  `"a\rb\r"`, `"c"` and `""`. `YdkCodec.parse` splits this way and trims each line. The port calls `kotlin::split`,
  and `kotlin-strings` holds 12 `split('.')` cases. `str::split_terminator` drops the last empty part (rust run).
- **`lines()` and `lineSequence()` break at `\r\n`, at `\n` and at a lone `\r`,** and keep a last empty line. Run:
  `"a\rb\r\nc\n"` gives `a`, `b`, `c` and `""`. `str::lines` does not break at a lone `\r` and drops the last empty
  line: `"a\r\nb\rc\n"` gives `"a"` and `"b\rc"` (rust run). `WebCodec.read`, `DeckQr.read` and `DeckCodes.read` use
  Kotlin's. Nothing in `kotlin.rs` ports it yet.

### Regular expressions

`core/` builds a `Regex` on 426 lines in 132 files. `rust/Cargo.lock` holds no regular expression crate, and none is
chosen. Whatever is chosen has to match the JVM's engine on these (run, JDK 21, no flags unless said):

- **`\d`, `\w` and `\b` are ASCII.** `\d` does not match U+0663 or U+FF11, so `Legality`'s
  `\d{4}-\d{2}-\d{2}` refuses a fullwidth year. `\w` does not match U+00E9, and `\bodds\b` finds `odds` after U+00E9.
- **`\s` is ASCII too:** it matches U+000B and not U+00A0 or U+001C. `GoalCount`'s `^any\s*\((.*)\)$` does not match
  with U+00A0 as the space.
- **`.` matches none of `\n`, `\r`, U+0085 and U+2028.**
- **`RegexOption.IGNORE_CASE` is Unicode-aware in Kotlin.** `Regex("k", RegexOption.IGNORE_CASE)` matches U+212A, and
  `s` matches U+017F. `core/` sets it on 68 lines. No line sets `UNICODE_CHARACTER_CLASS`.
- **Android's engine is ICU, not the JDK's.** A bare `}` passes on the JVM and fails there, which
  `core/cards/Banlists.kt:333` records. The port has one engine everywhere and follows the JVM.

### Throwing

Where Kotlin throws, the port returns an error. A panic is never the port of an exception
(`rust/crates/neue-core/src/lib.rs`). A lane records which exception with `ParityJson.outcome`, as
`{"throws": "NumberFormatException"}`, and the runner maps the port's error to the same word.

Two things follow. A function that throws on some input is ported with a `Result` even when its Kotlin signature
shows no error: `AppVersion.parse` is the case in hand. And a caller that catches (`runCatching`) is ported as a match
on the error, so the port needs to know what the caller did next.

### JSON values and hashes

`docs/rust/STORED.md` has both: "The JSON value" for what a `JsonElement` keeps and how it prints, and "Where bytes
matter" for the places a hash or a comparison reads text that Kotlin wrote. Two facts from there shape stage R1.
Carried content comes back as equal JSON and not as equal bytes (`docs/formats/README.md`). And a few hashes read the
exact text of Kotlin's writer, so the JSON writer chosen in R1 has to be able to reproduce it byte for byte by R7.

`core/` hashes in three shapes:

| Shape | Where | Rule |
| --- | --- | --- |
| SHA-256 of bytes or of a text's UTF-8, as lower-case hexadecimal | `Sha256.hex`, 35 calls in 19 files | Ported, lane `sha256` |
| FNV-1a, 32 bits, over UTF-16 units, in base 36 upper case | `DeckQr.tag`, `core/ydk/DeckQr.kt:106` | See "QR codes" |
| SHA-256 of parts joined with each part's UTF-16 length before it | `GuideReview.hash`, `core/ai/report/book/GuideReview.kt:41` | See "`Sha256` and the guide's review hash" |

<!-- KOTLIN-MD-CONTINUES -->
