//! R6.6a's lanes, the library of effects: a script judged against its card and its text.

use std::rc::Rc;

use neue_core::ai::chat::Usage;
use neue_core::ai::providers::prices::Price;
use neue_core::backup::paths;
use neue_core::deck::deck_dependents::Combo;
use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::duel::effects::card_script::{CardScript, FxTag};
use neue_core::duel::effects::fx_asks::{self, FxAsked, FxMeter, FxOffer, FxRequest, Offered, PerCard};
use neue_core::duel::effects::fx_check::{self, FxFinding, FxLevel, FxReport};
use neue_core::duel::effects::fx_codec::{FxCodec, FxRead};
use neue_core::duel::effects::fx_library::{self, FxEntry, FxReview, FxStatus};
use neue_core::duel::effects::fx_samples::{self, uid};
use neue_core::duel::effects::fx_suggest::{self, Suggesting};
use neue_core::duel::effects::fx_trust::{self, FxPlayed, FxPlayedUse, FxTrust};
use neue_core::duel::effects::{fx_lints, fx_ref, fx_words};
use neue_core::duel::log::DuelCodec;
use neue_core::duel::word::Word;
use neue_core::json::Object;
use neue_core::kotlinx;
use neue_core::model::card::{Card, CardId};
use neue_core::sync::sha256;
use serde_json::{Value, json};

use crate::prep::{bits, dbl_of, field, flag, int, int_of, ints, list, long, text, text_of, text_or_none, texts};
use crate::shootout_bench::size;

/// `ParityEffectsLibrary.Asked`: a reference card, with a text, a type, a frame or no Level of its own.
fn card(v: &Value) -> Option<Card> {
    if v.is_null() {
        return None;
    }
    let mut c = reference(int(v, "code"));
    c.description = text_or_none(v, "text").map_or(c.description, str::to_string);
    c.type_name = text_or_none(v, "type").map_or(c.type_name, str::to_string);
    c.frame_type = text_or_none(v, "frame").map_or(c.frame_type, str::to_string);
    c.level = c.level.filter(|_| flag(v, "level"));
    c.race = text_or_none(v, "race").map(str::to_string).or(c.race);
    Some(c)
}

fn reference(code: i32) -> Card {
    fx_ref::cards().into_iter().find(|c| c.passcodes().iter().any(|p| p.0 == code)).expect("a reference card")
}

fn name_of(code: i32) -> Option<String> {
    fx_ref::cards().into_iter().find(|c| c.id.0 == code).map(|c| c.name)
}

fn script(input: &Value) -> CardScript {
    // A newer vocabulary's too, which the library would never hand on.
    kotlinx::decode(text(input, "script"), &FxCodec::JSON).expect("a script")
}

fn line(f: &FxFinding) -> String {
    format!("{} {}", f.level.serial_name(), f.key())
}

fn report(r: &FxReport) -> Value {
    let keys: Vec<String> = r.warnings().iter().map(|f| f.key()).collect();
    let some: Vec<&str> = keys.iter().step_by(2).map(String::as_str).collect();
    let open: Vec<String> = r.open(&some).iter().map(FxFinding::key).collect();
    json!({
        "card": r.card,
        "broken": r.broken(),
        "errors": r.errors().len(),
        "found": r.findings.iter().map(line).collect::<Vec<_>>(),
        "words": r.words(&some),
        "open": open,
    })
}

pub fn fx_check(input: &Value) -> Value {
    let facts = fx_ref::facts();
    let canonical = |c: i32| facts.canonical(c);
    match text(input, "op") {
        "check" => {
            let number = |key: &str| field(input, key).as_i64();
            let expected = number("expected").map(|n| i32::try_from(n).expect("a card"));
            let bytes = number("bytes").map(|n| usize::try_from(n).expect("a size"));
            let c = card(field(input, "card"));
            report(&fx_check::full(&script(input), c.as_ref(), &canonical, expected, bytes, &name_of))
        }
        "against" => {
            let s = script(input);
            let each = |c: &Card| {
                let r = fx_check::check(&s, Some(c), &canonical, Some(c.id.0), None);
                json!(r.findings.iter().map(|f| format!("{} {}", line(f), f.message)).collect::<Vec<_>>().join("\n"))
            };
            fx_ref::cards().iter().map(each).collect()
        }
        "lint" => {
            let c = card(field(input, "card")).expect("a card");
            let found = fx_lints::lint(&script(input), &c, &name_of);
            found.iter().map(|f| json!(format!("{} {}", f.key(), f.message))).collect()
        }
        op => panic!("fx-check does not know {op:?}"),
    }
}

