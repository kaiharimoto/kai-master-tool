//! R6.7b's lanes of what is logic in reaching the web, in the shapes `ParityAiReach.kt` wrote Kotlin's answers:
//! `web-search` and `web-hops`.

use neue_core::ai::web::{redirect, search_results, url_guard};
use serde_json::{Value, json};

use crate::input::text;
use crate::world_desk::{int, or_null, words};

/// `web-search`.
pub fn web_search(input: &Value) -> Value {
    match text(input, "op") {
        "page" => {
            let page = text(input, "page");
            let limit = usize::try_from(int(text(input, "limit"))).expect("a few");
            let hits = search_results::duck_duck_go(page, limit);
            let mut out: Vec<String> = hits.into_iter().flat_map(|h| [h.title, h.url, h.snippet]).collect();
            out.push(search_results::blocked(page).to_string());
            json!(out)
        }
        "addresses" => words(input, "of")
            .iter()
            .flat_map(|a| [or_null(search_results::resolve(a)), search_results::percent_decode(a)])
            .collect(),
        op => panic!("no such question {op}"),
    }
}

/// `web-hops`.
pub fn web_hops(input: &Value) -> Value {
    let from = text(input, "from");
    let to = words(input, "to");
    let next: Vec<String> = to.iter().map(|t| redirect::next(from, t).unwrap_or_else(|| "none".to_string())).collect();
    let refused = next.iter().map(|n| or_null(url_guard::refusal(n)));
    json!(next.iter().cloned().chain(refused).collect::<Vec<_>>())
}
