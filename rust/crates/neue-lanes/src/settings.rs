//! R7.1b's lanes, in the shapes `ParitySettings.kt` wrote Kotlin's answers: `settings-catalogue`, `start-steps`,
//! `offline-words`, `release-track`, `short-dates` and `crash-loop`. A float is its raw bits in hexadecimal.

use neue_core::data::pool_sync::{PoolCheck, PoolProgress};
use neue_core::offline::{self, ArtCount};
use neue_core::operator::unattended;
use neue_core::prep::dates;
use neue_core::settings::settings_catalog::{self, SettingsFamily, SettingsTopic};
use neue_core::start::start_steps::{self, StartState, StartStep};
use neue_core::stored::generated::StartPrefs;
use neue_core::update::release_track::{self, CpuArch, DesktopOs, Release, ReleaseAsset, Track, Update};
use serde_json::{Value, json};

use crate::input::{field, flag, long, text};

fn int(input: &Value, key: &str) -> i32 {
    i32::try_from(long(input, key)).unwrap_or_else(|_| panic!("{key:?} is not an Int: {input}"))
}

fn maybe<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    field(input, key).as_str()
}

fn texts(input: &Value, key: &str) -> Vec<String> {
    let items = field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"));
    items.iter().map(|item| item.as_str().expect("text").to_string()).collect()
}

/// What `ParityJson.outcome` writes; every exception these ports answer is the number too long to be read.
fn outcome<E>(answer: Result<Value, E>) -> Value {
    match answer {
        Ok(value) => json!({ "ok": value }),
        Err(_) => json!({ "throws": "NumberFormatException" }),
    }
}

/// `settings-catalogue`: the topics, and what a search finds among them.
pub fn catalogue(input: &Value) -> Value {
    match text(input, "op") {
        "topics" => SettingsTopic::ENTRIES
            .into_iter()
            .map(|t| {
                let family = t.family();
                let kotlin = ["APPEARANCE", "BUILDING", "ASSISTANT", "DATA", "SHARING", "SUPPORT"][family.ordinal()];
                json!([t.name(), t.title(), kotlin, family.title()])
            })
            .collect(),
        "families" => SettingsFamily::ENTRIES.into_iter().map(|family| json!(family.title())).collect(),
        "search" => {
            let without = texts(input, "without");
            let found =
                settings_catalog::search(text(input, "query"), |topic| !without.iter().any(|w| w == topic.name()));
            found.iter().map(|m| json!(format!("{}|{}|{}", m.topic.name(), m.label, m.row.unwrap_or("-")))).collect()
        }
        "row" => json!(settings_catalog::matches_row(text(input, "indexed"), text(input, "shown"))),
        other => panic!("no op {other:?}"),
    }
}

/// A state as eleven noughts and ones, in the order Kotlin declares them.
fn state(bits: &str) -> StartState {
    let on: Vec<bool> = bits.chars().map(|c| c == '1').collect();
    let [
        has_decks,
        sync_on,
        ai_enabled,
        ai_connected,
        art_settled,
        voice_ready,
        world_ready,
        rules_chosen,
        record_ready,
        lounge_ready,
        seminar_ready,
    ] = on[..]
    else {
        panic!("{bits} is not a state")
    };
    StartState {
        has_decks,
        sync_on,
        ai_enabled,
        ai_connected,
        art_settled,
        voice_ready,
        world_ready,
        rules_chosen,
        record_ready,
        lounge_ready,
        seminar_ready,
    }
}

/// `start-steps`: the setup's steps, and which are offered.
pub fn start_steps(input: &Value) -> Value {
    match text(input, "op") {
        "steps" => StartStep::ENTRIES
            .into_iter()
            .map(|s| json!([s.id().to_uppercase(), s.id(), s.desk(), s.apk(), s.new_only()]))
            .collect(),
        "of" => json!(StartStep::of(text(input, "id")).map(|s| s.id().to_uppercase())),
        "defaults" => {
            let bits = "00000110111";
            assert_eq!(state(bits), StartState::default());
            json!(bits)
        }
        "pending" => {
            let prefs = StartPrefs { seen: text(input, "seen").to_string(), done: texts(input, "done") };
            let state = state(text(input, "state"));
            let steps = start_steps::pending(text(input, "current"), &prefs, &state, flag(input, "android"));
            outcome(steps.map(|steps| {
                let ids: Vec<&str> = steps.into_iter().map(StartStep::id).collect();
                json!({"steps": ids, "new": start_steps::is_new(&prefs, &state)})
            }))
        }
        other => panic!("no op {other:?}"),
    }
}

fn check(value: &Value) -> Option<PoolCheck> {
    if value.is_null() {
        return None;
    }
    let (cards, checked_at) = (long(value, "cards"), long(value, "at"));
    let owned = |key: &str| maybe(value, key).map(str::to_string);
    Some(match text(value, "is") {
        "current" => PoolCheck::Current { version: owned("version"), cards, checked_at },
        "behind" => {
            PoolCheck::Behind { local: owned("local"), remote: text(value, "remote").to_string(), cards, checked_at }
        }
        "unreachable" => PoolCheck::Unreachable { cards, checked_at },
        other => panic!("no check {other:?}"),
    })
}

fn progress(value: &Value) -> Option<PoolProgress> {
    if value.is_null() {
        return None;
    }
    Some(match text(value, "is") {
        "asking" => PoolProgress::Asking,
        "downloading" => PoolProgress::Downloading { bytes: long(value, "bytes"), expected: long(value, "expected") },
        "reading" => PoolProgress::Reading,
        "saving" => PoolProgress::Saving { done: int(value, "done"), total: int(value, "total") },
        other => panic!("no progress {other:?}"),
    })
}

