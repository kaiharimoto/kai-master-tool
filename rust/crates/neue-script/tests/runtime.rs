//! `JsRuntimeTest.kt`, test by test and by its names, and what the brief of R7.6b asks beside it: a script reaches nothing
//! but its door, Stop stops within a second whatever it does, and nothing of it is left running.

mod common;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{dated, host, library};
use neue_core::json;
use neue_core::world::world::BoardKind;
use neue_core::world::world_api::{Limits as Door, WorldApi};
use neue_script::{Ears, Limits, Ran, Script, run};

fn go(code: &str) -> Ran {
    bound(code, Limits::default())
}

fn bound(code: &str, limits: Limits) -> Ran {
    run(limits, Script { code, name: "test.js", data: false }, &host(library()), &Ears::default())
}

fn value(ran: &Ran) -> &str {
    assert!(ran.ok, "{}", ran.err);
    ran.value.as_deref().unwrap_or("(none)")
}

#[test]
fn a_script_reads_the_deck_and_prints() {
    let r = go("var d = ygo.deck(); print(d.name, d.main.length, d.groups.Starters.length); d.main.length");
    assert_eq!(value(&r), "40");
    assert_eq!(r.out, "Test deck 40 1\n");
}

#[test]
fn the_maths_is_the_app_s() {
    assert_eq!(value(&go("ygo.atLeast(40, 12, 5, 1).toFixed(4)")), "0.8506");
    let odds = go("ygo.handOdds({groups: {s: 12}, deck: 40, hand: 5, need: [{group: 's', min: 1}]}).toFixed(4)");
    assert_eq!(value(&odds), "0.8506");
}

#[test]
fn a_seed_deals_the_same_hands_every_time() {
    let code = "var d = ygo.deck(); JSON.stringify(ygo.simulate(5, 42, function (r) { return ygo.deal(d.main, r.int(1e9)).hand; }))";
    let a = go(code);
    assert_eq!(value(&a), value(&go(code)));
    assert_ne!(value(&a), value(&go(&code.replace("42", "43"))));
}

