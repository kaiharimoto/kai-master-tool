//! What `older.rs` asks an older build of: every document the app stores, by the name both builds know it by. A file of the data
//! folder is called by its pattern in `neue_store::files`, a document of the database or a file read elsewhere by its own name
//! (`fixtures/old/documents.json` calls it the same).

use neue_core::ai::brain::brain_checks::BrainCheck;
use neue_core::ai::brain::insight::hypotheses::Hypothesis;
use neue_core::ai::brain::sleep::sleep::{Archived, BrainMarks, SleepRecord};
use neue_core::ai::brain::sleep::sleep_half::Half;
use neue_core::ai::chat::AiSession;
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_package::{CodeManifest, CodePackage};
use neue_core::ai::code::code_reading::CodeReading;
use neue_core::ai::course::course::Course;
use neue_core::ai::course::page_snapshot::PageSnapshot;
use neue_core::ai::course::replay_library::Added;
use neue_core::ai::crew::crew_awake::KeptAwake;
use neue_core::ai::crew::crew_clearing::{EndedCrew, Looks};
use neue_core::ai::crew::crew_history::CrewHistory;
use neue_core::ai::crew::crew_log::CrewEntry;
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::routes::Seen;
use neue_core::ai::crew::schedules::{Confirmed, Schedule};
use neue_core::ai::eval::{self, EvalRun};
use neue_core::ai::evidence::ledger::Proven;
use neue_core::ai::exam::author_exam::ExamRun;
use neue_core::ai::feedback::Tap;
use neue_core::ai::goal::asked::AskedHere;
use neue_core::ai::goal::manager::GoalRun;
use neue_core::ai::goal::record::GoalBook;
use neue_core::ai::lab::harness_variant::{self, HarnessVariant};
use neue_core::ai::meta::field_store::{self, FieldSnapshot};
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::predict::predictions::Prediction;
use neue_core::ai::proposals::proposals::ProposalBook;
use neue_core::ai::remote::remote_devices::RemoteDevice;
use neue_core::ai::remote::{remote_feed, remote_messages};
use neue_core::ai::report::book::book_notes::Mark;
use neue_core::ai::report::book::book_suggestions::{Pass, Suggestion};
use neue_core::ai::report::book::chapter_past::ChapterPast;
use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::ai::report::book::guide_home::{self, GuideHome};
use neue_core::ai::report::book::review_record::ReviewRecord;
use neue_core::ai::report::session_report::SessionReport;
use neue_core::ai::seminar::seminar::Seminar;
use neue_core::ai::swarm::campaign::Campaign;
use neue_core::ai::swarm::campaign_log::CampaignEntry;
use neue_core::ai::swarm::day_stop::DayStop;
use neue_core::ai::swarm::keep::draft::Draft;
use neue_core::ai::swarm::keep::keep_journal::JournalEntry;
use neue_core::ai::swarm::measure::gate_ledger::GateEntry;
use neue_core::ai::swarm::rate::competency::Rating;
use neue_core::ai::trace::run_trace::RunTrace;
use neue_core::backup::{self, BackupManifest};
use neue_core::cards::{banlist_store, region_check};
use neue_core::companion::session::CompanionSession;
use neue_core::crash::crash_entry::CrashEntry;
use neue_core::deck::deck_groups_codec;
use neue_core::deck::deck_versions::DeckVersion;
use neue_core::duel::ai::combos::ComboBook;
use neue_core::duel::coach::review::ReviewBook;
use neue_core::duel::effects::card_script::CardScript;
use neue_core::duel::effects::fx_asks::FxAsked;
use neue_core::duel::effects::fx_library::FxReview;
use neue_core::duel::effects::fx_trust::FxPlayed;
use neue_core::duel::effects::goldfish::goldfish_result::GoldfishDoc;
use neue_core::duel::house_rulings::HouseRulingBook;
use neue_core::duel::log::DuelRecord;
use neue_core::duel::mapper::board_library::{self, BoardLibrary};
use neue_core::duel::mapper::mapper_files::MapperPresets;
use neue_core::duel::mapper::puzzle::map_puzzle::{self, MapPuzzle};
use neue_core::duel::mapper::stress::stress_suite::{self, StressSuite};
use neue_core::duel::mapper::train::{gate_set, train_ladder, train_loop};
use neue_core::duel::matches::series::nights::{Nights, Switch};
use neue_core::duel::matches::series::playbook_series_record::PlaybookSeriesRecord;
use neue_core::duel::matches::series::series_compare::SeriesRun;
use neue_core::duel::net::net_match::{OpenTable, OwnTable};
use neue_core::duel::record::duel_results::DuelResult;
use neue_core::duel::search::ladder::ladder::{self, LadderBook};
use neue_core::duel::search::search_version::SearchVersion;
use neue_core::json::{self, Element, Object};
use neue_core::kotlinx::{self, Config, Map, Typed};
use neue_core::operator::operator_inbox::{self, InboxMessage, OperatorReader};
use neue_core::operator::operator_log::{self, OperatorAlive, OperatorCall};
use neue_core::prep::next_round::NextRound;
use neue_core::present::present_model::Presentation;
use neue_core::present::record::take::Take;
use neue_core::shootout::store::shootout_log::ShootoutLog;
use neue_core::shootout::store::shootout_priors::ShootoutPriors;
use neue_core::shootout::teach::judge_ablation::AblationLog;
use neue_core::siding::deck_siding;
use neue_core::site::site_publish::SiteState;
use neue_core::stored::documents;
use neue_core::stored::generated::{
    BanlistDoc, NeuePreferences, PoolRecord, PrepDoc, RegionDoc, UiPreferences, WebLibrary,
};
use neue_core::sync::sync::{self, Manifest};
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::desk::browser_tabs::BrowserTabs;
use neue_core::world::desk::desk_model::{DeskWindow, IconCell};
use neue_core::world::world::{World, WorldEvent};

