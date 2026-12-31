//! What shuts a script in, at its edges: a call the engine cannot look up from is given up on and leaves nothing running,
//! promises without end are ended, and what a run says stopped it is what did.

mod common;
#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{Library, host, library, within};
use neue_core::json;
use neue_core::world::apps::app_runner::{AppCall, AppCode, Failed};
use neue_core::world::apps::ui_node::{PRESS, UiEvent};
use neue_core::world::apps::ui_tree::UiTree;
use neue_script::app::JsApp;
use neue_script::{Ears, Host, Limits, Ran, Script, run};
use quick::quick;

fn bound(code: &str, limits: Limits) -> Ran {
    run(limits, Script { code, name: "test.js", data: false }, &host(library()), &Ears::default())
}

/// A library whose `slow.md` takes the app `ms` to read.
fn slow(ms: u64) -> Host {
    host(Library { slow: Duration::from_millis(ms), ..library() })
}

/// Whether the run's thread is over within two seconds: it holds the library until then.
fn over(host: &Host) -> bool {
    let until = Instant::now() + Duration::from_secs(2);
    while Arc::strong_count(host) > 1 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    Arc::strong_count(host) == 1
}

/// Ears that keep every line heard, and a Stop that is pressed for one look alone, a tenth of a second in.
fn ears(presses: bool) -> (Ears, Arc<Mutex<Vec<String>>>) {
    let heard: Arc<Mutex<Vec<String>>> = Arc::default();
    let (line, every) = (Arc::clone(&heard), Arc::clone(&heard));
    let (used, began) = (AtomicBool::new(!presses), Instant::now());
    let ears = Ears {
        line: Arc::new(move |l| line.lock().expect("no one else").push(l.to_string())),
        every_line: Arc::new(move |l| every.lock().expect("no one else").push(format!("log {l}"))),
        stop: Arc::new(move || began.elapsed() > Duration::from_millis(100) && !used.swap(true, Ordering::Relaxed)),
    };
    (ears, heard)
}

#[test]
fn a_call_that_never_looks_up_is_given_up_on_after_stop_and_ends_when_it_can() {
    quick(Duration::from_millis(1_100), given_up_on_after_stop);
}

/// How long after its beginning a run was given up on.
fn given_up_on_after_stop() -> Duration {
    let host = slow(1_200);
    let (ears, heard) = ears(true);
    let code = "ygo.read('slow.md'); print('late'); while (true) {}";
    let began = Instant::now();
    let r = run(Limits::default(), Script { code, name: "test.js", data: false }, &host, &ears);
    let in_its_call = Arc::strong_count(&host) > 1;
    let took = began.elapsed();
    // So late that its call may have come back first says nothing of it.
    if took >= Duration::from_millis(1_100) {
        return took;
    }
    assert_eq!((r.ok, r.err.as_str(), r.out.as_str()), (false, "Stopped.", ""));
    assert!(took >= Duration::from_millis(500), "{took:?}");
    assert!(in_its_call, "it is in its call still");
    // Stop was pressed for one look: only its being given up on ends what is left of it.
    std::thread::sleep(Duration::from_millis(700));
    assert!(over(&host), "it went on by itself");
    assert_eq!(heard.lock().expect("no one else").as_slice(), [] as [&str; 0], "nothing of it is heard any more");
    took
}

#[test]
fn a_call_past_the_time_is_given_up_on_and_says_so() {
    quick(Duration::from_millis(2_950), given_up_on_past_the_time);
}

