//! `OldDataTest`'s documents, read out of the Kotlin test as it stands: every shape an older build stored, each handed there to the
//! codec that reads it.

#![allow(dead_code, clippy::expect_used, clippy::panic)] // Each test file takes what it needs; one says what is missing by failing.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use neue_core::ai::check::fact_check;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::eval;
use neue_core::ai::playbook::playbook;
use neue_core::ai::remote::{remote_feed, remote_messages};
use neue_core::ai::swarm::keep::keep_journal::DecidedBy;
use neue_core::ai::swarm::rate::competency::Rating;
use neue_core::ai::swarm::swarm_feed;
use neue_core::backup::{self, BackupManifest};
use neue_core::cards::banlist_store;
use neue_core::deck::deck_groups_codec;
use neue_core::duel::effects::card_script::FxMemo;
use neue_core::duel::effects::fx_asks::FxAsk;
use neue_core::duel::mapper::puzzle::map_puzzle;
use neue_core::duel::mapper::stress::stress_suite;
use neue_core::duel::mapper::train::{gate_set, train_ladder, train_loop};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::search::ladder::ladder;
use neue_core::json::{self, Element};
use neue_core::kotlinx::{self, Typed};
use neue_core::operator::operator_inbox;
use neue_core::operator::operator_log::{self, OperatorAlive};
use neue_core::siding::deck_siding;
use neue_core::stored::documents;
use neue_core::stored::generated::{AiConnection, DeckWeb, DuelPrefs, NeuePreferences, PoolRecord, WebLibrary};
use neue_core::sync::sync as syncing;
use neue_core::world::apps::ui_tree;

/// Whether a document reads, and what was read is the same once it is written and read again.
type Reads = fn(&str) -> bool;

