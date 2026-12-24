//! `fixtures/world/scripts.json`: made-up scripts, and what Kotlin's engine (Rhino) answers to each. This engine has to
//! answer the same, or the difference stands in [`DIFFERENT`] with what it answers and why. An answer listed there that is
//! the same after all fails too, so the list is what it says it is.

mod common;

use std::sync::Arc;

use common::{Library, card, deck};
use neue_core::json;
use neue_core::model::card::Card;
use neue_script::{Ears, Limits, Ran, Script, run};
use serde_json::Value;

/// A script's name, what this engine answers where Rhino answers otherwise, and why.
const DIFFERENT: &[(&str, &str, &str)] = &[
    (
        "last-try",
        r#"gave "1""#,
        "By the language's rules a `finally` that ends by itself leaves the value alone. Rhino gives the last line's.",
    ),
    (
        "print-numbers",
        r#"printed "0 0 1e+21 1e-7 123456789012345680000 0.30000000000000004 0.3333333333333333 Infinity -Infinity NaN 5e-324 1.7976931348623157e+308\n""#,
        "Java writes the smallest number there is with a digit more.",
    ),
    (
        "math",
        r#"gave "-Infinity Infinity 0 3 -1 -4 3 5 3 3 31 5.5""#,
        "Rhino divides two logarithms; this one asks for the logarithm to base 2.",
    ),
    (
        "text-half-pair",
        r#"gave "8 1""#,
        r"Half a character is written `\ud83c` in JSON since 2019, so the text can be read again.",
    ),
    ("regexp-newer", r#"gave "true 7""#, "Look-behind and named groups, which Rhino refuses."),
    (
        "sort-stable",
        r#"gave "0,3,6,9,12,15,18,21,24,27,30,33,36,39,1,4,7,10,13,16,19,22,25,28,31,34,37,2,5,8,11,14,17,20,23,26,29,32,35,38""#,
        "Equal ones keep the order they came in, as the language has asked since 2019. Rhino shuffles them.",
    ),
    (
        "closures-let-loop",
        r#"gave "0,1,2""#,
        "Each turn of a loop has its own `let`, as the language has it. Rhino gave every closure the last.",
    ),
    (
        "const-changed",
        r#"printed "TypeError\n"; gave "1""#,
        "A `const` given another value is an error. Rhino leaves the value and says nothing.",
    ),
    (
        "old-for-each",
        r#"failed "SyntaxError: Unexpected identifier 'each' (test.js, line 1)\n  var s = 0; for each (var x in [1, 2, 3]) s += x; s\n`for each (var x in list)` is not read any more: write `for (var x of list)`.""#,
        "Rhino's own, from before `for … of`. Said with what to write instead.",
    ),
    (
        "old-expression-closure",
        r#"failed "SyntaxError: Unexpected identifier 'x' (test.js, line 1)\n  function twice(x) x * 2; twice(4)\n`function twice(x) x * 2` is not read any more: write `function twice(x) { return x * 2; }`.""#,
        "Rhino's own. Said with what to write instead.",
    ),
    (
        "old-to-source",
        r#"failed "TypeError: not a function (test.js, line 1)\n  ({ a: 1, b: 'x' }).toSource()\n`toSource()` is not there any more: write `JSON.stringify(value)`.""#,
        "Rhino's own. Said with what to write instead.",
    ),
    (
        "old-uneval",
        r#"failed "ReferenceError: uneval is not defined (test.js, line 1)\n`uneval(value)` is not there any more: write `JSON.stringify(value)`.""#,
        "Rhino's own. Said with what to write instead.",
    ),
    (
        "old-conditional-catch",
        r#"failed "SyntaxError: Unexpected token 'if' (test.js, line 1)\n  try { throw 5; } catch (e if e === 5) { 'five'; }\n`catch (e if …)` is not read any more: write `catch (e) { if (…) … else throw e; }`.""#,
        "Rhino's own. Said with what to write instead.",
    ),
    (
        "old-comprehension",
        r#"failed "SyntaxError: unexpected token in expression: 'for' (test.js, line 1)\n  [for (x of [1, 2, 3]) x * 2].join()""#,
        "Neither reads it.",
    ),
    (
        "old-let-expression",
        r#"failed "SyntaxError: expecting ';' (test.js, line 1)\n  let (x = 2) { x * 2; }\n`let (x = 1) { … }` is not read any more: write `{ let x = 1; … }`.""#,
        "Rhino's own. Said with what to write instead.",
    ),
    (
        "old-xml",
        r#"failed "SyntaxError: unexpected token in expression: '<' (test.js, line 1)\n  var x = <a><b>1</b></a>; x.b.toString()\nXML written among the code is not read any more: write it as text.""#,
        "Rhino's own. Said with what to write instead.",
    ),
    ("old-caller", r#"gave "undefined undefined""#, "`f.arguments` and `f.arity`, Rhino's own."),
    ("old-watch", r#"gave "function undefined undefined function""#, "`StopIteration`, Rhino's own."),
    (
        "error-undefined-name",
        r#"failed "ReferenceError: nope is not defined (test.js, line 2)""#,
        "The engine's own words for it.",
    ),
    (
        "error-not-a-function",
        r#"failed "TypeError: not a function (test.js, line 3)\n  o.go();""#,
        "The engine does not name what was no function, so its line is shown.",
    ),
    (
        "error-null-property",
        r#"failed "TypeError: cannot read property 'a' of null (test.js, line 2)""#,
        "The engine's own words for it.",
    ),
    (
        "error-undefined-property",
        r#"failed "TypeError: cannot read property 'b' of undefined (test.js, line 2)""#,
        "The engine's own words for it.",
    ),
    (
        "error-thrown-made-before",
        r#"failed "Error: early (test.js, line 1)""#,
        "Where an error was made, not where it was thrown.",
    ),
    ("error-thrown-words", r#"failed "just words""#, "What is thrown and is no `Error` carries no place."),
    ("error-thrown-object", r#"failed "[object Object]""#, "What is thrown and is no `Error` carries no place."),
    (
        "error-syntax",
        r#"failed "SyntaxError: unexpected token in expression: ';' (test.js, line 2)\n  var b = ;""#,
        "The engine's own words for it.",
    ),
    (
        "error-syntax-unclosed",
        r#"failed "SyntaxError: the script ends before it is finished (test.js, line 3)""#,
        "The engine's own words for it.",
    ),
    (
        "error-syntax-text",
        r#"failed "SyntaxError: unexpected end of string (test.js, line 1)\n  var s = 'open;""#,
        "The engine's own words for it.",
    ),
    (
        "error-in-eval",
        r#"failed "SyntaxError: unexpected token in expression: ';' (eval code, line 1)""#,
        "The engine's own words for it.",
    ),
    ("error-range", r#"failed "RangeError: invalid array length (test.js, line 1)""#, "The engine's own words for it."),
    ("error-regexp", r#"failed "SyntaxError: expecting ')' (test.js, line 1)""#, "The engine's own words for it."),
    (
        "error-json",
        r#"failed "SyntaxError: Expected property name or '}' in JSON at position 1 (line 1 column 2) (test.js, line 1)""#,
        "The engine's own words for it.",
    ),
    (
        "error-inside-used",
        r#"failed "ReferenceError: nope is not defined (eval code, line 2)""#,
        "The engine's own words for it.",
    ),
    ("error-uri", r#"failed "URIError: expecting hex digit (test.js, line 1)""#, "The engine's own words for it."),
    (
        "error-in-callback",
        r#"failed "TypeError: cannot read property 'z' of undefined (test.js, line 3)""#,
        "The engine's own words for it.",
    ),
];

fn world() -> Library {
    let lantern = card(900_000_001, "Paper Lantern", "Effect Monster", "effect", "Add 1 card.");
    Library {
        cards: vec![
            Card { atk: Some(1200), def: Some(800), level: Some(4), ..lantern },
            card(900_000_002, "Ink Stone", "Normal Monster", "normal", ""),
            card(900_000_003, "Folded Note", "Spell Card", "spell", "Draw 1 card."),
        ],
        decks: vec![deck("d1", "Paper", &[(900_000_001, 3), (900_000_002, 34), (900_000_003, 3)])],
        groups: vec![("Starters".to_string(), vec![900_000_001])],
        files: vec![
            ("lib/twice.js", "var twice = function (x) { return 2 * x; }; ({ twice: twice })".to_string()),
            ("lib/broken.js", "var a = 1;\nnope();".to_string()),
        ],
        ..Library::default()
    }
}

/// An answer on one line: what was printed, then the value, what was read or what went wrong.
fn line(out: &str, value: Option<&str>, read: Option<&str>, err: &str) -> String {
    let mut parts = Vec::new();
    if !out.is_empty() {
        parts.push(format!("printed {out:?}"));
    }
    parts.extend(value.map(|v| format!("gave {v:?}")));
    parts.extend(read.map(|r| format!("read {r}")));
    if !err.is_empty() {
        parts.push(format!("failed {err:?}"));
    }
    parts.join("; ")
}

fn kotlins(s: &Value) -> String {
    let text = |key: &str| s[key].as_str().unwrap_or_default();
    // The tree as it is written, so a number is its digits.
    let read = s.get("read").map(ToString::to_string);
    line(text("out"), s["value"].as_str(), read.as_deref(), text("err"))
}

fn ours(r: &Ran) -> String {
    let read = r.data.as_ref().map(|d| serde_json::from_str::<Value>(&json::to_text(d)).expect("JSON").to_string());
    line(&r.out, r.value.as_deref(), read.as_deref(), &r.err)
}

#[test]
fn every_script_answers_as_kotlin_s_engine_does_or_is_listed() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/world/scripts.json");
    let scripts: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).expect(path)).expect("JSON");
    assert!(scripts.len() > 100);
    let host: neue_script::Host = Arc::new(world());
    let mut wrong = Vec::new();
    for s in &scripts {
        let (name, code) = (s["name"].as_str().expect("a name"), s["code"].as_str().expect("code"));
        let script = Script { code, name: "test.js", data: s["data"].as_bool().unwrap_or(false) };
        let (kotlin, here) = (kotlins(s), ours(&run(Limits::default(), script, &host, &Ears::default())));
        let listed = DIFFERENT.iter().find(|(n, _, _)| *n == name).map(|(_, answer, _)| *answer);
        match listed {
            Some(answer) if answer != here => wrong.push(format!("{name}: listed as {answer}\n  now {here}")),
            Some(_) if here == kotlin => wrong.push(format!("{name}: listed, and the same")),
            None if here != kotlin => wrong.push(format!("{name}\n  kotlin {kotlin}\n  here   {here}")),
            _ => {}
        }
    }
    for (name, _, why) in DIFFERENT {
        assert!(scripts.iter().any(|s| s["name"] == *name) && !why.is_empty(), "{name} is no script of the fixture");
    }
    assert!(wrong.is_empty(), "{} of {}\n{}", wrong.len(), scripts.len(), wrong.join("\n"));
}
