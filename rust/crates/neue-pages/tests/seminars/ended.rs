//! A seminar, and the app ended at any moment of it.

use super::*;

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
