//! A seminar from *Record* until it is written out, and the app ended at any moment of it: what the person did is there but for what came
//! since the working copy was last written, what they said but for the last second, nothing stands twice, and nobody's voice is left
//! where the person keeps none.
//!
//! The app is ended as the system kills one: the files as they are at that moment are all that the next one has. (What a computer that
//! loses its power had not yet put on its disk is not tried.)

use super::*;

/// How long what the person does may be on its way to the disk (`SAVE_MS`), and a look.
const ON_ITS_WAY: i64 = 21_000;

/// A tenth of a second, so that minutes of the clock are a few megabytes.
fn murmur() -> Vec<i16> {
    voice().into_iter().take(480).collect()
}

fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for file in std::fs::read_dir(from).expect("a folder").flatten() {
        // One half written is another app's from then on.
        let own = format!(".writing-{}-", std::process::id());
        let name = file.file_name().to_string_lossy().replace(&own, ".writing-1-");
        let (from, to) = (file.path(), to.join(name));
        if from.is_dir() {
            copied(&from, &to);
        } else {
            // One put in place meanwhile is there under its own name.
            let _ = std::fs::copy(&from, &to);
        }
    }
}

/// What the disk held when the app ended.
struct Left {
    called: String,
    dir: tempfile::TempDir,
    /// The seminar's clock then; the whole of it once it was stopped.
    at: i64,
    /// The duels played by then, and when each was last played at.
    played: BTreeMap<String, i64>,
}

impl Left {
    fn of(w: &Window, called: &str, at: i64, played: &BTreeMap<String, i64>) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        // The folder is the app's own before anything is put in it.
        DataRoot::open_at(&dir.path().join("data")).expect("the app's folder");
        for of in ["ai/seminars", "seminar-audio"] {
            let from = root(w).file_path(of).expect("inside");
            if from.is_dir() {
                copied(&from, &dir.path().join("data").join(of));
            }
        }
        Self { called: called.into(), dir, at, played: played.clone() }
    }

    /// The next app, opened on it, once it has looked after what the last one left.
    fn opened(&self, desk: &Arc<Desk>) -> Window {
        let mut w = window(&Desk::new(None));
        until(&mut w, "the first look", |w| its(w).changed > 0);
        w.hands.app.folder = Some(DataRoot::open_at(&self.dir.path().join("data")).expect("the app's folder"));
        let before = its(&w).changed;
        seminars::opened_by(&mut w.hands.app, Arc::clone(desk) as Arc<dyn Ways>);
        until(&mut w, "what was left looked after", |w| its(w).changed > before);
        w
    }

    /// What is wrong with what the next app makes of it, beside the seminar as it was in the end.
    fn lost(&self, whole: &Seminar) -> Vec<String> {
        let desk = Desk::new(None);
        *desk.ear.lock().unwrap() = Ear::Ready;
        let mut wrong = Vec::new();
        let raw = size_of(&self.dir.path().join("data"), ".raw.wav");
        let mut w = self.opened(&desk);
        let files = || kept(&root(&w)).into_keys().collect::<Vec<_>>();
        let (named, left) = (Path::new(&whole.id), files());
        let own = |end: &str| format!("seminar-audio/{DECK}/{}{end}", named.display());
        for path in &left {
            let text = path == &format!("ai/seminars/{DECK}/{}.json", whole.id);
            if !(text || *path == own(".wav") || path.starts_with(&own(".duels/"))) {
                wrong.push(format!("left behind: {path}"));
            }
        }
        let kept = listed(&w);
        let [entry] = &kept[..] else { return vec![format!("{} seminars", kept.len())] };
        let mut did = entry.seminar.events.clone();
        if seminar_recovery::interrupted(&entry.seminar) {
            did.pop();
        }
        if did != whole.events[..did.len().min(whole.events.len())] {
            wrong.push("what was done is told otherwise".into());
        }
        let before = whole.events.iter().filter(|e| e.at < self.at - ON_ITS_WAY).count();
        if did.len() < before {
            wrong.push(format!("{} things done, and {before} before the last look", did.len()));
        }
        if let Some(raw) = raw.filter(|raw| *raw > 44)
            && entry.sound.saturating_sub(44) < (raw - 44) / 6 * 2 - 2
        {
            wrong.push(format!("{} bytes of sound of {raw}", entry.sound));
        }
        let lost = self.played.iter().filter(|(id, at)| **at < self.at - ON_ITS_WAY && !entry.duels.contains(id));
        wrong.extend(lost.map(|(id, at)| format!("{id} of {at} is not kept")));
        // The person has it written out, and keeps no sound.
        w.hands.app.update_settings(|s| s.ai.seminar.keep_audio = false);
        if raw.is_some_and(|raw| raw > 4_000) {
            writes_out(&mut w, &whole.id, false);
            quiet(&mut w);
            let s = one(&root(&w), DECK);
            if s.transcription.state != DONE || s.speech.is_empty() || s.events != entry.seminar.events {
                wrong.push(format!("written out: {:?}, {} lines", s.transcription, s.speech.len()));
            }
            wrong.extend(
                self::kept(&root(&w)).into_keys().filter(|path| a_sound(path)).map(|path| format!("a voice: {path}")),
            );
        }
        wrong.into_iter().map(|what| format!("{}: {what}", self.called)).collect()
    }
}