/// Where the app keeps what a codec reads.
#[derive(Clone, Copy)]
enum Kept {
    /// A file of the data folder, whose reading is `neue_store::files`'.
    File(&'static str),
    /// A document of the database, or a part of one or of a file: what reads it.
    Part(Reads),
}

use Kept::{File, Part};

fn same<T: PartialEq>(read: Option<T>, again: impl Fn(&T) -> Option<T>) -> bool {
    read.is_some_and(|value| again(&value).as_ref() == Some(&value))
}

/// For what cannot be compared: what is written of it is written the same again.
fn written(text: &str, again: impl Fn(&str) -> Option<String>) -> bool {
    same(again(text), |first| again(first))
}

fn typed<T: Typed + PartialEq>(text: &str) -> bool {
    let read = |text: &str| kotlinx::decode::<T>(text, &backup::CONFIG).ok();
    same(read(text), |value| read(&kotlinx::encode(value, &backup::CONFIG).ok()?))
}

/// The keys of a deck's payload: its groups and its siding, each read, and written into the payload with nothing else touched.
fn payload(text: &str) -> bool {
    let Ok(Element::Object(old)) = json::parse(text) else { return false };
    let (groups, siding) = (deck_groups_codec::read(Some(&old)), deck_siding::read(Some(&old)));
    let held = [("groups", groups.groups.groups.is_empty()), ("siding", siding.matchups.is_empty())];
    held.iter().all(|(key, none)| old.get(key).is_none() || !none)
        && same(Some(groups), |g| Some(deck_groups_codec::read(deck_groups_codec::write(Some(&old), g).as_ref())))
        && same(Some(siding), |s| Some(deck_siding::read(deck_siding::write(Some(&old), s).as_ref())))
}

/// Kotlin's calls that read a document, and where the app keeps such a one. What stands between a call's name and the document is
/// passed over: `decodeFromString(X.serializer(), …)` is asked for as `X.serializer(), `.
const CODECS: &[(&str, Kept)] = &[
    ("GuideBook.read(", File("ai/guides/*.book.json")),
    ("BookNotes.read(", File("ai/guides/*.notes.json")),
    ("BookSuggestions.read(", File("ai/guides/*.suggestions.json")),
    ("ReportLog.read(", File("ai/reports/*.json")),
    ("Ledger.read(", File("ai/evidence/*.json")),
    ("PlaybookCodec.read(", File("ai/playbooks/*.json")),
    ("ExamLog.read(", File("ai/exams/*.json")),
    ("ExamLog.readSitting(", File("ai/exams/*.sitting.json")),
    ("ProposalCodec.decode(", File("ai/proposals/*.json")),
    ("ProposalBook.serializer(), ", File("ai/proposals/*.json")),
    ("Predictions.read(", File("ai/predictions.json")),
    ("Feedback.read(", File("ai/feedback.jsonl")),
    ("CourseCodec.read(", File("ai/courses/*/course.json")),
    ("ReplayLibrary.readIndex(", File("ai/replays/library.json")),
    ("SeminarCodec.read(", File("ai/seminars/d/*.json")),
    ("AiSession.serializer(), ", File("ai/sessions/*.json")),
    ("CrewLog.read(", File("ai/crews/*/log-1.jsonl")),
    ("Schedules.read(", File("ai/schedules.json")),
    ("Schedules.readConfirmed(", File("ai/run/confirmed.json")),
    ("TraceBook.read(", File("ai/traces/*.jsonl")),
    ("BrainChecks.read(", File("ai/brain/*.checks.json")),
    ("SyncMerges.brainMarks(null, ", File("ai/brain/*/items.json")),
    ("SleepCodec.archive(", File("ai/brain/*/archive.json")),
    ("PlaybookSeriesRecord.read(", File("ai/brain/*/playbook-series.json")),
    ("CampaignCodec.read(", File("ai/swarm/*/campaign.json")),
    ("CampaignLog.read(", File("ai/swarm/*/log.jsonl")),
    ("KeepJournal.read(", File("ai/swarm/*/journal.jsonl")),
    ("GateLedger.read(", File("ai/swarm/*/gates.jsonl")),
    ("DraftCodec.read(", File("ai/swarm/c/drafts/*.json")),
    ("DuelCodec.decode(", File("duel/replays/*.json")),
    ("DuelResultCodec.decode(", File("duel/records/*.json")),
    ("ReviewCodec.decode(", File("duel/coach/*.json")),
    ("SeriesCodec.decode(", File("duel/series/*.json")),
    ("SearchVersions.decode(", File("duel/search/value-*.json")),
    ("FxCodec.decode(", File("effects/*.json")),
    ("FxReviews.decode(", File("effects/*.review.json")),
    ("FxAsks.decode(", File("effects/asked.json")),
    ("GoldfishCodec.decode(", File("effects/goldfish/*.json")),
    ("MapperPresets.decode(", File("effects/mapper/*/presets.json")),
    ("ShootoutCodec.decode(", File("shootout/d/*.json")),
    ("ShootoutPriorsCodec.decode(", File("shootout/d/*.priors.json")),
    ("JudgeAblation.decode(", File("shootout/d/*.ablation.json")),
    ("DeckVersionCodec.decode(", File("deckversions/d/*.json")),
    ("PresentCodec.decode(", File("present/*.json")),
    ("TakeCodec.decode(", File("present/p/takes/*/take.json")),
    ("WorldCodec.decode(", File("world/*/world.json")),
    ("DeskCodec.decode(", File("world/*/desk.json")),
    ("AppCodec.decode(", File("world/w/apps/*/app.json")),
    // The database's documents.
    ("NeuePreferences.serializer(), ", Part(typed::<NeuePreferences>)),
    ("PoolRecord.serializer(), ", Part(typed::<PoolRecord>)),
    ("WebLibrary.serializer(), ", Part(typed::<WebLibrary>)),
    ("DeckWeb.serializer(), ", Part(typed::<DeckWeb>)),
    ("Json.parseToJsonElement(", Part(payload)),
    (
        "PrepCodec.decode(",
        Part(|t| {
            let read =
                |text: &str| Some(documents::prep(Some(text))).filter(|read| read.readable).map(|read| read.value);
            same(read(t), |doc| read(&documents::prep_text(doc).ok()?))
        }),
    ),
    // Files no kind of `files` reads, each by its own reader.
    ("BanlistCodec.decode(", Part(|t| written(t, |t| banlist_store::encode(&banlist_store::decode(t)?).ok()))),
    (
        "EvalLog.read(",
        Part(|t| {
            same(Some(eval::read(Some(t))).filter(|r| !r.is_empty()), |r| Some(eval::read(Some(&eval::write(r).ok()?))))
        }),
    ),
    ("StressSuite.decode(", Part(|t| same(stress_suite::decode(t), |s| stress_suite::decode(&s.encode().ok()?)))),
    ("TrainLadder.decode(", Part(|t| same(train_ladder::decode(t), |l| train_ladder::decode(&l.encode().ok()?)))),
    (
        "TrainState.decode(",
        Part(|t| same(train_loop::decode_state(t), |s| train_loop::decode_state(&s.encode().ok()?))),
    ),
    ("GateSet.decode(", Part(|t| same(gate_set::decode(t), |g| gate_set::decode(&g.encode().ok()?)))),
    ("LadderCodec.decode(", Part(|t| same(ladder::decode(t), |b| ladder::decode(&b.encode().ok()?)))),
    ("MapPuzzles.decode(", Part(|t| written(t, |t| map_puzzle::encode(&map_puzzle::decode(t)?).ok()))),
    (
        "OperatorLog.read(",
        Part(|t| {
            let all = operator_log::read(t);
            !all.is_empty()
                && same(Some(all), |all| {
                    Some(all.iter().flat_map(|c| operator_log::read(&operator_log::line(c))).collect())
                })
        }),
    ),
    ("OperatorAlive.decode(", Part(|t| same(OperatorAlive::decode(t), |a| OperatorAlive::decode(&a.encode())))),
    (
        "OperatorReader.read(",
        Part(|t| {
            let read = |text: &str| Some(operator_inbox::read_readers(Some(text))).filter(|all| !all.0.is_empty());
            same(read(t), |all| read(&operator_inbox::write_readers(all)))
        }),
    ),
    ("box.restore(sequenceOf(", Part(typed::<operator_inbox::InboxMessage>)),
    ("box.restore(emptySequence(), ", Part(messages)),
    // What goes between devices.
    ("BackupManifest.serializer(), ", Part(typed::<BackupManifest>)),
    (
        "Manifest.serializer(), ",
        Part(|t| {
            let read = |text: &str| syncing::decode::<syncing::Manifest>(text).ok();
            same(read(t), |m| read(&syncing::encode(m).ok()?))
        }),
    ),
    (
        "RemoteFeed.decode(",
        Part(|t| same(remote_feed::decode(t), |f| remote_feed::decode(&remote_feed::encode(f).ok()?))),
    ),
    (
        "SwarmFeed.decodePage(",
        Part(|t| {
            let read = |text: &str| Some(swarm_feed::decode_page(Some(text))).filter(|rows| !rows.is_empty());
            same(read(t), |rows| read(&swarm_feed::encode_page(rows).ok()?))
        }),
    ),
    (
        "RemoteMessages.decode(",
        Part(|t| same(remote_messages::decode(t), |m| remote_messages::decode(&remote_messages::encode(m).ok()?))),
    ),
    // Parts of files.
    ("UiTree.parse(", Part(|t| !matches!(ui_tree::parse(t).problems.first(), Some(why) if why.contains("not JSON")))),
    ("FxMemo.serializer(), ", Part(typed::<FxMemo>)),
    ("FxAsk.serializer(), ", Part(typed::<FxAsk>)),
    ("DuelPrefs.serializer(), ", Part(typed::<DuelPrefs>)),
    ("Provenance.serializer(), ", Part(typed::<Provenance>)),
    ("DecidedBy.serializer(), ", Part(typed::<DecidedBy>)),
    ("RunProfile.serializer(), ", Part(typed::<RunProfile>)),
    ("AiConnection.serializer(), ", Part(typed::<AiConnection>)),
    ("FactCheck.Check.serializer(), ", Part(typed::<fact_check::Check>)),
    ("playbook.Check.serializer(), ", Part(typed::<playbook::Check>)),
    ("ListSerializer(Rating.serializer()), ", Part(typed::<Vec<Rating>>)),
];

/// Messages of the operator's inbox: each read, and the same written and read again.
fn messages(text: &str) -> bool {
    let read = |text: &str| Some(operator_inbox::decode_ai(Some(text))).filter(|all| !all.is_empty());
    same(read(text), |all| read(&operator_inbox::encode_ai(all)))
}

/// A document of `OldDataTest`'s.
pub struct Shape {
    /// The test that holds it.
    pub test: String,
    /// Where the app would keep it; the call that reads it, for one that is no file of its own.
    pub path: String,
    pub text: String,
    /// Whether the test says it reads as nothing.
    pub refused: bool,
    /// What reads it, for one that is no file of its own.
    pub part: Option<Reads>,
}

pub fn kotlin_test() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../app/core/src/commonTest/kotlin/com/kaiharimoto/mastertool/core/compat/OldDataTest.kt");
    fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display())).replace("\r\n", "\n")
}

