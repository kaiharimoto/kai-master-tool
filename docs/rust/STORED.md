# What older builds wrote

> **An unchecked draft.** Written on 14 December 2026 from R0's research notes; the second reading against the
> code was stopped before it ran. Check a claim against the code before relying on it ([R0.md](R0.md)).

Stage R2 of the Rust rewrite (`docs/perf/RUST-PLAN.md` §2) reads and writes what the Kotlin app keeps: one SQLite
database, the JSON documents inside it, the files beside it and its backups. This is what those look like, what Kotlin's
JSON library does to them, and which tests hold each shape. The Kotlin tree is the reference.

`core/` is short for `app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/`. Line numbers in Kotlin files
are those of commit `cb9e139e` (14 December 2026).

Two words mark where an answer about a library comes from.

- **Run.** The published library answered, on 2026-12-14: `kotlinx-serialization-json` 1.11.0
  (`org.jetbrains.kotlinx:kotlinx-serialization-json-jvm:1.11.0`, the version `app/gradle/libs.versions.toml` pins as
  `serialization`) with the compiled `:core` classes on JDK 21.
- **Read.** The published source says so, read on 2026-12-14 and not run: `serde_json` 1.0.157, `serde_core` and
  `serde_derive` 1.0.230 and `zmij` 1.0.23, the versions `rust/Cargo.lock` pins
  (`https://crates.io/crates/<name>/<version>`).

## The rule

Every release reads what every older build wrote, and an older build reads what a newer one writes.
`docs/formats/README.md` ("The rules every stored document keeps") gives the rule as four: a reader ignores keys it does
not know and reads a missing field as its default, a stored bare JSON array keeps that shape for good, a key the app
owns is rewritten whole, and an unknown key comes back as equal JSON and not as equal bytes. `OldDataTest` holds a case
for each shape an older build wrote. `RUST-PLAN.md` §3 asks the same of the Rust app before it writes kai's data.

For a Rust reader and writer that comes to six things.

- **Unknown keys are skipped on read. They are kept on write only where a codec keeps them by hand.** A typed document
  drops them at its next save. Run: a duel record with a key no build knows writes back without it, and the settings row
  is always written from the typed value (`PreferencesRepository.saveNeue`, `core/data/PreferencesRepository.kt:67`).
  The codecs that do keep unknown content are named under "Custom readers" below. Eight of the 138 configurations
  leave unknown keys refused. Three of them read: `GuideHome.parse` (`core/ai/report/book/GuideHome.kt:66`),
  `HarnessVariant`'s (`core/ai/lab/HarnessVariant.kt:55`) and `SwarmBook.STRICT` (`core/ai/swarm/SwarmBook.kt:49`). The
  other five only write.
- **A missing key reads as the Kotlin default.** The defaults are the constructors' own. Two are computed from another
  field (`NeuePreferences.phoneOverview`, `core/prefs/NeuePreferences.kt:547`, and `DuelRecord.cursor`,
  `core/duel/DuelLog.kt:81`). Whether a default is written back is a setting of each codec. A property with no default
  is required, and a document without it fails.
- **A bare array stays a bare array.** Test scores' log, a deck's reports, the evidence ledger, the exam's log, the
  replay library's index, a study's writes and the schedule file are arrays at the top. Wrapped in an object, an older
  build reads one as nothing and writes its own list over it.
- **Numbers keep their kind.** Kotlin refuses a fraction on an integer field and fails the whole document. It writes a
  32-bit field as a 32-bit float's shortest text. `neue-parity`'s `diff` never lets a whole number equal a decimal.
- **Bytes matter in a few named places, and there they matter exactly.** Everywhere else a document is compared as
  data. See "Where bytes matter".
- **Kotlin's own round trip is not the identity.** Reading a document and writing it back drops unknown keys, drops or
  adds defaults, rewrites numbers and repairs values (`sanitised()`). "Written back equal as data" therefore means equal
  to what Kotlin writes back for the same input, not equal to the input.

## What Kotlin's JSON does

### What every configuration does

These hold for the default `Json` and for every configuration in the table further down (run, on `PoolRecord`,
`core/data/PoolSync.kt:17`, and on `NeuePreferences`).

| Input | Result |
| --- | --- |
| A quoted number for an integer or a float: `{"bytes":"21"}`, `{"scale":"1.5"}` | accepted: 21, 1.5 |
| A quoted or capitalised Boolean: `{"misc":"true"}`, `{"misc":True}` | accepted: true |
| An exponent with no fraction for an integer: `{"bytes":2e1}` | accepted: 20 |
| A fraction for an integer: `{"bytes":21.0}`, `{"bytes":1.5e3}`, `{"poolColumns":3.0}` | fails |
| An integer past its width: `9223372036854775808` for a `Long`, `2147483648` for an `Int` | fails |
| A number for a Boolean: `{"misc":1}` | fails |
| A padded or hexadecimal quoted number: `" 21"`, `"0x10"` | fails |
| An integer literal for a float: `{"scale":1}` | accepted: 1.0 |
| `NaN`, or a literal past the float's range: `1e999`, and `1e39` for a 32-bit field | fails |
| `-0` for an integer | 0 |
| The same key twice | the last value wins |
| A map with integer keys: `{"arts":{"8":9}}` | keys are quoted integers. `{"arts":{"x":1}}` fails |
| A required property missing | fails |
| An enum name in another case: `"ink"` for `INK` | fails |
| White space round the document | accepted |
| `[]` or `null` for an object, empty input, text after the document, a byte order mark, a trailing comma | fails |

A failure is of the whole document: the decoder throws. What happens next is the caller's. Most callers read a failed
document as nothing or as the defaults (`runCatching { … }.getOrNull()`), and the next save writes over the stored one.

### What each setting changes

"Sites" counts the 138 configurations in `core/` by the value each ends up with, inherited ones included. "To match"
is what a Rust reader or writer of the same documents has to do.

| Setting (library default) | On read | On write | To match | Sites |
| --- | --- | --- | --- | --- |
| `ignoreUnknownKeys` (off) | Off: a key with no property fails the document. On: it is skipped, at any depth. | nothing | Skip a key that has no field. Refuse one at the eight strict sites. | on 130, off 8 |
| `encodeDefaults` (off) | nothing | Off: a property equal to its default is left out. On: every property is written. `@EncodeDefault` on a property overrides the setting for that property (31 uses in 12 files). | Off: know Kotlin's default for each field and leave the field out when it is equal. On: write every field. | on 33, off 105 |
| `explicitNulls` (on) | On: a missing key for a nullable property with no default fails. Off: it reads as `null`. | On: a `null` property is written as `null` whenever it is written. Off: it is left out, even with `encodeDefaults` on. | On: write `null`, and never leave out a nullable field that has no default. Off: leave a `null` out, and read a missing key as `null`. | on 109, off 29 |
| `isLenient` (off) | On: an unquoted value reads as a string (`{"version":7}` gives `"7"`), and an unquoted key is accepted. | nothing | Write every string and key quoted. Only a reader of files edited by hand has to accept the rest. | on 39 |
| `coerceInputValues` (off) | On: `null` for a non-nullable property that has a default reads as the default, and so does an enum name the build does not know. Off: both fail. | nothing | Where it is on, read both as the field's default. Write neither. | on 27 |
| `prettyPrint` (off) | nothing | On: four spaces a level, `"key": value`, `[]` and `{}` on one line, `\n` between lines, none at the end. | Layout is free except where bytes matter. There it is four spaces. `serde_json`'s pretty writer uses two unless given another indent (read: `PrettyFormatter::new` and `with_indent`, `src/ser.rs`). | on 31 |
| `classDiscriminator` (`"type"`) | Names the key that says which subclass of a sealed type an object is. The key is found wherever it stands in the object. | The key is written first. | Find the key anywhere. Write it first where bytes matter. | `"t"` 5, `"type"` 133 |
| `allowSpecialFloatingPointValues` (off) | Off: `NaN` and the infinities fail. On: `NaN`, `Infinity` and `-Infinity` read, bare or quoted. | Off: writing one fails. On: they are written bare, which is not JSON. | The three training files can hold them. `serde_json` writes a float that is not finite as `null` (read: `serialize_f64`, `src/ser.rs`), and its parser takes only JSON numbers. | on 3 |

Run, for the columns that surprise:

- **Defaults and nulls on write.** `PoolRecord()` writes as `{}` by default, as `{"version":null,"bytes":0,"misc":false}`
  with `encodeDefaults` on, and as `{"bytes":0,"misc":false}` with `encodeDefaults` on and `explicitNulls` off.
