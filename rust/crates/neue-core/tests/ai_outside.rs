//! `:core`'s tests of what Ai reaches past the app, transcribed: `UrlGuardTest` (but for following a redirect, which opens a
//! connection), `ReplyCacheTest`, `SpendTest`, `VisionTest`'s pictures and names, `VideoTest`, `AdvisorTest`,
//! `LatestWritesTest`, `FieldArchiveTest` and `FieldProfileTest`'s shares and trend. A real card's or person's name in Kotlin's
//! test is a made-up one here; the model names are those of Kotlin's own tables (`Advisor`, `Prices`, `Vision`).
#![allow(clippy::float_cmp)] // Kotlin's tests ask for the same number.

use neue_core::ai::advisor::{self, Iteration};
use neue_core::ai::chat::Usage;
use neue_core::ai::latest_writes::LatestWrites;
use neue_core::ai::meta::field_shares;
use neue_core::ai::meta::field_store::{self, FieldSnapshot, Key};
use neue_core::ai::providers::prices;
use neue_core::ai::trace::run_trace::{self, RunTrace};
use neue_core::ai::usage::spend::{self, Window};
use neue_core::ai::video::{gemini_video, you_tube};
use neue_core::ai::vision::read_cards::{self, Read};
use neue_core::ai::vision::sight::{self, Sight};
use neue_core::ai::vision::{name_match, picture_fit};
use neue_core::ai::web::{reply_cache, url_guard};
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::remote::tournament_decks::{DeckFormat, TournamentDeck};
use neue_core::search::card_index::CardIndex;

fn refused(url: &str) -> String {
    url_guard::refusal(url).unwrap_or_else(|| panic!("should be refused: {url}"))
}

fn allowed(url: &str) {
    assert_eq!(url_guard::refusal(url), None, "should be allowed: {url}");
}

#[test]
fn public_https_pages_are_read() {
    for url in [
        "https://yugipedia.com/wiki/Pond_Newt_%26_Friends",
        "https://ygoprodeck.com/deck/12345?x=1#top",
        "  https://www.example.com  ",
        "HTTPS://Example.COM/Path",
        "https://example.com:8443/",
        "https://xn--n3h.example/",
        "https://8.8.8.8/",
        "https://1.1.1.1:443/dns",
        "https://172.32.0.1/",
        "https://100.128.0.1/",
        "https://[2606:4700:4700::1111]/",
        "https://[::ffff:8.8.8.8]/",
        "https://example.com/redirect?to=http://127.0.0.1",
        "https://example.com#@127.0.0.1",
    ] {
        allowed(url);
    }
}

#[test]
fn only_https() {
    let all = ["http://example.com", "ftp://example.com", "file:///x", "example.com", "", "javascript:alert(1)"];
    for url in all.into_iter().chain(["https:/example.com"]) {
        refused(url);
    }
    assert!(refused("http://example.com").starts_with("Only https pages"));
}

#[test]
fn local_names_and_private_addresses_are_refused() {
    for host in [
        "localhost",
        "LOCALHOST:8080",
        "localhost.",
        "app.localhost",
        "printer.local",
        "nas.lan",
        "db.internal",
        "router.home.arpa",
        "box.localdomain",
        "0.0.0.0",
        "0.1.2.3",
        "10.0.0.1",
        "10.255.255.255",
        "100.64.0.1",
        "100.127.255.255",
        "127.0.0.1",
        "127.1.2.3",
        "169.254.169.254",
        "172.16.0.1",
        "172.31.255.255",
        "192.168.0.1",
        "192.168.255.255",
        "192.0.0.8",
        "198.18.0.1",
        "224.0.0.1",
        "239.255.255.250",
        "240.0.0.1",
        "255.255.255.255",
        "127.0.0.1:443",
        "127.0.0.1.",
    ] {
        refused(&format!("https://{host}/"));
    }
}

#[test]
fn ipv4_in_every_resolver_spelling_is_read() {
    for host in ["2130706433", "0x7f000001", "0x7f.1", "0177.0.0.1", "127.1", "127.0.1"] {
        assert_eq!(url_guard::ipv4(host), Some(0x7F00_0001), "{host}");
    }
    assert_eq!(url_guard::ipv4("012.0.0.01"), Some(0x0A00_0001));
    assert_eq!(url_guard::ipv4("0xc0.0xa8.0.1"), Some(0xC0A8_0001));
    for host in ["256.0.0.1", "1.2.3.4.5", "08.0.0.1", "4294967296", "example.com"] {
        assert_eq!(url_guard::ipv4(host), None, "{host}");
    }
    for host in ["2130706433", "0x7f.1", "0X7F.0.0.1", "3232235777", "0xA9FEA9FE", "017700000001"] {
        refused(&format!("https://{host}/"));
    }
    // A host that ends in a number is an address to a resolver; one that does not read as one is refused.
    for host in ["1.2.3.256", "example.123", "99999999999999"] {
        refused(&format!("https://{host}/"));
    }
    // Public by one reading and not by another, or public in a spelling not everyone reads.
    for host in
        ["134744072", "010.8.8.8", "0127.0.0.1", "8.8.8.08", "8.8.8.8.", "8.8.2056", "0x8.8.8.8", "[::ffff:8.8.8.08]"]
    {
        refused(&format!("https://{host}/"));
    }
    for host in ["xn--1-", "127.0.0.xn--1-", "xn--2130706433-", "xn--localhost-", "a.xn--x-.example", "xn--.example"] {
        refused(&format!("https://{host}/"));
    }
    for host in ["192.0.0.200", "203.0.113.200", "192.88.99.200", "192.168.200.1"] {
        refused(&format!("https://{host}/"));
    }
    allowed("https://8.8.8.8/");
}

