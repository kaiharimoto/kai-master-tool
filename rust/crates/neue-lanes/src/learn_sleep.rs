//! `ai-sleep`, in the shapes `ParityAiSleep.kt` wrote Kotlin's answers.

use neue_core::ai::brain::brain_checks::BrainCheck;
use neue_core::ai::brain::brain_items::{self, BrainItem, BrainState, Known};
use neue_core::ai::brain::sleep::sleep::{self, Archived, BrainMarks, BrainView, Probes, SleepOp, SleepRecord};
use neue_core::ai::brain::sleep::sleep_answers::{self, Asked, Question, Reading};
use neue_core::ai::brain::sleep::sleeper::{self, Light};
use neue_core::ai::brain::sleep::{
    sleep_brief, sleep_find, sleep_gate, sleep_ops, sleep_probes, sleep_profile, sleep_recheck, sleep_suggest,
    sleep_words,
};
use neue_core::ai::evidence::ledger::Proven;
use neue_core::ai::playbook::playbook::{self, Kind, Play, Playbook};
use neue_core::ai::playbook::playbook_search::Position;
use neue_core::ai::providers::prices::Price;
use neue_core::ai::tool_spec::{self, ToolGroup};
use neue_core::ai::web::untrusted;
use neue_core::duel::ai::duel_guide;
use neue_core::json::{self, Object};
use neue_core::kotlinx::Typed;
use neue_core::stored::generated::SleepProfile;
use neue_parity::double_bits;
use serde_json::{Value, json};

use crate::learn::{asked, double_of, field, int, int_of, items, list, long_of, maybe, text, texts, texts_of};
use crate::learn_playbook::{after, book};
use crate::learn_proposals::{from_text, plain_text};

fn size(v: &Value) -> usize {
    usize::try_from(int_of(v)).expect("a size")
}

/// A list of stored classes, each as text.
fn all<T: Typed>(input: &Value, key: &str) -> Vec<T> {
    list(input, key).iter().map(from_text).collect()
}

fn written<T: Typed>(of: &[T]) -> Value {
    of.iter().map(|x| json!(plain_text(x))).collect()
}

/// A view as a question hands it over; a store it leaves out is `from`'s.
fn view_of(v: &Value, from: Option<&BrainView>) -> BrainView {
    let base = from.cloned().unwrap_or_else(|| BrainView::new(Playbook::new("")));
    let there = |key: &str| v.get(key).is_some();
    BrainView {
        book: if there("book") { book(v) } else { base.book },
        guide: if there("guide") { texts(v, "guide") } else { base.guide },
        ledger: if there("ledger") { all::<Proven>(v, "ledger") } else { base.ledger },
        marks: if there("marks") { from_text::<BrainMarks>(field(v, "marks")) } else { base.marks },
        archive: if there("archive") { all::<Archived>(v, "archive") } else { base.archive },
        checks: if there("checks") { all::<BrainCheck>(v, "checks") } else { base.checks },
        states: Vec::new(),
        sources: Vec::new(),
    }
}

/// The view's states, sources and items, read as the app reads them.
pub(crate) fn read(v: &BrainView) -> (BrainView, Vec<BrainItem>) {
    let known = Known { prints: &[], checks: &v.checks, ai_scripts: &|_| Vec::new(), inert: &|_| false };
    let mut found = brain_items::of(&v.book, &known);
    found.extend(brain_items::guide(&v.guide, &v.ledger));
    let mut states: Vec<(String, BrainState)> = Vec::new();
    for i in &found {
        match states.iter_mut().find(|(id, _)| *id == i.id) {
            Some((_, s)) => *s = i.state,
            None => states.push((i.id.clone(), i.state)),
        }
    }
    let sources = v.book.entries.iter().map(|p| (format!("p:{}", p.id), brain_items::source_of(p))).collect();
    (BrainView { states, sources, ..v.clone() }, found)
}

fn asked_view(input: &Value) -> (BrainView, Vec<BrainItem>) {
    read(&view_of(field(input, "view"), None))
}

