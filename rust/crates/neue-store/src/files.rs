//! The data folder's files read as data (`docs/perf/RUST-PLAN.md` §3, `docs/release/STORES.md`): each file whose format the
//! core has is read by the core's own reader, written again by its writer, and what came back held against what was there.
//!
//! Most of Kotlin's readers answer a file they cannot read with nothing, and this port keeps that, so a reader's answer alone
//! cannot say whether a file was read. What was written back can: a damaged file comes back without what it held.
//!
//! A report names a kind of file and counts, and the names of keys: never a file's own name, which may be a deck's or a
//! person's word, and never a value.

use std::collections::BTreeMap;
use std::path::Path;

use neue_core::ai::brain::{
    brain_checks,
    insight::hypotheses,
    sleep::{sleep, sleep_half},
};
use neue_core::ai::chat::{AiSession, SESSION_JSON};
use neue_core::ai::code::{code_package, code_reading, code_tools};
use neue_core::ai::course::{course, page_snapshot, replay_library};
use neue_core::ai::crew::{crew_awake, crew_clearing, crew_history, crew_log, crew_review, routes, schedules};
use neue_core::ai::evidence::ledger;
use neue_core::ai::exam::author_exam;
use neue_core::ai::feedback;
use neue_core::ai::goal::{asked, manager, record};
use neue_core::ai::playbook::playbook;
use neue_core::ai::predict::predictions;
use neue_core::ai::proposals::proposals;
use neue_core::ai::remote::remote_devices;
use neue_core::ai::report::book::{book_notes, book_suggestions, chapter_past, guide_book, own_words};
use neue_core::ai::report::session_report;
use neue_core::ai::seminar::seminar_codec;
use neue_core::ai::swarm::keep::{draft, keep_journal};
use neue_core::ai::swarm::measure::gate_ledger;
use neue_core::ai::swarm::{campaign, campaign_log, day_stop};
use neue_core::ai::trace::run_trace;
use neue_core::companion::session::CompanionSession;
use neue_core::crash::crash_entry::crash_journal;
use neue_core::deck::deck_versions;
use neue_core::duel::coach::review;
use neue_core::duel::effects::fx_asks::FxAsked;
use neue_core::duel::effects::fx_codec::FxCodec;
use neue_core::duel::effects::goldfish::goldfish_result::GoldfishDoc;
use neue_core::duel::house_rulings::HouseRulingBook;
use neue_core::duel::log::DuelCodec;
use neue_core::duel::mapper::mapper_files;
use neue_core::duel::matches::series::{nights, playbook_series_record, series_compare};
use neue_core::duel::net::net_match;
use neue_core::duel::record::duel_results;
use neue_core::duel::search::search_version;
use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Map};
use neue_core::prep::next_round;
use neue_core::present::present_codec;
use neue_core::present::record::take;
use neue_core::shootout::store::{shootout_log, shootout_priors};
use neue_core::shootout::teach::judge_ablation;
use neue_core::site::site_publish;
use neue_core::world::apps::app_codec;
use neue_core::world::desk::desk_codec;
use neue_core::world::world_codec;

/// A file read and written again by the core: none when it does not read.
type Again = fn(&str) -> Option<String>;

/// How a file is laid out, for comparing what was there with what came back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// One document.
    Whole,
    /// A document a line.
    Lines,
}

use Shape::{Lines, Whole};

fn lines(text: &str, one: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    for line in text.lines().filter(|line| !kotlin::is_blank(line)) {
        // A line that does not read is left out, as each of Kotlin's logs leaves it, and so is counted as lost.
        if let Some(back) = one(line) {
            out.push_str(kotlin::trim(&back));
            out.push('\n');
        }
    }
    out
}

