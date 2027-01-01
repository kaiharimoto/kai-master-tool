//! A long answer of the desk's in its pages: what stands in an envelope stands in one on every page, wherever the cut falls, and nothing is lost or
//! said twice. Kotlin cuts a page through an envelope.

use neue_core::ai::web::untrusted;
use neue_core::operator::operator_files::{PAGE, page};

/// `text` read to its end, as Claude reads it.
fn pages(text: &str) -> Vec<String> {
    let (mut out, mut offset) = (Vec::new(), 0);
    loop {
        let said = page(text, offset, "offset");
        let more = said.rsplit_once("call again with offset=").map(|(_, n)| n.trim_end_matches(".]").parse());
        out.push(said);
        let Some(next) = more else { return out };
        let next: i32 = next.expect("a number");
        assert!(next > offset, "it goes on");
        offset = next;
    }
}

/// What the app says itself, and what stands in the envelopes, each without its footers.
fn parted(pages: &[String]) -> (String, String) {
    let (mut own, mut theirs) = (String::new(), String::new());
    for said in pages {
        let body = said.rsplit_once("\n\n[Characters ").map_or(said.as_str(), |(body, _)| body);
        let mut rest = body;
        while let Some((before, after)) = rest.split_once("<untrusted source=\"a page\">\n") {
            let (inside, after) = after.split_once("\n</untrusted>").expect("an envelope ends on its page");
            own += before;
            theirs += inside;
            rest = after;
        }
        assert!(!rest.contains("untrusted"), "a tag cut in two: {}", &rest[rest.len().saturating_sub(300)..]);
        own += rest;
    }
    (own, theirs)
}

#[test]
fn an_envelope_ends_and_begins_again_where_a_page_does() {
    let outside = "said outside. ".repeat(3_000);
    let whole = untrusted::wrap("a page", &outside);
    for first in (PAGE - 380..PAGE - 280).chain([0, 1, 9_000]) {
        let text = format!("{}{whole}\nThe end.", "a".repeat(first));
        let all = pages(&text);
        assert!(all.len() > 2 && all.iter().all(|said| said.encode_utf16().count() <= PAGE), "{first}");
        let (own, theirs) = parted(&all);
        assert_eq!(own, format!("{}\nThe end.", "a".repeat(first)), "{first}");
        assert_eq!(theirs.replace('\n', ""), outside.trim_end_matches('\n'), "{first}");
    }
    // Its end over the cut.
    for last in 0..40 {
        let inside = "b".repeat(PAGE - 360 + last);
        let text = format!("{}{}", untrusted::wrap("a page", &inside), "c".repeat(PAGE));
        let (own, theirs) = parted(&pages(&text));
        assert_eq!((own, theirs), ("c".repeat(PAGE), inside), "{last}");
    }
}