fn given_up_on_past_the_time() -> Duration {
    let host = slow(3_000);
    let limits = Limits { millis: 500, ..Limits::default() };
    let (ears, heard) = ears(false);
    let code = "ygo.read('slow.md'); print('late'); while (true) {}";
    let began = Instant::now();
    let r = run(limits, Script { code, name: "test.js", data: false }, &host, &ears);
    let took = began.elapsed();
    if took >= Duration::from_millis(2_950) {
        return took;
    }
    assert_eq!(r.err, "Stopped: past 0.5 seconds inside one call; it is left to finish on its own.");
    assert!(took >= Duration::from_millis(2_500), "{took:?}");
    std::thread::sleep(Duration::from_millis(400));
    assert!(over(&host), "it went on by itself");
    assert!(heard.lock().expect("no one else").is_empty());
    took
}

/// Each promise that is stopped has made two more: they are not all waited for.
#[test]
fn promises_without_end_are_ended() {
    let few = Limits { steps: 5_000_000, ..Limits::default() };
    let first =
        "function again() { Promise.resolve().then(again); Promise.resolve().then(again); while (true) {} } again();";
    let then = "Promise.resolve().then(function again() { Promise.resolve().then(again); Promise.resolve().then(again); \
                while (true) {} });";
    within(Duration::from_secs(5), || {
        for code in [first, then] {
            assert!(bound(code, few).err.starts_with("Stopped: past 5 million steps."));
        }
    });
}

/// Much is kept, and it is something else that goes wrong: that is what is said.
#[test]
fn memory_is_blamed_only_when_there_is_none_left() {
    let small = Limits { heap_mb: 32, steps: 5_000_000, ..Limits::default() };
    // In small pieces: a Mac may hand out a large one a third larger than was asked, and the engine counts what it was handed.
    let keeps = "for (var kept = [], i = 0; i < 2400; i++) kept.push(new Uint8Array(10000));\n";
    for (code, words) in [
        ("nope();", "ReferenceError: nope is not defined (test.js, line 2)"),
        ("while (true) {}", "Stopped: past 5 million steps. Fewer trials, or a cheaper loop."),
        ("(function deep() { return deep() + 1; })()", "Too deep: the script called itself too many times."),
        (
            "throw { toString: function () { while (true) {} } }",
            "Stopped: past 5 million steps. Fewer trials, or a cheaper loop.",
        ),
    ] {
        assert_eq!(bound(&format!("{keeps}{code}"), small).err, words, "{code}");
    }
    let nothing = bound("throw null;", small).err;
    assert!(!nothing.contains("memory") && !nothing.is_empty(), "{nothing}");
    let wordless = bound("throw { toString: function () { throw 1; } }", small).err;
    assert_eq!(wordless, "an error with no words");
}

/// Half of its thread's stack is the script's: far more than the engine gives by itself, and never all of it.
#[test]
fn a_script_goes_deep_and_not_through_the_floor() {
    let code = "var most = 0; function f(n) { most = n; f(n + 1); } try { f(1); } catch (e) {} most";
    let most: u32 = bound(code, Limits::default()).value.expect("how deep").parse().expect("a number");
    // As deep as the engine may be let go where Windows' compiler makes it (`STACK`).
    let least = if cfg!(target_env = "msvc") { 3_000 } else { 10_000 };
    assert!(most > least, "{most}");
}

#[test]
fn output_is_kept_to_the_last_letter_there_is_room_for() {
    let ten = Limits { output: 10, ..Limits::default() };
    let whole = bound("print('123456789')", ten);
    assert_eq!((whole.out.as_str(), whole.cut), ("123456789\n", false));
    let over = bound("print('1234567890')", ten);
    assert_eq!((over.out.as_str(), over.cut), ("", true));
}

/// The engine looks at the clock once in ten thousand steps: a script whose every step is a long call ends at the next one.
#[test]
fn a_script_that_only_asks_ends_at_its_next_call() {
    let host = slow(20);
    let (ears, _) = ears(true);
    let code = "for (;;) { try { ygo.read('slow.md'); } catch (e) {} }";
    let r = run(Limits::default(), Script { code, name: "test.js", data: false }, &host, &ears);
    assert_eq!(r.err, "Stopped.");
    assert!(over(&host), "it went on by itself");
}