/// A view against the one it was made from: only the stores that are not as they were.
fn moved(from: &BrainView, v: &BrainView) -> Value {
    let mut out = serde_json::Map::new();
    let mut put = |key: &str, same: bool, value: Value| {
        if !same {
            out.insert(key.to_string(), value);
        }
    };
    put("book", plain_text(&from.book) == plain_text(&v.book), after(&from.book, &v.book));
    put("guide", from.guide == v.guide, json!(v.guide));
    put("ledger", from.ledger == v.ledger, written(&v.ledger));
    put("marks", plain_text(&from.marks) == plain_text(&v.marks), json!(plain_text(&v.marks)));
    put("archive", from.archive == v.archive, written(&v.archive));
    put("checks", from.checks == v.checks, written(&v.checks));
    Value::Object(out)
}

fn result(from: &BrainView, r: &Result<BrainView, String>) -> Value {
    match r {
        Ok(v) => moved(from, v),
        Err(why) => json!(why),
    }
}

fn state(word: &str) -> BrainState {
    *BrainState::ENTRIES.iter().find(|s| s.word() == word).unwrap_or_else(|| panic!("no state {word}"))
}

fn object(v: &Value) -> Object {
    match json::parse(&v.to_string()) {
        Ok(json::Element::Object(o)) => o,
        _ => panic!("no object {v}"),
    }
}

pub fn ai_sleep(input: &Value) -> Value {
    asked(input, answer)
}

fn answer(input: &Value) -> Value {
    match text(input, "op") {
        op @ ("paths" | "revs" | "marks" | "archives" | "record") => stored(op, input),
        op @ ("propose" | "lastCovering" | "weights" | "contents" | "plan" | "restates") => found(op, input),
        op @ ("hold" | "typed" | "judge") => gate(op, input),
        op @ ("apply" | "undo") => ops(op, input),
        op @ ("draw" | "positions" | "forwards" | "score" | "cue") => probes(op, input),
        op @ ("light" | "keep") => sleeps(op, input),
        op @ ("questions" | "grades" | "shown" | "fixed" | "pairs" | "estimates" | "readings") => answers(op, input),
        op @ ("spec" | "clusters" | "cluster" | "labels" | "reads" | "distils") => brief(op, input),
        op @ ("summaries" | "opWords" | "suggests" | "profiles") => words(op, input),
        "neutralise" => {
            let one = |t: &String| json!([untrusted::neutralise(t), untrusted::wrap("a page", t)]);
            texts(input, "texts").iter().map(one).collect()
        }
        "sources" => {
            let mut out: Vec<String> = texts(input, "sources").iter().map(|s| untrusted::source(s)).collect();
            out.push(untrusted::TAG.to_string());
            json!(out)
        }
        op => panic!("no op {op}"),
    }
}

fn stored(op: &str, input: &Value) -> Value {
    let one = |id: &String| {
        json!([
            sleep::dir(id),
            sleep::marks_path(id),
            sleep::archive_path(id),
            sleep::record_path(id, 3),
            sleep::sleeps_path(id)
        ])
    };
    match op {
        "paths" => texts(input, "ids").iter().map(one).collect(),
        "revs" => book(input).entries.iter().map(|p| json!(sleep::rev(p))).collect(),
        "marks" => list(input, "texts")
            .iter()
            .map(|t| json!(sleep::read_marks(t.as_str()).map(|m| sleep::write_marks(&m).expect("it writes"))))
            .collect(),
        "archives" => list(input, "texts")
            .iter()
            .map(|t| json!(sleep::read_archive(t.as_str()).map(|a| sleep::write_archive(&a).expect("it writes"))))
            .collect(),
        _ => json!(sleep::read_record(maybe(input, "text")).map(|r| sleep::write_record(&r).expect("it writes"))),
    }
}

