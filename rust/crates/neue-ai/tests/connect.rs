//! What a connection is made into (`newBackend`): where its key goes, and what is said where something is wanting. The one server here is
//! this test's own, on this device; every key is made up.

use std::ops::ControlFlow;
use std::path::Path;
use std::sync::Arc;

use neue_ai::cli_backend::Reaches;
use neue_ai::connect::{Keys, With, backend, runs_as_cli, secret_key};
use neue_ai::offers;
use neue_core::ai::agent_loop::TurnRequest;
use neue_core::ai::chat::ChatTurn;
use neue_core::ai::providers::providers::{ALL, Wire, by_id};
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;
use server::answer;

mod server;

const KEY: &str = "made-up-key";

struct Kept(Option<&'static str>);

impl Keys for Kept {
    fn get(&self, name: &str) -> Option<String> {
        self.0.filter(|_| name == secret_key("mine")).map(str::to_string)
    }

    fn all(&self) -> Vec<String> {
        self.0.iter().map(ToString::to_string).collect()
    }
}

fn connection(provider: &str, base: Option<&str>, program: Option<&str>) -> AiConnection {
    AiConnection {
        id: "mine".into(),
        provider: provider.into(),
        base_url: base.map(str::to_string),
        program: program.map(str::to_string),
        ..nothing_said()
    }
}

/// One as the app stores it, with nothing said.
fn nothing_said() -> AiConnection {
    neue_core::sync::sync::decode(r#"{"id":"","provider":""}"#).expect("a connection")
}

fn with(key: Option<&'static str>, reaches: bool, sends_effort: bool) -> With<'static> {
    With {
        keys: Arc::new(Kept(key)),
        folders: (Path::new("/made-up/work"), Path::new("/made-up/ai")),
        reaches: reaches.then(|| Reaches { url: "http://127.0.0.1:1/mcp".into(), token: "made-up-token".into() }),
        stop: Stop::new(),
        now: || 7,
        sends_effort,
    }
}

fn why(connection: &AiConnection, with: With<'_>) -> Option<String> {
    backend(connection, with).err()
}

/// A key is never handed to an address that anybody on the way can read, whoever wrote it there.
#[test]
fn what_a_connection_lacks_is_said_and_no_key_goes_out_in_the_clear() {
    let keyed = || with(Some(KEY), true, false);
    assert_eq!(why(&connection("nobody", None, None), keyed()).as_deref(), Some("Unknown provider nobody"));
    let anthropic = by_id(Some("anthropic")).expect("a provider");
    let said = why(&connection("anthropic", None, None), with(None, true, false));
    assert_eq!(said, Some(format!("No key saved for {}.", anthropic.label)));
    // One whose address is the person's to say.
    let own = "custom";
    for base in [None, Some(""), Some("  ")] {
        assert!(why(&connection(own, base, None), keyed()).is_some_and(|said| !said.contains(KEY)), "{base:?}");
    }
    for base in ["http://llm.example.com/v1", "http://8.8.8.8/v1"] {
        let said = why(&connection(own, Some(base), None), keyed()).expect("refused");
        assert!(said.ends_with("is not encrypted; use https, or a server on this machine or network."), "{said}");
        assert!(!said.contains(KEY));
    }
    for base in ["https://llm.example.com/v1", "http://192.168.1.20:1234/v1", "http://localhost:11434/v1"] {
        assert_eq!(why(&connection(own, Some(base), None), keyed()), None, "{base}");
    }
}

#[test]
fn a_plans_app_is_told_from_a_provider_and_says_what_it_lacks() {
    for provider in ALL {
        let one = connection(provider.id, Some("https://llm.example.com/v1"), None);
        let cli = matches!(provider.wire, Wire::ClaudeCli | Wire::CodexCli);
        assert_eq!(runs_as_cli(&one), cli, "{}", provider.id);
        if cli {
            let lost = format!("Set up {} again: the app lost where it is installed.", provider.label);
            assert_eq!(why(&one, with(None, true, false)), Some(lost));
            let there = connection(provider.id, None, Some("/made-up/app"));
            let shut = format!("The app could not open its tools to {}.", provider.label);
            assert_eq!(why(&there, with(None, false, false)), Some(shut));
            assert_eq!(why(&there, with(None, true, false)), None);
        }
    }
    assert!(ALL.iter().any(|p| p.wire == Wire::ClaudeCli) && ALL.iter().any(|p| p.wire == Wire::CodexCli));
    assert!(!runs_as_cli(&connection("nobody", None, None)));
}

const HELLO: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"Your key is made-up-key\"}}]}\n\ndata: {\"choices\":[{\"finish_reason\":\"stop\",\"delta\":{}}]}\n\ndata: [DONE]\n\n";

#[test]
fn its_own_key_and_headers_go_with_what_is_asked_and_an_effort_only_where_it_is_wanted() {
    let router = by_id(Some("openrouter")).expect("a provider");
    for (sends, sent) in [(false, router.sends_effort), (true, true)] {
        let (at, asked) = server::server(vec![answer("200 OK", HELLO)]);
        let made = backend(&connection(router.id, Some(&format!("{at}/v1")), None), with(Some(KEY), false, sends));
        let mut request = TurnRequest::new("sys", vec![ChatTurn::user("hi", None, 0, Vec::new())], Vec::new());
        (request.model, request.effort) = ("m".into(), "high".into());
        let _ = made.expect("made").turn(&request, None, &mut |_| ControlFlow::Continue(()));
        let asked = asked.recv().expect("asked");
        let low = asked.to_ascii_lowercase();
        assert!(low.contains("authorization: bearer made-up-key\r\n"), "{asked}");
        for (name, value) in router.headers {
            assert!(low.contains(&format!("{name}: {value}\r\n").to_ascii_lowercase()), "{name}: {asked}");
        }
        assert_eq!(asked.contains("high"), sent, "{asked}");
    }
    assert!(!router.headers.is_empty());
}

/// The one question a new connection is tried with: does the model call the tool it is told to?
#[test]
fn a_model_is_said_to_call_tools_only_where_it_calls_the_one_it_was_asked_to() {
    let router = by_id(Some("openrouter")).expect("a provider");
    let calls = |name: &str| {
        format!(
            "data: {{\"choices\":[{{\"delta\":{{\"tool_calls\":[{{\"index\":0,\"id\":\"c\",\"function\":{{\"name\":\"{name}\",\"arguments\":\"{{}}\"}}}}]}}}}]}}\n\ndata: {{\"choices\":[{{\"finish_reason\":\"tool_calls\",\"delta\":{{}}}}]}}\n\ndata: [DONE]\n\n"
        )
    };
    for (status, body, can) in [
        ("200 OK", calls("ping"), Ok(true)),
        ("200 OK", calls("another"), Ok(false)),
        ("200 OK", HELLO.to_string(), Ok(false)),
        // One that did not answer is not said to have answered without the tool (B1822).
        ("400 Bad Request", "{}".to_string(), Err(400)),
        ("404 Not Found", "{\"error\":{\"message\":\"No models loaded.\"}}".to_string(), Err(404)),
        ("503 Service Unavailable", String::new(), Err(503)),
    ] {
        let (at, asked) = server::server(vec![answer(status, &body)]);
        let said = offers::calls_tools(router, KEY, &format!("{at}/v1"), "a-model");
        assert_eq!(said.as_ref().map_err(|none| none.status.expect("its status")).copied(), can, "{status} {said:?}");
        let asked = asked.recv().expect("asked");
        assert!(asked.contains("\"a-model\"") && asked.contains("\"ping\""), "{asked}");
    }
}

/// `OpenRouter` gives its list of models to anybody: a wrong key was called accepted, and refused at the first question (B1837).
#[test]
fn a_service_whose_list_is_open_is_asked_for_the_key_itself() {
    let router = by_id(Some("openrouter")).expect("a provider");
    let list = || answer("200 OK", "{\"data\":[{\"id\":\"a-model\"}]}");
    let (at, asked) =
        server::server(vec![answer("401 Unauthorized", "{\"error\":{\"message\":\"User not found.\"}}"), list()]);
    let wrong = offers::models(router, KEY, Some(&format!("{at}/v1"))).expect_err("no key of its own");
    assert_eq!(wrong.status, Some(401));
    assert!(wrong.message.contains("User not found.") && !wrong.message.contains(KEY), "{wrong:?}");
    assert!(asked.recv().expect("asked").starts_with("GET /v1/key "));
    // A right one goes on to the list; and where that page is away, the list decides as it did.
    for page in ["200 OK", "503 Service Unavailable"] {
        let (at, _asked) = server::server(vec![answer(page, "{}"), list()]);
        let models = offers::models(router, KEY, Some(&format!("{at}/v1")));
        assert_eq!(models.as_deref().ok(), Some(&["a-model".to_string()][..]), "{page}: {models:?}");
    }
}
