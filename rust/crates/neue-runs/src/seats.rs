//! Who plays a seat of a match between two of Ai's on the desk ([`neue_pages::pages::duel::matches::Connect`]): a model of the
//! seat's own, its conversation kept with Ai's and its runs traced ([`neue_ai`]). The page knows no provider, and a provider no
//! page.
//!
//! A plan's command-line app plays no seat: it runs its own loop, and a match counts and bounds each of a seat's steps.

use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use neue_ai::counted::Calls;
use neue_ai::crews::running::runs_as_cli;
use neue_ai::talks::Talks;
use neue_ai::traces::{Clock, Traces, Tracing};
use neue_core::ai::agent_loop::{AgentEvent, BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::AiSession;
use neue_core::ai::queued::Queued;
use neue_core::prep::prep_plan;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;
use neue_pages::pages::duel::matches::{self, Connect, Connections, Ender, Model};
use neue_pages::shell::App;
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

use super::model::Models;

/// `app`'s matches reach the models of its connections from now on, what they say kept in `root`.
pub fn sit(app: &mut App, root: DataRoot, secrets: Secrets) {
    let clock = Arc::new(Here { ahead: app.zone });
    // No program plays a seat, on a desk either.
    let models = Models::new(root.clone(), secrets, false).held_to(app.ai_now.clone());
    let desk = Desk { talks: Talks::new(root.clone()).logged(crate::event), traces: Traces::new(root, clock), models };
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
        if runs_as_cli(connection) {
            return Err("it runs its own loop, and a match needs a connection the app asks itself".into());
        }
        // Whether it can be asked at all is said before anything is dealt.
        self.models.backend(connection, None, &Stop::new())?;
        let room = neue_ai::talk::window(connection);
        Ok(Box::new(Server { models: self.models.clone(), connection: connection.clone(), room }))
    }

    fn keeps(&self) -> Arc<dyn Fn(&AiSession) + Send + Sync> {
        let talks = self.talks.clone();
        Arc::new(move |session| talks.save(session))
    }

    fn traces(&self, word: &str, session: &str, connection: &AiConnection) -> Option<Box<dyn matches::Traces>> {
        let (word, session, connection) = (word.to_string(), session.to_string(), connection.clone());
        Some(Box::new(Cues {
            traces: self.traces.clone(),
            word,
            session,
            connection,
            run: None,
            calls: Calls::default(),
        }))
    }
}

/// A seat's model, asked anew for every cue: one stopped stays so.
struct Server {
    models: Models,
    connection: AiConnection,
    room: i32,
}

impl Model for Server {
    fn room(&self) -> i32 {
        self.room
    }

    fn open(&mut self) -> (Box<dyn ModelBackend>, Ender) {
        let stop = Stop::new();
        let model: Box<dyn ModelBackend> = match self.models.backend(&self.connection, None, &stop) {
            Ok(model) => model,
            Err(why) => Box::new(Cannot(why)),
        };
        (model, Arc::new(move || stop.stop()))
    }
}

/// A model that was there as the match began and is not now: its key taken away, say. The seat is told why, and forfeits.
struct Cannot(String);

impl ModelBackend for Cannot {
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
    word: String,
    session: String,
    connection: AiConnection,
    run: Option<Tracing>,
    /// Its calls, from one cue to the next.
    calls: Calls,
}

