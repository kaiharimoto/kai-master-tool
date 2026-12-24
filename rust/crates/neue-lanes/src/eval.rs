//! R6.7a's third lanes, Test scores, in the shapes `ParityEval.kt` wrote Kotlin's answers: `ai-eval`, `ai-eval-sets`,
//! `ai-trust`, `ai-trials`, `ai-puzzles` and `ai-optimize`. A text that names printed cards stands by its length and SHA-256.

use neue_core::ai::ai_demo;
use neue_core::ai::chat::Usage;
use neue_core::ai::check::fact_check::{Claim, FACT, Verdict};
use neue_core::ai::eval::decklist_pictures;
use neue_core::ai::eval::eval_sets;
use neue_core::ai::eval::optimizations::{self, Case, OptimizeTable};
use neue_core::ai::eval::puzzle_solver::{self, Solved};
use neue_core::ai::eval::puzzle_table::{self, PuzzleTable, PuzzleTurn};
use neue_core::ai::eval::puzzles::{self, Puzzle, PuzzleGoal, PuzzleSetup, PuzzleSlot};
use neue_core::ai::eval::trials::{self, Arm};
use neue_core::ai::eval::trust_words::{self, Bars};
use neue_core::ai::eval::{self, EvalItem, EvalRun, EvalSet, Graded, Grader, ItemOutcome};
use neue_core::ai::proposals::proposals;
use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::DuelAction;
use neue_core::duel::effects::fx_facts::FxCard;
use neue_core::duel::log::{DuelCodec, DuelRecord};
use neue_core::duel::mapper::puzzle::board_goal::BoardGoal;
use neue_core::duel::rules;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin::double_to_string as dec;
use neue_core::kotlin::length;
use neue_core::kotlinx;
use neue_parity::{Within, near};
use serde_json::{Value, json};
use std::rc::Rc;

use crate::input::text;
use crate::world_desk::{int, long, many, name, opt, or_null, real, sha, steps, words};

/// What a logarithm's number is held to.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

fn held(t: &str) -> String {
    format!("{} {}", length(t), sha(t))
}

fn said(g: &Graded) -> String {
    format!("{} {}", g.pass, g.read)
}

fn held_grade(g: &Graded) -> String {
    format!("{} {}", g.pass, held(&g.read))
}

fn owned(all: &[&str]) -> Vec<String> {
    all.iter().map(ToString::to_string).collect()
}

fn places(w: &str) -> u32 {
    w.parse().expect("places")
}

/// A grader in words: its kind, then what it holds.
fn grader(w: &[&str]) -> Grader {
    match w[0] {
        "percent" => Grader::Percent { expected: real(w[1]), decimals: places(w[2]) },
        "yes" | "no" => Grader::YesNo(w[0] == "yes"),
        "number" => Grader::Number(int(w[1])),
        "decklist" => Grader::Decklist(w[1..].chunks(2).map(|c| (c[0].to_string(), int(c[1]))).collect()),
        "planted" => Grader::Planted { has_error: w[1] == "true", about: owned(&w[2..]) },
        "puzzle" => Grader::Puzzle(w[1].to_string()),
        _ => Grader::Optimize(w[1].to_string()),
    }
}

fn kept(t: Option<&str>) -> Vec<String> {
    let all = eval::read(t);
    let run = |r: &EvalRun| format!("{} {} {} {}", r.set, r.at, dec(r.pass_at_1()), dec(r.pass_all()));
    let newest = eval::latest(&all).into_iter().map(|r| format!("{} {} {}", r.set, r.tokens_in, r.at));
    all.iter().map(run).chain(newest).chain([eval::write(&all).expect("a log")]).collect()
}