pub fn fx_words(input: &Value) -> Value {
    let s = script(input);
    json!({
        "ids": fx_words::of(&s, &name_of).iter().map(|l| l.id.clone()).collect::<Vec<_>>(),
        "text": fx_words::text(&s, &name_of),
    })
}

// ---- the library ----------------------------------------------------------------------------------------------------

/// `ParityEffectsLibrary.canon`: a printing a hundred on is its card.
fn canon(code: i32) -> i32 {
    if (900_000_100..=900_000_199).contains(&code) { code - 100 } else { code }
}

const PRICE: Price = Price { input: 3.0, output: 15.0, cache_read: 0.3, cache_write: 3.75, above: None, beyond: None };

fn price(input: &Value) -> Option<&'static Price> {
    flag(input, "priced").then_some(&PRICE)
}

fn usd(x: Option<f64>) -> Value {
    x.map_or(Value::Null, bits)
}

fn usage(v: &Value) -> Usage {
    Usage {
        input: long(v, "input"),
        output: long(v, "output"),
        cache_read: long(v, "read"),
        cache_write: long(v, "write"),
        cost_usd: Some(field(v, "usd")).filter(|x| !x.is_null()).map(dbl_of),
        ..Usage::default()
    }
}

fn usage_json(u: &Usage) -> Value {
    json!({
        "input": u.input,
        "output": u.output,
        "read": u.cache_read,
        "write": u.cache_write,
        "usd": usd(u.cost_usd),
    })
}

fn entry(card: i32, v: &Value) -> FxEntry {
    let compiled = text_or_none(v, "compiled").map(|t| match t {
        "newer" => FxRead::Newer { vocab: 9, raw: Object::default() },
        "bad" => FxRead::Bad("no".to_string()),
        t => FxCodec::read(t),
    });
    let found = field(v, "found").as_array().map(|all| {
        let finding = |f: &Value| FxFinding {
            level: if f[0] == "ERROR" { FxLevel::Error } else { FxLevel::Warning },
            code: text_of(&f[1]),
            message: text_of(&f[2]),
            effect: f[3].as_str().map(str::to_string),
        };
        FxReport { card: 1, findings: all.iter().map(finding).collect() }
    });
    FxEntry {
        card,
        source_hash: text_or_none(v, "source").map(str::to_string),
        compiled,
        compile_error: text_or_none(v, "error").map(str::to_string),
        report: found,
        review: FxReview::decode(text_or_none(v, "review")),
    }
}

fn doc(input: &Value) -> FxAsked {
    FxAsked::decode(Some(text(input, "doc")))
}

fn doc_json(doc: Option<&FxAsked>) -> Value {
    json!(doc.map(FxAsked::encode))
}

fn request(input: &Value) -> FxRequest {
    kotlinx::decode(text(input, "request"), &fx_library::JSON).expect("a request")
}

/// The status a made-up card is given, `at` places round the list.
fn nth_status(at: i32) -> FxStatus {
    FxStatus::ENTRIES[usize::try_from(at).expect("a card") % FxStatus::ENTRIES.len()]
}

fn uses(input: &Value) -> Vec<FxPlayedUse> {
    let of = |u: &Value| FxPlayedUse {
        card: text_of(&u[0]).parse().expect("a card"),
        script: text_of(&u[1]),
        effect: text_of(&u[2]),
    };
    list(input, "uses").iter().map(of).collect()
}

