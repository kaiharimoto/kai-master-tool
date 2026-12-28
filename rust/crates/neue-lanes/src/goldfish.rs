//! R6.6a's lanes, the goldfish: a target judged, a run and its hands played again, a recorded combo, the file kept, and a
//! written line followed.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::sums::hex_text;
use neue_core::ai::playbook::line_check::{self, Verdict};
use neue_core::ai::playbook::line_reach::{self, Reading};
use neue_core::ai::playbook::line_read::{BoardCard, StepRead, Verb, Where};
use neue_core::ai::playbook::playbook::{self, Play};
use neue_core::duel::action::DuelAction;
use neue_core::duel::ai::combos::{self, ComboBook, Playing};
use neue_core::duel::effects::card_script::{CardScript, Effect, FxTag, Join, Kind, Op, Pick, Step, op};
use neue_core::duel::effects::fx_check::{FxFinding, FxLevel, FxReport};
use neue_core::duel::effects::fx_codec::{FxCodec, FxRead};
use neue_core::duel::effects::fx_engine::{Chooser, First};
use neue_core::duel::effects::fx_library::{Accepted, FxEntry, FxReview};
use neue_core::duel::effects::fx_state::FxTable;
use neue_core::duel::effects::fx_trust::{FxPlayed, FxTrust};
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::end_board::{self, BoardCond, EndBoard};
use neue_core::duel::effects::goldfish::goldfish::{self as run, GoldfishSetup, Pool, Progress};
use neue_core::duel::effects::goldfish::goldfish_browse::{self as browse, HandPick};
use neue_core::duel::effects::goldfish::goldfish_replay as replay;
use neue_core::duel::effects::goldfish::goldfish_result::{
    self as store, GoldfishDoc, GoldfishResult, HandEnd, decode_target, encode_target,
};
use neue_core::duel::effects::goldfish::goldfish_search::{self, Found};
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::effects::goldfish::target_draft::{
    self, BoardPlace, DraftSection, Need, NeedKind, Needed, TargetDraft,
};
use neue_core::duel::effects::goldfish::{goldfish_plan, hands, words};
use neue_core::duel::effects::{fx_fold, fx_ref};
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::mapper::line_follow::{self, Line};
use neue_core::duel::mapper::map_deal::MapDeal;
use neue_core::duel::search::turn_line::move_text;
use neue_core::duel::shortcuts::Shortcuts;
use neue_core::kotlinx;
use neue_core::model::card::{Attribute, Card, CardId};
use serde_json::{Value, json};

use crate::prep::{bits, field, flag, int, int_of, ints, list, text, text_of, text_or_none, texts};

// ---- cards and kits ------------------------------------------------------------------------------------------------

/// `[id, name, type, frame, race, level]`: one of the pond's cards.
fn card(v: &Value) -> Card {
    let at = |i: usize| text_of(&v[i]);
    let mut c = fx_ref::cards().remove(0);
    let monster = !v[5].is_null();
    c.id = CardId(int_of(&v[0]));
    c.alternate_ids = Vec::new();
    c.name = at(1);
    c.type_name = at(2);
    c.frame_type = at(3);
    c.race = Some(at(4));
    c.level = monster.then(|| int_of(&v[5]));
    c.attribute = if monster { Attribute::Water } else { Attribute::Unknown };
    (c.atk, c.def) = if monster { (Some(1000), Some(1000)) } else { (None, None) };
    c
}

pub(crate) fn entry(s: CardScript, stands: Option<&str>) -> FxEntry {
    let finding = |level, code: &str, message: &str| FxReport {
        card: s.card,
        findings: vec![FxFinding {
            level,
            code: code.to_string(),
            message: message.to_string(),
            effect: Some("e1".to_string()),
        }],
    };
    let mut e = FxEntry::new(s.card);
    e.source_hash = Some("h".to_string());
    e.report = Some(FxReport { card: s.card, findings: Vec::new() });
    match stands {
        None => {}
        Some("warned" | "accepted") => {
            e.report = Some(finding(FxLevel::Warning, "lint-cost", "a warning"));
            if stands == Some("accepted") {
                let accepted = Accepted { key: "lint-cost@e1".to_string(), why: "it is".to_string(), at: 0 };
                e.review = Some(FxReview { accepted: vec![accepted], ..FxReview::new(s.card) });
            }
        }
        Some("broken") => e.report = Some(finding(FxLevel::Error, "id", "not one")),
        Some("missing") => return FxEntry::new(s.card),
        Some("unsupported") => {
            let text = format!("{{\"card\":{},\"name\":\"x\",\"unsupported\":[\"all of it\"]}}", s.card);
            e.compiled = Some(FxRead::Script(kotlinx::decode(&text, &FxCodec::JSON).expect("a script")));
            return e;
        }
        Some(other) => panic!("no such standing {other}"),
    }
    e.compiled = Some(FxRead::Script(s));
    e
}

