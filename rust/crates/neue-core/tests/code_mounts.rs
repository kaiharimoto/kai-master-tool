//! What stands in use of a deck's code on this device (`ai/code/code_mounts.rs`), over made-up files: a package counts where this
//! device let in that exact file, and a number it proved is stale once it does not.

use neue_core::ai::code::{code_mounts, code_package, code_tools};
use neue_core::ai::evidence::ledger::{self, Status};

/// The same with a letter of it changed.
const CHANGED: &str = r#"{"name":"odds","version":1,"kind":"instrument","summary":"y","main":"","tests":""}"#;
const PACKAGE: &str = r#"{"name":"odds","version":1,"kind":"instrument","summary":"x","main":"","tests":""}"#;

#[test]
fn a_package_counts_where_its_exact_file_was_let_in_and_its_numbers_with_it() {
    let short = code_mounts::short(PACKAGE);
    assert_eq!((short.len(), code_tools::hash(PACKAGE).starts_with(&short)), (12, true));
    let code = format!("odds@1#{short}");
    let judged = |hash: &str, ok: bool, words: &str| {
        format!(r#"{{"{hash}":{{"gates":[{{"name":"checked a second way","ok":{ok},"words":"{words}"}}]}}}}"#)
    };
    let admitted = |hash: &str, ok: bool| judged(hash, ok, "its number is held to the app's own");
    let proven = format!(
        r#"[{{"entry":"One in three.","proofs":[{{"tool":"code_run","input":"{{}}","excerpt":"33%","at":1,"code":"{code}"}}],"status":"CHECKED"}}]"#
    );
    let deck = |in_use: &'static str, package: &'static str, records: String| {
        let proven = proven.clone();
        move |path: &str| {
            let is = |of: String| path == of;
            Ok(match () {
                () if is(code_package::manifest("d")) => Some(format!(r#"{{"inUse":{in_use}}}"#)),
                () if is(code_package::version("d", "odds", 1)) => Some(package.to_string()),
                () if is(code_tools::admitted_path("d")) => Some(records.clone()),
                () if is(ledger::path("d")) => Some(proven.clone()),
                () => None,
            })
        }
    };
    let own = code_tools::hash(PACKAGE);
    let here = deck(r#"{"odds":1}"#, PACKAGE, admitted(&own, true));
    assert_eq!(code_mounts::mounted("d", &here), Ok(vec![code]));
    assert_eq!(code_mounts::restaled("d", &here), Ok(None), "it stands as it was");
    for (why, gone) in [
        ("out of use", deck("{}", PACKAGE, admitted(&own, true))),
        ("a letter of its file changed", deck(r#"{"odds":1}"#, CHANGED, admitted(&own, true))),
        ("refused here", deck(r#"{"odds":1}"#, PACKAGE, admitted(&own, false))),
        (
            "let in with no number checked",
            deck(r#"{"odds":1}"#, PACKAGE, judged(&own, true, "its answer is something else")),
        ),
        ("let in elsewhere", deck(r#"{"odds":1}"#, PACKAGE, "{}".to_string())),
    ] {
        assert!(code_mounts::mounted("d", &gone).is_ok_and(|all| all.is_empty()), "{why}");
        let next =
            code_mounts::restaled("d", &gone).expect("read").unwrap_or_else(|| panic!("{why}: nothing went stale"));
        assert_eq!(ledger::read(Some(&next))[0].status, Status::Stale, "{why}");
    }
    assert!(code_mounts::mounted("d", &|_| Ok(None)).is_ok_and(|all| all.is_empty()));
    assert_eq!(code_mounts::restaled("d", &|_| Ok(None)), Ok(None), "a deck with no ledger has none written");
    // Files that are there and do not read say nothing of what is in use: the numbers stand as they are.
    let half =
        |of: String| move |path: &str| here(path).map(|t| if path == of { t.map(|_| "{\"od".to_string()) } else { t });
    assert!(code_mounts::restaled("d", &half(code_package::manifest("d"))).is_err());
    let here = deck(r#"{"odds":1}"#, PACKAGE, admitted(&own, true));
    let shut = |path: &str| if path == code_package::version("d", "odds", 1) { Err("held".into()) } else { here(path) };
    assert_eq!(code_mounts::restaled("d", &shut), Err("held".to_string()));
    assert!(code_mounts::restaled("d", &deck(r#"{"odds":1}"#, PACKAGE, "{\"od".to_string())).is_err());
}