/// Marks of two scripts of one card, and of one script's hash under two cards.
fn near(input: &Value) -> Value {
    let played = FxPlayed::decode(Some(text(input, "played")));
    let uses = uses(input);
    let all = [(1, "aa"), (2, "bb"), (1, "bb"), (2, "aa"), (3, "aa")];
    let of = all.map(|(c, s)| played.of(900_000_000 + c, s).map(|m| m.at.to_string()));
    json!({
        "marked": played.mark(&uses, 99).encode(),
        "unmarked": played.unmark(&uses).encode(),
        "of": of,
    })
}

fn samples(input: &Value) -> Value {
    let hash = sha256::hex_text;
    let written = fx_samples::written(None);
    if text(input, "what") == "game" {
        let g = fx_samples::game(flag(input, "solo"), text(input, "seed").parse().expect("a seed"));
        let offered = |u: i32| {
            let options = written.options(&g.state, 0, u);
            let said: Vec<String> = options.iter().map(|o| format!("{} {}", o.effect.as_str(), o.label)).collect();
            format!("{u}: {}", said.join(", "))
        };
        let uids = g.state.cards.values().map(|c| c.uid);
        return json!({
            "game": hash(&DuelCodec::encode(&g.record("", None, None, 0)).expect("writes")),
            "at": format!("{} {}", g.floor, g.cursor),
            "offered": uids.filter(|u| written.has(&g.state, 0, *u)).map(offered).collect::<Vec<_>>(),
        });
    }
    let or_null = |n: Option<i32>| n.map_or("null".to_string(), |n| n.to_string());
    let line = |c: Card| {
        [
            c.id.0.to_string(),
            c.type_name.clone(),
            c.frame_type.clone(),
            c.race.clone().unwrap_or("null".to_string()),
            format!("{:?}", c.attribute).to_uppercase(),
            or_null(c.atk),
            or_null(c.def),
            or_null(c.level),
            or_null(c.link_value),
            format!("[{}]", c.link_markers.join(", ")),
            hash(&c.name),
            hash(&c.description),
        ]
        .join("|")
    };
    let names = written.names.clone().expect("the samples' own");
    let codes = |w: &str| names(w).iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
    let mut book: Vec<i32> = fx_samples::scripts().iter().map(|s| s.card).filter(|c| written.book.has(*c)).collect();
    book.sort_unstable();
    let u = [
        [uid::HERALD, uid::VELL_HAND, uid::ECHO_HAND, uid::VELL_GY, uid::ORU_BANISHED, uid::TOLL].as_slice(),
        &[uid::GATE, uid::OATH, uid::ORU_DECK, uid::COLOSSUS_DECK, uid::VELL_DECK],
        &uid::ECHO_DECK,
        &[uid::HERALD_DECK, uid::ARBITER, uid::SENTRY, uid::WARDEN, uid::SENTRY_GY, uid::WARDEN_BANISHED],
    ];
    let found = ["Gatekeeper Oru", " gatekeeper ECHO ", "Gatekeeper", ""].map(codes);
    json!({
        "cards": fx_samples::cards().into_iter().map(line).collect::<Vec<_>>(),
        "scripts": fx_samples::scripts().iter().map(|s| hash(&FxCodec::encode(s))).collect::<Vec<_>>(),
        "names": found,
        "book": book,
        "uids": u.concat(),
    })
}