fn double(input: &Value, key: &str) -> f64 {
    let bits = u64::from_str_radix(text(input, key), 16);
    f64::from_bits(bits.unwrap_or_else(|_| panic!("{key:?} is not a double's bits: {input}")))
}

fn art(value: &Value) -> ArtCount {
    ArtCount {
        have: int(value, "have"),
        unavailable: int(value, "unavailable"),
        total: int(value, "total"),
        bytes: long(value, "bytes"),
        per_second: double(value, "perSecond"),
    }
}

/// `offline-words`: what the pool and the pictures are said to be.
pub fn offline_words(input: &Value) -> Value {
    let bits = |x: f32| json!(format!("{:08x}", x.to_bits()));
    match text(input, "op") {
        "pool" => {
            let (check, updating) = (check(field(input, "check")), progress(field(input, "updating")));
            json!(offline::pool_line(check.as_ref(), int(input, "cards"), maybe(input, "clock"), updating.as_ref()))
        }
        "count" => {
            let art = art(field(input, "art"));
            json!({
                "settled": art.settled(),
                "remaining": art.remaining(),
                "complete": art.complete(),
                "fraction": bits(art.fraction()),
                "percent": art.percent(),
            })
        }
        "art" => {
            let on = input.get("switch").and_then(Value::as_bool).unwrap_or(true);
            json!(offline::art_line(&art(field(input, "art")), flag(input, "on"), maybe(input, "problem"), on))
        }
        "ready" => {
            let check = check(field(input, "check"));
            let art = art(field(input, "art"));
            let ready = offline::readiness(check.as_ref(), int(input, "cards"), &art, flag(input, "on"));
            json!([ready.ready, ready.words])
        }
        "eta" => json!(offline::eta(int(input, "left"), double(input, "perSecond"))),
        "readout" => {
            let pool = progress(field(input, "pool"));
            let art = Some(field(input, "art")).filter(|art| !art.is_null()).map(art);
            let said = offline::readout(pool.as_ref(), art.as_ref(), flag(input, "running"), maybe(input, "problem"));
            said.map_or(Value::Null, |said| {
                json!({"label": said.label, "figure": said.figure, "fraction": bits(said.fraction), "detail": said.detail})
            })
        }
        other => panic!("no op {other:?}"),
    }
}

const SYSTEMS: [&str; 4] = ["WINDOWS", "MAC", "LINUX", "ANDROID"];

fn system(input: &Value) -> DesktopOs {
    let at = SYSTEMS.iter().position(|name| *name == text(input, "os")).expect("a system");
    DesktopOs::ENTRIES[at]
}

fn arch_name(arch: CpuArch) -> &'static str {
    match arch {
        CpuArch::Arm64 => "ARM64",
        CpuArch::X64 => "X64",
    }
}

fn arch(input: &Value) -> Option<CpuArch> {
    let name = maybe(input, "arch")?;
    CpuArch::ENTRIES.into_iter().find(|arch| arch_name(*arch) == name)
}

fn release(value: &Value) -> Release {
    let files = texts(value, "assets").into_iter().enumerate();
    Release {
        version_name: text(value, "version").to_string(),
        tag_name: text(value, "tag").to_string(),
        notes: text(value, "notes").to_string(),
        html_url: text(value, "page").to_string(),
        pre_release: flag(value, "pre"),
        assets: files
            .map(|(i, name)| ReleaseAsset { name, url: format!("file {i}"), size_bytes: 10, digest: None })
            .collect(),
    }
}

fn update(update: Option<Update>) -> Value {
    update.map_or(Value::Null, |u| json!([u.version_name, u.release.tag_name, u.installer.map(|file| file.name)]))
}

/// `release-track`: the track's tags, its newest release and this machine's installer.
pub fn release_track(input: &Value) -> Value {
    match text(input, "op") {
        "os" => {
            let os = DesktopOs::of(text(input, "name"));
            json!(DesktopOs::ENTRIES.iter().position(|o| *o == os).map(|at| SYSTEMS[at]))
        }
        "arch" => json!(CpuArch::of(text(input, "name")).map(arch_name)),
        "version" => outcome(Track::NEUE.version_of(text(input, "tag")).map(|version| json!(version))),
        "installer" => {
            let release = release(field(input, "release"));
            let file = release_track::installer_for(&release, system(input), arch(input));
            json!(file.map(|file| file.name.clone()))
        }
        "newest" => {
            let releases: Vec<Release> =
                field(input, "releases").as_array().expect("releases").iter().map(release).collect();
            outcome(Track::NEUE.newest(&releases, text(input, "current"), system(input), arch(input)).map(update))
        }
        "apk" => {
            let latest = Some(field(input, "release")).filter(|r| !r.is_null()).map(release);
            outcome(release_track::apk_update(latest.as_ref(), text(input, "current")).map(update))
        }
        "name" => {
            let name = release_track::installer_name(text(input, "version"), system(input), arch(input));
            json!(name.split('-').collect::<Vec<&str>>())
        }
        other => panic!("no op {other:?}"),
    }
}

/// `short-dates`: a moment as it is read.
pub fn short_dates(input: &Value) -> Value {
    json!(dates::short(long(input, "at"), int(input, "offset"), field(input, "now").as_i64()))
}

/// `crash-loop`: whether the app closed as it started, twice.
pub fn crash_loop(input: &Value) -> Value {
    let runs: Vec<(i64, i64)> = field(input, "runs")
        .as_array()
        .expect("runs")
        .iter()
        .map(|run| (run[0].as_i64().expect("a start"), run[1].as_i64().expect("a crash")))
        .collect();
    json!(unattended::crash_loop(&runs, field(input, "previous").as_i64()))
}
