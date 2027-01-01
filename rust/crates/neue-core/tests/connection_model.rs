//! Which model a connection asks is all that Claude at the desk may change of one (IMPROVEMENTS 2): read off a patch, the rest of it left as it came.
//! What the desk then does with it is in `neue-operator/tests/operate.rs`. All made up.

use neue_core::json::{self, Element, Object};
use neue_core::kotlinx;
use neue_core::operator::connection_model;
use neue_core::operator::operator_reach::JSON;
use neue_core::stored::generated::AiConnection;

fn patch(text: &str) -> Object {
    json::parse_strict(text).expect("a patch").as_object().expect("an object").clone()
}

fn text(of: Object) -> String {
    json::to_text(&Element::Object(of))
}

#[test]
fn the_models_are_taken_out_of_a_patch_and_the_rest_of_it_stays() {
    let taken = |of: &str| connection_model::models(&patch(of)).map(|(rest, asked)| (text(rest), asked));
    let one = vec![("c.1".to_string(), "new-2".to_string())];
    let of = r#"{"theme":"INK","ai":{"effort":"high","connections":{"c.1":{"model":"new-2"}}}}"#;
    assert_eq!(taken(of), Ok((r#"{"theme":"INK","ai":{"effort":"high"}}"#.to_string(), one.clone())));
    assert_eq!(taken(r#"{"ai":{"connections":{"c.1":{"model":"new-2"}}}}"#), Ok(("{}".to_string(), one)));
    // A list in their place stays, to be refused with the rest as it always was.
    for as_it_was in
        [r#"{"ai":{"connections":[]}}"#, r#"{"ai":{"connections":null}}"#, r#"{"ai":null}"#, r#"{"theme":"INK"}"#]
    {
        assert_eq!(taken(as_it_was), Ok((as_it_was.to_string(), Vec::new())));
    }
    assert_eq!(
        taken(r#"{"ai":{"connections":{"c.1":{"model":"new-2","baseUrl":"x"}}}}"#),
        Err(connection_model::CONNECTIONS.to_string())
    );
    assert_eq!(connection_model::model_path("c.1"), "ai.connections.c.1.model");
}

#[test]
fn a_model_is_one_word_that_is_no_flag_and_no_way_up() {
    let good = ["m", "maker/new-2.5", "new-2[1m]", "new:7b", "a@20260101", &"x".repeat(120)];
    let bad = [
        "",
        " ",
        "-m",
        "--flag",
        ".hidden",
        "/abs",
        "a b",
        "a\\nb",
        "a..b",
        "a?b",
        "a#b",
        "a%2fb",
        "a&b",
        "m\u{e9}",
        &"x".repeat(121),
    ];
    let asks = |model: &str| {
        connection_model::models(&patch(&format!(r#"{{"ai":{{"connections":{{"c":{{"model":"{model}"}}}}}}}}"#)))
    };
    for model in good {
        assert!(asks(model).is_ok(), "{model}");
    }
    for model in bad {
        assert!(asks(model).is_err(), "{model}");
    }
}

/// The settings let no two connections have one id; from a file that has them all the same, neither is taken for the one meant.
#[test]
fn the_model_of_one_of_two_called_alike_is_nobodys() {
    let one = |id: &str| -> AiConnection {
        let text = format!(r#"{{"id":"{id}","provider":"made-up","model":"m"}}"#);
        kotlinx::decode(&text, &JSON).expect("a connection")
    };
    let all = ["a", "b", "b"].map(one);
    assert_eq!(["a", "b", "c"].map(|id| connection_model::model_of(&all, id)), [Some("m"), None, None]);
}

/// Such a model reads outside whatever the web tier says: it would open what the person may have shut.
#[test]
fn a_model_that_reads_the_web_by_itself_is_only_put_where_there_is_one() {
    let web = ["maker/new-2:online", "Sonar-pro", "new-2-search", "perplexity/new", "new-deep-research", "compound"];
    for model in web {
        for was in ["old-1", ""] {
            let why = connection_model::may_ask("Made-up", was, model).expect_err(model);
            assert!(why.contains(model) && why.contains("Made-up") && why.contains("reads the web by itself"), "{why}");
        }
        assert_eq!(connection_model::may_ask("Made-up", "old-1:online", model), Ok(()));
        assert_eq!(connection_model::may_ask("Made-up", model, "new-2"), Ok(()), "the other way is always open");
    }
    assert_eq!(connection_model::may_ask("Made-up", "old-1", "new-2"), Ok(()));
}