use crate::older::Sampler;

/// Makes a kind's documents.
type Make = fn(&mut Sampler) -> Vec<Element>;

/// Reads one and writes it again.
type Again = fn(&str) -> Option<String>;

fn of<T: Typed>(maker: &mut Sampler) -> Vec<Element> {
    T::samples(maker)
}

/// A document whose parts its reader takes one by one: as many as the part with the most samples has, each part's next in each.
fn parts(maker: &mut Sampler, keys: &[(&str, Make)]) -> Vec<Element> {
    let all: Vec<(&str, Vec<Element>)> = keys.iter().map(|(key, make)| (*key, make(maker))).collect();
    let most = all.iter().map(|(_, made)| made.len()).max().unwrap_or_default();
    let one = |n: usize| {
        let mut root = Object::default();
        for (key, made) in all.iter().filter(|(_, made)| !made.is_empty()) {
            root.put(*key, made[n % made.len()].clone());
        }
        Element::Object(root)
    };
    (0..most).map(one).collect()
}

/// The files of the data folder, by their pattern.
pub const FILES: &[(&str, Make)] = &[
    ("ai/sessions/*.json", of::<AiSession>),
    ("ai/guides/*.book.json", of::<GuideBook>),
    ("ai/guides/*.notes.json", |m| {
        parts(
            m,
            &[("marks", of::<Vec<Mark>>), ("reviews", of::<Map<String, ReviewRecord>>), ("reviewScope", of::<String>)],
        )
    }),
    ("ai/guides/*.suggestions.json", |m| parts(m, &[("passes", of::<Vec<Pass>>), ("items", of::<Vec<Suggestion>>)])),
    ("ai/brain/*/chapters.json", of::<ChapterPast>),
    ("ai/reports/*.json", of::<Vec<SessionReport>>),
    ("ai/evidence/*.json", of::<Vec<Proven>>),
    ("ai/playbooks/*.json", of::<Playbook>),
    ("ai/exams/*.sitting.json", of::<ExamRun>),
    ("ai/exams/*.json", of::<Vec<ExamRun>>),
    ("ai/proposals/*.json", of::<ProposalBook>),
    ("ai/goals/*.json", of::<GoalBook>),
    ("ai/predictions.json", |m| parts(m, &[("predictions", of::<Vec<Prediction>>)])),
    ("ai/feedback.jsonl", of::<Tap>),
    ("ai/traces/*.jsonl", of::<RunTrace>),
    ("ai/brain/*.checks.json", of::<Vec<BrainCheck>>),
    ("ai/brain/*/items.json", of::<BrainMarks>),
    ("ai/brain/*/archive.json", of::<Vec<Archived>>),
    ("ai/brain/*/sleep/*.json", of::<SleepRecord>),
    ("ai/brain/*/deep.json", of::<Half>),
    ("ai/brain/*/hypotheses.json", of::<Vec<Hypothesis>>),
    ("ai/brain/*/admitted.json", of::<Map<String, Admission>>),
    ("ai/brain/*/playbook-series.json", of::<PlaybookSeriesRecord>),
    ("ai/brain/*/nights.json", of::<Nights>),
    ("ai/brain/nights.json", of::<Switch>),
    ("ai/code/*/manifest.json", of::<CodeManifest>),
    ("ai/code/*/readings/*.json", of::<CodeReading>),
    ("ai/code/*/*.json", of::<CodePackage>),
    ("ai/courses/*/course.json", of::<Course>),
    ("ai/courses/*/pages/*.page.json", of::<PageSnapshot>),
    ("ai/replays/library.json", of::<Vec<Added>>),
    ("ai/seminars/*/*.json", of::<Seminar>),
    ("ai/crews/*/log-*.jsonl", of::<CrewEntry>),
    ("ai/crews/*/goal.json", of::<GoalRun>),
    ("ai/crews/*/wrote.json", of::<Vec<CrewWrite>>),
    ("ai/crewhistory/ended-*.jsonl", of::<EndedCrew>),
    ("ai/crews/clearing.json", of::<Looks>),
    ("ai/crewhistory/*/*.json", of::<CrewHistory>),
    ("ai/schedules.json", of::<Vec<Schedule>>),
    ("ai/run/confirmed.json", of::<Confirmed>),
    ("ai/run/awake.json", of::<KeptAwake>),
    ("ai/run/goals.json", of::<AskedHere>),
    ("ai/run/routes-seen.json", of::<Seen>),
    ("ai/swarm/*/campaign.json", of::<Campaign>),
    ("ai/swarm/*/day-stop.json", of::<DayStop>),
    ("ai/swarm/*/log.jsonl", of::<CampaignEntry>),
    ("ai/swarm/*/journal.jsonl", of::<JournalEntry>),
    ("ai/swarm/*/gates.jsonl", of::<GateEntry>),
    ("ai/swarm/*/drafts/*.json", of::<Draft>),
    ("ai/remote/started.json", of::<Map<String, i64>>),
    ("ai/remote/devices.json", of::<Vec<RemoteDevice>>),
    ("duel/current.json", of::<DuelRecord>),
    ("duel/net/current.json", of::<OpenTable>),
    ("duel/net/own.json", of::<OwnTable>),
    ("duel/replays/*.json", of::<DuelRecord>),
    ("duel/rulings.json", of::<HouseRulingBook>),
    ("duel/records/*.json", of::<DuelResult>),
    ("duel/coach/*.json", of::<ReviewBook>),
    ("duel/series/*.json", of::<SeriesRun>),
    ("duel/search/value-*.json", of::<SearchVersion>),
    ("effects/asked.json", of::<FxAsked>),
    ("effects/goldfish/*.json", of::<GoldfishDoc>),
    ("effects/mapper/*/presets.json", of::<MapperPresets>),
    ("effects/*.review.json", of::<FxReview>),
    ("effects/played.json", of::<FxPlayed>),
    ("effects/*.json", of::<CardScript>),
    ("shootout/*/*.priors.json", of::<ShootoutPriors>),
    ("shootout/*/*.ablation.json", of::<AblationLog>),
    ("shootout/*/versus/*.json", of::<ShootoutLog>),
    ("shootout/*/*.json", of::<ShootoutLog>),
    ("deckversions/*/*.json", of::<DeckVersion>),
    ("present/*/takes/*/take.json", of::<Take>),
    ("present/*/takes/*/presentation.json", of::<Presentation>),
    ("present/*.json", of::<Presentation>),
    ("world/*/world.json", of::<World>),
    ("world/*/desk.json", |m| {
        parts(
            m,
            &[
                ("windows", of::<Vec<DeskWindow>>),
                ("front", of::<String>),
                ("tabs", of::<BrowserTabs>),
                ("icons", of::<Vec<IconCell>>),
                ("turn", of::<i32>),
                ("cascade", of::<i32>),
            ],
        )
    }),
    ("world/*/log.jsonl", of::<WorldEvent>),
    ("world/*/apps/*/app.json", of::<AppManifest>),
    ("prep/next-round.json", of::<NextRound>),
    ("companion/match.json", of::<CompanionSession>),
    ("site/site.json", of::<SiteState>),
    ("crashes/*.json", of::<CrashEntry>),
];