#[test]
fn where_a_name_leads_is_judged_too() {
    for own in [&[127, 0, 0, 1][..], &[192, 168, 0, 1], &[169, 254, 169, 254], &[], &[0; 16]] {
        assert!(url_guard::address_refused(own), "{own:?}");
    }
    // The second: a program that carries every name itself answers with one of these.
    for public in [[8, 8, 8, 8], [198, 18, 0, 1]] {
        assert!(!url_guard::address_refused(&public), "{public:?}");
    }
}

#[test]
fn private_ipv6_is_refused_and_read_into_groups() {
    for host in [
        "[::1]",
        "[0:0:0:0:0:0:0:1]",
        "[::]",
        "[fc00::1]",
        "[fd12:3456::1]",
        "[fe80::1]",
        "[FE80::abcd]",
        "[febf::1]",
        "[fec0::1]",
        "[ff02::1]",
        "[::ffff:127.0.0.1]",
        "[::ffff:7f00:1]",
        "[::FFFF:10.0.0.1]",
        "[::ffff:169.254.169.254]",
        "[::127.0.0.1]",
        "[64:ff9b::192.168.0.1]",
        "[2002:c0a8:0001::]",
        "[64:ff9b:1::a00:1]",
        "[2001:0:808:808::1]",
        "[2001:db8::1]",
        "[3fff::1]",
        "[100::1]",
        "[5f00::1]",
        "[2606:4700::5efe:10.0.0.1]",
        "[::1]:8443",
        "[fe80::1%25eth0]",
        "[::1",
        "[not:an:address]",
        "[1:2:3:4:5:6:7:8:9]",
        "[1::2::3]",
        "[::1]junk",
    ] {
        refused(&format!("https://{host}/"));
    }
    assert_eq!(url_guard::ipv6("::1"), Some([0, 0, 0, 0, 0, 0, 0, 1]));
    assert_eq!(url_guard::ipv6("::ffff:127.0.0.1"), Some([0, 0, 0, 0, 0, 0xFFFF, 0x7F00, 1]));
    assert_eq!(url_guard::ipv6("2606:4700:4700::1111"), Some([0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111]));
    assert_eq!(url_guard::ipv6("1:2:3:4:5:6:7:8"), Some([1, 2, 3, 4, 5, 6, 7, 8]));
    for host in ["1:2:3", "12345::", "::ffff:1.2.3"] {
        assert_eq!(url_guard::ipv6(host), None, "{host}");
    }
}

#[test]
fn tricky_addresses_are_refused_in_plain_words() {
    for url in [
        "https://evil@127.0.0.1/",
        "https://user:pass@example/",
        "https://example@127.0.0.1/",
        "https://example.com\\@127.0.0.1/",
        "https://127.0.0.1\\.example.com/",
        "https://127.0.0.%31/",
        "https://\u{ff11}\u{ff12}\u{ff17}.0.0.1/",
        "https://exa mple.com/",
        "https://example.com:/",
        "https://example.com:80x/",
        "https:///127.0.0.1/",
        "https://./",
    ] {
        refused(url);
    }
    let why = refused("https://192.168.1.1/admin");
    assert!(why.contains("this computer or its own network") && why.contains("192.168.1.1"), "{why}");
}