fn kit_of(v: &Value) -> GoldfishKit {
    let mut pool: Vec<Card> = list(v, "cards").iter().map(card).collect();
    pool.extend(fx_ref::cards());
    let mut entries: Vec<(i32, FxEntry)> = Vec::new();
    for t in texts(v, "scripts") {
        let s: CardScript = kotlinx::decode(&t, &FxCodec::JSON).expect("a script");
        let stands = field(v, "stands").get(s.card.to_string()).and_then(Value::as_str);
        entries.push((s.card, entry(s, stands)));
    }
    let own: BTreeMap<i32, i32> = pool.iter().flat_map(|c| c.passcodes().into_iter().map(|p| (p.0, c.id.0))).collect();
    let canon = move |c: i32| own.get(&c).copied().unwrap_or(c);
    let played = FxPlayed::decode(Some(text(v, "played")));
    GoldfishKit::over(FxTrust::new(entries, played, Rc::new(canon)), &pool)
}

thread_local! {
    static KITS: RefCell<BTreeMap<String, GoldfishKit>> = const { RefCell::new(BTreeMap::new()) };
}

fn kit(input: &Value) -> GoldfishKit {
    let v = field(input, "kit");
    let known = KITS.with(|k| k.borrow().get(&v.to_string()).cloned());
    known.unwrap_or_else(|| {
        let made = kit_of(v);
        KITS.with(|k| k.borrow_mut().insert(v.to_string(), made.clone()));
        made
    })
}

fn deck_of(v: &Value) -> GoldfishDeck {
    GoldfishDeck {
        main: ints(v, "main"),
        extra: ints(v, "extra"),
        id: text_or_none(v, "id").map(str::to_string),
        fingerprint: text(v, "fingerprint").to_string(),
        name: text(v, "name").to_string(),
        also: texts(v, "also"),
        key_as: None,
    }
}

fn game_of(input: &Value) -> DuelGame {
    DuelGame::of(&DuelCodec::decode(text(input, "game")).expect("a duel")).expect("folds")
}

fn game_sha(g: &DuelGame) -> String {
    hex_text(&DuelCodec::encode(&g.record("", None, None, 0)).expect("writes"))
}

fn seed_of(input: &Value) -> i64 {
    text(input, "seed").parse().expect("a seed")
}

fn anonymous(c: i32) -> String {
    format!("#{c}")
}

/// A card of the pool every case of the lane shares, by any printing.
fn named(c: i32) -> String {
    let own = |x: &Card| x.passcodes().iter().any(|p| p.0 == c);
    let pond = [(900_000_600, "Pond Frog"), (900_000_601, "Pond Caller"), (900_000_602, "Dry Stone")];
    let known = pond.iter().find(|(x, _)| *x == c).map(|(_, n)| (*n).to_string());
    known.or_else(|| fx_ref::cards().into_iter().find(own).map(|x| x.name)).unwrap_or_else(|| anonymous(c))
}

// ---- goldfish-board ------------------------------------------------------------------------------------------------

fn need(n: &Need) -> String {
    let what = match &n.what {
        Needed::Card(c) => format!("card {c}"),
        Needed::Kind(k) => format!("kind {}", kind_name(*k)),
        Needed::Word(w) => format!("word [{w}]"),
    };
    format!("{what} x{}", n.n)
}

fn kind_name(k: NeedKind) -> &'static str {
    const NAMES: [&str; 9] = ["EXTRA_MONSTER", "FUSION", "SYNCHRO", "XYZ", "LINK", "MONSTER", "SPELL", "TRAP", "ANY"];
    NAMES[NeedKind::ENTRIES.iter().position(|x| *x == k).expect("a kind")]
}

const PLACES: [&str; 4] = ["FIELD", "HAND", "GY", "BANISHED"];

