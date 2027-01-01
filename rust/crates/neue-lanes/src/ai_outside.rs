//! R6.7a's first lanes, in the shapes `ParityAiOutside.kt` wrote Kotlin's answers: `web-guard`, `ai-spend`, `ai-pictures`,
//! `ai-video`, `ai-advisor` and `ai-writes`. Every number stands in words.

use std::sync::OnceLock;

use neue_core::ai::advisor::{self, Iteration};
use neue_core::ai::chat::Usage;
use neue_core::ai::latest_writes::LatestWrites;
use neue_core::ai::trace::run_trace;
use neue_core::ai::usage::plan_usage::{self, Reading};
use neue_core::ai::usage::spend::{self, Window};
use neue_core::ai::video::{gemini_video, you_tube};
use neue_core::ai::vision::picture_fit;
use neue_core::ai::vision::read_cards::{self, Read};
use neue_core::ai::vision::sight;
use neue_core::ai::web::reply_cache::{self, Readable};
use neue_core::ai::web::url_guard;
use neue_core::kotlin::double_to_string as dec;
use neue_core::search::card_index::CardIndex;
use serde_json::{Value, json};

use crate::input::text;
use crate::world_desk::{int, long, many, name, opt, or_null, real, steps, words};
use crate::world_library;

/// The bytes two digits of sixteen write each.
fn bytes(h: &str) -> Vec<u8> {
    let digit = |b: &u8| char::from(*b).to_digit(16).and_then(|d| u8::try_from(d).ok()).expect("a digit of sixteen");
    h.as_bytes().chunks(2).map(|two| two.iter().fold(0, |all, one| all * 16 + digit(one))).collect()
}

/// `web-guard`.
pub fn web_guard(input: &Value) -> Value {
    match text(input, "op") {
        "refusal" => words(input, "of").iter().map(|u| or_null(url_guard::refusal(u))).collect(),
        "numbers" => words(input, "of")
            .iter()
            .map(|h| format!("{} {}", or_null(url_guard::ipv4(h)), or_null(url_guard::ipv6(h).map(many))))
            .collect(),
        "looked-up" => {
            words(input, "of").iter().map(|h| json!(url_guard::address_refused(&bytes(h)).to_string())).collect()
        }
        "redirect" => words(input, "at")
            .iter()
            .zip(words(input, "to"))
            .map(|(at, to)| json!(url_guard::resolved(at, to)))
            .collect(),
        "cache" => {
            let titled = |b: &str| b.contains("title");
            let never = |_: &str| false;
            let readers: [Option<Readable>; 3] = [None, Some(&titled), Some(&never)];
            let ages: Vec<i64> = words(input, "ages").iter().map(|a| long(a)).collect();
            let mut out = Vec::new();
            for b in words(input, "bodies") {
                for r in readers {
                    let served = many(ages.iter().map(|a| reply_cache::serve(b, *a, r)));
                    out.push(format!("{} {served}", reply_cache::keep(b, r)));
                }
            }
            out.push(reply_cache::WEEK.to_string());
            json!(out)
        }
        op => panic!("no such question {op}"),
    }
}

pub(crate) fn usage(u: &Usage) -> String {
    format!(
        "Usage(input={}, output={}, cacheRead={}, cacheWrite={}, costUsd={}, advisorRead={})",
        u.input,
        u.output,
        u.cache_read,
        u.cache_write,
        or_null(u.cost_usd.map(dec)),
        u.advisor_read
    )
}

fn window(w: &Window) -> String {
    format!("{} {} {} {} {}", w.runs, w.rounds, usage(&w.usage), dec(w.dollars), w.unpriced)
}

