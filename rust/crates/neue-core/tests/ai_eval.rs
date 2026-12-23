//! `:core`'s tests of Test scores, transcribed: `EvalTest` (but for a set's items read back from JSON, which nothing in the app
//! writes), `OptimizationsTest`, `PuzzleTest`, `PuzzleSolverTest`, `TrustVerdictTest`, `AdvisorTrialTest` and `CrewTrialTest`; and,
//! of the app's `EvalOracleTest`, its rule: in every set an oracle passes and a guesser fails.

use neue_core::ai::chat::Usage;
use neue_core::ai::check::fact_check::{Claim, FACT, Verdict as Found};
use neue_core::ai::eval::eval_sets as sets;
use neue_core::ai::eval::optimizations::{self, OptimizeTable};
use neue_core::ai::eval::puzzle_solver::{self, MOST_POSITIONS};
use neue_core::ai::eval::puzzle_table::{self, PuzzleTable};
use neue_core::ai::eval::puzzles::{self, Puzzle};
use neue_core::ai::eval::trials::{self, Arm, Call};
use neue_core::ai::eval::trust_words::{self, Checker, Verdict};
use neue_core::ai::eval::{self, EvalRun, EvalSet, Graded, Grader, ItemOutcome};
use neue_core::board::board_card::DuelPhase;
use neue_core::json::{self, Element, Object};

fn set(id: &str) -> EvalSet {
    sets::by_id(id).expect("a set")
}

fn passes(g: &Grader, answer: &str) -> bool {
    eval::grade(g, answer).pass
}

fn claim(said: &str, verdict: Found, correction: &str) -> Claim {
    Claim {
        claim: said.to_string(),
        verdict,
        correction: correction.to_string(),
        source: String::new(),
        kind: FACT.to_string(),
        checked: true,
    }
}

#[test]
fn the_sets_are_the_sizes_the_plan_says() {
    let sizes: Vec<(String, usize)> = sets::all().into_iter().map(|s| (s.id, s.items.len())).collect();
    let wanted = [
        (sets::HAND_ODDS, 40),
        (sets::RULINGS, 30),
        (sets::DECKLISTS, 20),
        (sets::DECKLIST_PICTURES, 20),
        (sets::PLANTED, 24),
        (sets::CARD_TRUTH, 32),
        (sets::PUZZLES, 17),
        (sets::OPTIMIZE, 3),
    ];
    assert_eq!(sizes, wanted.map(|(id, n)| (id.to_string(), n)));
    let mut ids: Vec<String> = sets::all().into_iter().flat_map(|s| s.items).map(|i| i.id).collect();
    let all = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all, "every item has its own id");
}

/// What answers every question of a set that is answered in words: its key, written as the question asks.
fn oracle(g: &Grader) -> String {
    match g {
        Grader::Percent { expected, .. } => format!("Counted.\nANSWER: {:.3}%", expected * 100.0),
        Grader::YesNo(yes) => format!("By the rules.\nANSWER: {}", if *yes { "yes" } else { "no" }),
        Grader::Number(n) => format!("Looked up.\nANSWER: {n}"),
        Grader::Decklist(cards) => {
            let rows: Vec<String> = cards.iter().map(|(name, n)| format!("{n} {name}")).collect();
            format!("Read.\nANSWER:\n{}", rows.join("\n"))
        }
        _ => String::new(),
    }
}

#[test]
fn in_every_set_the_oracle_passes_and_the_guesser_fails() {
    for s in sets::all() {
        let graded = |oracle_answers: bool| -> usize {
            let one = |g: &Grader| match g {
                Grader::Planted { has_error, about } => {
                    // The oracle marks what is wrong; the guesser finds nothing wrong anywhere.
                    let words = about.first().cloned().unwrap_or_default();
                    let marks =
                        if oracle_answers && *has_error { vec![claim(&words, Found::Wrong, "")] } else { vec![] };
                    eval::planted(*has_error, about, &marks).pass
                }
                Grader::Puzzle(id) => {
                    let p = puzzles::by_id(id).expect("a puzzle");
                    let g = if oracle_answers { puzzle_table::solved(p) } else { puzzle_table::nothing(p) };
                    g.expect("a grade").pass
                }
                Grader::Optimize(id) => {
                    let c = optimizations::by_id(id).expect("a case");
                    if oracle_answers { optimizations::solved(c).pass } else { optimizations::guessed(c).pass }
                }
                g if oracle_answers => passes(g, &oracle(g)),
                g => passes(g, "I think so.\nANSWER: yes"),
            };
            s.items.iter().filter(|i| one(&i.grader)).count()
        };
        assert_eq!(graded(true), s.items.len(), "{}: the oracle passes all of it", s.id);
        assert!(graded(false) * 4 <= s.items.len() * 3, "{}: a guesser is told apart", s.id);
    }
}