impl matches::Traces for Cues {
    fn begins(&mut self) {
        self.run = Some(self.traces.begin(&self.word, &self.session, &self.connection).of(&self.calls));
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

    fn counts(&mut self, model: Box<dyn ModelBackend>) -> Box<dyn ModelBackend> {
        self.calls.counts(model, &self.connection, self.traces.clock())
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
        /// It asks its playbook, and says a word.
        Studies,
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

    fn last_is_an_answer(asked: &str) -> bool {
        asked.rfind("\"role\":\"").is_some_and(|at| asked[at..].starts_with("\"role\":\"tool\""))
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
                let studies = does == Does::Studies && !last_is_an_answer(&said);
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
                    ops if studies || ops.is_some() => {
                        let input = ops.filter(|_| !studies).map(|ops| format!(r#"{{"ops": {ops}}}"#));
                        let input = input.unwrap_or_else(|| "{}".into()).replace('"', "\\\"");
                        let name = if studies { "playbook_search" } else { "duel_act" };
                        let call = format!(r#"{{"name":"{name}","arguments":"{input}"}}"#);
                        let call = format!(r#"{{"index":0,"id":"c{n}","type":"function","function":{call}}}"#);
                        (format!(r#"{{"tool_calls":[{call}]}}"#), "tool_calls")
                    }
                    _ => (r#"{"content":"Done."}"#.to_string(), "stop"),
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

    fn connection(provider: &str, base: &str) -> AiConnection {
        let text =
            format!(r#"{{"id":"c","provider":"{provider}","label":"Lamp","model":"made-up","baseUrl":"{base}"}}"#);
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

    fn seat(seat: i32) -> MatchSeat {
        MatchSeat {
            name: ["Lamp", "Tin"][usize::from(seat == 1)].into(),
            deck_name: NAMES[usize::from(seat == 1)].into(),
            main: (1..=8).flat_map(|i| [code(seat, i); 5]).collect(),
            connection: "Lamp".into(),
            model: "made-up".into(),
            ..MatchSeat::default()
        }
    }

    fn begun(host: &mut Host, at: [&str; 2], rules: MatchRules) {
        seated(host, at.map(|at| connection("custom", at)), rules);
    }

    fn seated(host: &mut Host, connections: [AiConnection; 2], rules: MatchRules) {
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
        // On a slow computer the time may be up before anything was asked: then there was nothing to let go of.
        assert!([300, 2_000, 5_000].into_iter().any(let_go_of), "neither was asked");
    }

    /// Whether either server was asked before a cue's time was up.
    fn let_go_of(cue_millis: i64) -> bool {
        let (_folder, root, mut host) = window();
        let ((a, asked), (b, to_b)) = (server(Does::Hangs), server(Does::Hangs));
        begun(&mut host, [&a, &b], MatchRules { cue_millis, pace_ms: 0, ..MatchRules::default() });
        let since = Instant::now();
        over(&mut host);
        assert!(since.elapsed() < Duration::from_secs(30), "the request under way was ended, not waited out");
        assert!(duels(&host).matches.ended.is_some());
        // Its own thread may write it down a moment later.
        thread::sleep(Duration::from_millis(500));
        let asked = asked.try_iter().count() + to_b.try_iter().count();
        // Each that was let go of is paid for, and in the traces.
        let runs = traced(&root);
        let counted = runs.iter().filter(|run| run.usage.read() > 0).count();
        assert!(asked == 0 || counted > 0, "{runs:?}");
        asked > 0
    }

    /// Each seat on a connection of its own, by its key's name.
    fn keyed_at(at: [&str; 2]) -> [AiConnection; 2] {
        let of = |id: &str, at: &str| AiConnection { id: id.into(), ..connection("custom", at) };
        [of("a", at[0]), of("b", at[1])]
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
        seated(&mut host, keyed_at([&a, &b]), MatchRules { turn_cap: 8, pace_ms: 0, ..MatchRules::default() });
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
        seated(&mut host, keyed_at([&a, &b]), MatchRules { turn_cap: 2, pace_ms: 0, ..MatchRules::default() });
        over(&mut host);
        assert!(to_a.try_iter().chain(to_b.try_iter()).count() > 0);
        let (said, kept) = (duels(&host).matches.ended.clone().expect("said"), written(&root));
        assert!(kept.contains("Not a key here") || said.contains("Not a key here"), "what it said is kept: {said}");
        assert!(KEYS.iter().all(|key| !said.contains(key) && !kept.contains(key)), "{said}");
    }

    #[test]
    fn a_key_taken_away_in_the_middle_of_a_match_is_asked_for_and_nothing_is_sent() {
        let (_folder, root, host) = window();
        keyed(&root);
        let connect = host.app.held::<matches::Connections>().and_then(|c| c.0.clone()).expect("the desk");
        let on = AiConnection { id: "a".into(), ..connection("openai", "") };
        let mut seat = connect.model(&host.app, &on).expect("a seat");
        Secrets::new(root.clone(), None).remove(&secret_name("a")).expect("taken away");
        let mut said = Vec::new();
        let _ = seat.open().0.turn(&TurnRequest::new("", Vec::new(), Vec::new()), None, &mut |event| {
            said.push(event);
            ControlFlow::Continue(())
        });
        let [BackendEvent::Failed { message, .. }] = said.as_slice() else { panic!("{said:?}") };
        assert_eq!(message, "No key saved for OpenAI.");
        let plain = AiConnection { id: "a".into(), ..connection("anthropic", "http://example.com") };
        keyed(&root);
        let why = connect.model(&host.app, &plain).map(|_| ()).expect_err("refused");
        assert!(why.starts_with("example.com is not encrypted"), "no key goes there in the open: {why}");
    }

    /// A seat is told its own deck's guide and playbook, and reads what was studied of it through the window; the other hears of none.
    #[test]
    fn a_seat_knows_what_ai_learned_of_its_own_deck() {
        let (_folder, root, mut host) = window();
        root.create_dir("ai/guides").expect("a folder");
        root.write("ai/guides/lamps.md", b"# Guide\n\n- Hang the brass one first.\n").expect("kept");
        let ((a, to_a), (b, to_b)) = (server(Does::Plays), server(Does::Plays));
        let connections = [&a, &b].map(|at| connection("custom", at));
        let seats = [seat(0), MatchSeat { deck_id: Some("other".into()), ..seat(1) }];
        let seats = seats.map(|s| MatchSeat { deck_id: s.deck_id.clone().or(Some("lamps".into())), ..s });
        let rules = MatchRules { turn_cap: 3, pace_ms: 0, ..MatchRules::default() };
        let choice = MatchChoice { seats, connections, seed: Some(21), rules, series: None };
        assert_eq!(matches::start(&mut host.app, &choice), None);
        over(&mut host);
        let heard = [to_a, to_b].map(|to| to.try_iter().any(|said| said.contains("Hang the brass one first.")));
        assert_eq!(heard, [true, false]);
    }

    /// A series "without its brain" compares two seats of one deck, and what Ai learned of it is the difference: its guide, and
    /// what is studied of it, which the seat without cannot ask for either.
    #[test]
    fn a_seat_without_its_brain_is_told_nothing_ai_learned_of_its_deck() {
        let (_folder, root, mut host) = window();
        root.create_dir("ai/guides").expect("a folder");
        root.write("ai/guides/lamps.md", b"# Guide\n\n- Hang the brass one first.\n").expect("kept");
        let ((a, to_a), (b, to_b)) = (server(Does::Studies), server(Does::Studies));
        let on = |seat: MatchSeat, no_brain| MatchSeat { deck_id: Some("lamps".into()), no_brain, ..seat };
        let rules = MatchRules { turn_cap: 2, pace_ms: 0, ..MatchRules::default() };
        let choice = MatchChoice {
            seats: [on(seat(0), false), on(seat(1), true)],
            connections: keyed_at([&a, &b]),
            seed: Some(21),
            rules,
            series: None,
        };
        assert_eq!(matches::start(&mut host.app, &choice), None);
        over(&mut host);
        let [with, without] = [to_a, to_b].map(|to| to.try_iter().collect::<Vec<_>>().join("\n"));
        assert!(!with.is_empty() && !without.is_empty());
        let heard = [&with, &without].map(|said| said.contains("Hang the brass one first."));
        assert_eq!(heard, [true, false]);
        let none = "Nothing is kept on your deck for that.";
        assert_eq!([with.contains(none), without.contains(none)], [false, true], "{without}");
        assert!(with.contains("nothing has been learned into it yet"), "the window answered: {with}");
        assert!(with.contains("nothing has been learned into it yet"), "the window answered: {with}");
    }

    #[test]
    fn a_connection_that_cannot_be_asked_says_why_before_anything_is_dealt() {
        let (_folder, _, mut host) = window();
        let mut refused = |provider: &str, base: &str| {
            let connections = [connection(provider, base), connection("custom", "http://127.0.0.1:9/v1")];
            let rules = MatchRules { pace_ms: 0, ..MatchRules::default() };
            let choice = MatchChoice { seats: [seat(0), seat(1)], connections, seed: Some(21), rules, series: None };
            let why = matches::start(&mut host.app, &choice).expect("refused");
            assert!(!host.app.held::<Duels>().is_some_and(|d| d.matches.running()));
            why
        };
        assert!(refused("openai", "").ends_with("No key saved for OpenAI."), "a key is asked for, and none is said");
        assert!(refused("custom", "http://example.com/v1").contains("example.com is not encrypted"));
        let none = refused("custom", "  ");
        assert!(none.contains("the address is not encrypted"), "one with none yet: {none}");
    }
}