- **Nulls on read.** `TestGame.deckId` (`core/prep/PrepModel.kt:63`) is nullable and has no default. A game without the
  key fails with the default configuration and reads as `null` with `explicitNulls` off. Prep's codec leaves the setting
  on, so a writer of `neue.prep` always writes `"deckId":null`.
- **Coercion.** With `PreferencesRepository`'s configuration (no coercion) each of `{"theme":"SEPIA"}`,
  `{"theme":null}`, `{"foil":null}`, `{"ai":null}` and `{"inspectorFolded":null}` fails the settings document. With
  coercion each reads as the default. `{"look":null}` and `{"window":null}` read in both, because those properties are
  nullable. A missing required property fails in both.
- **The discriminator.** A guide block read as `{"text":"Words","type":"text"}` writes back as
  `{"type":"text","text":"Words"}`. A duel action read as `{"seat":0,"salt":11,"t":"shuffle"}` writes back as
  `{"t":"shuffle","seat":0,"salt":11}`.

### What a Rust reader has to accept, and what a Rust writer may write

`serde_json` and a derived `serde` reader differ from Kotlin on the rows below (read).

| Case | Kotlin | `serde_json` 1.0.157 with derived readers |
| --- | --- | --- |
| A quoted number for an integer | accepted | refused: a number has to start with `-` or a digit (`src/de.rs`, `deserialize_number`) |
| `2e1` for an integer | accepted | refused: it is parsed as a float, and the integer readers take no float (`ParserNumber::visit`, `serde_core` `src/de/impls.rs`) |
| `"true"` or `True` for a Boolean | accepted | refused: only `true` and `false` (`src/de.rs`, `deserialize_bool`) |
| `-0` for an integer | 0 | refused: `-0` is parsed as the float `-0.0` (`src/de.rs`, `parse_number`) |
| The same key twice in a typed object | the last value wins | refused as a duplicate field (`serde_derive` `src/de/struct_.rs`) |
| A key with no field | fails unless `ignoreUnknownKeys` | skipped unless the type denies unknown fields (the same file) |

So a Rust reader that only has to read what the app itself wrote can be the plain derived one. A reader that has to
read whatever Kotlin reads, files edited by hand included, needs each of the first five rows written for it.

A Rust writer keeps to these, each of which is a document Kotlin fails to read (run):

- **An integer property has no fraction and no exponent, and fits its width.** `{"poolColumns":3.0}` loses the
  settings document.
- **A non-nullable property is never `null`.** Only a coercing codec forgives it, and only where the property has a
  default.
- **An enum is one of the names Kotlin declares, in its case.** A name an older build does not know fails that build's
  read unless the codec coerces. This is why the settings keep most choices as strings.
- **A required property is always there.** `{"cardLists":[{"name":"x"}]}` and `{"window":{"x":1}}` each lose the
  settings document, with or without coercion.
- **A string is quoted.** `{"foil":7}` fails where the codec is not lenient.
- **A float is finite and inside its type's range.**
- **A map's integer keys are quoted decimal integers.**
- **Nothing stands before or after the document,** no byte order mark, no trailing comma and no comment.
- **A document read by a strict configuration has no key that build does not know.**
- **A nullable property with no default is written, as `null`,** unless the codec has `explicitNulls` off.

One more rule changes the text and not whether Kotlin reads it. A 32-bit property is written from a 32-bit float. Kotlin
writes a text scale of 1.15 as `1.15`. The same value widened to 64 bits is `1.149999976158142` (run). `serde_json`
formats an `f32` on its own (read: `write_f32`, `src/ser.rs`), so the field's type in Rust decides the digits.

### The JSON value

Some content is carried without a type: the foreign keys of a deck's payload, a duel action or a guide block from a
later build, a settings merge in sync. Kotlin carries it as a `JsonElement`. A Rust value type has to behave the same
(run):

- **An object keeps its keys in the order read.** A key read twice keeps its first place and its last value:
  `{"b":1,"a":2,"b":3}` is `{"b":3,"a":2}`.
- **A number keeps its source text until it is written.** There are two printers, and the code uses both.
  `toString()` prints the text as read. The encoder (`encodeToString`, and any value written inside a typed document)
  writes the number again by the table below.
- **A string is written with the short escapes for backspace, tab, line feed, form feed and carriage return, `\"`,
  `\\`, and `\u00xx` in lower-case hexadecimal for the other characters below U+0020.** Everything else is written
  raw: U+007F, U+0080, U+2028, non-ASCII, both halves of a surrogate pair, and a lone surrogate. `\/` comes back as
  `/`, and an escaped letter such as `é` as the letter itself.
- **Two values are equal when their text is.** `1.0` is not equal to `1.00`, `1` is not equal to `1.0`, and the string
  `"1"` is not the number `1`. Two objects are equal whatever the order of their keys.
- **White space between tokens is dropped.**
- **The parser takes unquoted values even when it is not lenient.** `{"a":b}` prints as `{"a":b}` with `toString()`,
  which is not JSON, and as `{"a":"b"}` through the encoder. `01` becomes `1`, `.5` becomes `0.5`, `+1` becomes `1`, `1.`
  becomes `1.0`, and `tru`, `TRUE` and `Null` become strings. An unquoted key is accepted only when lenient. A trailing
  comma, text after the value, a comment and empty input fail either way.

Numbers through the encoder:

| Read | Written |
| --- | --- |
| `1.10` | `1.1` |
| `1e2`, `1E2` | `100.0` |
| `5e-1` | `0.5` |
| `0.001`, `0.0001`, `1e-5`, `0.1e-7` | `0.001`, `1.0E-4`, `1.0E-5`, `1.0E-8` |
| `9999999.0`, `10000000.0`, `1e7`, `12345678.9` | `9999999.0`, `1.0E7`, `1.0E7`, `1.23456789E7` |
| `1e21`, `100000000000000000000.0` | `1.0E21`, `1.0E20` |
| `1.0`, `-0.0`, `0.30000000000000004` | unchanged |
| `-0`, `00` | `0` |
| `9223372036854775807`, `9223372036854775808`, `18446744073709551615` | unchanged |
| `18446744073709551616`, `12345678901234567890123` | `1.8446744073709552E19`, `1.2345678901234568E22`: digits are lost |
| `1.7976931348623157e308`, `4.9e-324` | `1.7976931348623157E308`, `4.9E-324` |
| `1e400` | reading works, writing fails |

That is the digits of a signed or unsigned 64-bit integer, and Java's `Double.toString` for everything else: `E`
notation below 0.001 and from 10,000,000 up, and always a digit after the point. A typed `Float` property is written by
`Float.toString` in the same style: `1.15`, `0.3`, `1.0E-4`, `1.0E7`, `1.6777216E7`, `3.4028235E38`.

`serde_json`'s own `Value`, as `rust/Cargo.toml` configures it, does not do this (read):

- **It sorts keys.** `Map` is a `BTreeMap` unless the `preserve_order` feature is on (`src/map.rs:39-41`). The workspace
  turns on `float_roundtrip` only.
- **It keeps no number text.** A number is a `u64`, an `i64` or an `f64` unless `arbitrary_precision` is on
  (`src/number.rs`).
- **It writes floats in another notation.** `write_f64` (`src/ser.rs`) uses `zmij`, whose tests expect `1e-323` and
  `2.9802322387695312e-8`: a lower-case `e` and no `.0` before it.
- **It holds no float that is not finite.** `Number::from_f64` gives none for one (`src/number.rs`).
- **It escapes strings as Kotlin does.** The `ESCAPE` table in `src/ser.rs` marks the same characters, with the same
  short forms and lower-case hexadecimal.

`rust/` holds no JSON value type of its own yet.

### The configurations in `core/`

`core/` has 138 `Json { … }` sites: 113 private to their file, 23 public, one internal and one built inside a function
(`ReaderGuide.write`, `core/ai/report/ReaderGuide.kt:124`). Eight are built from another configuration and inherit its
settings. Resolved, they come to 28 different sets. A "no" is the library's default in every column but "Nulls
written", where "yes" is. The discriminator key is `type` unless "Other" says `"t"`.