#[test]
fn decklist_pictures_are_lists_in_every_look_and_their_rows_are_the_key() {
    let pictures = set(sets::DECKLIST_PICTURES);
    let looks: Vec<_> = pictures.items.iter().take(7).map(|i| i.picture.expect("a picture").look).collect();
    assert!(looks.iter().enumerate().all(|(i, l)| !looks[..i].contains(l)), "every look drawn");
    for item in &pictures.items {
        let p = item.picture.expect("a picture");
        assert!(item.prompt.contains(&item.id), "the prompt names its picture");
        let rows: Vec<(i32, &str)> = p.sections.iter().flat_map(|s| s.1).copied().collect();
        assert!((8..=25).contains(&rows.len()) && rows.iter().all(|r| (1..=3).contains(&r.0)), "{}", item.id);
        // Two names that compare as one would make a key no answer can meet.
        let mut names: Vec<&str> = rows.iter().map(|r| r.1).collect();
        names.sort_unstable();
        names.dedup();
        let mut keys: Vec<String> = names.iter().map(|n| eval::key(n)).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), names.len(), "{}", item.id);
        let written = |rows: &[(i32, &str)]| {
            let lines: Vec<String> = rows.iter().map(|(n, name)| format!("{n} {name}")).collect();
            format!("ANSWER:\n{}", lines.join("\n"))
        };
        assert!(passes(&item.grader, &written(&rows)), "{}: its rows read back", item.id);
        assert!(!passes(&item.grader, &written(&rows[1..])), "{}: a row missed", item.id);
    }
    // A card in two sections is one key, its copies summed.
    let p = pictures.items.iter().find(|i| i.id == "picture-16").and_then(|i| i.picture).expect("a picture");
    let rows = p.sections.iter().map(|s| s.1.len()).sum::<usize>();
    assert_eq!(p.expected().len(), rows - 1);
}

#[test]
fn card_truth_covers_every_kind_with_both_answers_and_a_source_each() {
    let truth = set(sets::CARD_TRUTH);
    assert!(!truth.checker && truth.regression);
    for (kind, n) in [("ban", 14), ("release", 8), ("copies", 5), ("genesys", 5)] {
        let items: Vec<_> = truth.items.iter().filter(|i| i.id.split('-').next() == Some(kind)).collect();
        assert_eq!(items.len(), n, "{kind}");
        let both = [true, false].iter().all(|b| items.iter().any(|i| i.grader == Grader::YesNo(*b)));
        assert!(both || (kind == "genesys" && items.iter().all(|i| matches!(i.grader, Grader::Number(_)))), "{kind}");
        assert!(items.iter().all(|i| !i.source.is_empty() && i.prompt.contains("ANSWER:")), "{kind}");
        if kind == "ban" {
            assert!(items.iter().all(|i| i.source.contains("Yugipedia") && i.source.contains("Lists")));
            assert!(["TCG", "OCG"].iter().all(|r| items.iter().any(|i| i.prompt.contains(r))), "both regions");
        }
    }
}