/// The kinds of file the core reads, each by the pattern of its path under the data folder (`*` is any run of letters within a
/// part), the first that fits a file being the one it is read as.
const KINDS: &[(&str, Shape, Again)] = &[
    ("ai/sessions/*.json", Whole, |t| {
        kotlinx::encode(&kotlinx::decode::<AiSession>(t, &SESSION_JSON).ok()?, &SESSION_JSON).ok()
    }),
    ("ai/guides/*.book.json", Whole, |t| guide_book::write(&guide_book::read(Some(t))?).ok()),
    ("ai/guides/*.notes.json", Whole, |t| book_notes::write(&book_notes::read(Some(t))).ok()),
    ("ai/guides/*.suggestions.json", Whole, |t| book_suggestions::write(&book_suggestions::read(Some(t))).ok()),
    ("ai/guides/*.own.json", Whole, |t| own_words::write(&own_words::read(Some(t))?).ok()),
    ("ai/brain/*/chapters.json", Whole, |t| chapter_past::write(&chapter_past::read(Some(t))?).ok()),
    ("ai/reports/*.json", Whole, |t| session_report::write(&session_report::read(Some(t))).ok()),
    ("ai/evidence/*.json", Whole, |t| ledger::write(&ledger::read(Some(t))).ok()),
    ("ai/playbooks/*.json", Whole, |t| playbook::write(&playbook::read(Some(t), "")?).ok()),
    ("ai/exams/*.sitting.json", Whole, |t| author_exam::write_sitting(&author_exam::read_sitting(Some(t), None)?).ok()),
    ("ai/exams/*.json", Whole, |t| author_exam::write(&author_exam::read(Some(t))).ok()),
    ("ai/proposals/*.json", Whole, |t| proposals::encode(&proposals::decode(Some(t))).ok()),
    ("ai/goals/*.json", Whole, |t| record::write(&record::read(t)?).ok()),
    ("ai/predictions.json", Whole, |t| predictions::write(&predictions::read(Some(t))).ok()),
    ("ai/feedback.jsonl", Lines, |t| Some(feedback::write(&feedback::read(Some(t))))),
    ("ai/traces/*.jsonl", Lines, |t| Some(lines(t, |one| run_trace::line(run_trace::read(one).first()?).ok()))),
    ("ai/brain/*.checks.json", Whole, |t| Some(brain_checks::write(&brain_checks::read(Some(t))))),
    ("ai/brain/*/items.json", Whole, |t| sleep::write_marks(&sleep::read_marks(Some(t))?).ok()),
    ("ai/brain/*/archive.json", Whole, |t| sleep::write_archive(&sleep::read_archive(Some(t))?).ok()),
    ("ai/brain/*/sleep/*.json", Whole, |t| sleep::write_record(&sleep::read_record(Some(t))?).ok()),
    ("ai/brain/*/deep.json", Whole, |t| sleep_half::write(&sleep_half::read(t)?).ok()),
    ("ai/brain/*/hypotheses.json", Whole, |t| hypotheses::write(&hypotheses::read(Some(t))).ok()),
    ("ai/brain/*/admitted.json", Whole, |t| code_tools::write_admitted(&code_tools::read_admitted(Some(t))).ok()),
    ("ai/brain/*/playbook-series.json", Whole, |t| {
        Some(playbook_series_record::write(&playbook_series_record::read(Some(t))?))
    }),
    ("ai/brain/*/nights.json", Whole, |t| Some(nights::write(&nights::read(t)?))),
    ("ai/brain/nights.json", Whole, |t| Some(nights::Switch::read(Some(t))?.write())),
    ("ai/code/*/manifest.json", Whole, |t| Some(code_package::write_manifest(&code_package::read_manifest(Some(t))?))),
    ("ai/code/*/readings/*.json", Whole, |t| Some(code_reading::write(&code_reading::read(Some(t))?))),
    ("ai/code/*/*.json", Whole, |t| code_package::write(&code_package::read(Some(t))?).ok()),
    ("ai/courses/*/course.json", Whole, |t| course::write(&course::read(Some(t))?).ok()),
    ("ai/courses/*/pages/*.page.json", Whole, |t| page_snapshot::write(&page_snapshot::read(Some(t))?).ok()),
    ("ai/replays/library.json", Whole, |t| replay_library::write_index(&replay_library::read_index(Some(t))).ok()),
    ("ai/seminars/*/*.json", Whole, |t| seminar_codec::write(&seminar_codec::read(Some(t))?).ok()),
    ("ai/crews/*/log-*.jsonl", Lines, |t| Some(lines(t, |one| crew_log::line(crew_log::read(one).first()?).ok()))),
    ("ai/crews/*/goal.json", Whole, |t| Some(manager::write(&manager::read(t)?))),
    ("ai/crews/*/wrote.json", Whole, |t| crew_review::write(&crew_review::read(Some(t))).ok()),
    ("ai/crewhistory/ended-*.jsonl", Lines, |t| {
        Some(lines(t, |one| crew_clearing::line_of(crew_clearing::read(one).first()?).ok()))
    }),
    ("ai/crews/clearing.json", Whole, |t| Some(crew_clearing::Looks::read(t)?.words())),
    ("ai/crewhistory/*/*.json", Whole, |t| crew_history::write(&crew_history::read(Some(t))?).ok()),
    ("ai/schedules.json", Whole, |t| schedules::write(&schedules::read(Some(t))).ok()),
    ("ai/run/confirmed.json", Whole, |t| schedules::write_confirmed(&schedules::read_confirmed(Some(t))).ok()),
    ("ai/run/awake.json", Whole, |t| Some(crew_awake::write(crew_awake::read(Some(t))))),
    ("ai/run/goals.json", Whole, |t| Some(asked::write(&asked::read(t)?))),
    ("ai/run/routes-seen.json", Whole, |t| routes::write_seen(&routes::read_seen(Some(t))).ok()),
    ("ai/swarm/*/campaign.json", Whole, |t| campaign::write(&campaign::read(Some(t))?).ok()),
    ("ai/swarm/*/day-stop.json", Whole, |t| day_stop::write(&day_stop::read(Some(t)).ok()??).ok()),
    ("ai/swarm/*/log.jsonl", Lines, |t| {
        Some(lines(t, |one| campaign_log::line(campaign_log::read(Some(one)).first()?).ok()))
    }),
    ("ai/swarm/*/journal.jsonl", Lines, |t| {
        Some(lines(t, |one| keep_journal::line(keep_journal::read(Some(one)).first()?).ok()))
    }),
    ("ai/swarm/*/gates.jsonl", Lines, |t| {
        Some(lines(t, |one| gate_ledger::line(gate_ledger::read(Some(one)).first()?).ok()))
    }),
    ("ai/swarm/*/drafts/*.json", Whole, |t| draft::write(&draft::read(Some(t))?).ok()),
    ("ai/remote/started.json", Whole, |t| {
        kotlinx::encode(&kotlinx::decode::<Map<String, i64>>(t, &Config::DEFAULT).ok()?, &Config::DEFAULT).ok()
    }),
    ("ai/remote/devices.json", Whole, |t| remote_devices::write(&remote_devices::read(Some(t))).ok()),
    ("duel/current.json", Whole, |t| DuelCodec::encode(&DuelCodec::decode(t)?).ok()),
    ("duel/net/current.json", Whole, |t| Some(net_match::write_table(&net_match::read_table(t)?))),
    ("duel/replays/*.json", Whole, |t| DuelCodec::encode(&DuelCodec::decode(t)?).ok()),
    ("duel/rulings.json", Whole, |t| Some(HouseRulingBook::read(t)?.encode())),
    ("duel/records/*.json", Whole, |t| Some(duel_results::encode(&duel_results::decode(t)?))),
    ("duel/coach/*.json", Whole, |t| review::encode(&review::decode(t)?).ok()),
    ("duel/series/*.json", Whole, |t| series_compare::encode(&series_compare::decode(t)?).ok()),
    ("duel/search/value-*.json", Whole, |t| search_version::encode(&search_version::decode(t)?).ok()),
    ("effects/asked.json", Whole, |t| Some(FxAsked::decode(Some(t)).encode())),
    ("effects/goldfish/*.json", Whole, |t| GoldfishDoc::decode(Some(t)).encode().ok()),
    ("effects/mapper/*/presets.json", Whole, |t| mapper_files::decode_presets(t)?.encode().ok()),
    ("effects/*.review.json", Whole, |t| {
        Some(neue_core::duel::effects::fx_library::FxReview::decode(Some(t))?.encode())
    }),
    ("effects/played.json", Whole, |t| Some(neue_core::duel::effects::fx_trust::FxPlayed::decode(Some(t)).encode())),
    ("effects/*.json", Whole, |t| Some(FxCodec::encode(&FxCodec::decode(t)?))),
    ("shootout/*/*.priors.json", Whole, |t| shootout_priors::encode(&shootout_priors::decode(Some(t))?).ok()),
    ("shootout/*/*.ablation.json", Whole, |t| judge_ablation::encode(&judge_ablation::decode(Some(t))?).ok()),
    ("shootout/*/versus/*.json", Whole, |t| shootout_log::encode(&shootout_log::decode(Some(t))?).ok()),
    ("shootout/*/*.json", Whole, |t| shootout_log::encode(&shootout_log::decode(Some(t))?).ok()),
    ("deckversions/*/*.json", Whole, |t| deck_versions::encode(&deck_versions::decode(t)?).ok()),
    ("present/*/takes/*/take.json", Whole, |t| take::encode(&take::decode(Some(t))?).ok()),
    ("present/*/takes/*/presentation.json", Whole, |t| present_codec::encode(&present_codec::decode(Some(t))?).ok()),
    ("present/*.json", Whole, |t| present_codec::encode(&present_codec::decode(Some(t))?).ok()),
    ("world/*/world.json", Whole, |t| world_codec::encode(&world_codec::decode(Some(t))?).ok()),
    ("world/*/desk.json", Whole, |t| desk_codec::encode(&desk_codec::decode(Some(t))).ok()),
    ("world/*/log.jsonl", Lines, |t| {
        Some(lines(t, |one| world_codec::events(Some(one)).first().map(world_codec::line)))
    }),
    ("world/*/apps/*/app.json", Whole, |t| {
        // An app is named by its folder, whose name it holds too. With none that is a name, the core gives it the folder's.
        let own = json::parse_strict(t).ok()?;
        let named = match &own {
            Element::Object(object) => object.get("slug").and_then(|slug| match slug {
                Element::Primitive { content, .. } => Some(content.clone()),
                _ => None,
            }),
            _ => return None,
        };
        let by = |folder: &str| app_codec::decode(Some(t), folder);
        app_codec::encode(&named.and_then(|name| by(&name)).or_else(|| by("app"))?).ok()
    }),
    ("prep/next-round.json", Whole, |t| next_round::write(&next_round::read(t)?).ok()),
    ("companion/match.json", Whole, |t| CompanionSession::read(t).ok()?.write().ok()),
    ("site/site.json", Whole, |t| site_publish::write(&site_publish::read(Some(t))).ok()),
    ("crashes/*.json", Whole, |t| Some(crash_journal::encode(&crash_journal::decode(t)?))),
];