fn draft_text(d: &TargetDraft) -> String {
    let mut b = format!("[{}] set {} interruptions {} kept {}", d.name, d.set, d.interruptions, d.kept.len());
    for (p, name) in BoardPlace::ENTRIES.iter().zip(PLACES) {
        let s = d.section(*p);
        let needs: Vec<String> = s.needs.iter().map(need).collect();
        b += &format!("; {name}{}: {}", if s.any_one { " any" } else { "" }, needs.join(", "));
    }
    b
}

fn target_in(input: &Value) -> EndBoard {
    decode_target(text(input, "target")).expect("a target")
}

fn filters(c: &BoardCond) -> String {
    let one = |f: &neue_core::duel::effects::card_script::Filter| {
        let send = Op::Send(op::Picked { pick: Pick { where_: f.clone(), ..Pick::default() } });
        let mut effect = Effect::of("e1", Kind::Ignition);
        effect.does = vec![Step::new(send, Join::And)];
        let mut script: CardScript = kotlinx::decode("{\"card\":1,\"name\":\"x\"}", &FxCodec::JSON).expect("a script");
        script.effects = vec![effect];
        FxCodec::encode(&script)
    };
    end_board::filters(c).into_iter().map(one).collect::<Vec<_>>().join(", ")
}

/// `goldfish-board`.
pub fn goldfish_board(input: &Value) -> Value {
    match text(input, "op") {
        "holds" => holds(input),
        "words" => {
            let b = target_in(input);
            let (one, of) = if let [c] = b.all.as_slice() {
                (end_board::cond_words(c, &named), filters(c))
            } else {
                (String::new(), String::new())
            };
            json!([
                end_board::words(&b, &anonymous),
                end_board::words(&b, &named),
                one,
                end_board::unread(&b).to_string(),
                of,
            ])
        }
        "draft" => {
            let b = target_in(input);
            let d = TargetDraft::of(&b);
            json!({
                "draft": draft_text(&d),
                "board": encode_target(&d.board(&b.id, &b.deck, &b.by, b.at, &named)).expect("it writes"),
                "suggested": d.suggested_name(&named),
                "problem": d.problem(),
                "conditions": d.conditions(),
            })
        }
        "edits" => edits(input),
        "raw" => {
            let needs = ints(input, "cards").into_iter().map(|c| Need { what: Needed::Card(c), n: 1 }).collect();
            let kept = vec![later(); usize::try_from(int(input, "kept")).expect("a count")];
            let field = DraftSection { needs, any_one: flag(input, "any") };
            let d = TargetDraft { field, kept, ..TargetDraft::default() };
            let raw = EndBoard {
                id: "r".to_string(),
                name: "r".to_string(),
                deck: String::new(),
                all: d.conds(),
                by: "person".to_string(),
                at: 0,
            };
            json!({
                "conditions": d.conditions(),
                "conds": encode_target(&raw).expect("it writes"),
                "suggested": d.suggested_name(&named),
                "problem": d.problem(),
            })
        }
        "offered" => {
            let offered = |(p, name): (&BoardPlace, &str)| {
                let kinds: Vec<&str> = NeedKind::offered(*p).iter().map(|k| kind_name(*k)).collect();
                format!("{name} {}: {}", p.words(), kinds.join(", "))
            };
            let kind = |k: &NeedKind| {
                let one = Need { what: Needed::Kind(*k), n: 1 };
                let c = target_draft::cond(BoardPlace::Hand, &one);
                let of = NeedKind::of(&k.filter()).map(kind_name).unwrap_or_default();
                let (singular, plural) = k.words();
                format!("{} {singular} {plural} {} {of}", kind_name(*k), end_board::cond_words(&c, &anonymous))
            };
            json!({
                "places": BoardPlace::ENTRIES.iter().zip(PLACES).map(offered).collect::<Vec<_>>(),
                "kinds": NeedKind::ENTRIES.iter().map(kind).collect::<Vec<_>>(),
            })
        }
        op => panic!("no such op {op}"),
    }
}