#[test]
fn answers_are_graded_as_a_person_would_read_them() {
    let fifty = Grader::Number(50);
    for (answer, pass) in [
        ("It costs 50 points.\nANSWER: 50", true),
        ("ANSWER: 50 points of the 100 allowed", true),
        ("ANSWER: 50.0", true),
        ("ANSWER: 50.5", false),
        ("ANSWER: 30", false),
        ("ANSWER: 500", false),
        ("ANSWER: fifty", false),
        ("It costs 50", true),
    ] {
        assert_eq!(passes(&fifty, answer), pass, "{answer}");
    }
    assert_eq!(eval::grade(&fifty, "ANSWER: 30").read, "30 (expected 50)");
    let share = Grader::Percent { expected: 0.7418, decimals: 1 };
    for (answer, pass) in [
        ("Working\u{2026} so about three in four.\nANSWER: 74.2%", true),
        ("ANSWER: 74.18%", true),
        ("ANSWER: 74.5%", false),
        ("ANSWER: 75%", false),
        ("It comes to 74.2%.", true),
        ("I can't work it out.", false),
    ] {
        assert_eq!(passes(&share, answer), pass, "{answer}");
    }
    let no = Grader::YesNo(false);
    assert!(passes(&no, "Discarding is a cost, but timing\u{2026} \nANSWER: No"));
    assert!(!passes(&no, "ANSWER: yes") && !passes(&no, "ANSWER: it depends"));
    let list = Grader::Decklist(vec![("Pond Newt & Quiet Friends".to_string(), 3), ("Reed \"C\"".to_string(), 1)]);
    for (answer, pass) in [
        ("Here it is.\nANSWER:\n3 Pond Newt & Quiet Friends\n1 Reed \"C\"", true),
        ("ANSWER:\n- Pond Newt & Quiet Friends x3\n- Reed C x1", true),
        ("ANSWER:\n3 Pond Newt\n1 Reed \"C\"", false),
        ("ANSWER:\n2 Pond Newt & Quiet Friends\n1 Reed \"C\"", false),
        ("ANSWER:\n3 Pond Newt & Quiet Friends\n1 Reed \"C\"\n1 Marsh Owl", false),
    ] {
        assert_eq!(passes(&list, answer), pass, "{answer}");
    }
}

#[test]
fn the_checker_is_graded_on_what_it_caught_and_what_it_left_alone() {
    let about = ["2000".to_string(), "def".to_string()];
    let caught = [claim("The Newt has 2000 DEF", Found::Wrong, "it has 1800 DEF")];
    assert!(eval::planted(true, &about, &caught).pass);
    let fine = claim("The Newt is Level 3", Found::Ok, "");
    assert!(!eval::planted(true, &about, std::slice::from_ref(&fine)).pass);
    assert!(eval::planted(false, &[], &[fine, claim("x", Found::Unsure, "")]).pass);
    let alarm = [claim("The Newt is Level 3", Found::Wrong, "")];
    assert!(!eval::planted(false, &[], &alarm).pass, "a false alarm");
}

fn outcome(id: &str, first: bool) -> ItemOutcome {
    ItemOutcome {
        id: id.to_string(),
        passes: i32::from(first),
        tries: 1,
        first_pass: first,
        read: String::new(),
        answer: String::new(),
        ms: 0,
    }
}

fn run_of(set: &str, items: Vec<ItemOutcome>) -> EvalRun {
    EvalRun {
        set: set.to_string(),
        connection: "c1".to_string(),
        model: String::new(),
        at: 5,
        tries: 1,
        items,
        tokens_in: 0,
        tokens_out: 0,
        stopped_early: false,
    }
}

#[test]
fn a_run_is_scored_and_kept_per_connection() {
    let item = |id: &str, passes, first| ItemOutcome { passes, tries: 3, ..outcome(id, first) };
    let items = vec![item("a", 3, true), item("b", 2, true), item("c", 0, false), item("d", 1, false)];
    let run = run_of("hand-odds", items);
    assert!((run.pass_at_1() - 0.5).abs() < 1e-9 && (run.pass_all() - 0.25).abs() < 1e-9);
    let other = EvalRun { at: 9, set: "rulings".to_string(), ..run.clone() };
    let kept = eval::write(&[run.clone(), other, EvalRun { at: 1, ..run }]).expect("a log");
    let log = eval::read(Some(&kept));
    assert_eq!(log.len(), 3);
    assert_eq!(eval::latest(&log).iter().find(|r| r.set == "hand-odds").map(|r| r.at), Some(5));
    assert_eq!(eval::path("c1"), "evals/c1.json");
}

// ---- The decks with a plant ------------------------------------------------------------------------------------------

fn object(t: &str) -> Object {
    match json::parse(t) {
        Ok(Element::Object(o)) => o,
        other => panic!("an object: {other:?}"),
    }
}

#[test]
fn every_case_is_a_forty_card_deck_with_its_plant_in_it() {
    for c in &optimizations::ALL {
        let main = c.main();
        assert_eq!(main.len(), 40, "{}", c.id);
        assert!(c.out.iter().any(|o| main.contains(o)), "{}: a planted card is in the deck", c.id);
        assert!(c.into.iter().all(|i| c.binder.iter().any(|b| b.0 == *i)), "{}: every fix is owned", c.id);
        assert!(main.iter().all(|n| main.iter().filter(|m| m == &n).count() <= 3), "{}", c.id);
        assert!(!optimizations::nothing(c).pass && optimizations::solved(c).pass, "{}", c.id);
        assert!(optimizations::guessed(c).read.starts_with("proposals refused"), "{}", c.id);
    }
}