fn found(op: &str, input: &Value) -> Value {
    match op {
        "propose" => {
            let (v, _) = asked_view(input);
            written(&sleep_find::propose(&v, long_of(field(input, "now")), int(input, "from")))
        }
        "lastCovering" => {
            let warm = playbook::read(maybe(input, "warm"), "").expect("a playbook");
            let warm: Vec<&Play> = warm.entries.iter().collect();
            book(input).entries.iter().map(|p| json!(sleep_find::last_covering(p, &warm))).collect()
        }
        "weights" => {
            let plays = book(input).entries;
            let now = long_of(field(input, "now"));
            let states = BrainState::ENTRIES.iter().map(|s| Some(*s)).chain([None]);
            states
                .map(|s| {
                    let mut out = vec![sleep_find::weight(s)];
                    for p in &plays {
                        let of = |w: &Value| sleep_find::importance(p, s, w.as_str(), now);
                        out.extend(list(input, "sources").iter().map(of));
                    }
                    json!(out)
                })
                .collect()
        }
        "contents" => book(input).entries.iter().map(|p| json!(sleep_find::content(p))).collect(),
        "plan" => {
            let mut v = view_of(field(input, "view"), None);
            let states = field(input, "states").as_object().expect("states");
            v.states = states.iter().map(|(id, s)| (id.clone(), state(s.as_str().expect("a word")))).collect();
            let (kept, left) = sleep_recheck::plan(&v);
            json!([kept.iter().map(|p| &p.id).collect::<Vec<_>>(), left])
        }
        _ => {
            let v = view_of(field(input, "view"), None);
            written(&sleep_recheck::ops(&v, &all::<BrainCheck>(input, "records"), int(input, "from")))
        }
    }
}

fn gate(op: &str, input: &Value) -> Value {
    match op {
        "hold" => {
            let (before, _) = read(&view_of(field(input, "before"), None));
            let (after, its) = read(&view_of(field(input, "change"), Some(&before)));
            let probes: Probes = from_text(field(input, "probes"));
            let breaches = sleep_gate::hold(&before, &after, &probes, &its);
            breaches.iter().map(|b| json!([b.rule, b.id, b.words])).collect()
        }
        "typed" => {
            let (v, _) = read(&view_of(field(input, "before"), None));
            let mut before = v.clone();
            before.states.push(("p:line-0".to_string(), BrainState::Said));
            before.states.push(("g:x".to_string(), BrainState::Said));
            let one = |t: &Value| {
                let id = t[0].as_str().expect("an id");
                let mut after = v.clone();
                after.states.retain(|(x, _)| x != id);
                after.states.extend(t[1].as_str().map(|w| (id.to_string(), state(w))));
                let breaches = sleep_gate::hold(&before, &after, &Probes::default(), &[]);
                json!(breaches.iter().map(ToString::to_string).collect::<Vec<_>>())
            };
            list(input, "typed").iter().map(one).collect()
        }
        _ => {
            let (v, _) = asked_view(input);
            let probes: Probes = from_text(field(input, "probes"));
            let judged = sleep_gate::judge(&v, &all::<SleepOp>(input, "ops"), &probes, int(input, "sleep"), &read);
            judged.iter().map(|o| json!([o.n, o.status, o.refused])).collect()
        }
    }
}

fn ops(op: &str, input: &Value) -> Value {
    let (v, _) = asked_view(input);
    let change: SleepOp = from_text(field(input, "change"));
    if op == "undo" {
        return result(&v, &sleep_ops::undo(&v, &change));
    }
    let kept = sleep_ops::apply(&v, &change, int(input, "sleep"), long_of(field(input, "now")));
    let back = kept.as_ref().ok().map(|k| result(&v, &sleep_ops::undo(k, &change)));
    json!([result(&v, &kept), back, result(&v, &sleep_ops::undo(&v, &change))])
}

fn probes(op: &str, input: &Value) -> Value {
    match op {
        "draw" => {
            let (v, its) = asked_view(input);
            let drawn = sleep_probes::draw(&v, &its);
            json!([plain_text(&drawn), drawn.size()])
        }
        "positions" => book(input).entries.iter().map(|p| json!(plain_text(&sleep_probes::position(p)))).collect(),
        "forwards" => {
            let v = view_of(field(input, "view"), None);
            texts(input, "ids").iter().map(|id| json!(sleep_probes::forward_item(&v, id))).collect()
        }
        "score" => {
            let (v, its) = asked_view(input);
            let probes: Probes = from_text(field(input, "probes"));
            json!([
                plain_text(&sleep_probes::score(&v, &its, &probes)),
                probes.table.iter().map(|p| sleep_probes::table(&v, p)).collect::<Vec<_>>(),
                probes.chat.iter().map(|p| sleep_probes::chat(&v, &its, p)).collect::<Vec<_>>()
            ])
        }
        _ => {
            let b = book(input);
            assert_eq!(int_of(&list(input, "budgets")[0]), duel_guide::PLAYBOOK_BUDGET);
            let one = |h: &Value| {
                let at = Position { hand: texts_of(h), ..Position::default() };
                let block = |n: &Value| json!(duel_guide::playbook(&b, &at, int_of(n), None));
                list(input, "budgets").iter().map(block).collect::<Value>()
            };
            list(input, "hands").iter().map(one).collect()
        }
    }
}

