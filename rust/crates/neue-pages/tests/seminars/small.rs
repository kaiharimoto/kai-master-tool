//! What a small mistake in the seminars' files would cost a person, and no other test noticed (`tools/mistakes`).

use super::*;

fn goes() -> String {
    format!("seminar-audio/{DECK}/s1.goes")
}

fn names(root: &DataRoot, of: &str) -> Vec<String> {
    kept(root).into_keys().filter(|path| path.contains(of)).collect()
}

/// Written out to its end, before the window has heard of it: whether its sound is marked to go, as the person has it at that moment. The
/// window then lets it go, or keeps it and takes the mark away where they have changed their mind.
#[test]
fn a_sound_is_marked_to_go_before_its_text_is_whole_and_only_where_none_is_kept() {
    for (keeps, words, after) in [(false, true, false), (true, true, true), (false, false, false), (false, true, true)]
    {
        let desk = Desk::new(None);
        *desk.ear.lock().unwrap() = Ear::Ready;
        let mut w = window(&desk);
        w.hands.app.update_settings(|s| {
            s.ai.seminar.keep_audio = keeps;
            s.ai.seminar.language = "de".into();
        });
        spoken(&w, "s1", 20);
        if !words {
            let header = wav::header(16_000, 1, 640_000);
            puts(&root(&w), &format!("seminar-audio/{DECK}/s1.wav"), &[header.to_vec(), vec![0; 640_000]].concat());
        }
        writes_out(&mut w, "s1", false);
        let begun = Instant::now();
        while one(&root(&w), DECK).transcription.state != DONE {
            assert!(begun.elapsed() < Duration::from_mins(1), "never written out");
            std::thread::sleep(Duration::from_millis(2));
        }
        let s = one(&root(&w), DECK);
        assert_eq!((s.transcription.language.as_str(), s.transcription.at), ("de", desk.now()));
        let said: Vec<String> = desk.asked.lock().unwrap().iter().map(|a| a.2.clone()).collect();
        assert!(said.iter().all(|language| language == "de") && said.is_empty() != words);
        let mark = root(&w).read(&goes()).ok().map(|mark| String::from_utf8(mark).unwrap());
        assert_eq!(mark, (!keeps && words).then(|| s.transcription.at.to_string()));
        w.hands.app.update_settings(|s| s.ai.seminar.keep_audio = after);
        quiet(&mut w);
        assert_eq!(has(&root(&w), &seminar::audio(DECK, "s1")), after || !words, "{keeps} {words} {after}");
        assert!(!has(&root(&w), &goes()));
    }
}

/// A recording as the microphone made it is made small first, and a sound that is no such thing is not read.
#[test]
fn a_recording_is_made_small_before_it_is_read_and_no_other_sound_is() {
    let desk = Desk::new(None);
    *desk.ear.lock().unwrap() = Ear::Ready;
    let mut w = window(&desk);
    spoken(&w, "s1", 2);
    let kept = seminar::audio(DECK, "s1");
    for (rate, channels) in [(8_000, 1), (16_000, 2)] {
        puts(&root(&w), &kept, &sound(rate, channels, 32_000, 64_000 * i64::from(channels)));
        writes_out(&mut w, "s1", false);
        quiet(&mut w);
        assert!(note(&mut w).contains("No sound is kept for this seminar"), "{rate} {channels}");
    }
    assert!(desk.asked.lock().unwrap().is_empty());
    root(&w).remove_file(&kept).unwrap();
    puts(&root(&w), &raw_of(&kept), &sound(48_000, 1, 96_000, 0));
    writes_out(&mut w, "s1", false);
    quiet(&mut w);
    assert_eq!(one(&root(&w), DECK).transcription.state, DONE);
    assert!(has(&root(&w), &kept) && !has(&root(&w), &raw_of(&kept)));
}

/// What looks after the files passes by the one that is being recorded, and no more once it has stopped.
#[test]
fn the_files_are_looked_after_round_the_one_that_records() {
    let desk = Desk::new(Some(voice()));
    let mut w = records(&desk);
    let files = Arc::clone(its(&w).files().unwrap());
    // Paused, its text is there, its copy and its recording beside it.
    with(&mut w, Seminars::pause);
    files.recover();
    files.sweep();
    assert!(working(&w).is_some() && raw(&w).is_some_and(|long| long > 44));
    with(&mut w, Seminars::stop);
    until(&mut w, "the word", |w| w.said().iter().any(|said| said.starts_with("Seminar kept")));
    assert_eq!(names(&root(&w), "seminar-audio").len(), 1);
    root(&w).remove_file(&format!("ai/seminars/{DECK}/s{BEGAN}.json")).unwrap();
    files.sweep();
    assert!(kept(&root(&w)).is_empty(), "{:?}", kept(&root(&w)));
}