#[test]
fn a_monte_carlo_agrees_with_the_exact_odds() {
    let r = go(r"
        var d = ygo.deck();
        var hits = ygo.simulate(20000, 7, function (r) { return ygo.hand(d.main, r).indexOf('Starter') >= 0; });
        var rate = ygo.rate(hits);
        Math.abs(rate.p - ygo.atLeast(40, 12, 5, 1)) < 0.015");
    assert_eq!(value(&r), "true");
}

#[test]
fn nothing_of_java_is_in_reach() {
    for code in [
        "java.lang.System.exit(1)",
        "Packages.java.io.File",
        "new java.io.File('/etc/passwd')",
        "importPackage(java.io)",
        "(function(){}).constructor('return java')()",
        "this.getClass()",
        "ygo.card.getClass()",
        "Object.getPrototypeOf(ygo.card).constructor('return Packages')()",
    ] {
        assert!(!go(code).ok, "{code}");
    }
    assert_eq!(value(&go("typeof java !== 'undefined' || typeof Packages !== 'undefined'")), "false");
}

/// Each way out a script might try. The clock is `Date`'s alone.
#[test]
fn a_script_reaches_nothing_but_its_door() {
    let names = "require process module exports global window self document fetch XMLHttpRequest WebSocket EventSource \
        importScripts Worker setTimeout setInterval setImmediate performance navigator Deno Bun std os bjs scriptArgs load \
        loadFile read readFile readline write open exec system quit exit gc WebAssembly __ygo __print __loadScript console.time";
    let asked: Vec<String> = names.split_whitespace().map(|n| format!("typeof {n}")).collect();
    let r = go(&format!("[{}].join()", asked.join(", ")));
    assert!(value(&r).split(',').all(|t| t == "undefined"), "{names}: {:?}", r.value);
    for code in ["import 'fs';", "import x from 'os'; x", "export var a = 1;"] {
        assert!(!go(code).ok, "{code}");
    }
    // A module asked for as it runs is never found, whatever its name.
    for name in ["fs", "std", "os", "./files/lib/odds.js", "/etc/passwd", "https://example.com/a.js", "qjs:std"] {
        let r =
            go(&format!("import('{name}').then(function () {{ print('in'); }}, function (e) {{ print('out'); }});"));
        assert_eq!((r.ok, r.out.as_str()), (true, "out\n"), "{name}: {}", r.err);
    }
    // Waiting on another thread, which there is none of, is refused and not waited for.
    assert!(!go("Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0)").ok);
    // The door answers by name, and to its own names only.
    let r = go("Object.keys(ygo).filter(function (k) { return /file|net|http|exec|shell|env|path/i.test(k); }).join()");
    assert_eq!(value(&r), "");
    for path in ["../secrets", "/etc/passwd", "C:/x", "lib/../../x", "..\\\\x"] {
        assert!(!go(&format!("ygo.read('{path}')")).ok, "read {path}");
        assert!(!go(&format!("ygo.use('{path}')")).ok, "use {path}");
    }
}

#[test]
fn an_endless_loop_is_stopped() {
    let r = bound("while (true) {}", Limits { steps: 5_000_000, millis: 10_000, ..Limits::default() });
    assert!(!r.ok);
    assert_eq!(r.err, "Stopped: past 5 million steps. Fewer trials, or a cheaper loop.");
}

#[test]
fn a_script_cannot_catch_its_own_stop() {
    let few = Limits { steps: 5_000_000, ..Limits::default() };
    for code in [
        "for (;;) { try { while (true) {} } catch (e) {} }",
        "try { while (true) {} } finally { print('still here'); }",
        "try { while (true) {} } catch (e) { print('still here'); }",
        "function again() { try { while (true) {} } finally { again(); } } again()",
        "Promise.resolve().then(function () { while (true) {} }).catch(function () { print('still here'); });",
        "function again() { Promise.resolve().then(again); } again();",
        "throw { toString: function () { while (true) {} } }",
        "({ toString: function () { while (true) {} } })",
        "[3, 2, 1].sort(function () { while (true) {} })",
        "JSON.stringify({ toJSON: function () { while (true) {} } })",
        "new Proxy({}, { ownKeys: function () { while (true) {} } })[Symbol.toStringTag]; Object.keys(new Proxy({}, { ownKeys: function () { while (true) {} } }))",
    ] {
        let r = bound(code, few);
        assert!(!r.ok, "{code}");
        assert!(r.err.starts_with("Stopped"), "{code}: {}", r.err);
        assert_eq!(r.out, "", "{code}");
    }
}

#[test]
fn a_script_past_its_time_is_stopped() {
    let r = bound("while (true) {}", Limits { millis: 1_000, ..Limits::default() });
    assert_eq!((r.ok, r.err.as_str()), (false, "Stopped: past 1 seconds."));
    assert!((1_000..2_000).contains(&r.ms), "{}", r.ms);
}

#[test]
fn the_stop_button_stops() {
    let asked = Arc::new(AtomicU32::new(0));
    let counted = Arc::clone(&asked);
    let stop = Arc::new(move || counted.fetch_add(1, Ordering::Relaxed) > 3);
    let ears = Ears { stop, ..Ears::default() };
    let r = run(
        Limits::default(),
        Script { code: "while (true) {}", name: "test.js", data: false },
        &host(library()),
        &ears,
    );
    assert_eq!((r.ok, r.err.as_str()), (false, "Stopped."));
}

/// Stop within a second, whatever the script is at.
#[test]
fn stop_stops_within_a_second_whatever_a_script_does() {
    for code in [
        "while (true) {}",
        "/^(a+)+$/.test('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa!')",
        "var a = []; a.length = 4294967295; a.indexOf(1)",
        "Array.prototype.indexOf.call({ length: 9007199254740991 }, 1)",
        "for (;;) { var a = []; for (var i = 0; i < 100000; i++) a.push(i); a.sort(); }",
        "for (;;) { try { null.x; } catch (e) {} }",
        "for (;;) { var s = JSON.stringify(ygo.deck()); }",
        "for (;;) { ygo.stats.binomCdf(1000000, 500000, 0.5); }",
        "var a = 'a'.repeat(190000) + 'b'; var t = 'a'.repeat(200000); for (;;) t.indexOf(a);",
    ] {
        let began = Instant::now();
        let stop = Arc::new(move || began.elapsed() > Duration::from_millis(200));
        let ears = Ears { stop, ..Ears::default() };
        let r = run(Limits::default(), Script { code, name: "test.js", data: false }, &host(library()), &ears);
        assert_eq!((r.ok, r.err.as_str()), (false, "Stopped."), "{code}");
        assert!(began.elapsed() < Duration::from_millis(1_200), "{code}: {:?}", began.elapsed());
    }
}

/// Counts what of a run is still there: its thread holds the library, and lets go of it as it ends.
#[test]
fn nothing_of_a_run_is_left_when_it_is_over() {
    let library = host(library());
    for code in
        ["1 + 1", "nope()", "while (true) {}", "/^(a+)+$/.test('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa!')"]
    {
        let limits = Limits { millis: 300, ..Limits::default() };
        let _ = run(limits, Script { code, name: "test.js", data: false }, &library, &Ears::default());
        let until = Instant::now() + Duration::from_secs(2);
        while Arc::strong_count(&library) > 1 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(Arc::strong_count(&library), 1, "{code}");
    }
}

#[test]
fn a_flood_of_output_is_cut() {
    let kept: Arc<Mutex<Vec<String>>> = Arc::default();
    let every = Arc::new(AtomicU32::new(0));
    let (lines, all) = (Arc::clone(&kept), Arc::clone(&every));
    let ears = Ears {
        line: Arc::new(move |l| lines.lock().expect("no one else").push(l.to_string())),
        every_line: Arc::new(move |_| {
            all.fetch_add(1, Ordering::Relaxed);
        }),
        ..Ears::default()
    };
    let limits = Limits { output: 1_000, ..Limits::default() };
    let code = "for (var i = 0; i < 100000; i++) print('line ' + i)";
    let r = run(limits, Script { code, name: "test.js", data: false }, &host(library()), &ears);
    assert!(r.ok && r.cut, "{}", r.err);
    assert!(r.out.len() <= 1_000 && r.out.len() > 980, "{}", r.out.len());
    assert_eq!(every.load(Ordering::Relaxed), 100_000, "the log hears every line");
    let kept = kept.lock().expect("no one else");
    assert_eq!(kept.last().map(String::as_str), Some("\u{2026} (output past 1k characters is not kept)"));
    assert_eq!(kept[..kept.len() - 1].join("\n") + "\n", r.out);
}

#[test]
fn one_huge_call_is_refused() {
    for code in
        ["'x'.repeat(1e9).length", "new Array(6000000).fill(0)", "new Array(6000000).join('x')", "'x'.padStart(1e9)"]
    {
        let r = go(code);
        assert!(!r.ok && r.err.contains("5,000,000"), "{code}: {}", r.err);
    }
    let long = go("var a = 'a'.repeat(3000000); a.indexOf(a + 'b')");
    assert!(long.err.starts_with("RangeError: indexOf would compare more than"), "{}", long.err);
    // The guard changes nothing of what they answer.
    let same = go(
        "['abcb'.indexOf('b'), 'abcb'.lastIndexOf('b'), 'abcb'.indexOf('b', 2), 'a,b'.split(',').length, 'aa'.replace('a', '$&b'), 'aa'.replaceAll('a', function () { return 'c'; }), 'ab'.includes('b')].join()",
    );
    assert_eq!(value(&same), "1,3,3,2,aba,cc,true");
}

/// Kept too much: said, and the app carries on. It is bound even when the script catches what it is told.
#[test]
fn a_hoard_is_stopped() {
    let small = Limits { heap_mb: 32, ..Limits::default() };
    for code in [
        "var a = []; while (true) a.push(new Array(1000).join('x') + a.length);",
        "var a = []; while (true) a.push({ n: a.length });",
        "var s = 'x'; while (true) s = s + s;",
        "var b = []; while (true) b.push(new Uint8Array(1000000));",
        "new Uint8Array(500000000)",
    ] {
        let r = bound(code, small);
        assert!(!r.ok, "{code}");
        // A string has a longest length of its own, which it may come to first.
        let long = r.err == "InternalError: string too long (test.js, line 1)" && code.contains("s + s");
        assert!(r.err == "Stopped: past 32 MB of memory. Keep less at once." || long, "{code}: {}", r.err);
    }
    let caught = Limits { millis: 1_500, ..small };
    let r =
        bound("var a = []; for (;;) { try { while (true) a.push(new Array(1000).join('x')); } catch (e) {} }", caught);
    assert!(r.err.starts_with("Stopped"), "{}", r.err);
}

#[test]
fn deep_recursion_is_reported_not_fatal() {
    let r = go("function f(n) { return f(n + 1) + 1; } f(0)");
    assert!(!r.ok);
    assert_eq!(r.err, "Too deep: the script called itself too many times.");
    // The deepest call may still ask the app something.
    let deep = go(
        "var most = 0; function f(n) { most = n; try { f(n + 1); } catch (e) { return ygo.comb(5, 2); } } f(0); most > 1000 && ygo.comb(5, 2)",
    );
    assert_eq!(value(&deep), "10");
    for code in [
        "var a = []; for (var i = 0; i < 200000; i++) a = [a]; JSON.stringify(a)",
        "JSON.parse('['.repeat(200000))",
        "eval('('.repeat(100000))",
        "new RegExp('('.repeat(100000))",
    ] {
        assert!(!go(code).ok, "{code}");
    }
}

#[test]
fn an_error_says_where() {
    let r = go("var a = 1;\nvar b = undefinedThing + 1;");
    assert!(!r.ok);
    assert_eq!(r.err, "ReferenceError: undefinedThing is not defined (test.js, line 2)");
}

#[test]
fn a_bad_show_is_an_error_the_script_can_catch() {
    let r = go("
        try { ygo.show.chart({type: 'pie3d'}); } catch (e) { print('caught: ' + e.message); }
        ygo.show.stat({value: '63%', label: 'Opens a starter'}, {note: 'from 20,000 hands'});
        ygo.show.graph({edges: [['Ash', 'Maxx']]}, {title: 'Who stops whom', id: 'web'});");
    assert!(r.ok, "{}", r.err);
    assert!(r.out.contains("caught: show(chart)"), "{}", r.out);
    let kinds: Vec<BoardKind> = r.shown.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [BoardKind::Stat, BoardKind::Graph]);
    assert_eq!(r.shown[1].id.as_deref(), Some("web"));
    assert_eq!(r.shown[1].title, "Who stops whom");
    assert_eq!(r.shown[0].note, "from 20,000 hands");
}

#[test]
fn a_script_plays_on_a_table_of_its_own() {
    let r = go("
        var t = ygo.duel.start({seed: 3});
        var s = t.state();
        print(s.seats[0].hand.length, s.seats[0].deck);
        var res = t.do('draw');
        print(res.ok, t.state().seats[0].hand.length);");
    assert!(r.ok, "{}", r.err);
    assert_eq!(r.out, "5 35\ntrue 6\n");
}

#[test]
fn a_script_plays_a_sandbox_table_to_the_end() {
    let r = go("
        var t = ygo.duel.start({a: 'd1', b: 'd1', seed: 21, first: 1});
        print(t.seed, t.first, t.state().active);
        print(t.moves(1).length > 0, t.do('draw', 1).ok, t.result());
        var end = t.do('concede', 0);
        print(end.ended.winner, end.ended.kind, t.result().winner, t.do('draw', 1).ok);
        var u = ygo.duel.start({a: 'd1', b: 'd1'});
        print(u.seed !== 1 && u.seed > 0);");
    assert!(r.ok, "{}", r.err);
    assert_eq!(r.out, "21 1 1\ntrue true null\n1 scripted 1 false\ntrue\n");
}

#[test]
fn the_statistics_are_reachable() {
    let r = go("var w = ygo.stats.wilson(81, 263); [w[0].toFixed(3), ygo.stats.median([3,1,2])].join(' ')");
    assert_eq!(value(&r), "0.255 2");
}

#[test]
fn python_data_carries_the_decks() {
    let library = library();
    let data = WorldApi::new(&library, Door::default(), |_| (), || 1).python_data(40);
    assert!(data.contains("\"open\":\"d1\""));
    assert!(data.contains("Paper Lantern"));
}

#[test]
fn a_script_uses_the_world_s_own_library() {
    let r = go("var lib = ygo.use('lib/odds.js'); print(lib.twice(21));");
    assert!(r.ok, "{}", r.err);
    assert_eq!(r.out, "42\n");
    assert!(!go("ygo.use('lib/none.js');").ok);
}

#[test]
fn hostile_numbers_are_refused_at_the_door_not_looped_over() {
    for code in [
        "ygo.comb(1e15, 5e14)",
        "ygo.atLeast(1e300, 1e300, 1e300, 0)",
        "ygo.stats.binomCdf(2e9, 1e9, 0.5)",
        "ygo.handOdds({deck: 1000, hand: 60, groups: {a:60,b:60,c:60,d:60,e:60,f:60,g:60,h:60}, need: [{group:'a'},{group:'b'},{group:'c'},{group:'d'},{group:'e'},{group:'f'},{group:'g'},{group:'h'}]})",
        "ygo.comb(-1, 2.5)",
    ] {
        let r = go(code);
        assert!(!r.ok, "{code}");
        assert!(r.ms < 2_000, "{code} took {} ms", r.ms);
    }
    assert_eq!(go("print(ygo.comb(40, 5))").out, "658008\n");
}

#[test]
fn a_script_asks_for_the_banlist_on_a_day_and_checks_a_deck_against_it() {
    let go = |code: &str| {
        run(Limits::default(), Script { code, name: "ban.js", data: false }, &host(dated()), &Ears::default())
    };
    let l = go(
        "var l = ygo.banlist('2025-02-01'); print(l.title, l.start, l.end, l.limited.join('|'), l.status('jar of wishes'), l.status('Brick')); l.source",
    );
    assert!(value(&l).contains("Yugipedia"));
    assert_eq!(l.out, "January 2025 Lists (TCG) 2025-01-01 2025-03-31 Jar of Wishes limited unlimited\n");
    let now = go(
        "var l = ygo.banlist(); print(l.title, l.end, l.semiLimited[0], l.unmatched.join('|'), l.offList.join('|'))",
    );
    let today = "April 2025 Lists (TCG) null Paper Lantern & Quiet Spring Not In The Pool Jar of Wishes\n";
    assert_eq!(now.out, today, "{}", now.err);
    assert_eq!(value(&go("JSON.stringify(ygo.banlist('2001-01-01'))")), "null", "before the first list");

    let feb = go(
        "var r = ygo.legal(ygo.deck(), '2025-02-01'); print(r.legal, r.list); r.issues.map(function (i) { return i.message; }).join('|')",
    );
    assert_eq!(feb.out, "false January 2025 Lists (TCG)\n", "{}", feb.err);
    let said = value(&feb);
    assert!(said.contains("Jar of Wishes is limited to 1 on the January 2025 Lists (TCG), deck has 3."), "{said}");
    assert!(!said.contains("Paper Lantern"));
    let apr = go("ygo.legal('d1', '2025-05-01').issues.map(function (i) { return i.message; }).join('|')");
    let two = "Paper Lantern & Quiet Spring is limited to 2 on the April 2025 Lists (TCG), deck has 3.";
    assert!(value(&apr).contains(two), "{:?}", apr.value);

    for (code, words) in [
        ("ygo.banlist('May 2025')", "yyyy-MM-dd"),
        ("ygo.banlist('2025-05-01', 'md')", "'tcg' or 'ocg'"),
        ("ygo.banlist('2025-05-01', 'ocg')", "no OCG banlists are kept yet"),
        ("ygo.legal(null, '1999-01-01')", "no TCG list was in force then"),
    ] {
        assert!(go(code).err.contains(words), "{code}: {}", go(code).err);
    }
}

/// What the app itself trips over while it answers is said, and the run ends.
#[test]
fn a_run_whose_app_fails_is_said() {
    struct Broken;
    impl neue_core::world::world_api::WorldHost for Broken {
        fn card_by_id(&self, _: i32) -> Option<&neue_core::model::card::Card> {
            None
        }
        fn card_named(&self, _: &str) -> Option<&neue_core::model::card::Card> {
            None
        }
        fn search(&self, _: &str, _: i32) -> Vec<&neue_core::model::card::Card> {
            Vec::new()
        }
        fn deck(&self, _: Option<&str>) -> Option<neue_core::model::deck::DeckEntry> {
            None
        }
        fn decks(&self) -> Vec<neue_core::model::deck::DeckEntry> {
            panic!("the library is broken")
        }
    }
    let library: neue_script::Host = Arc::new(Broken);
    let go = |code| run(Limits::default(), Script { code, name: "a.js", data: false }, &library, &Ears::default());
    let r = go("print('before'); ygo.decks(); print('after');");
    assert_eq!((r.ok, r.err.as_str(), r.out.as_str()), (false, "The script failed.", "before\n"));
    // As with any other error, a script may go on without the answer.
    let r = go("try { ygo.decks(); } catch (e) { print('caught'); } ygo.comb(5, 2)");
    assert_eq!((value(&r), r.out.as_str()), ("10", "caught\n"));
}

/// A value read as data: one thing in two places is two, and there are so many parts of it at the most.
#[test]
fn data_is_read_a_part_at_a_time_and_only_so_many() {
    let read = |code: &str| {
        let ran =
            run(Limits::default(), Script { code, name: "test.js", data: true }, &host(library()), &Ears::default());
        ran.data.map(|e| json::to_text(&e)).ok_or(ran.err)
    };
    let twice = read("var a = { n: 1 }; ({ l: [a, a], m: a, k: [[1], [2]] })");
    assert_eq!(twice.as_deref(), Ok(r#"{"l":[{"n":1},{"n":1}],"m":{"n":1},"k":[[1],[2]]}"#));
    let many = |n: i32| read(&format!("var l = []; for (var i = 0; i < {n}; i++) l.push(0); ({{ l: l }})"));
    // The object and its list are two of them.
    assert_eq!(many(49_998).map(|text| text.len()), Ok(5 + 1 + 2 * 49_998 + 1));
    assert!(many(49_999).expect_err("one more").contains("The value holds more than 50k parts."));
    assert!(many(50_000).expect_err("by its parts").contains("more than 50k parts"));
    assert!(many(50_001).expect_err("by its length").contains("An array of 50001 at l."));
    assert_eq!(read("var b = [1]; [b, b]").as_deref(), Ok("[[1],[1]]"));
    let round = read("var a = []; a.push(a); a").expect_err("it never ends");
    assert!(round.contains("A cycle at [0]: the value refers back to itself."), "{round}");
    let round = read("var a = {}; a.b = [a]; a").expect_err("it never ends");
    assert!(round.contains("A cycle at b[0]: the value refers back to itself."), "{round}");
    let kinds = [("new Proxy({}, {})", "Proxy"), ("Promise.resolve(1)", "Promise"), ("Symbol('x')", "Symbol")];
    for (made, kind) in kinds {
        let why = read(&format!("({{ a: [1, {made}] }})")).expect_err("no data");
        assert!(why.contains(&format!("{kind} at a[1]")), "{why}");
    }
}
