//! The coach (R6.6b): a duel's decisions, each weighed by the app's own search from its player's own view; what the
//! reviews come to in numbers and words; and what is taught from them. The shapes are `ParityCoach.kt`'s.

use std::cell::Cell;
use std::rc::Rc;

use neue_core::ai::brain::brain_items::BrainState;
use neue_core::ai::brain::decision_check;
use neue_core::ai::exam::author_exam::ExamRun;
use neue_core::ai::playbook::playbook;
use neue_core::ai::report::report_measures;
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::Thrown;
use neue_core::duel::action::DuelAction;
use neue_core::duel::coach::ai_beside_you::{self, Side};
use neue_core::duel::coach::decisions::{self, Decision};
use neue_core::duel::coach::judge::{self, Judge};
use neue_core::duel::coach::misplay_lessons::{self, Against, Lesson};
use neue_core::duel::coach::misplay_rate::{self, MarkCount};
use neue_core::duel::coach::review::{self, Judged, ReviewBook};
use neue_core::duel::coach::{prior_print, review_words, win_chance};
use neue_core::duel::effects::card_script::FxTag;
use neue_core::duel::effects::fx_engine::FxMove;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelRecord};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::record::duel_results::{self, DuelResult};
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::search_player::Strength;
use neue_core::duel::search::search_version::{self, SearchVersion};
use neue_core::duel::search::turn_search::Root;
use neue_core::duel::search::turn_value::ValueWeights;
use neue_core::duel::search::worlds::Prior;
use neue_core::kotlinx::{self, Config};
use neue_parity::{Within, near};
use serde_json::{Map, Value, json};

use crate::duel::{field, int, text};
use crate::duel_search::{prior_of, root};
use crate::duel_tables::{actions, actions_in, or, words};
use crate::prep::bits;

const WHOLE: Config = Config { encode_defaults: true, ..Config::DEFAULT };
/// A chance of winning's tolerance, declared before the lane first ran: it passes through `exp`.
const CHANCE: Within = Within { relative: 1e-9, absolute: 1e-12 };

thread_local! {
    static KIT: GoldfishKit = bench::kit();
}

fn kit() -> GoldfishKit {
    KIT.with(Clone::clone)
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    field(v, key).as_array().expect("a list")
}

fn double(v: &Value) -> f64 {
    f64::from_bits(u64::from_str_radix(text(v, "bits"), 16).expect("bits"))
}

fn flag(v: &Value, key: &str) -> bool {
    field(v, key).as_bool().expect("a flag")
}

fn or_null<T: ToString>(v: Option<T>) -> String {
    v.map_or_else(|| "null".to_string(), |x| x.to_string())
}

// ---- misplay-review -------------------------------------------------------------------------------------------------

fn game(record: &str, floor: i32) -> DuelGame {
    let g = DuelGame::of(&DuelCodec::decode(record).expect("a record")).expect("a duel");
    DuelGame { floor: usize::try_from(floor).expect("a floor"), ..g }
}

