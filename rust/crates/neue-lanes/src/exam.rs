//! R6.4b's `replay-convert` and `author-exam`, in the shapes `ParityAiExam.kt` wrote Kotlin's answers.

use neue_core::ai::course::db_replay::{self, DbReplay};
use neue_core::ai::course::replay_stats;
use neue_core::ai::exam::author_exam::{self, ExamRun, Point, Sitting};
use neue_core::ai::exam::exam_brief;
use neue_core::ai::exam::exam_pairs::{self, ExamPairs};
use neue_core::ai::exam::exam_table::{ExamTable, Hand};
use neue_core::ai::tool_spec::{ToolGroup, schema_text};
use neue_core::duel::Thrown;
use neue_core::duel::log::DuelCodec;
use neue_core::duel::replay::db_convert;
use neue_core::kotlin;
use neue_core::sync::sha256::hex_text;
use neue_parity::{Within, double_bits, near};
use serde_json::{Value, json};

use crate::course::{field, flag, int, list, maybe, size, text, words};

// ---- replay-convert ----------------------------------------------------------------------------------------------

/// The pool the lane converts with: a name that ends in an even number is a card, its passcode that far up.
fn code_of(name: &str) -> Option<i32> {
    let last = name.rsplit(' ').next().unwrap_or(name);
    kotlin::to_int_or_null(last).filter(|n| n % 2 == 0).map(|n| 900_000_000 + n)
}

/// `replay-convert`: a `DuelingBook` replay as our own duel log.
pub fn replay_convert(input: &Value) -> Value {
    let read = match db_convert::convert(text(input, "raw"), text(input, "title"), &code_of) {
        Ok(read) => read,
        Err(Thrown::COUNT) => return json!({ "throws": "IllegalArgumentException" }),
        Err(why) => return json!({ "throws": why.to_string() }),
    };
    let Some(read) = read else { return json!({ "ok": null }) };
    let games: Vec<Value> = read
        .games
        .iter()
        .map(|g| {
            let mut before = g.before.clone();
            before.sort_unstable();
            let mut names = g.names.clone();
            names.sort();
            let mut from_hand = g.from_hand.clone();
            from_hand.sort_unstable();
            json!({
                "n": g.n, "record": DuelCodec::encode(&g.record).expect("a duel is written"), "moves": g.moves,
                "notes": g.notes, "unseen": g.unseen, "numbered": g.numbered, "before": before, "names": names,
                "fromHand": from_hand,
            })
        })
        .collect();
    json!({ "ok": { "players": read.players, "games": games } })
}

// ---- author-exam -------------------------------------------------------------------------------------------------

/// How far a chance may be from Kotlin's: R4's tolerance.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

fn bits(x: Option<f64>) -> Value {
    x.map_or(Value::Null, double_bits)
}

fn mean(x: Option<(f64, usize)>) -> Value {
    x.map_or(json!([]), |(m, k)| json!([double_bits(m), k]))
}

fn hand(h: &Hand) -> Value {
    json!({ "named": h.named, "unshown": h.unshown, "size": h.size(), "words": h.words() })
}

/// A long duel by its digest and its length, its end as it is.
fn held(t: &str) -> String {
    let units: Vec<u16> = t.encode_utf16().collect();
    if units.len() <= 1_500 {
        t.to_string()
    } else {
        format!("{} {} {}", hex_text(t), units.len(), String::from_utf16_lossy(&units[units.len() - 300..]))
    }
}

fn point(p: &Point) -> Value {
    let target: Vec<String> = p.target.iter().map(|a| format!("{} {}", a.at, a.play)).collect();
    json!({
        "id": p.id(), "author": p.author, "opponent": p.opponent, "context": held(&p.context), "target": target,
        "hand": p.hand.as_ref().map(hand), "played": p.played, "cards": p.cards(),
    })
}