fn size_of(data: &Path, end: &str) -> Option<u64> {
    let dir = std::fs::read_dir(data.join("seminar-audio").join(DECK)).ok()?;
    let file = dir.flatten().find(|file| file.file_name().to_string_lossy().ends_with(end))?;
    Some(file.metadata().ok()?.len())
}

#[test]
fn a_seminar_is_there_wherever_the_app_was_ended() {
    let desk = Desk::new(Some(murmur()));
    let mut w = records(&desk);
    let (cards, mut played) = (cards(), BTreeMap::new());
    let mut left = vec![Left::of(&w, "begun", 0, &played)];
    let taught = fixture("asked.json")["taught"].as_array().unwrap().clone();
    let mut duel = None;
    for (n, step) in taught.iter().enumerate() {
        does(&mut w, &cards, step);
        w.settled();
        if let Some(id) = step["deal"]["id"].as_str() {
            duel = Some(id.to_string());
        }
        if let Some(id) = duel.as_ref().filter(|_| step["act"].is_object()) {
            played.insert(id.clone(), its(&w).elapsed());
        }
        for second in 0..3 {
            desk.pass(1_000);
            w.settled();
            if second == n % 3 {
                left.push(Left::of(&w, &format!("step {n}, second {second}"), its(&w).elapsed(), &played));
            }
        }
    }
    for second in 0..30 {
        desk.pass(1_000);
        w.settled();
        left.push(Left::of(&w, &format!("second {second} after"), its(&w).elapsed(), &played));
    }
    with(&mut w, Seminars::stop);
    let whole = one(&root(&w), DECK);
    left.push(Left::of(&w, "stopped", whole.duration_ms, &played));
    until(&mut w, "the word", |w| w.said().iter().any(|said| said.starts_with("Seminar kept")));
    left.push(Left::of(&w, "kept", whole.duration_ms, &played));
    // As its sound is made small: its text is written, its working copy is gone, and the recording still stands.
    for half in ["part", "whole"] {
        let of = Left::of(&w, &format!("made small, {half}"), whole.duration_ms, &played);
        let kept = of.dir.path().join("data").join(seminar::audio(DECK, &whole.id));
        let small = std::fs::read(&kept).expect("its sound");
        let frames = i64::try_from((small.len() - 44) / 2 * 3).unwrap();
        std::fs::write(kept.with_extension("raw.wav"), sound(48_000, 1, frames, 0)).expect("written");
        if half == "part" {
            std::fs::remove_file(&kept).expect("removed");
            std::fs::write(kept.with_extension("wav.part"), &small[..small.len() / 2]).expect("written");
        }
        left.push(of);
    }
    let (next, wrong) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|all| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from).min(4) {
            all.spawn(|| {
                while let Some(left) = left.get(next.fetch_add(1, Ordering::SeqCst)) {
                    wrong.lock().unwrap().extend(left.lost(&whole));
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{} moments, {} wrong\n{}", left.len(), wrong.len(), wrong.join("\n"));
}

/// While it is written out: no more is read again than the windows since it was last kept, no line stands twice, and the voice goes.
#[test]
fn a_reading_goes_on_wherever_the_app_was_ended() {
    let most = 19;
    let goes = |ends: usize| {
        let desk = Desk::new(None);
        *desk.ear.lock().unwrap() = Ear::Ready;
        desk.taken_after.store(ends, Ordering::SeqCst);
        let mut w = window(&desk);
        w.hands.app.update_settings(|s| s.ai.seminar.keep_audio = false);
        let s = spoken(&w, "s1", 460);
        writes_out(&mut w, "s1", false);
        if ends > most {
            quiet(&mut w);
            return (
                one(&root(&w), DECK),
                desk.asked.lock().unwrap().len(),
                kept(&root(&w)).into_keys().collect::<Vec<_>>(),
            );
        }
        until(&mut w, "the windows", |w| its(w).listening().is_none_or(|at| at.done / 25_000 >= ends.min(18) as i64));
        let left = Left::of(&w, "read", 0, &BTreeMap::new());
        desk.taken.store(false, Ordering::SeqCst);
        let next = Desk::new(None);
        *next.ear.lock().unwrap() = Ear::Ready;
        let mut w = left.opened(&next);
        w.hands.app.update_settings(|s| s.ai.seminar.keep_audio = false);
        writes_out(&mut w, &s.id, false);
        quiet(&mut w);
        let asked = ends + next.asked.lock().unwrap().len();
        (one(&root(&w), DECK), asked, kept(&root(&w)).into_keys().collect::<Vec<_>>())
    };
    let (whole, asked, left) = goes(usize::MAX);
    assert_eq!((whole.speech.len(), asked, left.clone()), (most, most, vec![format!("ai/seminars/{DECK}/s1.json")]));
    let places = |s: &Seminar| s.speech.iter().map(|l| (l.from, l.to)).collect::<Vec<_>>();
    for ends in [1, 7, 8, 9, 16, 18, most] {
        let (s, asked, files) = goes(ends);
        assert_eq!(files, left, "ended after {ends}");
        assert_eq!(places(&s), places(&whole), "ended after {ends}");
        assert!(asked < most + 8, "ended after {ends}, {asked} were read");
    }
}

/// The app closed, or the reading stopped, while the last window is read: it is written out, and the person who keeps no sound keeps none.
#[test]
fn a_voice_goes_though_the_app_closes_on_the_last_window() {
    for closes in [true, false] {
        for keeps in [true, false] {
            let desk = Desk::new(None);
            *desk.ear.lock().unwrap() = Ear::Ready;
            let mut w = window(&desk);
            w.hands.app.update_settings(|s| s.ai.seminar.keep_audio = keeps);
            spoken(&w, "s1", 30);
            // The model is held at its answer until the app has asked the reading to stop.
            let held = desk.asked.lock().unwrap();
            writes_out(&mut w, "s1", false);
            until(&mut w, "it begun", |w| its(w).listening().is_some_and(|at| at.total > 0));
            desk.holds.store(true, Ordering::SeqCst);
            drop(held);
            until(&mut w, "the last window", |_| desk.asked.lock().unwrap().len() == 2);
            let lets_go = Arc::clone(&desk);
            let soon = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                lets_go.holds.store(false, Ordering::SeqCst);
            });
            if closes {
                seminars::shut(&mut w.hands.app);
            } else {
                with(&mut w, |s, _| s.stop_transcribing());
                quiet(&mut w);
            }
            soon.join().unwrap();
            assert_eq!(one(&root(&w), DECK).transcription.state, DONE);
            assert_eq!(has(&root(&w), &seminar::audio(DECK, "s1")), keeps, "closes {closes}");
        }
    }
}

/// Ended between the last line written and the sound gone: it goes at the next start by the mark alone, which is made before that line.
#[test]
fn a_voice_that_was_to_go_goes_at_the_next_start() {
    // What the mark says, where there is one; how far its seminar is written out; and whether its sound stays.
    for (mark, state, stays) in
        [(Some("7"), DONE, false), (None, DONE, true), (Some("6"), DONE, true), (Some("7"), PARTIAL, true)]
    {
        let mut w = window(&Desk::new(None));
        until(&mut w, "the first look", |w| its(w).changed > 0);
        // A sound kept before the setting was turned off is the person's.
        w.hands.app.update_settings(|s| s.ai.seminar.keep_audio = false);
        let mut s = spoken(&w, "s1", 2);
        s.speech = vec![said::stored(&json!({ "from": 300, "to": 400, "text": "One" }).to_string())];
        (s.transcription.state, s.transcription.at) = (state.into(), 7);
        puts(&root(&w), &format!("ai/seminars/{DECK}/s1.json"), written(&s).as_bytes());
        if let Some(mark) = mark {
            puts(&root(&w), &format!("seminar-audio/{DECK}/s1.goes"), mark.as_bytes());
        }
        let before = its(&w).changed;
        seminars::opened_by(&mut w.hands.app, Desk::new(None));
        until(&mut w, "what was left looked after", |w| its(w).changed > before);
        assert_eq!(has(&root(&w), &seminar::audio(DECK, "s1")), stays, "{mark:?} {state}");
        assert!(!has(&root(&w), &format!("seminar-audio/{DECK}/s1.goes")) && one(&root(&w), DECK) == s);
    }
}
