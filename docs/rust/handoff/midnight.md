# Mends of tests that wait (B1450, B1451)

## A midnight falls into three (B1450)

31 December 2026. The Windows desk of rust.yml 52847380498 (on `c16f0b07f`) fell at midnight UTC in `a_study_cut_off_anywhere_goes_on_as_kotlins_does`: "cut at 3", six pages read where Kotlin read
six in one day, and here four of them on the new one. The app is right, and Kotlin's does the same: a new day begins a new count of pages.

**Proved** with a made-up clock (`tools/rewrite/walk_clock.c`, at its own pace): begun five seconds before a midnight the test falls in the same two files, and passes with none near. A scene's own clock
goes ahead of the computer's, so its midnight comes sooner: a first mend that asked the computer's clock alone still fell at three of six midnights. **The mend** plays a scene again where
its own day changed under it. Tried at twelve midnights, 1 to 75 seconds after the beginning: both tests pass each time.

**A third** came of trying every test program of the crates that build here across made-up midnights: `a_trial_is_run_as_kotlin_ran_it` (`tests/lab.rs`) adds up what the lab spent in the day, and fell at five of
five. Its scene is played again the same way, by the computer's own day, which is the only one it has. Tried at twelve midnights, 0.05 to 2.6 seconds after the beginning: it passes each time.

## More to write than five seconds hold (B1451)

The Intel Mac of the same run fell in `the_app_closed_waits_for_a_slow_save`: the app that closes waits five seconds for what is on its way to the disk (`CLOSING_MS`), as Kotlin's does, and the test gave it 32 MB, which that machine
had not written by then. **Proved** by holding the test to one processor beside others that want it: beside fourteen it passes in 6 seconds, beside forty it falls in the same line, twice of twice. **The mend** leaves the five
seconds alone and makes the conversation as long as the machine at hand writes within one; then one more word is said and the app closed, and that word has to be on the disk. It passes beside none, fourteen and forty, and with the waiting
taken out of the app it falls each time, seven of seven.

## Where they are

They are not on the line yet, on purpose. The whole runs before kai's week are on `237e67251`, and a change of a test there would ask for them all again, where nothing of the app differs.
They go in with the first commit after the week that changes code or tests. Until then a run whose *Test* step stands at 00:00 UTC is read with this in mind; the rule stays that a test that fell is a no for that commit.