/// The patterns of the kinds the core reads.
pub fn kinds() -> impl Iterator<Item = &'static str> {
    KINDS.iter().map(|(pattern, ..)| *pattern)
}

/// `text` read by the core as a file of the kind `pattern` is, and written again: none when it does not read, or when there is
/// no such kind.
pub fn again(pattern: &str, text: &str) -> Option<String> {
    KINDS.iter().find(|(kind, ..)| *kind == pattern).and_then(|(_, _, again)| again(text))
}

/// Whether `path` is `pattern`'s: the same number of parts, each as the pattern's says.
fn fits(pattern: &str, path: &str) -> bool {
    let part = |pattern: &str, name: &str| match pattern.split_once('*') {
        None => pattern == name,
        Some((before, after)) => {
            name.len() >= before.len() + after.len() && name.starts_with(before) && name.ends_with(after)
        }
    };
    pattern.split('/').count() == path.split('/').count()
        && pattern.split('/').zip(path.split('/')).all(|(pattern, name)| part(pattern, name))
}

/// What reading one file came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    /// Read, and written back with everything it held.
    Whole,
    /// Read, and these of its keys did not come back as they were: a default left out, a key this build does not know, a value
    /// the reader mends, or a loss.
    Moved(Vec<String>),
    /// Not read.
    Unread,
    /// Of a kind the core does not read.
    Unknown,
}