#[test]
fn where_an_error_says_it_stands_is_no_longer_than_its_words() {
    let code = "var s = 'x'; while (s.length < 3000000) s += s; var e = new Error('q'); e.stack = '    at ' + s + ':1:1'; throw e";
    let err = bound(code, Limits::default()).err;
    assert!(err.starts_with("Error: q (xxx") && err.len() < 10_000, "{} letters", err.len());
}

// ---- An app's calls ----

fn app(slug: &str, on: &str) -> AppCode {
    let source = format!(
        "function init() {{ return {{}}; }}\nfunction view(s) {{ return ui.text('x'); }}\nfunction on(s, e) {{ {on} }}"
    );
    AppCode { slug: slug.to_string(), version: 1, source }
}

fn press() -> UiEvent {
    UiEvent { id: "go".to_string(), kind: PRESS.to_string(), value: json::Element::Null, seq: 1 }
}

fn failed<T>(call: AppCall<T>) -> Failed {
    match call {
        AppCall::Ok { .. } => panic!("it ran"),
        AppCall::Failed(f) => f,
    }
}

#[test]
fn an_app_reaches_nothing_but_its_door() {
    let names = "require process module exports global window self document fetch XMLHttpRequest WebSocket EventSource \
        importScripts Worker setTimeout setInterval setImmediate performance navigator Deno Bun std os bjs scriptArgs load \
        loadFile read readFile readline write open exec system quit exit gc WebAssembly __ygo __print __loadScript";
    let asked: Vec<String> = names.split_whitespace().map(|n| format!("typeof {n}")).collect();
    let code = app("probe", &format!("return {{ seen: [{}] }};", asked.join(", ")));
    match JsApp::default().on(&code, "{}", &press(), &host(library())) {
        AppCall::Ok { value, .. } => {
            let undefined = vec!["\"undefined\""; asked.len()].join(",");
            assert_eq!(value, format!("{{\"seen\":[{undefined}]}}"), "{names}");
        }
        AppCall::Failed(f) => panic!("{}", f.words()),
    }
}

#[test]
fn an_app_s_call_that_never_looks_up_is_given_up_on_when_it_is_stopped() {
    quick(Duration::from_millis(1_300), || {
        let runner = Arc::new(JsApp::default());
        let (other, host) = (Arc::clone(&runner), slow(1_500));
        let stopper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            other.stop("probe");
        });
        let c = failed(runner.on(&app("probe", "ygo.read('slow.md'); while (true) {}"), "{}", &press(), &host));
        stopper.join().expect("it pressed Stop");
        assert_eq!((c.error.as_str(), c.stopped, c.line), ("Stopped.", true, None));
        assert!(c.ms >= 600, "{} ms", c.ms);
        std::thread::sleep(Duration::from_millis(600));
        assert!(over(&host), "it went on by itself");
        Duration::from_millis(u64::try_from(c.ms).expect("a time"))
    });
}

/// One call of an app ends while the next has begun: Stop is still the next one's.
#[test]
fn a_call_that_ends_leaves_the_next_one_its_stop() {
    quick(Duration::from_millis(1_500), || {
        let runner = Arc::new(JsApp::default());
        let (first, second) = (Arc::clone(&runner), Arc::clone(&runner));
        let short = std::thread::spawn(move || {
            first.on(&app("probe", "ygo.read('slow.md'); return s;"), "{}", &press(), &slow(400))
        });
        std::thread::sleep(Duration::from_millis(150));
        let began = Instant::now();
        let long =
            std::thread::spawn(move || failed(second.on(&app("probe", "while (true) {}"), "{}", &press(), &slow(0))));
        assert!(matches!(short.join().expect("it ended"), AppCall::Ok { .. }));
        std::thread::sleep(Duration::from_millis(100));
        runner.stop("probe");
        let error = long.join().expect("it ended").error;
        // One whose Stop came so late that its steps ran out first was not stopped in time.
        if error.starts_with("Stopped: past ") {
            return Duration::MAX;
        }
        assert_eq!(error, "Stopped.");
        began.elapsed()
    });
}