/// The values of a test that are strings, by their names.
type Named<'a> = BTreeMap<&'a str, String>;

/// `words` with each `$name` in them the value of that name; none where one is anything else. A `$` before no name is itself.
fn filled(words: &str, named: &Named<'_>) -> Option<String> {
    let mut parts = words.split('$');
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        if !part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '{') {
            out.push('$');
            out.push_str(part);
            continue;
        }
        let end = part.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(part.len());
        out.push_str(named.get(&part[..end])?);
        out.push_str(&part[end..]);
    }
    Some(out)
}

/// One string `text` begins with, and what follows it; none for one with more than a name put into it.
fn string<'a>(text: &'a str, named: &Named<'_>) -> Option<(String, &'a str)> {
    if let Some(inside) = text.strip_prefix("\"\"\"") {
        // Quotes beside the last three are the string's own.
        let mut end = inside.find("\"\"\"")?;
        while inside[end + 3..].starts_with('"') {
            end += 1;
        }
        let words = &inside[..end];
        return Some((filled(words, named)?, &inside[end + 3..]));
    }
    let inside = text.strip_prefix('"')?;
    let mut out = String::new();
    let mut letters = inside.char_indices();
    while let Some((at, letter)) = letters.next() {
        match letter {
            '"' => return Some((out, &inside[at + 1..])),
            '$' | '\n' => return None,
            '\\' => out.push(match letters.next()?.1 {
                'n' => '\n',
                't' => '\t',
                other @ ('"' | '\\' | '$') => other,
                _ => return None,
            }),
            other => out.push(other),
        }
    }
    None
}