/// As the app opens: a sound whose text is gone goes, half written marks and copies with it, and the half of a copy that stands alone is none.
#[test]
fn what_is_nobodys_goes_as_the_app_opens() {
    let mut w = window(&Desk::new(None));
    until(&mut w, "the first look", |w| its(w).changed > 0);
    root(&w).create_dir("ai/seminars").unwrap();
    let at = |name: &str| format!("seminar-audio/{DECK}/{name}");
    for name in ["gone.wav", "s1.goes.writing-1-1.tmp", "s2.timeline.json.writing-1-2.tmp"] {
        puts(&root(&w), &at(name), b"half");
    }
    // One whose copy waits for the next start, half written as it was put in place, keeps its sound for it.
    puts(&root(&w), &at("s3.wav"), b"a voice");
    puts(&root(&w), &at(".s3.timeline.json.tmp/in-the-way"), b"x");
    let before = its(&w).changed;
    seminars::opened_by(&mut w.hands.app, Desk::new(None));
    until(&mut w, "what was left looked after", |w| its(w).changed > before);
    assert_eq!(names(&root(&w), DECK), [at(".s3.timeline.json.tmp/in-the-way"), at("s3.wav")]);
}

/// Where on the seminar's clock its sound begins, which microphone is asked for, and that what was wrong with the last is not said of this.
#[test]
fn a_sound_begins_where_the_microphone_was_open() {
    let deaf = Desk::new(None);
    let mut w = window(&deaf);
    with(&mut w, Seminars::start);
    until(&mut w, "the word", |w| its(w).trouble.is_some());
    with(&mut w, Seminars::stop);
    let desk = Desk::new(Some(voice()));
    desk.slow.store(1_700, Ordering::SeqCst);
    desk.pass(5_000);
    w.hands.app.update_settings(|s| s.record.microphone = Some("The lamp's".into()));
    seminars::opened_by(&mut w.hands.app, Arc::clone(&desk) as Arc<dyn Ways>);
    with(&mut w, Seminars::start);
    assert!(its(&w).trouble.is_none());
    until(&mut w, "the sound", |w| raw(w).is_some_and(|long| long > 44));
    with(&mut w, Seminars::stop);
    let s = its(&w).files().unwrap().read(DECK, &format!("s{}", BEGAN + 5_000)).expect("kept");
    assert_eq!(s.sound_from, 1_700);
    assert_eq!(*desk.chosen.lock().unwrap(), [Some("The lamp's".to_string())]);
}

/// What was open before the seminar began is nothing the person did in it, and the last thing they do before Stop is.
#[test]
fn a_seminar_holds_what_was_done_in_it_from_its_first_moment_to_its_last() {
    let desk = Desk::new(None);
    let (mut w, cards) = (window(&desk), cards());
    does(&mut w, &cards, &json!({ "read": 2 }));
    does(&mut w, &cards, &json!({ "pick": 1 }));
    with(&mut w, Seminars::start);
    until(&mut w, "the word", |w| its(w).trouble.is_some());
    desk.pass(100);
    w.settled();
    desk.pass(100);
    does(&mut w, &cards, &json!({ "add": 1, "to": "MAIN" }));
    with(&mut w, Seminars::stop);
    let events = one(&root(&w), DECK).events;
    let did: Vec<(i64, &str)> = events.iter().map(|e| (e.at, e.kind.as_str())).collect();
    assert_eq!(did, [(200, seminar::DECK_EDIT)], "{events:?}");
}

/// The duel's last moves are kept as the app closes on it; and one that was dealt and never played is kept nowhere.
#[test]
fn a_duel_is_kept_to_its_last_move_as_the_app_closes() {
    let taught = fixture("asked.json")["taught"].as_array().unwrap().clone();
    let deal = taught.iter().find(|step| step["deal"].is_object()).unwrap();
    for plays in [true, false] {
        let desk = Desk::new(None);
        let (mut w, cards) = (window(&desk), cards());
        with(&mut w, Seminars::start);
        does(&mut w, &cards, deal);
        w.settled();
        if plays {
            does(&mut w, &cards, &json!({ "act": { "t": "phase", "phase": "MAIN1" }, "by": 0 }));
            w.settled();
        }
        assert!(seminars::shut(&mut w.hands.app));
        let logs = names(&root(&w), ".duels/");
        assert_eq!(logs.len(), usize::from(plays), "{logs:?}");
        if plays {
            assert!(String::from_utf8(root(&w).read(&logs[0]).unwrap()).unwrap().contains("MAIN1"));
        }
    }
}