pub fn fx_library(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => constants(),
        "path" => {
            let n = text(input, "name");
            json!({
                "source": paths::source_of(n),
                "compiled": paths::compiled_of(n),
                "review": paths::review_of(n),
                "helper": paths::helper(n),
                "writable": fx_library::writable(n),
                "readable": fx_library::readable(n),
                "mounted": fx_library::mounted(n),
                "syncs": paths::fx_syncs(n),
            })
        }
        "review" => {
            let r = FxReview::decode(text_or_none(input, "text"));
            json!({ "written": r.as_ref().map(FxReview::encode), "keys": r.as_ref().map(FxReview::keys) })
        }
        "accept" => {
            let r = FxReview::decode(Some(text(input, "review"))).expect("a review");
            let key = text(input, "key");
            json!({
                "accepted": r.accept(key, text(input, "why"), text(input, "by"), 77).map(|r| r.encode()),
                "withdrawn": r.withdraw(key).encode(),
            })
        }
        "entry" => {
            let e = entry(1, field(input, "entry"));
            let hash = FxCodec::decode(&FxCodec::encode(&fx_ref::script_of(900_000_001).expect("the scout")));
            let own = hash.expect("a script").source;
            let compile = [None, Some("h"), Some(own.as_str()), Some("other")]
                .map(|hash| fx_library::needs_compile(hash, e.compiled.as_ref()));
            json!({
                "status": e.status().serial_name(),
                "open": e.open().iter().map(FxFinding::key).collect::<Vec<_>>(),
                "newer": e.newer(),
                "script": e.script().map(|s| s.card),
                "compile": compile,
            })
        }
        "without" => {
            json!({ "status": fx_library::status_without(Some(&reference(int(input, "code")))).serial_name() })
        }
        "capped" => {
            let cards: Vec<i32> = (1..=int(input, "n")).rev().collect();
            let (kept, past) = fx_library::capped(&cards);
            json!({ "kept": [kept.len(), index(&kept, 0), index(&kept, kept.len() - 1)], "past": past })
        }
        "fill" => {
            let c = card(field(input, "card"));
            json!({ "filled": FxCodec::encode(&fx_library::fill(&script(input), c.as_ref(), "the source")) })
        }
        "trust" => trusting(input),
        "samples" => samples(input),
        "marks" => json!({ "written": FxPlayed::decode(text_or_none(input, "text")).encode() }),
        "mark" => {
            let played = FxPlayed::decode(Some(text(input, "played")));
            let uses = uses(input);
            let m = played.mark(&uses, 99);
            let of = |u: &FxPlayedUse| json!(played.of(u.card, &u.script).map(|m| m.uses.to_string()));
            let all = [
                (900_000_002, "bbbbbbbbbbbb"),
                (900_000_002, "bbbbbbbbbbbb"),
                (900_000_001, "zz"),
                (900_000_001, " "),
                (900_000_003, "cccccccccccc"),
                (900_000_001, "aaaaaaaaaaaa"),
            ]
            .map(|(card, script)| of(&FxPlayedUse { card, script: script.to_string(), effect: String::new() }));
            json!({
                "marked": m.encode(),
                "unmarked": m.unmark(&uses).encode(),
                "below": played.unmark(&uses).encode(),
                "of": all,
            })
        }
        "near" => near(input),
        "uses" => {
            let tag = |t: &Value| FxTag {
                uid: text_of(&t[0]).parse().expect("a uid"),
                effect: Word::from(text_of(&t[1])),
                part: Word::from(text_of(&t[2])),
                link: None,
                script: Word::from(text_of(&t[3])),
                verified: false,
                memo: None,
            };
            let tags: Vec<Option<FxTag>> = list(input, "tags").iter().map(|t| (!t.is_null()).then(|| tag(t))).collect();
            let used = fx_trust::uses(tags.iter().map(Option::as_ref), |uid| (uid < 9).then_some(900_000_000 + uid));
            used.iter().map(|u| json!(format!("{} {} {}", u.card, u.script, u.effect))).collect()
        }
        op => asking(op, input),
    }
}

fn index(xs: &[i32], at: usize) -> usize {
    usize::try_from(xs[at]).expect("a card")
}