/// A position known by its id alone.
fn bare(id: &str) -> Point {
    let ns: Vec<i32> = id.split('-').map(|p| p[1..].parse().expect("a number")).collect();
    Point {
        replay: ns[0],
        game: ns[1],
        turn: ns[2],
        author: "Ada".to_string(),
        opponent: None,
        context: String::new(),
        target: Vec::new(),
        hand: None,
        played: Vec::new(),
    }
}

fn run_at(input: &Value, key: &str) -> Option<ExamRun> {
    author_exam::read_sitting(maybe(input, key), None)
}

fn sitting(input: &Value) -> Sitting {
    Sitting {
        deck_id: "d".to_string(),
        model: "m".to_string(),
        effort: "high".to_string(),
        course: "c".to_string(),
        playbook: 3,
        guide: 90,
        version: int(input, "version"),
        control: flag(input, "control"),
    }
}

fn grade(input: &Value) -> Value {
    let (target, answer) = (words(input, "target"), words(input, "answer"));
    let given = |key: &str| field(input, key).is_array().then(|| words(input, key));
    let (held, played) = (given("hand"), given("played"));
    let g = author_exam::grade(&target, &answer, held.as_deref(), played.as_deref().unwrap_or(&target));
    // The two parts of a grade, asked alone too.
    if let Some(played) = played.as_deref().filter(|p| p.iter().any(|c| !author_exam::norm(c).is_empty()))
        && target.iter().any(|c| !author_exam::norm(c).is_empty())
    {
        assert_eq!(author_exam::order(played, &answer), g.order, "the order alone");
        assert_eq!(author_exam::held_back(held.as_deref(), played, &answer), g.held_back, "what was kept alone");
    }
    json!({
        "first": g.first, "recall": double_bits(g.recall), "precision": double_bits(g.precision),
        "order": bits(g.order), "heldBack": bits(g.held_back), "f1": double_bits(g.f1()),
    })
}

fn kept_ops(input: &Value) -> Value {
    match text(input, "op") {
        "log" => json!(author_exam::write(&author_exam::read(maybe(input, "text"))).expect("written")),
        "sitting" => {
            let read = author_exam::read_sitting(maybe(input, "text"), maybe(input, "old"));
            json!(read.map(|r| author_exam::write_sitting(&r).expect("written")))
        }
        "paths" => {
            let (deck, course) = (text(input, "deck"), text(input, "course"));
            json!([
                author_exam::path(deck),
                author_exam::sitting_path(deck, course, flag(input, "control")),
                author_exam::old_sitting_path(deck)
            ])
        }
        "resume" => {
            let (old, ids, now) = (run_at(input, "sitting"), words(input, "ids"), sitting(input));
            let kept: Vec<String> = author_exam::resume(old.as_ref(), &now, &ids)
                .iter()
                .map(|a| format!("{} {}", a.id, kotlin::double_to_string(a.recall)))
                .collect();
            // Kotlin's defaults: what the old sitting was sat with, not checked.
            let plain = old.as_ref().map_or(Vec::new(), |o| {
                let like = Sitting {
                    playbook: o.playbook,
                    guide: o.guide,
                    version: o.version,
                    control: o.control,
                    ..now.clone()
                };
                author_exam::resume(old.as_ref(), &like, &ids).into_iter().map(|a| a.id).collect()
            });
            json!({ "why": author_exam::afresh(old.as_ref(), &now), "kept": kept, "plain": plain })
        }
        "words" => {
            let r = run_at(input, "run").expect("a sitting");
            let (lo, hi) = r.range();
            json!({
                "words": r.words(), "f1": double_bits(r.f1()), "asked": r.asked(), "firsts": r.firsts(),
                "shown": r.hand_shown(), "range": [double_bits(lo), double_bits(hi)],
                "heldBack": mean(r.held_back()), "order": mean(r.order()),
            })
        }
        "compare" => {
            let (b, a) = (run_at(input, "run").expect("a sitting"), run_at(input, "before").expect("a sitting"));
            let p = ExamPairs::of(&a, &b);
            json!({
                "since": author_exam::compare(&b, Some(&a), None), "beside": author_exam::compare(&b, None, Some(&a)),
                "alone": author_exam::compare(&b, None, None),
                "pairs": [p.shared, p.both, p.only_a, p.only_b, p.neither, p.discordant()], "a": double_bits(p.a()),
                "b": double_bits(p.b()), "p": near(p.p(), NEAR), "noise": p.within_noise(), "call": p.call(),
            })
        }
        "version" => json!(author_exam::version_words(int(input, "version"))),
        op => panic!("no op {op:?}"),
    }
}

