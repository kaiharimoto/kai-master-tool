//! Every door that takes words from outside, given words that somebody damaged: what a page, another device, a phone, a friend at the
//! Lounge, a provider or a file says is read or refused, and never brings the app down, holds it up, or gets a place, an address or a
//! mark past the rule for it.
//!
//! The words come out of the kept answers of the lanes, so they look like what is really sent, and are cut, doubled, swapped and spoilt
//! at random. A short run is in every test run. The long one, a number of seconds for each door:
//! `NEUE_DOORS=600 cargo test --release -p neue-core --test doors -- --ignored --nocapture`, and `NEUE_DOOR=<part of a name>` for one alone.
//! What fell stands in the message, whole, and is made a test of its own where it is mended.

use std::hint::black_box;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use neue_core::ai::calc::calc;
use neue_core::ai::cli::{self, claude, codex};
use neue_core::ai::course::{course, db_replay, page_snapshot, replay_library, transcript};
use neue_core::ai::meta::field_store;
use neue_core::ai::remote::{remote_devices, remote_feed, remote_mail, remote_messages, remote_pairing};
use neue_core::ai::report::book::{book_math, book_notes, book_suggestions, chapter_past, guide_book, guide_home};
use neue_core::ai::rules::{wikitext, ygo_org, yugipedia};
use neue_core::ai::seminar::seminar_codec;
use neue_core::ai::web::{html_text, one_line, redirect, search_results, untrusted, url_guard};
use neue_core::ai::wire::{anthropic_stream, open_ai_chat};
use neue_core::backup::paths;
use neue_core::cards::{banlist_store, banlists, region_check};
use neue_core::crash::crash_entry::{crash_fingerprint, crash_journal};
use neue_core::crash::crash_status::release_notes_book;
use neue_core::deck::deck_versions;
use neue_core::duel::lounge::{lounge_decks, lounge_gate, lounge_rules, lounge_wire, lounge_words};
use neue_core::duel::net::{duel_wire, net_match, pair_code};
use neue_core::files::{data_tree, key_scrub, path_scrub};
use neue_core::json::{self, Element};
use neue_core::kotlin::random::Random;
use neue_core::present::present_codec;
use neue_core::present::record::{take, wav};
use neue_core::remote::{card_dto, card_set_release, player_pages, tournament_decks};
use neue_core::sync::sync::{self, ConflictRule, Manifest, SyncState};
use neue_core::sync::{http, json_merge, sync_merges, synced_deck, web_dav_store};
use neue_core::update::notes_text;
use neue_core::web::web_codec;
use neue_core::ydk::deck_qr::{DeckQrParts, Miniz};
use neue_core::ydk::{base45, deck_exports, deck_file, deck_qr, file_names, ydk_codec};

/// The longest a reading may take of words no longer than [`LONG`]; more in a build that is checked at every step.
const SLOWEST: Duration = Duration::from_millis(if cfg!(debug_assertions) { 10_000 } else { 1_000 });
/// The longest words that are tried, in bytes.
const LONG: usize = 200_000;
/// The room a thread of the app's has: words that need more end the program, and nothing can catch that.
const STACK: usize = 2 << 20;

type Reads = fn(&str);