/// `ai-spend`.
pub fn ai_spend(input: &Value) -> Value {
    match text(input, "op") {
        "plans" => words(input, "of").iter().map(|p| spend::is_plan(p).to_string()).collect(),
        "count" => {
            let traces = run_trace::read(text(input, "traces"));
            let now = long(text(input, "now"));
            let mut out = Vec::new();
            for who in ["anthropic", "openai", "claude-code"] {
                for m in [None, Some("m1")] {
                    let a = spend::api(&traces, now, who, m);
                    out.push(format!("{} {}", a.provider, or_null(a.model)));
                    out.extend([window(&a.day), window(&a.week)]);
                    out.extend([spend::words(&a.day, "today"), spend::words(&a.week, "this week")]);
                }
                let p = spend::plan(&traces, now, who);
                let said = spend::plan_words(&p);
                out.extend([p.provider, window(&p.five_hours), window(&p.week), said]);
            }
            out.push(window(&spend::window(&traces, now, 10)));
            json!(out)
        }
        "plan" => {
            let none = Reading::none(7);
            let window = |kind: &str, used_percent, resets_at| plan_usage::Window {
                kind: kind.to_string(),
                used_percent,
                resets_at,
            };
            let windows = vec![window("five_hour", 1.0, None), window("seven_day", 62.5, Some(9))];
            let read = Reading { source: "a".to_string(), windows, at: 0 };
            json!([
                none.source.clone(),
                many(none.windows.iter().map(|w| w.kind.clone())),
                none.at.to_string(),
                or_null(none.week().map(|w| w.kind.clone())),
                (none == Reading::none(7)).to_string(),
                plan_usage::NONE_WORDS,
                plan_usage::FIVE_HOUR,
                plan_usage::SEVEN_DAY,
                or_null(read.week().map(|w| dec(w.used_percent))),
                spend::HOUR.to_string(),
                spend::DAY.to_string(),
                spend::WEEK.to_string(),
            ])
        }
        op => panic!("no such question {op}"),
    }
}

fn studied() -> &'static CardIndex {
    static INDEX: OnceLock<CardIndex> = OnceLock::new();
    INDEX.get_or_init(|| CardIndex::build(world_library::studied().to_vec()))
}

/// `ai-pictures`.
pub fn ai_pictures(input: &Value) -> Value {
    match text(input, "op") {
        "sizes" => steps(input, "of")
            .iter()
            .map(|s| {
                let (w, h) = (int(s[0]), int(s[1]));
                let (a, b) = picture_fit::size(w, h);
                format!("({a}, {b}) {}", picture_fit::tokens(w, h))
            })
            .collect(),
        "kept" => {
            let one = |s: &Vec<&str>| picture_fit::keeps_png(s[0] == "true", opt(s[1]).map(int)).to_string();
            steps(input, "of").iter().map(one).collect()
        }
        "types" => {
            let byte = |b: &str| u8::from_str_radix(b, 16).expect("a byte");
            let bytes = |s: &str| s.split(' ').filter(|b| !b.is_empty()).map(byte).collect::<Vec<u8>>();
            steps(input, "of").iter().map(|s| picture_fit::mime(s[0], &bytes(s[1]))).collect()
        }
        "sight" => {
            let models = words(input, "models");
            let each = |who: &&str| models.iter().map(|m| name(&sight::of(who, m))).collect::<Vec<_>>();
            words(input, "providers").iter().flat_map(each).collect()
        }
        "refused" => {
            let said = words(input, "of").into_iter().map(|m| sight::refused(m).to_string());
            said.chain([sight::REFUSED.to_string()]).collect()
        }
        "numbers" => json!([
            picture_fit::LONG_SIDE.to_string(),
            picture_fit::PIXELS.to_string(),
            picture_fit::MOST.to_string(),
            picture_fit::PNG_BYTES.to_string(),
            picture_fit::JPEG_QUALITY.to_string(),
        ]),
        "read" => {
            let read = |s: &Vec<&str>| Read {
                name: s[0].to_string(),
                count: int(s[1]),
                section: opt(s[2]).map(str::to_string),
            };
            let all: Vec<_> = steps(input, "of").iter().map(|s| read_cards::resolve(&read(s), studied())).collect();
            let one = |m: &read_cards::Match| {
                let card = or_null(m.card.map(|c| c.name.clone()));
                format!("{card} {} {} {}", dec(m.sureness), many(&m.nearest), m.sure())
            };
            all.iter().map(one).chain([read_cards::describe(&all)]).collect()
        }
        op => panic!("no such question {op}"),
    }
}

