//! `site-publish`, in the shapes `ParitySite.kt` wrote Kotlin's answers.

use neue_core::ai::report::book::{book_notes, guide_book};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::site::site_head;
use neue_core::site::site_publish::{self as site, SiteState};
use serde_json::{Value, json};

use crate::learn::{asked, digested, field, int_of, list, long_of, maybe, text, text_map, texts, texts_of};

fn blank() -> SiteState {
    site::read(None)
}

fn written(state: &SiteState) -> Value {
    json!(site::write(state).expect("a state is written"))
}

/// `site-publish`.
pub fn site_publish(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "tags" => json!(site_head::tags(text(input, "title"), text(input, "description"), text(input, "address"))),
        "into" => json!(site_head::into(text(input, "page"), "The Fox deck", "Foxes", "https://guide.test")),
        "description" => {
            let of = list(input, "of").iter().map(texts_of);
            json!(of.map(|p| site_head::description(&p[0], &p[1])).collect::<Vec<_>>())
        }
        "repo" => {
            let of = |t: &String| {
                let repo = site::repo_of(t);
                json!([repo, site::repo_problem(repo), site::repo_problem(t)])
            };
            json!(texts(input, "of").iter().map(of).collect::<Vec<_>>())
        }
        "branch" => json!(texts(input, "of").iter().map(|b| site::branch_problem(b)).collect::<Vec<_>>()),
        "address" => {
            json!(list(input, "of").iter().map(|n| site::address_from(n.as_str())).collect::<Vec<_>>())
        }
        "asked" => {
            let mut state = blank();
            state.repo = "a/b".to_string();
            let repository = site::shown_at(&state);
            state.address = " ".to_string();
            let nowhere = site::shown_at(&state);
            state.address = "https://guide.test".to_string();
            // Held by its digest: a fixture may not name the app as GitHub is told it.
            let headers = site::headers("tok").map(|(k, v)| format!("{k}: {v}")).join("\n");
            json!([
                repository,
                nowhere,
                site::shown_at(&state),
                site::contents_url("a/b", "index.html", None),
                site::contents_url("a/b", "CNAME", Some("main")),
                digested(&headers),
                site::STATE,
                site::TOKEN,
                site::PAGE,
                site::API,
                site::TOKEN_PAGE,
                site::TAKE_DOWN,
                site::files(),
                site_head::ASSETS,
                site_head::PICTURE,
                site_head::MARK,
                site::PLACEHOLDER,
            ])
        }
        "answer" => {
            let body = text(input, "body");
            let mut state = blank();
            state.repo = "someone/guide".to_string();
            let failure = |c: &Value| site::failure(int_of(c), body, &state);
            let failures: Vec<String> = list(input, "codes").iter().map(failure).collect();
            json!([site::sha_in(body), site::text_in(body), failures])
        }
        "put" => {
            let page = text(input, "page").as_bytes();
            json!(site::put_body(text(input, "message"), page, "main", maybe(input, "sha")))
        }
        "message" => json!(texts(input, "of").iter().map(|t| site::message(t)).collect::<Vec<_>>()),
        "foreign" => {
            let names = texts(input, "names");
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let (there, ours) = (text_map(field(input, "there")), text_map(field(input, "ours")));
            let foreign = site::foreign(&names, &there, &site::read(Some(text(input, "state"))), &ours);
            json!([foreign, site::replacing(&foreign)])
        }
        "behind" => {
            let behind = |state: &String| {
                let state = site::read(Some(state));
                list(input, "times").iter().map(|t| site::behind(&state, long_of(t))).collect::<Vec<_>>()
            };
            json!(texts(input, "states").iter().map(behind).collect::<Vec<_>>())
        }
        // Rust's own: a deck's list beside the one the page went up with, where 9 is another art of 1.
        "listed" => {
            let canonical = |id: CardId| if id == CardId(9) { CardId(1) } else { id };
            let of = |list: &Value| {
                let section = |at: usize| {
                    list[at].as_array().map_or_else(Vec::new, |ids| ids.iter().map(|id| CardId(int_of(id))).collect())
                };
                let deck = Deck { main: section(0), extra: section(1), side: section(2) };
                let state = site::read(Some(text(input, "state")));
                json!([site::listed(&deck), site::deck_changed(&state, &deck, &canonical)])
            };
            json!(list(input, "lists").iter().map(of).collect::<Vec<_>>())
        }
        "older" => {
            let book = guide_book::read(Some(text(input, "book"))).expect("a book");
            json!(list(input, "of").iter().map(|ids| site::on_an_older_list(&book, &texts_of(ids))).collect::<Vec<_>>())
        }
        "book" => {
            let book = guide_book::read(Some(text(input, "book"))).expect("Kotlin's own book");
            json!(guide_book::write(&site::book_for(&book)).expect("a book is written"))
        }
        "notes" => {
            let notes = site::notes();
            json!([notes == book_notes::read(None), book_notes::write(&notes).expect("notes are written")])
        }
        "state" => written(&site::read(maybe(input, "text"))),
        other => panic!("no such question: {other}"),
    })
}
