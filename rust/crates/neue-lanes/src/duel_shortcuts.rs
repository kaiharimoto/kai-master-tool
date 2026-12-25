//! A card's written effect used at the table (R7.3a): the lanes `duel-shortcuts` and `duel-shortcut-window`, in the shapes
//! `ParityDuelShortcuts.kt` wrote Kotlin's answers, asked on the effects engine's tables and on the window's own.

use std::rc::Rc;

use crate::sums::hex_text;
use neue_core::board::board_card::CardPosition;
use neue_core::duel::Thrown;
use neue_core::duel::action::{Place, Zone};
use neue_core::duel::effects::card_script::{Area, DeclareKind, Dest, Event, FxTag, Rel, Spot};
use neue_core::duel::effects::fx_engine::{Cards, Chooser, Decision, First, FxSource, Landing, Purpose, StepKind};
use neue_core::duel::effects::fx_facts::FxFacts;
use neue_core::duel::effects::fx_scribe::FactsCatalog;
use neue_core::duel::effects::fx_state::{FxEvent, FxState, Pending};
use neue_core::duel::effects::script_book::ScriptBook;
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::shortcut_asking::{Given, Placement, ReplayChooser, ShortcutAsking, ShortcutStep};
use neue_core::duel::shortcuts::{self, ShortcutResult, Shortcuts};
use neue_core::duel::state::{DuelState, PileKind, ZoneKind};
use neue_core::duel::text::shortcut_line::{self, AnswerChooser, ShortcutAnswers, ShortcutAsk};
use neue_core::duel::text::shortcut_window::{self as window, Body, Table};
use neue_core::duel::verbs::{self, Cancels, DuelVerb, With};
use neue_core::duel::word::Word;
use neue_core::layout::slot::Slot;
use serde_json::{Map, Value, json};

use crate::duel::{field, int, place_word, read, record_text, text, text_of};
use crate::duel_tables::{actions, actions_in, packed, screaming, words};
use crate::duel_verbs::{number, numbers, result_json};
use crate::effects::{card_in, decision_el, fx_el, laid, script};

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    field(v, key).as_array().unwrap_or_else(|| panic!("no list {key}: {v}"))
}

fn flag(v: &Value, key: &str) -> bool {
    v.get(key) == Some(&json!(true))
}