#[test]
fn code_too_long_is_not_run_at_all() {
    let long = format!("return s; /* {} */", "x".repeat(neue_core::world::apps::app_limits::CODE));
    let c = failed(JsApp::default().on(&app("probe", &long), "{}", &press(), &host(library())));
    assert!(!c.stopped && c.ms == 0 && !c.error.is_empty());
}

/// A text as long as asked, which `repeat` would not make.
const BIG: &str = "function big(t, n) { while (t.length < n) t += t; return t.slice(0, n); }";

/// What a script hands the app is bounded before a byte of it is copied out of the engine: the app's own memory is not.
#[test]
fn more_than_the_door_takes_at_once_is_refused_before_it_is_read() {
    let caught = |make: &str| {
        let code = format!(
            "{BIG} var raw = {make}; JSON.stringify = function () {{ return raw; }}; try {{ ygo.card('x'); 'taken' }} catch (e) {{ e.message }}"
        );
        let r = bound(&code, Limits::default());
        assert!(r.ok, "{make}: {}", r.err);
        r.value.expect("a word")
    };
    let long = "ygo: that is more than 48 MB in one call. Hand over less at once.";
    assert_eq!(caught("big('x', 48 * 1024 * 1024 + 1)"), long);
    assert_eq!(caught("big('x', 48 * 1024 * 1024)"), "taken", "as much as it takes is no more than it takes");
    // A letter of three bytes is three.
    assert_eq!(caught("big('\u{4e16}', 17 * 1024 * 1024)"), long);
    let many = "ygo: that is more than 2200 thousand parts in one call. Hand over less at once.";
    assert_eq!(caught("'[' + '0,'.repeat(2200000) + '0]'"), many);
    assert_eq!(caught("'[' + '0,'.repeat(2199999) + '0]'"), "taken");
    assert_eq!(caught("'[]['.repeat(1100001)"), many, "a list is one as well as what is in it");
    assert_eq!(caught("'{}'.repeat(2200001)"), many);
    // Through the prelude, as a script would: caught like any error of its own.
    let code = "var l = new Array(5000000).fill(0); try { ygo.show.table({ columns: ['a'], rows: l }) } catch (e) { e.message }";
    let said = bound(code, Limits::default()).value.expect("a word");
    assert!(said.contains("Hand over less at once."), "{said}");
}

/// Two samples of a million, each number written out in full, still go through.
#[test]
fn a_sample_as_long_as_the_app_takes_goes_through_the_door() {
    let code =
        "var r = ygo.rng(5), a = []; for (var i = 0; i < 1000000; i++) a.push(r.next()); ygo.stats.mean(a) > 0.49";
    let r = bound(code, Limits::default());
    assert_eq!((r.err.as_str(), r.value.as_deref()), ("", Some("true")));
}