/// `ai-eval`.
pub fn ai_eval(input: &Value) -> Value {
    match text(input, "op") {
        "grade" => {
            let by: Vec<Grader> = steps(input, "by").iter().map(|w| grader(w)).collect();
            let mut out = Vec::new();
            for a in words(input, "answers") {
                out.push(eval::answer_line(a).to_string());
                out.extend(by.iter().map(|g| said(&eval::grade(g, a))));
            }
            json!(out)
        }
        "key" => words(input, "of").iter().map(|n| eval::key(n)).collect(),
        "planted" => {
            let claim = |w: &Vec<&str>| Claim {
                claim: w[0].to_string(),
                verdict: match w[2] {
                    "WRONG" => Verdict::Wrong,
                    "OK" => Verdict::Ok,
                    _ => Verdict::Unsure,
                },
                correction: w[1].to_string(),
                source: String::new(),
                kind: FACT.to_string(),
                checked: true,
            };
            let claims: Vec<Claim> = steps(input, "claims").iter().map(claim).collect();
            let about = owned(&words(input, "about"));
            json!([said(&eval::planted(text(input, "mistaken") == "true", &about, &claims))])
        }
        "log" => json!(kept(Some(text(input, "text")))),
        "log-name" => {
            let names = words(input, "of").into_iter().map(eval::path);
            names.chain([eval::KEEP.to_string()]).chain(kept(None)).collect()
        }
        op => panic!("no such question {op}"),
    }
}

// ---- The sets --------------------------------------------------------------------------------------------------------

fn key(g: &Grader) -> String {
    match g {
        Grader::Percent { expected, decimals } => format!("percent {} {decimals}", dec(*expected)),
        Grader::YesNo(yes) => format!("yes-no {yes}"),
        Grader::Number(n) => format!("number {n}"),
        Grader::Decklist(cards) => {
            let rows: Vec<String> = cards.iter().map(|(n, k)| format!("{k} {n}")).collect();
            format!("decklist {}", held(&rows.join("\n")))
        }
        Grader::Planted { has_error, about } => format!("planted {has_error} {}", held(&about.join("\n"))),
        Grader::Puzzle(id) => format!("puzzle {id}"),
        Grader::Optimize(id) => format!("optimize {id}"),
    }
}

/// `ai-eval-sets`.
pub fn ai_eval_sets(input: &Value) -> Value {
    match text(input, "op") {
        "set" => {
            let Some(s) = eval_sets::by_id(text(input, "id")) else { return json!(["null"]) };
            let item = |i: &EvalItem| {
                let look = or_null(i.picture.as_ref().map(|p| name(&p.look)));
                format!("{} {} {} {} {look}", i.id, held(&i.prompt), key(&i.grader), held(&i.source))
            };
            let head =
                [s.id.clone(), s.title.clone(), s.about.clone(), s.checker.to_string(), s.regression.to_string()];
            head.into_iter().chain(s.items.iter().map(item)).collect()
        }
        "own" => {
            let head = [held(eval_sets::INSTRUCTIONS), eval_sets::CARD_TRUTH_READ.to_string()];
            let ids = [
                eval_sets::HAND_ODDS,
                eval_sets::RULINGS,
                eval_sets::DECKLISTS,
                eval_sets::DECKLIST_PICTURES,
                eval_sets::PLANTED,
                eval_sets::CARD_TRUTH,
                eval_sets::PUZZLES,
                eval_sets::OPTIMIZE,
            ];
            assert_eq!(eval_sets::all().iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ids, "the sets by name");
            head.into_iter().chain(ids.map(str::to_string)).collect()
        }
        "pictures" => {
            let one = |p: decklist_pictures::DecklistPicture| {
                let sections = many(p.sections.iter().map(|(name, rows)| format!("{name} {}", rows.len())));
                let rows: Vec<String> =
                    p.sections.iter().flat_map(|s| s.1).map(|(n, card)| format!("{n} {card}")).collect();
                let rows = held(&rows.join("\n"));
                format!("{} {} {sections} {rows} {}", name(&p.look), held(p.title), p.expected().len())
            };
            decklist_pictures::all().into_iter().map(one).collect()
        }
        "demo" => {
            let one = |s: &ai_demo::Scene| {
                let words = [s.title, s.caption, s.person, s.reply, &s.activity.join("\n")].map(held);
                words.into_iter().chain([s.activity.len().to_string()]).collect::<Vec<_>>()
            };
            ai_demo::SCENES.iter().flat_map(one).collect()
        }
        op => panic!("no such question {op}"),
    }
}

// ---- A score in words ------------------------------------------------------------------------------------------------

