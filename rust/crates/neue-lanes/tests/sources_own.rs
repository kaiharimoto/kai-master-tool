//! What the tests that read the sources take for shipped (`rust/shipped.rs`, B1584).

use std::fs;
use std::path::{Path, PathBuf};

#[path = "../../../shipped.rs"]
mod shipped;

use shipped::{modules_of_tests, own, piece};

#[test]
fn a_tests_item_goes_and_what_stands_after_it_stays() {
    for gone in [
        "#[cfg(test)]\nmod tests;",
        "#[cfg(test)]\nmod tests {\n    fn t() { let s = \"}\"; let c = '}'; } // }\n}",
        "#[cfg(all(test, unix))]\nmod tests { /* } */ fn t() { let r = r#\"\"}\"#; } }",
        "#[cfg(test)]\n#[path = \"a]b.rs\"]\n// Why ; it is\npub(crate) mod soak;",
        "#[cfg(test)]\nuse a::{b, c};",
        "#[cfg(test)]\nconst OF: [u8; 2] = { [1, 2] };",
        "#[cfg(test)]\npub(crate) const fn f<'a>(x: &'a [u8; 2]) -> char { '\\'' }",
        "#[cfg(test)]\nstatic S: &str = \";\";",
        "#[cfg(test)]\nimpl<T> A<T> where T: B { fn f(&self) {} }",
        "#[cfg(test)]\nstruct Two(u8, u8);",
    ] {
        let text = format!("fn before() {{}}\n{gone}\nfn after() {{}}\n");
        let left = own(&text);
        assert_eq!(left.split_whitespace().collect::<Vec<_>>().join(" "), "fn before() {} fn after() {}", "{gone}");
        assert_eq!(left.lines().count(), text.lines().count(), "its lines keep their numbers: {gone}");
    }
}

#[test]
fn a_tests_field_branch_and_statement_go_alone() {
    let squeezed = |text: &str| own(text).split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(squeezed("struct A { #[cfg(test)] pub a: Vec<(u8, u8)>, b: u8 }"), "struct A { b: u8 }");
    assert_eq!(squeezed("struct A { b: u8, #[cfg(test)] a: u8 }"), "struct A { b: u8, }");
    assert_eq!(squeezed("fn f() { #[cfg(test)] told(1, 2); kept(); }"), "fn f() { kept(); }");
    assert_eq!(squeezed("fn f() { #[cfg(test)] { told(); } kept(); }"), "fn f() { kept(); }");
    assert_eq!(squeezed("fn f() { #[cfg(test)] let a = if b { 1 } else { 2 }; kept(); }"), "fn f() { kept(); }");
}

#[test]
fn what_only_speaks_of_tests_is_left() {
    for text in [
        "let s = \"#[cfg(test)]\\nmod tests;\"; kept();",
        "// #[cfg(test)]\nfn kept() {}",
        "#[cfg(not(test))]\nfn kept() {}",
        "#[cfg(any(test, unix))]\nfn kept() {}",
        "fn kept<'a>(a: &'a str) -> char { 'a' }",
    ] {
        assert_eq!(own(text), text);
    }
    assert_eq!(modules_of_tests("#[cfg(test)]\nmod one;\nmod two;\n#[cfg(test)]\nmod three {}\n"), ["one"]);
}

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder").map(|e| e.expect("an entry").path()) {
        if entry.is_dir() {
            sources(&entry, out);
        } else if entry.extension().is_some_and(|e| e == "rs") {
            out.push(entry);
        }
    }
}

/// Over every source there is: nothing of a test's is left, and what is left still closes every bracket it opens, so that no item was cut short
/// and none took what stands after it along.
#[test]
fn every_source_is_whole_without_its_tests() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for of in fs::read_dir(crates).expect("the crates").map(|e| e.expect("one").path().join("src")) {
        if of.is_dir() {
            sources(&of, &mut files);
        }
    }
    assert!(files.len() > 900, "{} files", files.len());
    let mut after = 0;
    for file in files {
        let text = fs::read_to_string(&file).expect("a source");
        let left = own(&text);
        assert_eq!(left.lines().count(), text.lines().count(), "{}", file.display());
        assert_eq!(own(&left), left, "{}", file.display());
        let mut deep = Vec::new();
        let mut at = 0;
        while at < left.len() {
            let long = piece(&left[at..]);
            match &left[at..at + long] {
                "(" => deep.push(")"),
                "[" => deep.push("]"),
                "{" => deep.push("}"),
                closes @ (")" | "]" | "}") => assert_eq!(deep.pop(), Some(closes), "{} at {at}", file.display()),
                _ => {}
            }
            at += long;
        }
        assert!(deep.is_empty(), "{}: {deep:?} is not closed", file.display());
        let first = text.lines().position(|line| line == "#[cfg(test)]").unwrap_or(usize::MAX);
        after += usize::from(left.lines().skip(first).any(|line| !line.is_empty()));
    }
    assert!(after > 9, "{after} files hold something of their own after the first of a test's");
}