| Unknown keys skipped | Defaults written | Nulls written | Lenient | Coerces | Pretty | Other | Sites | Where, under `core/` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| yes | no | yes | no | no | no | | 45 | `ai/brain/BrainChecks.kt:50`, `ai/chessy/ChessyPack.kt:37,146`, `ai/cli/Cli.kt:205,398`, `ai/crew/CrewHistory.kt:37`, `ai/crew/CrewReview.kt:62`, `ai/crew/Routes.kt:240`, `ai/feedback/Feedback.kt:39`, `ai/lab/LabLog.kt:20,57,107`, `ai/mcp/McpServerCore.kt:68`, `ai/meta/FieldStore.kt:31`, `ai/remote/RemoteDevices.kt:28`, `ai/remote/RemoteFeed.kt:119`, `ai/remote/RemoteMail.kt:85`, `ai/remote/RemoteMessages.kt:158`, `ai/remote/RemotePairing.kt:100`, `ai/swarm/CampaignLog.kt:73`, `ai/swarm/SwarmFeed.kt:90`, `ai/swarm/keep/Draft.kt:203`, `ai/swarm/keep/KeepJournal.kt:78`, `ai/swarm/measure/GateLedger.kt:49`, `ai/trace/RunTrace.kt:165`, `data/CardRepository.kt:220`, `data/DeckRepository.kt:35`, `duel/mapper/BoardLibrary.kt:205`, `duel/mapper/Mapper.kt:124`, `duel/mapper/MapperFiles.kt:82,109`, `duel/mapper/train/HardwarePlan.kt:34`, `duel/mapper/train/TrainLoop.kt:66`, `duel/mapper/train/TrainWords.kt:46`, `duel/mapper/train/TrainerLink.kt:105`, `operator/DecisionLog.kt:307`, `operator/OperatorDigest.kt:209`, `operator/OperatorInbox.kt:362,419`, `operator/OperatorKeep.kt:165`, `operator/OperatorLock.kt:375`, `operator/OperatorLog.kt:150`, `operator/OperatorRequests.kt:59`, `operator/RunHours.kt:43`, `site/SitePublish.kt:126` |
| yes | yes | yes | no | no | no | | 13 | `ai/AiSettings.kt:23`, `ai/crew/RunProfile.kt:243`, `ai/crew/Schedules.kt:59`, `cards/RegionCheck.kt:80`, `data/PreferencesRepository.kt:31`, `duel/coach/Review.kt:466`, `duel/match/series/PlaybookSeriesRecord.kt:49`, `duel/match/series/SeriesCompare.kt:271`, `duel/search/SearchVersion.kt:105`, `duel/search/ladder/Ladder.kt:204`, `operator/OperatorLog.kt:99`, `operator/OperatorReach.kt:198`, `sync/SyncMerges.kt:209` |
| yes | no | yes | no | no | yes | | 10 | `ai/code/CodePackage.kt:54`, `ai/code/CodeReading.kt:32`, `ai/code/CodeTools.kt:104`, `ai/course/PageSnapshot.kt:103`, `ai/course/ReplayLibrary.kt:52`, `ai/exam/AuthorExam.kt:338`, `ai/report/book/BookNotes.kt:103`, `ai/report/book/BookSuggestions.kt:410`, `crash/CrashStatus.kt:40`, `duel/mapper/stress/StressSuite.kt:52` |
| yes | no | yes | yes | no | no | | 10 | `ai/check/FactCheck.kt:171`, `ai/course/DbReplay.kt:99`, `ai/report/ReaderGuide.kt:120`, `ai/text/ChatChart.kt:55`, `duel/replay/DbConvert.kt:76`, `remote/YgoProDeckDecks.kt:350`, `tune/TuningCodec.kt:78`, `world/WorldShow.kt:24`, `ydk/YdkCodec.kt:48,53` |
| yes | no | no | no | no | no | | 9 | `ai/crew/CrewLog.kt:118`, `ai/predict/Predictions.kt:73`, the one site under `ai/wire/` (a provider's chat wire), `duel/effects/FxAsks.kt:121`, `duel/effects/FxLibrary.kt:118`, `duel/effects/FxTrust.kt:51`, `operator/OperatorLog.kt:50`, `present/record/Take.kt:158`, `web/WebCodec.kt:66` |
| yes | yes | yes | yes | yes | no | | 6 | `ai/eval/Eval.kt:209`, `ai/evidence/Ledger.kt:75`, `ai/report/SessionReport.kt:88`, `prep/PrepModel.kt:198`, `shootout/teach/JudgeAblation.kt:103`, `sync/SyncMerges.kt:223` |
| yes | no | no | yes | yes | no | | 5 | `present/PresentCodec.kt:20`, `remote/YgoProDeckApi.kt:125`, `shootout/store/ShootoutLog.kt:327,335`, `world/WorldCodec.kt:15` |
| no | yes | yes | no | no | no | | 4 | `ai/brain/sleep/Sleep.kt:178`, `ai/brain/sleep/SleepFind.kt:21`, `ai/report/book/GuideHome.kt:63`, `sync/SyncMerges.kt:222` |
| yes | no | no | yes | yes | yes | | 4 | `present/PresentCodec.kt:28`, `world/WorldCodec.kt:23`, `world/apps/AppCodec.kt:46`, `world/desk/DeskCodec.kt:22` |
| yes | no | yes | no | no | no | special floats | 3 | `duel/mapper/train/GateSet.kt:121`, `duel/mapper/train/TrainLadder.kt:148`, `duel/mapper/train/TrainLoop.kt:167` |
| yes | no | yes | yes | yes | no | `"t"` | 3 | `duel/DuelLog.kt:427` (`DuelCodec.json`), `duel/net/DuelWire.kt:126` (`WireCodec.json`), `duel/lounge/LoungeWire.kt:227` |
| yes | no | yes | yes | yes | yes | | 3 | `ai/playbook/Playbook.kt:213`, `ai/proposals/Proposals.kt:101`, `duel/record/DuelResults.kt:153` |
| yes | yes | yes | no | no | yes | | 3 | `ai/brain/insight/Hypotheses.kt:56`, `ai/swarm/Campaign.kt:95`, `tune/TuningCodec.kt:72` |
| no | no | yes | no | no | yes | | 2 | `ai/report/ReaderGuide.kt:124`, `operator/OperatorPrefsView.kt:16`. Both only write. |
| yes | no | no | no | no | no | `"t"` | 2 | `duel/effects/FxCodec.kt:111`, `duel/effects/goldfish/GoldfishResult.kt:156` |
| yes | no | yes | yes | no | yes | | 2 | `duel/HouseRulings.kt:36`, `duel/ai/Combos.kt:50` |
| yes | yes | no | no | no | no | | 2 | `backup/Backups.kt:58` (`Backups.json`), `sync/Sync.kt:173` (`Sync.json`) |
| yes | yes | yes | yes | yes | yes | | 2 | `ai/course/Course.kt:301`, `shootout/store/ShootoutPriors.kt:73` |
| no | no | no | no | no | yes | | 1 | `ai/lab/HarnessVariant.kt:50` |
| no | no | no | yes | no | no | | 1 | `ai/swarm/SwarmBook.kt:49` (`STRICT`, the guide's own format refusing any key it does not know) |
| yes | no | no | no | no | yes | | 1 | `crash/CrashEntry.kt:120` |
| yes | no | no | yes | no | no | | 1 | `ai/report/book/GuideBook.kt:130` (`GuideBook.json`) |
| yes | no | no | yes | no | yes | | 1 | `ai/report/book/GuideBook.kt:138` (what `GuideBook.write` uses) |
| yes | no | yes | no | yes | yes | | 1 | `ai/brain/sleep/Sleep.kt:196` |
| yes | no | yes | yes | yes | no | | 1 | `deck/DeckVersions.kt:51` |
| yes | yes | no | no | no | yes | | 1 | `ai/lab/LabTrial.kt:170` |
| yes | yes | no | no | yes | no | | 1 | `ai/seminar/SeminarCodec.kt:10` |
| yes | yes | yes | no | yes | no | | 1 | `cards/BanlistStore.kt:40` |

The ones stage R2 meets first:

| Site | What it reads and writes |
| --- | --- |
| `data/PreferencesRepository.kt:31` | The settings rows `deckbuilder.ui`, `neue.ui` and `neue.webs` |
| `prep/PrepModel.kt:198` (`PrepCodec`) | The settings row `neue.prep` |
| `data/CardRepository.kt:220` (`recordJson`) | The settings row `card.pool` |
| `data/DeckRepository.kt:35` | A deck's payload column, as an untyped object |
| `backup/Backups.kt:58`, `sync/Sync.kt:173` | A backup's manifest, decks and settings. Sync's manifest and decks |

Beside the table:

- **The default `Json`, with no settings,** parses untyped values in eleven files (`Json.parseToJsonElement`, 14
  uses), writes once (`core/ai/report/book/GuideCardLinks.kt:48`), decodes once and strictly on purpose
  (`core/ai/report/book/BookNotes.kt:161`), and is `DeckQr`'s `compact` (`core/ydk/DeckQr.kt:68`).
- **Annotations.** `@Serializable` 761 times in 176 files, `@SerialName` 299 in 18, `@EncodeDefault` 31 in 12,
  `@Transient` 21 in 7. A `@SerialName` is the stored key, whatever the property is called:
  `NeuePreferences.autoSave` is stored as `autoSaveOn` (`core/prefs/NeuePreferences.kt:474`). A `@Transient` property
  is never stored.
- **Sealed types are told apart by the discriminator key alone.** `core/` uses none of `SerializersModule`,
  `@Polymorphic`, `@JsonNames`, `@JsonClassDiscriminator`, `@Required`, `@Contextual`,
  `JsonContentPolymorphicSerializer` or `JsonTransformingSerializer`.
- **Other modules have their own sites:** 24 in `app/neue` and one in `app/guest`, none listed here.

### Custom readers

Three hand-written serializers and three codecs keep what a typed reader would drop. A port of each keeps the same
content and writes it back.

| Where | What it keeps |
| --- | --- |
| `LenientAction`, `core/duel/DuelLog.kt:409` | A duel action this build does not know, as `DuelAction.Unknown` holding the object as read. Run: it writes back with its own key order and its `null`s, and `3.50` as `3.5`. |
| `BlockList`, `core/ai/report/book/GuideBook.kt:680` | A guide block of a later kind, as `Block.Unknown`. Run: written back in its own key order, its `type` key where it stood, `1.50` as `1.5`. |
| `Lenient<T>`, `core/duel/effects/FxCodec.kt:45` | The same for every family of the effects' vocabulary (its own comment: "`LenientAction`'s way"). |
| `DeckGroupsCodec.write`, `core/deck/DeckGroupsCodec.kt:148`. `SidingCodec.write`, `core/siding/DeckSiding.kt:212` | Every key of a deck's payload that is not theirs, in the order read, before the keys they rewrite whole. `docs/formats/YDKX.md` is the authority on the payload. |
| `BookNotes.read` and `write`, `core/ai/report/book/BookNotes.kt` | Root keys, a mark's extra keys, and whole marks and review records this build cannot read. A review record goes through the strict default `Json`, so one with a newer field is kept whole and not half read. |

A typed document read by anything else loses what it does not know at its next save. The table is the readers found
by reading the codecs the stored formats name. It is not proven complete.

### Where bytes matter

A hash taken over JSON that Kotlin writes makes that text part of the format. There the Rust writer has to give the
same bytes: properties in declaration order, the discriminator first, numbers as in the tables above, the same
escapes, the same defaults and nulls written or left out, and the same layout.

| Hash | What is hashed | Written by | What depends on it |
| --- | --- | --- | --- |
| `GuideReview.scan`, `core/ai/report/book/GuideReview.kt:71` | The book in pretty form (`:84` and `:165`), a chapter's heading in compact form (`:147`), and `JsonElement.toString()` of each block (`:156-159`). `hash` (`:41`) puts each part's length before it, counted in UTF-16 units. | `GuideBook.write` and `GuideBook.json` | The revision kept beside every review decision (`:103-105`). One byte of difference and every decision kai saved reads as stale. Stage R7. |
| `GuideReview.triage`, `:180` | The book's text as it was handed to the reviewer | whatever exported the book | A findings file is refused unless its `book_sha256` matches. Stage R7. |
| `Seen.fingerprint`, `core/duel/search/Seen.kt:115` | A `DuelView` | `DuelCodec.json` | The seed of the search: "the same table, the same worlds". Stage R4 is proven by the same moves on the same seeds. |
| `Provenance.viewHash`, `core/duel/Provenance.kt:72` | A `DuelView` | `DuelCodec.json` | Stamped into the log entry of each move Ai makes. Stage R4. |
| `FxCodec.hash`, `core/duel/effects/FxCodec.kt:137` | A card's script without its source | `FxCodec.json` | "What a tag and a verdict name it by." Stage R4. |
| `MapperVocab.hash`, `core/duel/mapper/TrainingExport.kt:65` | `vocab.json`, an object built by hand and printed with `toString()` | `MapperVocab.json` | The trainer stamps it into a checkpoint. Stage R4. |
| `SleepRev.of`, `core/ai/brain/sleep/Sleep.kt:180` | A playbook entry with every default written. The hash is a 64-bit FNV-1a over UTF-16 units. | `Json { encodeDefaults = true }` | The revision a sleep's operation and a Heavy Swarm draft carry. An entry whose revision differs is refused as edited since (`core/ai/brain/sleep/SleepOps.kt:20`, `core/ai/swarm/keep/KeepApply.kt:45`). Stage R6. |
| `LocalItem.of`, `core/sync/Sync.kt:69` | Every synced file's bytes | whatever wrote the file | The file's name in the store, `blobs/<sha-256>`. Stage R7. |

The other places:

- **A block of an unknown kind is hashed as it was read.** Its `toString()` keeps `1.50`. Written and read again it is
  `1.5`. The value type has to keep both.
- **The settings that travel are written with their top-level keys sorted,** "so the same settings are always the
  same bytes and the same hash" (`SyncedPrefs.bytes`, `core/sync/SyncedPrefs.kt:117`). Run: keys inside a nested object
  stay in declaration order, and a `null` is left out. A deck travels as `SyncedDeck` written by `Sync.json`
  (`core/sync/SyncedDeck.kt`). Two apps that write the same settings or the same deck as different bytes give them two
  hashes, and each then sees a change the other made.
- **A merge compares numbers as text.** `JsonMerge.threeWay` (`core/sync/JsonMerge.kt`) tests values with `==`, which
  for a number is its text.
- **Three payload tests compare text.** `OldDataTest` asserts `old.toString() == write(old, stored).toString()` for a
  deck's payload, so an unchanged payload comes back with its keys in the order read and its numbers as written.
- **The confirmations file is asserted byte for byte:** `assertEquals(text, Schedules.writeConfirmed(read))` in
  `OldDataTest.aDesksConfirmationsFromO2cStillRead`.
- **A deck's payload is written on one line** (`YdkCodec.write`, `core/ydk/YdkCodec.kt:138`). Before 1.1.96 it was
  pretty-printed, and a reader that read on took its bare digits for Side Deck cards (`docs/formats/YDKX.md`).
- **A hash of text is a hash of the JVM's UTF-8.** Run: half a surrogate pair is written as the one byte `3F`, so
  `Sha256.hex("\uD800")` equals `Sha256.hex("?")`. `hex_text` in `rust/crates/neue-core/src/sync/sha256.rs` says the
  same, and warns that `String::from_utf16_lossy` writes U+FFFD, which gives one text two hashes.

`core/` calls `Sha256.hex(` 38 times in 19 files and writes a 64-bit FNV-1a out by hand in 15. The table is the calls
found that hash JSON an encoder wrote. The rest hash text that code builds field by field, and a port carries each as
that code.

## What `OldDataTest` holds

`app/core/src/commonTest/kotlin/com/kaiharimoto/mastertool/core/compat/OldDataTest.kt` is the only file in `compat/`:
2,589 lines and 123 tests. Each test holds one or more documents as an older build wrote them and asserts that they
still read. A release that changes what is stored adds the old shape here in the same commit.

What a porter needs to know about it:

- **Every shape is a Kotlin string inside a test function.** There are no resource files under `commonTest` or
  `jvmTest`. The file holds about 284 raw strings (568 `"""` on 350 lines).
- **The tests assert on decoded Kotlin values,** field by field, and not on golden output. The exceptions are the text
  comparisons listed under "Where bytes matter".
- **The settings are decoded as `PreferencesRepository` decodes them:** `private val prefs = Json { ignoreUnknownKeys =
  true; encodeDefaults = true }` (`:125`), then usually `sanitised()`. 35 of the file's 79 typed `decodeFromString`
  calls read `NeuePreferences`.
- **No settings test asserts that an unknown key is written back.** `settingsFromALaterVersionStillReadHere` only
  reads. The settings tests that say "kept" keep an unknown value of a known string field (`look`, `logo`). The tests
  that hold unknown content through a write are the deck payload's three and the guide's (348, 1791). The effects'
  (997, 1011) hold that a script of a later vocabulary is never decoded, and so never written over.

The shapes, by store. "Reader" is the stage whose row in `RUST-PLAN.md` §2 names the code that reads the shape. The
plan lists no files, so the column is a reading of its words. The number after a name is the line of its `fun`.

| Store | Tests | What the shapes hold | Reader |
| --- | --- | --- | --- |
| Settings, `neue.ui` | `settingsFromTheFirstDesktopBuildsStillRead` 128, `settingsFromBeforeNeueUiReadTheirLookFromTheTheme` 142, `settingsFromBeforeTheLogoReadAsAisAndAnUnknownLogoIsKept` 161, `aBasicLogoChosenInItsDayIsKeptAndTheIconIsAis` 177, `settingsFromBeforeTheGiveBackPreferenceGiveMemoryBack` 190, `settingsFromBeforeMaterialReadKaisMaterialWithMotionOn` 201, `aiSettingsFromBeforeTheTiersReadAsTheyBehaved` 219, `settingsFromBeforeTheOperatorReadItAsOff` 229, `settingsFromBeforeTheRendererChoiceDrawAsTheyDid` 245, `settingsFromBeforeTheLabReadItsDefaultBudget` 254, `settingsFromALaterVersionStillReadHere` 270, `theDuelsSettingsBeforeE3bLeaveAisSeatToTheModel` 1442, `aConnectionAsH8WroteItHasNoLimitAndANewerCeilingPassesAnOlderBuild` 1702, `aiPrefsAndSpawnsFromBeforeRoutesRead` 2054, `aSleepProfileAndRoutesWithTheirConnectionsInsideRead` 2222 | The first desktop document (five keys, one of them `autoSaveOn`, one read by nothing since) reads with every later field at its default. A nested document that is absent reads as its default. A key from a later build is skipped at the top and inside a nested document. A string value this build does not know is kept and written back. | R2 |
| Settings inside other tests | `duel` in 432, 673 and 776. `world` in 537 and 564. `present` in 823. `record` in 884. `mapperTrain` in 1255. Heavy Swarm's switches in 2233 and 2248. | The nested documents as the builds that introduced them wrote them. | R2 |
| Pool record, `card.pool` | `aPoolRecordFrom1099ReadsAsFetchedWithoutReleaseData` 278 | A record without `misc` reads it as false. | R2 |
| Deck payload | `aGroupsPayloadFromBeforeSetsReadsAsOneSetAndWritesBackTheSame` 289, `aQuestionFromBeforeConditionsReadsWithNoneAndWritesBackTheSame` 301, `aSidePlanFromBeforeCopiesWerePickedReadsAndWritesBackTheSame` 317 | `groups` before sets of groups, a goal before conditions, a side plan before copies were picked. Each is written back as the same text. | R1 |
| Sync and backup manifests | `syncFilesFromALaterVersionStillRead` 330 | A manifest with `format` 2 and keys no build knows still reads, for both. | R2 for the backup's. Sync is R7. |
| Banlist cache | `aBanlistCacheFrom111StillReads` 919 | The cache of a dated banlist. | R1 |
| Webs, Prep, reviews, drills | `aWebAndAnEventFromBeforeTheEventReadWithNoSourceAndNoRestOfTheRoom` 1341, `gamesAndPrepFromBeforeVersionsReadWithNoOpponentListNoHandAndPeopleOnly` 1364, `aGameFromBeforeItsLoggerWasKeptReadsAsNotAisAndAReviewFromBeforeItsPriorReadsWithNone` 1388, `aReviewWithItsWaysAsF3WroteItReadsAndAMistakesDrillKeepsItsKey` 1526 | The `neue.webs` and `neue.prep` documents before fields were added, and a replay's review. | The two documents sit in R2's table. Their pages are R7. |
| Reader's guide, notes, suggestions | `aReadersGuideFrom1067StillReads` 338, `aReadersGuideWithABlockKindFromALaterVersionStillReads` 348, `aReadersGuideWithTheTextbooksKindsReadsAndRoundTrips` 361, `editorSuggestionsAsFirstWrittenReadAndRoundTrip` 386, `aReadersGuideFrom1098WithoutItsDeckReadsDeckUnknown` 414, `aGuidesNotesAsH6WroteThemRead` 1667, `aGuidesNotesWithAMarkThisBuildCannotReadKeepTheRestAndTheMark` 1791 | The first book, a block kind from a later build kept and written back, the textbook's kinds, notes with a mark this build cannot read. | later (R7) |
| Duel log and replays | `aDuelFrom1074StillReads` 432, `aReplayFrom1075StillReads` 660, `aDuelFrom1077StillReads` 673, `aDuelFrom1095WithRollsAndFlipsStillReads` 700, `aThrowFrom1096PlaysAsItDidAnd119sStowReadsBack` 714, `aDuelFrom1085WithUnstampedTokensAndLocksStillReads` 741, `aDuelFrom1086BeganWithoutTheDiceAnd1087sOpeningRollReadsBack` 776, `aDuelAndAReplayWithoutProvenanceStillReadAnd112sShapeReadsBack` 939, `aDuelWithoutEffectTagsStillReadsAnd120sTagsReadBack` 979, `aMoveByTheSearchSaysSoAndOneBeforeE3ReadsWithNone` 1601, `aMoveBeforeK2HasNoOperatorAndASwarmEntryByTheOperatorReads` 1612, `aDuelHeaderBeforeE2DealsAsItDidAndAForksStartReadsBack` 1626 | The log release by release, with an action from a later build kept. Several play the log and assert the table. | later (R4) |
| Duel records | `aDuelRecordWithoutAKindIsATableDuelAndAnAiVsAiRecordIsNeverAGameAgainstAPerson` 1105, `recordsFromBeforePhaseGReadWithNoPrintAndTheirPrintsReadBack` 1304, `anAiVsAiRecordFromBeforeTheSeriesTagReads` 2210 | A finished duel's record. 1304 also holds a Prep game, a Shootout trial, and the reports and the evidence ledger as bare arrays. | later (R4) |
| Shootout | `aShootoutTrialFrom114ReadsWithNoDrawsAndATrialWithDrawsReadsBack` 451, `aShootoutTrialFromBeforeTheSixthReadsWithNoneAndItsSixthReadsBack` 465, `aShootoutFrom112StillReads` 478, `aShootoutTeachingAiStillReads` 500, `aShootoutTrialAs1188WroteItReadsWithNoReasonsAndANewerOnesReasonsRead` 1718, `aShootoutReadingOfTheDeckAs1191WroteItReads` 1737, `aShootoutAblationAs1192WroteItReads` 1754, `aShootoutVerdictWithoutTheRubricsTimeReadsAsBeforeAndOneWithItReadsBack` 1770 | Trials and their later fields, the reading of the deck, the ablation. | later (R4, R7) |
| World | `aWorldFrom1097StillReads` 537, `aWorldFrom1097OpensOnADesktop` 564, `aDeskFromANewerBuildReads` 596, `aDesksTabsFromBeforeTheirGroupsRead` 619, `anAppFromANewerBuildReads` 635 | A world, its desk and an app, older and newer than this build. | later (R7) |
| Present and takes | `aPresentationFrom1070StillReads` 804, `presentSettingsFrom1071StartInMasterUi` 823, `aPresentationBroken1072ReadsRepaired` 836, `moduleSlidesAndEndCardsFrom1071StillWork` 847, `aCameraElementFrom1070MovesTheSlidesCamera` 867, `aTakeFrom1113StillReadsAndRecordingSettingsAreTheDevicesOwn` 884, `aTakeMadeOnAPhoneAsI9WritesItReads` 906 | Presentations, one read repaired, and takes. | later (R7) |
| Effects and goldfish | `aVocabularyOneScriptReadsAndANewerOneIsKeptUnread` 997, `aCompiledScriptWithItsSourceAndAReviewStillReadAndANewerScriptIsNeverCompiledOver` 1011, `theAskedListAsStep2WritesItReadsAndALaterOnesKeysAreSkipped` 1038, `theGoldfishFilesAsStep4WritesThemReadAndALaterOnesKeysAreSkipped` 1061, `aStressSuiteAsE1WritesItReadsBackAndANewerOnesKeysPassBy` 1426, `anAskAProfileAndACheckFromBeforeO4eReadAsThePersonsAndNone` 2124 | Scripts, the asked list, goldfish results, the stress suite. | later (R4) |
| Mapper | `theMappersFilesAsStepM1WritesThemReadAndALaterOnesKeysAreSkipped` 1213, `theMappersTrainingAsI10WritesItReadsAndALaterOnesKeysAreSkipped` 1255, `aPuzzleAsM4WroteItReadsAndANewerOnesKeysPassBy` 1643 | The Mapper's files, its training files and a puzzle. | later (R4) |
| Proposals | `aProposalFileAsG9WritesItReadsBackAndANewerOnesKeysPassBy` 1412, `aProposalsExpectationSaysWhatMeasuredItAndOneBeforeG22ReadsWithNothing` 1580 | A deck's proposals. | later (R6) |
| Search, ladder, series, coach | `aLadderGameAndASeriesRunFromBeforeSeatsWereNamedByPlaceAreTheirOwnPairing` 1452, `theLaddersBookAsE4WroteItReads` 1469, `aSearchVersionAsE5bWroteItReads` 1485, `aReplaysReviewAsF1WroteItReads` 1503, `aSeriesRunAsG21WroteItReads` 1562 | The ladder's book, a search version, a review, a series run. | later (R4) |
| Ai's conversations and checks | `aConversationFromBeforeChessysVoiceOpensAsAis` 1162, `aClaimBeforeF2IsAFactAndAnOpinionReads` 1545, `aTurnFromBeforeItsSpeakerWasMarkedIsThePersons` 2073, `aConversationFromBeforeTheAdvisorHasNoneAndOneThatUsedItStillReads` 2084, `aUsageASeriesRecordAndABrainCheckFromBeforeTheReviewStillRead` 2141, `aSessionFromBeforeTheProviderMixReads` 2367, `tracesCrewLogsAndConversationsFromBeforeTheServedModelStillRead` 2386 | Conversations and turns before fields were added. | later (R6) |
| Courses, exam, playbook, ledger | `aCourseStudiedBeforeItWentInPartsGoesOn` 1175, `testScoresLogAndTheReplayLibrarysIndexAsFirstWrittenRead` 1809, `aisPredictionsAsFirstWrittenRead` 1835, `aPlaybookAReportAndARunFromBeforeWaveOneRead` 1856, `aPlaybookFromBeforeSleepReadsAndOneWithForwardsRoundTrips` 1902, `anExamSittingFromBeforeTheHandWasShownReadsAsTheFirstExamAndNeverMixes` 1918, `aDecisionWithACheckFromBeforeItsPrintHeldItsChoiceIsNotChecked` 2110, `anOlderCourseFilePointedAtADeckKeepsWhatItHeld` 2169, `sleepsMarksAndArchiveFromBeforeTheyTravelledReadAndMerge` 2184, `aLedgerRecordAWorldScriptProvedBeforeKeepsItsStatusAndSaysItsKind` 2458 | What Ai has learnt of a deck. 1809 holds Test scores' log and the replay library's index as bare arrays. | later (R6) |
| Traces | `aRunTraceAsH8WroteItReads` 1686 | A run's trace. | later (R6) |
| Crews and schedules | `aCrewLogFromO1StillReads` 1953, `aCrewLogWithAProfileFromO2StillReads` 1970, `aResumedCrewLogFromO2bStillReads` 1996, `aScheduleFileFromO2cStillReads` 2033, `aDesksConfirmationsFromO2cStillRead` 2045, `aCrewLogFromBeforeTheEndReasonReadsAsItDidAndTheNewShapeReadsBack` 2474 | Crew logs, folded after reading. The schedule file as a bare array. The confirmations file written back byte for byte. | later (R6) |
| Remote feed and Heavy Swarm | `aRemoteFeedFromBeforeTheDoorReads` 2201, `heavySwarmsDraftAndJournalFromX1Read` 2233, `heavySwarmsCampaignAndLogFromX2Read` 2248, `heavySwarmsHardenedShapesRead` 2270, `heavySwarmsWaitingDraftAndDeckGateRead` 2295, `heavySwarmsFeedAndMessagesFromX3Read` 2309, `heavySwarmsRatingsAndUnitResultsFromX4Read` 2335, `heavySwarmsGateLedgerFromX5Reads` 2351 | Drafts, journals, campaigns and their logs. | later (R6) |
| Seminar | `aSeminarFromTheFirstBuildReads` 2323 | A seminar's timeline. | later (R6) |
| The operator | `anInboxLineAndALogLineFromBeforeAisMessagesReadAsTheyDid` 2436, `anInboxAndItsReadsFromBeforeTheChannelFileStillHold` 2496, `anAnswerKeptBeforeOpenedWasStampedIsNotLightAndOpensAtItsRead` 2519, `feedbackTapsAsFirstWrittenAreRead` 2540, `decisionsOlderBuildsWroteAreReadAsKaisWhenTheyNameNoOne` 2554, `anAliveStampFromBeforeTheServersOwnTimeReadsAsItDid` 2573, `readersFromBeforeTheCadenceExpectNothing` 2583 | The inbox, the log, feedback and decisions. The first three run suspend code over stores. | later (R6) |

### Turning the shapes into fixtures

The plan asks for one rule source: shared fixtures for the cases `OldDataTest` covers (`RUST-PLAN.md` §1). None of the
seven lanes under `fixtures/parity/` holds a stored document yet.

- **An exporter cannot read the shapes where they are.** They are values local to test functions. Either each literal
  becomes a named constant that the test and the exporter both read, or the exporter keeps a second copy. A second
  copy can drift from the file the rule names. The first changes that file.
- **The expected side cannot be copied from the test.** The assertions are Kotlin code. The expected value has to be
  Kotlin's decoded value written out again by the exporter.
- **Ten shapes are string templates,** computed when the test runs: lines 791-792, 853, 1006, 1026, 1181, 1335, 1456,
  1922, 2276 and 2286. They have to be exported from the running test's values. The `$` at 381, 2117 and 2119 is in an
  assertion message.
- **Some expectations need later logic first:** the three `runTest` tests (2436, 2496, 2519), and tests that fold a log
  or pass a fixed clock after decoding.
- **Every decoder is reachable.** Each is called from `commonTest`, so a `jvmTest` exporter in the same module can call
  it, as `ParityFixturesTest` calls the code its lanes cover.
- **The export has to be made by Kotlin at every build.** A new shape appears in `OldDataTest` first. `fixtures/parity/`
  already works this way: written only by Kotlin, and held byte for byte by `ParityFixturesTest`.

## The database

The Rust app opens a copy of the data folder until the gate passes (`RUST-PLAN.md` §3). In that copy the database is
`kai_master_tool.db` (`DATABASE_NAME`, `core/data/DatabaseFactory.kt`). The desktop opens it with SQLDelight's JDBC
driver (`app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/NeueDatabaseDriverFactory.kt`) and Android with its own. The
headless studio's is `neue-kai_master_tool.db`. `rust/` has no SQLite dependency yet.

The schema is `app/core/src/commonMain/sqldelight/com/kaiharimoto/mastertool/core/db/`.

| Table | Columns, in order | Notes |
| --- | --- | --- |
| `cardEntity` (`Card.sq`) | `id`, `name`, `type`, `frameType`, `description`, `race`, `attribute`, `atk`, `def`, `level`, `linkValue`, `linkMarkers`, `pendulumScale`, `archetype`, `imageUrl`, `imageUrlSmall`, `tcgBanStatus`, `ocgBanStatus`, `alternateIds`, then `konamiId`, `tcgDate`, `ocgDate`, `formats`, `genesysPoints` | The card pool. The last five were appended by `3.sqm` and stay last: "`SELECT *` is read by position". `linkMarkers`, `alternateIds` and `formats` are comma-separated text. |
| `cardSyncState` (`Card.sq`) | `id`, `lastSyncEpochMs`, `cardCount` | One row. |
| `deckEntity` (`Deck.sq`) | `id`, `name`, `main`, `extra`, `side`, `notes`, `extendedJson`, `createdAtEpochMs`, `updatedAtEpochMs` | `main`, `extra` and `side` are comma-separated passcodes, and their order is the deck's. `extendedJson` is the deck's payload as compact JSON, or null. |
| `preferenceEntity` (`Preference.sq`) | `prefKey`, `prefValue` | One JSON document a key. |

What a reader has to respect:

- **The version is 4 and only rises.** SQLDelight derives it from the number of migration files, and there are three.
  `MigrationTest.addingATableMovedTheSchemaVersion` asserts 4.
- **The three migrations.** `1.sqm` creates `preferenceEntity`. `2.sqm` changes nothing: release v1.1.0 shipped
  stamped at `user_version` 3, and builds that declared 2 crashed on launch with "Can't downgrade database from version
  3 to 2". `3.sqm` adds the five columns to `cardEntity`, and devices that ran it are stamped 4. The files are never
  renumbered or deleted.
- **A database below 4 is missing columns or a table.** At 1 it has no `preferenceEntity`. Below 4 `cardEntity` has
  19 columns. Kotlin's driver is handed the schema and runs the migrations a file is short of when the app opens it
  (the comments in `1.sqm` and `3.sqm`). The Rust app must not migrate the original before the gate.
- **The row mapper forgives.** `CardMapper` (`core/data/CardMapper.kt`) splits a list on commas, trims each item and
  drops empty ones. A passcode that is not a number is dropped. An attribute it does not know reads as `UNKNOWN` and
  a ban status as `UNLIMITED`. On write a comma inside a value becomes a space.
- **A deck's payload is rewritten at every save.** `DeckRepository.save` (`core/data/DeckRepository.kt`) encodes the
  object again, so its numbers take the encoder's form. It keeps the created time of an existing row and sets the
  updated time to now. `toStored` reads a payload that does not parse as none, and the next save of that deck writes
  none over it.
- **The pool is replaced whole.** `CardRepository.replaceAll` (`core/data/CardRepository.kt`) deletes and inserts in one
  transaction. The pool is fetched by each device and is in no backup.

`MigrationTest` (`app/core/src/jvmTest/kotlin/com/kaiharimoto/mastertool/core/data/MigrationTest.kt`) has four tests:

| Test | What it holds |
| --- | --- |
| `addingATableMovedTheSchemaVersion` | `MasterToolDatabase.Schema.version` is 4. |
| `migratingVersionOneProducesTheCurrentSchema` | The version 1 schema, kept in the test as shipped, migrated to 4 has the same objects in `sqlite_master` and the same column names a table as a fresh create. |
| `anUpgradedInstallKeepsItsDecksAndCanStorePreferences` | A deck stored at version 1 is still there after migrating, and a preference can be stored and read. |
| `aPoolStoredBefore110ReadsWithItsReleaseDataUnknown` | A card stored at version 3 reads at 4 with no dates, no formats and no points. |

Its header says why SQLDelight's own `verifyMigrations` is off: it wants a checked-in database for every old schema.
`RepositoryTest` (24 tests) and `PreferencesRepositoryTest` (9) sit beside it in `jvmTest`.

## The documents in the settings table

Five keys are ever written to `preferenceEntity`. Only `PreferencesRepository` and `CardRepository` touch the table.

| Key | Type | Read | Written |
| --- | --- | --- | --- |
| `neue.ui` (`NeuePreferences.KEY`) | `NeuePreferences`, with Ai's settings `AiPrefs` inside it as `ai` | `loadNeue`: typed. A document that fails reads as `NeuePreferences.DEFAULT`. Then `sanitised()`. | `saveNeue`: `sanitised()`, then every field. |
| `deckbuilder.ui` | `UiPreferences` (`core/prefs/UiPreferences.kt`) | `load`: the same pattern. | `save`: the same. |
| `neue.webs` (`WebLibrary.KEY`) | `WebLibrary` (`core/web/DeckWeb.kt`) | `loadWebs`: a document that fails reads as `WebLibrary.EMPTY`. No repair. | `saveWebs` |
| `neue.prep` (`PrepDoc.KEY`) | `PrepDoc` (`core/prep/PrepModel.kt`) | `loadPrep` through `PrepCodec.decode`: lenient and coercing. Blank or failing reads as `PrepDoc.EMPTY`. | `savePrep` through `PrepCodec.encode`: every field. A game's `deckId` has no default, so it is written even as `null`, and a game without the key loses the document. |
| `card.pool` (`PoolRecord.KEY`) | `PoolRecord` (`core/data/PoolSync.kt:17`) | `CardRepository`: a record that fails reads as none. | Defaults are left out. |

The first four are read and written in `core/data/PreferencesRepository.kt`, whose comment says a corrupt document is
replaced and not surfaced. `PreferencesRepositoryTest.aCorruptDocumentFallsBackToDefaults` holds it.

### `neue.ui`

- **It is one object of 70 keys, written whole every time.** Run: the default document is 3,927 characters, its keys
  stand in declaration order, and `ai` has 38 keys. `NeuePreferences.DEFAULT.sanitised()` equals `DEFAULT`
  (`NeuePreferencesTest.defaultsAreAlreadySanitised`).
- **Seven top-level properties are nullable, and the row writes them as `null`:** `look`, `window`, `defaultDeckId`,
  `poolList`, `activeList`, `textScale` and `orientation`. So does `mapperTrain` for its `plan` and `probe`. A backup's
  copy of the same document leaves every `null` out (run: 63 top-level keys against the row's 70).
- **Two stored names are not the property's.** `autoSave` is stored as `autoSaveOn` (`:474`). `HardwareProbe`
  (`core/duel/mapper/train/HardwarePlan.kt:20`) stores five of its six properties as `device_name`, `memory_bytes`,
  `cpu_cores`, `torch` and `steps_per_s`.
- **Six properties are 32-bit floats:** `scale`, `poolWidth`, `inspectorWidth`, `deckZoom`, `groupGap` and `textScale`.
  Run: 1.15 is written `1.15` and a whole value as `440.0`. Widened to 64 bits before writing, 1.15 would be
  `1.149999976158142`. `MaterialSettings` holds doubles.
- **`arts` is a map from integer to integer,** written `{"14558127":14558128}`. `covers` maps a deck's id to a list of
  integers.
- **Two properties are enums, and an unknown name loses the document:** `theme` (`PAPER`, `INK`) and `plan.tier` inside
  `mapperTrain` (`S`, `M`, `L`). Every other choice is a string, so that a later value is not a failure.
- **Three types have required properties:** `WindowBounds` (`x`, `y`, `width`, `height`), `CardList` (`id`, `name`) and
  `AiConnection` (`id`, `provider`). Every other property in the document has a default.
- **One default is computed.** A missing `phoneOverview` is true exactly when `phoneCardSize` is `STANDARD` (`:547`,
  run).
- **Unknown keys do not reach the row.** The row is always the typed value encoded. Sync builds a merged settings file
  without types (`SyncEngine.merge`, `core/sync/SyncEngine.kt:225`), so a key this build does not know can pass
  through that file. It is applied to the device typed (`SyncedPrefs.apply`, called from
  `app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/sync/NeueSyncLocal.kt:145`) and saved by `NeueState.update`.
- **`sanitised()` (`:636-672`) runs on every read and every write.** It clamps each number to its range and reads one
  that is not finite as its default. It snaps `textScale` to the nearest of its three steps. A blank string, or a
  word outside a field's own set (`contrast`, `shotStyle`, `sidingView`, the two arrangements, `phoneDockStop`,
  `phoneCardSize`), becomes the default, and an `orientation` outside its set becomes `null`. `legalAsOf` is kept only
  when it is a date. It keeps the last three distinct covers of a deck, drops an art that is the card itself, and
  drops a window that is not finite or is under 1024 by 680. It calls `OperatorPrefs.sanitised()` and
  `AiPrefs.sanitised()` (`:284`), which calls `TierPrefs`', `RoutePrefs`' and `SleepProfile`'s and
  `GiftCollection.sanitised`. Run: covers `[1,2,3,4,4]` become `[2,3,4]`, and arts `{"7":7,"8":9}` become `{"8":9}`.
  A Rust writer that skips it writes a document Kotlin changes at its next save.
- **Fields nothing reads are still written:** `lensKeys`, `extraSideVisible`, `logo` and `ai.courseCap`.

The document's types, walked from the serializer (run): 30 in 16 files.

| File under `core/` | Types (properties) |
| --- | --- |
| `prefs/NeuePreferences.kt` | `NeuePreferences` (70), `AiPrefs` (38), `AiConnection` (9), `TierCeiling` (3), `TierPrefs` (3), `CardList` (3), `WindowBounds` (5), enum `NeueTheme` |
| `look/material/MaterialSettings.kt` | `MaterialSettings` (23), `Reactions` (3), `Reaction` (3), `Ink` (2), `Band` (4) |
| `duel/DuelPrefs.kt` | `DuelPrefs` (26) |
| `duel/mapper/train/TrainWords.kt`, `HardwarePlan.kt` | `MapperTrainPrefs` (4), `HardwarePlan` (7), `HardwareProbe` (6), enum `ModelTier` |
| `world/WorldPrefs.kt` | `WorldPrefs` (8) |
| `sync/SyncedPrefs.kt` | `SyncPrefs` (7) |
| `present/PresentModel.kt` | `PresentPrefs` (7) |
| `present/record/TakePaths.kt` | `RecordPrefs` (7) |
| `ai/brain/sleep/SleepProfile.kt` | `SleepProfile` (6) |
| `ai/lab/LabBudget.kt` | `LabPrefs` (6) |
| `duel/lounge/LoungePrefs.kt` | `LoungePrefs` (6) |
| `operator/OperatorPrefs.kt` | `OperatorPrefs` (6) |
| `ai/crew/Routes.kt` | `RoutePrefs` (2), `Route` (4) |
| `ai/seminar/Seminar.kt` | `SeminarPrefs` (2) |
| `start/StartSteps.kt` | `StartPrefs` (2) |

The repair also reads `Legality.isDate` (`core/deck/Legality.kt`), `GroupArrangement` and `GiftCollection`, and the
defaults read `Renderer` (`core/prefs/Renderer.kt`).

Which settings travel between devices is `SyncedPrefs` (`core/sync/SyncedPrefs.kt`): 32 of the 70 keys are in `SYNCED`
and 38 in `DEVICE`, and inside `ai` 24 are in `AI_SYNCED` and 14 in `AI_DEVICE`.
`SyncTest.everySettingIsSortedIntoTravelsOrStays` fails when a field is in neither.

### `deckbuilder.ui`

This is the classic tablet app's document, and Neue still uses it. `DeckLayoutState`
(`app/builder/src/commonMain/kotlin/com/kaiharimoto/mastertool/ui/deckbuilder/DeckLayoutState.kt`) loads it, migrates
it by `layoutVersion` and saves it. Neue reads `format` and `searchEffects` from it, sync sends those two as
`prefs/format.json`, and a backup carries the whole document. Its closure is 14 types (run): `UiPreferences` (24
properties), `SectionPreferences` (required `weight` and `columns`), `StageTuning` and its five parts under `core/tune/`,
and six enums (`SortMode`, `PoolStop`, `Format`, `ThemeMode`, `Scene`, `DeskLight`). It is read without coercion, so an
unknown name in any of the six loses the document.

## Backups

A backup is read through the app and never as a copy of the database, so that an old one restores into any later
version. `docs/formats/NMTBACKUP.md` is the format's authority. The model is `core/backup/Backups.kt`. The zip work is
`BackupCenter` (`app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/backup/BackupCenter.kt`, `write` at `:234` and
`restore` at `:140`).

- **The file.** A deflated zip named `.nmtbackup`. Entries are written in a fixed order with `manifest.json` last. A
  reader finds the manifest by name.
- **The entries.** `decks/<id>.json` (`BackupDeck`), the four documents `prefs/neue.ui.json`,
  `prefs/deckbuilder.ui.json`, `prefs/neue.webs.json` and `prefs/neue.prep.json`, and the folders `ai/`, `custom-art/`,
  `present/`, `duel/`, `world/`, `shootout/`, `deckversions/` and `effects/`, each with the exclusions the format
  document lists.
- **The codec.** `Backups.json` writes every field and leaves out `null`. A deck's lists are arrays of passcodes here,
  not the database's text.
- **What a restore checks.** A file is a backup when `manifest.json` reads. The manifest's `format` and `version` are
  never looked at.
- **How each entry goes back.** A deck is saved through `DeckRepository.save` under the id inside it, so its times are
  not restored. A settings document is decoded and stored, and one that does not decode is skipped. A file is written
  only when `InboundPath.safe` passes its name and its real path lies inside the data folder. An entry no rule names is
  skipped. Nothing made since the backup is deleted.
- **What a restore keeps of this device.** The code keeps more than the format document says. `NMTBACKUP.md` names
  `sync`, `start` and `window`. `BackupCenter.restore` (`:196`) also keeps `operator`, `world`, `lounge`, `mapperTrain`
  and `record`, and inside `ai` the three Heavy Swarm switches. It also restores Heavy Swarm's record by name
  (`InboundPath.restorable`, `:164`).
- **What is not in one.** Keys, the card pool, downloaded art, takes, traces, logs and sync's state, as the format
  document lists. `guide-art/` is not there either: `write` has an entry for `custom-art/` (`:273`) and none for
  `guide-art/`, so a stock backup cannot reproduce a guide's custom covers (`RUST-PLAN.md`, "Guide assets").

Held by `BackupRoundTripTest` (`app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/BackupRoundTripTest.kt`, two tests):
`aBackupRestoresTheWorkAsItWasAndNeverCarriesTheKeys`, and `anOldBackupRestoresAndNoUnsafeNameIsWritten`, which builds a
zip in 1.0.69's shape by hand (a manifest without `device` and `files`, a deck without a side or notes). The repository
holds no backup file made by a shipped build.

## Stage R2, in order

`RUST-PLAN.md` §2 gives R2 as "SQLite schema 4 and migrations, `NeuePreferences`, `AiPrefs`, document defaults and
unknown fields", proven by "Current `OldDataTest` fixtures, backup restore and the checks in §3". §3 is the gate before
the Rust app writes kai's data:

1. A copy of kai's real data folder opens with nothing lost, read and written back equal as data.
2. Kotlin reads what Rust wrote and Rust reads what Kotlin wrote, on every shape.
3. A backup made by each shipped Kotlin version restores into Rust.

Each item below needs the ones above it. "Serves" names the conditions it is needed for.

| Order | Item | Kotlin | Tests | Serves |
| --- | --- | --- | --- | --- |
| 1 | A JSON value that behaves as `JsonElement` does, with both printers | none: it is the library | the run tables above | 1, 2 |
| 2 | The schema and its three migrations | `Card.sq` 64 lines, `Deck.sq` 40, `Preference.sq` 27, `1.sqm` 14, `2.sqm` 15, `3.sqm` 13 | `MigrationTest` 4 | 1, 3 |
| 3 | The repositories and the row formats | `core/data/`: `DatabaseFactory.kt` 22, `CardMapper.kt` 61, `CardRepository.kt` 229, `DeckRepository.kt` 115, `PreferencesRepository.kt` 118, `PoolSync.kt` 183 | `RepositoryTest` 24, `PreferencesRepositoryTest` 9 | 1, 2, 3 |
| 4 | `neue.ui`: the 30 types and `sanitised()` | `core/prefs/NeuePreferences.kt` 737, `Renderer.kt` 50, and the 15 other files of the table above | `NeuePreferencesTest` 12, `RendererTest` 3, `OldDataTest`'s settings rows | 1, 2, 3 |
| 5 | `deckbuilder.ui` | `core/prefs/UiPreferences.kt` 353, `core/tune/` | `UiPreferencesTest` 17 | 1, 2, 3 |
| 6 | `neue.webs`, `neue.prep`, `card.pool` | `core/web/DeckWeb.kt`, `core/prep/PrepModel.kt`, `core/data/PoolSync.kt` | `OldDataTest` 278, 1341, 1364, 1388 | 1, 2, 3 |
| 7 | Which settings travel | `core/sync/SyncedPrefs.kt` 123 | `SyncTest` 12 | 2, once cloud writes are on |
| 8 | `OldDataTest`'s shapes as shared fixtures | the 2,589 lines of the test | its 123 tests | 2 |
| 9 | Backups | `core/backup/Backups.kt` 84, `BackupCenter.kt` 361, `core/sync/InboundPath.kt` | `BackupRoundTripTest` 2 | 3 |

What the gate asks for that nothing holds yet:

- **Rust to Kotlin has no harness.** The `kotlin` job of `.github/workflows/rust.yml` exports Kotlin's answers and
  Rust compares against them. Nothing feeds bytes that Rust wrote to a Kotlin decoder, which is half of condition 2.
- **Condition 1 names more than R2 ports.** Guides, playbooks, ledgers, replays and records are read by code the plan
  puts in R4, R6 and R7. At the end of R2 they can only be carried untyped, which is item 1, or left as files the Rust
  app does not open.
- **"Equal as data" has no stated baseline.** Kotlin's own round trip changes a document, as the rule section shows.
- **Condition 3 has no backups to run.** No file made by a shipped build is in the repository, and the format document
  does not list which releases changed what a backup holds.
- **Nothing opens a copy yet.** `rust/crates/neue-profile` is the wall round Kotlin's data, and it knows a Kotlin data
  folder by `neue.lock` and the database's names (`fingerprint`). `rust/crates/neue-core` holds no model of a stored
  document.
- **The plan's R2 row does not name `deckbuilder.ui`, `neue.webs` or `neue.prep`.** They are in the same table of the
  same database, and a backup carries all three.

## Not established

(to be written)
