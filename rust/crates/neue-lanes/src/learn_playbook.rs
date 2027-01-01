//! `ai-playbook`, in the shapes `ParityAiPlaybook.kt` wrote Kotlin's answers.

use neue_core::ai::memory::memory_review::MemoryChange;
use neue_core::ai::playbook::line_hints;
use neue_core::ai::playbook::playbook::{self, Confidence, Going, Kind, Play, Playbook, Source, Step};
use neue_core::ai::playbook::playbook_edits::{self, Draft, Outcome};
use neue_core::ai::playbook::playbook_ids;
use neue_core::ai::playbook::playbook_names::{self, Read};
use neue_core::ai::playbook::playbook_review;
use neue_core::ai::playbook::playbook_search::{self, Asked, ByState, Position};
use neue_core::ai::vision::name_match;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Typed};
use neue_parity::double_bits;
use serde_json::{Value, json};

use crate::learn::{
    asked, field, flag, int, int_of, items, list, maybe, pairs, text, text_map, texts, texts_of, units,
};

const NOW: i64 = 1_800_000_000_000;

/// A stored class as JSON, its defaults left out.
pub fn plain<T: Typed>(value: &T) -> Value {
    serde_json::from_str(&kotlinx::encode(value, &Config::DEFAULT).expect("it writes")).expect("it is JSON")
}

/// The playbook a question hands over.
pub fn book(input: &Value) -> Playbook {
    playbook::read(Some(text(input, "book")), "").expect("a question's playbook reads")
}

fn written(b: &Playbook) -> String {
    playbook::write(b).expect("a playbook writes")
}

/// A playbook against the one it was made from: its ids, and each entry that is not as it was.
pub fn after(from: &Playbook, b: &Playbook) -> Value {
    json!({
        "deck": b.deck_id,
        "ids": b.entries.iter().map(|e| &e.id).collect::<Vec<_>>(),
        "next": b.next,
        "forwards": b.forwards.0.iter().map(|(k, v)| (k.clone(), json!(v))).collect::<serde_json::Map<_, _>>(),
        "moved": b.entries.iter().filter(|e| !from.entries.contains(e)).map(plain).collect::<Vec<_>>(),
    })
}

fn outcome(from: &Playbook, o: &Outcome) -> Value {
    let mut out = after(from, &o.book);
    out["said"] = json!(o.said);
    out["changed"] = json!(o.changed);
    out["message"] = json!(units(&o.message()));
    out
}

fn step_json(s: &Step) -> Value {
    json!({ "card": s.card, "action": s.action, "result": s.result })
}

fn source_json(s: &Source) -> Value {
    json!({ "ref": s.ref_, "note": s.note })
}

fn named<T: Copy>(names: &[&str], entries: &[T], name: Option<&str>) -> Option<T> {
    name.map(|n| entries[names.iter().position(|x| *x == n).unwrap_or_else(|| panic!("no value {n}"))])
}

fn kind_of(v: &Value, key: &str) -> Option<Kind> {
    named(Kind::NAMES, Kind::ENTRIES, maybe(v, key))
}

pub fn draft_of(v: &Value) -> Draft {
    let words = |key: &str| maybe(v, key).map(str::to_string);
    let all = |key: &str| v.get(key).map(texts_of);
    Draft {
        kind: kind_of(v, "kind"),
        title: words("title"),
        body: words("body"),
        cards: all("cards"),
        needs: all("needs"),
        steps: v.get("steps").map(|s| {
            let one = |x: &Value| Step {
                card: text(x, "card").to_string(),
                action: text(x, "action").to_string(),
                result: text(x, "result").to_string(),
            };
            items(s).iter().map(one).collect()
        }),
        end_board: words("endBoard"),
        through: all("through"),
        weak_to: all("weakTo"),
        situation: words("situation"),
        choice: words("choice"),
        why: words("why"),
        against: words("against"),
        going: named(Going::NAMES, Going::ENTRIES, maybe(v, "going")),
        sources: v.get("sources").map(|s| {
            let one = |x: &Value| Source { ref_: text(x, "ref").to_string(), note: text(x, "note").to_string() };
            items(s).iter().map(one).collect()
        }),
        confidence: named(Confidence::NAMES, Confidence::ENTRIES, maybe(v, "confidence")),
        against_id: words("againstId"),
    }
}

