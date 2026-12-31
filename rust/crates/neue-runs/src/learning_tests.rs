//! A study, an exam and a sleep of one deck, one at a time, and a study as a crew's task, over the app's own crews.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_net::live::Stop;
use neue_pages::ai::crews::learns::{Learns, Studied, Works};
use neue_pages::ai::crews::{self, Engine, Wishes};
use neue_pages::desk::Input;
use neue_profile::{DataRoot, Scratch};
use neue_store::secrets::Secrets;

use super::{Learning, ends_with};
use crate::crews::Runs;
use crate::talk;

struct Room {
    host: Host,
    runs: Arc<Runs>,
    learns: Arc<dyn Learns>,
    _folder: Scratch,
}

fn room(as_crew: bool) -> Room {
    let folder = DataRoot::scratch().expect("a folder");
    let root = folder.root().clone();
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
    host.app.update_settings(|s| {
        s.ai.enabled = true;
        s.ai.study_as_crew = as_crew;
    });
    let runs = talk::answers(&mut host.app, root.clone(), Secrets::new(root, None), &crate::Place::desk());
    host.dispatch(Input::Tick);
    let learns = crews::learns(&host.app).expect("held here");
    Room { host, runs, learns, _folder: folder }
}

const NEVER: Duration = Duration::from_secs(20);

/// While one holds what is learned of a deck another waits for it, by whatever name, and another deck's never does.
#[test]
fn a_deck_is_studied_sat_and_slept_on_one_at_a_time() {
    for as_crew in [false, true] {
        let room = room(as_crew);
        let until = ends_with(&Stop::new());
        let exam = room.learns.sits("c-1", "deck-1").expect("nothing holds it");
        let waits = room.learns.studies("c-1", "Made up", "deck-1", &until, Box::new(|_| panic!("beside its exam")));
        assert!(matches!(&waits, Studied::Waits(why) if !why.is_empty()), "{waits:?}");
        assert_eq!(room.learns.studies("c-2", "", "deck-2", &until, Box::new(|_| Ok(()))), Studied::Ran);
        for (course, deck) in [("c-1", "deck-1"), ("c-1", "deck-9"), ("c-9", "deck-1")] {
            let twice = room.learns.sits(course, deck).expect_err("one exam of a course, and of a deck, at a time");
            assert_eq!(twice, "an exam of this course or its deck is going already");
        }
        drop(room.learns.sits("c-9", "deck-9").expect("another course, of another deck"));
        drop(exam);
        let (learns, inside) = (room.learns.clone(), Arc::new(Mutex::new(None)));
        let (seen, sleeps) = (inside.clone(), crews::sleeps(&room.host.app).expect("here"));
        let body = Box::new(move |_: Works| {
            // Nor beside itself: the same course by the same name is another study of it.
            let own = learns.studies("c-1", "", "deck-1", &ends_with(&Stop::new()), Box::new(|_| panic!("twice")));
            assert!(
                matches!(&own, Studied::Waits(why) if why == "a course study of this course or its deck is going already"),
                "{own:?}"
            );
            *seen.lock().expect("held") = learns.sits("c-1", "deck-1").err().zip(sleeps.light("deck-1").err());
            Err("The page did not load.".to_string())
        });
        let ran = room.learns.studies("c-1", "Made up", "deck-1", &until, body);
        assert!(matches!(&ran, Studied::Failed(why) if why.contains("The page did not load.")), "{ran:?}");
        let (_, sleep) = inside.lock().expect("held").clone().expect("the exam and the sleep wait for the study");
        assert!(sleep.starts_with("A course study is working on this deck"), "{sleep}");
        // It broke off, and holds nothing.
        drop(room.learns.sits("c-1", "deck-1").expect("let go of"));
    }
}

/// With the switch on it is one task of a crew of its own: its calls say so, and its Stop there ends it. Off, it is nobody's.
#[test]
fn a_study_is_a_crew_s_task_only_where_the_person_said_so() {
    for as_crew in [true, false] {
        let room = room(as_crew);
        let (told, tells) = channel();
        let (learns, stop) = (room.learns.clone(), Stop::new());
        let own = stop.clone();
        let body = Box::new(move |works: Works| {
            let ended = Arc::new(AtomicBool::new(false));
            let (heard, rings) = channel();
            let of = ended.clone();
            let _held = (works.until)(Box::new(move || {
                of.store(true, Ordering::SeqCst);
                let _ = heard.send(());
            }));
            told.send(works.agent.map(|agent| (agent.crew, agent.role.name, agent.mode))).expect("heard");
            let _ = rings.recv_timeout(NEVER);
            if ended.load(Ordering::SeqCst) { Err("Stopped.".to_string()) } else { Ok(()) }
        });
        let study = thread::Builder::new()
            .name("a study's".into())
            .spawn(move || learns.studies("c-1", "Made up", "deck-1", &ends_with(&own), body))
            .expect("a thread");
        let agent = tells.recv_timeout(NEVER).expect("it works");
        assert_eq!(agent.is_some(), as_crew);
        if let Some((crew, role, mode)) = agent {
            assert_eq!((role.as_str(), mode.as_str()), ("student", "course"));
            room.runs.crews().settle();
            assert_eq!(crews::at_work(&room.host.app), [format!("swarm {crew}: 1 task at work")]);
            room.runs.stop(&crew);
        } else {
            assert!(crews::at_work(&room.host.app).is_empty());
            stop.stop();
        }
        // From its crew nobody has kept how the course stands: the words it is put on hold with. By its own stop, somebody has.
        let ended = study.join().expect("ended");
        let from_its_crew = Studied::Failed("The study was stopped from its swarm.".to_string());
        assert_eq!(ended, if as_crew { from_its_crew } else { Studied::Stopped });
        drop(room.learns.sits("c-1", "deck-1").expect("let go of"));
    }
}

/// Sleep and Heavy Swarm ask what learns about a deck: an exam is not a study, and neither is another deck's.
#[test]
fn what_learns_about_a_deck_is_known_while_it_does() {
    let room = room(false);
    let learning = Learning::new(room.runs.crews().clone(), Wishes::default());
    let of = |deck: &str| (learning.sits_on(deck), learning.studies_on(deck));
    assert_eq!(of("deck-1"), (false, false));
    let exam = learning.sits("c-1", "deck-1").expect("nothing holds it");
    assert_eq!((of("deck-1"), of("deck-2")), ((true, false), (false, false)));
    drop(exam);
    assert_eq!(of("deck-1"), (false, false));
    let (own, seen) = (learning.clone(), Arc::new(Mutex::new(None)));
    let during = seen.clone();
    let body = Box::new(move |_: Works| {
        *during.lock().expect("held") = Some((own.sits_on("deck-1"), own.studies_on("deck-1")));
        assert!(!own.studies_on("deck-2"), "another deck's is not studied");
        Ok(())
    });
    assert_eq!(learning.studies("c-1", "", "deck-1", &ends_with(&Stop::new()), body), Studied::Ran);
    assert_eq!(*seen.lock().expect("held"), Some((false, true)));
}