fn made(kind: &str, items: &[&str]) -> EvalSet {
    let (flags, id) = kind.split_once(' ').expect("a kind and an id");
    let item = |id: &&str| {
        let planted = |has_error| Grader::Planted { has_error, about: Vec::new() };
        let grader = match id.chars().last() {
            Some('!') => planted(true),
            Some('?') => planted(false),
            _ => Grader::YesNo(true),
        };
        EvalItem { id: (*id).to_string(), prompt: "q".to_string(), grader, source: String::new(), picture: None }
    };
    EvalSet {
        id: id.to_string(),
        title: "T".to_string(),
        about: "a".to_string(),
        items: items.iter().map(item).collect(),
        checker: flags.contains('c'),
        regression: flags.contains('r'),
    }
}

fn outcome(id: &str, passes: i32, tries: i32, first_pass: bool) -> ItemOutcome {
    ItemOutcome { id: id.to_string(), passes, tries, first_pass, read: String::new(), answer: String::new(), ms: 0 }
}

fn ran(tries: i32, early: bool, items: &[Vec<&str>]) -> EvalRun {
    EvalRun {
        set: "s".to_string(),
        connection: "c".to_string(),
        model: String::new(),
        at: 0,
        tries,
        items: items.iter().map(|w| outcome(w[0], int(w[1]), int(w[2]), w[3] == "true")).collect(),
        tokens_in: 0,
        tokens_out: 0,
        stopped_early: early,
    }
}

fn bars(b: Bars) -> String {
    format!("{} {}", dec(b.rely), dec(b.check))
}

/// `ai-trust`.
pub fn ai_trust(input: &Value) -> Value {
    match text(input, "op") {
        "verdict" => {
            let set = made(text(input, "kind"), &words(input, "items"));
            let early = words(input, "early");
            let now = ran(int(text(input, "tries")), early[0] == "true", &steps(input, "run"));
            let was = ran(1, early[1] == "true", &steps(input, "before"));
            let greedy = text(input, "greedy").parse().expect("a count");
            let words = |g| or_null(trust_words::verdict(&set, &now, g).map(trust_words::Verdict::words));
            let c = trust_words::checker(&set, &now);
            json!([
                words(None),
                words(Some(greedy)),
                dec(trust_words::share(&set, &now)),
                format!("{} {} {} {}", c.caught, c.planted, c.alarms, c.clean),
                or_null(trust_words::regressed(&set, Some(&was), &now)),
                or_null(trust_words::regressed(&set, None, &now)),
                trust_words::bars_words(&set),
                bars(trust_words::bars(&set)),
            ])
        }
        "bars" => {
            use trust_words::Verdict as V;
            let all = [trust_words::ANSWERS, trust_words::CHECKER, trust_words::PUZZLES, trust_words::REGRESSION];
            let alarms = [trust_words::ALARMS_RELY, trust_words::ALARMS_CHECK].map(|n| n.to_string());
            let verdicts = [V::Rely, V::Check, V::Yourself].map(|v| v.words().to_string());
            let precise = [0, 1, 2, 5].map(trust_words::precision);
            all.into_iter().map(bars).chain(alarms).chain(verdicts).chain(precise).collect()
        }
        "gist" => {
            let most: Vec<usize> = words(input, "most").iter().map(|n| n.parse().expect("a count")).collect();
            assert_eq!(most[0], trust_words::GIST, "a gist's own length");
            let all = words(input, "of");
            all.iter().flat_map(|t| most.iter().map(|n| trust_words::gist(t, *n))).collect()
        }
        "miss" => {
            let one = |w: &Vec<&str>| {
                let item = (w[1] != "-").then(|| EvalItem {
                    id: "i".to_string(),
                    prompt: "Is it so?".to_string(),
                    grader: grader(&w[1..]),
                    source: String::new(),
                    picture: None,
                });
                let o = ItemOutcome { read: w[0].to_string(), ..outcome("i9", 0, 1, false) };
                let m = trust_words::miss(item.as_ref(), &o, trust_words::GIST);
                format!("{} {} {}", m.id, m.question, m.verdict)
            };
            steps(input, "of").iter().map(one).collect()
        }
        op => panic!("no such question {op}"),
    }
}

// ---- Two ways read as pairs ------------------------------------------------------------------------------------------

fn pair((a, b): (f64, f64)) -> String {
    format!("({}, {})", dec(a), dec(b))
}