pub fn draft_json(d: &Draft) -> Value {
    let all = [
        ("kind", d.kind.map(|k| json!(k.serial_name()))),
        ("title", d.title.as_ref().map(|x| json!(x))),
        ("body", d.body.as_ref().map(|x| json!(x))),
        ("cards", d.cards.as_ref().map(|x| json!(x))),
        ("needs", d.needs.as_ref().map(|x| json!(x))),
        ("steps", d.steps.as_ref().map(|x| x.iter().map(step_json).collect())),
        ("endBoard", d.end_board.as_ref().map(|x| json!(x))),
        ("through", d.through.as_ref().map(|x| json!(x))),
        ("weakTo", d.weak_to.as_ref().map(|x| json!(x))),
        ("situation", d.situation.as_ref().map(|x| json!(x))),
        ("choice", d.choice.as_ref().map(|x| json!(x))),
        ("why", d.why.as_ref().map(|x| json!(x))),
        ("against", d.against.as_ref().map(|x| json!(x))),
        ("going", d.going.map(|g| json!(g.serial_name()))),
        ("sources", d.sources.as_ref().map(|x| x.iter().map(source_json).collect())),
        ("confidence", d.confidence.map(|c| json!(c.serial_name()))),
        ("againstId", d.against_id.as_ref().map(|x| json!(x))),
    ];
    Value::Object(all.into_iter().filter_map(|(k, v)| v.map(|v| (k.to_string(), v))).collect())
}

fn read_json(r: &Read) -> Value {
    match r {
        Read::Exact { written, name } => json!({ "exact": name, "written": written }),
        Read::Resolved { written, name } => json!({ "resolved": name, "written": written }),
        Read::Unknown { written, nearest } => json!({ "unknown": nearest, "written": written }),
    }
}

/// `every.firstOrNull { it.equals(x, ignoreCase = true) }`.
fn printed(every: &[String], upto: usize) -> impl Fn(&str) -> Option<String> + '_ {
    move |x| every.iter().take(upto).find(|n| kotlin::lowercase(n) == kotlin::lowercase(x)).cloned()
}

fn position(v: &Value) -> Position {
    Position {
        hand: texts(v, "hand"),
        mine: texts(v, "mine"),
        theirs: texts(v, "theirs"),
        first: field(v, "first").as_bool(),
        against: maybe(v, "against").map(str::to_string),
    }
}

fn shown(found: &(String, usize)) -> Value {
    let (words, more) = found;
    let heads: Vec<&str> =
        words.lines().filter(|l| l.starts_with('[')).map(|l| l.split_once(" ·").map_or(l, |(head, _)| head)).collect();
    let all: Vec<char> = words.chars().collect();
    let end: String = all[all.len().saturating_sub(12)..].iter().collect();
    json!([units(words), heads, end, more])
}

fn relevant(input: &Value) -> Value {
    let b = book(input);
    let ids = input.get("by").map(|by| text_map(field(by, "ids"))).unwrap_or_default();
    let key = |name: &str| {
        let n = playbook_search::norm(name);
        ids.iter().find(|(k, _)| *k == n).map_or(n.clone(), |(_, id)| id.clone())
    };
    let states = input.get("by").map(|by| text_map(field(by, "states"))).unwrap_or_default();
    let cold = input.get("by").map(|by| texts(by, "cold")).unwrap_or_default();
    let by = input.get("by").map(|_| ByState { key: &key, states: &states, cold: &cold });
    let seats = list(input, "seats").iter().map(|seat| {
        let at = position(seat);
        let of = |budget: &Value| shown(&playbook_search::relevant(&b, &at, int_of(budget), by.as_ref()));
        list(input, "budgets").iter().map(of).collect::<Value>()
    });
    seats.collect()
}

