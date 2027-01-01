//! `sync-plan`, `sync-json-merge`, `sync-files`, `sync-guide-merge` and `sync-items`, in the shapes `ParitySync.kt` wrote
//! Kotlin's answers.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use neue_core::backup::paths;
use neue_core::json::{self as tree, Element, Object};
use neue_core::kotlinx::{self, Config, Map};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::stored::generated::{NeuePreferences, UiPreferences};
use neue_core::sync::guide_history::{self, GuideHistory};
use neue_core::sync::guide_merge;
use neue_core::sync::hash_order::HashOrdered;
use neue_core::sync::json_merge;
use neue_core::sync::sync::{self, ConflictRule, LocalItem, Manifest, SyncError, SyncState, Version};
use neue_core::sync::sync_engine::ManifestCache;
use neue_core::sync::sync_merges;
use neue_core::sync::sync_plan::{self, LocalMeta, Step};
use neue_core::sync::synced_deck::{self, SyncedDeck};
use neue_core::sync::synced_prefs;
use neue_core::sync::taken::{self, Taken};
use neue_parity::from_hex;
use serde_json::{Value, json};

use crate::learn::{asked, field, flag, int, maybe, text, texts};
use crate::sync_engine::outcome;

pub fn rule_name(r: ConflictRule) -> &'static str {
    match r {
        ConflictRule::KeepBoth => "KEEP_BOTH",
        ConflictRule::Merge => "MERGE",
        ConflictRule::Newer => "NEWER",
        ConflictRule::Entries => "ENTRIES",
        ConflictRule::Reports => "REPORTS",
        ConflictRule::Predictions => "PREDICTIONS",
        ConflictRule::Playbook => "PLAYBOOK",
        ConflictRule::Ledger => "LEDGER",
        ConflictRule::Schedules => "SCHEDULES",
        ConflictRule::Rules => "RULES",
        ConflictRule::BrainMarks => "BRAIN_MARKS",
        ConflictRule::BrainArchive => "BRAIN_ARCHIVE",
        ConflictRule::Feedback => "FEEDBACK",
        ConflictRule::Suggestions => "SUGGESTIONS",
        ConflictRule::Shootout => "SHOOTOUT",
        ConflictRule::GuideBook => "GUIDE_BOOK",
        ConflictRule::GuideNotes => "GUIDE_NOTES",
        ConflictRule::Questions => "QUESTIONS",
        ConflictRule::Goals => "GOALS",
        ConflictRule::Remembered => "REMEMBERED",
        ConflictRule::ReadFrom => "READ_FROM",
    }
}

fn version(of: &Value) -> Option<Version> {
    of.as_str().map(|t| sync::decode(t).expect("Kotlin's own version"))
}

fn said(v: &Version) -> String {
    sync::encode(v).expect("a version is written")
}

fn entries<T>(of: &Value, each: impl Fn(&Value) -> T) -> Vec<(String, T)> {
    of.as_object().expect("an object").iter().map(|(k, v)| (k.clone(), each(v))).collect()
}

fn versions(of: &Value) -> Vec<(String, Version)> {
    entries(of, |v| version(v).expect("a version"))
}

fn manifests(of: &Value) -> Vec<Manifest> {
    let list = of.as_array().expect("a list").iter();
    list.map(|t| sync::decode(t.as_str().expect("a text")).expect("Kotlin's own manifest")).collect()
}

fn step(s: &Step) -> Value {
    match s {
        Step::Send { path, hash, at } => json!(["send", path, hash, at]),
        Step::Tombstone { path } => json!(["tombstone", path]),
        Step::Take { path, version, republish } => json!(["take", path, said(version), republish]),
        Step::Agree { path, version } => json!(["agree", path, said(version)]),
        Step::Conflict { path, local, remote, base, local_wins, apart } => {
            json!(["conflict", path, [local.hash, local.at], said(remote), base.as_ref().map(said), local_wins, apart])
        }
    }
}