fn distinct<T: PartialEq>(all: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut out = Vec::new();
    for x in all {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// `ParityCoach.roots`: the ways a decision's own cards might be read as, and some they are not.
fn roots(d: &Decision) -> Vec<Root> {
    let tagged = d.tags.iter().flatten().map(|t| t.uid);
    let moved = d.actions.iter().flat_map(|a| match a {
        DuelAction::Move(m) => vec![m.uid],
        DuelAction::ChainAdd(c) => c.uid.into_iter().collect(),
        DuelAction::Attack(a) => Some(a.attacker).into_iter().chain(a.target).collect(),
        _ => Vec::new(),
    });
    let mut uids = distinct(tagged.chain(moved).filter(|u| *u > 0));
    uids.truncate(3);
    let named = d.tags.iter().flatten().map(|t| t.effect.to_string());
    let mut effects = distinct(named.chain(["e1".to_string(), "e2".to_string()]));
    effects.truncate(3);
    let struck = d.actions.iter().filter_map(|a| if let DuelAction::Attack(a) = a { Some(a.target) } else { None });
    let targets = distinct(struck.chain([None]));
    let mut out = Vec::new();
    for uid in uids {
        out.extend(effects.iter().map(|e| Root::Move(FxMove::Activate { uid, effect: e.as_str().into() })));
        out.push(Root::Move(FxMove::Procedure { uid, proc: 0 }));
        out.push(Root::Move(FxMove::NormalSummon { uid, set: false }));
        out.push(Root::Move(FxMove::NormalSummon { uid, set: true }));
        out.extend(targets.iter().map(|target| Root::Attack { attacker: uid, target: *target }));
    }
    let phases = [DuelPhase::Main1, DuelPhase::Battle, DuelPhase::Main2, DuelPhase::End];
    out.extend(phases.map(|p| Root::Move(FxMove::Phase(p))));
    out.extend([Root::Move(FxMove::Pass), Root::Move(FxMove::Resolve), Root::End(Vec::new()), Root::End(vec![5])]);
    out.extend([Root::Battle, Root::LetGo]);
    out
}

fn marks(d: &Decision, roots: &[Root], s: &neue_core::duel::state::DuelState) -> String {
    roots.iter().map(|r| if decisions::matches(d, r, s) { '1' } else { '0' }).collect()
}

fn decided(input: &Value) -> Result<Value, Thrown> {
    let g = game(text(input, "record"), int(input, "floor"));
    let mut out = Vec::new();
    for d in decisions::of(&g) {
        let tag = |t: &Option<FxTag>| or_null(t.as_ref().map(|t| format!("{} {} {}", t.uid, t.effect, t.part)));
        let tags: Vec<String> = d.tags.iter().map(tag).collect();
        let by = or_null(d.by.as_ref().map(|b| &b.by));
        let s = g.state_at(d.at)?;
        out.push(format!(
            "{} {}-{} {by} {} [{}] {}",
            d.seat,
            d.at,
            d.end,
            d.actions.len(),
            tags.join(", "),
            marks(&d, &roots(&d), &s)
        ));
    }
    Ok(json!(out))
}

fn tags(input: &Value) -> Value {
    let s = game(text(input, "record"), 0).state;
    let mut out = Vec::new();
    for a in list(input, "actions") {
        for part in words(input, "parts") {
            let known = [FxTag::ACTIVATE, FxTag::COST, FxTag::PROC, FxTag::RESOLVE, FxTag::RULE, FxTag::SKIP];
            let tag = known.into_iter().find(|p| *p == part).map(|p| FxTag::of(int(input, "knight"), "e2", p));
            let d = Decision {
                seat: 0,
                at: 0,
                end: 1,
                by: None,
                actions: actions_in(a),
                tags: std::iter::once(None).chain(tag.map(Some)).collect(),
            };
            let mut all = roots(&d);
            all.push(Root::Move(FxMove::Procedure { uid: int(input, "pawn"), proc: 0 }));
            out.push(marks(&d, &all, &s));
        }
    }
    json!(out)
}

fn judged(input: &Value) -> Value {
    let kit = kit();
    let prior = prior_of(field(input, "prior"));
    let version = match int(input, "version") {
        0 => search_version::v0(),
        1 => search_version::v1(),
        _ => SearchVersion {
            n: 9,
            weights: ValueWeights { bodies: 0.0, set: 4.0, hand: 3.0, ..ValueWeights::default() },
            hold: 0.9,
            ties: search_version::CANONICAL.to_string(),
            ..search_version::v0()
        },
    };
    let stop = flag(input, "stop");
    let floor = int(input, "floor");
    let with = Judge {
        kit: &kit,
        prior: &prior,
        version: &version,
        strength: Strength::Fast,
        words: &|r, s, seat| format!("{} {} {seat}", root(r), s.turn),
        line_words: &|r| vec![format!("{} worlds", r.worlds.len()), format!("{} lines", r.lines.len())],
        cancelled: Rc::new(move || stop),
    };
    let say = |g: &DuelGame, d: &Decision| {
        or(judge::judge(g, d, &with).map(|j| json!(kotlinx::encode(&j, &WHOLE).expect("writes"))))
    };
    let g = game(text(input, "record"), floor);
    let all = decisions::of(&g);
    let at = |v: &Value| usize::try_from(v.as_u64().expect("an entry")).expect("an entry");
    let picked: Vec<&Decision> =
        list(input, "at").iter().map(|i| all.iter().find(|d| d.at == at(i)).expect("a decision")).collect();
    let said: Vec<Value> = picked.iter().map(|d| say(&g, d)).collect();
    let mut twin = Map::new();
    for (i, d) in picked.iter().enumerate() {
        let Some(other) = field(input, "twins").get(d.seat.to_string()).and_then(Value::as_str) else { continue };
        let o = say(&game(other, floor), d);
        if o != said[i] {
            twin.insert(i.to_string(), o);
        }
    }
    json!({ "judged": said, "twin": twin, "log": review::log_of(&g.entries) })
}

/// `ParityCoach.made`: a judgment made of where the decision was, and of how many moves it holds.
fn made(d: &Decision) -> Judged {
    let text = json!({
        "at": d.at,
        "seat": d.seat,
        "drop": (d.at * 7 + d.actions.len()) % 9,
        "complete": !d.at.is_multiple_of(5),
        "why": if d.at.is_multiple_of(7) { Some("not here") } else { None },
    });
    kotlinx::decode(&text.to_string(), &WHOLE).expect("a judgment")
}

fn state_name(s: BrainState) -> &'static str {
    match s {
        BrainState::Uncheckable => "UNCHECKABLE",
        BrainState::Measured => "MEASURED",
        BrainState::Contradicted => "CONTRADICTED",
        _ => panic!("no state a decision's check gives"),
    }
}

fn checked(input: &Value) -> Value {
    let plays = playbook::read(Some(text(input, "plays")), "d").expect("plays").entries;
    let records: Vec<(String, DuelRecord)> = words(input, "ids")
        .into_iter()
        .zip(words(input, "records"))
        .map(|(id, r)| (id, DuelCodec::decode(&r).expect("a record")))
        .collect();
    let (deck, seed) = (text(input, "deck"), field(input, "seed").as_i64().expect("a seed"));
    let kit = kit();
    let version = search_version::v0();
    let with = Judge {
        kit: &kit,
        prior: &Prior::Blank,
        version: &version,
        strength: Strength::Fast,
        words: &|r, _, _| root(r),
        line_words: &|_| Vec::new(),
        cancelled: Rc::new(|| false),
    };
    let (real, most) = (flag(input, "real"), int(input, "stopAfter"));
    let one = |p: &playbook::Play| -> Result<Value, Thrown> {
        let found = decision_check::moments(p, deck, &records, &kit.catalog, seed)?;
        let asked = Cell::new(0);
        let r = decision_check::run(
            p,
            deck,
            &records,
            &kit.catalog,
            seed,
            &mut |g, d| if real { judge::judge(g, d, &with) } else { Ok(made(d)) },
            &|| asked.replace(asked.get() + 1) >= most,
        )?;
        let mut choices = Vec::new();
        for m in &found {
            let record = &records.iter().find(|(id, _)| *id == m.replay).expect("its record").1;
            let c = decision_check::choice_at(p, m, record, &kit.catalog)?;
            choices.push(c.map_or(Value::Null, |c| actions(&c.actions)));
        }
        let outcomes = found.iter().map(|m| {
            let d = Decision { seat: m.seat, at: m.at, end: m.at, by: None, actions: Vec::new(), tags: Vec::new() };
            let o = decision_check::outcome(m, Some(&made(&d)));
            format!("{} {} {}", o.within, o.missed, o.why)
        });
        Ok(json!({
            "moments": found.iter().map(|m| format!("{} {} {}", m.replay, m.at, m.seat)).collect::<Vec<_>>(),
            "choices": choices,
            "outcomes": outcomes.collect::<Vec<_>>(),
            "reading": format!("{} {} {} {} {}", state_name(r.state), r.found, r.judged, r.within, r.why),
        }))
    };
    json!(plays.iter().map(|p| or(one(p))).collect::<Vec<_>>())
}

/// `misplay-review`.
pub fn misplay_review(input: &Value) -> Value {
    match text(input, "op") {
        "marks" => json!({
            "chances": list(input, "values").iter().map(|v| near(win_chance::of(double(v)), CHANCE)).collect::<Vec<_>>(),
            "marks": list(input, "points")
                .iter()
                .map(|p| or_null(win_chance::mark(double(p)).map(win_chance::name)))
                .collect::<Vec<_>>(),
            "fit": win_chance::FIT,
            "ways": judge::MAX_WAYS,
            "folder": review::FOLDER,
        }),
        "decisions" => or(decided(input)),
        "tags" => tags(input),
        "judge" => judged(input),
        _ => checked(input),
    }
}

// ---- misplay-words --------------------------------------------------------------------------------------------------

fn month_of(at: i64) -> String {
    let months = ["2026-09", "2026-10", "2025-12", "odd", "2026-13", "6-1", "2026-+7", "x-02-y", "-1"];
    months[usize::try_from(at % 9).expect("a day since the epoch")].to_string()
}

fn side(s: &Side) -> Value {
    json!({
        "counts": format!("{} {} {} {}", s.judged, s.total, s.misplays, s.inaccuracies),
        "numbers": Vec::from([s.rate(), s.range().0, s.range().1, s.mean_drop(), s.drop].map(bits)),
    })
}

fn all_of(list: Option<&Vec<String>>) -> String {
    or_null(list.map(|l| format!("[{}]", l.join(", "))))
}

fn lesson(l: &Lesson) -> Value {
    let d = &l.draft;
    let said = |s: &Option<String>| or_null(s.as_ref());
    let sources = d.sources.as_ref().map(|s| {
        let each: Vec<String> = s.iter().map(|s| format!("{} | {}", s.ref_, s.note)).collect();
        format!("[{}]", each.join(", "))
    });
    let kind = d.kind.map(|k| format!("{k:?}").to_uppercase());
    let confidence = d.confidence.map(|c| format!("{c:?}").to_uppercase());
    let unsaid = d.body.is_none() && d.needs.is_none() && d.steps.is_none() && d.going.is_none();
    json!([
        l.judged.at.to_string(),
        l.at,
        or_null(kind),
        said(&d.title),
        said(&d.situation),
        said(&d.choice),
        said(&d.why),
        all_of(d.cards.as_ref()),
        said(&d.against),
        said(&d.against_id),
        or_null(sources),
        or_null(confidence),
        if unsaid { "null null null null" } else { "more" },
    ])
}

fn reviews(input: &Value) -> Value {
    let books: Vec<ReviewBook> = words(input, "books").iter().filter_map(|b| review::decode(b)).collect();
    let names = words(input, "names");
    let persons = |_: &ReviewBook, j: &Judged| j.by.as_deref() == Some(Provenance::PERSON);
    let months = misplay_rate::by_month(&books, &persons, &month_of);
    let others = misplay_rate::by_month(&books, &|b, j| b.complete && j.seat == 1, &month_of);
    let month = |m: &misplay_rate::Month| {
        format!("{} {} {} {} {}", m.month, m.decisions, m.misplays, m.inaccuracies, m.label())
    };
    let one = |b: &ReviewBook| {
        let c = MarkCount::of(b, Some(Provenance::PERSON));
        let fits = [(10, ""), (0, ""), (b.steps, "a1"), (b.steps, "b2"), (b.steps + 1, "a1")];
        json!([
            review_words::replay(b, "A name", false),
            review_words::replay(b, "", true),
            or_null(prior_print::words(b)),
            MarkCount::of(b, Some("ai")).words(),
            format!(
                "MarkCount(blunders={}, mistakes={}, inaccuracies={}, judged={}, notJudged={})",
                c.blunders, c.mistakes, c.inaccuracies, c.judged, c.not_judged
            ),
            fits.map(|(n, log)| b.fits(n, log).to_string()).join(" "),
        ])
    };
    let taught = |b: &ReviewBook| {
        let known: Vec<String> =
            b.decisions.iter().take(4).map(|j| misplay_lessons::reference(&b.replay, j.at)).collect();
        let first = misplay_lessons::of(b, &names, Against::default(), &[]);
        let second = misplay_lessons::of(b, &names, Against { name: "Fens", id: "d2" }, &known);
        [first, second].map(|l| Value::Array(l.iter().map(lesson).collect())).to_vec()
    };
    let beside = ai_beside_you::read(&books).map(|r| {
        json!({
            "ai": side(&r.ai),
            "you": side(&r.you),
            "reading": format!(
                "{} {} {} {} {}",
                r.replays, r.ai_lower, r.you_lower, r.ai_fewer(), r.you_fewer()
            ),
            "words": [ai_beside_you::words(&r, "Ai"), ai_beside_you::words(&r, "Chessy")],
        })
    });
    json!({
        "list": review_words::list(&books, &months, &|id| format!("The {id}")),
        "months": months.iter().chain(&others).map(month).collect::<Vec<_>>(),
        "rates": months.iter().flat_map(|m| [m.rate(), m.range().0, m.range().1]).map(bits).collect::<Vec<_>>(),
        "replays": books.iter().map(one).collect::<Vec<_>>(),
        "beside": beside,
        "lessons": books.iter().map(taught).collect::<Vec<_>>(),
    })
}

fn report(input: &Value) -> Value {
    let exams: Vec<ExamRun> =
        words(input, "exams").iter().map(|e| kotlinx::decode(e, &WHOLE).expect("a sitting")).collect();
    let results: Vec<DuelResult> =
        words(input, "results").iter().map(|r| duel_results::decode(r).expect("a result")).collect();
    let books: Vec<ReviewBook> = words(input, "books").iter().map(|b| review::decode(b).expect("a review")).collect();
    let asked = [
        ("d1", None),
        ("d1", Some(("d2", Some("Fens")))),
        ("d1", Some(("d2", Some(" ")))),
        ("d1", Some(("d1", None))),
        ("d9", Some(("d2", Some("Fens")))),
    ];
    json!(Vec::from(asked.map(|(deck, against)| {
        let all = report_measures::of(deck, &exams, &results, against, &books);
        let each: Vec<String> = all.iter().map(|m| kotlinx::encode(m, &WHOLE).expect("writes")).collect();
        format!("[{}]", each.join(","))
    })))
}

fn priors(input: &Value) -> Value {
    let book = review::decode(r#"{"replay":"r"}"#).expect("a review");
    let one = |v: &Value| {
        let p = prior_of(v);
        json!([
            prior_print::kind(&p),
            prior_print::of(&p),
            prior_print::from_field(&p).to_string(),
            review::encode(&prior_print::under(&book, &p, Some("2026-10-01"))),
            or_null(prior_print::words(&prior_print::under(&book, &p, None))),
        ])
    };
    json!(list(input, "priors").iter().map(one).collect::<Vec<_>>())
}

/// `misplay-words`.
pub fn misplay_words(input: &Value) -> Value {
    match text(input, "op") {
        "reviews" => reviews(input),
        "report" => report(input),
        _ => priors(input),
    }
}