fn sleeps(op: &str, input: &Value) -> Value {
    let (v, its) = asked_view(input);
    let now = long_of(field(input, "now"));
    if op == "light" {
        let records = all::<BrainCheck>(input, "records");
        let of = Light {
            n: 2,
            deck: "deck-1",
            now,
            deck_print: "deck-print",
            rechecked: &records,
            recheck_left: int(input, "left"),
        };
        return json!(sleep::write_record(&sleeper::light(&of, &v, &its, &read).expect("a sleep")).expect("it writes"));
    }
    let change: SleepOp = from_text(field(input, "change"));
    let probes: Probes = from_text(field(input, "probes"));
    result(&v, &sleeper::keep(&v, &its, &change, &probes, (2, now), &read))
}

/// Each question's asks: before's marks, then after's: `y` right, `n` wrong, `-` not answered.
fn marked(marks: &[String]) -> Vec<Asked> {
    let mut out = Vec::new();
    for (i, m) in marks.iter().enumerate() {
        for (side, of) in m.split('/').zip([sleep_answers::BEFORE, sleep_answers::AFTER]) {
            out.extend(side.chars().zip(0..).map(|(c, k)| Asked {
                question: format!("q{i}"),
                side: of.to_string(),
                k,
                answered: c != '-',
                pass: c == 'y',
            }));
        }
    }
    out
}

fn answers(op: &str, input: &Value) -> Value {
    match op {
        "questions" => written(&sleep_answers::draw(&view_of(field(input, "view"), None))),
        "grades" => {
            let q: Question = from_text(field(input, "question"));
            texts(input, "said").iter().map(|s| json!(sleep_answers::grade(&q, s))).collect()
        }
        "shown" => {
            let (v, its) = asked_view(input);
            let q = Question {
                id: "q".to_string(),
                item: "p:line-1".to_string(),
                kind: "needs".to_string(),
                text: "Which?".to_string(),
                answers: Vec::new(),
            };
            let queries = texts(input, "queries");
            json!([
                list(input, "budgets").iter().map(|n| sleep_answers::core(&v, size(n))).collect::<Vec<_>>(),
                queries.iter().map(|x| sleep_answers::search(&v, &its, x, 5)).collect::<Vec<_>>(),
                sleep_answers::search(&v, &its, "", 2),
                sleep_answers::message(&v, &its, &q),
                sleep_answers::core(&v, 6_000),
                q.text
            ])
        }
        "fixed" => json!([
            sleep_answers::MOST,
            sleep_answers::ASKS,
            double_bits(sleep_answers::MARGIN),
            sleep_answers::ENOUGH,
            sleep_answers::TOKENS_IN,
            sleep_answers::TOKENS_OUT,
            sleep_answers::SYSTEM,
            sleep_answers::key(12, sleep_answers::BEFORE, 1),
            sleep_answers::key(0, sleep_answers::AFTER, 0),
            sleep_probes::TOP,
            sleep_recheck::LINES,
            sleep_suggest::NEW,
            sleep_suggest::WEEK,
            sleep_find::COLD_AFTER_DAYS,
            sleep_find::DAY,
            [
                sleep::COOL,
                sleep::MERGE,
                sleep::RESTATE,
                sleep::REWORD,
                sleep::DISTIL,
                sleep::CODE,
                sleep::AI,
                sleep::PROPOSED,
                sleep::KEPT,
                sleep::UNDONE,
                sleep::REFUSED,
                sleep::LIGHT,
                sleep::STANDARD,
                sleep::DEEP,
                sleep_answers::PASSED,
                sleep_answers::WORSE,
                sleep_answers::UNDERPOWERED
            ]
        ]),
        "pairs" => {
            let r = sleep_answers::read(&marked(&texts(input, "marks")));
            json!([plain_text(&r), sleep_answers::words(&r)])
        }
        "estimates" => {
            let p: Vec<f64> = list(input, "price").iter().map(double_of).collect();
            let price =
                Price { input: p[0], output: p[1], cache_read: p[2], cache_write: p[3], above: None, beyond: None };
            let one = |n: &Value| {
                let n = size(n);
                let of = |price, batched| sleep_answers::estimate(n, price, batched).map(double_bits);
                json!([of(Some(&price), false), of(Some(&price), true), of(None, true), sleep_answers::calls(n)])
            };
            list(input, "questions").iter().map(one).collect()
        }
        _ => all::<Reading>(input, "readings").iter().map(|r| json!(sleep_answers::words(r))).collect(),
    }
}