fn again<T: kotlinx::Typed>(input: &Value) -> Value {
    json!(sync::decode::<T>(text(input, "text")).ok().and_then(|v| sync::encode(&v).ok()))
}

/// What syncs that ended early wrote down, laid over what was agreed, and what of it stands with what is here.
fn laid(input: &Value) -> Value {
    let mut state: SyncState = sync::decode(text(input, "state")).expect("a state");
    let lines = texts(input, "lines").into_iter().map(|line| sync::decode::<Taken>(&line).expect("a line"));
    let undone = taken::lay_over(&mut state, lines);
    let here = entries(field(input, "here"), |h| LocalItem {
        hash: h[0].as_str().expect("a hash").to_string(),
        at: h[1].as_i64().expect("a time"),
        bytes: Rc::new(|| Ok(Vec::new())),
    });
    let here: HashMap<String, LocalItem> = here.into_iter().collect();
    let of =
        |items: &Map<String, Version>| json!(items.0.iter().map(|(k, v)| (k, said(v))).collect::<BTreeMap<_, _>>());
    json!({ "state": of(&state.items), "stands": of(&taken::stands(&state.items, &undone, &here)) })
}

/// `sync-plan`.
pub fn sync_plan(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "rule" => json!(texts(input, "of").iter().map(|p| rule_name(sync::rule(p))).collect::<Vec<_>>()),
        "deck" => json!(texts(input, "of").iter().map(|p| paths::guide_deck(p)).collect::<Vec<_>>()),
        "order" => {
            let mut m = HashOrdered::of(texts(input, "first").into_iter().map(|k| (k, 0)).collect());
            for k in texts(input, "gone") {
                m.remove(&k);
            }
            for k in texts(input, "then") {
                m.put(k, 1);
            }
            json!(m.entries().iter().map(|(k, _)| *k).collect::<Vec<_>>())
        }
        "newer" => {
            let of: Vec<Version> = field(input, "of").as_array().expect("a list").iter().filter_map(version).collect();
            let row = |x: &Version| of.iter().map(|y| x.newer_than(y)).collect::<Vec<_>>();
            json!({
                "newer": of.iter().map(row).collect::<Vec<_>>(),
                "content": of.iter().map(Version::content).collect::<Vec<_>>(),
            })
        }
        "latest" => {
            let latest = sync::latest(&manifests(field(input, "of")));
            json!(latest.iter().map(|(k, v)| (k, said(v))).collect::<BTreeMap<_, _>>())
        }
        "plan" => {
            let local: HashMap<String, LocalMeta> = entries(field(input, "local"), |m| LocalMeta {
                hash: m[0].as_str().expect("a hash").to_string(),
                at: m[1].as_i64().expect("a time"),
            })
            .into_iter()
            .collect();
            let of = |key: &str| versions(field(input, key)).into_iter().collect();
            json!(
                sync_plan::plan(
                    &of("base"),
                    &local,
                    &of("remote"),
                    input.get("me").and_then(Value::as_str).unwrap_or_default()
                )
                .iter()
                .map(step)
                .collect::<Vec<_>>()
            )
        }
        "after" => {
            let of: Vec<Option<Version>> = field(input, "of").as_array().expect("a list").iter().map(version).collect();
            let guide: GuideHistory = guide_history::after(&of.iter().map(Option::as_ref).collect::<Vec<_>>());
            json!(said(&Version { guide: Some(guide), ..Version::default() }))
        }
        "diverge" => {
            let pairs = field(input, "of").as_array().expect("a list").iter();
            let of = |p: &Value, i: usize| version(&p[i]).expect("a version");
            json!(pairs.map(|p| guide_history::diverge(&of(p, 0), &of(p, 1))).collect::<Vec<_>>())
        }
        "resume" => {
            let published = maybe(input, "published").map(|t| sync::decode::<Manifest>(t).expect("a manifest"));
            let here =
                entries(field(input, "here"), |h| LocalMeta { hash: h.as_str().expect("a hash").to_string(), at: 0 });
            let state = Map(versions(field(input, "state")));
            let out = guide_history::resume(&state, published.as_ref(), &here.into_iter().collect());
            json!(out.0.iter().map(|(k, v)| (k, said(v))).collect::<BTreeMap<_, _>>())
        }
        "of" => {
            let of: Vec<Option<Version>> = field(input, "of").as_array().expect("a list").iter().map(version).collect();
            let of: Vec<Option<&Version>> = of.iter().map(Option::as_ref).collect();
            json!(said(&Version { guide: Some(guide_history::of(text(input, "path"), &of)), ..Version::default() }))
        }
        "common" => {
            let of: Vec<Version> = field(input, "of").as_array().expect("a list").iter().filter_map(version).collect();
            json!(guide_history::common(text(input, "path"), &of[0], &of[1]))
        }
        "peers" => {
            let state = Map(versions(field(input, "state")));
            let out = guide_history::peers(
                &manifests(field(input, "of")),
                &state,
                input.get("me").and_then(Value::as_str).unwrap_or_default(),
            );
            json!(out.iter().map(|(k, v)| (k, said(v))).collect::<BTreeMap<_, _>>())
        }
        "taken" => laid(input),
        "version" => again::<Version>(input),
        "manifest" => again::<Manifest>(input),
        "state" => again::<SyncState>(input),
        "cache" => {
            let mut cache = ManifestCache::default();
            let asks = field(input, "asks").as_array().expect("a list");
            let mut out = Vec::new();
            for put in field(input, "puts").as_array().expect("a list") {
                let name = put[0].as_str().expect("a name");
                let m = sync::decode(put[2].as_str().expect("a text")).expect("a manifest");
                cache.put(name, put[1].as_str(), m);
                out.push(asks.iter().map(|s| cache.get(name, s.as_str()).map(|m| m.at)).collect::<Vec<_>>());
            }
            json!(out)
        }
        other => panic!("no such question: {other}"),
    })
}