fn maybe(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

fn short(text: &str) -> String {
    hex_text(text)[..20].to_string()
}

// ---- a table with written effects -----------------------------------------------------------------------------------

/// `Stage`: a duel, the scripts its Shortcuts are read from, and how they are played.
struct Stage {
    game: DuelGame,
    facts: Rc<FxFacts>,
    /// The Shortcuts at the duel in play, and the same before any duel's log was folded.
    shortcuts: Shortcuts,
    fresh: Shortcuts,
    names: Vec<(String, Vec<i32>)>,
}

/// The table a stage begins from: one of the effects engine's own, or a duel file with the scripts and cards it needs.
fn table(spec: &Value) -> (DuelGame, Rc<FxFacts>, Rc<ScriptBook>) {
    if spec.get("record").is_none() {
        let (game, t) = laid(spec);
        return (game, t.facts, t.book);
    }
    let cards: Vec<_> = list(spec, "cards").iter().map(card_in).collect();
    let facts = Rc::new(FxFacts::of_cards(&cards));
    let scripts: Vec<_> = words(spec, "scripts").iter().map(|s| script(s)).collect();
    let canon = facts.clone();
    let book = ScriptBook::all(&scripts, Rc::new(move |code| canon.canonical(code)));
    let record = DuelCodec::decode(text(spec, "record")).expect("a duel file");
    (DuelGame::of(&record).expect("a game"), facts, Rc::new(book))
}

impl Stage {
    fn of(input: &Value) -> Self {
        let (mut game, facts, book) = table(field(input, "table"));
        for m in list(input, "groups") {
            let tags: Vec<Option<FxTag>> = list(m, "tags").iter().map(|t| (!t.is_null()).then(|| read(t))).collect();
            let by = field(m, "by").as_i64().map(|_| int(m, "by"));
            let made = game.act(&actions_in(field(m, "actions")), by, 0, false, None, &tags).expect("a group");
            assert!(made.problem.is_none(), "a group was refused: {:?}", made.problem);
            game = made.game;
        }
        let one = |n: &Value| (text(n, "name").to_string(), numbers(field(n, "codes")));
        let names: Vec<(String, Vec<i32>)> = list(input, "names").iter().map(one).collect();
        let (pool, verified) = (names.clone(), flag(input, "verified"));
        let fresh = Shortcuts {
            names: Some(Rc::new(move |w| known(&pool, w.trim_matches(' ')))),
            verified: Some(Rc::new(move |code, effect| {
                verified && (i64::from(code) + i64::try_from(effect.len()).expect("a length")) % 2 == 0
            })),
            ..Shortcuts::new(book, facts.clone())
        };
        let shortcuts = Shortcuts {
            networked: flag(input, "networked"),
            resolve_at_once: field(input, "once").as_bool(),
            ..fresh.at(&game)
        };
        Self { game, facts, shortcuts, fresh, names }
    }

    fn state(&self) -> &Rc<DuelState> {
        &self.game.state
    }
}

fn known(names: &[(String, Vec<i32>)], word: &str) -> Vec<i32> {
    names.iter().find(|(n, _)| n.eq_ignore_ascii_case(word)).map(|(_, codes)| codes.clone()).unwrap_or_default()
}

// ---- how an answer is written ---------------------------------------------------------------------------------------

fn fx_text(fx: Option<&FxState>) -> Value {
    fx.map_or(Value::Null, |fx| json!(short(&Value::Object(fx_el(fx)).to_string())))
}

fn made_json(st: &Stage, seat: i32, r: &ShortcutResult) -> Result<Value, Thrown> {
    let mut out = Map::new();
    let mut put = |key: &str, v: Value| out.insert(key.to_string(), v);
    if !r.actions.is_empty() {
        put("do", actions(&r.actions));
    }
    if let Some(no) = &r.problem {
        put("no", json!(no));
    }
    if r.cancelled {
        put("cancelled", json!(true));
    }
    if !r.said.is_empty() {
        put("said", json!(r.said));
    }
    if let Some(note) = &r.note {
        put("note", json!(note));
    }
    if let Some(s) = &r.state {
        put("chain", json!(s.chain.len()));
        put("lp", json!(s.seats.iter().map(|x| x.lp).collect::<Vec<_>>()));
    }
    if let Some(fx) = &r.fx {
        put("fx", fx_text(Some(fx)));
    }
    let by = read::<Provenance>(&json!(format!("{{\"by\":\"{}\",\"aiSeat\":{seat}}}", Provenance::AI)));
    let c = r.commit(&st.game, seat, &by, 5)?;
    let same = Rc::ptr_eq(&c.game.state, &st.game.state);
    put("log", json!(c.problem.unwrap_or_else(|| if same { "nothing".into() } else { short(&record_text(&c.game)) })));
    if r.ok() {
        put("same", json!(r.state.as_ref().is_some_and(|s| text_of(&**s) == text_of(&*c.game.state))));
    }
    let v = r.clone().verb();
    put("verb", json!([v.actions.len(), v.fx.len(), i32::from(v.cancelled)]));
    Ok(Value::Object(out))
}

fn placed_json(a: &ShortcutAsking, asked: &[Decision]) -> Value {
    let one = |p: &Placement| {
        json!([p.card, place_word(Some(Place::Zone(p.zone))), p.position.map(CardPosition::serial_name)])
    };
    Value::Array(a.placed(asked).iter().map(one).collect())
}

fn step_json(st: &Stage, a: &ShortcutAsking) -> Result<Value, Thrown> {
    let catalog = FactsCatalog(&st.facts);
    Ok(match a.run(&st.shortcuts, st.state(), &catalog, 0)? {
        ShortcutStep::Asking { decision, asked, which } => json!({
            "asks": decision_el(&decision), "asked": asked.len(), "which": which,
            "placed": placed_json(a, &asked),
        }),
        ShortcutStep::Done(r) => made_json(st, a.seat, &r)?,
        ShortcutStep::Refused(why) => json!({ "no": why }),
        ShortcutStep::Cancelled => json!("cancelled"),
    })
}

// ---- reading what is asked ------------------------------------------------------------------------------------------

fn texts(v: &Value, key: &str) -> Vec<String> {
    if v.get(key).is_some() { words(v, key) } else { Vec::new() }
}

fn answers_in(v: Option<&Value>) -> ShortcutAnswers {
    let Some(v) = v else { return ShortcutAnswers::default() };
    ShortcutAnswers {
        pick: texts(v, "pick"),
        target: texts(v, "target"),
        zone: texts(v, "zone"),
        option: texts(v, "option"),
        declare: texts(v, "declare"),
        order: v.get("order").map(numbers).unwrap_or_default(),
        pos: texts(v, "pos"),
    }
}

/// `ParityDuelText.answersJson`.
fn answers_json(a: &ShortcutAnswers) -> Value {
    let lists = [
        ("pick", json!(a.pick)),
        ("target", json!(a.target)),
        ("zone", json!(a.zone)),
        ("option", json!(a.option)),
        ("declare", json!(a.declare)),
        ("order", json!(a.order)),
        ("pos", json!(a.pos)),
    ];
    Value::Object(lists.into_iter().filter(|(_, v)| *v != json!([])).map(|(k, v)| (k.to_string(), v)).collect())
}

fn ask_in(v: &Value, answers: ShortcutAnswers) -> ShortcutAsk {
    match v.get("all") {
        Some(all) => ShortcutAsk::Resolve { all: all == &json!(true), answers },
        None => ShortcutAsk::Use { uid: int(v, "uid"), effect: maybe(v, "effect"), answers },
    }
}

fn given_in(v: &Value) -> Vec<Given> {
    let one = |g: &Value| if g.is_array() { Given::Pick(numbers(g)) } else { Given::Name(number(g)) };
    v.as_array().expect("answers given").iter().map(one).collect()
}

fn given_el(g: &Given) -> Value {
    match g {
        Given::Pick(answer) => json!(answer),
        Given::Name(code) => json!(code),
    }
}

fn position(name: &str) -> CardPosition {
    *CardPosition::ENTRIES.iter().find(|p| p.serial_name() == name).unwrap_or_else(|| panic!("no position {name:?}"))
}

fn positions(v: &Value, key: &str) -> Vec<CardPosition> {
    words(v, key).iter().map(|p| position(p)).collect()
}

fn zone_kind(name: &str) -> ZoneKind {
    *ZoneKind::ENTRIES.iter().find(|k| k.serial_name() == name).unwrap_or_else(|| panic!("no zone {name:?}"))
}

/// A place as `place_word` writes it.
fn place_in(word: &str) -> Option<Place> {
    let parts: Vec<&str> = word.split(' ').collect();
    let n = |i: usize| parts[i].parse::<i32>().expect("a number");
    match parts[0] {
        "none" => None,
        "void" => Some(Place::Void),
        "zone" => Some(Place::zone(n(1), zone_kind(parts[2]), n(3))),
        "pile" => Some(Place::pile(n(1), pile(parts[2]), (parts[3] != "null").then(|| n(3)))),
        "under" => Some(Place::Under(neue_core::duel::action::Under { host: n(1), index: n(2) })),
        other => panic!("no place {other:?}"),
    }
}

fn pile(name: &str) -> PileKind {
    crate::duel_tables::pile(name)
}

fn zone_in(word: &str) -> Zone {
    match place_in(word) {
        Some(Place::Zone(z)) => z,
        _ => panic!("no zone {word:?}"),
    }
}

fn zones(v: &Value) -> Vec<Zone> {
    v.as_array().expect("zones").iter().map(|z| zone_in(z.as_str().expect("a zone"))).collect()
}

fn source_in(v: &Value) -> Option<FxSource> {
    (!v.is_null()).then(|| FxSource {
        uid: int(v, "uid"),
        effect: Word::from(text(v, "effect")),
        label: Word::from(text(v, "label")),
    })
}

fn purpose(name: &str) -> Purpose {
    use Purpose as P;
    let all = [
        P::Target,
        P::Cost,
        P::Summon,
        P::Add,
        P::Send,
        P::Banish,
        P::Destroy,
        P::Return,
        P::Attach,
        P::Material,
        P::Tribute,
        P::Discard,
        P::Reveal,
        P::Other,
    ];
    all.into_iter().find(|p| p.name() == name).unwrap_or_else(|| panic!("no purpose {name:?}"))
}

fn spot_in(v: &Value) -> Spot {
    Spot {
        rel: *Rel::ENTRIES.iter().find(|r| r.serial_name() == text(v, "rel")).expect("whose"),
        area: *Area::ENTRIES.iter().find(|a| a.serial_name() == text(v, "area")).expect("an area"),
    }
}

/// `pendingEl`, read back: the card and the effect are all a choice of an order needs.
fn pending_in(v: &Value) -> Pending {
    let event = Event::ENTRIES.iter().find(|e| e.serial_name() == text(field(v, "event"), "event")).expect("an event");
    Pending {
        uid: int(v, "uid"),
        card: int(v, "card"),
        effect: Word::from(text(v, "effect")),
        seat: int(v, "seat"),
        mandatory: flag(v, "mandatory"),
        event: FxEvent::of(*event, int(field(v, "event"), "uid"), int(field(v, "event"), "seat")),
        last: flag(v, "last"),
    }
}

/// `ParityEffects.decisionEl`, read back.
fn decision_in(v: &Value) -> Decision {
    let effect = v.get("effect").and_then(source_in);
    let kind = maybe(v, "stepKind");
    match text(v, "t") {
        "cards" => {
            let to = field(v, "to");
            let landing = || Landing {
                dest: *Dest::ENTRIES.iter().find(|d| d.serial_name() == text(to, "dest")).expect("a destination"),
                seat: int(to, "seat"),
                positions: positions(to, "positions"),
            };
            Decision::Cards(Cards {
                purpose: purpose(text(v, "purpose")),
                to: (!to.is_null()).then(landing),
                from: list(v, "from").iter().map(|p| p.as_str().and_then(place_in)).collect(),
                effect,
                step: maybe(v, "step"),
                hidden: flag(v, "hidden"),
                looked: list(v, "looked").iter().map(spot_in).collect(),
                by: field(v, "by").as_i64().map(|_| int(v, "by")),
                refused: list(v, "refused")
                    .iter()
                    .map(|r| (number(&r[0]), r[1].as_str().expect("why").to_string()))
                    .collect(),
                step_kind: kind.map(|k| {
                    let all = [StepKind::Cost, StepKind::Target, StepKind::Does];
                    all.into_iter().find(|x| x.name() == k).expect("a part of the effect")
                }),
                ..Cards::new(text(v, "why"), numbers(field(v, "among")), int(v, "min"), int(v, "max"))
            })
        }
        "zone" => Decision::Zone {
            among: zones(field(v, "among")),
            card: field(v, "card").as_i64().map(|_| int(v, "card")),
            positions: positions(v, "positions"),
            effect,
            closed: Vec::new(),
        },
        "position" => Decision::Position { card: int(v, "card"), among: positions(v, "among"), effect },
        "order" => Decision::Order {
            triggers: list(v, "triggers").iter().map(pending_in).collect(),
            labels: words(v, "labels"),
            by: field(v, "by").as_i64().map(|_| int(v, "by")),
        },
        "yesno" => Decision::YesNo {
            why: text(v, "why").to_string(),
            effect,
            by: field(v, "by").as_i64().map(|_| int(v, "by")),
        },
        "option" => Decision::Option { among: words(v, "among"), effect, by: None },
        "declare" => Decision::Declare {
            kind: *DeclareKind::ENTRIES.iter().find(|k| k.serial_name() == text(v, "kind")).expect("a declaration"),
            among: words(v, "among"),
            effect,
            open: flag(v, "open"),
        },
        other => panic!("no decision {other:?}"),
    }
}

// ---- duel-shortcuts -------------------------------------------------------------------------------------------------

/// `menu`: what a card offers a seat, and what its default gesture comes to.
fn menu(st: &Stage, sc: &Shortcuts, seat: i32, uid: i32) -> Value {
    let (s, catalog) = (st.state(), FactsCatalog(&st.facts));
    let plays: [&dyn Fn(i32) -> bool; 3] = [&|_| true, &|_| false, &|code| code % 2 == 1];
    let itself = plays.map(|p| if sc.plays_itself(s, seat, uid, &catalog, p) { "1" } else { "0" });
    let default = |sc: Option<&Shortcuts>, p: Option<&dyn Fn(i32) -> bool>| {
        verbs::default_with(s, seat, uid, &catalog, sc, p).serial_name()
    };
    let offered = verbs::offered(s, seat, uid, &catalog, Some(sc));
    let first: Vec<_> = offered.iter().take(3).map(|v| v.serial_name()).collect();
    let mut out = vec![
        json!(sc.has(s, seat, uid)),
        json!(itself.concat()),
        json!([default(Some(sc), None), default(Some(sc), Some(plays[0])), default(None, Some(plays[0]))]),
        json!(first.join(" ")),
    ];
    out.extend(
        sc.options(s, seat, uid)
            .iter()
            .map(|x| json!([x.uid, x.effect.as_str(), x.label, x.legal, x.why, x.verified, x.needs, x.words()])),
    );
    Value::Array(out)
}

/// A choice put to a chooser as the engine puts it, a name asked for first, or settled without it.
fn put_to(c: &mut dyn Chooser, put: &Value) -> Value {
    let d = decision_in(field(put, "d"));
    if let Some(told) = put.get("told") {
        c.told(&d, &numbers(told));
        return json!("told");
    }
    if matches!(d, Decision::Declare { .. })
        && let Some(code) = c.name(&d)
    {
        return json!(code);
    }
    json!(c.choose(&d))
}

fn put_all(c: &mut dyn Chooser, line: &Value) -> Vec<Value> {
    list(line, "puts").iter().map(|p| put_to(c, p)).collect()
}

fn used(st: &Stage, seat: i32, line: &Value) -> Result<Value, Thrown> {
    let (s, sc, catalog) = (st.state(), &st.shortcuts, FactsCatalog(&st.facts));
    let (uid, effect) = (int(line, "uid"), maybe(line, "effect"));
    let use_with = |c: &mut dyn Chooser| made_json(st, seat, &sc.used(s, seat, uid, effect.as_deref(), c));
    let made = [use_with(&mut First)?, use_with(&mut Cancels)?];
    let with = With { shortcuts: Some(sc), effect: effect.as_deref(), ..With::default() };
    let verb = |c: &mut dyn Chooser| {
        verbs::actions(s, seat, uid, DuelVerb::Shortcut, &catalog, &with, c).map(|r| result_json(&r))
    };
    let verbs = [verb(&mut First)?, verb(&mut Cancels)?];
    Ok(packed(made.into_iter().chain(verbs).collect()))
}

fn after(st: &Stage, seat: i32, line: &Value) -> Result<Value, Thrown> {
    let (s, moves) = (st.state(), actions_in(line));
    let made = st.shortcuts.by_hand(s, &st.shortcuts.table(s).fx, &moves, Some(seat))?;
    let (state, fx) = made.unzip();
    Ok(json!([
        state.map(|s| short(&text_of(&*s))),
        fx_text(fx.as_deref()),
        fx_text(st.shortcuts.after(s, &moves, Some(seat))?.fx.as_deref()),
        fx_text(st.fresh.after(s, &moves, None)?.fx.as_deref()),
    ]))
}

fn asked(st: &Stage, op: &str, seat: i32, line: &Value) -> Result<Value, Thrown> {
    let (s, catalog) = (st.state(), FactsCatalog(&st.facts));
    Ok(match op {
        "menu" => menu(st, &st.shortcuts, seat, number(line)),
        "fresh" => menu(st, &st.fresh, seat, number(line)),
        "asking" => {
            let ask = ask_in(line, answers_in(line.get("answers")));
            // Built as the window builds it: by a card's use or the chain's, and an answer at a time.
            let start = match ask {
                ShortcutAsk::Use { uid, effect, answers } => {
                    ShortcutAsking::used(uid, seat, effect.as_deref(), answers)
                }
                ShortcutAsk::Resolve { all, .. } => ShortcutAsking::resolve(seat, all),
            };
            let asking = given_in(field(line, "given")).iter().fold(start, |a, g| match g {
                Given::Pick(answer) => a.answer(answer),
                Given::Name(code) => a.named(*code),
            });
            let back = asking.back().map(|b| b.given.iter().map(given_el).collect::<Vec<_>>());
            json!([step_json(st, &asking)?, asking.uid(), back])
        }
        "answered" => {
            let mut out = Vec::new();
            for t in list(line, "tries") {
                let ask = ask_in(line, answers_in(t.get("answers")));
                let (mut first, mut cancels) = (First, Cancels);
                let fallback: Option<&mut dyn Chooser> = if flag(t, "first") {
                    Some(&mut first)
                } else if flag(t, "cancel") {
                    Some(&mut cancels)
                } else {
                    None
                };
                let r = shortcut_line::answered(&ask, &st.shortcuts, s, seat, &catalog, 0, fallback)?;
                out.push(made_json(st, seat, &r)?);
            }
            packed(out)
        }
        "use" => used(st, seat, line)?,
        "resolve" | "resolve fresh" => {
            let sc = if op == "resolve" { &st.shortcuts } else { &st.fresh };
            let (mut first, mut cancels) = (First, Cancels);
            let chooser: &mut dyn Chooser = if flag(line, "first") { &mut first } else { &mut cancels };
            made_json(st, seat, &sc.resolve(s, seat, &catalog, chooser, flag(line, "all"))?)?
        }
        "results" => {
            let tags = list(line, "tags").iter().map(|t| (!t.is_null()).then(|| read(t))).collect();
            let r = ShortcutResult {
                actions: actions_in(field(line, "actions")),
                tags,
                problem: maybe(line, "no"),
                cancelled: flag(line, "cancelled"),
                said: text(line, "said").to_string(),
                note: maybe(line, "note"),
                ..ShortcutResult::default()
            };
            json!([r.ok(), made_json(st, seat, &r)?])
        }
        "written" => json!(st.shortcuts.written(s, number(line))),
        "after" => after(st, seat, line)?,
        "chooser" => {
            let secret = field(line, "secret").as_i64().expect("a secret");
            let mut first = First;
            let fallback: Option<&mut dyn Chooser> = if flag(line, "first") { Some(&mut first) } else { None };
            let pool = st.names.clone();
            let names: shortcuts::Names = Rc::new(move |w| known(&pool, w));
            let answers = answers_in(line.get("answers"));
            let mut c = AnswerChooser::new(&answers, s, seat, &catalog, secret, fallback, Some(names));
            let mut out = put_all(&mut c, line);
            out.push(json!(c.question));
            Value::Array(out)
        }
        "window" => shown(st, seat, line),
        other => panic!("an ask this lane does not know: {other:?}"),
    })
}

fn at_stage(input: &Value) -> Value {
    let st = Stage::of(input);
    let answers = |ask: &Value| {
        let (op, seat) = (text(ask, "op"), int(ask, "seat"));
        let lines = list(ask, "lines").iter();
        json!(lines.map(|l| asked(&st, op, seat, l).expect("Kotlin throws nowhere here")).collect::<Vec<_>>())
    };
    Value::Array(list(input, "asks").iter().map(answers).collect())
}

/// `an effect by its name`, and what the table says when there is no Shortcut to use.
fn finding(input: &Value) -> Value {
    let scripts: Vec<_> = words(input, "scripts").iter().map(|s| script(s)).collect();
    let asked = words(input, "words");
    json!({
        "labels": scripts.iter().map(|s| {
            s.effects.iter().enumerate().map(|(i, e)| shortcuts::label(e, i)).collect::<Vec<_>>()
        }).collect::<Vec<_>>(),
        "found": scripts.iter().map(|s| {
            asked.iter().map(|w| shortcuts::find(&s.effects, w).map_or("-", |e| &*e.id).to_string()).collect::<Vec<_>>()
        }).collect::<Vec<_>>(),
        "says": [
            shortcuts::NO_SCRIPT, shortcuts::NONE_AT_TABLE, shortcuts::NOT_YOURS, shortcuts::NOT_NOW,
            &shortcuts::MAX_LINKS.to_string(), shortcuts::NO_SHORTCUTS,
        ],
    })
}

/// `the answers a line gives`.
fn answers(input: &Value) -> Value {
    let split = |line: &String| {
        let words: Vec<String> = line.split(' ').map(str::to_string).collect();
        let (before, a) = ShortcutAnswers::split(&words);
        let starts: String = words.iter().map(|w| if ShortcutAnswers::starts(w) { '1' } else { '0' }).collect();
        json!([before, answers_json(&a), a.words(), a.is_empty(), starts])
    };
    let place = |w: &String| shortcut_line::position_of(w).map_or("-", CardPosition::serial_name);
    json!({
        "keys": shortcut_line::KEYS.iter().map(|(a, b)| format!("{a} {b}")).collect::<Vec<_>>(),
        "split": words(input, "lines").iter().map(split).collect::<Vec<_>>(),
        "positions": words(input, "positions").iter().map(place).collect::<Vec<_>>(),
        "said": CardPosition::ENTRIES.iter().map(|p| shortcut_line::position_word(*p)).collect::<Vec<_>>(),
    })
}

/// `answers replayed`.
fn replayed(line: &Value) -> Value {
    let mut c = ReplayChooser::new(&given_in(field(line, "given")));
    let mut out = put_all(&mut c, line);
    out.push(json!(c.asked.len()));
    out.push(c.question.as_ref().map_or(Value::Null, decision_el));
    Value::Array(out)
}

/// `the cards placed on the way`.
fn placing(line: &Value) -> Value {
    let given = given_in(field(line, "given"));
    let start = ShortcutAsking::used(7, 0, None, ShortcutAnswers::default());
    let asking = ShortcutAsking { given, ..start };
    placed_json(&asking, &list(line, "asked").iter().map(decision_in).collect::<Vec<_>>())
}

/// `duel-shortcuts`: what each card's written effects offer, a use made with the answers a line or the window gives, and
/// the chain resolved as written.
pub fn duel_shortcuts(input: &Value) -> Value {
    match text(input, "op") {
        "find" => finding(input),
        "answers" => answers(input),
        "replay" => Value::Array(list(input, "lines").iter().map(replayed).collect()),
        "placed" => Value::Array(list(input, "lines").iter().map(placing).collect()),
        "table" => at_stage(input),
        other => panic!("an op this lane does not know: {other:?}"),
    }
}

// ---- duel-shortcut-window -------------------------------------------------------------------------------------------

const BODIES: [Body; 8] =
    [Body::Which, Body::Option, Body::YesNo, Body::Pick, Body::Place, Body::Position, Body::Order, Body::Declare];

fn chip_words(allowed: &[CardPosition], link: bool, whole: bool) -> String {
    let said = |c: &window::Chip| {
        let why = c.why.unwrap_or("null");
        let at = if whole { format!("{} ", c.position.serial_name()) } else { String::new() };
        format!("{at}{} {} {} {why}", c.word, c.key, c.allowed)
    };
    window::chips(allowed, link).iter().map(said).collect::<Vec<_>>().join(" | ")
}

fn cards_shown(c: &Cards, s: &DuelState, seat: i32, secret: i64, put: &mut dyn FnMut(&str, Value)) {
    put("verb", json!(window::verb(c)));
    put("many", json!(window::how_many(c)));
    put("places", json!([window::places(c, seat, false), window::places(c, seat, true)]));
    put("ready", json!((0..5).map(|n| if window::ready(c, n) { '1' } else { '0' }).collect::<String>()));
    put("waiting", json!((0..5).map(|n| window::waiting(c, n)).collect::<Vec<_>>()));
    let group = |g: &window::Group| json!([g.place.map(|p| place_word(Some(p))), g.head, g.coord, g.indices, g.none]);
    put("groups", json!(window::groups(c, s, seat).iter().map(group).collect::<Vec<_>>()));
    put("coords", json!(c.among.iter().map(|u| window::coord(s, *u, seat, secret)).collect::<Vec<_>>()));
}

/// `shownJson`: a question as the window shows it.
fn shown(st: &Stage, seat: i32, line: &Value) -> Value {
    let (s, catalog) = (st.state(), FactsCatalog(&st.facts));
    let secret = field(line, "secret").as_i64().expect("a secret");
    let d = &decision_in(field(line, "d"));
    let asked: Vec<Decision> =
        line.get("asked").and_then(Value::as_array).map(|a| a.iter().map(decision_in).collect()).unwrap_or_default();
    let which = flag(line, "which");
    let mut out = Map::new();
    let mut put = |key: &str, v: Value| {
        out.insert(key.to_string(), v);
    };
    put("body", json!(screaming(&window::body(d, which))));
    put("table", json!(window::on_table(d)));
    put("sentence", json!(window::sentence(d, s, seat, &catalog)));
    put("step", json!(window::step(d)));
    let crumbs = window::crumbs(d, &asked, which);
    let crumb = |c: &window::Crumb| format!("{}:{}", c.word, screaming(&c.state));
    put("crumbs", json!(crumbs.iter().map(crumb).collect::<Vec<_>>().join(" ")));
    put("count", json!(once((0..3).map(|n| window::count(d, n)))));
    let zone_and_position = [
        (None, None),
        (Some("M3"), None),
        (None, Some(CardPosition::FaceUpDef)),
        (Some("S2"), Some(CardPosition::FaceDownDef)),
    ];
    let names: [&[&str]; 3] = [&[], &["Example Oru"], &["Example Oru", "Example Vell"]];
    let enter = names.iter().flat_map(|n| {
        let picked: Vec<String> = n.iter().map(|w| (*w).to_string()).collect();
        zone_and_position.map(|(z, p)| window::enter(d, &picked, z, p))
    });
    put("enter", json!(once(enter)));
    let mut asking = ShortcutAsking::used(1, seat, None, ShortcutAnswers::default());
    asking.given = line.get("given").map(given_in).unwrap_or_default();
    let last = window::last_words(&asking, &asked, s, seat, &catalog);
    put("back", json!([window::back(&asking, None), window::back(&asking, last.as_deref())]));
    put("last", json!(last));
    match d {
        Decision::Zone { positions, .. } => {
            put("chips", json!([chip_words(positions, false, false), chip_words(positions, true, false)]));
        }
        Decision::Cards(c) => cards_shown(c, s, seat, secret, &mut put),
        _ => {}
    }
    Value::Object(out)
}

/// Each once, in the order they came.
fn once(all: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in all {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

fn float(word: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(word, 16).expect("a float's bits"))
}

fn bits(v: f32) -> String {
    format!("{:x}", v.to_bits())
}

fn slot_in(v: &Value) -> Slot {
    let parts: Vec<f32> = v.as_str().expect("a rectangle").split(' ').map(float).collect();
    Slot { left: parts[0], top: parts[1], width: parts[2], height: parts[3] }
}

fn slot_words(s: &Slot) -> String {
    [s.left, s.top, s.width, s.height].map(bits).join(" ")
}

fn layout_in(v: &Value) -> Table {
    let size = slot_in(field(v, "size"));
    Table {
        width: size.width,
        height: size.height,
        field: slot_in(field(v, "field")),
        near_hand: v.get("near").map(slot_in),
        far_hand: v.get("far").map(slot_in),
        two_sided: flag(v, "two"),
        far_hand_folded: flag(v, "folded"),
    }
}

/// `where the window stands`.
fn standing(input: &Value) -> Value {
    let tables: Vec<Table> = list(input, "tables").iter().map(layout_in).collect();
    let of = |x: &Value| &tables[usize::try_from(int(x, "t")).expect("a table")];
    let size = |x: &Value, key: &str| float(text(x, key));
    let place = |x: &Value| {
        let lit: Vec<Slot> = list(x, "lit").iter().map(slot_in).collect();
        let p = window::place(of(x), &lit, size(x, "height"), flag(x, "table"), flag(x, "phone"));
        format!("{} {}", screaming(&p.band), slot_words(&p.slot))
    };
    let beside = |x: &Value| {
        let at = slot_in(field(x, "at"));
        slot_words(&window::beside(of(x), &at, size(x, "width"), size(x, "height"), flag(x, "hand"), size(x, "gap")))
    };
    let menus = |x: &Value| {
        let [table, card, menu] = ["table", "card", "menu"].map(|of| slot_in(field(x, of)));
        let stands = |hand: bool, unit: f32| {
            slot_words(&window::menu((table.width, table.height), &card, (menu.width, menu.height), hand, unit))
        };
        [stands(false, 1.0), stands(false, 2.625), stands(true, 1.0), stands(true, 2.625)]
    };
    let among: Vec<String> = list(input, "among").iter().filter_map(Value::as_str).map(String::from).collect();
    let declared: Vec<String> = list(input, "typed")
        .iter()
        .map(|typed| {
            let typed = typed.as_str();
            let each = (0..among.len()).map(|at| window::declared(&among, typed, at));
            let each: Vec<String> = each.map(|i| i.map_or("null".into(), |i| i.to_string())).collect();
            format!("{:?} [{}]", window::offered(&among, typed), each.join(", "))
        })
        .collect();
    json!({
        "place": list(input, "place").iter().map(place).collect::<Vec<_>>(),
        "menus": list(input, "menus").iter().map(menus).collect::<Vec<_>>(),
        "beside": list(input, "beside").iter().map(beside).collect::<Vec<_>>(),
        "pairs": list(input, "pairs").iter().map(|p| bits(window::overlap(&slot_in(&p[0]), &slot_in(&p[1])))).collect::<Vec<_>>(),
        "declared": declared,
    })
}

/// `the window's words`.
fn the_words(input: &Value) -> Value {
    let who: Vec<Option<&str>> = list(input, "who").iter().map(Value::as_str).collect();
    let among: Vec<Vec<Zone>> = list(input, "among").iter().map(zones).collect();
    let key = |k: &Value| {
        let (kind, index) = (zone_kind(k[0].as_str().expect("a kind")), number(&k[1]));
        let found =
            |zs: &Vec<Zone>| window::zone_for(zs, kind, index).map_or(-1, |i| i32::try_from(i).expect("an index"));
        among.iter().map(found).collect::<Vec<_>>()
    };
    let allowed = |l: &Value| {
        let l: Vec<CardPosition> =
            l.as_array().expect("positions").iter().map(|p| position(p.as_str().expect("a position"))).collect();
        [chip_words(&l, false, true), chip_words(&l, true, true)]
    };
    let or = |l: &Value| {
        let l: Vec<&str> = l.as_array().expect("words").iter().map(|w| w.as_str().expect("a word")).collect();
        window::or(&l)
    };
    let zone = |z: &Zone| format!("{} {} {}", window::zone_label(z, 0), window::zone_label(z, 1), window::zone_key(z));
    let from = |p: &String| {
        let p = place_in(p);
        [window::from(p.as_ref(), 0), window::from(p.as_ref(), 1)]
    };
    let needs = |s: &String| script(s).effects.iter().map(window::needs).collect::<Vec<_>>();
    let foot = [false, true].map(|mac| BODIES.map(|b| window::keys(b, mac)));
    json!({
        "who": who.iter().map(|c| who.iter().map(|l| window::who(*c, *l)).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "or": list(input, "lists").iter().map(or).collect::<Vec<_>>(),
        "dest": Dest::ENTRIES.iter().map(|d| window::dest_words(*d)).collect::<Vec<_>>(),
        "chips": list(input, "allowed").iter().map(allowed).collect::<Vec<_>>(),
        "zones": zones(field(input, "zones")).iter().map(zone).collect::<Vec<_>>(),
        "from": words(input, "from").iter().map(from).collect::<Vec<_>>(),
        "keys": list(input, "keys").iter().map(key).collect::<Vec<_>>(),
        "foot": foot,
        "needs": words(input, "scripts").iter().map(needs).collect::<Vec<_>>(),
    })
}

/// `duel-shortcut-window`: what the window that asks a Shortcut's choices says of each, and where it stands.
pub fn duel_shortcut_window(input: &Value) -> Value {
    match text(input, "op") {
        "words" => the_words(input),
        "stand" => standing(input),
        "table" => at_stage(input),
        other => panic!("an op this lane does not know: {other:?}"),
    }
}