fn brief(op: &str, input: &Value) -> Value {
    match op {
        "spec" => json!([
            sleep_brief::SPEC.name,
            sleep_brief::SPEC.description,
            tool_spec::schema_text(&sleep_brief::SPEC.schema),
            if sleep_brief::SPEC.group == ToolGroup::Meta { "META" } else { "another" },
            sleep_brief::SYSTEM,
            sleep_brief::TOOL,
            double_bits(sleep_brief::CARDS_ALIKE),
            double_bits(sleep_brief::TITLES_ALIKE),
            sleep_brief::DISTIL_FROM
        ]),
        "clusters" => {
            let (v, _) = asked_view(input);
            let one =
                |g: &Vec<&Play>| json!([g.iter().map(|p| &p.id).collect::<Vec<_>>(), sleep_brief::cluster(&v, g)]);
            sleep_brief::clusters(&v).iter().map(one).collect()
        }
        "cluster" => {
            let (v, _) = asked_view(input);
            let group = book(input).entries;
            json!(sleep_brief::cluster(&v, &group.iter().collect::<Vec<_>>()))
        }
        "labels" => {
            let mut v = BrainView::new(Playbook::new("d"));
            v.ledger = all(input, "ledger");
            let mut one = |g: &Value| {
                v.guide = texts_of(g);
                let of = |(l, of): &(String, Vec<String>)| json!([l, of, sleep_brief::label(l, of)]);
                sleep_brief::labels(&v).iter().map(of).collect::<Value>()
            };
            list(input, "guides").iter().map(&mut one).collect()
        }
        "reads" => {
            let group = book(input).entries;
            let group: Vec<&Play> = group.iter().collect();
            let one = |i: &Value| json!(sleep_brief::read(&object(i), &group, 4).map(|o| plain_text(&o)));
            list(input, "inputs").iter().map(one).collect()
        }
        _ => {
            let entries = texts(input, "entries");
            let one = |i: &Value| json!(sleep_brief::read_distil(&object(i), &entries, 5).map(|o| plain_text(&o)));
            list(input, "inputs").iter().map(one).collect()
        }
    }
}

fn words(op: &str, input: &Value) -> Value {
    match op {
        "summaries" => all::<SleepRecord>(input, "records").iter().map(|r| json!(sleep_words::summary(r))).collect(),
        "opWords" => {
            let one = |o: &SleepOp| json!([sleep_words::op(o), sleep_words::status(o)]);
            all::<SleepOp>(input, "ops").iter().map(one).collect()
        }
        "suggests" => {
            let one = |v: &Value| {
                let v = items(v);
                let last: Option<SleepRecord> = v[0].as_str().map(|_| from_text(&v[0]));
                let mut b = Playbook::new("d");
                b.entries = (0..size(&v[1]))
                    .map(|i| Play { updated_at: long_of(&v[2]), ..Play::new(&format!("card-{i}"), Kind::Card, "t") })
                    .collect();
                let of = |p: &String| sleep_suggest::why(last.as_ref(), &b, p, long_of(&v[3]));
                json!(texts(input, "prints").iter().map(of).collect::<Vec<_>>())
            };
            list(input, "asked").iter().map(one).collect()
        }
        _ => {
            let mut out = vec![json!(sleep_profile::MAX_MINUTES), json!(sleep_profile::EFFORTS)];
            out.extend(all::<SleepProfile>(input, "profiles").iter().map(|p| {
                let mut of = vec![
                    json!(sleep_profile::words(p, "")),
                    json!(sleep_profile::words(p, "My plan")),
                    json!(sleep_profile::refusal(p, true)),
                    json!(sleep_profile::refusal(p, false)),
                ];
                let spent = list(input, "spent");
                of.extend(spent.iter().map(|s| json!(sleep_profile::cap_reached(p, double_of(s)))));
                Value::Array(of)
            }));
            Value::Array(out)
        }
    }
}