fn stored(input: &Value) -> Value {
    match playbook::read(maybe(input, "text"), "asked") {
        None => Value::Null,
        Some(b) => json!({
            "written": written(&b),
            "size": b.size(),
            "entries": b.entries.iter().map(|p| {
                json!([p.trust().word(), p.checked(), p.unchecked(), p.all_cards(), playbook::line_print(p)])
            }).collect::<Vec<_>>(),
        }),
    }
}

fn searched(input: &Value) -> Value {
    let b = book(input);
    let one = |q: &Value| {
        let cards = texts(q, "cards");
        let page = playbook_search::page(
            &b,
            &Asked {
                query: text(q, "query"),
                kind: kind_of(q, "kind"),
                cards: &cards,
                source: maybe(q, "source"),
                from: int(q, "from"),
                limit: int(q, "limit"),
            },
        );
        let hits = page.hits.iter().map(|h| json!([h.play.id, double_bits(h.score)])).collect::<Vec<_>>();
        json!({ "from": page.from, "total": page.total, "hits": hits })
    };
    list(input, "asked").iter().map(one).collect()
}

fn names(input: &Value) -> Value {
    let every = texts(input, "all");
    let (near, whole) = (texts(input, "near"), flag(input, "whole"));
    let all = || if whole { every.clone() } else { Vec::new() };
    let one = |w: &String| read_json(&playbook_names::read(w, &printed(&every, 3), &near, &all));
    texts(input, "written").iter().map(one).collect()
}

fn matched(input: &Value) -> Value {
    let one = |(r, n): &(String, String)| {
        json!([
            name_match::normal(r),
            name_match::normal(n),
            name_match::distance(r, n),
            double_bits(name_match::score(r, n))
        ])
    };
    let mut out: Vec<Value> = pairs(input, "pairs").iter().map(one).collect();
    out.push(json!([double_bits(name_match::SURE)]));
    Value::Array(out)
}

fn hints(input: &Value) -> Value {
    let codes = field(input, "codes");
    let same: Vec<(i32, i32)> = list(input, "same").iter().map(|p| (int_of(&p[0]), int_of(&p[1]))).collect();
    let by_name = |n: &str| codes.get(n).map(int_of);
    let canonical = |c: i32| same.iter().find(|(k, _)| *k == c).map_or(c, |(_, v)| *v);
    line_hints::of(&book(input), &by_name, &canonical, flag(input, "checkedOnly"))
        .iter()
        .map(|h| json!([h.needs, h.cards, h.sure]))
        .collect()
}

/// What a lesson wrote in a playbook, taken together, and taken back.
fn reviewed(input: &Value) -> Value {
    let books: Vec<Playbook> =
        texts(input, "books").iter().map(|b| playbook::read(Some(b), "").expect("it reads")).collect();
    let steps: Vec<MemoryChange> =
        books.windows(2).filter_map(|two| playbook_review::change(&two[0], &two[1]).expect("written")).collect();
    let told = |c: &MemoryChange| {
        let lines: Vec<String> = c.added.iter().map(|e| playbook_review::line(e)).collect();
        json!([c.path, c.added, c.removed, lines])
    };
    let nets: Vec<Option<MemoryChange>> = (1..=steps.len())
        .flat_map(|n| {
            let to = |now: Option<&Playbook>| playbook_review::net("made-up", &steps[..n], now).expect("written");
            books.iter().map(Some).chain([None]).map(to).collect::<Vec<_>>()
        })
        .collect();
    let backs = steps.iter().chain(nets.iter().flatten()).flat_map(|c| {
        let one = |now: &Playbook| {
            let back = playbook_review::revert(now, c, NOW);
            json!([written(&back.book), back.left.iter().map(|p| p.id.clone()).collect::<Vec<_>>()])
        };
        books.iter().map(one).collect::<Vec<_>>()
    });
    let paths =
        ["playbooks/a.json", "playbooks/a.md", "guides/a.json", "playbooks/.json"].map(playbook_review::is_path);
    json!([
        steps.iter().map(told).collect::<Vec<_>>(),
        nets.iter().map(|c| c.as_ref().map(told)).collect::<Vec<_>>(),
        backs.collect::<Vec<_>>(),
        paths,
        playbook_review::line("not an entry")
    ])
}