/// `ai-trials`.
pub fn ai_trials(input: &Value) -> Value {
    match text(input, "op") {
        "read" => {
            let items = |key| steps(input, key).iter().map(|w| outcome(w[0], 1, 1, w[1] == "true")).collect();
            let dollars: Vec<Option<f64>> = words(input, "dollars").iter().map(|d| opt(d).map(real)).collect();
            let asked: Vec<i32> = words(input, "asked").iter().map(|n| int(n)).collect();
            let a = Arm { items: items("first"), dollars: dollars[0], asked: asked[0], over_budget: asked[1] };
            let b = Arm { items: items("second"), dollars: dollars[1], asked: 0, over_budget: asked[2] };
            let r = trials::read(&a, &b);
            let call = match r.call() {
                trials::Call::FirstBetter => "0",
                trials::Call::SecondBetter => "1",
                trials::Call::NoDifference => "2",
            };
            let head = [
                r.n.to_string(),
                r.pass.0.to_string(),
                r.pass.1.to_string(),
                pair(r.range.0),
                pair(r.range.1),
                r.only.0.to_string(),
                r.only.1.to_string(),
                String::new(),
                or_null(r.per_pass.0.map(dec)),
                or_null(r.per_pass.1.map(dec)),
                r.asked.to_string(),
                r.unpaired.to_string(),
                call.to_string(),
                call.to_string(),
                format!("{} {}", r.over.0, r.over.1),
            ];
            let said = head.into_iter().chain(r.advised_words("The advised", "the other")).chain(r.crew_words());
            let mut said: Vec<Value> = said.map(Value::from).collect();
            // A sign test's is a logarithm's.
            said[7] = near(r.p, NEAR);
            json!(said)
        }
        "held" => {
            let o = ItemOutcome {
                read: text(input, "read").to_string(),
                answer: "a".to_string(),
                ms: 9,
                ..outcome("i", 2, 3, true)
            };
            let one = |spent: &&str| {
                let h = trials::held(&o, long(spent));
                format!(
                    "ItemOutcome(id={}, passes={}, tries={}, firstPass={}, read={}, answer={}, ms={})",
                    h.id, h.passes, h.tries, h.first_pass, h.read, h.answer, h.ms
                )
            };
            words(input, "spent").iter().map(one).collect()
        }
        "own" => {
            let spec = trials::scouts_tool();
            let tool = format!(
                "{} {} {} {} {} {}",
                spec.name,
                spec.description,
                json::to_text(&Element::Object(spec.schema.clone())),
                name(&spec.group),
                spec.destructive,
                spec.phase
            );
            let tokens = |w: &Vec<&str>| {
                let u = Usage {
                    input: long(w[0]),
                    output: long(w[1]),
                    cache_read: long(w[2]),
                    cache_write: long(w[3]),
                    ..Usage::default()
                };
                trials::tokens(&u).to_string()
            };
            let head = [
                trials::ENV.to_string(),
                trials::EXECUTOR.to_string(),
                trials::ADVISOR.to_string(),
                trials::ALONE.to_string(),
                dec(trials::ALPHA),
                many(trials::SETS),
                trials::BUDGET.to_string(),
                trials::SCOUTS.to_string(),
                dec(trials::ALPHA),
                many(trials::SETS),
                tool,
            ];
            head.into_iter().chain(steps(input, "usage").iter().map(tokens)).collect()
        }
        op => panic!("no such question {op}"),
    }
}

// ---- The duel puzzles ------------------------------------------------------------------------------------------------

fn turn(t: &PuzzleTurn) -> String {
    let (summoned, changed, attacked) = (many(&t.summoned), many(&t.changed), many(&t.attacked));
    format!("{} {summoned} {changed} {attacked} {} {}", t.normal_used, t.tributes, t.moves)
}

fn puzzle(input: &Value) -> &'static Puzzle {
    puzzles::by_id(text(input, "id")).expect("a puzzle")
}

fn record(r: &DuelRecord) -> String {
    held(&DuelCodec::encode(r).expect("a record"))
}

fn line(all: &[DuelAction]) -> String {
    let each = all.iter().map(|a| kotlinx::encode(a, &DuelCodec::JSON).expect("writes"));
    format!("[{}]", each.collect::<Vec<_>>().join(","))
}