```diff
diff --git a/rust/crates/neue-pages/tests/lab.rs b/rust/crates/neue-pages/tests/lab.rs
index 5372d797e..d2f4e1c7d 100644
--- a/rust/crates/neue-pages/tests/lab.rs
+++ b/rust/crates/neue-pages/tests/lab.rs
@@ -469,7 +469,9 @@ fn scene(given: &Value) -> Played {
     }))
 }
 
-fn play(cards: &CardIndex, given: &Value, kotlin: &[Value]) -> (Vec<Value>, BTreeMap<String, Value>) {
+/// A scene played, or nothing where a midnight fell into it: what a day has spent is counted by the day (B1450).
+fn play(cards: &CardIndex, given: &Value, kotlin: &[Value]) -> Option<(Vec<Value>, BTreeMap<String, Value>)> {
+    let begun = day(library::now());
     let played = scene(given);
     let mut w = opens(cards, &played);
     let mut held = 0;
@@ -499,6 +501,9 @@ fn play(cards: &CardIndex, given: &Value, kotlin: &[Value]) -> (Vec<Value>, BTre
         let said = said.map_or(Value::Null, |s| played.0.text(&s));
         let last = played.0.text(&last);
         played.0.note(asked(step), &json!({ "said": said, "last": last }));
+        if day(library::now()) != begun {
+            return None;
+        }
         let log = played.0.log.lock().unwrap();
         for (n, (ours, its)) in log.iter().zip(kotlin).enumerate().skip(held) {
             assert_eq!(ours, its, "{}, line {}", given["name"], n + 1);
@@ -506,7 +511,8 @@ fn play(cards: &CardIndex, given: &Value, kotlin: &[Value]) -> (Vec<Value>, BTre
         held = log.len();
     }
     let log = std::mem::take(&mut *played.0.log.lock().unwrap());
-    (log, left(&w.hands.app))
+    let left = left(&w.hands.app);
+    (day(library::now()) == begun).then_some((log, left))
 }
 
 #[test]
@@ -522,7 +528,7 @@ fn a_trial_is_run_as_kotlin_ran_it() {
         let kotlin = was["scenes"].as_array().expect("scenes").iter().find(|s| s["name"] == name);
         let kotlin = kotlin.unwrap_or_else(|| panic!("{name} was not played by Kotlin"));
         let its = kotlin["log"].as_array().expect("a log");
-        let (log, left) = play(&cards, scene, its);
+        let (log, left) = std::iter::repeat_with(|| play(&cards, scene, its)).flatten().next().expect("played");
         assert_eq!(log.len(), its.len(), "{name}");
         let files = kotlin["left"].as_object().expect("files");
         for (path, said) in &left {
diff --git a/rust/crates/neue-pages/tests/study.rs b/rust/crates/neue-pages/tests/study.rs
index d5fd3522f..9031f51d6 100644
--- a/rust/crates/neue-pages/tests/study.rs
+++ b/rust/crates/neue-pages/tests/study.rs
@@ -643,6 +643,8 @@ struct Ran {
     log: Vec<Value>,
     left: BTreeMap<String, Value>,
     points: usize,
+    /// How far the scene's clock had gone ahead by its end.
+    late: i64,
 }
 
 fn new_same() -> Same {
@@ -848,7 +850,22 @@ fn play(cards: &CardIndex, given: &Value, cut: Option<usize>) -> Ran {
     let files = files_of(&root);
     drop((w, first));
     let mut seen = played.0.seen.lock().unwrap();
-    Ran { log: std::mem::take(&mut seen.log), left: files, points: seen.points }
+    Ran { log: std::mem::take(&mut seen.log), left: files, points: seen.points, late: seen.late }
+}
+
+/// [`play`], from beginning to end on one day of the scene's own clock, which goes ahead of this computer's: pages are counted by the day,
+/// so one that a midnight falls into is played again (B1450).
+fn on_one_day(cards: &CardIndex, given: &Value, cut: Option<usize>) -> Ran {
+    let day = |late: i64| library::now().saturating_add(late).div_euclid(86_400_000);
+    loop {
+        let begun = day(0);
+        let ran = play(cards, given, cut);
+        // No scene is long: one that is would be played until its midnight has passed.
+        assert!(ran.late < 600_000, "{} ms", ran.late);
+        if day(ran.late) == begun {
+            return ran;
+        }
+    }
 }
 
 /// The day a course's pages were counted on, said the same on every day.
@@ -935,7 +952,7 @@ fn a_course_is_studied_as_kotlin_studied_it() {
                                                     the study waits for the person."
                     .into();
         }
-        let ours = play(&cards, given, None);
+        let ours = on_one_day(&cards, given, None);
         let mut found = differ(theirs["log"].as_array().unwrap(), &ours.log);
         found.extend(files_differ(&left(&theirs["left"]), &ours.left));
         if !found.is_empty() {
@@ -956,7 +973,7 @@ fn a_study_cut_off_anywhere_goes_on_as_kotlins_does() {
         assert_eq!(play(&cards, given, None).points, cuts.len(), "as many places to be cut at");
         for cut in cuts {
             let at = usize::try_from(cut["at"].as_u64().unwrap()).unwrap();
-            let ours = play(&cards, given, Some(at));
+            let ours = on_one_day(&cards, given, Some(at));
             let mut expected = whole.clone();
             expected.extend(left(&cut["left"]));
             for gone in cut["gone"].as_array().into_iter().flatten() {
diff --git a/rust/crates/neue-runs/src/evening_tests.rs b/rust/crates/neue-runs/src/evening_tests.rs
index 6f5d844a9..637c3d860 100644
--- a/rust/crates/neue-runs/src/evening_tests.rs
+++ b/rust/crates/neue-runs/src/evening_tests.rs
@@ -780,23 +780,37 @@ fn the_app_closed_after_an_answer_has_kept_it() {
     }
 }
 
-/// A conversation long in the writing is on the disk once the app has closed: its process ends right after.
+/// A conversation long in the writing is on the disk once the app has closed: its process ends right after. The app waits five seconds
+/// (`CLOSING_MS`) and no longer, so it is made as long as this machine writes well within them (B1451).
 #[test]
 fn the_app_closed_waits_for_a_slow_save() {
     let models = Models::serve(evening());
     let folder = DataRoot::scratch().expect("a folder");
     let mut app = App::opens(folder.root(), &models.at);
     app.says("How many lanterns?");
-    let mut long = app.answered();
-    app.until("it is kept", |app| app.kept().contains(&long).then_some(()));
-    long.turns.push(ChatTurn::assistant(&"lantern ".repeat(4_000_000), 1));
+    let said = app.answered();
+    app.until("it is kept", |app| app.kept().contains(&said).then_some(()));
     let talks = app.runs.window().talks.clone();
+    let (mut long, mut lanterns) = (said.clone(), 4_000_000);
+    loop {
+        long.turns.truncate(said.turns.len());
+        long.turns.push(ChatTurn::assistant(&"lantern ".repeat(lanterns), 1));
+        let begun = Instant::now();
+        talks.save(&long);
+        talks.settle();
+        if begun.elapsed() < Duration::from_secs(1) {
+            break;
+        }
+        lanterns /= 2;
+    }
+    long.turns.push(ChatTurn::assistant("And one more.", 2));
     talks.save(&long);
     assert!(!talks.settle_within(Duration::ZERO), "it takes its time");
     app.closes();
     assert!(talks.settle_within(Duration::ZERO), "nothing is on its way any more");
     let kept = folder.root().read(&format!("ai/sessions/{}.json", long.id)).expect("read");
-    assert!(kept.len() > 32_000_000, "{}", kept.len());
+    let kept = String::from_utf8(kept).expect("words");
+    assert!(kept.len() > lanterns * 8 && kept.contains("And one more."), "{}", kept.len());
 }
 
 /// One that cannot be kept as the app closes: nobody asks any more, so the log says it by itself, and before `closes` is over.
```