fn constants() -> Value {
    let named = |all: &[FxStatus]| {
        FxStatus::ENTRIES.iter().filter(|s| all.contains(s)).map(|s| s.serial_name()).collect::<Vec<_>>()
    };
    let words = |s: &FxStatus| format!("{} {} {}", s.serial_name(), s.usable(), s.words());
    let froms = [
        fx_asks::VIEWER,
        fx_asks::INSPECTOR,
        fx_asks::DUEL,
        fx_asks::PANE,
        fx_asks::COMBO,
        fx_asks::CHAT,
        fx_asks::STRESS,
        "other",
    ];
    let states = [fx_asks::ASKED, fx_asks::STARTED, fx_asks::WRITTEN, fx_asks::NOT_STARTED, "other"];
    json!({
        "fx_library.FOLDER": fx_library::FOLDER,
        "fx_library.CACHE": fx_library::CACHE,
        "fx_library.MOUNT": fx_library::MOUNT,
        "fx_library.MOST_SCRIPTS": fx_library::MOST_SCRIPTS,
        "fx_library.ASKED": fx_library::ASKED,
        "fx_library.PLAYED": fx_library::PLAYED,
        "fx_library.GOLDFISH": fx_library::GOLDFISH,
        "fx_library.names": [fx_library::js(7), fx_library::json(7), fx_library::review(7)],
        "fx_library.PERSON": fx_library::PERSON,
        "fx_library.AI": fx_library::AI,
        "fx_library.new": [FxReview::new(7).encode(), FxEntry::new(7).status().serial_name().to_string()],
        "fx_library.words": FxStatus::ENTRIES.iter().map(words).collect::<Vec<_>>(),
        "fx_trust.USED": named(&fx_trust::USED),
        "fx_trust.INERT": named(&fx_trust::INERT),
        "fx_asks.froms": froms.iter().flat_map(|f| [*f, fx_asks::from_words(f)]).collect::<Vec<_>>(),
        "fx_asks.states": states.iter().flat_map(|s| [*s, fx_asks::state_words(s)]).collect::<Vec<_>>(),
        "fx_asks.MOST_REQUESTS": fx_asks::MOST_REQUESTS,
        "fx_asks.REFUSED": fx_asks::REFUSED,
        "fx_asks.PROFILE": fx_asks::PROFILE,
        "fx_asks.WRITING_STARTS": fx_asks::WRITING_STARTS,
        "fx_asks.ASSUMED": fx_asks::ASSUMED,
        "fx_asks.MARK": fx_asks::MARK,
        "fx_asks.MOST": fx_asks::MOST,
        "fx_lints.TEXT_CHANGED": fx_lints::TEXT_CHANGED,
        "fx_lints.TYPES": fx_lints::TYPES,
        "fx_check.MOST_EFFECTS": fx_check::MOST_EFFECTS,
        "fx_check.MOST_DEPTH": fx_check::MOST_DEPTH,
        "fx_suggest.ENGINE_WORDS": fx_suggest::ENGINE_WORDS,
    })
}

fn trusting(input: &Value) -> Value {
    let entries: Vec<(i32, FxEntry)> =
        list(input, "entries").iter().map(|e| (int(e, "card"), entry(int(e, "card"), field(e, "entry")))).collect();
    let shelf: Vec<FxEntry> = entries.iter().map(|(_, e)| e.clone()).collect();
    let t = FxTrust::new(entries, FxPlayed::decode(Some(text(input, "played"))), Rc::new(canon));
    let codes = ints(input, "codes");
    let line = |c: &i32| {
        format!(
            "{} {} {} {} {} {}",
            t.status(*c).map_or("null", FxStatus::serial_name),
            t.trusted(*c),
            t.open_warnings(*c).len(),
            t.hash(*c).unwrap_or_else(|| "null".to_string()),
            t.played_by_you(*c),
            t.plays_itself(*c)
        )
    };
    let back: Vec<i32> = codes.iter().rev().copied().collect();
    json!({
        "each": codes.iter().map(line).collect::<Vec<_>>(),
        "cards": t.cards(),
        "book": t.book().cards(),
        "shelf": fx_library::book(&shelf, Rc::new(canon)).cards(),
        "library": [t.library(&codes), t.library(&back), t.library(&codes[3..]), t.library(&[])],
    })
}