/// Every leaf of `element` by the names of the keys down to it, a list's items together.
fn leaves(element: &Element, at: &str, out: &mut BTreeMap<String, Vec<String>>) {
    match element {
        Element::Object(object) => {
            for (key, value) in object.entries() {
                leaves(value, &if at.is_empty() { key.to_string() } else { format!("{at}.{key}") }, out);
            }
        }
        Element::Array(items) => {
            for item in items {
                leaves(item, at, out);
            }
        }
        // A stored null and a key left out are one thing to every reader here.
        Element::Null => {}
        Element::Primitive { .. } => out.entry(at.to_string()).or_default().push(json::to_text(element)),
    }
}

/// The documents of `text`; none when one of them is no JSON.
fn documents(text: &str, shape: Shape) -> Option<Vec<Element>> {
    match shape {
        Whole => Some(vec![json::parse_strict(text).ok()?]),
        Lines => text.lines().filter(|l| !kotlin::is_blank(l)).map(|l| json::parse_strict(l).ok()).collect(),
    }
}

/// `text`, the file at `path` under the data folder, read and written back.
pub fn read(path: &str, text: &str) -> Reading {
    let Some((_, shape, again)) = KINDS.iter().find(|(pattern, ..)| fits(pattern, path)) else {
        return Reading::Unknown;
    };
    let Some(there) = documents(text, *shape) else { return Reading::Unread };
    let Some(back) = again(text).and_then(|text| documents(&text, *shape)) else { return Reading::Unread };
    let (mut a, mut b) = (BTreeMap::new(), BTreeMap::new());
    for element in &there {
        leaves(element, "", &mut a);
    }
    for element in &back {
        leaves(element, "", &mut b);
    }
    if !a.is_empty() && b.is_empty() || there.len() != back.len() {
        return Reading::Unread;
    }
    let moved: Vec<String> = a
        .iter()
        .filter(|(key, values)| {
            // Every value there, as often as it was there.
            let mut left = b.get(*key).cloned().unwrap_or_default();
            !values.iter().all(|value| left.iter().position(|v| v == value).map(|i| left.swap_remove(i)).is_some())
        })
        .map(|(key, _)| key.clone())
        .collect();
    if moved.is_empty() { Reading::Whole } else { Reading::Moved(moved) }
}

