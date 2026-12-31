//! Every shape an older build stored: `fixtures/old/documents.json`, a document a line. `test` says what it is a test of, `reads`
//! what reads it ([`CODECS`]), and `refused` that it reads as nothing. Kotlin's `OldDataTest` writes the file while it is there.

#![allow(dead_code, clippy::expect_used, clippy::panic)] // Each test file takes what it needs; one says what is missing by failing.

use std::fs;
use std::path::{Path, PathBuf};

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

/// What reads a document, by the name the file calls it, and where the app keeps such a one.
const CODECS: &[(&str, Kept)] = &[
    ("GuideBook.read", File("ai/guides/*.book.json")),
    ("BookNotes.read", File("ai/guides/*.notes.json")),
    ("BookSuggestions.read", File("ai/guides/*.suggestions.json")),
    ("ReportLog.read", File("ai/reports/*.json")),
    ("Ledger.read", File("ai/evidence/*.json")),
    ("PlaybookCodec.read", File("ai/playbooks/*.json")),
    ("ExamLog.read", File("ai/exams/*.json")),
    ("ExamLog.readSitting", File("ai/exams/*.sitting.json")),
    ("ProposalCodec.decode", File("ai/proposals/*.json")),
    ("ProposalBook", File("ai/proposals/*.json")),
    ("Predictions.read", File("ai/predictions.json")),
    ("Feedback.read", File("ai/feedback.jsonl")),
    ("CourseCodec.read", File("ai/courses/*/course.json")),
    ("ReplayLibrary.readIndex", File("ai/replays/library.json")),
    ("SeminarCodec.read", File("ai/seminars/d/*.json")),
    ("AiSession", File("ai/sessions/*.json")),
    ("CrewLog.read", File("ai/crews/*/log-1.jsonl")),
    ("Schedules.read", File("ai/schedules.json")),
    ("Schedules.readConfirmed", File("ai/run/confirmed.json")),
    ("TraceBook.read", File("ai/traces/*.jsonl")),
    ("BrainChecks.read", File("ai/brain/*.checks.json")),
    ("SyncMerges.brainMarks", File("ai/brain/*/items.json")),
    ("SleepCodec.archive", File("ai/brain/*/archive.json")),
    ("PlaybookSeriesRecord.read", File("ai/brain/*/playbook-series.json")),
    ("CampaignCodec.read", File("ai/swarm/*/campaign.json")),
    ("CampaignLog.read", File("ai/swarm/*/log.jsonl")),
    ("KeepJournal.read", File("ai/swarm/*/journal.jsonl")),
    ("GateLedger.read", File("ai/swarm/*/gates.jsonl")),
    ("DraftCodec.read", File("ai/swarm/c/drafts/*.json")),
    ("DuelCodec.decode", File("duel/replays/*.json")),
    ("DuelResultCodec.decode", File("duel/records/*.json")),
    ("ReviewCodec.decode", File("duel/coach/*.json")),
    ("SeriesCodec.decode", File("duel/series/*.json")),
    ("SearchVersions.decode", File("duel/search/value-*.json")),
    ("FxCodec.decode", File("effects/*.json")),
    ("FxReviews.decode", File("effects/*.review.json")),
    ("FxAsks.decode", File("effects/asked.json")),
    ("GoldfishCodec.decode", File("effects/goldfish/*.json")),
    ("MapperPresets.decode", File("effects/mapper/*/presets.json")),
    ("ShootoutCodec.decode", File("shootout/d/*.json")),
    ("ShootoutPriorsCodec.decode", File("shootout/d/*.priors.json")),
    ("JudgeAblation.decode", File("shootout/d/*.ablation.json")),
    ("DeckVersionCodec.decode", File("deckversions/d/*.json")),
    ("PresentCodec.decode", File("present/*.json")),
    ("TakeCodec.decode", File("present/p/takes/*/take.json")),
    ("WorldCodec.decode", File("world/*/world.json")),
    ("DeskCodec.decode", File("world/*/desk.json")),
    ("AppCodec.decode", File("world/w/apps/*/app.json")),
    // The database's documents.
    ("NeuePreferences", Part(typed::<NeuePreferences>)),
    ("PoolRecord", Part(typed::<PoolRecord>)),
    ("WebLibrary", Part(typed::<WebLibrary>)),
    ("DeckWeb", Part(typed::<DeckWeb>)),
    ("DeckPayload", Part(payload)),
    (
        "PrepCodec.decode",
        Part(|t| {
            let read =
                |text: &str| Some(documents::prep(Some(text))).filter(|read| read.readable).map(|read| read.value);
            same(read(t), |doc| read(&documents::prep_text(doc).ok()?))
        }),
    ),
    // Files no kind of `files` reads, each by its own reader.
    ("BanlistCodec.decode", Part(|t| written(t, |t| banlist_store::encode(&banlist_store::decode(t)?).ok()))),
    (
        "EvalLog.read",
        Part(|t| {
            same(Some(eval::read(Some(t))).filter(|r| !r.is_empty()), |r| Some(eval::read(Some(&eval::write(r).ok()?))))
        }),
    ),
    ("StressSuite.decode", Part(|t| same(stress_suite::decode(t), |s| stress_suite::decode(&s.encode().ok()?)))),
    ("TrainLadder.decode", Part(|t| same(train_ladder::decode(t), |l| train_ladder::decode(&l.encode().ok()?)))),
    ("TrainState.decode", Part(|t| same(train_loop::decode_state(t), |s| train_loop::decode_state(&s.encode().ok()?)))),
    ("GateSet.decode", Part(|t| same(gate_set::decode(t), |g| gate_set::decode(&g.encode().ok()?)))),
    ("LadderCodec.decode", Part(|t| same(ladder::read(t), |b| ladder::read(&ladder::encode(b))))),
    ("MapPuzzles.decode", Part(|t| written(t, |t| map_puzzle::encode(&map_puzzle::decode(t)?).ok()))),
    (
        "OperatorLog.read",
        Part(|t| {
            let all = operator_log::read(t);
            !all.is_empty()
                && same(Some(all), |all| {
                    Some(all.iter().flat_map(|c| operator_log::read(&operator_log::line(c))).collect())
                })
        }),
    ),
    ("OperatorAlive.decode", Part(|t| same(OperatorAlive::decode(t), |a| OperatorAlive::decode(&a.encode())))),
    (
        "OperatorReader.read",
        Part(|t| {
            let read = |text: &str| Some(operator_inbox::read_readers(Some(text))).filter(|all| !all.0.is_empty());
            same(read(t), |all| read(&operator_inbox::write_readers(all)))
        }),
    ),
    ("InboxMessage", Part(typed::<operator_inbox::InboxMessage>)),
    ("InboxMessage.ai", Part(messages)),
    // What goes between devices.
    ("BackupManifest", Part(typed::<BackupManifest>)),
    (
        "Manifest",
        Part(|t| {
            let read = |text: &str| syncing::decode::<syncing::Manifest>(text).ok();
            same(read(t), |m| read(&syncing::encode(m).ok()?))
        }),
    ),
    (
        "RemoteFeed.decode",
        Part(|t| same(remote_feed::decode(t), |f| remote_feed::decode(&remote_feed::encode(f).ok()?))),
    ),
    (
        "SwarmFeed.decodePage",
        Part(|t| {
            let read = |text: &str| Some(swarm_feed::decode_page(Some(text))).filter(|rows| !rows.is_empty());
            same(read(t), |rows| read(&swarm_feed::encode_page(rows).ok()?))
        }),
    ),
    (
        "RemoteMessages.decode",
        Part(|t| same(remote_messages::decode(t), |m| remote_messages::decode(&remote_messages::encode(m).ok()?))),
    ),
    // Parts of files.
    ("UiTree.parse", Part(|t| !matches!(ui_tree::parse(t).problems.first(), Some(why) if why.contains("not JSON")))),
    ("FxMemo", Part(typed::<FxMemo>)),
    ("FxAsk", Part(typed::<FxAsk>)),
    ("DuelPrefs", Part(typed::<DuelPrefs>)),
    ("Provenance", Part(typed::<Provenance>)),
    ("DecidedBy", Part(typed::<DecidedBy>)),
    ("RunProfile", Part(typed::<RunProfile>)),
    ("AiConnection", Part(typed::<AiConnection>)),
    ("FactCheck.Check", Part(typed::<fact_check::Check>)),
    ("playbook.Check", Part(typed::<playbook::Check>)),
    ("Rating.list", Part(typed::<Vec<Rating>>)),
];

