//! Many wrong ports in one build, each behind a switch.
//!
//! A build for every wrong port was the time `cargo xtask mutants` took: 3,300 of them at about 17 seconds each. So
//! the body of a function that holds some is written out once for each, and once as it is:
//!
//! ```text
//! fn port(…) -> … { match crate::wrong_port::active() { 12 => { its body, wrong }, 13 => { … }, _ => { its body } } }
//! ```
//!
//! Which one runs is read from [`SWITCH`] when the program starts. A wrong port that stands outside a function, or
//! whose function cannot be written so (a `const fn`, one that returns `impl Trait`), is left for a build of its own:
//! [`Source::left`] and [`blamed`] say which.

use std::ops::Range;

use serde_json::Value;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

/// The variable that names the wrong port a run holds, by its number.
pub const SWITCH: &str = "NEUE_WRONG_PORT";

/// What each crate that holds some is given: which of them is switched on.
pub const MODULE: &str = "
/// Which wrong port this run holds (cargo xtask mutants).
pub mod wrong_port {
    static ACTIVE: std::sync::LazyLock<usize> =
        std::sync::LazyLock::new(|| std::env::var(\"NEUE_WRONG_PORT\").ok().and_then(|n| n.parse().ok()).unwrap_or(usize::MAX));
    pub fn active() -> usize { *ACTIVE }
}
";

/// One replacement: the bytes it takes the place of, what is written there, and its number.
#[derive(Debug, Clone)]
pub struct Change<'a> {
    pub at: Range<usize>,
    pub to: &'a str,
    pub id: usize,
}

/// A wrong port's own body, and its number.
type Variant = (Range<usize>, usize);

/// A file with its wrong ports switched, and where each stands in it.
#[derive(Debug, Default)]
pub struct Source {
    pub text: String,
    /// Each function's whole body as written, and what it holds.
    functions: Vec<(Range<usize>, Vec<Variant>)>,
    /// Those that stand in no function that can be switched.
    pub left: Vec<usize>,
}

/// The bodies that can be written out more than once: each outermost function's, and what a `LazyLock` is made by.
struct Bodies(Vec<Range<usize>>);

impl Bodies {
    fn hold(&mut self, body: &impl Spanned) {
        self.0.push(body.span().byte_range());
    }
}

impl<'ast> Visit<'ast> for Bodies {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        if item.sig.constness.is_none() {
            self.hold(&item.block);
        }
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        if item.sig.constness.is_none() {
            self.hold(&item.block);
        }
    }

    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        if let Some(body) = &item.default {
            self.hold(body);
        }
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        let made = matches!(&*call.func, syn::Expr::Path(path)
            if path.path.segments.len() > 1 && path.path.segments.iter().rev().nth(1).is_some_and(|s| s.ident == "LazyLock"));
        match call.args.first() {
            Some(syn::Expr::Closure(by)) if made => self.hold(&by.body),
            _ => visit::visit_expr_call(self, call),
        }
    }
}

/// `source` with every one of `changes` behind its switch.
pub fn switched(source: &str, changes: &[Change<'_>]) -> Result<Source, String> {
    let file = syn::parse_file(source).map_err(|e| format!("cannot be read as Rust: {e}"))?;
    let mut bodies = Bodies(Vec::new());
    bodies.visit_file(&file);
    bodies.0.sort_by_key(|body| body.start);
    let mut out = Source::default();
    let mut done = 0;
    let mut held = vec![false; changes.len()];
    for body in &bodies.0 {
        let within: Vec<(usize, &Change<'_>)> = changes
            .iter()
            .enumerate()
            .filter(|(_, change)| body.start <= change.at.start && change.at.end <= body.end)
            .collect();
        if within.is_empty() {
            continue;
        }
        out.text.push_str(&source[done..body.start]);
        let start = out.text.len();
        out.text.push_str("{ match crate::wrong_port::active() { ");
        let mut variants = Vec::new();
        for (index, change) in within {
            held[index] = true;
            out.text.push_str(&format!("{} => {{ ", change.id));
            let from = out.text.len();
            out.text.push_str(&source[body.start..change.at.start]);
            out.text.push_str(change.to);
            out.text.push_str(&source[change.at.end..body.end]);
            variants.push((from..out.text.len(), change.id));
            out.text.push_str("\n} ");
        }
        out.text.push_str("_ => { ");
        out.text.push_str(&source[body.clone()]);
        out.text.push_str("\n} } }");
        out.functions.push((start..out.text.len(), variants));
        done = body.end;
    }
    out.text.push_str(&source[done..]);
    out.left = changes.iter().zip(held).filter(|(_, held)| !held).map(|(change, _)| change.id).collect();
    Ok(out)
}

impl Source {
    /// The wrong ports an error at these bytes speaks of: the one whose body holds it, or else all of its function's.
    fn at(&self, bytes: &Range<usize>) -> Vec<usize> {
        let holds = |outer: &Range<usize>| outer.start <= bytes.start && bytes.end <= outer.end;
        let Some((_, variants)) = self.functions.iter().find(|(function, _)| holds(function)) else {
            return Vec::new();
        };
        match variants.iter().find(|(body, _)| holds(body)) {
            Some((_, id)) => vec![*id],
            None => variants.iter().map(|(_, id)| *id).collect(),
        }
    }
}

/// The wrong ports that `cargo build --message-format=json` stopped at, or the first error that is none of theirs.
/// `source` finds a file as it was written, by the name the compiler gives it.
pub fn blamed<'a>(said: &str, source: impl Fn(&str) -> Option<&'a Source>) -> Result<Vec<usize>, String> {
    let mut found = Vec::new();
    let mut other = None;
    for message in said.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
        let message = &message["message"];
        if message["level"] != "error" {
            continue;
        }
        let before = found.len();
        for span in message["spans"].as_array().into_iter().flatten().filter(|span| span["is_primary"] == true) {
            // What a macro writes is where the macro is called.
            let mut span = span;
            while !span["expansion"].is_null() {
                span = &span["expansion"]["span"];
            }
            let byte = |key: &str| span[key].as_u64().and_then(|n| usize::try_from(n).ok());
            if let (Some(name), Some(start), Some(end)) =
                (span["file_name"].as_str(), byte("byte_start"), byte("byte_end"))
                && let Some(source) = source(name)
            {
                found.extend(source.at(&(start..end)));
            }
        }
        // What the compiler says last, of the others before it.
        let closing = message["message"].as_str().is_some_and(|text| text.starts_with("aborting due to"));
        if found.len() == before && !closing {
            other.get_or_insert_with(|| message["rendered"].as_str().unwrap_or_default().to_string());
        }
    }
    found.sort_unstable();
    found.dedup();
    if found.is_empty() { Err(other.unwrap_or_default()) } else { Ok(found) }
}

