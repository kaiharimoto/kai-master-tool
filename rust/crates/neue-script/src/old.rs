//! JavaScript the app's older engine read and this one does not: a world kept from before says plainly what to write
//! instead, under the error that names the line.

use neue_core::kotlin;

/// What stood for a thing then, and what stands for it now.
const THEN: [(&str, &str); 9] = [
    ("for each", "`for each (var x in list)` is not read any more: write `for (var x of list)`."),
    ("toSource", "`toSource()` is not there any more: write `JSON.stringify(value)`."),
    ("uneval(", "`uneval(value)` is not there any more: write `JSON.stringify(value)`."),
    ("let (", "`let (x = 1) { \u{2026} }` is not read any more: write `{ let x = 1; \u{2026} }`."),
    ("StopIteration", "`StopIteration` is not there any more: write the loop with `for (var x of list)`."),
    ("__iterator__", "`__iterator__` is not read any more: write the loop with `for (var x of list)`."),
    ("importClass", "Nothing of Java was ever in reach here: `ygo` is the one way to the app."),
    (
        " if ",
        "`catch (e if \u{2026})` is not read any more: write `catch (e) { if (\u{2026}) \u{2026} else throw e; }`.",
    ),
    ("<", "XML written among the code is not read any more: write it as text."),
];

/// A line on what `code` was written for, when the fault `words` tells of is the older engine's way of writing.
pub(crate) fn hint(line: &str, words: &str) -> Option<String> {
    let unread = words.starts_with("SyntaxError");
    let missing = words.starts_with("ReferenceError") || words.starts_with("TypeError: not a function");
    let found = THEN.iter().find(|(then, _)| {
        line.contains(then)
            && match *then {
                " if " => unread && line.contains("catch"),
                "<" => unread && ["= <", "=<", "(<", "return <"].iter().any(|before| line.contains(before)),
                "for each" | "let (" => unread,
                _ => missing,
            }
    });
    if let Some((_, now)) = found {
        return Some((*now).to_string());
    }
    // `function twice(x) x * 2`: a function's name and what it takes, and then no brace.
    let body = line.split("function").skip(1).any(|rest| {
        let after = rest.split_once(')').map(|(_, after)| kotlin::trim_start(after));
        after.is_some_and(|a| a.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '('))
    });
    (unread && body).then(|| {
        "`function twice(x) x * 2` is not read any more: write `function twice(x) { return x * 2; }`.".to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_older_way_of_writing_is_told_of() {
        let hinted = |line, words| hint(line, words).is_some();
        assert!(hinted("for each (var x in xs) {", "SyntaxError: x"));
        assert!(hinted("var f = function (x) x * 2;", "SyntaxError: x"));
        assert!(hinted("} catch (e if e.code) {", "SyntaxError: x"));
        assert!(hinted("var page = <p>words</p>;", "SyntaxError: x"));
        for line in ["x =<b/>;", "say(<b/>);", "return <b/>;", "function (x) _y", "function (x) (y)", "let (x = 1) {"] {
            assert!(hinted(line, "SyntaxError: x"), "{line}");
        }
        for line in ["uneval(x)", "throw StopIteration;", "o.__iterator__()", "importClass(a.b)"] {
            assert!(hinted(line, "ReferenceError: x"), "{line}");
        }
        assert!(hinted("print(o.toSource())", "TypeError: not a function (a.js, line 1)"));
        for (line, words) in [
            ("print('for each card');", "TypeError: not a function"),
            ("if (a < b { x", "SyntaxError: x"),
            ("var f = function (x) { return x }}", "SyntaxError: x"),
            ("function f(a, b) {", "SyntaxError: x"),
            ("toSource", "RangeError: x"),
            ("var a = 1 +;", "SyntaxError: x"),
            // The same words where they are read still, and went wrong for another reason.
            ("} catch (e) { if (e.code) x(); }", "TypeError: not a function"),
            ("var page = <p>words</p>;", "TypeError: not a function"),
            ("var f = function (x) x * 2;", "TypeError: not a function"),
            ("let (x = 1)", "ReferenceError: x"),
            ("uneval(a)", "SyntaxError: x"),
            ("function f(a, b) +", "SyntaxError: x"),
        ] {
            assert_eq!(hint(line, words), None, "{line}");
        }
    }
}