fn actions(t: &str) -> Vec<DuelAction> {
    let Ok(Element::Array(all)) = json::parse_strict(t) else { panic!("no line of actions: {t}") };
    all.iter().map(|a| kotlinx::decode(&json::to_text(a), &DuelCodec::JSON).expect("an action")).collect()
}

/// Moves put to the referee as they are.
fn refereed(input: &Value) -> Vec<String> {
    let whole = puzzles::start(puzzle(input), 1).expect("a table").state;
    let laid = rules::apply_all(&whole, &actions(text(input, "turned")), None).expect("a table").expect("turned");
    let mut state = (*laid).clone();
    state.phase = *DuelPhase::ENTRIES.iter().find(|p| p.serial_name() == text(input, "phase")).expect("a phase");
    state.active = int(text(input, "active"));
    let state = Rc::new(state);
    let sets = steps(input, "sets");
    let held_in = |i: usize| sets[i].iter().map(|u| int(u)).collect();
    let now = PuzzleTurn {
        normal_used: text(input, "used") == "true",
        summoned: held_in(0),
        changed: held_in(1),
        attacked: held_in(2),
        tributes: int(text(input, "tributes")),
        moves: int(text(input, "moves")),
    };
    let (seat, budget) = (int(text(input, "seat")), int(text(input, "budget")));
    let one = |t: &&str| match puzzle_table::admit(&state, &now, seat, &actions(t), budget) {
        Err(why) => format!("no {}", held(&why)),
        Ok(made) => format!("yes {} {} {}", held(&line(&made.actions)), turn(&made.turn), made.fx.len()),
    };
    words(input, "asks").iter().map(one).collect()
}

/// Ops played one call at a time, and how the table stands after them.
fn played(p: &Puzzle, calls: &[&str]) -> Vec<String> {
    let mut t = PuzzleTable::new(p).expect("a table");
    let mut out = Vec::new();
    for c in calls {
        let made = t.play(&[c]);
        out.push(many(made.iter().map(|x| format!("{} {}", x.ok, held(&format!("{}\n{}", x.line, x.said))))));
    }
    let at = t.position();
    out.push(t.lines.len().to_string());
    out.push(turn(&at.turn));
    out.push(held_grade(&t.grade()));
    out.push(held(&t.table_words().expect("a brief")));
    out.push(held(&t.menu(160).expect("a menu")));
    let moves = t.moves(&at).expect("moves");
    out.push(many(moves.iter().map(|(op, next)| format!("{op} {}", turn(&next.turn)))));
    out.push(record(&at.game.record("x", None, None, 0)));
    out
}

fn solved(s: &Solved) -> String {
    format!("{} {} {}", or_null(s.line.as_ref().map(many)), s.complete, s.positions)
}

fn goal(g: &BoardGoal) -> String {
    match g {
        BoardGoal::TheirLp(n) => format!("TheirLp(atMost={n})"),
        BoardGoal::YourLp(n) => format!("YourLp(atLeast={n})"),
        BoardGoal::TheirFieldClear => "TheirFieldClear".to_string(),
        BoardGoal::Control(code) => format!("Control(code={code})"),
        BoardGoal::All(all) => format!("All(all={})", many(all.iter().map(goal))),
        other => panic!("no goal of a puzzle: {other:?}"),
    }
}

fn one_puzzle(p: &Puzzle) -> Vec<String> {
    let state = puzzles::start(p, 1).expect("a table").state;
    let mut t = PuzzleTable::new(p).expect("a table");
    t.play(p.wrong);
    let (met, read) = t.met();
    let from = puzzle_solver::solve(p, Some(&t.position()), puzzle_solver::MOST_POSITIONS).expect("a search");
    let whole = |most| solved(&puzzle_solver::solve(p, None, most).expect("a search"));
    let position = puzzles::position(p, 9).expect("a position");
    let grade = |g: fn(&Puzzle) -> Result<Graded, _>| held_grade(&g(p).expect("a grade"));
    let monsters = |seat| many(puzzles::monsters(&state, seat));
    vec![
        held(&puzzles::prompt(p)),
        held(&p.goal.words()),
        goal(&PuzzleGoal::on_boards(&p.goal)),
        p.budget.to_string(),
        p.solution.len().to_string(),
        format!("{} {}", monsters(puzzles::YOU), monsters(puzzles::THEM)),
        grade(puzzle_table::nothing),
        grade(puzzle_table::solved),
        grade(puzzle_table::greedy),
        grade(puzzle_table::searched),
        held(&read),
        met.to_string(),
        whole(puzzle_solver::MOST_POSITIONS),
        solved(&from),
        whole(3),
        format!(
            "{} {} {} {} {} {}",
            position.version, position.id, position.seat, position.knows, position.from, position.created
        ),
        held(&position.title),
        record(&position.record),
        record(&puzzles::start(p, 77).expect("a table").record("x", None, None, 0)),
    ]
}