/// A deck deleted while a seminar of it is written out, or has just stopped: nothing of either is there again.
#[test]
fn nothing_of_a_deleted_decks_seminar_comes_back() {
    let desk = Desk::new(Some(voice()));
    *desk.ear.lock().unwrap() = Ear::Ready;
    let mut w = records(&desk);
    spoken(&w, "old", 60);
    desk.taken.store(true, Ordering::SeqCst);
    writes_out(&mut w, "old", false);
    until(&mut w, "it begun", |w| its(w).listening().is_some_and(|at| at.total > 0));
    with(&mut w, Seminars::stop);
    let before = its(&w).changed;
    library::delete(&mut w.hands.app, DECK).expect("deleted");
    assert!(its(&w).listening().is_none() && its(&w).changed > before);
    desk.taken.store(false, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(700));
    w.settled();
    assert!(kept(&root(&w)).is_empty(), "{:?}", kept(&root(&w)));
    assert!(!w.said().iter().any(|said| said.starts_with("Seminar kept")));
}

/// What is still being written of each, for the list, which offers nothing of it meanwhile; and one is written out at a time.
#[test]
fn the_list_knows_what_is_still_being_written() {
    let desk = Desk::new(Some(voice()));
    *desk.ear.lock().unwrap() = Ear::Ready;
    let mut w = records(&desk);
    let id = format!("s{BEGAN}");
    spoken(&w, "a", 60);
    spoken(&w, "b", 60);
    desk.taken.store(true, Ordering::SeqCst);
    writes_out(&mut w, "a", false);
    until(&mut w, "it begun", |w| its(w).listening().is_some_and(|at| at.total > 0));
    writes_out(&mut w, "b", false);
    assert_eq!(its(&w).listening().map(|at| at.id.as_str()), Some("a"));
    let on = |w: &Window, id: &str| its(w).works_on(DECK, id);
    assert_eq!([on(&w, &id), on(&w, "a"), on(&w, "b")], [true, true, false]);
    with(&mut w, Seminars::stop);
    assert!(on(&w, &id), "its sound is still being kept");
    until(&mut w, "the word", |w| w.said().iter().any(|said| said.starts_with("Seminar kept")));
    assert!(!on(&w, &id));
    // Another deleted meanwhile leaves the reading of this one alone.
    with(&mut w, |s, app| s.delete(app, DECK, "b", false));
    assert_eq!(its(&w).listening().map(|at| at.id.as_str()), Some("a"));
    with(&mut w, |s, _| s.stop_transcribing());
    quiet(&mut w);
    assert!(!on(&w, "a"));
}

/// One deleted is never written again, by whoever still holds it, and its id is no other's; and a deletion is said to be done only where all is gone.
#[test]
fn what_is_deleted_stays_so_and_is_said_only_when_it_is() {
    let desk = Desk::new(None);
    let mut w = window(&desk);
    // A later note takes the place of an earlier one: each has said all it will.
    let taught = |w: &mut Window| {
        with(w, Seminars::start);
        until(w, "the word", |w| its(w).trouble.is_some());
        with(w, Seminars::stop);
        until(w, "its end", |w| {
            !its(w).works_on(DECK, &format!("s{BEGAN}")) && w.said().iter().any(|s| s.starts_with("Seminar kept"))
        });
    };
    taught(&mut w);
    let id = format!("s{BEGAN}");
    with(&mut w, |s, app| s.delete(app, DECK, &id, false));
    until(&mut w, "the word", |w| w.said().iter().any(|said| said == "Seminar deleted"));
    taught(&mut w);
    assert_eq!(names(&root(&w), DECK), [format!("ai/seminars/{DECK}/{id}-1.json")], "never under the same id");
    spoken(&w, "s1", 1);
    root(&w).remove_file(&seminar::audio(DECK, "s1")).unwrap();
    puts(&root(&w), &format!("{}/in-the-way", seminar::audio(DECK, "s1")), b"x");
    with(&mut w, |s, app| s.delete(app, DECK, "s1", false));
    until(&mut w, "the word", |w| w.said().iter().any(|said| said == "The seminar could not be deleted"));
}

/// Only what stands in its deck's folder is a seminar.
#[test]
fn a_text_elsewhere_is_no_seminar_and_a_time_is_said_whole() {
    let w = window(&Desk::new(None));
    let s = spoken(&w, "s1", 1);
    for path in [
        "ai/seminars/loose.json".to_string(),
        format!("ai/seminars/{DECK}/deep/s2.json"),
        format!("ai/seminars/{DECK}/s3.txt"),
    ] {
        puts(&root(&w), &path, written(&s).as_bytes());
    }
    assert_eq!(listed(&w).len(), 1);
    assert_eq!([3_599_000, 3_600_000].map(seminars::clock), ["59:59", "1:00:00"]);
    assert_eq!([0, 1].map(|at| seminars::day(at, |_| 0)), ["", "1970-01-01"]);
}
