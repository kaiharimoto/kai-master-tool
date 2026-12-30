//! R6.7b's lanes of what is logic in reaching the web, in the shapes `ParityAiReach.kt` wrote Kotlin's answers:
//! `web-search`, `web-text` and `web-hops`; of how hard Ai plays at the table, `ai-strength`; and of an answer checked,
//! `fact-check`.

use neue_core::ai::chat::{ChatTurn, Part, Role};
use neue_core::ai::check::fact_check::{self, Check, Claim};
use neue_core::ai::web::{html_text, redirect, search_results, url_guard};
use neue_core::duel::ai::strength;
use serde_json::{Value, json};

use crate::input::text;
use crate::world_desk::{int, or_null, words};

/// `ai-strength`.
pub fn ai_strength(input: &Value) -> Value {
    let how = text(input, "strength");
    let mut out: Vec<String> = words(input, "offered")
        .iter()
        .map(|offered| {
            let offered: Vec<&str> = if offered.is_empty() { Vec::new() } else { offered.split(',').collect() };
            strength::effort(how, &offered, "fallback").to_string()
        })
        .collect();
    out.extend([0, 1, 24].map(|base| strength::steps(how, base).to_string()));
    json!(out)
}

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

/// `web-text`.
pub fn web_text(input: &Value) -> Value {
    let most = usize::try_from(int(text(input, "most"))).expect("so many");
    let of = words(input, "of");
    match text(input, "op") {
        "pages" => of.iter().flat_map(|p| [html_text::text(p, most), or_null(html_text::title(p))]).collect(),
        "cut" => of.iter().map(|t| html_text::truncate(t, most)).collect(),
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

fn claim_words(claims: &[Claim]) -> impl Iterator<Item = String> {
    claims.iter().flat_map(|c| {
        let verdict = format!("{:?}", c.verdict).to_uppercase();
        let (correction, source) = (c.correction.clone(), c.source.clone());
        [c.claim.clone(), verdict, correction, source, c.kind.clone(), c.checked.to_string()]
    })
}

/// `fact-check`.
pub fn fact_check(input: &Value) -> Value {
    if text(input, "op") == "words" {
        let told = [fact_check::CHECKER, fact_check::DUEL_CHECKER];
        let mut out: Vec<String> =
            told.iter().map(|t| neue_parity::sha256_hex(t.as_bytes())[..16].to_string()).collect();
        out.extend(told.iter().map(|t| neue_core::kotlin::length(t).to_string()));
        out.extend([fact_check::UNCHECKED.to_string(), fact_check::UNCHECKED_MAX.to_string()]);
        out.extend([fact_check::LOOK.join(","), fact_check::DUEL_LOOK.join(",")]);
        return json!(out);
    }
    let (reply, said) = (text(input, "reply"), text(input, "said"));
    let given = |key: &str| -> Vec<String> { words(input, key).iter().map(ToString::to_string).collect() };
    let cards = given("cards");
    let cards: Vec<(String, String)> = cards.chunks_exact(2).map(|c| (c[0].clone(), c[1].clone())).collect();
    let texts: Vec<String> = cards.iter().map(|(_, t)| t.clone()).collect();
    let claims = fact_check::parse(said);
    let first = claims.clone();
    let stand = fact_check::ground(claims.clone(), &given("looked"), &texts, &given("calculated"));
    let mut some = stand.clone();
    some.iter_mut().skip(2).step_by(3).for_each(|c| c.checked = false);
    let left = fact_check::unfinished(reply, some.clone());
    let mut out =
        vec![fact_check::worth_checking(reply).to_string(), fact_check::worth_checking_coach(reply).to_string()];
    out.push(fact_check::brief(reply, &cards));
    for all in [&claims, &stand, &left, &fact_check::unreadable(said)] {
        out.extend(claim_words(all));
    }
    let unreached = left.iter().filter(|c| !c.checked).cloned().collect();
    let opinions = stand.iter().filter(|c| c.opinion()).cloned().collect();
    for (claims, complete) in
        [(claims, true), (stand, true), (left, false), (some, false), (unreached, false), (opinions, true)]
    {
        let check = Check { turn: 1, claims, complete };
        out.push(fact_check::summary(&check, fact_check::AGAINST_TEXT));
        out.push(fact_check::summary(&check, fact_check::AGAINST_TABLE));
        out.extend([false, true].map(|table| fact_check::correction(&check, table)));
    }
    let person = |words: &str| ChatTurn::new(Role::User, vec![Part::of_text(words)], 0);
    let ai = |words: &str| ChatTurn::assistant(words, 0);
    let cue = ChatTurn { by: "app:cue".into(), ..person("Go on.") };
    let turns = [person("Why?"), ai(reply), cue, ai("Yes."), ai(reply), person("And?"), ai(reply)];
    let kept = [Check { turn: 1, claims: first, complete: true }];
    let told = |all: Vec<Check>| {
        let one =
            |c: &Check| format!("{} {} {}", c.turn, c.not_run(), fact_check::summary(c, fact_check::AGAINST_TEXT));
        all.iter().map(one).collect::<Vec<_>>().join(" ")
    };
    for table in [false, true] {
        out.extend([false, true].map(|running| told(fact_check::not_run(&turns, &kept, running, table))));
        out.push(told(fact_check::not_run(&turns, &[], false, table)));
    }
    json!(out)
}