/// The puzzles' cards, in the order of Kotlin's list.
fn codes() -> Vec<i32> {
    [puzzles::BLUE_EYES, puzzles::DARK_MAGICIAN, puzzles::RED_EYES, puzzles::GAIA, puzzles::SUMMONED_SKULL]
        .into_iter()
        .chain([puzzles::ALEXANDRITE, puzzles::GEMINI_ELF, puzzles::VORSE_RAIDER, puzzles::LUSTER_DRAGON])
        .chain([puzzles::LA_JINN, puzzles::BATTLE_OX, puzzles::ROGUE_DOLL, puzzles::CELTIC_GUARDIAN])
        .chain([puzzles::FERAL_IMP, puzzles::MYSTICAL_ELF, puzzles::GIANT_SOLDIER, puzzles::BABY_DRAGON])
        .chain([puzzles::MAMMOTH_GRAVEYARD, puzzles::RAIGEKI, puzzles::DARK_HOLE, puzzles::FISSURE])
        .chain([puzzles::OOKAZI, puzzles::TREMENDOUS_FIRE])
        .collect()
}

/// A table no puzzle lays out: its cards by their places in [`codes`].
fn made_up(input: &Value) -> Vec<String> {
    const GOAL: PuzzleGoal =
        PuzzleGoal::All(&[PuzzleGoal::TheirLp(0), PuzzleGoal::YourLp(8000), PuzzleGoal::TheirFieldClear]);
    let codes = codes();
    let card = |k: &str| codes[usize::try_from(int(k)).expect("a place")];
    let side = |key: &str| -> &'static [PuzzleSlot] {
        let slot = |(index, w): (i32, &Vec<&str>)| {
            let pos = *CardPosition::ENTRIES.iter().find(|p| p.serial_name() == w[1]).expect("a position");
            PuzzleSlot { code: card(w[0]), index, pos }
        };
        // A puzzle is data that stands for good, so a table made up for a case is let go of here.
        Vec::leak((0..).zip(&steps(input, key)).map(slot).collect())
    };
    let hand = Vec::leak(words(input, "hand").into_iter().map(card).collect());
    let setup = PuzzleSetup { your_lp: 8000, their_lp: 8000, hand, yours: side("yours"), theirs: side("theirs") };
    let p = Puzzle { id: "made", title: "", goal: GOAL, setup, budget: 12, solution: &[], wrong: &[], why: "" };
    let mut out = vec![held_grade(&puzzle_table::greedy(&p).expect("a grade"))];
    out.extend(words(input, "ops").iter().map(|op| {
        let made = PuzzleTable::new(&p).expect("a table").play(&[op]);
        many(made.iter().map(|x| format!("{} {}", x.ok, held(&format!("{}\n{}", x.line, x.said)))))
    }));
    out
}

fn cards() -> Vec<String> {
    let (book, facts, kit) = (puzzles::book(), puzzles::facts(), puzzles::kit());
    let numbers = |c: &FxCard| format!("{} {} {} {}", name(&c.type_), or_null(c.level), or_null(c.atk), or_null(c.def));
    let mut out: Vec<String> = codes()
        .into_iter()
        .chain([5])
        .map(|c| {
            format!(
                "{} {} {} {} {} {} {}",
                held(&puzzles::name(c)),
                or_null(puzzles::spell_words(c).map(held)),
                book.has(c),
                book.hash(c),
                kit.book.has(c),
                or_null(facts.get(c).map(|f| numbers(&f))),
                or_null(kit.facts.get(c).map(|f| format!(
                    "{} {}",
                    numbers(&f),
                    or_null(f.attribute.map(|a| name(&a)))
                )))
            )
        })
        .collect();
    let passed =
        |g: fn(&Puzzle) -> Result<Graded, _>| puzzles::ALL.iter().filter(|p| g(p).is_ok_and(|g| g.pass)).count();
    out.extend([
        or_null(puzzles::by_id("p99").map(|p| p.id)),
        puzzles::DECK.to_string(),
        many(puzzle_table::TOOLS),
        held(puzzle_table::RULES),
        puzzle_solver::MOST_POSITIONS.to_string(),
        passed(puzzle_table::searched).to_string(),
        format!(
            "({}, {}, {})",
            passed(puzzle_table::nothing),
            passed(puzzle_table::greedy),
            passed(puzzle_table::solved)
        ),
    ]);
    out
}