fn object(text: &str) -> Object {
    match tree::parse_strict(text) {
        Ok(Element::Object(o)) => o,
        other => panic!("no object: {other:?}"),
    }
}

/// `sync-json-merge`.
pub fn sync_json_merge(input: &Value) -> Value {
    asked(input, |input| {
        let base = maybe(input, "base").map(object);
        let (l, r) = (object(text(input, "local")), object(text(input, "remote")));
        let out = json_merge::three_way(base.as_ref(), &l, &r, flag(input, "newer"), int(input, "depth"));
        json!(tree::to_text(&Element::Object(out)))
    })
}

/// `sync-files`.
pub fn sync_files(input: &Value) -> Value {
    asked(input, |input| {
        let (base, mine, theirs) = (maybe(input, "base"), text(input, "mine"), text(input, "theirs"));
        let out = match text(input, "op") {
            "entries" => Ok(Some(sync_merges::entries(base, mine, theirs, flag(input, "newer")))),
            "reports" => sync_merges::reports(mine, theirs).map(Some),
            "schedules" => sync_merges::schedules(base, mine, theirs),
            other => panic!("no such question: {other}"),
        };
        outcome(out.map(|t| json!(t)).map_err(SyncError::from))
    })
}

/// `sync-guide-merge`.
pub fn sync_guide_merge(input: &Value) -> Value {
    asked(input, |input| {
        let whole = |o: Option<Object>| json!(o.map(|o| tree::to_text(&Element::Object(o))));
        if text(input, "op") == "bytes" {
            let bytes = from_hex(text(input, "hex")).expect("digits");
            return whole(guide_merge::read(ConflictRule::GuideNotes, &bytes));
        }
        let rule = if text(input, "rule") == "GUIDE_BOOK" { ConflictRule::GuideBook } else { ConflictRule::GuideNotes };
        if text(input, "op") == "read" {
            return whole(guide_merge::read(rule, text(input, "text").as_bytes()));
        }
        let base = maybe(input, "base").map(str::as_bytes);
        let (mine, theirs) = (text(input, "mine").as_bytes(), text(input, "theirs").as_bytes());
        let merged = guide_merge::merge(rule, base, mine, theirs, flag(input, "newer"));
        outcome(merged.map(|m| json!([String::from_utf8_lossy(&m.bytes), m.recover])))
    })
}