/// `ai-video`.
pub fn ai_video(input: &Value) -> Value {
    match text(input, "op") {
        "ids" => words(input, "of").iter().map(|l| or_null(you_tube::id(l))).collect(),
        "places" => {
            let id = text(input, "id");
            json!([
                you_tube::watch(id),
                you_tube::thumbnail(id),
                you_tube::oembed(id),
                gemini_video::BASE,
                gemini_video::FALLBACK_MODEL,
            ])
        }
        "titles" => words(input, "of")
            .iter()
            .map(|t| or_null(you_tube::title_of(t).map(|(title, by)| format!("({title}, {})", or_null(by)))))
            .collect(),
        "briefs" => {
            let mut out: Vec<String> =
                steps(input, "of").iter().map(|s| gemini_video::brief(opt(s[0]), opt(s[1]))).collect();
            out.push(gemini_video::request(&you_tube::watch("aB3_-xYz901"), "a \"brief\"\n\u{2014} \u{2603}"));
            json!(out)
        }
        "read" => {
            let one = |s: &Vec<&str>| match gemini_video::read(int(s[0]), s[1]) {
                Ok(said) => format!("said {said}"),
                Err(why) => format!("refused {why}"),
            };
            steps(input, "of").iter().map(one).collect()
        }
        "pick" => words(input, "of").iter().map(|l| gemini_video::pick(l)).collect(),
        "used" => words(input, "of")
            .iter()
            .map(|body| or_null(gemini_video::used(body).map(|u| format!("{} {} {}", u.input, u.output, u.cache_read))))
            .collect(),
        op => panic!("no such question {op}"),
    }
}

fn used(w: &[&str]) -> Usage {
    Usage {
        input: long(w[0]),
        output: long(w[1]),
        cache_read: long(w[2]),
        cache_write: long(w[3]),
        cost_usd: opt(w[4]).map(real),
        advisor_read: long(w[5]),
    }
}

/// `ai-advisor`.
pub fn ai_advisor(input: &Value) -> Value {
    match text(input, "op") {
        "pairs" => {
            let pairs = advisor::PAIRS.iter().map(|(e, all)| format!("{e} {}", many(*all)));
            let rest = [advisor::TYPE, advisor::NAME, advisor::BETA, advisor::PROVIDER, advisor::ITERATION];
            pairs.chain(advisor::NEVER.iter().chain(&rest).map(ToString::to_string)).collect()
        }
        "base" => {
            let of = words(input, "of");
            let mut out: Vec<String> = of.iter().map(|m| advisor::base(m)).collect();
            for a in &of {
                out.extend(of.iter().take(8).map(|b| advisor::valid(a, b).to_string()));
            }
            json!(out)
        }
        "offer" => {
            let mut out = Vec::new();
            for w in steps(input, "of") {
                let priced = |m: &str| match w[6] {
                    "all" => true,
                    "none" => false,
                    _ => m.contains("opus"),
                };
                let (who, executor, chosen) = (w[0], w[1], w[2]);
                let offered = advisor::offer((who, executor), chosen, opt(w[3]), w[4], w[5] == "true", &priced);
                out.push(or_null(offered));
                out.push(or_null(advisor::refusal(who, executor, chosen, &priced)));
                out.push(many(advisor::choices(who, executor, &priced)));
            }
            json!(out)
        }
        "fold" => {
            let who = words(input, "who");
            let call = |w: &Vec<&str>| Iteration { model: w[0].to_string(), usage: used(&w[1..]) };
            let calls: Vec<Iteration> = steps(input, "calls").iter().map(call).collect();
            json!(usage(&advisor::fold(who[0], who[1], &used(&words(input, "own")), &calls)))
        }
        op => panic!("no such question {op}"),
    }
}

/// `ai-writes`: the host as the worker, a turn at a time, as Kotlin's two threads are turned by hand.
pub fn ai_writes(input: &Value) -> Value {
    let mut w: LatestWrites<&str, Option<&str>> = LatestWrites::default();
    let mut writing: Option<String> = None;
    let mut written: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for s in steps(input, "steps") {
        match s[0] {
            "put" => {
                let started = w.put(s[1], Some(s[2]).filter(|v| *v != "null"));
                assert_eq!(started, writing.is_none() && out.last().is_none_or(|l: &String| !l.contains("true")));
            }
            "drop" => w.drop_key(&s[1]),
            "drop-all" => w.drop_all(),
            _ => {
                if let Some(done) = writing.take() {
                    written.push(done);
                    w.written();
                }
                writing = w.take_next().map(|(k, v)| format!("{k}={}", or_null(v)));
            }
        }
        let each = ["a", "b", "c", "d"].map(|k| format!("{}:{}", w.has(&k), or_null(w.pending(&k).copied().flatten())));
        out.push(format!("{} | {}", each.join(" "), written.join(" ")));
    }
    assert!(w.settled(), "every save is written in the end");
    json!(out)
}