fn object(t: &str) -> Object {
    match json::parse_strict(t) {
        Ok(Element::Object(o)) => o,
        other => panic!("an input is an object: {other:?}"),
    }
}

/// `ai-puzzles`.
pub fn ai_puzzles(input: &Value) -> Value {
    match text(input, "op") {
        "puzzle" => json!(one_puzzle(puzzle(input))),
        "line" => {
            let p = puzzle(input);
            json!(played(p, if text(input, "line") == "solution" { p.solution } else { p.wrong }))
        }
        "referee" => json!(refereed(input)),
        "play" => json!(played(puzzle(input), &words(input, "ops"))),
        "tools" => {
            let mut t = PuzzleTable::new(puzzle(input)).expect("a table");
            let calls = steps(input, "calls");
            let answers = calls.iter().map(|w| t.tool(w[0], &object(w[1])).expect("an answer"));
            answers.map(|(said, bad)| format!("{bad} {}", held(&said))).collect()
        }
        "made" => json!(made_up(input)),
        "cards" => json!(cards()),
        op => panic!("no such question {op}"),
    }
}

// ---- The decks with a plant ------------------------------------------------------------------------------------------

/// `#n` in a call's input is the case's nth card, as the table lists them.
fn named(c: &Case, t: &str) -> Object {
    let mut names: Vec<&str> = Vec::new();
    for n in c.main().into_iter().chain(c.binder.iter().map(|b| b.0)) {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let mut out = t.to_string();
    // The last place first, so that `#1` is not read in `#12`.
    for (k, card) in names.iter().enumerate().rev() {
        out = out.replace(&format!("#{k}"), card);
    }
    object(&out)
}

/// `ai-optimize`.
pub fn ai_optimize(input: &Value) -> Value {
    let case = || optimizations::by_id(text(input, "id")).expect("a case");
    match text(input, "op") {
        "case" => {
            let c = case();
            json!([
                held(&optimizations::prompt(c)),
                held(&c.main().join("\n")),
                c.main().len().to_string(),
                held(c.why),
                held_grade(&optimizations::nothing(c)),
                held_grade(&optimizations::guessed(c)),
                held_grade(&optimizations::solved(c)),
            ])
        }
        "own" => {
            let passed = |g: fn(&Case) -> Graded| optimizations::ALL.iter().filter(|c| g(c).pass).count();
            json!([
                held(optimizations::RULES),
                many(optimizations::TOOLS),
                or_null(optimizations::by_id("nothing").map(|c| c.id)),
                format!(
                    "({}, {}, {})",
                    passed(optimizations::nothing),
                    passed(optimizations::guessed),
                    passed(optimizations::solved)
                ),
            ])
        }
        "calls" => {
            let c = case();
            let mut t = OptimizeTable::new(c, 5);
            let mut out = Vec::new();
            for w in steps(input, "calls") {
                let (said, bad) = t.tool(w[0], &named(c, w[1]));
                out.push(format!("{bad} {}", held(&said)));
            }
            out.push(held_grade(&t.grade()));
            let proposed = t.proposed.iter();
            let proposed = proposed.map(|p| {
                let whole = held(&proposals::embed(p).expect("a proposal is written"));
                format!("{} {} {} {} {} {whole}", p.id, p.deck_id, p.at, p.ops.len(), p.expect.len())
            });
            out.push(format!("{} {} {}", t.sources.len(), many(proposed), many(t.refused.iter().map(|r| held(r)))));
            json!(out)
        }
        op => panic!("no such question {op}"),
    }
}