/// A condition a newer build wrote.
fn later() -> BoardCond {
    let b = decode_target(r#"{"id":"","name":"","deck":"","all":[{"t":"later","n":3}]}"#).expect("a target");
    b.all[0].clone()
}

fn holds(input: &Value) -> Value {
    let g = game_of(input);
    let facts = fx_ref::facts();
    let book = fx_ref::book(&facts);
    let fx = Rc::new(fx_fold::fold(&g.header, g.played(), &book, &facts, &g.state));
    let t = FxTable { state: g.state.clone(), fx, book, facts, seed: g.header.seed };
    let seat = int(input, "seat");
    let read = |t: String| decode_target(&t).expect("a target");
    let each: String = texts(input, "conds")
        .into_iter()
        .map(|c| if end_board::holds(&t, seat, &read(c).all[0]) { '1' } else { '0' })
        .collect();
    let met = |b: String| {
        let b = read(b);
        format!("{} {}", end_board::met(&t, seat, &b), end_board::meets(&t, seat, &b))
    };
    json!({
        "each": each,
        "interruptions": end_board::groups(&t, seat).len(),
        "field": end_board::field(&t, seat),
        "set": end_board::set(&t, seat),
        "met": texts(input, "targets").into_iter().map(met).collect::<Vec<_>>(),
    })
}

fn edits(input: &Value) -> Value {
    let whats = [
        Needed::Card(fx_ref::SCOUT),
        Needed::Card(900_000_002),
        Needed::Word("Example".to_string()),
        Needed::Kind(NeedKind::Link),
        Needed::Kind(NeedKind::Any),
    ];
    let mut d = TargetDraft::default();
    let mut seen = Vec::new();
    for e in texts(input, "edits") {
        let parts: Vec<&str> = e.split(' ').collect();
        let p = BoardPlace::ENTRIES[PLACES.iter().position(|x| *x == parts[1]).expect("a place")];
        let what = &whats[parts[2].parse::<usize>().expect("one of them")];
        d = match parts[0] {
            "add" => d.add(p, what),
            "count" => d.count(p, what, parts[3].parse().expect("a count")),
            "remove" => d.remove(p, what),
            on => d.any_one(p, on == "any"),
        };
        seen.push(format!("{} = {}", draft_text(&d), d.conditions()));
    }
    json!(seen)
}

// ---- goldfish-combos -----------------------------------------------------------------------------------------------

/// `goldfish-combos`.
pub fn goldfish_combos(input: &Value) -> Value {
    match text(input, "op") {
        "book" => json!(ComboBook::decode(text(input, "text")).encode()),
        "path" => json!(combos::path(text(input, "id"))),
        "missing" => {
            let g = game_of(input);
            json!(combos::missing(&g.state, 0, &texts(input, "needs"), &kit(input).catalog).expect("reads"))
        }
        "plan" => {
            let (g, kit) = (game_of(input), kit(input));
            let mode = text(input, "mode");
            let shortcuts = (mode != "none").then(|| {
                let mut sc = Shortcuts::new(kit.book.clone(), kit.facts.clone());
                sc.fx = Some(hands::table(&g, &kit).fx);
                sc.resolve_at_once = Some(true);
                sc
            });
            let mut first = First;
            let guess = (mode == "first").then_some(&mut first as &mut dyn Chooser);
            let with = Playing { catalog: &kit.catalog, secret: g.header.seed, shortcuts, guess, over: false };
            let run = combos::plan(&g.state, 0, &texts(input, "steps"), with).expect("reads");
            let step = |(s, a): &(String, Vec<DuelAction>)| match a.first() {
                None => format!("{s} = {s} = nothing of 0"),
                Some(first) => {
                    let written = kotlinx::encode(first, &DuelCodec::JSON).expect("writes");
                    format!("{s} = {written} of {}", a.len())
                }
            };
            let tag = |t: &Option<FxTag>| match t {
                None => "null/null/null".to_string(),
                Some(t) => format!("{}/{}/{}", t.uid, t.effect.as_str(), t.part.as_str()),
            };
            let tags = |k: usize| run.tags(k).iter().map(tag).collect::<Vec<_>>().join(", ");
            json!({
                "steps": run.steps.iter().map(step).collect::<Vec<_>>(),
                "stopped": run.stopped_at,
                "problem": run.problem,
                "tags": (0..run.steps.len()).map(tags).collect::<Vec<_>>(),
                "ok": run.ok(),
            })
        }
        op => panic!("no such op {op}"),
    }
}

// ---- goldfish-run --------------------------------------------------------------------------------------------------

fn setup_of(input: &Value) -> GoldfishSetup {
    let v = field(input, "setup");
    GoldfishSetup {
        first: flag(v, "first"),
        hands: int(v, "hands"),
        seed: seed_of(v),
        budget: int(v, "budget"),
        depth: int(v, "depth"),
        combo: text_or_none(v, "combo").map(|c| ComboBook::decode(c).combos.remove(0)),
        reduce: flag(v, "reduce"),
        deal: int(v, "deal"),
        ..GoldfishSetup::new(deck_of(field(v, "deck")), target_in(v))
    }
}

fn numbers<T: std::fmt::Display>(xs: &[T]) -> String {
    format!("[{}]", xs.iter().map(T::to_string).collect::<Vec<_>>().join(", "))
}

fn found_text(f: &Found) -> Vec<String> {
    let known: Vec<i32> = f.board.iter().flat_map(|b| b.fx.set_cards.iter().copied()).collect();
    let mut out =
        vec![format!("{} {} sets {} known {}", f.end.serial_name(), f.moves, numbers(&f.sets), numbers(&known))];
    out.extend(f.line.iter().map(|s| {
        let answers: Vec<String> = s.answers.iter().map(|a| numbers(a)).collect();
        format!(
            "{} {} {} {} touched {} effects {}",
            s.seat,
            move_text(&s.mv),
            numbers(&answers),
            s.card.map_or("null".to_string(), |c| c.to_string()),
            numbers(&s.touched),
            numbers(&s.effects),
        )
    }));
    out
}

/// The run on three threads, each with a kit of its own: it must be the run on one, and its progress must end at every
/// hand.
fn on_threads(input: &Value, setup: &GoldfishSetup, kit: &GoldfishKit, here: &GoldfishResult) {
    let mut last = Progress::default();
    let v = field(input, "kit");
    let pool = Pool { workers: 3, kit: &|| kit_of(v), stop: &|| false };
    let run = run::run(setup, kit, &pool, &mut |p| last = p, 77).expect("runs").expect("not stopped");
    assert!(run == *here, "threads changed the run");
    assert_eq!((last.done, last.total, last.reached), (here.hands, here.hands, here.reached), "the progress told");
    let stopped = Pool { workers: 3, kit: &|| kit_of(v), stop: &|| true };
    assert!(run::run(setup, kit, &stopped, &mut |_| {}, 77).expect("runs").is_none(), "a stopped run keeps nothing");
}

/// `goldfish-run`.
pub fn goldfish_run(input: &Value) -> Value {
    match text(input, "op") {
        "run" => {
            let (kit, setup) = (kit(input), setup_of(input));
            let r = match run::run_here(&setup, &kit, 77) {
                Ok(r) => r,
                Err(why) => return json!(why),
            };
            if flag(input, "threads") {
                on_threads(input, &setup, &kit, &r);
            }
            let copies = |c: i32| count_of(&setup.deck.main, c);
            let again = |k: i32| {
                let x = replay::of(&setup, &kit, k).expect("deals");
                json!({
                    "found": found_text(&x.found),
                    "skeleton": x.skeleton,
                    "problem": x.problem,
                    "game": game_sha(&x.game),
                    "at": format!("{} {}", x.game.floor, x.game.cursor),
                })
            };
            json!({
                "result": r.encode().expect("it writes"),
                "words": words::all(&r, &|c| kit.name(c), &copies),
                "replays": ints(input, "replays").into_iter().map(again).collect::<Vec<_>>(),
            })
        }
        "refusal" => run::refusal(&setup_of(input), &kit(input)).map_or(Value::Null, |n| {
            let cards: Vec<String> = n.cards.iter().map(ToString::to_string).collect();
            json!([n.what, n.name, cards.join(", "), n.why])
        }),
        "game" => {
            let (main, seed, k) = (ints(input, "main"), seed_of(input), int(input, "k"));
            let (first, deal) = (flag(input, "first"), int(input, "deal"));
            let keys = input.get("keyAs").map(|_| ints(input, "keyAs"));
            let keys = keys.as_deref();
            let g = hands::game(&main, &ints(input, "extra"), seed, k, first, "A name", deal, keys).expect("deals");
            let hand: Vec<String> =
                hands::hand(&main, seed, k, first, deal, keys).iter().map(ToString::to_string).collect();
            json!([format!("{} {}", g.floor, g.cursor), game_sha(&g), hand.join(", ")])
        }
        "constants" => {
            let two =
                GoldfishSetup::new(GoldfishDeck::new(pond_main(), Vec::new()), decode_target(TWO).expect("a target"));
            json!({
                "hands": [run::DESK_HANDS, run::PHONE_HANDS, run::MOST_HANDS],
                "search": [json!(goldfish_search::DEFAULT_DEPTH), json!(goldfish_search::DEFAULT_BUDGET), json!(goldfish_plan::MATCH_DEPTH)],
                "kept": [json!(store::VERSION), json!(store::MOST_RESULTS), json!(store::MOST_TARGETS), json!(target_draft::MOST)],
                "follow": [
                    line_follow::BUDGET,
                    line_follow::MOST_FILLERS,
                    line_follow::FINISH_DEPTH,
                    line_check::BUDGET,
                    line_check::SEEDS,
                ],
                "setup": setup_el(&two),
            })
        }
        "workers" => json!(run::workers(usize::try_from(int(input, "cores")).unwrap_or(0))),
        op => panic!("no such op {op}"),
    }
}

/// The target of two of the pond's monsters.
const TWO: &str = r#"{"id":"t-two","name":"two","deck":"toy","all":[{"t":"controls","where":{"t":"all","all":[{"t":"name-has","word":"Pond"},{"t":"kind","type":"MONSTER"}]},"n":2}]}"#;

/// The pond's deck: three Frogs, three Callers and Dry Stones.
fn pond_main() -> Vec<i32> {
    [(900_000_600, 3), (900_000_601, 3), (900_000_602, 34)].into_iter().flat_map(|(c, n)| vec![c; n]).collect()
}

fn count_of(all: &[i32], c: i32) -> i32 {
    i32::try_from(all.iter().filter(|x| **x == c).count()).expect("a deck")
}

// ---- goldfish-store ------------------------------------------------------------------------------------------------

fn picks() -> Vec<HandPick> {
    let mut out: Vec<HandPick> = HandEnd::ENTRIES.iter().map(|e| HandPick::End(*e)).collect();
    out.extend([0, 1, 9, -1].map(HandPick::Line));
    out.extend([HandPick::HeldUnknown, HandPick::TouchedUnknown]);
    out
}

fn setup_el(s: &GoldfishSetup) -> Value {
    let d = &s.deck;
    json!({
        "deck": {
            "main": d.main, "extra": d.extra, "id": d.id, "fingerprint": d.fingerprint, "name": d.name, "also": d.also,
        },
        "target": encode_target(&s.target).expect("it writes"),
        "first": s.first,
        "hands": s.hands,
        "seed": s.seed.to_string(),
        "budget": s.budget,
        "depth": s.depth,
        "reduce": s.reduce,
        "deal": s.deal,
        "combo": s.combo.as_ref().map(|c| ComboBook { combos: vec![c.clone()], version: 1 }.encode()),
    })
}

fn result(input: &Value) -> Value {
    let r = GoldfishResult::decode(text(input, "text")).expect("a result");
    let i = int(input, "copies");
    let of = |v: Vec<&'static str>| v.join(", ");
    let mut said = words::all(&r, &anonymous, &|_| 0);
    said.extend(words::all(&r, &named, &|c| (c + i) % 4));
    let shares = browse::shares(&r);
    let main = pond_main();
    let deck = |also: &[&str]| GoldfishDeck {
        main: main.clone(),
        fingerprint: "print".to_string(),
        also: also.iter().map(ToString::to_string).collect(),
        ..GoldfishDeck::default()
    };
    let setup = |d: GoldfishDeck| match browse::setup(&r, &d) {
        Ok(s) => setup_el(&s),
        Err(why) => json!(why),
    };
    let names = |p: HandPick| browse::hands(&r, p).into_iter().map(browse::hand_name).collect::<Vec<_>>().join(", ");
    let made: i32 = r.target.name.trim_start_matches("made ").parse().expect("made");
    json!({
        "words": said,
        "rate": bits(r.rate()),
        "titles": picks().into_iter().map(|p| browse::title(&r, p)).collect::<Vec<_>>(),
        "hands": picks().into_iter().map(names).collect::<Vec<_>>(),
        "said": [browse::kept_words(&r), browse::replay_name(&r, made)],
        "shares": [bits(shares.0), bits(shares.1), bits(shares.2)],
        "stale": [
            of(browse::stale(&r, "print", "lib", &[])),
            of(browse::stale(&r, "print", "lib", &["older".to_string()])),
            of(browse::stale(&r, "", "", &[])),
        ],
        "setup": [setup(deck(&[])), setup(deck(&["older"]))],
    })
}

/// `goldfish-store`.
pub fn goldfish_store(input: &Value) -> Value {
    match text(input, "op") {
        "doc" => json!(GoldfishDoc::decode(text_or_none(input, "text")).encode().expect("it writes")),
        "target" => json!(store::decode_target(text(input, "text")).map(|t| encode_target(&t).expect("it writes"))),
        "path" => json!(store::path(text(input, "id"))),
        "targets" => {
            let two = |id: &str, name: &str| EndBoard {
                id: id.to_string(),
                name: name.to_string(),
                deck: "toy".to_string(),
                all: Vec::new(),
                by: "person".to_string(),
                at: 0,
            };
            let mut d = GoldfishDoc::default();
            for i in 0..int(input, "n") {
                d = d.put_target(&two(&format!("t{i}"), "two"));
            }
            let ids = |d: &GoldfishDoc| {
                d.targets.iter().map(|t| format!("{}:{}", t.id, t.name)).collect::<Vec<_>>().join(", ")
            };
            json!({
                "ids": ids(&d),
                "again": ids(&d.put_target(&two("t1", "again"))),
                "dropped": ids(&d.drop_target("t1")),
                "found": d.target("t1").map(|t| t.name.clone()),
            })
        }
        "keep" => {
            let mut d = GoldfishDoc::default();
            for t in texts(input, "results") {
                d = d.keep(&GoldfishResult::decode(&t).expect("a result"));
            }
            let names = |all: Vec<&GoldfishResult>| {
                all.into_iter().map(|r| r.target.name.clone()).collect::<Vec<_>>().join(", ")
            };
            json!({
                "kept": names(d.results.iter().collect()),
                "newest": names(browse::newest_first(&d.results)),
            })
        }
        "result" => result(input),
        "explained" => json!(picks().into_iter().map(browse::explain).collect::<Vec<_>>()),
        "progress" => {
            let done = int(input, "done");
            let ms = crate::prep::long(input, "ms");
            json!(browse::progress_words(&Progress { done, total: 20_000, reached: done / 3, ms }))
        }
        "typed" => {
            let t = text(input, "text");
            json!([browse::seed_of(t).map(|n| n.to_string()), browse::hands_of(t).map(|n| n.to_string())])
        }
        "numbers" => {
            let mut out: Vec<String> =
                [0.0, 0.5, 0.0005, 0.00049, 0.6312, 1.0, -0.0123, 12.34567].into_iter().map(words::pct).collect();
            out.extend([0, 7, 999, 1000, 20_000, 1_234_567, -1_234].map(words::count));
            out.extend([(0, 0), (0, 5), (5, 5), (3, 40), (1262, 2000)].map(|(a, b)| words::interval(a, b)));
            json!(out)
        }
        op => panic!("no such op {op}"),
    }
}

// ---- line-follow ---------------------------------------------------------------------------------------------------

fn verdict(v: Verdict) -> Value {
    json!(match v {
        Verdict::Verified(v) => vec![
            "verified".to_string(),
            format!(
                "{} {} {} {} {} {} {} {}",
                numbers(&v.seeds),
                v.first,
                v.steps,
                numbers(&v.used),
                numbers(&v.untested),
                v.moves,
                v.spare,
                numbers(&v.extra)
            ),
            v.library,
        ],
        Verdict::Stopped { at, why } => vec!["stopped".to_string(), at.to_string(), why],
        Verdict::Undecided { at, why } => vec!["undecided".to_string(), at.to_string(), why],
        Verdict::NotDecidable { cards } => vec!["not decidable".to_string(), numbers(&cards)],
        Verdict::Unread { words } => std::iter::once("unread".to_string()).chain(words).collect(),
        Verdict::Warned { cards } => vec!["warned".to_string(), numbers(&cards)],
        Verdict::Leans { why } => vec!["leans".to_string(), why],
    })
}

fn reading(r: Reading) -> Value {
    match r {
        Reading::Uncheckable { why, cards } => json!(["uncheckable", why, numbers(&cards)]),
        Reading::Ran(r) => json!([
            "ran",
            format!("{} {} {} {} {}", r.hands, r.followed, r.failed, r.undecided, r.first),
            numbers(&r.failing)
        ]),
    }
}

/// A line followed once, dealt with its fodder and with its needs alone: everything it found.
fn once(input: &Value) -> Value {
    let (kit, deck) = (kit(input), deck_of(field(input, "deck")));
    let canon = |cards: &[i32]| cards.iter().map(|c| kit.canonical(*c)).collect::<Vec<_>>();
    let (main, extra) = (canon(&deck.main), canon(&deck.extra));
    let verb = |v: &Value| match v.as_str()? {
        "NORMAL_SUMMON" => Some(Verb::NormalSummon),
        "SET" => Some(Verb::Set),
        "LINK" => Some(Verb::Link),
        "SYNCHRO" => Some(Verb::Synchro),
        "XYZ" => Some(Verb::Xyz),
        "FUSION" => Some(Verb::Fusion),
        "RITUAL" => Some(Verb::Ritual),
        "ACTIVATE" => Some(Verb::Activate),
        other => panic!("no such verb {other}"),
    };
    let step = |s: &Value| StepRead { card: text_of(&s[0]).parse().expect("a card"), verb: verb(&s[1]) };
    let steps: Vec<StepRead> = list(input, "steps").iter().map(step).collect();
    let set = |s: &Value| BoardCard { card: int_of(&s[0]), place: Where::Set, n: int_of(&s[1]) };
    let sets: Vec<BoardCard> = list(input, "sets").iter().map(set).collect();
    let target = target_in(input);
    let deal = MapDeal::new(ints(input, "hand"), true, crate::prep::long(input, "seed"), ints(input, "fodder"));
    let found = |t: &FxTable, fodder: &[i32]| {
        let line = Line {
            kit: &kit,
            steps: &steps,
            target: &target,
            sets: &sets,
            budget: int(input, "budget"),
            depth: int(input, "depth"),
            ordered: flag(input, "ordered"),
            zones_matter: flag(input, "zones"),
            cancelled: &|| false,
            fodder,
        };
        let o = line_follow::follow(line, t);
        let sorted = |mut all: Vec<i32>| {
            all.sort_unstable();
            numbers(&all)
        };
        let mut said = vec![
            Some(format!("{} {} {} {} {} {}", o.reached, o.furthest, o.complete, o.moves, o.spare, o.leaned)),
            Some(format!("{} {}", sorted(o.used), sorted(o.warned))),
            o.cut,
        ];
        said.extend(found_text(&Found::new(HandEnd::Reached, o.line, 0)).into_iter().map(Some));
        said
    };
    let dealt = deal.table(&main, &extra, &kit).expect("deals");
    let bare = line_follow::bare(&deal, &main, &extra, &kit).expect("deals");
    json!({ "dealt": found(&dealt, &deal.fodder_uids(&dealt)), "bare": found(&bare, &[]) })
}

/// `line-follow`.
pub fn follow(input: &Value) -> Value {
    if text(input, "op") == "follow" {
        return once(input);
    }
    let (kit, deck) = (kit(input), deck_of(field(input, "deck")));
    let book = playbook::read(Some(text(input, "play")), "d").expect("a playbook");
    let play: &Play = &book.entries[0];
    let mut pool: Vec<Card> = list(field(input, "kit"), "cards").iter().map(card).collect();
    pool.extend(fx_ref::cards());
    let by_name = |n: &str| {
        let named = |c: &&Card| neue_core::kotlin::equals_ignore_case(&c.name, neue_core::kotlin::trim(n));
        pool.iter().find(named).map(|c| c.id.0)
    };
    let (stop, asked) = (int(input, "stop"), Cell::new(0));
    let cancelled = || {
        let n = asked.get();
        asked.set(n + 1);
        stop >= 0 && n >= stop
    };
    let (seed, budget) = (crate::prep::long(input, "seed"), int(input, "budget"));
    match text(input, "op") {
        "check" => verdict(line_check::run(play, &deck, &kit, &by_name, seed, budget, &cancelled)),
        "reach" => {
            let hands = int(input, "hands");
            reading(line_reach::run(play, &deck, &kit, &by_name, seed, hands, budget, &cancelled))
        }
        op => panic!("no such op {op}"),
    }
}
