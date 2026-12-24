//! Test scores' questions asked of the connections there are ([`neue_pages::ai::exams::Examines`]): the page knows no provider,
//! and the run ([`neue_ai::exams`]) no page.

use std::sync::Arc;

use neue_ai::crew_trial;
use neue_ai::crews::running::runs_as_cli;
use neue_ai::exams::{self, Exam};
use neue_ai::traces::Traces;
use neue_core::ai::chat::Image;
use neue_core::ai::eval::decklist_pictures::DecklistPicture;
use neue_core::ai::eval::{eval_sets, trials};
use neue_core::stored::generated::AiConnection;
use neue_core::ydk::deck_exports;
use neue_net::live::Stop;
use neue_pages::ai::eval_pictures;
use neue_pages::ai::exams::{Examines, Exams, Sitting, Told, Trial, Trying};
use neue_pages::shell::App;

use super::model::Models;
use super::talk::runner;

/// `app`'s Test scores ask its connections from now on.
pub fn asked(app: &mut App, models: Models, traces: Traces) {
    app.with(|exams: &mut Exams, _| exams.asked_by(Box::new(Desk { models, traces, exam: None })));
}

struct Desk {
    models: Models,
    traces: Traces,
    exam: Option<Exam>,
}

impl Examines for Desk {
    fn own_loop(&self, connection: &AiConnection) -> bool {
        runs_as_cli(connection)
    }

    fn begin(&mut self, sitting: Sitting) -> Result<(), String> {
        let Sitting { set, tries, connection, prefs, tools, calls, cards, waker } = sitting;
        let stop = Stop::new();
        let model = self.models.backend(&connection, None, &stop)?;
        self.exam = Some(Exam::begin(exams::Sitting {
            set,
            tries,
            connection,
            prefs,
            model,
            tools,
            runner: Box::new(runner(&calls, &stop)),
            traces: self.traces.clone(),
            cards,
            draws: Arc::new(drawn),
            stop,
            wake: Arc::new(move || waker.wake()),
        })?);
        Ok(())
    }

    fn next(&mut self) -> Option<Told> {
        Some(match self.exam.as_mut()?.told()? {
            exams::Told::Graded(done) => Told::Graded(done),
            exams::Told::Over(run) => {
                self.exam = None;
                Told::Over(run)
            }
        })
    }

    fn stop(&mut self) {
        if let Some(exam) = &self.exam {
            exam.stop();
        }
    }

    fn tries(&mut self, trying: Trying) -> Result<Box<dyn Trial>, String> {
        let Trying { connection, prefs, who, tools, calls, waker } = trying;
        let (stop, models) = (Stop::new(), self.models.clone());
        let (made_for, ends, on) = (connection.clone(), stop.clone(), stop.clone());
        let trial = crew_trial::Trial::begin(crew_trial::Trying {
            sets: trials::SETS.iter().filter_map(|id| eval_sets::by_id(id)).collect(),
            connection,
            prefs,
            who,
            models: Box::new(move || models.backend(&made_for, None, &ends)),
            tools,
            runners: Box::new(move || Box::new(runner(&calls, &on))),
            traces: self.traces.clone(),
            stop,
            wake: Arc::new(move || waker.wake()),
        })?;
        Ok(Box::new(Tried(trial)))
    }
}

/// A decklist's picture for its question: its bytes are in the question alone, and kept nowhere.
fn drawn(of: &DecklistPicture) -> Result<Image, String> {
    let (bytes, (width, height)) = eval_pictures::png(of)?;
    let (file, data) = (format!("test-scores/{}.png", of.title), Some(deck_exports::base64(&bytes)));
    Ok(Image { file, mime: "image/png".into(), width, height, data })
}

/// A trial of a crew against one loop, its reading in words.
struct Tried(crew_trial::Trial);

impl Trial for Tried {
    fn over(&mut self) -> Option<Result<Vec<String>, String>> {
        Some(self.0.over()?.map(|(crew, alone)| trials::read(&crew, &alone).crew_words()))
    }
}

#[cfg(test)]
mod tests {
    //! A set asked of a server of the test's own on this machine, from the page's side to the wire and back.
    #![allow(clippy::disallowed_types)] // The server is the test's own.

    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;
    use std::time::{Duration, Instant};

