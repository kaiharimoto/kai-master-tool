//! What Ai's tools ask of a model, against made-up models and a made-up server: which model helps, what a video needs, what is
//! said of a failure, and that an end is heard at once.

use std::ops::ControlFlow;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use neue_ai::helping::{Places, Reaching, VIDEO_KEY};
use neue_ai::traces::Traces;
use neue_core::ai::chat::{SESSION_JSON, ToolResult};
use neue_core::ai::helping::{Asker, Ending, Models, Watched};
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec};
use neue_core::json::Object;
use neue_core::kotlinx;
use neue_net::live::{Place, Stop};
use neue_profile::{DataRoot, Scratch};
use scripted::{Model, Round, Ticking, Tools, answer as says};
use server::{answer, server};

mod scripted;
mod server;

const KEY: &str = "made-up-key-for-videos";

struct Room {
    _folder: Scratch,
    traces: Arc<Traces>,
}

impl Room {
    fn new() -> Self {
        let folder = DataRoot::scratch().expect("a folder");
        let traces = Traces::new(folder.root().clone(), Arc::new(Ticking(Mutex::new(1000))));
        Self { _folder: folder, traces: Arc::new(traces) }
    }

    fn reaching(&self, rounds: Vec<Round>, gemini: &str, keys: &'static [(&'static str, &'static str)]) -> Reaching {
        let rounds = Mutex::new(Some(rounds));
        let at = gemini.to_string();
        Reaching {
            backend: Box::new(move |connection, stop: &Stop| {
                if connection.id == "gone" {
                    return Err("That connection is gone.".to_string());
                }
                let rounds = rounds.lock().expect("rounds").take().expect("one model").into();
                Ok(Box::new(Model { rounds, asked: Arc::default(), stop: stop.clone(), own_loop: false }))
            }),
            key: Box::new(move |name| keys.iter().find(|(n, _)| *n == name).map(|(_, key)| (*key).to_string())),
            secrets: Box::new(move || keys.iter().map(|(_, key)| (*key).to_string()).collect()),
            traces: Arc::clone(&self.traces),
            places: Places {
                gemini: gemini.to_string(),
                about: (Place::Model, Box::new(move |id| format!("{at}/about/{id}"))),
            },
            picked: Mutex::default(),
        }
    }
}

fn asker(connection: Option<&str>) -> Asker {
    let made = |id: &str| {
        let text = format!(r#"{{"id":"{id}","provider":"gemini","model":"scripted"}}"#);
        kotlinx::decode(&text, &SESSION_JSON).expect("a connection")
    };
    Asker {
        session: "made-up-talk".into(),
        connection: connection.map(made),
        prefs: kotlinx::decode(r#"{"connections":[{"id":"g-1","provider":"gemini","model":"m"}]}"#, &SESSION_JSON)
            .expect("settings"),
        name: "Ai".into(),
        soul: "Made up.".into(),
        tools: ["card_info", "edit_deck"].map(|n| ToolSpec::new(n, "", Object::default(), ToolGroup::App)).to_vec(),
        deck: None,
    }
}

/// A model that says nothing until it is stopped.
fn hangs() -> Round {
    Box::new(|_, stop, _| {
        assert!(stop.wait(Duration::from_mins(1)), "nobody stopped it");
        ControlFlow::Break(())
    })
}

fn no_tools() -> Tools {
    Tools(Box::new(|call| Ok(ToolResult::new(&call.id, &call.name, "nothing"))))
}

#[test]
fn a_helper_is_of_the_conversation_s_connection_and_says_why_there_is_none() {
    let room = Room::new();
    let ending = Ending::default();
    let reaching = room.reaching(vec![says("Read.")], "", &[]);
    let said = reaching.delegate(&asker(Some("c-1")), ("Read it", 4), &mut no_tools(), &ending);
    assert_eq!(said, Some(Ok("Read.".to_string())));
    let none = reaching.delegate(&asker(None), ("Read it", 4), &mut no_tools(), &ending);
    assert_eq!(none, Some(Err("No connection is set up.".to_string())));
    let gone = reaching.consult(&asker(Some("gone")), ("Which?", &[]), &mut 0, &mut no_tools(), &ending);
    assert_eq!(gone, Some(Err("That connection is gone.".to_string())));
}

#[test]
fn an_end_is_heard_by_a_model_that_says_nothing() {
    let room = Room::new();
    let ending = Ending::default();
    let reaching = room.reaching(vec![hangs()], "", &[]);
    let (ends, began) = (ending.clone(), Instant::now());
    let ended = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        ends.end();
    });
    assert_eq!(reaching.delegate(&asker(Some("c-1")), ("Read it", 4), &mut no_tools(), &ending), None);
    assert!(began.elapsed() < Duration::from_secs(5), "{:?}", began.elapsed());
    ended.join().expect("ended");
    // What is over already begins nothing.
    let reaching = room.reaching(vec![hangs()], "", &[]);
    assert_eq!(reaching.delegate(&asker(Some("c-1")), ("Read it", 4), &mut no_tools(), &ending), None);
}