/// Messages of the operator's inbox: each read, and the same written and read again.
fn messages(text: &str) -> bool {
    let read = |text: &str| Some(operator_inbox::decode_ai(Some(text))).filter(|all| !all.is_empty());
    same(read(text), |all| read(&operator_inbox::encode_ai(all)))
}

/// One of the documents.
pub struct Shape {
    /// The test that holds it.
    pub test: String,
    /// Where the app would keep it; the call that reads it, for one that is no file of its own.
    pub path: String,
    pub text: String,
    /// What reads it, as the file calls it.
    pub reads: String,
    /// Whether the test says it reads as nothing.
    pub refused: bool,
    /// What reads it, for one that is no file of its own.
    pub part: Option<Reads>,
}

/// The file.
pub fn file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/old/documents.json")
}

/// Every document, in the file's order.
pub fn shapes() -> Vec<Shape> {
    let text = fs::read_to_string(file()).expect("the documents");
    let Ok(Element::Array(all)) = json::parse(&text) else { panic!("the documents are no list") };
    let one = |(at, said): (usize, &Element)| {
        let said = said.as_object().expect("a document");
        let words =
            |key: &str| said.get(key).and_then(Element::content).unwrap_or_else(|| panic!("line {at}: no {key}"));
        let reads = words("reads");
        let Some((_, kept)) = CODECS.iter().find(|(name, _)| *name == reads) else {
            panic!("{}: nothing here reads {reads}: give it a line in old_data/mod.rs", words("test"))
        };
        let (path, part) = match kept {
            File(place) => (place.replace('*', &format!("s{at}")), None),
            Part(read) => (reads.to_string(), Some(*read)),
        };
        let refused = said.get("refused").is_some();
        Shape {
            test: words("test").to_string(),
            path,
            text: words("text").to_string(),
            reads: reads.to_string(),
            refused,
            part,
        }
    };
    all.iter().enumerate().map(one).collect()
}