/// What stands in a sample where a word or a number of its own is one the reader takes away, or turns the document down over: by
/// the kind, the keys down to it (`*` for any of a map's, a list's items each), and what is put there, one document's after
/// another's.
pub const HELD: &[(&str, &[&str], &[&str])] = &[
    ("ai/brain/*/chapters.json", &["version"], &["0"]),
    ("ai/goals/*.json", &["version"], &["0"]),
    ("NeuePreferences", &["ai", "connections", "id"], &[r#""c""#]),
    ("NeuePreferences", &["ai", "active"], &[r#""c""#]),
    ("NeuePreferences", &["ai", "effort"], &[r#""low""#]),
    ("NeuePreferences", &["ai", "persona"], &[r#""chessy""#]),
    ("NeuePreferences", &["ai", "routes", "preset"], &[r#""best""#]),
    ("NeuePreferences", &["ai", "showReasoning"], &[r#""open""#]),
    ("NeuePreferences", &["ai", "sleep", "effort"], &[r#""low""#]),
    ("NeuePreferences", &["ai", "sleep", "merges"], &["false", "true"]),
    ("NeuePreferences", &["ai", "sleep", "distils"], &["true", "false"]),
    ("NeuePreferences", &["ai", "speakReplies"], &[r#""never""#]),
    ("NeuePreferences", &["ai", "takeover"], &[r#""seen""#]),
    ("NeuePreferences", &["ai", "tiers", "write"], &[r#""ask""#]),
    ("NeuePreferences", &["ai", "tiers", "outward"], &[r#""ask""#]),
    ("NeuePreferences", &["ai", "tiers", "destructive"], &[r#""off""#]),
    ("NeuePreferences", &["ai", "tuneIntensity"], &[r#""deep""#]),
    ("NeuePreferences", &["ai", "voiceModel"], &[r#""tiny.en""#]),
    ("NeuePreferences", &["contrast"], &[r#""high""#]),
    ("NeuePreferences", &["groupArrangement"], &[r#""SEPARATE""#]),
    ("NeuePreferences", &["legalAsOf"], &[r#""2026-01-02""#]),
    ("NeuePreferences", &["orientation"], &[r#""landscape""#]),
    ("NeuePreferences", &["phoneCardSize"], &[r#""LARGE""#]),
    ("NeuePreferences", &["phoneDockStop"], &[r#""FULL""#]),
    ("NeuePreferences", &["shotStyle"], &[r#""list""#]),
    ("NeuePreferences", &["sidingArrangement"], &[r#""SEPARATE""#]),
    ("NeuePreferences", &["sidingView"], &[r#""list""#]),
    (
        "NeuePreferences",
        &["ai", "routes", "roles"],
        &[r#"{"scout":{"connection":"c","family":"haiku","model":"m","effort":"low"}}"#],
    ),
    ("NeuePreferences", &["ai", "panelWidth"], &["500.0"]),
    ("NeuePreferences", &["arts", "*"], &["9"]),
    ("NeuePreferences", &["genesysCap"], &["50"]),
    ("NeuePreferences", &["inspectorWidth"], &["500.0"]),
    ("NeuePreferences", &["operator", "port"], &["2000"]),
    ("NeuePreferences", &["poolWidth"], &["500.0"]),
    ("NeuePreferences", &["scale"], &["1.5"]),
    ("NeuePreferences", &["window", "width"], &["1500.0"]),
    ("NeuePreferences", &["window", "height"], &["900.0"]),
    ("NeuePreferences", &["textScale"], &["1.3"]),
    ("MapPuzzles.decode", &["seat"], &["1", "0"]),
    ("ai/feedback.jsonl", &["kind"], &[r#""good""#]),
    ("ai/feedback.jsonl", &["target"], &[r#""crew:w/1""#]),
    ("ai/schedules.json", &["profile", "asks"], &[r#""assume""#]),
    ("ai/schedules.json", &["profile", "budget", "kind"], &[r#""clock""#, r#""plan""#, r#""dollars""#]),
    ("ai/schedules.json", &["profile", "tiers", "write"], &[r#""ask""#]),
    ("ai/schedules.json", &["profile", "tiers", "outward"], &[r#""ask""#]),
    ("ai/schedules.json", &["profile", "tiers", "destructive"], &[r#""ask""#]),
    ("ai/schedules.json", &["profile", "writeEffects"], &[r#""ask""#]),
    ("ai/schedules.json", &["profile", "insideOnly"], &["false", "true"]),
    ("ai/swarm/*/campaign.json", &["profile", "asks"], &[r#""assume""#]),
    ("ai/swarm/*/campaign.json", &["profile", "budget", "kind"], &[r#""clock""#, r#""plan""#, r#""dollars""#]),
    ("ai/swarm/*/campaign.json", &["profile", "tiers", "write"], &[r#""ask""#]),
    ("ai/swarm/*/campaign.json", &["profile", "tiers", "outward"], &[r#""ask""#]),
    ("ai/swarm/*/campaign.json", &["profile", "tiers", "destructive"], &[r#""ask""#]),
    ("ai/swarm/*/campaign.json", &["profile", "writeEffects"], &[r#""ask""#]),
    ("ai/swarm/*/campaign.json", &["profile", "insideOnly"], &["false", "true"]),
    ("ai/schedules.json", &["everyMinutes"], &["60"]),
    ("ai/swarm/*/campaign.json", &["state"], &[r#""running""#]),
    ("companion/match.json", &["version"], &["1"]),
    // A score that a match can come to.
    (
        "duel/net/current.json",
        &["before"],
        &[r#"{"bestOf":3,"wins":[1,0],"games":1,"siding":true,"sided":[true,false],"chooser":1,"first":1}"#],
    ),
    (
        "duel/net/own.json",
        &["before"],
        &[r#"{"bestOf":3,"wins":[1,0],"games":1,"siding":true,"sided":[true,false],"chooser":1,"first":1}"#],
    ),
    ("effects/*.json", &["vocab"], &["1"]),
    ("world/*/apps/*/app.json", &["size", "w"], &["500.0"]),
    ("world/*/apps/*/app.json", &["size", "h"], &["400.0"]),
    ("world/*/desk.json", &["windows", "app"], &[r#""app:w""#]),
    ("world/*/desk.json", &["windows", "minimised"], &["false", "true"]),
    ("world/*/desk.json", &["front"], &[r#""app:w""#]),
    ("world/*/desk.json", &["tabs", "selected"], &[r#""t1""#]),
    ("world/*/desk.json", &["tabs", "tabs", "id"], &[r#""t1""#]),
    ("BoardLibrary.decode", &["keys"], &["1"]),
    ("InboxMessage.ai", &["from"], &[r#""ai:w""#]),
    // One of several alone is sent as itself, and a sample's list has one.
    (
        "RemoteFeed.decode",
        &["asks", "parts"],
        &["[]", r#"[{"deck":"d","deckName":"D","title":"one"},{"deck":"d","deckName":"D","title":"two"}]"#],
    ),
];

/// The fields no document of a kind holds set, by how they begin.
pub const UNSET: &[(&str, &str)] = &[
    // The profile's version is written as this build's, whatever it was.
    ("ai/schedules.json", "profile.version"),
    ("ai/swarm/*/campaign.json", "profile.version"),
    // A campaign never deletes, and never goes on by itself.
    ("ai/swarm/*/campaign.json", "profile.tiers.destructive"),
    ("ai/swarm/*/campaign.json", "profile.resume"),
    // Another version of the words is another document, and no older build's to read.
    ("effects/*.json", "vocab"),
    // A number that is a constant is written as the bare number, and is there as that.
    ("effects/*.json", "summon.procs.condition."),
    ("effects/*.json", "summon.procs.cost.op."),
];

/// A deck's payload with a group of every shape and a plan of every kind, as the two codecs write them.
const PAYLOAD: &str = r#"{
"groups":{"defs":[{"id":"g","name":"w1","color":2,"order":1}],"cards":{"1":"g"},"lens":"ROLES","fitted":[1],
  "goals":[{"id":"w2","name":"w3","hand":6,"asks":{"g":"AT_LEAST_1"},"condition":"w4"}]},
"groupSets":{"active":"s","sets":[{"id":"s","name":"w5"},
  {"id":"t","name":"w6","defs":[{"id":"h","name":"w7","color":3,"order":1}],"cards":{"2":"h"},"fitted":[2]}]},
"siding":{"matchups":[{"id":"w8","name":"w9","deck":"w10","note":"w11","covers":[3],
  "first":{"out":[1],"in":[2],"note":"w12","outCopies":{"1":[1]},"inCopies":{"2":[1]}},
  "second":{"out":[2],"in":[1],"note":"w13"}}]},
"w14":"w15"}"#;

fn read_all<T>(all: Vec<T>) -> Option<Vec<T>> {
    Some(all).filter(|all| !all.is_empty())
}

/// The documents of the database, and the files read elsewhere.
pub const OTHERS: &[(&str, Make, Again)] = &[
    ("NeuePreferences", of::<NeuePreferences>, |t| {
        Some(documents::neue_ui(Some(t))).filter(|r| r.readable).and_then(|r| documents::neue_ui_text(&r.value).ok())
    }),
    ("WebLibrary", of::<WebLibrary>, |t| {
        Some(documents::webs(Some(t))).filter(|r| r.readable).and_then(|r| documents::webs_text(&r.value).ok())
    }),
    ("PrepCodec.decode", of::<PrepDoc>, |t| {
        Some(documents::prep(Some(t))).filter(|r| r.readable).and_then(|r| documents::prep_text(&r.value).ok())
    }),
    ("PoolRecord", of::<PoolRecord>, |t| {
        kotlinx::encode(&kotlinx::decode::<PoolRecord>(t, &backup::CONFIG).ok()?, &backup::CONFIG).ok()
    }),
    (
        "DeckPayload",
        |_| json::parse(PAYLOAD).into_iter().collect(),
        |t| {
            let Ok(Element::Object(old)) = json::parse(t) else { return None };
            let grouped = deck_groups_codec::write(Some(&old), &deck_groups_codec::read(Some(&old)))?;
            let sided = deck_siding::write(Some(&grouped), &deck_siding::read(Some(&grouped)))?;
            Some(json::to_text(&Element::Object(sided)))
        },
    ),
    ("BanlistCodec.decode", of::<BanlistDoc>, |t| banlist_store::encode(&banlist_store::decode(t)?).ok()),
    ("RegionCheck.decode", of::<RegionDoc>, |t| region_check::encode(&region_check::decode(t)?).ok()),
    ("BoardLibrary.decode", of::<BoardLibrary>, |t| board_library::decode(t)?.encode().ok()),
    ("FieldStore.decode", of::<FieldSnapshot>, |t| field_store::encode(&field_store::decode(t)?).ok()),
    ("ComboCodec.decode", of::<ComboBook>, |t| Some(ComboBook::read(t)?.encode())),
    ("GuideHome.parse", of::<GuideHome>, |t| guide_home::write(&guide_home::parse(t)?).ok()),
    ("HarnessVariant", of::<HarnessVariant>, |t| harness_variant::write(&harness_variant::read(t).ok()?).ok()),
    ("Rating.list", of::<Vec<Rating>>, |t| {
        kotlinx::encode(&kotlinx::decode::<Vec<Rating>>(t, &backup::CONFIG).ok()?, &backup::CONFIG).ok()
    }),
    ("OperatorReader.read", of::<Map<String, OperatorReader>>, |t| {
        let readers = operator_inbox::read_readers(Some(t));
        (!readers.0.is_empty()).then(|| operator_inbox::write_readers(&readers))
    }),
    ("UiPreferences", of::<UiPreferences>, |t| {
        let read = Some(documents::classic_ui(Some(t))).filter(|read| read.readable)?;
        kotlinx::encode(&read.value, &backup::CONFIG).ok()
    }),
    ("EvalLog.read", of::<Vec<EvalRun>>, |t| eval::write(&read_all(eval::read(Some(t)))?).ok()),
    ("StressSuite.decode", of::<StressSuite>, |t| stress_suite::decode(t)?.encode().ok()),
    ("TrainLadder.decode", of::<train_ladder::TrainLadder>, |t| train_ladder::decode(t)?.encode().ok()),
    ("TrainState.decode", of::<train_loop::TrainState>, |t| train_loop::decode_state(t)?.encode().ok()),
    ("GateSet.decode", of::<gate_set::GateSet>, |t| gate_set::decode(t)?.encode().ok()),
    ("LadderCodec.decode", of::<LadderBook>, |t| Some(ladder::encode(&ladder::read(t)?))),
    ("MapPuzzles.decode", of::<MapPuzzle>, |t| map_puzzle::encode(&map_puzzle::decode(t)?).ok()),
    ("OperatorLog.read", of::<OperatorCall>, |t| operator_log::read(t).first().map(operator_log::line)),
    ("OperatorAlive.decode", of::<OperatorAlive>, |t| Some(OperatorAlive::decode(t)?.encode())),
    ("InboxMessage.ai", of::<Vec<InboxMessage>>, |t| {
        Some(operator_inbox::encode_ai(&read_all(operator_inbox::decode_ai(Some(t)))?))
    }),
    ("BackupManifest", of::<BackupManifest>, |t| {
        kotlinx::encode(&kotlinx::decode::<BackupManifest>(t, &backup::CONFIG).ok()?, &backup::CONFIG).ok()
    }),
    ("Manifest", of::<Manifest>, |t| sync::encode(&sync::decode::<Manifest>(t).ok()?).ok()),
    ("RemoteFeed.decode", of::<remote_feed::RemoteFeed>, |t| remote_feed::encode(&remote_feed::decode(t)?).ok()),
    ("RemoteMessages.decode", of::<remote_messages::RemoteMessage>, |t| {
        remote_messages::encode(&remote_messages::decode(t)?).ok()
    }),
];

/// The settings a kind is written under, as far as its shape goes: the effects and the duels name a kind by `t`.
pub fn written_by(name: &str) -> Config {
    let short = (name.starts_with("effects/") && !name.ends_with("review.json"))
        || name == "duel/current.json"
        || name.starts_with("duel/replays")
        || name == "MapPuzzles.decode";
    Config { class_discriminator: if short { "t" } else { "type" }, ignore_unknown_keys: true, ..Config::DEFAULT }
}