/// One text in many places of a value read as data is a copy for each once it is out: the text is counted, not the places.
#[test]
fn a_value_read_as_data_holds_so_much_text_and_no_more() {
    let read = |code: &str| {
        let r = run(
            Limits::default(),
            Script { code: &format!("{BIG} {code}"), name: "test.js", data: true },
            &host(library()),
            &Ears::default(),
        );
        r.data.map(|d| json::to_text(&d).len()).ok_or(r.err)
    };
    let much = "The value holds more than 8 MB of text.";
    assert_eq!(
        read("var t = big('x', 8000000), l = []; for (var i = 0; i < 400; i++) l.push(t); ({ l: l })"),
        Err(much.into())
    );
    assert_eq!(
        read("({ a: big('x', 8 * 1024 * 1024 - 1) })"),
        Ok(8 * 1024 * 1024 - 1 + 8),
        "its key is a letter of it"
    );
    assert_eq!(read("({ a: big('x', 8 * 1024 * 1024) })"), Err(much.into()));
    let keys = "var o = {}; o[big('k', 9000000)] = 1; o";
    assert_eq!(read(keys), Err(much.into()), "a key is text too");
    // Where something is refused is said with all of its way there, and with nothing of what was read before it.
    let deep = "({ a: { b: 1 }, c: [[0], { 'd e': [1, 2, function () {}] }] })";
    let at = "A function at c[1].d e[2]: an effect is built as data, never code. Call the builder, do not pass it.";
    assert_eq!(read(deep), Err(at.into()));
    // A long key over many values is not written out for each of them.
    let wide = "var o = {}, l = []; for (var i = 0; i < 40000; i++) l.push(i); o['k'.repeat(4000000)] = l; o";
    assert!(within(Duration::from_secs(5), || read(wide).is_ok()));
}

/// With nothing left the engine has no room for an error, and throws `null`: by the time it is looked at the room is back.
#[test]
fn memory_is_blamed_when_the_script_let_go_of_it_as_it_ended() {
    let small = Limits { heap_mb: 32, ..Limits::default() };
    for code in [
        "function f() { var a = []; for (;;) a.push({}) } f()",
        "var a = []; for (var i = 0; i < 3000000; i++) a.push(i); a.sort()",
        "function f() { var a = []; for (;;) a.push('x' + a.length) } f()",
    ] {
        assert_eq!(bound(code, small).err, "Stopped: past 32 MB of memory. Keep less at once.", "{code}");
    }
}

/// With room left for an error and none for its words the engine throws one that says nothing. Which it is hangs on the last few bytes, so
/// each run holds a little more than the one before as it comes to its end.
#[test]
fn memory_is_blamed_where_there_was_no_room_to_say_so() {
    let small = Limits { heap_mb: 2, ..Limits::default() };
    for more in 0..300 {
        let code = format!(
            "function f() {{ var pad = new Array(300), a = new Array(9000), i = 0; while (i < {more}) pad[i++] = 'p' + i; \
             for (i = 0;; i++) a[i] = new Uint8Array(300) }} f()"
        );
        assert_eq!(bound(&code, small).err, "Stopped: past 2 MB of memory. Keep less at once.", "{more}");
    }
    let own = bound("throw new InternalError()", small).err;
    assert!(!own.contains("memory") && own.starts_with("InternalError"), "{own}");
}

/// An error may be as long as a script likes; what is said of it may not.
#[test]
fn the_words_of_an_error_are_cut() {
    for code in ["throw big('x', 60000000)", "throw new Error(big('x', 60000000))", "throw big('\u{4e16}', 20000000)"] {
        let r = bound(&format!("{BIG} {code}"), Limits::default());
        assert!(r.err.len() < 4_100 && r.err.contains('\u{2026}'), "{code}: {} bytes", r.err.len());
    }
    let r = bound("throw 'x'.repeat(3000)", Limits::default());
    assert_eq!(r.err, "x".repeat(3000), "one of a common length is whole");
}

/// The app `slug` with `view` as the body of its `view(s)`, drawn once.
/// What an app comes to in the second a call has. A busy computer may take longer over what is asked here, which is no answer to it:
/// it is asked again, four times at most.
fn in_time<T>(asks: impl Fn() -> AppCall<T>) -> AppCall<T> {
    let late = |call: &AppCall<T>| matches!(call, AppCall::Failed(f) if f.error.starts_with("Stopped: past 1 second"));
    (0..3).map(|_| asks()).find(|call| !late(call)).unwrap_or_else(asks)
}

fn drawn(slug: &str, view: &str) -> AppCall<UiTree> {
    let source =
        format!("function init() {{ return {{}}; }}\nfunction view(s) {{ {view} }}\nfunction on(s, e) {{ return s; }}");
    let app = AppCode { slug: slug.to_string(), version: 1, source };
    in_time(|| JsApp::default().view(&app, "{}", &host(library())))
}