#[test]
fn a_video_is_watched_with_the_key_for_videos_else_a_gemini_connection_s() {
    let models = r#"{"models":[{"name":"models/gemini-2.5-pro","supportedGenerationMethods":["generateContent"]}]}"#;
    let watched =
        r#"{"candidates":[{"content":{"parts":[{"text":"A made-up lantern deck."}]},"finishReason":"STOP"}]}"#;
    let title = r#"{"title":"Lanterns","author_name":"A made-up channel"}"#;
    let (at, heard) = server(vec![
        answer("200 OK", title),
        answer("200 OK", models),
        answer("200 OK", watched),
        answer("200 OK", watched),
    ]);
    let room = Room::new();
    let reaching = room.reaching(Vec::new(), &at, &[("connection:g-1", "made-up-connection-key"), (VIDEO_KEY, KEY)]);
    let ending = Ending::default();
    let Some(Watched::Seen { model, about, text }) = reaching.watch(&asker(None), "abc", Some("the lines"), &ending)
    else {
        panic!("it was not watched")
    };
    assert_eq!(text, "A made-up lantern deck.");
    assert_eq!(about, Some(("Lanterns".to_string(), Some("A made-up channel".to_string()))));
    let asked: Vec<String> = heard.try_iter().collect();
    assert!(asked[0].starts_with("GET /about/abc ") && !asked[0].contains(KEY), "a page of a title is told no key");
    assert!(asked[1].starts_with("GET /models?pageSize=200 ") && asked[1].contains(KEY), "{asked:#?}");
    assert!(asked[2].starts_with(&format!("POST /models/{model}:generateContent ")) && asked[2].contains("the lines"));
    assert!(!asked[2].contains("made-up-connection-key"), "the person's own for videos goes first");
}

#[test]
fn a_video_with_no_key_asks_nobody_and_a_failure_holds_none() {
    let room = Room::new();
    let ending = Ending::default();
    let blank = room.reaching(Vec::new(), "http://127.0.0.1:9", &[(VIDEO_KEY, " ")]);
    assert_eq!(blank.watch(&asker(None), "abc", None, &ending), Some(Watched::NeedsKey));
    let refused = format!(r#"{{"error":{{"code":400,"message":"API key {KEY} not valid"}}}}"#);
    let (at, _heard) =
        server(vec![answer("500 Oh", "{}"), answer("400 Bad Request", &refused), answer("400 Bad Request", &refused)]);
    let reaching = room.reaching(Vec::new(), &at, &[("connection:g-1", KEY)]);
    let Some(Watched::Failed(why)) = reaching.watch(&asker(None), "abc", None, &ending) else {
        panic!("it was refused")
    };
    assert!(!why.contains(KEY) && !why.is_empty(), "{why}");
}