    use neue_ai::traces::{Clock, Traces};
    use neue_core::ai::chat::SESSION_JSON;
    use neue_core::ai::eval::eval_sets;
    use neue_core::kotlinx;
    use neue_core::search::card_index::CardIndex;
    use neue_core::stored::generated::AiConnection;
    use neue_pages::ai::exams::{Examines, Sitting, Told};
    use neue_pages::shell::Waker;
    use neue_pages::tools::Calls;
    use neue_profile::DataRoot;
    use neue_store::secrets::Secrets;

    use super::{Arc, Desk, Models};

    struct Still;

    impl Clock for Still {
        fn now(&self) -> i64 {
            1_000
        }

        fn today(&self) -> String {
            "2026-12-24".into()
        }
    }

    /// A server that says yes to every question.
    fn server() -> String {
        let door = TcpListener::bind("127.0.0.1:0").expect("a port");
        let at = format!("http://{}/v1", door.local_addr().expect("its address"));
        let serve = move || {
            for who in door.incoming() {
                let Ok(mut who) = who else { return };
                let (mut said, mut chunk) = (Vec::new(), [0; 4096]);
                loop {
                    let text = String::from_utf8_lossy(&said).to_ascii_lowercase();
                    let long = text.split("content-length: ").nth(1).and_then(|l| l.split("\r\n").next()?.parse().ok());
                    if text.find("\r\n\r\n").is_some_and(|end| said.len() >= end + 4 + long.unwrap_or(0_usize)) {
                        break;
                    }
                    match who.read(&mut chunk) {
                        Ok(n) if n > 0 => said.extend_from_slice(&chunk[..n]),
                        _ => break,
                    }
                }
                let _ = who.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n\
                      data: {\"choices\":[{\"delta\":{\"content\":\"ANSWER: yes\"},\"finish_reason\":\"stop\"}]}\n\n\
                      data: [DONE]\n\n",
                );
            }
        };
        thread::Builder::new().name("a model's server".into()).spawn(serve).expect("a thread");
        at
    }

    #[test]
    fn a_set_is_asked_over_the_wire_and_graded() {
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root().clone();
        let models = Models::new(root.clone(), Secrets::new(root.clone(), None), true);
        let mut desk = Desk { models, traces: Traces::new(root, Arc::new(Still)), exam: None };
        let of = |provider: &str, base: &str| -> AiConnection {
            let text = format!(r#"{{"id":"c","provider":"{provider}","model":"made-up","baseUrl":"{base}"}}"#);
            kotlinx::decode(&text, &SESSION_JSON).expect("a connection")
        };
        assert!(desk.own_loop(&of("codex", "")) && !desk.own_loop(&of("custom", "")));
        let sitting = |connection: AiConnection| {
            let mut set = eval_sets::by_id(eval_sets::RULINGS).expect("the set");
            set.items.truncate(3);
            Sitting {
                set,
                tries: 1,
                connection,
                prefs: kotlinx::decode("{}", &SESSION_JSON).expect("settings"),
                tools: Vec::new(),
                calls: Calls::default(),
                cards: Arc::new(CardIndex::build(Vec::new())),
                waker: Waker::default(),
            }
        };
        let why = desk.begin(sitting(of("openai", ""))).expect_err("it has no key");
        assert!(why.starts_with("No key saved for ") && desk.next().is_none());
        desk.begin(sitting(of("custom", &server()))).expect("begun");
        let since = Instant::now();
        let mut graded = Vec::new();
        let run = loop {
            assert!(since.elapsed() < Duration::from_mins(1), "it never ended");
            match desk.next() {
                Some(Told::Graded(n)) => graded.push(n),
                Some(Told::Over(run)) => break run.expect("what it graded"),
                None => thread::sleep(Duration::from_millis(2)),
            }
        };
        assert_eq!((graded, run.items.len(), run.stopped_early), (vec![1, 2, 3], 3, false));
        assert!(run.items.iter().all(|item| item.answer == "ANSWER: yes"), "{run:?}");
        assert!(desk.next().is_none() && desk.exam.is_none());
    }
}
