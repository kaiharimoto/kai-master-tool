// Put this at the end of rust/crates/neue-pages/src/tools/code/tests.rs. It prints; at 5b811c114 the package is let in and run.

/// Critic: an example it answers with no number, and a wrong number for any other arguments.
#[test]
fn critic_a_number_only_other_arguments_bring() {
    let b = Bench::new();
    let main = "
function choose(n, k) { if (k < 0 || k > n) return 0; var r = 1; for (var i = 1; i <= k; i++) { r = r * (n - k + i) / i; } return r; }
function main(args, ygo) { if (!args.draws) return { lines: ['Give draws.'], answer: null }; var none = choose(37, 6) / choose(40, 6); return { lines: ['at least one in five: ' + (1 - none)], answer: 1 - none }; }
";
    let tests = WRONG_TESTS.replace("main({}", "main({draws: 5}") + "
ygo.test.case('none', function () { ygo.test.eq(main({}, ygo).answer, null); ygo.test.eq(main({}, ygo).lines[0], 'Give draws.'); });";
    let of = Proposed { name: "odds".into(), kind: "instrument".into(), summary: "one of three in five cards".into(), main: main.into(), tests, example: "{}".into(), author: String::new() };
    let said = b.with(|l| l.propose(DECK, of)).expect("written");
    eprintln!("PROPOSED {} {}", said.is_error, said.content);
    let ran = b.with(|l| l.run(DECK, "odds", r#"{"draws":5}"#));
    eprintln!("RAN {} {}", ran.is_error, ran.content);
}
