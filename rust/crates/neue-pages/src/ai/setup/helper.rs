//! A model of one's own that runs on another computer: the message for whoever looks after that computer, and the address they
//! send back, read out of whatever it came in.

use neue_core::ai::providers::providers::{self, Provider};
use neue_core::ai::wire::own_server;
use neue_core::kotlin;

/// Ollama's own switch, in its app's Settings since 0.13 (`app/ui/app/src/components/Settings.tsx` there). The variable of its
/// documents, `OLLAMA_HOST`, is more steps, and on a Mac `launchctl` forgets it with every restart.
const OLLAMA: &str = "\
Can you help me for five minutes? I would like to use the model on your computer from my phone, with an app called Neue. \
You need Ollama on the computer, and we both need to be on the same Wi-Fi at home.

On Windows and on a Mac:
1. Open Ollama, and its Settings.
2. Turn on \"Expose Ollama to the network\". If you have no such switch, your Ollama is an old one: get the newest from ollama.com.
3. If the computer asks about the network, allow it, on Windows for private networks only.
4. Your address. On Windows: Settings, Network & internet, then the properties of your Wi-Fi, beside \"IPv4 address\". On a Mac: \
System Settings, Wi-Fi, Details, beside \"IP address\".

No model yet? In a terminal: ollama pull qwen3

Then send me this line, with your own numbers in it:
http://192.168.1.20:11434

Good to know: this opens Ollama to your home network, not to the internet. Anybody on your Wi-Fi can then use it, without a \
password, so do it at home only.
To close it again: turn \"Expose Ollama to the network\" off.";

/// The same of LM Studio, per `lmstudio.ai/docs/developer/core/server`.
const LM_STUDIO: &str = "\
Can you help me for five minutes? I would like to use the model on your computer from my phone, with an app called Neue. \
You need LM Studio on the computer, and we both need to be on the same Wi-Fi at home.

On Windows and on a Mac:
1. Open LM Studio and load a model that can use tools.
2. Open the Developer tab, and its Server Settings. Turn on \"Serve on Local Network\".
3. Turn on \"Start server\". If the computer asks about the network, allow it, on Windows for private networks only.
4. Your address: LM Studio shows it on the same tab.

Then send me that address. It looks like this, with your own numbers:
http://192.168.1.20:1234

Good to know: this opens LM Studio to your home network, not to the internet. Anybody on your Wi-Fi can then use it, without a \
password, so do it at home only.
To close it again: turn \"Serve on Local Network\" off.";

/// What is said of an answer with no address in it, or one that is not on the person's own network.
pub(super) const NO_ADDRESS: &str = "That is no address on your own Wi-Fi. It looks like 192.168.1.20.";

/// What is said of a server that is there and has nothing to talk to; on a phone (`away`) with the line of the message that helps.
pub(super) fn no_model(p: &Provider, away: bool) -> String {
    let it = own_server::named(p);
    let next = match (p.id, away) {
        ("ollama", true) => {
            "Ask for the line that begins \u{201c}No model yet?\u{201d} in the message, then press Find it."
        }
        ("ollama", false) => "Get one in a terminal (ollama pull qwen3), then press Find it.",
        ("lmstudio", true) => "Ask for the message's first step once more, then press Find it.",
        _ => "Load one there, then press Find it.",
    };
    format!("{it} is there, and has no model yet. {next}")
}

/// What to send to whoever looks after the computer `p` runs on; none for a server the app does not know.
pub(super) fn message(p: &Provider) -> Option<&'static str> {
    match p.id {
        "ollama" => Some(OLLAMA),
        "lmstudio" => Some(LM_STUDIO),
        _ => None,
    }
}

/// The address in `said`, whole, for `p`: their answer may say more than that, and leave out how an address begins and ends. What
/// holds none is left as it is.
pub(super) fn address(said: &str, p: &Provider) -> String {
    let said = kotlin::trim(said);
    if message(p).is_none() {
        return said.to_string();
    }
    let edge = |c: char| !(c.is_ascii_alphanumeric() || c == '/' || c == '[' || c == ']');
    let whole = |word: &str| {
        let word = word.trim_matches(edge);
        // A phone's keyboard begins a line with a capital.
        let scheme = word.find("://").map(|at| at + 3).unwrap_or_default();
        let (lead, rest) = word.split_at(scheme);
        let lead = if lead.is_empty() { "http://".to_string() } else { lead.to_ascii_lowercase() };
        let url = format!("{lead}{rest}");
        // `Hello` is no address; a name of the home network has its end, and everything else its numbers.
        providers::plain_http_allowed(&url).then_some(url).filter(|_| rest.contains('.') || scheme > 0)
    };
    let Some(found) = said.split_whitespace().find_map(whole) else { return said.to_string() };
    let (lead, rest) = found.split_at(found.find("://").map_or(0, |at| at + 3));
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let port = p.base_url.and_then(|base| base.rsplit_once(':')).and_then(|(_, rest)| rest.split('/').next());
    let named = host.contains(':') || lead == "https://";
    let port = port.filter(|_| !named).map(|port| format!(":{port}")).unwrap_or_default();
    let path = if path.trim_end_matches('/').is_empty() { "/v1" } else { path };
    format!("{lead}{host}{port}{path}")
}

#[cfg(test)]
mod tests {
    use super::{address, message};
    use neue_core::ai::providers::providers::{self, ConnectKind};

    fn of(id: &str) -> &'static providers::Provider {
        providers::by_id(Some(id)).expect("one")
    }

    #[test]
    fn their_answer_is_read_whole_port_and_all() {
        let ollama = of("ollama");
        for said in [
            "http://192.168.1.44:11434",
            "192.168.1.44",
            "192.168.1.44:11434",
            " Http://192.168.1.44:11434/ ",
            "http://192.168.1.44:11434/v1",
            "Here you go: http://192.168.1.44:11434.",
            "done! the address is (192.168.1.44), call me if 2 things go wrong",
        ] {
            assert_eq!(address(said, ollama), "http://192.168.1.44:11434/v1", "{said}");
        }
        assert_eq!(address("http://10.0.0.7:8080", ollama), "http://10.0.0.7:8080/v1", "a port of their own");
        assert_eq!(address("192.168.1.44", of("lmstudio")), "http://192.168.1.44:1234/v1");
        assert_eq!(address("studio.local:1234", of("lmstudio")), "http://studio.local:1234/v1");
        // Nothing on the home network in it: left for the step to say what is wrong.
        for said in ["I will do it tonight", "8.8.8.8", "http://0.0.0.0:11434", ""] {
            assert_eq!(address(said, ollama), said);
        }
        assert_eq!(address("192.168.1.44", of("custom")), "192.168.1.44");
    }

    /// What it opens, how it is closed, and an address the app reads; and neither who asks nor where they are.
    #[test]
    fn the_message_says_how_to_close_what_it_opens() {
        for p in providers::of(ConnectKind::Local).into_iter().filter(|p| p.id != "custom") {
            let words = message(p).expect("its message");
            for part in ["On Windows", "Mac", "not to the internet", "without a password", "To close it again:"] {
                assert!(words.contains(part), "{}: {part}", p.id);
            }
            let example = providers::example_phone_address(p);
            assert_eq!(address(words.lines().find(|l| l.starts_with("http")).expect("an example"), p), example);
        }
        assert!(message(of("custom")).is_none());
    }
}
