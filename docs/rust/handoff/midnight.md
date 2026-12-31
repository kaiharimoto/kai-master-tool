# Tests that a midnight falls into (B1450)

31 December 2026. The Windows desk of rust.yml 52847380498 (on `c16f0b07f`) fell at midnight UTC in `a_study_cut_off_anywhere_goes_on_as_kotlins_does`: "cut at 3", six pages read where Kotlin read
six in one day, and here four of them on the new one. The app is right, and Kotlin's does the same: a new day begins a new count of pages.

**Proved** with a made-up clock (`tools/rewrite/walk_clock.c`, at its own pace): begun five seconds before a midnight the test falls in the same two files, and passes with none near. A scene's own clock
goes ahead of the computer's, so its midnight comes sooner: a first mend that asked the computer's clock alone still fell at three of six midnights. **The mend** plays a scene again where
its own day changed under it. Tried at twelve midnights, 1 to 75 seconds after the beginning: both tests pass each time.

It is not on the line yet, on purpose. The whole runs before kai's week are on `237e67251`, and a change of a test there would ask for them all again, where nothing of the app differs.
It goes in with the first commit after the week that changes code or tests. Until then a run whose *Test* step stands at 00:00 UTC is read with this in mind; the rule stays that a test that fell is a no for that commit.

```diff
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
```
