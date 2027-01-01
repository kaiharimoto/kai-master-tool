//! What the window does of the crews at each tick: tells them of itself, grants what they wish, and takes in what they show.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Beat, Crews, Engine, Job, Made, Panel, REVIEW, Read, Seen, Wish, Wishes, does};
use crate::ai::AiState;
use crate::ai::apart;
use crate::ai::crew::start;
use crate::shell::App;
use crate::tools::Host;
use crate::webs::Webs;
use crate::work::{Came, Work};
use neue_core::ai::asked::Asked;

/// Crews run here from now on: `made` is given what they ask of the window with, and what they say that they changed with.
pub fn runs(app: &mut App, made: impl FnOnce(Wishes, Beat) -> Made) {
    app.with(|crews: &mut Crews, app| {
        crews.wishes.sees(sees(app));
        let Made { engine, sleep, swarm, learns } = made(crews.wishes.clone(), crews.beat.clone());
        (crews.engine, crews.sleep, crews.swarm, crews.learns) = (Some(engine), sleep, swarm, learns);
    });
}

/// How long the app's close waits for what the person did to a conversation's crew.
const CLOSING: Duration = Duration::from_secs(2);

/// The app closes: what was pressed in a review, and a conversation deleted, is done first, or its files stayed with no row left to
/// delete them by (B1409). For two seconds at most: another program may hold one of them.
pub fn settles(app: &mut App) {
    if app.held::<Crews>().is_none() {
        return;
    }
    let since = Instant::now();
    app.with(|crews: &mut Crews, app| {
        let waits = |crews: &Crews| {
            crews.doing.iter().any(|(lane, _)| lane == REVIEW) || crews.next.iter().any(|(lane, _)| lane == REVIEW)
        };
        while waits(crews) && since.elapsed() < CLOSING {
            if !crews.came(app) {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    });
}

/// The window as an engine may know it.
pub(super) fn sees(app: &App) -> Seen {
    let ai = app.held::<AiState>();
    let session = ai.and_then(AiState::session);
    let host = app.held::<Host>();
    let builder = &app.builder;
    let deck = builder.deck_id.clone().map(|id| (id, builder.named()));
    let web = deck.as_ref().and_then(|(id, _)| Some(app.held::<Webs>()?.library().web_of(Some(id))?.id.clone()));
    Seen {
        prefs: Some(Arc::new(app.settings().ai.clone())),
        name: crate::tools::name(app),
        panel: session.map(|s| Panel {
            conversation: s.id.clone(),
            mode: s.mode.clone(),
            working: ai.is_some_and(AiState::running),
        }),
        run_connection: host.and_then(|host| host.talk.run_connection.clone()),
        plan: ai.map(|ai| ai.todos.clone()).unwrap_or_default(),
        aside: apart::seen(app),
        deck,
        web,
        asks: crate::tray::asks(app),
    }
}

/// The window told as it is now, before whoever asked something of it is answered: they look at once, and what they did is not there to
/// see until the next tick else.
pub(super) fn tells(app: &mut App) {
    if app.held::<Crews>().is_some() {
        let now = sees(app);
        app.with(|crews: &mut Crews, _| crews.wishes.sees(now));
    }
}

/// One tick of it. Whether any of what it changed is drawn.
pub fn hear(app: &mut App) -> bool {
    let Some(engine) = super::engine(app) else { return false };
    let granted = grants(app);
    let now = sees(app);
    let on = now.panel.as_ref().map(|panel| panel.conversation.clone());
    let left = app.with(|crews: &mut Crews, _| {
        crews.wishes.sees(now);
        (crews.was != on).then(|| std::mem::replace(&mut crews.was, on.clone()))
    });
    follows_ai(app, &*engine);
    if let Some(left) = &left {
        // The agents of the conversation left stop: they would read the new one's scope. A crew the person started works on:
        // its agents never look at the screen.
        if let Some(left) = left.as_ref().filter(|id| !engine.profiled(id)) {
            engine.stop(left);
        }
        // Its own as the app left it: agents the app closed under, stopped, each with a Go on.
        let said = app.held::<AiState>().and_then(AiState::session).is_some_and(|s| !s.turns.is_empty());
        if let Some(id) = on.clone().filter(|_| said) {
            does(app, "ai-crew-restored", move |engine| {
                engine.restore(&id);
                None
            });
        }
    }
    app.with(|crews: &mut Crews, app| {
        let beat = crews.beat.now();
        let mut changed = granted | crews.came(app);
        if beat != crews.told || left.is_some() {
            crews.told = beat;
            let waits = on.as_ref().and_then(|id| engine.waits(id));
            let shown =
                on.as_ref().and_then(|id| engine.shown(id)).filter(|crew| waits.is_some() || !crew.tasks.is_empty());
            let used = on.as_ref().and_then(|id| engine.used(id));
            let (tray, cut_off) = (engine.tray(), on.as_ref().and_then(|id| engine.cut_off(id)));
            changed |= cut_off != crews.cut_off;
            crews.cut_off = cut_off;
            changed |= shown != crews.shown || used != crews.used || waits != crews.waits || tray != crews.tray;
            (crews.shown, crews.used, crews.waits, crews.tray) = (shown, used, waits, tray);
        }
        crews.reads(app, &engine, on);
        changed
    })
}

/// What runs goes on as Ai is turned on, and Heavy Swarm ends as it is turned off.
fn follows_ai(app: &mut App, engine: &dyn Engine) {
    let (ai, heavy) = (app.settings().ai.enabled, app.settings().ai.heavy_swarm);
    let turned = app.with(|crews: &mut Crews, _| crews.with_ai.replace(ai).map(|was| was != ai));
    match turned {
        // Nothing here goes with it.
        None => app.with(|crews: &mut Crews, _| crews.with_ai = None),
        Some(true) => engine.with_ai(ai, heavy),
        Some(false) => {}
    }
}

impl Crews {
    /// What waits begun, wherever nothing before it in its lane goes on.
    pub(super) fn goes_on(&mut self, app: &mut App) {
        let Some(engine) = self.engine.clone() else { return };
        let mut waits = std::mem::take(&mut self.next);
        while let Some((lane, job)) = waits.pop_front() {
            let before = |(of, _): &(String, Job)| *of == lane;
            if self.next.iter().any(before) || self.doing.iter().any(|(of, _)| *of == lane) {
                self.next.push_back((lane, job));
                continue;
            }
            let engine = engine.clone();
            match Work::begin(&lane, app.waker.clone(), move |_, tell| tell.say(job(&*engine))) {
                Ok(work) => self.doing.push((lane, work)),
                Err(why) => app.note(why),
            }
        }
    }

    /// What came of what was begun away from the window.
    fn came(&mut self, app: &mut App) -> bool {
        let mut any = false;
        self.doing.retain(|(_, work)| {
            loop {
                match work.next() {
                    Some(Came::Found(said)) => {
                        any = true;
                        if let Some(words) = said {
                            app.note(words);
                        }
                    }
                    Some(Came::Died(why)) => {
                        any = true;
                        app.failed(format!("That could not be done: {why}"));
                    }
                    Some(Came::Over) => {
                        // What it did may be in a file that is on show.
                        self.beat.changed();
                        return false;
                    }
                    None => return true,
                }
            }
        });
        self.goes_on(app);
        let came = self.reading.as_ref().and_then(|(.., work)| work.next());
        if let Some(came) = came
            && let Some((id, at, _)) = self.reading.take()
        {
            any = true;
            // One that broke down is not read again until something is another: it would break down at every tick.
            let read = if let Came::Found(read) = came { read } else { Read::default() };
            self.read = Read { of: Some((id, at)), ..read };
        }
        any
    }

    /// The review of the conversation `on` read again where it is another than what was read.
    fn reads(&mut self, app: &App, engine: &Arc<dyn Engine>, on: Option<String>) {
        let Some(id) = on else {
            self.read = Read::default();
            self.reading = None;
            return;
        };
        let now = (id, engine.reviewed());
        if self.read.of.as_ref().is_some_and(|(id, _)| *id != now.0) {
            // Never another conversation's under this one.
            self.read = Read::default();
        }
        let being = self.reading.as_ref().is_some_and(|(id, at, _)| *id == now.0 && *at == now.1);
        if being || self.read.of.as_ref() == Some(&now) {
            return;
        }
        let (engine, conversation) = (engine.clone(), now.0.clone());
        let work = Work::begin(REVIEW, app.waker.clone(), move |_, tell| {
            tell.say(Read {
                of: None,
                writes: engine.writes(&conversation),
                elsewhere: engine.elsewhere(&conversation),
                cleared: engine.cleared(&conversation),
            });
        });
        match work {
            Ok(work) => self.reading = Some((now.0, now.1, work)),
            Err(_) => self.read.of = Some(now),
        }
    }
}

/// Every wish so far granted. Whether there was any.
fn grants(app: &mut App) -> bool {
    let mut any = false;
    while let Some(wish) = app.held::<Crews>().and_then(|crews| crews.wishes.next()) {
        any = true;
        match wish {
            Wish::Fresh(to) => {
                let begun = app.with(|ai: &mut AiState, app| {
                    if !ai.may_leave(app) {
                        return Err("Wait for the answer under way.".to_string());
                    }
                    ai.begins_crew(app).ok_or_else(|| "Set up a connection first.".to_string())
                });
                tells(app);
                let _ = to.send(begun);
            }
            Wish::Say { conversation, words, by, on: began, plan, to } => {
                let says = |app: &mut App| {
                    app.with(|ai: &mut AiState, app| {
                        // On another connection than the one in use, what is said begins another conversation.
                        let on = ai.connection(app).map(|c| c.id);
                        let there =
                            ai.session().is_some_and(|s| s.id == conversation && s.connection == on) && !ai.running();
                        // Beside the panel both are the conversation's own word: a swarm's began on what this device knows of it.
                        let its = began.is_empty() || on.as_ref() == Some(&began);
                        if !there || !its {
                            return false;
                        }
                        if let Some(plan) = plan {
                            ai.todos = plan;
                        }
                        // Said, and refused as it began, nobody answers it.
                        ai.says(app, &words, &by) && ai.running()
                    })
                };
                let said = if apart::is(app, &conversation) {
                    apart::within(app, &conversation, says) == Some(true)
                } else {
                    says(app)
                };
                tells(app);
                let _ = to.send(said);
            }
            Wish::Confirm { title, detail, action, to, gone } => {
                let asked = Asked::Confirm { title, detail, action, whole: String::new() };
                app.with(|host: &mut Host, app| host.confirms(app, asked, to, gone));
            }
            Wish::Note(words) => app.note(words),
            Wish::Does(what) => what(app),
            Wish::Propose(proposal) => start::open(app, Some(proposal)),
        }
    }
    any
}

#[cfg(test)]
mod tests {
    use neue_core::ai::chat::AiSession;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;

    use super::{Crews, grants};
    use crate::ai::{AiState, apart};
    use crate::builder::BuilderState;
    use crate::faces::Faces;
    use crate::shell::App;

    /// A night taken up again beside the panel was looked for before the window's next tick had told of it, and ended there: its
    /// conversation was in no panel and beside none.
    #[test]
    fn whoever_asked_sees_what_it_came_to_before_the_next_tick() {
        let builder = BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(builder, Faces::new());
        let wishes = app.with(|crews: &mut Crews, _| crews.wishes.clone());
        let asks = wishes.clone();
        let asked = std::thread::spawn(move || {
            asks.does(|app| {
                let mut own = AiState::default();
                own.show(Some(AiSession::new("night")));
                apart::stands_beside(app, own);
            });
        });
        // Granted, and no tick after it.
        while !grants(&mut app) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        asked.join().expect("answered");
        let beside: Vec<String> = wishes.seen().aside.into_iter().map(|(panel, _)| panel.conversation).collect();
        assert_eq!(beside, ["night"]);
    }
}