/// `ai-playbook`.
pub fn ai_playbook(input: &Value) -> Value {
    asked(input, answer)
}

#[allow(clippy::too_many_lines)]
fn answer(input: &Value) -> Value {
    match text(input, "op") {
        "read" => stored(input),
        "print" => json!(playbook::line_print(&book(input).entries[0])),
        "entry" => {
            let b = book(input);
            let one = |id: &String| json!([b.entry(id).map(|e| &e.id), b.forward(id)]);
            texts(input, "ids").iter().map(one).collect()
        }
        "defaults" => {
            let all = Config { encode_defaults: true, ..Config::DEFAULT };
            json!([
                kotlinx::encode(&Playbook::new("d"), &all).expect("it writes"),
                kotlinx::encode(&Play::new("line-1", Kind::Line, "A line"), &all).expect("it writes")
            ])
        }
        "with" => {
            let b = book(input);
            let plays = playbook::read(maybe(input, "play"), "").expect("plays").entries;
            plays.iter().map(|p| after(&b, &b.with(p))).collect()
        }
        "words" => {
            let one = |w: &Value| {
                let w = w.as_str();
                json!([Kind::of(w).map(Kind::serial_name), Going::of(w).serial_name(), Confidence::of(w).serial_name()])
            };
            list(input, "words").iter().map(one).collect()
        }
        "paths" => {
            let mut out = vec![playbook::DIR.to_string()];
            out.extend(texts(input, "ids").iter().map(|id| playbook::path(id)));
            out.extend([playbook::ENGINE, playbook::MAPPER, playbook::GOLDFISH].map(str::to_string));
            json!(out)
        }
        "addEach" => {
            let (b, sourced) = (book(input), flag(input, "sourced"));
            let one = |d: &Value| outcome(&b, &playbook_edits::add(&b, &[draft_of(d)], NOW, sourced));
            list(input, "drafts").iter().map(one).collect()
        }
        "add" => {
            let b = book(input);
            let drafts: Vec<Draft> = list(input, "drafts").iter().map(draft_of).collect();
            outcome(&b, &playbook_edits::add(&b, &drafts, NOW, true))
        }
        "overflow" => list(input, "drafts").iter().map(|d| json!(playbook_edits::overflow(&draft_of(d)))).collect(),
        "fromModel" => {
            let (made, why) = playbook_edits::from_model(&draft_of(field(input, "draft")));
            json!([draft_json(&made), why])
        }
        "fromPerson" => {
            let kept: Vec<Source> =
                texts(input, "kept").into_iter().map(|ref_| Source { ref_, note: String::new() }).collect();
            let (made, why) =
                playbook_edits::from_person(&draft_of(field(input, "draft")), &texts(input, "said"), &kept, &|_| false);
            json!([draft_json(&made), why])
        }
        "review" => reviewed(input),
        "update" => {
            let (b, sourced) = (book(input), flag(input, "sourced"));
            let one = |u: &Value| {
                let id = u[0].as_str().expect("an id");
                outcome(&b, &playbook_edits::update(&b, id, &draft_of(&u[1]), NOW, sourced))
            };
            list(input, "updates").iter().map(one).collect()
        }
        "merge" => {
            let b = book(input);
            let one = |f: &Value| outcome(&b, &playbook_edits::merge(&b, text(f, "keep"), &texts(f, "fold"), NOW));
            list(input, "folds").iter().map(one).collect()
        }
        "remove" => {
            let b = book(input);
            texts(input, "ids").iter().map(|id| outcome(&b, &playbook_edits::remove(&b, id))).collect()
        }
        "unprove" => {
            let b = book(input);
            let one = |p: &Value| after(&b, &playbook_edits::unprove_stale(&b, &texts_of(p)));
            list(input, "prints").iter().map(one).collect()
        }
        "same" => pairs(input, "pairs").iter().map(|(a, b)| json!(playbook_edits::same(a, b))).collect(),
        "ids" => {
            let entries = book(input).entries;
            let mine: Vec<_> = entries.iter().map(|p| (playbook_ids::of(p, 7), playbook_ids::apart(p))).collect();
            let new = mine.iter().map(|(new, apart)| {
                json!([new, apart, playbook_ids::shared(new), playbook_ids::plain(new), playbook_ids::plain(apart)])
            });
            let old = entries.iter().map(|p| {
                let same = entries.iter().map(|q| {
                    let q = Play { id: "x".into(), updated_at: 1, confidence: Confidence::Shown, ..q.clone() };
                    playbook_ids::same(p, &q)
                });
                json!(std::iter::once(playbook_ids::shared(&p.id)).chain(same).collect::<Vec<_>>())
            });
            new.chain(old).collect()
        }
        "caps" => json!([
            playbook_edits::BODY_CAP,
            playbook_edits::FIELD_CAP,
            playbook_edits::STEPS_CAP,
            playbook_search::COMPACT_BODY
        ]),
        "refusal" => {
            let one = |p: &Play| json!([playbook_edits::refusal(p, true), playbook_edits::refusal(p, false)]);
            book(input).entries.iter().map(one).collect()
        }
        "readName" => names(input),
        "startsWords" => {
            let one = |p: &Value| {
                let (words, name) = (texts_of(&p[0]), texts_of(&p[1]));
                let words: Vec<&str> = words.iter().map(String::as_str).collect();
                let name: Vec<&str> = name.iter().map(String::as_str).collect();
                json!(playbook_names::starts_words(&words, &name))
            };
            list(input, "pairs").iter().map(one).collect()
        }
        "applyNames" => {
            let every = texts(input, "all");
            let all = || every.clone();
            let read = |w: &str| playbook_names::read(w, &printed(&every, every.len()), &every, &all);
            let (made, reads) = playbook_names::apply(&draft_of(field(input, "draft")), &read);
            json!({
                "draft": draft_json(&made),
                "reads": reads.iter().map(read_json).collect::<Vec<_>>(),
                "words": playbook_names::words(&reads),
            })
        }
        "unknownNames" => {
            let every = texts(input, "all");
            let is_card = |n: &str| every.iter().any(|e| e == n);
            book(input).entries.iter().map(|p| json!(playbook_names::unknown(p, &is_card))).collect()
        }
        "nameMatch" => matched(input),
        "best" => {
            let limit = usize::try_from(int(input, "limit")).expect("a limit");
            let found = name_match::best(text(input, "read"), &texts(input, "names"), limit);
            found.iter().map(|s| json!([s.name, double_bits(s.score)])).collect()
        }
        "norm" => texts(input, "texts").iter().map(|t| json!(playbook_search::norm(t))).collect(),
        "learnedFrom" => {
            pairs(input, "pairs").iter().map(|(r, o)| json!(playbook_search::learned_from(r, o))).collect()
        }
        "page" => searched(input),
        "search" => {
            let hits = playbook_search::search(&book(input), text(input, "query"), None, &[], int(input, "limit"));
            hits.iter().map(|h| json!([h.play.id, double_bits(h.score)])).collect()
        }
        "render" => {
            let one = |p: &Play| {
                json!([playbook_search::render(p, false), playbook_search::render(p, true), playbook_search::line(p)])
            };
            book(input).entries.iter().map(one).collect()
        }
        "states" => {
            let one =
                |s: &Value| json!([double_bits(playbook_search::weight(s.as_str())), playbook_search::tag(s.as_str())]);
            let mut out: Vec<Value> = list(input, "states").iter().map(one).collect();
            out.push(json!([playbook_search::CONTRADICTED]));
            Value::Array(out)
        }
        "relevant" => relevant(input),
        "relevantWords" => {
            json!(playbook_search::relevant(&book(input), &position(field(input, "at")), 100_000, None).0)
        }
        "hints" => hints(input),
        op => panic!("no op {op}"),
    }
}