#[cfg(test)]
mod tests {
    use super::{Change, blamed, switched};

    const SOURCE: &str = "// é世\nconst LIMIT: i32 = 3;\n\
        fn low(n: i32) -> bool {\n    n < LIMIT\n}\n\
        const fn fixed() -> i32 { 4 }\n\
        static WORDS: std::sync::LazyLock<Vec<i32>> = std::sync::LazyLock::new(|| vec![5]);\n\
        impl S { fn both(&self) -> i32 { 6 + self.n } }\n";

    fn change(from: &str, to: &'static str, id: usize) -> Change<'static> {
        let start = SOURCE.find(from).expect("the text is there");
        Change { at: start..start + from.len(), to, id }
    }

    #[test]
    fn a_function_is_written_once_for_each_and_once_as_it_is() {
        let source = switched(
            SOURCE,
            &[
                change("n < LIMIT", "n <= LIMIT", 1),
                change("i32 = 3", "i32 = 2", 2),
                change("{ 4 }", "{ 5 }", 3),
                change("vec![5]", "vec![6]", 4),
                change("6 +", "7 +", 5),
                change("self.n", "0", 6),
            ],
        )
        .expect("it is Rust");
        assert_eq!(source.left, [2, 3], "a constant and a const fn cannot be switched");
        for part in [
            "fn low(n: i32) -> bool { match crate::wrong_port::active() { 1 => { {\n    n <= LIMIT\n}\n} _ => { {\n    n < LIMIT\n}\n} } }\n",
            "LazyLock::new(|| { match crate::wrong_port::active() { 4 => { vec![6]\n} _ => { vec![5]\n} } })",
            "5 => { { 7 + self.n }\n} 6 => { { 6 + 0 }\n} _ => { { 6 + self.n }\n} } } }",
            "// é世\nconst LIMIT: i32 = 3;\n",
        ] {
            assert!(source.text.contains(part), "{part}\nis not in\n{}", source.text);
        }
    }

    #[test]
    fn an_error_is_the_wrong_ports_whose_body_holds_it() {
        let source = switched(SOURCE, &[change("6 +", "7 +", 5), change("self.n", "nothing", 6)]).expect("it is Rust");
        let error = |text: &str, level: &str| {
            let start = source.text.find(text).expect("the text is there");
            format!(
                "{{\"reason\":\"compiler-message\",\"message\":{{\"level\":\"{level}\",\"rendered\":\"at {text}\",\"spans\":[{{\"is_primary\":true,\
                 \"file_name\":\"src/a.rs\",\"byte_start\":{start},\"byte_end\":{},\"expansion\":null}}]}}}}\n",
                start + text.len()
            )
        };
        let find = |name: &str| (name == "src/a.rs").then_some(&source);
        assert_eq!(blamed(&error("nothing", "error"), find), Ok(vec![6]));
        assert_eq!(blamed(&error("crate::wrong_port::active()", "error"), find), Ok(vec![5, 6]));
        assert_eq!(blamed(&error("nothing", "warning"), find), Err(String::new()));
        assert_eq!(blamed(&error("i32 = 3", "error"), find), Err("at i32 = 3".to_string()));
        assert_eq!(
            blamed(&format!("{}{}", error("i32 = 3", "error"), error("nothing", "error")), find),
            Ok(vec![6]),
            "the others may follow from it"
        );
    }
}