fn asking(op: &str, input: &Value) -> Value {
    match op {
        "asked" => json!({ "written": FxAsked::decode(text_or_none(input, "text")).encode() }),
        "gate" => {
            let doc = doc(input);
            let card = field(input, "card").as_i64().map(|c| i32::try_from(c).expect("a card"));
            json!({
                "gate": doc.gate(card, text(input, "by")),
                "asked": card.is_some_and(|c| doc.of(c).is_some()),
            })
        }
        "go" => json!({ "doc": doc_json(doc(input).go(&request(input), text(input, "by")).as_ref()) }),
        "profile" => {
            let doc = doc(input);
            let crew = text(input, "crew");
            let (made, words) = doc.go_profile(&request(input), crew, int(input, "budget"));
            json!({ "doc": doc_json(made.as_ref()), "words": words, "spent": doc.spent_by(crew) })
        }
        "started" => json!({ "doc": doc(input).started(int(input, "card")).encode() }),
        "spent" => {
            let used = usage(field(input, "usage"));
            let after = doc(input).spent(int(input, "card"), &used, price(input), text_or_none(input, "model"));
            json!({ "doc": after.encode() })
        }
        "stopped" => json!({ "doc": doc(input).stopped(text(input, "request")).encode() }),
        "ask-words" => {
            let doc = doc(input);
            let ask = doc.of(int(input, "card"));
            let a = ask.expect("an ask");
            json!({
                "asked": fx_asks::asked_words(a),
                "spent": fx_asks::spent_words(a),
                "profile": fx_asks::by_profile(ask),
            })
        }
        "cost" => {
            let per = fx_asks::per_card(&doc(input), text_or_none(input, "model"));
            let e = fx_asks::estimate(size(input, "cards"), per, price(input));
            json!({
                "per": per.tokens,
                "measured": per.measured,
                "from": per.from,
                "tokens": e.tokens(),
                "usd": usd(e.usd),
                "words": fx_asks::cost_words(&e),
            })
        }
        "tokens" => json!({ "words": fx_asks::tokens(long(input, "n")) }),
        "meter" => {
            let mut meter =
                FxMeter::new(Usage { input: 5, output: 5, cache_read: 5, cache_write: 5, ..Usage::default() });
            list(input, "reads").iter().map(|u| usage_json(&meter.since(&usage(u)))).collect()
        }
        "offer" => offering(input),
        "read-offer" => json!({ "offer": FxOffer::read(text(input, "text")).map(|o| o.embed()) }),
        "opens" => {
            let p = fx_suggest::opens(int(input, "copies"), int(input, "size"), int(input, "hand"));
            json!({ "opens": bits(p) })
        }
        "engine" => {
            let group = |g: &Value| DeckGroup { id: text_of(&g[0]), name: text_of(&g[1]), color: 0, order: 0 };
            let assigned = |a: &Value| (CardId(text_of(&a[0]).parse().expect("a card")), text_of(&a[1]));
            let groups = DeckGroups {
                groups: list(input, "groups").iter().map(group).collect(),
                assignments: list(input, "assigned").iter().map(assigned).collect(),
                fitted: Vec::new(),
            };
            json!(fx_suggest::engine(&groups, canon))
        }
        "combo" => {
            let combo = Combo { name: String::new(), needs: texts(input, "needs"), steps: texts(input, "steps") };
            json!(fx_suggest::combo_cards(&combo, &fx_ref::cards()))
        }
        "suggest" => {
            let combos: Vec<Vec<i32>> = list(input, "combos")
                .iter()
                .map(|c| c.as_array().expect("cards").iter().map(int_of).collect())
                .collect();
            let (main, extra, engine) = (ints(input, "main"), ints(input, "extra"), ints(input, "engine"));
            let from = Suggesting { main: &main, extra: &extra, combos: &combos, engine: &engine };
            let picks = fx_suggest::of(from, |c| nth_status(c / 3 + c), canon, size(input, "limit"));
            picks.iter().map(|p| json!([p.card, p.why.name(), p.count, usd(p.opens), p.words()])).collect()
        }
        op => panic!("fx-library does not know {op:?}"),
    }
}

fn offering(input: &Value) -> Value {
    let about = Offered { id: text(input, "id"), what: text(input, "what"), deck: text_or_none(input, "deck") };
    let per = PerCard { tokens: long(input, "tokens"), measured: flag(input, "measured"), from: size(input, "from") };
    let o = FxOffer::of(about, &ints(input, "cards"), canon, nth_status, per, price(input));
    let request = kotlinx::encode(&o.request(88), &fx_library::JSON).expect("a request writes");
    json!({
        "embed": o.embed(),
        "words": o.words(|c| format!("Made-up {}", c - 900_000_000)),
        "request": request,
        "again": FxOffer::read(&format!("Some words\n{}\nmore", o.embed())).as_ref() == Some(&o),
    })
}