/// The strings `text` begins with, joined by `+`, and what follows them.
fn joined<'a>(text: &'a str, named: &Named<'_>) -> Option<(String, &'a str)> {
    let (mut out, mut after) = string(text, named)?;
    while let Some(next) = after.trim_ascii_start().strip_prefix('+') {
        let (more, rest) = string(next.trim_ascii_start(), named)?;
        out.push_str(&more);
        after = rest;
    }
    Some((out, after))
}

/// Whether what is read of a document is itself said to be nothing: `assertNull(X.decode(…))`, and not something of what was read.
fn refused(before: &str, after: &str) -> bool {
    let line = before.rsplit('\n').next().unwrap_or_default();
    let whole = after.trim_ascii_start().trim_start_matches(',').trim_ascii_start().strip_prefix(')');
    (line.contains("assertNull(") || line.contains("assertEquals(null"))
        && whole.is_some_and(|rest| rest.starts_with([')', ',']))
}

/// Each test of the Kotlin file, by its name, and its body.
pub fn tests(source: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    for after in source.split("\n    @Test\n").skip(1) {
        let body = after.trim_ascii_start().strip_prefix("fun ").expect("a test's function");
        out.push((&body[..body.find('(').expect("its name")], &body[..body.find("\n    }").unwrap_or(body.len())]));
    }
    out
}

/// Every document of the Kotlin test handed to a codec, as a string there or as a value of the same test.
pub fn shapes() -> Vec<Shape> {
    let source = kotlin_test();
    let mut out = Vec::new();
    for (function, body) in tests(&source) {
        let mut named = Named::new();
        for (at, _) in body.match_indices("val ") {
            let Some((name, value)) = body[at + 4..].split_once('=') else { continue };
            if let Some((text, _)) = joined(value.trim_ascii_start(), &named) {
                named.insert(name.split(':').next().unwrap_or_default().trim_ascii(), text);
            }
        }
        // A call written over several lines is one with its words side by side.
        let flat = |text: &str| text.split_ascii_whitespace().collect::<String>();
        for (codec, kept) in CODECS {
            let (first, _) = codec.split_once(['(', ',']).expect("a call");
            let rest = flat(&codec[first.len()..]);
            debug_assert!(codec.len() > first.len() && !codec.ends_with(first), "{rest}");
            for (at, _) in body.match_indices(first) {
                // `DuelCodec` is not the end of another codec's name.
                if body[..at].ends_with(|c: char| c.is_ascii_alphanumeric()) {
                    continue;
                }
                let Some(given) = past(&body[at + first.len()..], &rest) else { continue };
                let (document, after) = if let Some((text, after)) = joined(given, &named) {
                    (text, after)
                } else {
                    let name = given.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or_default();
                    match named.get(name) {
                        Some(text) => (text.clone(), &given[name.len()..]),
                        None => continue,
                    }
                };
                let (path, part) = match kept {
                    File(place) => (place.replace('*', &format!("s{}", out.len())), None),
                    Part(reads) => ((*codec).to_string(), Some(*reads)),
                };
                let refused = refused(&body[..at], after);
                out.push(Shape { test: function.to_string(), path, text: document, refused, part });
            }
        }
    }
    out
}

/// `text` past `words`, whatever blanks stand between their letters, and past the blanks after them.
fn past<'a>(text: &'a str, words: &str) -> Option<&'a str> {
    let mut left = text;
    for letter in words.chars() {
        left = left.trim_ascii_start().strip_prefix(letter)?;
    }
    Some(left.trim_ascii_start())
}