/// `author-exam`: the author's turns as positions, Ai's plays graded, the sittings kept, gone on from and compared.
pub fn author_exam(input: &Value) -> Value {
    match text(input, "op") {
        "points" => {
            let raw = text(input, "raw");
            let r = db_replay::parse(raw).expect("a replay");
            let table = flag(input, "table").then_some(raw);
            let points = author_exam::points(7, &r, text(input, "author"), table).expect("no throw");
            points.iter().map(point).collect()
        }
        "table" => {
            let t = ExamTable::of(maybe(input, "raw"), text(input, "author")).expect("no throw");
            list(input, "at")
                .iter()
                .map(|at| {
                    let at = i32::try_from(at.as_i64().expect("a place")).expect("an Int");
                    let seen = t.as_ref().and_then(|t| t.at(at).expect("no throw"));
                    json!(seen.map(|s| json!({ "hand": hand(&s.hand), "lines": s.lines })))
                })
                .collect()
        }
        "hand" => hand(&Hand { named: words(input, "named"), unshown: size(input, "unshown") }),
        "pick" => {
            let points: Vec<Point> = words(input, "points").iter().map(|id| bare(id)).collect();
            author_exam::pick(&points, size(input, "max")).iter().map(|p| json!(p.id())).collect()
        }
        "grade" => grade(input),
        "norm" => json!(author_exam::norm(text(input, "text"))),
        "lead" => {
            let entries: Vec<replay_stats::Entry> = (0..)
                .zip(list(input, "players"))
                .map(|(n, players)| {
                    let players = players.as_array().expect("players").iter().map(crate::course::word).collect();
                    let replay = DbReplay { players, format: String::new(), games: Vec::new() };
                    replay_stats::Entry { n, chapter: 1, replay }
                })
                .collect();
            json!(author_exam::lead(&entries))
        }
        "system" => json!(exam_brief::system(
            "Ai",
            " A soul.\n",
            text(input, "deck"),
            text(input, "guide"),
            flag(input, "control")
        )),
        "ask" => {
            let p = Point { context: "The duel.".to_string(), ..bare("r3-g2-t5") };
            json!(exam_brief::ask(&p))
        }
        "tool" => {
            let t = exam_brief::answer();
            assert_eq!(t.group, ToolGroup::Look, "the tool only looks");
            let schema: Value = serde_json::from_str(&schema_text(&t.schema)).expect("a schema");
            json!({
                "name": t.name, "description": t.description, "schema": schema, "group": "LOOK", "phase": t.phase,
                "destructive": t.destructive, "tools": exam_brief::tools_for(false),
                "control": exam_brief::tools_for(true),
            })
        }
        "constants" => {
            assert_eq!(exam_brief::tools_for(false), exam_brief::TOOLS);
            assert_eq!(exam_brief::tools_for(true), exam_brief::CONTROL_TOOLS);
            json!([
                author_exam::TARGET.to_string(),
                author_exam::CONTEXT.to_string(),
                author_exam::MAX_POINTS.to_string(),
                author_exam::FIRST.to_string(),
                author_exam::SHOWS_HAND.to_string(),
                author_exam::DIR,
                kotlin::double_to_string(exam_pairs::ALPHA)
            ])
        }
        _ => kept_ops(input),
    }
}