/// What the files of one kind came to.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Tally {
    /// How many there are.
    pub files: usize,
    /// How many of them do not read.
    pub unread: usize,
    /// The keys that moved, each with how many files it moved in.
    pub moved: BTreeMap<String, usize>,
}

/// A folder's files read as data.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Tallies {
    /// By the pattern of the kind.
    pub kinds: BTreeMap<&'static str, Tally>,
    /// Files of no kind the core reads, by the folder at the top.
    pub unknown: BTreeMap<String, usize>,
}

/// The largest file read as data. Nothing the app writes as a document comes near it.
const MOST: u64 = 256 * 1024 * 1024;

/// Every file under `folder` read as data, but in the folders `skipped` at its top. Links are not followed.
pub fn read_all(folder: &Path, skipped: &[&str]) -> Tallies {
    let mut out = Tallies::default();
    walk(folder, "", skipped, &mut out);
    out
}

fn walk(folder: &Path, at: &str, skipped: &[&str], out: &mut Tallies) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if at.is_empty() { name.clone() } else { format!("{at}/{name}") };
        let Ok(meta) = std::fs::symlink_metadata(entry.path()) else { continue };
        if meta.is_dir() {
            if !(at.is_empty() && skipped.contains(&name.as_str())) {
                walk(&entry.path(), &path, skipped, out);
            }
            continue;
        }
        let kind = KINDS.iter().find(|(pattern, ..)| fits(pattern, &path)).map(|(pattern, ..)| *pattern);
        let (Some(kind), true) = (kind, meta.is_file()) else {
            // What stands beside the database at the top is not a folder's.
            if let Some((top, _)) = path.split_once('/') {
                *out.unknown.entry(top.to_string()).or_default() += 1;
            }
            continue;
        };
        let text = (meta.len() <= MOST).then(|| std::fs::read(entry.path()).ok()).flatten();
        let reading = text.and_then(|bytes| String::from_utf8(bytes).ok()).map(|text| read(&path, &text));
        let tally = out.kinds.entry(kind).or_default();
        tally.files += 1;
        match reading {
            Some(Reading::Whole) => {}
            Some(Reading::Moved(keys)) => {
                for key in keys {
                    *tally.moved.entry(key).or_default() += 1;
                }
            }
            _ => tally.unread += 1,
        }
    }
}