/// A door: what it is, the lanes whose words it is given, and what reads them there.
struct Door(&'static str, &'static [&'static str], Reads);

/// Whether a reader takes these words for what it reads: words that are turned away at once try nothing behind the door. Each door's have to
/// open every reader named for it here, unspoilt.
type Opens = (&'static str, fn(&str) -> bool);

#[allow(clippy::too_many_lines)] // A list, by its doors.
fn opens(door: &str) -> &'static [Opens] {
    match door {
        "web: what a search found" => &[("a hit", |s| !search_results::duck_duck_go(s, 8).is_empty())],
        "web: where it may go" => &[("an address that may be read", |s| url_guard::refusal(s).is_none())],
        "web: Yugipedia" => &[
            ("a search", |s| !yugipedia::search_hits(s).is_empty()),
            ("a page", |s| yugipedia::wikitext_of(s).is_some()),
            ("its sections", |s| yugipedia::has_sections(s)),
            ("headings", |s| !wikitext::sections(s).is_empty()),
            ("regions", |s| region_check::decode(s).is_some()),
        ],
        "web: banlists" => &[
            ("a list", |s| banlists::parse("Forbidden & Limited List (TCG)", s, None).is_some()),
            ("one kept", |s| banlist_store::decode(s).is_some()),
        ],
        "web: Konami's rulings" => {
            &[("the index", |s| ygo_org::index(s).is_ok()), ("a card", |s| ygo_org::card(s).is_ok())]
        }
        "web: tournament lists" => &[
            ("lists", |s| tournament_decks::parse(s, 1).is_ok_and(|all| !all.is_empty())),
            ("a field kept", |s| field_store::decode(s).is_some()),
        ],
        "web: a player's page" => &[("a career", |s| player_pages::career(s).is_some())],
        "web: the card pool" => &[
            ("a card", |s| card_dto::decode(s).is_ok()),
            ("sets", |s| card_set_release::decode(s).is_ok_and(|all| !all.is_empty())),
        ],
        "course: captions" => &[("lines", |s| transcript::parse(s).is_ok_and(|all| all.len() > 1))],
        "course: a replay" => &[("a replay", |s| db_replay::parse(s).is_some())],
        "course: what is kept" => {
            &[("a course", |s| course::read(Some(s)).is_some()), ("a page", |s| page_snapshot::read(Some(s)).is_some())]
        }
        "sync: a manifest" => &[
            ("a manifest", |s| sync::decode::<Manifest>(s).is_ok()),
            ("a state", |s| sync::decode::<SyncState>(s).is_ok()),
        ],
        "sync: where a file goes" => &[("a place", |s| paths::safe(s).is_some())],
        "sync: a deck" => &[("a deck", |s| synced_deck::read(s.as_bytes()).is_some())],
        "sync: two of one file" => &[
            ("a playbook", |s| sync_merges::reads("ai/x.json", ConflictRule::Playbook, s.as_bytes())),
            ("a ledger", |s| sync_merges::reads("ai/x.json", ConflictRule::Ledger, s.as_bytes())),
            ("a guide", |s| sync_merges::reads("ai/x.json", ConflictRule::GuideBook, s.as_bytes())),
        ],
        "phone: a message" => &[("a message", |s| remote_messages::decode(s).is_some())],
        "phone: the feed and the mail" => &[
            ("a feed", |s| remote_feed::decode(s).is_some()),
            ("one sealed", |s| remote_mail::read_sealed(Some(s)).is_some()),
            ("a letter", |s| remote_mail::read(Some(s)).is_some()),
            ("replies", |s| !remote_mail::read_replies(Some(s)).is_empty()),
        ],
        "phone: a pairing" => &[
            ("a code", |s| remote_pairing::read(s).is_some()),
            ("a request", |s| remote_pairing::request(s).is_some()),
        ],
        "table: a message" => &[
            ("a message", |s| duel_wire::decode(s).is_some()),
            ("an open table", |s| net_match::read_table(s).is_some()),
        ],
        "table: a code" => {
            &[("a code", |s| pair_code::decode(s).is_some()), ("a picture's", |s| pair_code::from_qr(s).is_some())]
        }
        "lounge: a message" => &[("a message", |s| lounge_wire::decode(s).is_some())],
        "lounge: a name, a deck, an address" => &[
            ("a name", |s| lounge_rules::nick(s).is_some()),
            ("a deck", |s| lounge_decks::read(s).is_some()),
            ("an address", |s| lounge_gate::parse(s).is_some()),
        ],
        "provider: Anthropic's" => &[
            ("an answer", |s| anthropic(s) > 2),
            ("models", |s| anthropic_stream::models(s).is_ok_and(|(all, _)| !all.is_empty())),
        ],
        "provider: OpenAI's kind" => {
            &[("an answer", |s| open_ai(s) > 1), ("models", |s| open_ai_chat::model_ids(s).len() > 1)]
        }
        "provider: a plan's app" => &[("Claude Code's", |s| claudes(s) > 1), ("Codex's", |s| codexs(s) > 1)],
        "tool: a sum" => &[("a sum", |s| calc::eval(s).is_ok())],
        "kept: a crash" => &[
            ("an entry", |s| crash_journal::decode(s).is_some()),
            ("a run", |s| crash_journal::last_run(s).is_some()),
            ("a trace", |s| crash_fingerprint::of_trace(s).is_ok()),
        ],
        "file: a deck" => &[
            ("a deck", |s| s.contains("#main")),
            ("a link", |s| deck_exports::ydke_decode(s).is_some()),
            ("a version", |s| deck_versions::decode(s).is_some()),
        ],
        "file: a code's parts" => {
            &[("a code", |s| deck_qr::read(s, &Miniz).is_some()), ("parts", |s| s.starts_with("NMT1P:"))]
        }
        "file: a web" => &[("a web", |s| web_codec::read(s).is_some())],
        "file: a guide" => &[
            ("a guide", |s| guide_book::read(Some(s)).is_some_and(|g| !g.chapters.is_empty())),
            ("a home", |s| guide_home::parse(s).is_some()),
        ],
        "file: a formula" => &[("a formula", |s| s.contains("\\frac") && book_math::parse(s).is_ok())],
        "file: a talk" => {
            &[("a talk", |s| present_codec::decode(Some(s)).is_some()), ("a take", |s| take::decode(Some(s)).is_some())]
        }
        "file: a seminar and a sound" => &[
            ("a seminar", |s| seminar_codec::read(Some(s)).is_some()),
            ("a sound", |s| wav::read(&raw(s), 4_000_000).is_some()),
        ],
        _ => &[],
    }
}

/// Words no lane keeps, made here: by the app's own writers where it has them.
fn own(door: &str) -> Vec<String> {
    let said = |all: &[&str]| all.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    match door {
        "web: Yugipedia" => said(&[
            r#"{"batchcomplete":"","query":{"searchinfo":{"totalhits":2},"search":[{"ns":0,"title":"Lantern Warden","pageid":7,"snippet":"a <span class=\"searchmatch\">Lantern</span> &amp; more"},{"ns":0,"title":"Ash of Lanterns","snippet":""}]}}"#,
            r#"{"parse":{"title":"Card Rulings:Lantern Warden","pageid":7,"wikitext":{"*":"== TCG ==\n* It is [[Normal Summon|summoned]].{{ref|a}}\n''Then'' it is sent.\n=== Mentions ===\n# One"}}}"#,
            r#"{"parse":{"title":"Card Rulings:Lantern Warden","sections":[{"toclevel":1,"level":"2","line":"TCG Rulings","number":"1","index":"1"},{"line":"Notes","index":"T-2"}]}}"#,
            r#"{"error":{"code":"missingtitle","info":"The page you specified doesn't exist."}}"#,
        ]),
        "course: captions" => said(&[
            "WEBVTT\n\n1\n00:00:01.000 --> 00:00:02.500 align:start\n<v Host>Lantern Warden &amp; Keeper</v>\n\n00:03.250 --> 00:04.000\nopens the hand\nat once\n",
            "1\r\n00:00:01,000 --> 00:00:02,000\r\nFirst.\r\n\r\n2\r\n01:00:03,120 --> 01:00:04,000\r\nSecond.\r\n",
        ]),
        // None of them is taken from outside, and none a letter away.
        "sync: where a file goes" => {
            ["secrets/credentials.json", "Secrets /credentials.json", "operator/log.jsonl", "ai/USER.md"]
                .map(String::from)
                .to_vec()
        }
        "phone: a pairing" => {
            let print = "ab".repeat(32);
            let (secret, bytes) = ([7_u8; 64], remote_pairing::SECRET_BYTES);
            vec![
                remote_pairing::qr("192.0.2.7", 47_113, &secret[..bytes], &print),
                r#"{"name":"A phone","proof":"QUJD","approvalKey":"REVG"}"#.into(),
            ]
        }
        "phone: the feed and the mail" => said(&[
            r#"{"payload":"{\"at\":1}","cert":"QUJD","sig":"REVG"}"#,
            r#"[{"seq":1,"at":1700000000000,"done":true,"said":"Stopped."},{"seq":2,"at":1700000000001,"done":false,"said":"It was over."}]"#,
        ]),
        "table: a message" => {
            let brought = r#"{"name":"One","deck":"Lanterns","main":[900000001,900000002],"extra":[900000008],"side":[900000007]}"#;
            let score = r#"{"bestOf":3,"wins":[1,0],"games":1}"#;
            vec![format!(
                r#"{{"duel":"n1700000000000","port":47113,"secret":4242,"token":"t0k3n","windows":"full","game":2,"host":{brought},"guest":{brought},"plays":true,"before":{score}}}"#
            )]
        }
        "table: a code" => {
            let table = |host: &str, port| pair_code::Table { host: host.into(), port, secret: 4_242 };
            let codes = [table("192.0.2.7", 47_113), table("255.255.255.255", 65_535), table("0.0.0.1", 1)];
            codes.iter().filter_map(pair_code::encode).flat_map(|c| [pair_code::qr(&c), c.to_lowercase(), c]).collect()
        }
        "provider: OpenAI's kind" => said(&[
            "data: {\"id\":\"1\",\"model\":\"made-up\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"<think>Hm\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"</think>Yes\",\"reasoning_content\":\"so\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"calculate\",\"arguments\":\"{\\\"a\\\":\"}}]}}]}\n\ndata: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"1}\"}}]},\"finish_reason\":\"tool_calls\"}],\"usage\":{\"prompt_tokens\":9,\"completion_tokens\":3,\"prompt_tokens_details\":{\"cached_tokens\":4}}}\n\ndata: [DONE]\n",
            r#"{"object":"list","data":[{"id":"models/one"},{"name":"two"},"three"]}"#,
            r#"[{"error":{"code":429,"message":"Too many","status":"RESOURCE_EXHAUSTED","details":[{"retryDelay":"7s"}]}}]"#,
        ]),
        "file: a formula" => {
            said(&["P = \\frac{\\binom{37}{5}}{\\binom{40}{5}} + x^{2}_{i}", "1 - \\frac{1}{2} \\times 3"])
        }
        "file: a talk" => {
            vec![
                r#"{"id":"t1","presentationId":"p1","name":"One","startedAt":1700000000000,"durationMs":9000,"fps":30,"camera":"camera.mkv","events":[{"at":0,"kind":"slide","slide":1,"step":2},{"at":400,"kind":"mic-off"},{"at":500,"kind":"point","x":0.5,"y":1.0}]}"#.into(),
                "{}".into(),
            ]
        }
        "file: a code's parts" => {
            let deck = ydk_codec::parse(
                "#created by a test\n#main\n900000001\n900000001\n900000002\n#extra\n900000008\n!side\n900000007\n",
            );
            let written = |limits| deck_qr::write("Lanterns", &deck.document, &[900_000_001], &Miniz, limits);
            let codes =
                [None, Some((24, 40, 40))].map(|limits| written(limits).expect("a code").expect("it fits").parts);
            let [whole, parts] = codes;
            whole.into_iter().chain([parts.join("\n")]).chain(parts).collect()
        }
        "file: a seminar and a sound" => {
            let mut head = b"RIFF\x24\x08\0\0WAVELIST\x04\0\0\0INFOfmt \x10\0\0\0\x01\0\x01\0\x80\x3e\0\0\0\x7d\0\0\x02\0\x10\0data\0\x08\0\0".to_vec();
            head.resize(120, 0);
            vec![head.into_iter().map(char::from).collect()]
        }
        _ => Vec::new(),
    }
}

/// The bytes that stand for words of one byte each, for what is no text.
fn raw(s: &str) -> Vec<u8> {
    s.chars().map(|c| u8::try_from(u32::from(c) & 0xff).unwrap_or(0)).collect()
}

/// How many things an answer of Anthropic's says, a line at a time.
fn anthropic(s: &str) -> usize {
    let mut stream = anthropic_stream::AnthropicStream::new("claude-made-up", false);
    let said = s.lines().chain([s]).map(|line| stream.line(line).map_or(0, |all| all.len())).sum::<usize>();
    said + usize::from(black_box(stream.finish(1)).len() > 1_000_000)
}

/// The same of what Claude Code prints, whose numbers the app reckons with as it reads.
fn claudes(s: &str) -> usize {
    let mut stream = claude::ClaudeStream::default();
    let said = s.lines().chain([s]).map(|line| stream.line(line).len()).sum::<usize>();
    let _ = black_box((stream.finished(), stream.used(), stream.steps(), stream.turnings(), stream.calls()));
    said
}

/// The same of Codex's.
fn codexs(s: &str) -> usize {
    let mut stream = codex::CodexStream::default();
    let said = s.lines().chain([s]).map(|line| stream.line(line).len()).sum::<usize>();
    let _ = black_box((stream.finished(), stream.steps(), stream.rounds()));
    said
}

/// The same of one of `OpenAI`'s kind.
fn open_ai(s: &str) -> usize {
    let mut stream = open_ai_chat::OpenAiStream::new(Box::new(|| "c1".to_string()), "");
    s.lines().chain([s]).map(|line| stream.line(line).map_or(0, |all| all.len())).sum()
}

#[allow(clippy::too_many_lines)] // One a door.
fn doors() -> Vec<Door> {
    vec![
        // What a page says, and where it would send the app.
        Door("web: a page's words", &["html-text", "web-text", "course-study"], |s| {
            let text = html_text::text(s, 5_000);
            assert!(neue_core::kotlin::length(&text) <= 5_100, "longer than was asked for: {}", text.len());
            let _ = black_box((html_text::title(s), html_text::decode(s)));
        }),
        Door("web: what a search found", &["web-search"], |s| {
            assert!(search_results::duck_duck_go(s, 8).len() <= 8);
            let _ =
                black_box((search_results::blocked(s), search_results::resolve(s), search_results::percent_decode(s)));
        }),
        Door("web: where it may go", &["web-guard", "web-hops"], |s| {
            may_go(s);
            for at in ["https://example.com/a/b?c", "https://example.com"] {
                may_go(&url_guard::resolved(at, s));
                if let Some(next) = redirect::next(at, s) {
                    may_go(&next);
                }
            }
        }),
        Door("web: put in its envelope", &["web-text", "ai-text", "web-search"], enveloped),
        Door("web: Yugipedia", &["ai-rules", "banlists", "cards"], |s| {
            let _ = black_box((yugipedia::search_hits(s), yugipedia::is_error(s), yugipedia::wikitext_of(s)));
            let _ = black_box((yugipedia::has_sections(s), yugipedia::section_index(s, &["Rulings".into()])));
            let _ = black_box((wikitext::plain(s), wikitext::sections(s), region_check::decode(s)));
        }),
        Door("web: banlists", &["banlists", "banlist-plan"], |s| {
            let _ = black_box((banlists::parse("Forbidden & Limited List (TCG)", s, None), banlists::from_title(s)));
            let _ = black_box(banlist_store::decode(s));
        }),
        Door("web: Konami's rulings", &["ai-rules"], |s| {
            let _ = black_box((ygo_org::index(s), ygo_org::card(s)));
        }),
        Door("web: tournament lists", &["field-lists", "field-store"], |s| {
            let _ = black_box((tournament_decks::parse(s, 1), tournament_decks::event_date(Some(s))));
            let _ = black_box((tournament_decks::event_day(Some(s)), tournament_decks::days_ago(Some(s))));
            let _ = black_box((tournament_decks::placement_weight(s), field_store::decode(s)));
        }),
        Door("web: a player's page", &["player-pages"], |s| {
            let _ = black_box((
                player_pages::career(s),
                player_pages::search(s),
                player_pages::read_deck(s, "", 1).is_ok(),
            ));
            let _ = black_box((player_pages::fold(s), player_pages::absolute(s)));
        }),
        Door("web: the card pool", &["cards", "card-sets"], |s| {
            let _ = black_box((card_dto::decode(s).is_ok(), card_set_release::decode(s).is_ok()));
        }),
        Door("web: a release's notes", &["release-track", "ai-text"], |s| {
            let _ = black_box(notes_text::lines(s));
        }),
        // A course, its videos and its replays.
        Door("course: captions", &["course-study", "course-kept"], |s| {
            let _ = black_box(transcript::parse(s).is_ok());
        }),
        Door("course: a replay", &["course-replays", "replay-convert"], |s| {
            let _ = black_box((db_replay::normal(s), db_replay::parse(s), replay_library::read_index(Some(s))));
        }),
        Door("course: what is kept", &["course-kept", "course-study"], |s| {
            let _ = black_box((course::read(Some(s)), page_snapshot::read(Some(s))));
        }),
        // Another device, by a folder or a server.
        Door("sync: a manifest", &["sync-engine", "sync-plan", "sync-files"], |s| {
            let _ = black_box((sync::decode::<Manifest>(s).is_ok(), sync::decode::<SyncState>(s).is_ok()));
        }),
        Door("sync: where a file goes", &["backup-paths", "sync-files", "sync-items"], placed),
        Door("sync: a deck", &["sync-items", "sync-files"], |s| {
            let _ = black_box(synced_deck::read(s.as_bytes()));
        }),
        Door("sync: a server's answer", &["sync-cloud"], |s| {
            assert!(web_dav_store::wait_ms(Some(s)).is_none_or(|ms| ms >= 0), "a wait before now");
            let _ = black_box((http::url_decode(s, true), http::path_part(s), http::url_parameter(s)));
        }),
        Door("sync: two of one file", &["sync-merges", "sync-guide-merge"], merged),
        // A phone.
        Door("phone: a message", &["remote-messages", "remote-door"], |s| {
            let _ = black_box((remote_messages::decode(s), remote_devices::read(Some(s))));
        }),
        Door("phone: the feed and the mail", &["remote-feed", "remote-mail"], |s| {
            let _ = black_box((remote_feed::decode(s), remote_mail::read_sealed(Some(s)), remote_mail::read(Some(s))));
            let _ = black_box((remote_mail::read_replies(Some(s)), remote_mail::read_seen(Some(s))));
        }),
        Door("phone: a pairing", &["remote-door", "remote-messages"], |s| {
            let _ = black_box((remote_pairing::read(s), remote_pairing::request(s)));
        }),
        // A friend at a table.
        Door("table: a message", &["duel-wire", "duel-host"], |s| {
            let _ = black_box((duel_wire::decode(s), net_match::read_table(s), net_match::plain(s)));
        }),
        Door("table: a code", &["duel-wire", "duel-host"], |s| {
            let _ = black_box((pair_code::decode(s), pair_code::from_qr(s)));
        }),
        Door("lounge: a message", &["lounge-wire"], |s| {
            let _ = black_box(lounge_wire::decode(s));
        }),
        Door("lounge: a name, a deck, an address", &["lounge-rules", "lounge-gate", "ydk", "ydke"], |s| {
            if let Some(nick) = lounge_rules::nick(s) {
                assert!(!nick.chars().any(char::is_control) && nick.encode_utf16().count() <= 20, "a name of {nick:?}");
            }
            let _ = black_box((lounge_words::plain(s), lounge_decks::read(s), lounge_gate::parse(s)));
        }),
        // A provider's answer, a line at a time.
        Door("provider: Anthropic's", &["anthropic-stream"], |s| {
            let _ = black_box((anthropic(s), anthropic_stream::models(s).is_ok(), anthropic_stream::refused(400, s)));
        }),
        Door("provider: OpenAI's kind", &["ai-wire", "ai-providers"], |s| {
            let _ = black_box((open_ai(s), open_ai_chat::model_ids(s), open_ai_chat::error_message(500, s)));
        }),
        Door("provider: a plan's app", &["ai-cli"], |s| {
            let _ = black_box((claudes(s), codexs(s), claude::logged_in(s), codex::logged_in(0, s)));
            let _ = black_box((claude::looks_like_auth(s), cli::lost_session(Some(s)), cli::CliWeb::by_itself(s)));
        }),
        // What a model writes for the app to work out.
        Door("tool: a sum", &["ai-calc"], |s| {
            if let Ok(value) = calc::eval(s) {
                assert!(value.is_finite(), "{value} of {s}");
                let _ = black_box(calc::format(value));
            }
        }),
        // A file, a picture's code and the clipboard.
        Door("file: a deck", &["deck-versions", "ydk", "ydke", "deck-file", "deck-text"], |s| {
            let read = ydk_codec::parse(&deck_file::text(s.as_bytes()));
            let _ = black_box((deck_file::refusal("a.ydk", &read), deck_versions::decode(s)));
            let _ = black_box((deck_exports::ydke_decode(s), deck_exports::read_codes(s, &Miniz)));
        }),
        Door("file: a code's parts", &["deck-qr", "base45"], |s| {
            let mut parts = DeckQrParts::default();
            for line in s.lines().chain([s, s]) {
                let _ = black_box(parts.offer(line));
            }
            let _ = black_box((deck_qr::read(s, &Miniz), base45::decode(s), deck_exports::unbase64(s)));
        }),
        Door("file: a web", &["deck-web", "webs"], |s| {
            let _ = black_box(web_codec::read(s));
        }),
        Door("file: a guide", &["guide-book", "guide-writer", "guide-home"], |s| {
            let _ = black_box((guide_book::read(Some(s)), guide_home::parse(s), chapter_past::read(Some(s))));
        }),
        Door("file: a guide's marks", &["guide-review", "guide-suggestions"], |s| {
            let _ = black_box((book_notes::read(Some(s)), book_suggestions::read(Some(s))));
        }),
        Door("file: a formula", &["guide-flow", "guide-writer"], |s| {
            let _ = black_box((book_math::parse(s).is_ok(), book_math::plain(s)));
        }),
        Door("file: a talk", &["present-codec", "present-edits"], |s| {
            let _ = black_box((present_codec::decode(Some(s)), take::decode(Some(s))));
        }),
        Door("file: a seminar and a sound", &["seminars", "take-media"], |s| {
            let _ = black_box((seminar_codec::read(Some(s)), wav::read(&raw(s), 4_000_000)));
        }),
        // What a run that ended badly left behind, and what the system wrote of it.
        Door("kept: a crash", &["crash-journal", "crash-status"], |s| {
            let _ =
                black_box((crash_journal::decode(s), crash_journal::last_run(s), release_notes_book::decode(Some(s))));
            let _ = black_box((crash_fingerprint::of_trace(s).is_ok(), crash_fingerprint::of_native(s)));
        }),
        // What the log and a diagnostics file hold of all this, and where a name is made of it.
        Door("kept: a line and a name", &["key-scrub", "file-names", "web-text", "ai-text"], |s| {
            let ends = ['\n', '\r', '\u{2028}', '\u{2029}'];
            assert!(!one_line::of(s, 80, false).contains(ends), "two lines of one");
            assert!(!one_line::quoted(s, 80).contains(ends), "two lines of one");
            assert!(!one_line::joined(s).contains(ends), "two lines of one");
            let name = file_names::safe(s);
            assert!(!name.contains(['/', '\\', '\0', '\n']) && name != ".." && name != ".", "a file called {name:?}");
            let _ = black_box((
                key_scrub::scrub(s),
                key_scrub::line(s, 200),
                path_scrub::addresses(s),
                path_scrub::forms(s),
            ));
        }),
    ]
}

/// An address that may be read is of a public host, however it is spelt.
fn may_go(url: &str) {
    if url_guard::refusal(url).is_some() {
        return;
    }
    let u = neue_core::kotlin::trim(url);
    // A letter that is an s in capitals alone is taken here as Kotlin takes it, and what asks for a page reads no address in it.
    if u.starts_with("http\u{17f}://") || u.starts_with("HTTP\u{17f}://") {
        return;
    }
    assert!(u.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://")), "not https: {u:?}");
    let host = u[8..].split(['/', '?', '#']).next().unwrap_or_default();
    assert!(
        !host.contains(['@', '\\'])
            && !host.chars().any(|c| c.is_control() || neue_core::kotlin::is_whitespace_char(c)),
        "{u:?}"
    );
    let host =
        host.rsplit_once(':').filter(|(_, port)| port.bytes().all(|b| b.is_ascii_digit())).map_or(host, |(h, _)| h);
    let bare = host.trim_end_matches('.').to_lowercase();
    let own = [".local", ".localhost", ".internal", ".lan", ".home.arpa"];
    assert!(
        bare != "localhost" && !own.iter().any(|end| bare.ends_with(end)) && !bare.is_empty(),
        "this network's own: {u:?}"
    );
    // As the system itself would read it, should it be an address and no name.
    if let Ok(v4) = bare.parse::<std::net::Ipv4Addr>() {
        assert!(!(v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified()), "{u:?}");
    }
    if let Ok(v6) = bare.trim_matches(['[', ']']).parse::<std::net::Ipv6Addr>() {
        assert!(!(v6.is_loopback() || v6.is_unspecified() || (v6.segments()[0] & 0xfe00) == 0xfc00), "{u:?}");
    }
}

/// What came from outside stays inside its envelope: nothing in it ends that, or begins another.
fn enveloped(s: &str) {
    let plain = untrusted::wrap("example.com", "words");
    let whole = untrusted::wrap(s, s);
    let marks = |of: &str| {
        of.lines().filter(|line| neue_core::kotlin::trim(line).starts_with('<') && line.contains("untrusted")).count()
    };
    assert_eq!(marks(&whole), marks(&plain), "another envelope inside one");
}

/// A name that another device or a backup gives a file leads nowhere but into the app's own folder.
fn placed(s: &str) {
    if let Some(at) = paths::safe(s) {
        let out = at.starts_with('/') || at.contains(['\\', '\0', ':']) || at.split('/').any(|p| p == ".." || p == ".");
        assert!(!out && !at.is_empty(), "it leads out: {at:?}");
        // A device's own, by name here too, so that one left out of the app's own list is missed.
        let folder = at.split('/').next().unwrap_or_default().to_lowercase();
        let own = ["secrets", "cli-run", "operator", "crashes", "updates", "site"];
        assert!(!own.contains(&folder.trim_end_matches(' ')), "a folder of the device's own: {at:?}");
    }
    let _ =
        black_box((paths::route(s), paths::of_a_table(s), sync::rule(s), data_tree::visible(s), data_tree::rel_of(s)));
}

/// Two devices' versions of one file, and what both had before, whichever of the three is spoilt.
fn merged(s: &str) {
    use ConflictRule as R;
    let (a, b) = s.split_at(s.floor_char_boundary(s.len() / 2));
    for (base, mine, theirs) in [(None, s, s), (Some(s), s, "{}"), (Some("{}"), "{}", s), (Some(a), s, b)] {
        let _ =
            black_box((sync_merges::brain_marks(base, mine, theirs), sync_merges::brain_archive(base, mine, theirs)));
        let _ = black_box((sync_merges::feedback(mine, theirs), sync_merges::questions(mine, theirs)));
        let _ =
            black_box((sync_merges::goals(mine, theirs).is_ok(), sync_merges::predictions(base, mine, theirs).is_ok()));
        let _ = black_box((sync_merges::playbook(base, mine, theirs), sync_merges::ledger(base, mine, theirs)));
        let _ = black_box((sync_merges::shootout(base, mine, theirs), sync_merges::entries(base, mine, theirs, true)));
        let _ =
            black_box((sync_merges::reports(mine, theirs).is_ok(), sync_merges::schedules(base, mine, theirs).is_ok()));
        let bytes = base.map(str::as_bytes);
        let _ = black_box(sync_merges::suggestions(bytes, mine.as_bytes(), theirs.as_bytes()).is_ok());
    }
    let rules =
        [R::Playbook, R::Ledger, R::Suggestions, R::Questions, R::Goals, R::GuideBook, R::GuideNotes, R::Shootout];
    for rule in rules.into_iter().chain([
        R::BrainMarks,
        R::BrainArchive,
        R::Schedules,
        R::Predictions,
        R::Rules,
        R::Remembered,
        R::ReadFrom,
    ]) {
        let _ = black_box(sync_merges::reads("ai/x.json", rule, s.as_bytes()));
    }
    if let Ok(Element::Object(all)) = json::parse(s) {
        let none = json::Object::default();
        let _ = black_box(json_merge::three_way(Some(&none), &all, &all, true, 0));
        let _ = black_box(json_merge::three_way(None, &all, &none, false, 0));
    }
}

/// The words for `door`, each once: whatever is a text in the kept answers of its lanes, asked or answered, and its own.
fn words(door: &Door) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for lane in door.1 {
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../../fixtures/parity/{lane}.json"));
        let text = std::fs::read_to_string(&file).unwrap_or_else(|why| panic!("{}: {why}", file.display()));
        texts(&json::parse(&text).expect("a kept answer"), &mut out);
    }
    out.retain(|s| (2..=20_000).contains(&s.len()));
    out.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    out.dedup();
    let own = own(door.0);
    let mut kept = Vec::new();
    for (what, open) in opens(door.0) {
        let mut taken: Vec<&String> = own.iter().chain(&out).filter(|s| open(s)).collect();
        assert!(!taken.is_empty(), "{}: no words here are {what}", door.0);
        // Some of every length: a lane may hold thousands of them.
        let step = taken.len().div_ceil(80);
        taken = taken.into_iter().step_by(step).collect();
        kept.extend(taken.into_iter().cloned());
    }
    let step = out.len().div_ceil(160).max(1);
    kept.extend(own.into_iter().chain(out.into_iter().step_by(step)));
    let mut met = std::collections::HashSet::new();
    kept.retain(|s| met.insert(s.clone()));
    assert!(!kept.is_empty(), "{}: no words", door.0);
    kept
}

fn texts(of: &Element, out: &mut Vec<String>) {
    match of {
        Element::Object(all) => {
            out.push(json::to_text(of));
            all.entries().for_each(|(_, one)| texts(one, out));
        }
        Element::Array(all) => all.iter().for_each(|one| texts(one, out)),
        _ => out.extend(of.content().map(str::to_string)),
    }
}

/// What stands badly in words: what ends or begins something, numbers past every kind, halves of letters, and what no eye sees.
const ODD: &[&str] = &[
    "\"",
    "\\",
    "{",
    "}",
    "[",
    "]",
    ",",
    ":",
    "null",
    "true",
    "-1",
    "0",
    "1e999",
    "-1e-999",
    "NaN",
    "2147483648",
    "-2147483649",
    "9223372036854775808",
    "-9223372036854775808",
    "99999999999999999999999999",
    "0.1",
    "\\ud800",
    "\\udc00\\ud800",
    "\\u0000",
    "\u{0}",
    "\u{7f}",
    "\u{85}",
    "\u{a0}",
    "\u{200b}",
    "\u{202e}",
    "\u{2028}",
    "\u{feff}",
    "\u{fffd}",
    "\u{1f600}",
    "\u{130}",
    "\u{df}",
    "e\u{301}",
    "\n",
    "\r\n",
    "\t",
    " ",
    "..",
    "../",
    "/",
    "\\\\",
    "C:",
    "~",
    "%2e%2e%2f",
    "%00",
    "%",
    "&#0;",
    "&#x110000;",
    "&amp;",
    "&",
    "<",
    ">",
    "</",
    "<!--",
    "-->",
    "<script>",
    "<![CDATA[",
    "=",
    "==",
    "'''",
    "[[",
    "]]",
    "{{",
    "}}",
    "|",
    "#",
    "@",
    "?",
    ";",
    "data: ",
    "data: [DONE]",
    "event: ",
    "ydke://",
    "NMT1:",
    "NMT1P:1/2/ab:",
    "https://",
    "https://127.1/",
    "0x7f.1",
    "[::1]",
    "WEBVTT\n\n",
    "00:00:01.000 --> ",
    "99:99:99,999",
    "#main",
    "#extra",
    "!side",
    "#ydkx-extended",
    "$",
    "\\frac{",
    "^",
    "_",
];

/// `s` spoilt once.
fn spoilt(s: &str, all: &[String], dice: &mut Random) -> String {
    let below = |dice: &mut Random, n: usize| {
        usize::try_from(dice.next_int_until(i32::try_from(n.max(1)).unwrap_or(i32::MAX))).unwrap_or(0)
    };
    let (from, more) = (below(dice, s.len() + 1), below(dice, 40));
    let from = s.floor_char_boundary(from);
    let to = s.ceil_char_boundary((from + more).min(s.len()));
    let (before, cut, after) = (&s[..from], &s[from..to], &s[to..]);
    let odd = ODD[below(dice, ODD.len())];
    match below(dice, 12) {
        0 => format!("{before}{after}"),
        1 | 2 => format!("{before}{odd}{after}"),
        3 | 4 => format!("{before}{odd}{cut}{after}"),
        5 => before.to_string(),
        6 => format!("{cut}{after}"),
        7 => format!("{before}{}{after}", cut.repeat(2 + below(dice, 30))),
        8 => format!("{before}{}{after}", odd.repeat(1 + below(dice, 4_000))),
        9 => {
            let other = &all[below(dice, all.len())];
            let at = other.floor_char_boundary(below(dice, other.len() + 1));
            format!("{before}{}", &other[at..])
        }
        10 => {
            // A number made another one.
            let digit = s[from..].find(|c: char| c.is_ascii_digit()).map(|i| from + i);
            let Some(at) = digit else { return format!("{before}{odd}{after}") };
            let end = s[at..].find(|c: char| !c.is_ascii_digit()).map_or(s.len(), |i| at + i);
            format!(
                "{}{}{}",
                &s[..at],
                ["-1", "0", "2147483647", "4294967296", "1e400", "\"\""][below(dice, 6)],
                &s[end..]
            )
        }
        _ => {
            // Deeper than anybody wrote it.
            let (open, close) =
                [("[", "]"), ("{\"a\":", "}"), ("<b>", "</b>"), ("{{", "}}"), ("\\frac{", "}")][below(dice, 5)];
            let deep = [3, 60, 3_000, 20_000][below(dice, 4)];
            format!("{before}{}{cut}{}{after}", open.repeat(deep), close.repeat(deep))
        }
    }
}

/// `door` for as long as `lasts` and at least `least` times; how often, and what fell.
fn knocked(door: &Door, seed: i64, lasts: Duration, least: usize) -> Result<(usize, Duration), String> {
    let all = words(door);
    let mut dice = Random::new(seed);
    let (began, mut times, mut slowest) = (Instant::now(), 0, Duration::ZERO);
    let mut tries = |s: &str| {
        let at = Instant::now();
        let fell = catch_unwind(AssertUnwindSafe(|| door.2(s)));
        let mut took = at.elapsed();
        // One measure says as much of the computer as of the reader: what is slow is slow every time.
        for _ in 0..4 {
            if fell.is_err() || took <= SLOWEST {
                break;
            }
            let at = Instant::now();
            door.2(s);
            took = took.min(at.elapsed());
        }
        slowest = slowest.max(took);
        let shown = || format!("{} bytes: {:?}", s.len(), s.chars().take(1_500).collect::<String>());
        if let Err(why) = fell {
            let why =
                why.downcast_ref::<String>().cloned().or_else(|| why.downcast_ref::<&str>().map(|s| (*s).to_string()));
            return Err(format!("{}: {}\n  {}", door.0, why.unwrap_or_default(), shown()));
        }
        if took > SLOWEST { Err(format!("{}: {took:?}\n  {}", door.0, shown())) } else { Ok(()) }
    };
    // A short run is over the first of them, which the door's readers take.
    let unspoilt = if lasts.is_zero() { all.len().min(least) } else { all.len() };
    for s in &all[..unspoilt] {
        tries(s)?;
        times += 1;
    }
    while times < unspoilt + least || began.elapsed() < lasts {
        let mut s =
            all[usize::try_from(dice.next_int_until(i32::try_from(all.len()).unwrap_or(1))).unwrap_or(0)].clone();
        for _ in 0..=dice.next_int_until(5) {
            s = spoilt(&s, &all, &mut dice);
            s.truncate(s.floor_char_boundary(LONG));
        }
        tries(&s)?;
        times += 1;
    }
    Ok((times, slowest))
}

/// Every door, each on a thread with the room the app gives one; what fell of all of them, told together.
fn all_of_them(seed: i64, lasts: Duration, least: usize) {
    let one = std::env::var("NEUE_DOOR").unwrap_or_default();
    let mut wrong = Vec::new();
    for door in doors().into_iter().filter(|door| door.0.contains(&one)) {
        // Told before: words that need more room than there is end the program here.
        println!("{} ...", door.0);
        let run = std::thread::Builder::new().stack_size(STACK).spawn(move || knocked(&door, seed, lasts, least));
        match run.expect("a thread").join().expect("it says what fell") {
            Ok((times, slowest)) => println!("    {times} times, the slowest {slowest:?}"),
            Err(why) => wrong.push(why),
        }
    }
    assert!(wrong.is_empty(), "{} fell:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn damaged_words_bring_no_door_down() {
    all_of_them(20_261_231, Duration::ZERO, 60);
}

#[test]
#[ignore = "long: NEUE_DOORS=<seconds for each door>, in --release"]
fn damaged_words_for_as_long_as_is_asked() {
    let seconds = std::env::var("NEUE_DOORS").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed = std::env::var("NEUE_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    all_of_them(seed, Duration::from_secs(seconds), 0);
}