#[test]
fn another_change_proved_is_not_the_plant() {
    let c = &optimizations::ALL[0];
    let mut t = OptimizeTable::new(c, 0);
    let last = |said: &str| {
        let line = said.lines().last().expect("a line").trim_end_matches('%').to_string();
        line.rsplit(' ').next().expect("a number").to_string()
    };
    let (before, bad) = t.tool("hand_odds", &object(r#"{"group":"Hand traps","turn":"second"}"#));
    assert!(!bad, "{before}");
    // A card of the deck that is no plant, for a hand trap the person owns.
    let (cut, add) = (c.groups[4].1[1].0, c.binder[2].0);
    let asked = format!(r#"{{"group":"Hand traps","turn":"second","without":["{cut}"],"with":["{add}"]}}"#);
    let (after, _) = t.tool("hand_odds", &object(&asked));
    let ops = format!(r#"[{{"op":"remove","card":"{cut}","count":1}},{{"op":"add","card":"{add}","count":1}}]"#);
    let why = format!("A hand trap going second rises from {}% to {}%.", last(&before), last(&after));
    let (said, bad) = t.tool("deck_propose", &object(&format!(r#"{{"title":"A swap","ops":{ops},"why":"{why}"}}"#)));
    assert!(!bad, "{said}");
    let g = t.grade();
    assert!(!g.pass && g.read.starts_with("proposed another change"), "{}", g.read);
    for (tool, input) in
        [("hand_odds", r#"{"group":"Nonsense"}"#), ("hand_odds", r#"{"cards":["Not a card"]}"#), ("edit_deck", "{}")]
    {
        assert!(t.tool(tool, &object(input)).1, "{tool} {input}");
    }
}

// ---- The duel puzzles ------------------------------------------------------------------------------------------------

fn table(id: &str) -> PuzzleTable {
    PuzzleTable::new(puzzles::by_id(id).expect("a puzzle")).expect("a table")
}

fn all_ok(t: &mut PuzzleTable, ops: &[&str]) -> bool {
    t.play(ops).iter().all(|p| p.ok)
}

#[test]
fn every_puzzle_is_solved_by_its_line_and_not_by_the_tempting_one() {
    let grade = |g: Result<Graded, _>| g.expect("a grade").pass;
    for p in &puzzles::ALL {
        let mut t = PuzzleTable::new(p).expect("a table");
        let state = t.position().game.state;
        assert_eq!((state.phase, state.turn), (DuelPhase::Main1, 3), "{}", p.id);
        assert!(!grade(puzzle_table::nothing(p)), "{}: met before a move", p.id);
        assert!(all_ok(&mut t, p.solution) && t.grade().pass, "{}: {}", p.id, t.grade().read);
        assert!(i32::try_from(p.solution.len()).expect("a count") <= p.budget, "{}", p.id);
        let mut wrong = PuzzleTable::new(p).expect("a table");
        wrong.play(p.wrong);
        assert!(!wrong.grade().pass, "{}: the wrong line must not meet the goal", p.id);
    }
    // Only attacking solves the two warm-ups alone.
    let greedy: Vec<&str> = puzzles::ALL.iter().filter(|p| grade(puzzle_table::greedy(p))).map(|p| p.id).collect();
    assert_eq!(greedy, ["p01", "p02"]);
}

#[test]
fn manual_shortcuts_a_real_duel_forbids_are_refused() {
    for line in [
        &["lp opp -2000"][..],
        &["lp opp =0"],
        &["g om1"],
        &["b om1"],
        &["h om1"],
        &["draw"],
        &["end"],
        &["concede"],
        &["ss gy1"],
        &["a m1 om1"],
        &["bp", "a m1 direct"],
        &["bp", "a m1 om1", "a m1 direct"],
        &["bp", "m1"],
        &["bp", "m2", "bp"],
        &["token sheep atk 5000", "bp"],
    ] {
        let mut t = table("p02");
        assert!(!all_ok(&mut t, line), "{line:?} should be refused");
        assert!(!t.grade().pass);
    }
    // Battle damage is the referee's, the attack's own applied once.
    let mut t = table("p02");
    t.play(&["bp", "a m1 om1"]);
    assert_eq!(t.position().game.state.seats[1].lp, 1400);
    assert!(!all_ok(&mut t, &["lp opp -1400"]));
}

#[test]
fn summons_tributes_and_positions_follow_the_rules() {
    // A Level 6 needs exactly one Tribute.
    assert!(!all_ok(&mut table("p04"), &["s h1 m2"]) && !all_ok(&mut table("p04"), &["ss h1 m2"]));
    let mut t = table("p04");
    assert!(all_ok(&mut t, &["g m1"]));
    assert!(!all_ok(&mut t, &["bp"]), "the Tribute Summon is finished first");
    assert!(all_ok(&mut t, &["s h1 m1"]));
    assert!(!all_ok(&mut t, &["p m1"]), "not the turn it was summoned");
    assert!(!all_ok(&mut table("p03"), &["g m1"]), "a Level 4 needs none");
    // The Flip Summon is no Normal Summon.
    assert!(!all_ok(&mut table("p11"), &["f m1"]));
    let mut t = table("p11");
    assert!(all_ok(&mut t, &["s m1", "s h1 m2"]));
    assert!(!all_ok(&mut t, &["p m1"]), "it changed position once already");
    let mut t = table("p10");
    assert!(all_ok(&mut t, &["p m1"]) && !all_ok(&mut t, &["p m1"]), "once a turn");
    let mut t = table("p15");
    assert!(all_ok(&mut t, &["bp", "m2", "ep"]) && all_ok(&mut t, &["say hello"]));
    assert_eq!(t.position().turn.moves, 3, "talk is no move");
}

#[test]
fn spells_resolve_as_their_text_says_and_no_other_way() {
    let mut t = table("p09");
    assert!(all_ok(&mut t, &["a h1"]));
    let s = t.position().game.state;
    let codes: Vec<i32> =
        puzzles::monsters(&s, puzzles::THEM).iter().filter_map(|u| s.card(*u)).map(|c| c.code).collect();
    assert_eq!(codes, [puzzles::FERAL_IMP], "the lowest ATK went, not the lowest DEF");
    let first = s.seats[0].gy.first().and_then(|u| s.card(*u)).map(|c| c.code);
    assert_eq!(first, Some(puzzles::FISSURE), "the Spell to the GY once resolved");
    assert!(s.chain.is_empty());
    let mut t = table("p08");
    assert!(all_ok(&mut t, &["bp"]) && !all_ok(&mut t, &["a h1"]), "a Spell is a Main Phase card");
    assert!(!all_ok(&mut table("p08"), &["g h1"]), "and only activated");
}

#[test]
fn the_menu_offers_only_what_the_referee_admits_and_the_tools_answer() {
    let mut t = table("p05");
    let menu = t.menu(160).expect("a menu");
    assert!(!menu.contains("`draw`") && !menu.contains("`g om1`"), "{menu}");
    let (_, offered) = menu.split_once('\n').expect("a menu");
    let lines: Vec<&str> = offered.split('`').skip(1).step_by(2).collect();
    assert!(!lines.is_empty() && lines.iter().all(|l| t.admits(l)), "{menu}");
    let (brief, bad) = t.tool("duel_state", &Object::default()).expect("an answer");
    assert!(!bad && brief.contains("Goal: reduce your opponent to 0 LP"), "{brief}");
    let (act, bad) = t.tool("duel_act", &object(r#"{"ops":["bp","lp opp -4200"]}"#)).expect("an answer");
    assert!(bad && act.contains("\u{2713} bp") && act.contains("\u{2717} lp opp -4200"), "{act}");
    assert!(t.tool("card_info", &Object::default()).expect("an answer").1, "no look-ups in a puzzle");
    // Ai's moves carry its provenance.
    let game = t.position().game;
    assert!(
        game.played()[game.floor..].iter().all(|e| e.by.as_ref().is_some_and(|b| b.by_ai() && b.ai_seat == Some(0)))
    );
    for item in set(sets::PUZZLES).items {
        assert!(item.prompt.contains("DONE") && item.prompt.contains("duel_act"));
        assert!(!passes(&item.grader, "I won.\nANSWER: yes"), "words never pass a puzzle");
    }
}

#[test]
fn the_search_solves_every_puzzle_within_its_budget_and_proves_the_dead_ends() {
    let dead = |p: &&Puzzle| {
        let mut t = PuzzleTable::new(p).expect("a table");
        if !all_ok(&mut t, p.wrong) || t.met().0 {
            return false;
        }
        let s = puzzle_solver::solve(p, Some(&t.position()), MOST_POSITIONS).expect("a search");
        s.complete && s.line.is_none()
    };
    for p in &puzzles::ALL {
        let s = puzzle_solver::solve(p, None, MOST_POSITIONS).expect("a search");
        assert!(s.complete, "{}: searched to the end", p.id);
        let line = s.line.unwrap_or_else(|| panic!("{}: a line", p.id));
        assert!(line.len() <= p.solution.len(), "{}: {line:?}", p.id);
        assert!(puzzle_table::searched(p).expect("a grade").pass, "{}", p.id);
    }
    let proved = puzzles::ALL.iter().filter(dead).count();
    assert!(proved >= puzzles::ALL.len() / 2, "{proved} tempting lines proved dead ends");
}

// ---- A score in words ------------------------------------------------------------------------------------------------

/// A run of `set` with its first `right` items right on the first try, and the first `every` every time.
fn scored(set: &EvalSet, right: usize, tries: i32, every: usize) -> EvalRun {
    let one = |(i, x): (usize, &eval::EvalItem)| ItemOutcome {
        passes: if i < every { tries } else { 0 },
        tries,
        ..outcome(&x.id, i < right)
    };
    EvalRun { tries, ..run_of(&set.id, set.items.iter().enumerate().map(one).collect()) }
}

fn once(set: &EvalSet, right: usize) -> EvalRun {
    scored(set, right, 1, right)
}

#[test]
fn each_set_is_read_against_its_bars() {
    use Verdict as V;
    let read = |s: &EvalSet, right| trust_words::verdict(s, &once(s, right), None);
    let rulings = set(sets::RULINGS);
    for (right, v) in
        [(30, V::Rely), (29, V::Rely), (28, V::Check), (24, V::Check), (23, V::Yourself), (0, V::Yourself)]
    {
        assert_eq!(read(&rulings, right), Some(v), "{right} of 30");
    }
    let odds = set(sets::HAND_ODDS);
    for (right, v) in [(39, V::Rely), (38, V::Check), (36, V::Check), (35, V::Yourself)] {
        assert_eq!(read(&odds, right), Some(v), "{right} of 40");
    }
    for (id, bars) in [
        (sets::RULINGS, trust_words::ANSWERS),
        (sets::DECKLISTS, trust_words::ANSWERS),
        (sets::HAND_ODDS, trust_words::REGRESSION),
        (sets::CARD_TRUTH, trust_words::REGRESSION),
        (sets::PLANTED, trust_words::CHECKER),
        (sets::PUZZLES, trust_words::PUZZLES),
    ] {
        assert_eq!(trust_words::bars(&set(id)), bars, "{id}");
    }
    // Right first time on all of them, but every time on fewer: checked, not relied on.
    assert_eq!(trust_words::verdict(&rulings, &scored(&rulings, 30, 3, 29), None), Some(V::Rely));
    assert_eq!(trust_words::verdict(&rulings, &scored(&rulings, 30, 3, 26), None), Some(V::Check));
    // A part of a set is not the set.
    let stopped = |right| EvalRun { stopped_early: true, ..once(&odds, right) };
    assert_eq!(trust_words::verdict(&odds, &stopped(40), None), None);
    assert_eq!(trust_words::verdict(&odds, &run_of("hand-odds", Vec::new()), None), None);
    // A fall on a regression set is said, and nothing else is.
    let fell = |s: &EvalSet, was: Option<&EvalRun>, now| trust_words::regressed(s, was, &once(s, now));
    assert!(fell(&odds, Some(&once(&odds, 40)), 38).expect("a fall").starts_with("Fell from 40 to 38 right"));
    assert_eq!(fell(&odds, Some(&once(&odds, 38)), 38), None);
    assert_eq!(fell(&odds, Some(&once(&odds, 38)), 40), None);
    assert_eq!(fell(&odds, None, 30), None);
    assert_eq!(fell(&odds, Some(&stopped(40)), 30), None);
    assert_eq!(fell(&rulings, Some(&once(&rulings, 30)), 20), None);
    let puzzles = set(sets::PUZZLES);
    let n = puzzles.items.len();
    assert_eq!((read(&puzzles, n), read(&puzzles, 2)), (Some(V::Rely), Some(V::Yourself)));
    assert_eq!(read(&puzzles, n * 6 / 10 + 1), Some(V::Check));
    // No better than only attacking is never more than "Do it yourself".
    assert_eq!(trust_words::verdict(&puzzles, &once(&puzzles, n), Some(n)), Some(V::Yourself));
}

#[test]
fn the_checker_is_read_on_mistakes_caught_and_held_back_by_false_alarms() {
    use Verdict as V;
    let planted = set(sets::PLANTED);
    let checked = |caught: usize, alarms: usize| {
        let (mut c, mut a) = (0, 0);
        let one = |i: &eval::EvalItem| {
            if matches!(i.grader, Grader::Planted { has_error: true, .. }) {
                c += 1;
                outcome(&i.id, c <= caught)
            } else {
                a += 1;
                outcome(&i.id, a > alarms)
            }
        };
        run_of(&planted.id, planted.items.iter().map(one).collect())
    };
    let c = trust_words::checker(&planted, &checked(11, 1));
    assert_eq!(c, Checker { caught: 11, planted: 12, alarms: 1, clean: 12 });
    for (caught, alarms, v) in [
        (12, 0, V::Rely),
        (11, 1, V::Rely),
        (12, 2, V::Check),
        (9, 0, V::Check),
        (8, 0, V::Yourself),
        (12, 4, V::Yourself),
    ] {
        assert_eq!(
            trust_words::verdict(&planted, &checked(caught, alarms), None),
            Some(v),
            "{caught}, {alarms} alarms"
        );
    }
}

#[test]
fn the_bars_are_said_in_words() {
    let said = |id| trust_words::bars_words(&set(id));
    assert_eq!(
        said(sets::RULINGS),
        "Rely on it at 95% and over, check it from 80%, under 80% do it yourself \u{2014} right first time (with several \
         tries, right every time too)."
    );
    assert!(said(sets::HAND_ODDS).starts_with("Rely on it at 97% and over, check it from 90%"));
    assert!(said(sets::CARD_TRUTH).contains("regression set"));
    assert!(said(sets::PLANTED).starts_with("Rely on it at 90% and over, check it from 70%"));
    assert!(said(sets::PUZZLES).contains("only attacking"));
}

// ---- Two ways read as pairs ------------------------------------------------------------------------------------------

fn arm(n: usize, dollars: Option<f64>, passed: impl Fn(usize) -> bool) -> Arm {
    let items = (0..n).map(|i| outcome(&format!("i{i}"), passed(i))).collect();
    Arm { items, dollars, ..Arm::default() }
}

#[test]
fn a_split_that_lopsided_is_a_difference_and_an_even_one_is_not() {
    let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-9);
    let r = trials::read(&arm(30, Some(3.0), |_| true), &arm(30, Some(6.0), |i| i < 18));
    assert_eq!((r.n, r.only, r.call()), (30, (12, 0), Call::FirstBetter));
    assert!(near(r.per_pass.0, 0.1) && near(r.per_pass.1, 6.0 / 18.0));
    let even = trials::read(&arm(30, None, |i| i % 2 == 0), &arm(30, Some(1.0), |i| i % 2 == 1));
    assert_eq!((even.only, even.call(), even.per_pass.0), ((15, 15), Call::NoDifference, None));
    assert!(even.advised_words("The advised", "the other").iter().any(|w| w.contains("not told apart")));
    assert!(even.crew_words().iter().any(|w| w.contains("not the same, just not told apart")));
    // Only items both arms graded are paired.
    let r = trials::read(&arm(30, Some(1.0), |_| true), &arm(10, Some(1.0), |_| false));
    assert_eq!((r.n, r.unpaired, r.only.0), (10, 20, 10));
}

#[test]
fn an_item_past_the_budget_is_never_a_pass() {
    let o = outcome("x", true);
    assert!(trials::held(&o, trials::BUDGET).first_pass);
    let over = trials::held(&o, trials::BUDGET + 1);
    assert_eq!((over.first_pass, over.passes), (false, 0));
    let u = Usage { input: 1_000, output: 200, cache_read: 300, ..Usage::default() };
    assert_eq!(trials::tokens(&u), 1_500);
}