fn settings(input: &Value) -> NeuePreferences {
    kotlinx::decode(text(input, "prefs"), &Config::DEFAULT).expect("Kotlin's own settings")
}

fn shared(input: &Value) -> UiPreferences {
    kotlinx::decode(text(input, "prefs"), &Config::DEFAULT).expect("Kotlin's own settings")
}

fn written<T: kotlinx::Typed>(of: &T) -> Value {
    json!(kotlinx::encode(of, &Config::DEFAULT).expect("settings are written"))
}

/// The names of a class's own fields.
fn fields<T: kotlinx::Typed>(of: &T) -> Vec<String> {
    let all = Config { encode_defaults: true, ..Config::DEFAULT };
    let Ok(Element::Object(o)) = of.write(&all) else { panic!("settings are an object") };
    o.keys().map(str::to_string).collect()
}

/// `sync-items`.
pub fn sync_items(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "lists" => {
            let prefs: NeuePreferences = kotlinx::constant("{}");
            json!({
                "synced": synced_prefs::SYNCED,
                "device": synced_prefs::DEVICE,
                "aiSynced": synced_prefs::AI_SYNCED,
                "aiDevice": synced_prefs::AI_DEVICE,
                "format": synced_prefs::FORMAT_SYNCED,
                "fields": fields(&prefs),
                "aiFields": fields(&prefs.ai),
                "paths": [synced_prefs::PATH, synced_prefs::FORMAT_PATH],
                "services": synced_prefs::SERVICES,
                "each": [synced_prefs::OFF, synced_prefs::FOLDER, synced_prefs::WEBDAV, synced_prefs::GOOGLE_DRIVE],
            })
        }
        "extract" => json!(synced_prefs::extract(&settings(input)).expect("settings are written")),
        "apply" => {
            let synced = text(input, "synced").as_bytes();
            written(&synced_prefs::apply(&settings(input), synced).expect("this device's own"))
        }
        "applyBytes" => {
            let synced = from_hex(text(input, "hex")).expect("digits");
            written(&synced_prefs::apply(&settings(input), &synced).expect("this device's own"))
        }
        "extractFormat" => json!(synced_prefs::extract_format(&shared(input)).expect("settings are written")),
        "applyFormat" => {
            let synced = text(input, "synced").as_bytes();
            written(&synced_prefs::apply_format(&shared(input), synced).expect("this device's own"))
        }
        "deck" => {
            let cards = |key: &str| -> Vec<CardId> {
                let list = field(input, key).as_array().expect("a list").iter();
                list.map(|c| CardId(crate::learn::int_of(c))).collect()
            };
            let deck = Deck { main: cards("main"), extra: cards("extra"), side: cards("side") };
            let extended = maybe(input, "extended").map(object);
            let of = SyncedDeck::of(text(input, "name"), &deck, text(input, "notes"), extended.as_ref());
            outcome(of.text().map(|t| json!(t)).map_err(SyncError::from))
        }
        "readDeck" => outcome(
            synced_deck::read(text(input, "text").as_bytes())
                .map(|d| {
                    let ids = |of: &[CardId]| of.iter().map(|c| c.0).collect::<Vec<_>>();
                    let deck = d.deck();
                    Ok(json!([d.text()?, ids(&deck.main), ids(&deck.extra), ids(&deck.side)]))
                })
                .transpose()
                .map(|of| json!(of)),
        ),
        "ids" => {
            let of = texts(input, "of");
            json!(of.iter().map(|p| json!([synced_deck::id_of(p), synced_deck::path(p)])).collect::<Vec<_>>())
        }
        other => panic!("no such question: {other}"),
    })
}