/// What an app prints is kept out of the engine, whose memory is what is bounded: each line has its first letters alone.
#[test]
fn what_an_app_prints_is_kept_to_so_many_letters_a_line() {
    let view = format!(
        "{BIG} var t = big('\u{4e16}', 1000000); for (var i = 0; i < 200; i++) print(i, t); return ui.text('x');"
    );
    let AppCall::Ok { printed, .. } = drawn("loud", &view) else { panic!("it did not run") };
    assert_eq!(printed.len(), 200);
    assert!(
        printed.iter().all(|line| (19_990..=20_000).contains(&line.len())),
        "{:?}",
        printed.first().map(String::len)
    );
    assert!(printed[7].starts_with("7 \u{4e16}") && printed[7].ends_with('\u{4e16}'), "no letter is cut in two");
    // One line of many long words is no more than that either, and takes no time to say.
    let view =
        format!("{BIG} var l = new Array(8).fill(big('x', 4000000)); print.apply(null, l); return ui.text('x');");
    let wide = within(Duration::from_secs(5), || drawn("wide", &view));
    let AppCall::Ok { printed, .. } = wide else { panic!("it did not run") };
    assert_eq!(printed.iter().map(String::len).collect::<Vec<_>>(), [20_000]);
    let AppCall::Ok { printed, .. } = drawn("few", "print('a', 1, null, ''); return ui.text('x');") else { panic!() };
    assert_eq!(printed, ["a 1 null "]);
}

#[test]
fn a_script_prints_no_more_at_once_than_the_door_takes() {
    let code = format!("{BIG} print.apply(null, new Array(8).fill(big('x', 4000000))); print('after')");
    let r = within(Duration::from_secs(10), || bound(&code, Limits::default()));
    assert!(r.ok && r.cut, "{}", r.err);
    assert_eq!(r.out, "after\n");
}

/// A screen far past what is drawn is refused before it is copied out of the engine or read.
#[test]
fn a_screen_far_too_large_is_refused_before_it_is_read() {
    // Past both bounds at once, and written out well within the second a call has, on a slow computer too.
    let many = "return { t: 'col', c: new Array(1000001).fill('a line of made-up words') };";
    let why = failed(drawn("many", many));
    assert_eq!(why.error, "the screen is more than 16 MB. Show less at once.");
    let parts = "return { t: 'col', c: new Array(1000001).fill(0) };";
    assert_eq!(failed(drawn("parts", parts)).error, "the screen is more than 1000 thousand parts. Show less at once.");
    let state = format!("{BIG} return {{ t: big('x', 30000000) }};");
    let why = failed(in_time(|| JsApp::default().on(&app("state", &state), "{}", &press(), &host(library()))));
    assert!(why.error.starts_with("the state would be 29296 KB;"), "{}", why.error);
    assert!(matches!(drawn("fits", "return { t: 'col', c: new Array(900000).fill(0) };"), AppCall::Ok { .. }));
}
/// A board is kept out of the engine until the run is over, so what all of them hold is bounded and not each alone.
#[test]
fn the_boards_of_a_run_hold_so_much_together() {
    let code = "var t = big('x', 10 * 1024 * 1024), said = 'all'; for (var i = 0; i < 6; i++) { \
        try { ygo.show.table({ columns: ['a'], rows: [[t]] }) } catch (e) { said = i + ' ' + e.message; break } } \
        ygo.show.stat({ value: '1', label: 'small' }); said";
    let r = bound(&format!("{BIG} {code}"), Limits::default());
    let words = "4 ygo: the boards of a run hold at most 48 MB together. Show less.";
    assert_eq!((r.value.as_deref(), r.err.as_str()), (Some(words), ""));
    assert_eq!(r.shown.len(), 5, "a small one still has room");
}
