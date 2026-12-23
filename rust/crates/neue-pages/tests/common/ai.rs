//! A made-up conversation and what stands round it, from the file the studio reads it from (`StudioTalk.kt`,
//! `fixtures/ui/ai/*.talk.json`).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use neue_core::ai::chat::{Activity, AiSession, SESSION_JSON};
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::stored::generated::AiConnection;
use neue_pages::ai::run::{Answer, Asked, Begin, Problem, Run, Told};
use neue_pages::ai::{AiState, Standing, hands};
use neue_pages::shell::App;
use serde_json::Value;

use super::decks::Shot;

/// A run of nobody's: what it is begun with and answered is kept, and it tells what it is given to tell.
#[derive(Clone, Default)]
pub struct Made(pub Rc<RefCell<Kept>>);

#[derive(Default)]
pub struct Kept {
    pub begun: Vec<Begin>,
    pub tells: VecDeque<Told>,
    pub answers: Vec<(u64, Answer)>,
    /// What a stop gives back.
    pub left: Option<AiSession>,
    pub stops: usize,
    /// Why it will not begin.
    pub refuses: Option<String>,
    /// Whether it leaves the queue until its end.
    pub reads_late: bool,
}

impl Run for Made {
    fn begin(&mut self, begin: Begin) -> Result<(), String> {
        let mut kept = self.0.borrow_mut();
        if let Some(why) = &kept.refuses {
            return Err(why.clone());
        }
        kept.begun.push(begin);
        Ok(())
    }

    fn next(&mut self) -> Option<Told> {
        self.0.borrow_mut().tells.pop_front()
    }

    fn answer(&mut self, id: u64, answer: Answer) {
        self.0.borrow_mut().answers.push((id, answer));
    }

    fn stop(&mut self) -> Option<AiSession> {
        let mut kept = self.0.borrow_mut();
        kept.stops += 1;
        kept.tells.clear();
        kept.left.take()
    }

    fn reads_queue(&self) -> bool {
        !self.0.borrow().reads_late
    }
}

fn word(of: &Value, key: &str) -> Option<String> {
    of.get(key).and_then(Value::as_str).map(str::to_string)
}

fn words(of: &Value, key: &str) -> Vec<String> {
    let all = of.get(key).and_then(Value::as_array).into_iter().flatten();
    all.filter_map(Value::as_str).map(str::to_string).collect()
}

fn yes(of: &Value, key: &str) -> bool {
    of.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// The shot's conversation put in the panel, when it has one.
pub fn talk(shot: &Shot, app: &mut App) {
    let Some(file) = shot.arg("ai-step") else { return };
    let name = file.rsplit('/').next().expect("a name");
    let text = std::fs::read_to_string(super::folder().join("../ai").join(name)).expect("the talk");
    put(&serde_json::from_str(&text).expect("json"), app);
}

/// The same from the file as it is read.
pub fn put(talk: &Value, app: &mut App) {
    let connection: Option<AiConnection> =
        talk.get("connection").map(|c| kotlinx::decode(&c.to_string(), &SESSION_JSON).expect("a connection"));
    let on = connection.as_ref().map(|c| (c.id.clone(), c.model.clone()));
    app.update_settings(|s| {
        s.ai.enabled = true;
        s.ai.panel_open = true;
        s.ai.active = connection.as_ref().map(|c| c.id.clone());
        s.ai.connections = connection.into_iter().collect();
    });
    let question = talk.get("question").map(|q| Asked::Question {
        question: word(q, "question").unwrap_or_default(),
        options: words(q, "options"),
        multiple: yes(q, "multiple"),
        cards: q["cards"].as_array().into_iter().flatten().filter_map(|c| Some(CardId(c.as_i64()? as i32))).collect(),
        heard: words(q, "heard"),
    });
    let confirm = talk.get("confirm").map(|c| Asked::Confirm {
        title: word(c, "title").unwrap_or_default(),
        detail: word(c, "detail").unwrap_or_default(),
        action: word(c, "action").unwrap_or_default(),
    });
    let steps = talk["activity"].as_array().into_iter().flatten();
    let steps = steps.map(|a| Activity {
        name: word(a, "name").unwrap_or_default(),
        summary: word(a, "summary").unwrap_or_default(),
        is_error: yes(a, "isError"),
    });
    let standing = Standing {
        draft: word(talk, "draft").unwrap_or_default(),
        todos: words(talk, "todos"),
        working: word(talk, "working"),
        streaming: word(talk, "streaming").unwrap_or_default(),
        reasoning: word(talk, "reasoning").unwrap_or_default(),
        activity: steps.collect(),
        queued: words(talk, "queued"),
        served: word(talk, "served").zip(on).map(|(served, (id, model))| (id, model, served)),
        asked: question.or(confirm),
        problem: talk
            .get("problem")
            .map(|p| Problem { message: word(p, "message").unwrap_or_default(), auth: yes(p, "connection") }),
        notice: word(talk, "notice"),
    };
    let session = talk.get("session").map(|s| kotlinx::decode(&s.to_string(), &SESSION_JSON).expect("a conversation"));
    app.with(|ai: &mut AiState, _| {
        ai.runs_on(Box::new(Made::default()));
        ai.show(session);
        ai.stand(standing);
    });
    match word(talk, "open").as_deref() {
        Some("context") => {
            // The studio's deck has been saved by the time it is asked what is remembered of it.
            app.builder.deck_id = Some("made-up".to_string());
            hands::open_context(app);
        }
        Some("quick") => hands::open_settings(app),
        _ => {}
    }
    if word(talk, "open").as_deref() == Some("history") {
        hands::open_more(app);
        // They are read on a thread of their own.
        for _ in 0..400 {
            if hands::hear(app) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}