#[test]
fn only_a_reply_the_caller_could_read_is_kept_and_only_while_young() {
    let titled = |t: &str| t.contains("\"title\"");
    let any = |_: &str| true;
    let (good, wrong) = (r#"{"parse":{"title":"x"}}"#, r#"{"cardData":{}}"#);
    let missing = r#"{"error":{"code":"missingtitle","info":"The page you specified doesn't exist."}}"#;
    assert!(reply_cache::keep(good, Some(&titled)));
    assert!(!reply_cache::keep(wrong, Some(&titled)));
    // Without a reader, any JSON that is not an API's error.
    assert!(reply_cache::keep(wrong, None));
    assert!(!reply_cache::keep(missing, None));
    assert!(!reply_cache::keep("<html>a captcha</html>", None));
    assert!(!reply_cache::keep(missing, Some(&any)));
    assert!(reply_cache::serve(good, 1_000, Some(&titled)));
    assert!(!reply_cache::serve(good, reply_cache::WEEK, Some(&titled)));
    // One an older build kept unread is asked for again.
    assert!(!reply_cache::serve(wrong, 1_000, Some(&titled)));
    assert!(reply_cache::serve(wrong, 1_000, None));
}

const NOW: i64 = 100 * spend::DAY;

fn run(provider: &str, ago: i64, cost: Option<f64>, rounds: usize) -> RunTrace {
    let round = r#"{"input":100,"output":10}"#;
    let cost = cost.map_or_else(String::new, |c| format!(r#","costUsd":{c}"#));
    let line = format!(
        r#"{{"id":"r","provider":"{provider}","model":"m","started":{},"rounds":[{}],"usage":{{"input":{},"output":{}}}{cost}}}"#,
        NOW - ago,
        vec![round; rounds].join(","),
        100 * rounds,
        10 * rounds
    );
    run_trace::read(&line).pop().expect("a run")
}

#[test]
fn an_apis_dollars_are_counted_by_day_and_week_and_what_has_no_price_is_said() {
    let traces = [
        run("anthropic", spend::HOUR, Some(0.50), 2),
        run("anthropic", 2 * spend::DAY, Some(1.25), 2),
        run("anthropic", 3 * spend::HOUR, None, 2),
        run("anthropic", 8 * spend::DAY, Some(9.0), 2),
        run("openai", spend::HOUR, Some(4.0), 2),
    ];
    let s = spend::api(&traces, NOW, "anthropic", None);
    assert_eq!((s.day.runs, s.day.dollars, s.day.unpriced), (2, 0.50, 1));
    assert_eq!((s.week.runs, s.week.dollars), (3, 1.75));
    let words = spend::words(&s.week, "this week");
    assert!(words.starts_with("\u{2248} $1.75 this week, at list prices"), "{words}");
    assert!(words.contains("1 run on a model with no price"), "{words}");
    assert_eq!(spend::words(&Window::default(), "this week"), "Nothing this week.");
}

#[test]
fn a_plans_tally_is_its_own_and_says_it_is_an_estimate() {
    assert!(spend::is_plan("claude-code") && !spend::is_plan("anthropic"));
    let traces = [
        run("claude-code", spend::HOUR, Some(0.4), 3),
        run("claude-code", 6 * spend::HOUR, Some(0.4), 5),
        run("anthropic", spend::HOUR, Some(1.0), 2),
    ];
    let p = spend::plan(&traces, NOW, "claude-code");
    assert_eq!((p.five_hours.rounds, p.week.rounds), (3, 8));
    assert!(spend::plan_words(&p).contains("an estimate, not the plan's meter"));
}

#[test]
fn a_picture_is_sent_at_the_size_a_model_reads() {
    let fits =
        |(w, h): (i32, i32)| w <= picture_fit::LONG_SIDE && h <= picture_fit::LONG_SIDE && w * h <= picture_fit::PIXELS;
    assert_eq!(picture_fit::size(800, 600), (800, 600));
    let (w, h) = picture_fit::size(4000, 3000);
    assert!(fits((w, h)) && (f64::from(w) / f64::from(h) - 4.0 / 3.0).abs() < 0.01);
    assert!(fits(picture_fit::size(1080, 2400)), "a phone screenshot");
    assert!(picture_fit::keeps_png(true, Some(400_000)));
    assert!(!picture_fit::keeps_png(true, Some(3_000_000)));
    assert!(!picture_fit::keeps_png(false, Some(10)));
    assert_eq!(picture_fit::mime("x.jpg", &[0x89, b'P', b'N', b'G']), "image/png");
    assert_eq!(picture_fit::mime("x.png", &[0xFF, 0xD8, 0xFF]), "image/jpeg");
}

#[test]
fn whether_a_model_sees_is_read_off_its_name() {
    assert_eq!(sight::of("anthropic", "claude-opus-5-5"), Sight::Yes);
    assert_eq!(sight::of("gemini", "gemini-2.5-pro"), Sight::Yes);
    assert_eq!(sight::of("openai", "gpt-5"), Sight::Yes);
    assert_eq!(sight::of("ollama", "qwen2.5-vl:7b"), Sight::Yes);
    assert_eq!(sight::of("compatible", "deepseek-chat"), Sight::No);
    assert_eq!(sight::of("ollama", "some-new-model"), Sight::Maybe);
    assert!(sight::refused("This model does not support image input"));
    assert!(!sight::refused("Rate limit reached"));
}

#[test]
fn names_read_off_a_picture_find_their_cards() {
    assert_eq!(name_match::score("Pond Newt & Quiet Friends", "POND NEWT & QUIET FRIENDS"), 1.0);
    assert!(name_match::score("Pond Newt & Quiet Fricnds", "Pond Newt & Quiet Friends") > 0.9);
    assert!(name_match::score("Infinite Reedbed", "Infinite Reedbed Stillness") > 0.6);
    assert!(name_match::score("Owl B", "Heron, the First Being") < 0.35);
    let names = ["Pond Newt & Quiet Friends", "Heron, the First Being", "Infinite Reedbed Stillness", "Marsh Owl"];
    let card = |(id, name): (i32, &str)| Card { id: CardId(id), name: name.to_string(), ..Card::default() };
    let index = CardIndex::build((900_000_001..).zip(names).map(card).collect());
    let ask = |name: &str, count, section: Option<&str>| Read {
        name: name.to_string(),
        count,
        section: section.map(str::to_string),
    };
    let lines = [
        ask("Pond Newt & Quiet Fricnds", 3, None),
        ask("Heron the First Being", 1, None),
        ask("Infinite Reedbed Stilness", 2, Some("main")),
        ask("Green Nonsense Dragon", 1, None),
    ];
    let read: Vec<_> = lines.iter().map(|l| read_cards::resolve(l, &index)).collect();
    for (r, name) in read.iter().zip(names).take(3) {
        assert_eq!(r.card.map(|c| c.name.as_str()), Some(name));
    }
    assert!(read[1].sure() && !read[3].sure());
    let said = read_cards::describe(&read);
    assert!(said.starts_with(&format!("{} of 4", read.iter().filter(|m| m.sure()).count())), "{said}");
    assert!(said.contains("[main]"), "{said}");
}

#[test]
fn every_shape_of_a_videos_address_gives_the_video() {
    for link in [
        "https://www.youtube.com/watch?v=aB-CdefgH1I",
        "https://youtube.com/watch?feature=shared&v=aB-CdefgH1I&t=42",
        "https://m.youtube.com/watch?v=aB-CdefgH1I",
        "https://youtu.be/aB-CdefgH1I?si=abc",
        "https://www.youtube.com/shorts/aB-CdefgH1I",
        "https://www.youtube.com/embed/aB-CdefgH1I",
        "https://www.youtube.com/live/aB-CdefgH1I?si=x",
        "watch this: youtu.be/aB-CdefgH1I",
    ] {
        assert_eq!(you_tube::id(link).as_deref(), Some("aB-CdefgH1I"), "{link}");
    }
    assert_eq!(you_tube::id("https://ygoprodeck.com/deck/newts-711878"), None);
    assert_eq!(you_tube::watch("aB-CdefgH1I"), "https://www.youtube.com/watch?v=aB-CdefgH1I");
    assert_eq!(
        you_tube::oembed("aB-CdefgH1I"),
        "https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3DaB-CdefgH1I"
    );
    let said = r#"{"title":"A Pond Deck Profile!","author_name":"Somebody","type":"video"}"#;
    assert_eq!(you_tube::title_of(said), Some(("A Pond Deck Profile!".to_string(), Some("Somebody".to_string()))));
    assert_eq!(you_tube::title_of("Not Found"), None);
}

#[test]
fn a_video_is_given_with_its_brief_and_what_comes_back_is_read() {
    let brief = gemini_video::brief(Some("Pond Deck Profile"), Some("the side deck"));
    assert!(brief.contains("DECKLIST:") && brief.contains("SIDING:") && brief.contains("\"Pond Deck Profile\""));
    assert!(brief.ends_with("They especially want to know: the side deck"));
    let body = gemini_video::request("https://www.youtube.com/watch?v=aB-CdefgH1I", &brief);
    let (video, words) = (body.find("file_uri").expect("the video"), body.find("\"text\"").expect("the brief"));
    assert!(video < words, "the video, then the brief");

    let ok = r#"{"candidates":[{"content":{"parts":[{"text":"DECKLIST:\n3 x Pond Newt"},{"text":"\nPLAN: grind"}]},"finishReason":"STOP"}]}"#;
    assert_eq!(gemini_video::read(200, ok).as_deref(), Ok("DECKLIST:\n3 x Pond Newt\nPLAN: grind"));
    let cut = r#"{"candidates":[{"content":{"parts":[{"text":"DECKLIST:"}]},"finishReason":"MAX_TOKENS"}]}"#;
    let read = gemini_video::read(200, cut).expect("what came");
    assert!(read.starts_with("DECKLIST:") && read.contains("Cut off: Gemini reached its length limit"), "{read}");
    let bad = r#"{"error":{"code":400,"message":"API key not valid. Please pass a valid API key."}}"#;
    assert!(gemini_video::read(400, bad).expect_err("refused").starts_with("The Gemini key was refused"));
    let spent = r#"{"error":{"code":429,"message":"Resource exhausted"}}"#;
    assert!(gemini_video::read(429, spent).expect_err("refused").contains("limit"));
    let silent = gemini_video::read(200, r#"{"candidates":[{"finishReason":"SAFETY"}]}"#).expect_err("nothing");
    assert!(silent.contains("said nothing (SAFETY)"), "{silent}");
}

#[test]
fn the_newest_flash_watches() {
    let model = |name: &str| format!(r#"{{"name":"models/{name}","supportedGenerationMethods":["generateContent"]}}"#);
    let list =
        |names: &[&str]| format!(r#"{{"models":[{}]}}"#, names.iter().map(|n| model(n)).collect::<Vec<_>>().join(","));
    let all = [
        "gemini-2.5-pro",
        "gemini-2.5-flash",
        "gemini-3-flash-preview",
        "gemini-3-flash",
        "gemini-3-flash-lite",
        "gemini-3-flash-image",
    ];
    assert_eq!(gemini_video::pick(&list(&all)), "gemini-3-flash");
    assert_eq!(gemini_video::pick(&list(&["gemini-2.5-pro"])), "gemini-2.5-pro");
    assert_eq!(gemini_video::pick("nonsense"), gemini_video::FALLBACK_MODEL);
}

fn priced(model: &str) -> bool {
    prices::of("anthropic", model).is_some()
}

#[test]
fn the_advisors_pairs_are_the_references_table() {
    for (executor, advisor, valid) in [
        ("claude-opus-5-5", "claude-fable-5-2", true),
        ("claude-opus-5-5", "claude-opus-5", true),
        ("claude-opus-5-5", "claude-opus-4-8", false),
        ("claude-fable-5-2", "claude-mythos-5-2", true),
        ("claude-fable-5-2", "claude-fable-5-1", false),
        ("claude-mythos-5-2", "claude-opus-5-5", false),
        ("claude-sonnet-5-5", "claude-opus-4-8", false),
        ("claude-sonnet-5-5", "claude-sonnet-5", false),
        ("claude-sonnet-5-5", "claude-sonnet-5-5", true),
        ("claude-haiku-4-5-20251001", "claude-sonnet-4-6", true),
        ("claude-opus-5-5[1m]", "claude-opus-5-5", true),
        ("gpt-5", "claude-opus-5-5", false),
    ] {
        assert_eq!(advisor::valid(executor, advisor), valid, "{executor} with {advisor}");
    }
}

#[test]
fn an_advisor_is_offered_on_a_valid_priced_pair_from_the_start_and_kept() {
    let on = ("anthropic", "claude-opus-5-5");
    let offer = |on, chosen, used, mode, answered| advisor::offer(on, chosen, used, mode, answered, &priced);
    let fable = Some("claude-fable-5-2".to_string());
    assert_eq!(offer(on, "claude-fable-5-2", None, "chat", false), fable);
    assert_eq!(offer(("openai", "claude-opus-5-5"), "claude-fable-5-2", None, "chat", false), None);
    assert_eq!(offer(on, "claude-opus-4-8", None, "chat", false), None);
    assert_eq!(offer(on, "", None, "chat", false), None);
    let unpriced = |m: &str| m != "claude-fable-5-2";
    assert_eq!(advisor::offer(on, "claude-fable-5-2", None, "chat", false, &unpriced), None);
    // A conversation keeps the one it first used, whatever Settings says now, and is never given one mid-way.
    assert_eq!(offer(on, "claude-opus-5-5", Some("claude-fable-5-2"), "chat", true), fable);
    assert_eq!(offer(on, "", Some("claude-fable-5-2"), "chat", true), fable);
    assert_eq!(offer(on, "claude-fable-5-2", None, "chat", true), None);
    for mode in ["course", "principles", "ai-vs-ai", "duel", "agent"] {
        assert_eq!(offer(on, "claude-fable-5-2", Some("claude-fable-5-2"), mode, false), None, "{mode}");
    }
}

#[test]
fn a_round_with_an_advisor_costs_both_models_parts() {
    let usage = |input, output, cache_read| Usage { input, output, cache_read, ..Usage::default() };
    let (own, advice) = (usage(10_000, 2_000, 0), usage(20_000, 1_000, 0));
    let cost = |model, u: &Usage| prices::cost(prices::of("anthropic", model).expect("a price"), u);
    let by = |model: &str, usage: &Usage| [Iteration { model: model.to_string(), usage: usage.clone() }];
    let sonnet = "claude-sonnet-5-5";
    let u = advisor::fold("anthropic", sonnet, &own, &by("claude-opus-5-5", &advice));
    assert_eq!((u.input, u.output), (30_000, 3_000));
    let paid = u.cost_usd.expect("a cost");
    assert!((paid - cost(sonnet, &own) - cost("claude-opus-5-5", &advice)).abs() < 1e-9);
    assert!(paid > cost(sonnet, &u), "the advisor's own rate is what counts");
    assert_eq!(advisor::fold("anthropic", sonnet, &own, &by("claude-unknown", &advice)).cost_usd, None);
    let plain = advisor::fold("anthropic", sonnet, &own, &[]);
    assert_eq!(plain, Usage { cost_usd: Some(cost(sonnet, &own)), ..own });

    let own = usage(10_000, 500, 40_000);
    let plain = advisor::fold("anthropic", "claude-opus-5-5", &own, &[]);
    let read = usage(50_000, 800, 0);
    let advised = advisor::fold("anthropic", "claude-opus-5-5", &own, &by("claude-fable-5-2", &read));
    assert_eq!((plain.window(), advised.window()), (own.read(), own.read()), "never the executor's window");
    assert_eq!(advised.read(), own.read() + 50_000);
    assert_eq!(plain.plus(&advised).advisor_read, 50_000);
}

/// Every save that is waiting written, each as the host would, and what was written.
fn settle<V: Clone>(
    saves: &mut LatestWrites<&'static str, V>,
    mut during: impl FnMut(&V, &mut LatestWrites<&'static str, V>),
) -> Vec<(&'static str, V)> {
    let mut out = Vec::new();
    while let Some((k, v)) = saves.take_next() {
        during(&v, saves);
        out.push((k, v));
        saves.written();
    }
    out
}

#[test]
fn a_conversations_saves_land_in_order_the_newest_last() {
    let mut saves = LatestWrites::default();
    for (k, v) in [("a", 1), ("a", 2), ("b", 1), ("a", 3)] {
        saves.put(k, v);
    }
    assert!(saves.has(&"a"));
    assert_eq!(saves.pending(&"a"), Some(&3));
    assert_eq!(settle(&mut saves, |_, _| {}), [("b", 1), ("a", 3)]);
    assert!(!saves.has(&"a"));

    // While 1 is on its way, 2 then 3 are saved: 3 is the last on disk, and 2 never written.
    let mut saves = LatestWrites::default();
    saves.put("a", 1);
    let written = settle(&mut saves, |v, saves| {
        if *v == 1 {
            assert_eq!(saves.pending(&"a"), Some(&1), "the save on its way is the pending one");
            saves.put("a", 2);
            saves.put("a", 3);
        }
    });
    assert_eq!(written, [("a", 1), ("a", 3)]);

    // A deletion is a value, and a drop forgets.
    let mut saves = LatestWrites::default();
    saves.put("a", Some(1));
    saves.put("a", None);
    assert_eq!(saves.pending(&"a"), Some(&None));
    saves.put("b", Some(5));
    saves.drop_key(&"b");
    assert_eq!(settle(&mut saves, |_, _| {}), [("a", None)]);
}

fn list(number: i32, main: &[i32], placement: &str, event: &str, ago: i32) -> TournamentDeck {
    TournamentDeck {
        number,
        name: "A".to_string(),
        event: event.to_string(),
        placement: placement.to_string(),
        players: Some(128),
        pilot: None,
        format: DeckFormat::Tcg,
        days_ago: ago,
        tier: 2,
        deck: Deck { main: main.iter().map(|c| CardId(*c)).collect(), ..Deck::default() },
        url: String::new(),
        date: None,
        day: None,
    }
}

#[test]
fn a_past_day_reads_its_own_copy_else_the_newest_kept_before_it() {
    let lists = [1, 2, 3].map(|n| list(n, &[n], "Top 8", "Event", 1));
    let latest = FieldSnapshot::of(1_791_676_800_000, DeckFormat::Tcg, 2, 45, &lists[..2]);
    assert_eq!(latest.archived_as(), "2026-10-11-TCG-t2-d45.json");
    let past = FieldSnapshot { as_of: Some("2025-04-07".to_string()), ..latest.clone() };
    assert_eq!(past.archived_as(), "2025-04-07-TCG-t2-d45.json");
    // The archive holds every list read; the latest keeps the legal ones.
    let archived = latest.whole(&lists);
    assert_eq!(archived.lists.iter().map(|l| l.number).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!((archived.archived_as(), latest.lists.len()), (latest.archived_as(), 2));

    let key = Key { day: "2025-04-07".to_string(), format: "TCG".to_string(), tier: 2, days: 45 };
    assert_eq!(field_store::key("2025-04-07-TCG-t2-d45.json"), Some(key));
    assert_eq!(field_store::key("latest.json"), None);
    assert_eq!(field_store::key(".2025-04-07-TCG-t2-d45.json.tmp"), None);
    let names = [
        "2025-04-07-TCG-t2-d45.json",
        "2025-04-07-TCG-t3-d45.json",
        "2025-06-01-TCG-t2-d30.json",
        "2025-07-15-OCG-t2-d45.json",
        "2025-09-01-TCG-t2-d45.json",
        "latest.json",
    ]
    .map(str::to_string);
    let pick = |day, format, tier, days| field_store::pick(&names, day, format, tier, days);
    assert_eq!(pick("2025-04-07", "TCG", Some(2), Some(45)).map(|k| k.day).as_deref(), Some("2025-04-07"));
    assert_eq!(pick("2025-04-07", "TCG", Some(3), Some(45)).map(|k| k.tier), Some(3));
    assert_eq!(pick("2025-08-01", "tcg", None, None).map(|k| k.day).as_deref(), Some("2025-06-01"));
    assert_eq!(pick("2025-08-01", "OCG", None, None).map(|k| k.day).as_deref(), Some("2025-07-15"));
    assert_eq!(pick("2025-01-01", "TCG", None, None), None);
}

#[test]
fn an_events_budget_is_shared_and_a_trend_is_presence_in_two_windows() {
    let (a, b): (Vec<i32>, Vec<i32>) = ((10..37).collect(), (37..61).collect());
    let place = |n, first, other| if n == first { "Winner" } else { other };
    let deep: Vec<_> = (1..17).map(|n| list(n, &a, place(n, 1, "Top 16"), "Big", 3)).collect();
    let small: Vec<_> = (17..21).map(|n| list(n, &b, place(n, 17, "Top 4"), "Other", 3)).collect();
    let weigh = field_shares::budget(&[deep.clone(), small.clone()].concat());
    let sum = |lists: &[TournamentDeck], w: &dyn Fn(&TournamentDeck) -> f64| lists.iter().map(w).sum::<f64>();
    assert!((sum(&deep, &weigh) - sum(&small, &weigh)).abs() < 1e-9);
    let old = |d: &TournamentDeck| d.weight();
    assert!(sum(&deep, &old) > 2.0 * sum(&small, &old), "the old weighting let the deep cut outweigh");
    // A list a half-life older weighs half.
    let two = [list(30, &a, "Top 8", "Y", 0), list(31, &a, "Top 8", "Z", 30)];
    let weigh = field_shares::budget(&two);
    assert!((weigh(&two[1]) / weigh(&two[0]) - 0.5).abs() < 1e-9);

    let window = |from: i32, of_a: i32, day: &str| -> Vec<TournamentDeck> {
        let one = |k: i32| {
            let (name, cards) = if k < of_a { ("A", &a) } else { ("B", &b) };
            let event = format!("Event {}", from + k);
            let made = list(from + k, cards, "Top 8", &event, 3);
            TournamentDeck { name: name.to_string(), day: Some(day.to_string()), ..made }
        };
        (0..10).map(one).collect()
    };
    let filler: Vec<Card> = (10..61)
        .map(|n| Card {
            id: CardId(n),
            name: format!("Filler {n}"),
            type_name: "Effect Monster".to_string(),
            frame_type: "effect".to_string(),
            description: "Draw 1 card.".to_string(),
            ..Card::default()
        })
        .collect();
    let find = |id: CardId| filler.iter().find(|c| c.id == id);
    let days = ["2026-07-01", "2026-09-01", "2026-10-01"].map(str::to_string);
    let (older, newer) = (window(1, 8, "2026-08-01"), window(11, 3, "2026-09-20"));
    let trend = field_shares::trend(&older, &newer, &find, 12, &days);
    let row = trend.rows.iter().find(|r| r.name == "A").expect("a row");
    assert_eq!((row.before, row.after), (8, 3));
    assert!((row.moved_by() + 50.0).abs() < 1e-9);
    let (low, high) = row.range();
    assert!(low < -50.0 && high > -50.0 && high < 0.0 && row.moved(), "{low}..{high}");
    assert_eq!(trend.banlists, ["2026-09-01"], "only the list between the windows is marked");
}

/// `HtmlTextTest.duckDuckGoResults`, on a page of our own in the shape of its fixture: an advertisement first, then
/// results through the redirect, one address twice, and what is said of each in a link and in a `div`.
#[test]
fn a_searchs_page_is_read_without_its_advertisements() {
    use neue_core::ai::web::search_results;
    let page = r#"<a name="top"></a><div class="result result--ad "><a class="result__a" href="https://duckduckgo.com/y.js?ad_domain=example.org">Buy Newts</a></div>
<div class="result"><h2><a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.org%2Fpond%2Dnewt&amp;rut=6a4f">Pond Newt - a guide</a></h2>
<a class="result__snippet" href="//x">&quot;<b>Pond</b> Newt&quot; is a Level 1 monster&hellip;</a></div>
<div class="result"><a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.org%2Fpond%2Dnewt&amp;rut=ffff">Pond Newt (again)</a></div>
<div class="result"><a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.net%2Fdeck%3Fsort%3Dnew%26page%3D2">Newts &amp; Combos</a>
<div class="result__snippet">The <b>Newt</b> engine&#39;s best extenders &#x2014; updated daily.</div></div>"#;
    let hits = search_results::duck_duck_go(page, 8);
    let said: Vec<[&str; 3]> = hits.iter().map(|h| [&*h.title, &*h.url, &*h.snippet]).collect();
    assert_eq!(
        said,
        [
            ["Pond Newt - a guide", "https://example.org/pond-newt", "\"Pond Newt\" is a Level 1 monster\u{2026}"],
            [
                "Newts & Combos",
                "https://example.net/deck?sort=new&page=2",
                "The Newt engine's best extenders \u{2014} updated daily."
            ],
        ]
    );
    assert_eq!(search_results::duck_duck_go(page, 1).len(), 1);
    assert!(!search_results::blocked(page));
}

/// `HtmlTextTest.duckDuckGoChallengeIsBlockedNotEmpty`.
#[test]
fn a_challenge_is_told_from_a_search_that_found_nothing() {
    use neue_core::ai::web::search_results;
    let page = r#"<a name="top"></a><form action="//duckduckgo.com/anomaly.js?q=x"><div class="anomaly-modal__mask"></div></form>"#;
    assert!(search_results::duck_duck_go(page, 8).is_empty() && search_results::blocked(page));
}

/// `HtmlTextTest.percentDecoding`.
#[test]
fn percent_decoding() {
    use neue_core::ai::web::search_results::{percent_decode, resolve};
    assert_eq!(percent_decode("https%3A%2F%2Fa.b%2Fc%20d%3Fe%3Df%26g"), "https://a.b/c d?e=f&g");
    assert_eq!(percent_decode("%E8%9B%87%E7%9C%BC"), "\u{86c7}\u{773c}");
    assert_eq!(percent_decode("100% a+b %zz"), "100% a+b %zz");
    let through = "//duckduckgo.com/l/?uddg=https%3A%2F%2Fx.org%2Fp&amp;rut=1";
    assert_eq!(resolve(through).as_deref(), Some("https://x.org/p"));
    assert_eq!(resolve("//x.org/p").as_deref(), Some("https://x.org/p"));
    assert_eq!(resolve("/html/?q=next"), None);
}

/// One save is written at a time: a second is not handed out while the first is on its way, and what was put meanwhile is
/// the newest when it is.
#[test]
fn a_save_waits_for_the_one_being_written() {
    let mut w = LatestWrites::default();
    assert!(w.put("a", 1));
    assert_eq!(w.take_next(), Some(("a", 1)));
    assert!(!w.put("b", 2) && !w.put("a", 3) && !w.put("a", 4));
    assert_eq!(w.take_next(), None);
    w.written();
    assert_eq!([w.take_next(), w.take_next()], [Some(("b", 2)), None]);
    w.written();
    assert_eq!(w.take_next(), Some(("a", 4)));
    w.written();
    assert!(w.settled() && w.take_next().is_none());
}

/// `HtmlTextTest.scriptsStylesAndCommentsAreDropped`.
#[test]
fn scripts_styles_and_comments_are_dropped() {
    use neue_core::ai::web::html_text;
    let html = r#"<html><head><title>Rulings &amp; more</title><style>body { color: red }</style>
<script>var x = "<p>not text</p>";</script></head>
<body><header>Site</header><!-- a comment <p>hidden</p> -->
<script type="text/javascript">
  document.write('<div>gone</div>');
</script>
<noscript>Enable JavaScript</noscript>
<svg viewBox="0 0 10 10"><title>icon</title><path d="M0 0"/></svg>
<p>Kept.</p></body></html>"#;
    assert_eq!(html_text::text(html, 12_000), "Rulings & more\n\nSite\n\nKept.");
}

/// `HtmlTextTest.listsHeadingsAndTables`, `titleIsReadOrNull` and `brokenMarkupNeverThrows`.
#[test]
fn a_page_keeps_its_shape_and_its_title() {
    use neue_core::ai::web::html_text::{text, title};
    const MOST: usize = 12_000;
    let html = "<body>\n<h1>Pond</h1>\n<p>A   theme of\n   Level 1 monsters.<br>Second line.</p>\n<h2>Key <em>cards</em></h2>\n<ul>\n  <li>Pond Newt</li>\n  <li><a href=\"/oak\">Pond Heron</a></li>\n</ul>\n<h3>Ratios</h3>\n<table>\n  <tr><th>Card</th><th>Copies</th></tr>\n  <tr><td>Newt</td><td>3</td></tr>\n</table>\n<h4>Small heading</h4>\n<div>Footer</div>\n</body>";
    let wanted = "# Pond\n\nA theme of Level 1 monsters.\nSecond line.\n\n## Key cards\n\n- Pond Newt\n- Pond Heron\n\n### Ratios\n\nCard | Copies\nNewt | 3\n\nSmall heading\n\nFooter";
    assert_eq!(text(html, MOST), wanted);
    let named = title("<head><title>\n  Pond &mdash; a wiki\n</title></head>");
    assert_eq!(named.as_deref(), Some("Pond \u{2014} a wiki"));
    assert_eq!([title("<p>No title</p>"), title("<title>  </title>")], [None, None]);
    assert_eq!(text("<title>Deck</title><h1>Deck</h1><p>Body</p>", MOST), "# Deck\n\nBody");
    assert_eq!(text("a < b <i>and</i> c", MOST), "a < b and c");
    assert_eq!(text("<p>open<script>never closed", MOST), "open");
    assert_eq!(text("<div class=\"a>b\">x</div", MOST), "x");
}

/// `HtmlTextTest.longPagesKeepHeadAndTail`.
#[test]
fn a_long_page_keeps_its_head_and_its_tail() {
    use neue_core::ai::web::html_text::text;
    let words = (1..=3000).map(|n| format!("word{n}")).collect::<Vec<_>>().join(" ");
    let said = text(&format!("<p>{words}</p>"), 2000);
    assert!(said.chars().count() <= 2000 && said.starts_with("word1 word2 ") && said.ends_with("word3000"));
    let (head, rest) = said.split_once("\n\n[\u{2026} ").expect("a mark");
    let (cut, tail) = rest.split_once(" characters cut \u{2026}]\n\n").expect("a mark");
    assert!(head.split(' ').chain(tail.split(' ')).all(|w| w[4..].parse::<u32>().is_ok()), "every word is whole");
    assert_eq!(words.len() - cut.parse::<usize>().expect("a count"), head.len() + tail.len());
    assert!((200..=300).contains(&tail.len()));
    assert_eq!(text("<p>short</p>", 2000), "short");
}
