//! Who plays a seat of a match between two of Ai's on the desk ([`neue_pages::pages::duel::matches::Connect`]): a model of the
//! seat's own, its conversation kept with Ai's and its runs traced ([`neue_ai`]). The page knows no provider, and a provider no
//! page.
//!
//! A connection's key is the person's, read from where they keep it for each request and sent to that connection's provider
//! alone ([`super::model`]). A plan's command-line app plays no seat. What a seat learned of its own deck comes with Ai's tools (R6.7c), so its instructions have no guide.

use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use neue_ai::talks::Talks;
use neue_ai::traces::{Clock, Traces, Tracing};
use neue_core::ai::agent_loop::{AgentEvent, BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{self, AiSession};
use neue_core::ai::queued::Queued;
use neue_core::prep::prep_plan;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;
use neue_pages::pages::duel::matches::{self, Connect, Connections, Ender, Learned, Model};
use neue_pages::shell::App;
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

use super::model::Models;

/// `app`'s matches reach the models of its connections from now on, what they say kept in `root`.
pub fn sit(app: &mut App, root: DataRoot, secrets: Secrets) {
    let clock = Arc::new(Here { ahead: app.zone });
    let models = Models::new(root.clone(), secrets);
    let desk = Desk { talks: Talks::new(root.clone()), traces: Traces::new(root, clock), models };
    app.with(|to: &mut Connections, _| to.0 = Some(Rc::new(desk)));
}

/// The desk's clock, and how far its day is ahead of UTC.
struct Here {
    ahead: fn(i64) -> i64,
}

impl Clock for Here {
    fn now(&self) -> i64 {
        now()
    }

    fn today(&self) -> String {
        let at = now();
        prep_plan::iso_of((at + (self.ahead)(at)).div_euclid(86_400_000))
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

struct Desk {
    talks: Talks,
    traces: Traces,
    models: Models,
}

impl Connect for Desk {
    fn model(&self, _: &App, connection: &AiConnection) -> Result<Box<dyn Model>, String> {
        if let Some(why) = matches::unusable(connection) {
            return Err(why);
        }
        // Asked once now, so that one with no key or no address is said before the match begins.
        self.models.backend(connection, None, &Stop::new())?;
        let room = neue_ai::talk::window(connection);
        Ok(Box::new(Seated { models: self.models.clone(), connection: connection.clone(), room }))
    }

    fn keeps(&self) -> Arc<dyn Fn(&AiSession) + Send + Sync> {
        let talks = self.talks.clone();
        Arc::new(move |session| talks.save(session))
    }

    fn traces(&self, session: &str, connection: &AiConnection) -> Option<Box<dyn matches::Traces>> {
        let (session, connection) = (session.to_string(), connection.clone());
        Some(Box::new(Cues { traces: self.traces.clone(), session, connection, run: None }))
    }

    fn learned(&self, _: &App, _: &str, _: &str) -> Learned {
        Learned::default()
    }
}

/// A model of a seat's own, made anew for every request: one stopped stays so.
struct Seated {
    models: Models,
    connection: AiConnection,
    room: i32,
}

impl Model for Seated {
    fn room(&self) -> i32 {
        self.room
    }

    fn open(&mut self) -> (Box<dyn ModelBackend>, Ender) {
        let stop = Stop::new();
        let model: Box<dyn ModelBackend> = match self.models.backend(&self.connection, None, &stop) {
            Ok(model) => model,
            Err(why) => Box::new(Gone(why)),
        };
        (model, Arc::new(move || stop.stop()))
    }
}

/// A connection that can no longer be asked, its key taken away in the middle of a match: every request says why.
struct Gone(String);

impl ModelBackend for Gone {
    fn runs_own_loop(&self) -> bool {
        false
    }

    fn turn(
        &mut self,
        _: &TurnRequest,
        _: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        emit(BackendEvent::Failed { message: self.0.clone(), auth: true, retryable: false })
    }
}

/// A seat's cues, each a run of its own.
struct Cues {
    traces: Traces,
    session: String,
    connection: AiConnection,
    run: Option<Tracing>,
}

impl matches::Traces for Cues {
    fn begins(&mut self) {
        self.run = Some(self.traces.begin(chat::MODE_MATCH, &self.session, &self.connection));
    }

    fn hears(&mut self, event: &AgentEvent) {
        if let Some(run) = &self.run {
            run.event(event);
        }
    }

    fn ends(&mut self, cut: bool) {
        if let Some(run) = self.run.take() {
            run.end(cut);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Ai against Ai over real connections (`AiVsAiTest.kt`'s match, a server away): two made-up servers of the test's own on this
    //! machine play a match to its end, through the window's own host, the agents' loop and the wire. What each server is sent is
    //! kept whole and read: neither hears a card of the other's.
    #![allow(clippy::disallowed_types)] // The servers are the test's own.

    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc::{Receiver, channel};
    use std::thread;
    use std::time::{Duration, Instant};

    use neue_ai::talks::Talks;
    use neue_core::ai::chat::{MODE_MATCH, SESSION_JSON};
    use neue_core::ai::trace::run_trace::RunTrace;
    use neue_core::duel::matches::match_referee::MatchRules;
    use neue_core::duel::matches::match_table::MatchSeat;
    use neue_core::kotlinx;
    use neue_core::model::card::{Card, CardId};
    use neue_core::search::card_index::CardIndex;
    use neue_core::stored::generated::AiConnection;
    use neue_host::Host;
    use neue_kit::fonts::Fonts;
    use neue_pages::ai::setup::secret_name;
    use neue_pages::pages::duel::duels::Duels;
    use neue_pages::pages::duel::matches::{self, MatchChoice};
    use neue_profile::{DataRoot, Scratch};
    use neue_store::secrets::Secrets;

    use super::{BackendEvent, ControlFlow, TurnRequest, sit};

    const NAMES: [&str; 2] = ["Paper Lantern", "Tin Whistle"];
    /// Each seat's key, planted: it is its own provider's to hear, and nobody else's.
    const KEYS: [&str; 2] = ["sk-planted-lamp-41c7", "sk-planted-tin-9be2"];

    fn code(seat: i32, i: i32) -> i32 {
        900_000_100 + 100 * seat + i
    }

    fn cards() -> Vec<Card> {
        let of = |(seat, name): (i32, &'static str)| {
            (1..=8).map(move |i| Card {
                id: CardId(code(seat, i)),
                name: format!("{name} {i}"),
                type_name: "Normal Monster".into(),
                frame_type: "normal".into(),
                description: "A made-up card.".into(),
                atk: Some(1_500),
                def: Some(1_000),
                level: Some(4),
                ..Card::default()
            })
        };
        [(0, NAMES[0]), (1, NAMES[1])].into_iter().flat_map(of).collect()
    }

    /// What a made-up server does with whoever asks.
    #[derive(Clone, Copy, PartialEq)]
    enum Does {
        /// It plays: it sets a card and ends its turn, and on turn 3 deals the last 8000 in its Battle Phase.
        Plays,
        /// It takes the question and never answers.
        Hangs,
        /// It refuses the key it was given, and says it back.
        Refuses,
    }

    /// The whole of a request, its head and its body.
    fn heard(who: &mut TcpStream) -> String {
        let (mut said, mut chunk) = (Vec::new(), [0; 4096]);
        loop {
            let text = String::from_utf8_lossy(&said).to_ascii_lowercase();
            let long =
                text.split("content-length: ").nth(1).and_then(|l| l.split("\r\n").next()?.parse::<usize>().ok());
            if text.find("\r\n\r\n").is_some_and(|end| said.len() >= end + 4 + long.unwrap_or(0)) {
                break;
            }
            match who.read(&mut chunk) {
                Ok(n) if n > 0 => said.extend_from_slice(&chunk[..n]),
                _ => break,
            }
        }
        String::from_utf8_lossy(&said).into_owned()
    }

    /// What the player does about the last thing the table told it; none for a word.
    fn moves(asked: &str) -> Option<&'static str> {
        let last = asked.rfind("\"role\":\"").map_or("", |at| &asked[at..]);
        if last.starts_with("\"role\":\"tool\"") {
            return None;
        }
        let turn: String = last.split_once("turn ").map_or("", |(_, rest)| rest).chars().take(2).collect();
        let turn: i32 = turn.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(0);
        match () {
            () if last.contains("\u{b7} choose]") => Some(r#"["go first"]"#),
            () if last.contains("\u{b7} resolve]") => Some(r#"["resolve"]"#),
            () if last.contains("\u{b7} play]") && turn >= 3 => Some(r#"["m1", "bp", "lp opp -8000"]"#),
            () if last.contains("\u{b7} play]") => Some(r#"["m1", "set h1", "end"]"#),
            () => None,
        }
    }

    /// A made-up server and what it is sent, a request at a time.
    fn server(does: Does) -> (String, Receiver<String>) {
        let door = TcpListener::bind("127.0.0.1:0").expect("a port");
        let at = format!("http://{}/v1", door.local_addr().expect("its address"));
        let (told, asked) = channel();
        let serve = move || {
            let mut open = Vec::new();
            for (n, who) in door.incoming().enumerate() {
                let Ok(mut who) = who else { return };
                let said = heard(&mut who);
                let ops = moves(&said);
                let _ = told.send(said);
                if does == Does::Hangs {
                    open.push(who);
                    continue;
                }
                if does == Does::Refuses {
                    let why = format!(r#"{{"error":{{"message":"Not a key here: {KEYS:?}"}}}}"#)
                        .replace("[\"", "")
                        .replace("\"]", "")
                        .replace("\", \"", " ");
                    let _ = write!(
                        who,
                        "HTTP/1.1 401 Unauthorized\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{why}",
                        why.len()
                    );
                    continue;
                }
                let (delta, why) = match ops {
                    Some(ops) => {
                        let input = format!(r#"{{"ops": {ops}}}"#).replace('"', "\\\"");
                        let call = format!(r#"{{"name":"duel_act","arguments":"{input}"}}"#);
                        let call = format!(r#"{{"index":0,"id":"c{n}","type":"function","function":{call}}}"#);
                        (format!(r#"{{"tool_calls":[{call}]}}"#), "tool_calls")
                    }
                    None => (r#"{"content":"Done."}"#.to_string(), "stop"),
                };
                let usage = r#"{"prompt_tokens":2000,"completion_tokens":100}"#;
                let _ = write!(
                    who,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n\
                     data: {{\"model\":\"made-up\",\"choices\":[{{\"delta\":{delta}}}]}}\n\n\
                     data: {{\"choices\":[{{\"delta\":{{}},\"finish_reason\":\"{why}\"}}]}}\n\n\
                     data: {{\"choices\":[],\"usage\":{usage}}}\n\ndata: [DONE]\n\n"
                );
            }
        };
        thread::Builder::new().name("a model's server".into()).spawn(serve).expect("a thread");
        (at, asked)
    }

    fn connection(id: &str, provider: &str, base: &str) -> AiConnection {
        let text =
            format!(r#"{{"id":"{id}","provider":"{provider}","label":"Lamp","model":"made-up","baseUrl":"{base}"}}"#);
        kotlinx::decode(&text, &SESSION_JSON).expect("a connection")
    }

    /// The app's own window on a folder of its own, with nobody at its seats' connections but what [`sit`] puts there.
    fn window() -> (Scratch, DataRoot, Host) {
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root().clone();
        let fonts = Fonts::new().expect("the faces");
        let mut host = Host::new(fonts, neue_host::builder::own(Ok(&root)), None, Box::new(|_| {}));
        host.set_window(1280, 800, 1.0);
        host.app.waker.bind(|| {});
        host.app.builder.renew_pool(CardIndex::build(cards()));
        host.app.update_settings(|s| s.ai.enabled = true);
        sit(&mut host.app, root.clone(), Secrets::new(root.clone(), None));
        (folder, root, host)
    }

    fn begun(host: &mut Host, at: [&str; 2], rules: MatchRules) {
        let seat = |seat: i32| MatchSeat {
            name: ["Lamp", "Tin"][usize::from(seat == 1)].into(),
            deck_name: NAMES[usize::from(seat == 1)].into(),
            main: (1..=8).flat_map(|i| [code(seat, i); 5]).collect(),
            connection: "Lamp".into(),
            model: "made-up".into(),
            ..MatchSeat::default()
        };
        let connections = [connection("a", "custom", at[0]), connection("b", "custom", at[1])];
        let choice = MatchChoice { seats: [seat(0), seat(1)], connections, seed: Some(21), rules, series: None };
        assert_eq!(matches::start(&mut host.app, &choice), None);
    }

    fn duels(host: &Host) -> &Duels {
        host.app.held::<Duels>().expect("the duel's page")
    }

    fn over(host: &mut Host) {
        let since = Instant::now();
        while duels(host).matches.running() {
            assert!(since.elapsed() < Duration::from_mins(1), "it never ended");
            thread::sleep(Duration::from_millis(5));
            host.tick();
        }
    }

    fn traced(root: &DataRoot) -> Vec<RunTrace> {
        let clock = std::sync::Arc::new(super::Here { ahead: |_| 0 });
        neue_ai::traces::Traces::new(root.clone(), clock).read(3)
    }

    #[test]
    fn two_servers_play_a_match_and_neither_hears_the_others_cards() {
        let (_folder, root, mut host) = window();
        let ((a, to_a), (b, to_b)) = (server(Does::Plays), server(Does::Plays));
        begun(&mut host, [&a, &b], MatchRules { turn_cap: 8, pace_ms: 0, ..MatchRules::default() });
        over(&mut host);
        let ended = duels(&host).matches.ended.clone().expect("said");
        assert!(ended.contains("won on life points"), "{ended}");
        assert!(duels(&host).matches.spent > 0 && duels(&host).matches.usage.iter().all(|u| u.input >= 2_000));
        let sent = [to_a, to_b].map(|to| to.try_iter().collect::<Vec<_>>());
        for (seat, sent) in sent.iter().enumerate() {
            let words = sent.join("\n");
            assert!(words.contains(NAMES[seat]), "seat {seat} reads its own hand");
            assert!(!words.contains(&format!("{} ", NAMES[1 - seat])), "seat {seat} was sent a card of the other's");
            assert!(!words.to_ascii_lowercase().contains("\r\nauthorization:"), "nothing was asked for a key");
            assert!(sent.iter().all(|one| one.starts_with("POST /v1/chat/completions ")), "{}", sent[0]);
        }
        // Each seat's conversation is kept as one of its own, and each of its cues is a run in the traces.
        let sessions = duels(&host).matches.sessions.clone();
        assert!(sessions.len() == 2 && sessions[0] != sessions[1]);
        let runs = traced(&root);
        for id in &sessions {
            let until = Instant::now() + Duration::from_secs(10);
            let kept = loop {
                match Talks::new(root.clone()).stored(id) {
                    Some(kept) if !kept.turns.is_empty() => break kept,
                    _ => assert!(Instant::now() < until, "{id} was never kept"),
                }
                thread::sleep(Duration::from_millis(5));
            };
            assert_eq!(kept.mode, MODE_MATCH);
            let its: Vec<_> = runs.iter().filter(|run| run.session == *id).collect();
            assert!(!its.is_empty() && its.iter().all(|run| run.mode == MODE_MATCH), "{id}: {runs:?}");
        }
    }

    #[test]
    fn a_server_that_never_answers_is_let_go_of_when_its_time_is_up() {
        let (_folder, _, mut host) = window();
        let ((a, asked), (b, to_b)) = (server(Does::Hangs), server(Does::Hangs));
        begun(&mut host, [&a, &b], MatchRules { cue_millis: 300, pace_ms: 0, ..MatchRules::default() });
        let since = Instant::now();
        over(&mut host);
        assert!(since.elapsed() < Duration::from_secs(30), "the request under way was ended, not waited out");
        assert!(asked.try_iter().count() > 0 || to_b.try_iter().count() > 0);
        assert!(duels(&host).matches.ended.is_some());
    }

    /// Everything kept in Ai's folder, but the keys' own.
    fn written(root: &DataRoot) -> String {
        fn read(at: &std::path::Path, out: &mut String) {
            for file in std::fs::read_dir(at).into_iter().flatten().flatten() {
                match file.path() {
                    path if path.is_dir() => read(&path, out),
                    path => *out += &String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()),
                }
            }
        }
        let mut out = String::new();
        read(&root.file_path("ai").expect("its folder"), &mut out);
        out
    }

    fn keyed(root: &DataRoot) {
        let secrets = Secrets::new(root.clone(), None);
        for (id, key) in ["a", "b"].into_iter().zip(KEYS) {
            secrets.put(&secret_name(id), key).expect("kept");
        }
    }

    #[test]
    fn a_seat_s_key_goes_to_its_own_provider_and_nowhere_else() {
        let (_folder, root, mut host) = window();
        keyed(&root);
        let ((a, to_a), (b, to_b)) = (server(Does::Plays), server(Does::Plays));
        begun(&mut host, [&a, &b], MatchRules { turn_cap: 8, pace_ms: 0, ..MatchRules::default() });
        over(&mut host);
        for (seat, to) in [to_a, to_b].into_iter().enumerate() {
            let sent: Vec<String> = to.try_iter().collect();
            assert!(!sent.is_empty());
            for one in &sent {
                let (head, body) = one.split_once("\r\n\r\n").expect("a request");
                assert!(head.contains(&format!("Bearer {}", KEYS[seat])), "seat {seat}: its own key, in its head");
                assert!(!one.contains(KEYS[1 - seat]) && !body.contains(KEYS[seat]), "seat {seat}: and nowhere else");
            }
        }
        assert!(KEYS.iter().all(|key| !written(&root).contains(key)), "nothing kept holds a key");
    }

    #[test]
    fn a_provider_that_says_a_key_back_is_not_repeated() {
        let (_folder, root, mut host) = window();
        keyed(&root);
        let ((a, to_a), (b, to_b)) = (server(Does::Refuses), server(Does::Refuses));
        begun(&mut host, [&a, &b], MatchRules { turn_cap: 2, pace_ms: 0, ..MatchRules::default() });
        over(&mut host);
        assert!(to_a.try_iter().chain(to_b.try_iter()).count() > 0);
        let (said, kept) = (duels(&host).matches.ended.clone().expect("said"), written(&root));
        assert!(kept.contains("Not a key here") || said.contains("Not a key here"), "what it said is kept: {said}");
        assert!(KEYS.iter().all(|key| !said.contains(key) && !kept.contains(key)), "{said}");
    }

    #[test]
    fn a_connection_that_cannot_be_asked_says_why() {
        let (_folder, root, host) = window();
        let connect = host.app.held::<matches::Connections>().and_then(|c| c.0.clone()).expect("the desk");
        let model = |c: &AiConnection| connect.model(&host.app, c).map(|_| ());
        let refused = |provider: &str, base: &str| model(&connection("a", provider, base)).expect_err("refused");
        assert_eq!(refused("nobody", ""), "Unknown provider nobody.");
        assert_eq!(refused("openai", ""), "No key saved for OpenAI.");
        assert!(refused("claude-code", "").contains("plan's command-line app"), "it runs its own loop");
        let plain = |host: &str| format!("{host} is not encrypted; use https, or a server on this machine or network.");
        assert_eq!(refused("custom", "http://example.com/v1"), plain("example.com"));
        assert_eq!(model(&connection("a", "custom", "http://127.0.0.1:9/v1")), Ok(()), "one here needs none");
        keyed(&root);
        assert_eq!(model(&connection("a", "openai", "")), Ok(()));
        assert_eq!(refused("anthropic", "http://example.com"), plain("example.com"), "no key goes there in the open");
        // A key taken away in the middle of a match: the next request is refused, and nothing is sent.
        let mut seat = connect.model(&host.app, &connection("a", "openai", "")).expect("a seat");
        Secrets::new(root.clone(), None).remove(&secret_name("a")).expect("taken away");
        let mut said = Vec::new();
        let _ = seat.open().0.turn(&TurnRequest::new("", Vec::new(), Vec::new()), None, &mut |event| {
            said.push(event);
            ControlFlow::Continue(())
        });
        assert_eq!(
            said,
            [BackendEvent::Failed { message: "No key saved for OpenAI.".into(), auth: true, retryable: false }]
        );
    }
}
