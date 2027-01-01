//! Each way a model of one's own does not answer is told from the others, and says what to do about it (B1823).

use neue_core::ai::providers::providers::{self, Provider};
use neue_core::ai::wire::own_server::{self, OwnServer, Trouble};
use neue_core::ai::wire::unreachable::NoList;

const HOME: &str = "http://192.168.1.20:11434/v1";

fn of(id: &str) -> &'static Provider {
    providers::by_id(Some(id)).expect("one")
}

#[test]
fn each_failure_is_told_from_the_others() {
    let gone = "HTTP 404: model \"qwen3:8b\" not found, try pulling it first";
    for (said, trouble) in [
        ("Connection refused", Some(Trouble::Refused)),
        ("192.168.1.20 timed out", Some(Trouble::Silent)),
        ("No route to host", Some(Trouble::NoRoute)),
        ("A socket operation was attempted to an unreachable host.", Some(Trouble::NoRoute)),
        ("HTTP 404: No models loaded. Please load a model in the developer page.", Some(Trouble::NoneLoaded)),
        (gone, Some(Trouble::Gone)),
        ("HTTP 500: the runner stopped", Some(Trouble::Said("the runner stopped".into()))),
        ("HTTP 500", Some(Trouble::Said(String::new()))),
        ("Stopped.", None),
    ] {
        assert_eq!(own_server::trouble(said), trouble, "{said}");
    }
    let none = |status, message: &str, kind: Option<&str>| NoList {
        status,
        message: message.into(),
        kind: kind.map(String::from),
    };
    assert_eq!(own_server::of_no_list(&none(Some(404), gone, None)), Some(Trouble::Gone));
    assert_eq!(own_server::of_no_list(&none(Some(500), "it broke", None)), Some(Trouble::Said("it broke".into())));
    assert_eq!(own_server::of_no_list(&none(None, "late", Some("SocketTimeoutException"))), Some(Trouble::Silent));
}

#[test]
fn each_says_what_to_do_and_none_says_a_code() {
    let ollama = OwnServer { provider: of("ollama"), url: HOME, message: true, known: false, again: "press Find it" };
    let words = |trouble: Trouble| own_server::words(&trouble, &ollama, "maker/qwen3-8b");
    assert!(words(Trouble::Refused).starts_with("That computer is there, but Ollama is not open to other devices yet"));
    assert!(words(Trouble::Refused).contains("the message's steps once more"));
    assert!(words(Trouble::NoRoute).starts_with("Nothing answers at 192.168.1.20. Is the computer awake"));
    assert!(words(Trouble::Silent).contains("firewall") && words(Trouble::Silent).contains("allow Ollama"));
    let loaded = words(Trouble::NoneLoaded);
    assert_eq!(loaded, "Ollama has no model loaded. Load qwen3-8b on that computer, then press Find it.");
    assert!(words(Trouble::Said("the runner stopped".into())).ends_with("error: the runner stopped"));
    assert!(!words(Trouble::Said(String::new())).contains(':'));
    // At the computer itself there is no message to send and no Wi-Fi between.
    let here = OwnServer { url: "http://localhost:11434/v1", message: false, ..ollama };
    let said = own_server::words(&Trouble::Refused, &here, "");
    assert_eq!(said, "Ollama does not answer on this computer. Open it, then press Find it.");
    let custom = of("custom");
    assert_eq!((own_server::called(custom), own_server::named(custom)), ("the server", "The server"));
    // No message is made for a server the app does not know.
    let theirs = OwnServer { provider: custom, ..ollama };
    assert!(!own_server::words(&Trouble::Refused, &theirs, "").contains("message"));
}

#[test]
fn the_chat_says_it_of_a_model_of_ones_own_alone() {
    let said = |provider, message| own_server::said(message, provider, Some(HOME), "qwen3:8b");
    let gone = said("ollama", "HTTP 404: model \"qwen3:8b\" not found, try pulling it first");
    let words = "Ollama does not have qwen3:8b any more. Get it again on that computer, then Ask again.";
    assert_eq!(gone.as_deref(), Some(words));
    assert_eq!(said("openrouter", "HTTP 404: model not found"), None);
    // Nobody sets it up any more: there is no message, and nobody it was sent to.
    let refused = said("ollama", "(Connection refused)").expect("said");
    assert!(refused.contains("is not running, or not open to other devices any more. Open it there, then Ask again."));
    assert_eq!(said("ollama", "The model stopped in the middle."), None);
    // Only where nobody was reached is the address asked for anew.
    for (message, moved) in
        [("(No route to host)", true), ("(Connection refused)", true), ("HTTP 500: it broke", false)]
    {
        let shown = said("ollama", message).expect("said");
        assert_eq!(own_server::unreached(&shown, of("ollama"), HOME), moved, "{shown}");
    }
    assert!(!own_server::unreached("The key is wrong.", of("openrouter"), HOME));
    assert_eq!(said("custom", "HTTP 429: Too many lanterns at once."), None, "it speaks for itself");
}
