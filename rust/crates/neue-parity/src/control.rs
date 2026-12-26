//! The negative control: a fixture folder with one of Kotlin's answers changed.
//!
//! A comparison that cannot fail proves nothing. [`corrupted_copy`] copies a folder, changes one case's expectation
//! and makes the manifest's hash right again, so the hash check passes and only the comparison itself can notice.
//! Every lane's runner is run against such a copy and must report exactly that case.

use std::fs;
use std::path::Path;

use serde_json::{Map, Number, Value};

use crate::{FixtureError, Lane, MANIFEST, Manifest, load_lane, read_manifest, sha256_hex};

/// How far a control moves a field Kotlin wrote `near`: a millionth of itself and a billionth more, a thousand times
/// the tolerance R4 starts from (relative 1e-9, absolute 1e-12). A runner that declares a tolerance wider than this
/// lets the move through, and the controls say so.
pub const NEAR_MOVE: (f64, f64) = (1e-6, 1e-9);

/// A field Kotlin wrote `near` ([`crate::Within`]), moved by [`NEAR_MOVE`]: a NaN or an infinity becomes 0.
fn near_moved(x: f64) -> Value {
    let moved = if x.is_finite() { x + (x.abs() * NEAR_MOVE.0 + NEAR_MOVE.1) } else { 0.0 };
    serde_json::json!({ "near": format!("{:016x}", moved.to_bits()) })
}

/// A value [`crate::diff`] tells apart from `value`, of the same kind where there is one. A field Kotlin wrote
/// `near` is moved by value, beyond any tolerance a runner should declare ([`NEAR_MOVE`]), so the comparison by value
/// is what notices it.
pub fn mutated(value: &Value) -> Value {
    if let Some(x) = crate::near_of(value) {
        return near_moved(x);
    }
    match value {
        Value::Null => Value::Bool(false),
        Value::Bool(b) => Value::Bool(!b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Number(Number::from(i.wrapping_add(1)))
            } else if let Some(u) = n.as_u64() {
                Value::Number(Number::from(u - 1))
            } else {
                let x = n.as_f64().unwrap_or(0.0);
                let other = f64::from_bits(x.to_bits() ^ 1);
                Number::from_f64(other).map_or(Value::Null, Value::Number)
            }
        }
        Value::String(s) => Value::String(format!("{s}~")),
        Value::Array(items) => {
            let mut items = items.clone();
            match items.first_mut() {
                Some(first) => *first = mutated(first),
                None => items.push(Value::Null),
            }
            Value::Array(items)
        }
        Value::Object(map) => {
            let mut map: Map<String, Value> = map.clone();
            match map.iter().next().map(|(k, v)| (k.clone(), mutated(v))) {
                Some((key, changed)) => {
                    map.insert(key, changed);
                }
                None => {
                    map.insert("~".to_string(), Value::Null);
                }
            }
            Value::Object(map)
        }
    }
}

enum Step {
    Key(String),
    Index(usize),
}

fn place<'a>(root: &'a mut Value, steps: &[Step]) -> &'a mut Value {
    steps.iter().fold(root, |value, step| match step {
        Step::Key(key) => &mut value[key.as_str()],
        Step::Index(index) => &mut value[*index],
    })
}

fn words(steps: &[Step]) -> String {
    let mut path = "$".to_string();
    for step in steps {
        match step {
            Step::Key(key) => path.push_str(&format!(".{key}")),
            Step::Index(index) => path.push_str(&format!("[{index}]")),
        }
    }
    path
}

fn places(value: &Value, here: &mut Vec<Step>, scalars: &mut Vec<Vec<Step>>, holders: &mut Vec<Vec<Step>>) {
    let copy = |steps: &[Step]| -> Vec<Step> {
        steps
            .iter()
            .map(|step| match step {
                Step::Key(key) => Step::Key(key.clone()),
                Step::Index(index) => Step::Index(*index),
            })
            .collect()
    };
    match value {
        Value::Array(items) => {
            holders.push(copy(here));
            for (index, item) in items.iter().enumerate() {
                here.push(Step::Index(index));
                places(item, here, scalars, holders);
                here.pop();
            }
        }
        // A field held within a tolerance is one value, changed by value.
        Value::Object(_) if crate::near_of(value).is_some() => scalars.push(copy(here)),
        Value::Object(map) => {
            holders.push(copy(here));
            for (key, item) in map {
                here.push(Step::Key(key.clone()));
                places(item, here, scalars, holders);
                here.pop();
            }
        }
        _ => scalars.push(copy(here)),
    }
}

/// `value` with each place in it changed in turn, handed to `each` with the place's path: every scalar changed
/// ([`mutated`]), and every list and object once with an item more and, when it holds any, once with its last item gone.
///
/// A comparison that is sound finds all of them. The lanes' negative control runs it over every one of Kotlin's
/// answers. A field Kotlin wrote `near` counts as one scalar, moved by value ([`mutated`]).
///
/// One copy is changed and put back each time. A copy for every place, all held at once, was seven gigabytes for an
/// answer of six thousand values.
pub fn each_value_changed(value: &Value, mut each: impl FnMut(&str, &Value)) {
    let (mut scalars, mut holders) = (Vec::new(), Vec::new());
    places(value, &mut Vec::new(), &mut scalars, &mut holders);
    let mut copy = value.clone();
    for steps in &scalars {
        let at = place(&mut copy, steps);
        let other = mutated(at);
        let was = std::mem::replace(at, other);
        each(&words(steps), &copy);
        *place(&mut copy, steps) = was;
    }
    for steps in &holders {
        let at = place(&mut copy, steps);
        let was = at.clone();
        match at {
            Value::Array(items) => items.push(Value::Null),
            Value::Object(map) => {
                map.insert("~".to_string(), Value::Null);
            }
            _ => unreachable!("a holder is a list or an object"),
        }
        each(&format!("{} (an item more)", words(steps)), &copy);

        let at = place(&mut copy, steps);
        at.clone_from(&was);
        let gone = match at {
            Value::Array(items) => items.pop().is_some(),
            Value::Object(map) => match map.keys().next_back().cloned() {
                Some(key) => map.remove(&key).is_some(),
                None => false,
            },
            _ => unreachable!("a holder is a list or an object"),
        };
        if gone {
            each(&format!("{} (an item fewer)", words(steps)), &copy);
        }
        *place(&mut copy, steps) = was;
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), FixtureError> {
    fs::write(path, bytes).map_err(|e| FixtureError::Io { path: path.to_path_buf(), error: e.to_string() })
}

/// Writes a fixture folder from lanes: each lane's file, then a manifest with their hashes. For tests.
pub fn write_dir(target: &Path, lanes: &[Lane]) -> Result<Manifest, FixtureError> {
    fs::create_dir_all(target).map_err(|e| FixtureError::Io { path: target.to_path_buf(), error: e.to_string() })?;
    let mut manifest = Manifest {
        format: crate::FORMAT,
        generator: "neue_parity::control::write_dir".to_string(),
        commit: "a test".to_string(),
        lanes: std::collections::BTreeMap::new(),
    };
    for lane in lanes {
        let file = format!("{}.json", lane.lane);
        let bytes = serde_json::to_vec(lane).expect("a lane is JSON");
        write(&target.join(&file), &bytes)?;
        manifest.lanes.insert(
            lane.lane.clone(),
            crate::LaneEntry { file, kotlin: lane.kotlin.clone(), cases: lane.cases.len(), sha256: sha256_hex(&bytes) },
        );
    }
    write(&target.join(MANIFEST), &serde_json::to_vec(&manifest).expect("a manifest is JSON"))?;
    Ok(manifest)
}

/// Copies `source` to `target` with the expectation of one case of `lane` changed ([`mutated`]) and the manifest's
/// hash for that lane made right again. Returns the changed case's name. `case` counts round the lane's cases.
///
/// Only the changed lane is read and written again ([`changed_lane`]). Every other lane's file is the source's own
/// bytes, linked where the file system allows and copied where it does not, so the folder is whole and every hash in it
/// still holds.
pub fn corrupted_copy(source: &Path, target: &Path, lane: &str, case: usize) -> Result<String, FixtureError> {
    let changed = changed_lane(source, target, lane, case)?;
    for (name, entry) in &read_manifest(source)?.lanes {
        if name == lane {
            continue;
        }
        let (from, to) = (source.join(&entry.file), target.join(&entry.file));
        fresh(&to)?;
        if fs::hard_link(&from, &to).is_err() {
            fs::copy(&from, &to).map_err(|e| FixtureError::Io { path: to.clone(), error: e.to_string() })?;
        }
    }
    Ok(changed)
}

/// [`corrupted_copy`] without the other lanes' files: the changed lane and the manifest, which is all that a run of that
/// lane reads. The folder is not whole, and the cost is one lane's however many there are.
pub fn changed_lane(source: &Path, target: &Path, lane: &str, case: usize) -> Result<String, FixtureError> {
    let mut manifest = read_manifest(source)?;
    let mut loaded = load_lane(source, &manifest, lane)?;
    let at = case % loaded.cases.len();
    loaded.cases[at].expect = mutated(&loaded.cases[at].expect);
    let changed = loaded.cases[at].name.clone();

    fs::create_dir_all(target).map_err(|e| FixtureError::Io { path: target.to_path_buf(), error: e.to_string() })?;
    let entry = manifest.lanes.get_mut(lane).ok_or_else(|| FixtureError::UnknownLane { lane: lane.to_string() })?;
    let bytes = serde_json::to_vec(&loaded).expect("a lane is JSON");
    // A folder used before may hold this file as a link to the source's: written through, it would change the source.
    fresh(&target.join(&entry.file))?;
    write(&target.join(&entry.file), &bytes)?;
    entry.sha256 = sha256_hex(&bytes);
    write(&target.join(MANIFEST), &serde_json::to_vec(&manifest).expect("a manifest is JSON"))?;
    Ok(changed)
}

/// No file at `path`.
fn fresh(path: &Path) -> Result<(), FixtureError> {
    if path.exists() {
        fs::remove_file(path).map_err(|e| FixtureError::Io { path: path.to_path_buf(), error: e.to_string() })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Case, compare_dirs, diff, run_lane, verify};
    use serde_json::json;

    fn lane(name: &str, cases: &[(&str, Value, Value)]) -> Lane {
        Lane {
            lane: name.to_string(),
            kotlin: format!("test.{name}"),
            cases: cases
                .iter()
                .map(|(n, i, e)| Case { name: (*n).to_string(), input: i.clone(), expect: e.clone(), note: None })
                .collect(),
        }
    }

    fn doubling() -> Lane {
        lane("doubling", &[("one", json!(1), json!(2)), ("two", json!(2), json!(4)), ("three", json!(3), json!(6))])
    }

    fn double(input: &Value) -> Value {
        json!(input.as_i64().unwrap() * 2)
    }

    #[test]
    fn a_mutated_value_always_differs_from_the_one_it_was() {
        let samples = [
            json!(null),
            json!(true),
            json!(0),
            json!(-1),
            json!(i64::MAX),
            json!(u64::MAX),
            json!(0.5),
            json!(""),
            json!("text"),
            json!([]),
            json!([1, 2]),
            json!({}),
            json!({"a": {"b": [null]}}),
        ];
        for sample in samples {
            assert!(!diff(&sample, &mutated(&sample)).is_empty(), "{sample}");
        }
    }

    /// Every change of `value`, kept: only what a test this small may do.
    fn all_changed(value: &Value) -> Vec<(String, Value)> {
        let mut out = Vec::new();
        each_value_changed(value, |path, changed| out.push((path.to_string(), changed.clone())));
        out
    }

    #[test]
    fn every_single_change_is_made_and_every_one_differs() {
        let value = json!({"n": 1, "list": [true, {"deep": "x"}, []], "none": null, "empty": {}});
        let changed = all_changed(&value);
        let paths: Vec<&str> = changed.iter().map(|(path, _)| path.as_str()).collect();
        // Four scalars; five holders (the root, the list, the object in it, its empty list, the empty object), each
        // with an item more, and the three that hold anything with an item fewer.
        assert_eq!(changed.len(), 4 + 5 + 3, "{paths:?}");
        for expected in [
            "$.n",
            "$.list[0]",
            "$.list[1].deep",
            "$.none",
            "$ (an item more)",
            "$.list (an item fewer)",
            "$.empty (an item more)",
        ] {
            assert!(paths.contains(&expected), "{expected} is missing from {paths:?}");
        }
        for (path, other) in &changed {
            assert_eq!(diff(&value, other).len(), 1, "{path}: exactly one place differs");
            assert!(!diff(other, &value).is_empty(), "{path}: and it differs the other way round");
        }
        assert_eq!(all_changed(&json!(7)).len(), 1);
    }

    #[test]
    fn a_near_field_is_moved_by_value_beyond_the_tolerance() {
        let within = crate::Within { relative: 1e-9, absolute: 1e-12 };
        let kotlin = |x: f64| json!({ "near": format!("{:016x}", x.to_bits()) });
        for x in [0.0, -0.0, 1.0, -3.5, 1e-300, 1e300, f64::MIN_POSITIVE, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let moved = mutated(&kotlin(x));
            let y = crate::near_of(&moved).expect("still near");
            assert!(!diff(&moved, &crate::near(x, within)).is_empty(), "{x} moved to {y} is noticed");
            assert!(diff(&kotlin(x), &crate::near(x, within)).is_empty(), "{x} itself is not");
        }
        // One scalar, changed by value; the object round it is still a holder.
        let value = json!({ "theta": [kotlin(1.0)], "n": 2 });
        let paths: Vec<String> = all_changed(&value).into_iter().map(|(path, _)| path).collect();
        assert!(paths.contains(&"$.theta[0]".to_string()), "{paths:?}");
        assert!(!paths.iter().any(|p| p.starts_with("$.theta[0].") || p.starts_with("$.theta[0] (")), "{paths:?}");
        let answer = json!({ "theta": [crate::near(1.0, within)], "n": 2 });
        for (path, changed) in all_changed(&value) {
            assert!(!diff(&changed, &answer).is_empty(), "{path}");
        }
        // A runner that declares more than the ceiling holds nothing, so even its own value is a difference.
        let wide = crate::Within { relative: 1e-5, absolute: 1e-12 };
        assert!(!diff(&kotlin(1.0), &crate::near(1.0, wide)).is_empty());
        assert!(!diff(&mutated(&kotlin(1.0)), &crate::near(1.0, wide)).is_empty());
    }

    #[test]
    fn a_faithful_implementation_agrees_and_every_case_is_counted() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = write_dir(dir.path(), &[doubling()]).unwrap();
        assert_eq!(manifest.total_cases(), 3);
        let outcome = run_lane(dir.path(), &manifest, "doubling", &double).unwrap();
        assert!(outcome.agrees(), "{}", outcome.report());
        assert_eq!(outcome.compared, 3);
    }

    #[test]
    fn a_wrong_implementation_is_named_case_by_case() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = write_dir(dir.path(), &[doubling()]).unwrap();
        let off_by_one_on_odd = |input: &Value| {
            let n = input.as_i64().unwrap();
            json!(if n % 2 == 1 { n * 2 + 1 } else { n * 2 })
        };
        let outcome = run_lane(dir.path(), &manifest, "doubling", &off_by_one_on_odd).unwrap();
        let wrong: Vec<&str> = outcome.mismatches.iter().map(|m| m.case.as_str()).collect();
        assert_eq!(wrong, ["one", "three"]);
        assert_eq!(outcome.compared, 3);
        assert!(outcome.report().contains("2 of 3 cases differ"));
    }

    #[test]
    fn a_panic_in_the_port_is_a_mismatch_and_the_other_cases_still_run() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = write_dir(dir.path(), &[doubling()]).unwrap();
        let panics_on_two = |input: &Value| {
            assert!(input.as_i64() != Some(2), "two is too many");
            double(input)
        };
        let outcome = run_lane(dir.path(), &manifest, "doubling", &panics_on_two).unwrap();
        assert_eq!(outcome.compared, 3);
        assert_eq!(outcome.mismatches.len(), 1);
        assert_eq!(outcome.mismatches[0].case, "two");
        assert!(outcome.mismatches[0].differences[0].actual.contains("two is too many"));
    }

    #[test]
    fn the_corrupted_copy_passes_its_hash_and_fails_its_comparison() {
        let source = tempfile::tempdir().unwrap();
        write_dir(source.path(), &[doubling()]).unwrap();
        let target = tempfile::tempdir().unwrap();
        let changed = corrupted_copy(source.path(), target.path(), "doubling", 4).unwrap();
        assert_eq!(changed, "two", "the case index counts round");
        let manifest = verify(target.path()).expect("the copy is a whole folder: its hash was made right again");
        let outcome = run_lane(target.path(), &manifest, "doubling", &double).unwrap();
        let wrong: Vec<&str> = outcome.mismatches.iter().map(|m| m.case.as_str()).collect();
        assert_eq!(wrong, ["two"]);
    }

    #[test]
    fn a_control_written_again_over_its_own_links_never_changes_the_source() {
        let source_dir = tempfile::tempdir().unwrap();
        let source = source_dir.path();
        write_dir(source, &[doubling(), lane("other", &[("one", json!(1), json!(2)), ("two", json!(2), json!(4))])])
            .unwrap();
        let before: Vec<Vec<u8>> =
            ["doubling.json", "other.json", MANIFEST].iter().map(|f| fs::read(source.join(f)).unwrap()).collect();
        let target_dir = tempfile::tempdir().unwrap();
        let target = target_dir.path();
        // The first control links "doubling" to the source; the second changes it, in the same folder.
        corrupted_copy(source, target, "other", 0).unwrap();
        corrupted_copy(source, target, "doubling", 0).unwrap();
        let after: Vec<Vec<u8>> =
            ["doubling.json", "other.json", MANIFEST].iter().map(|f| fs::read(source.join(f)).unwrap()).collect();
        assert_eq!(before, after, "the source is as it was");
        verify(source).expect("the source still verifies");
        verify(target).expect("the control verifies, its one changed lane's hash made right");
        assert_ne!(fs::read(target.join("doubling.json")).unwrap(), before[0]);
    }

    #[test]
    fn a_file_changed_by_hand_is_refused_by_its_hash() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = write_dir(dir.path(), &[doubling()]).unwrap();
        let path = dir.path().join("doubling.json");
        let text = fs::read_to_string(&path).unwrap().replace("\"expect\":4", "\"expect\":5");
        fs::write(&path, text).unwrap();
        let error = run_lane(dir.path(), &manifest, "doubling", &double).unwrap_err();
        assert!(matches!(error, FixtureError::Hash { .. }), "{error}");
        assert!(matches!(verify(dir.path()).unwrap_err(), FixtureError::Hash { .. }));
        // Whoever added a question by hand is told what writes its answer.
        assert!(error.to_string().contains("cargo xtask parity --write --lane doubling"), "{error}");
    }

    #[test]
    fn an_empty_lane_a_short_lane_and_a_stray_file_are_refused() {
        let empty = tempfile::tempdir().unwrap();
        write_dir(empty.path(), &[lane("nothing", &[])]).unwrap();
        assert!(matches!(verify(empty.path()).unwrap_err(), FixtureError::Empty { .. }));

        let short = tempfile::tempdir().unwrap();
        let mut manifest = write_dir(short.path(), &[doubling()]).unwrap();
        manifest.lanes.get_mut("doubling").unwrap().cases = 4;
        fs::write(short.path().join(MANIFEST), serde_json::to_vec(&manifest).unwrap()).unwrap();
        assert!(matches!(verify(short.path()).unwrap_err(), FixtureError::CaseCount { manifest: 4, found: 3, .. }));

        let stray = tempfile::tempdir().unwrap();
        write_dir(stray.path(), &[doubling()]).unwrap();
        fs::write(stray.path().join("by-hand.json"), "{}").unwrap();
        assert!(matches!(verify(stray.path()).unwrap_err(), FixtureError::Stray { .. }));
    }

    #[test]
    fn duplicate_names_a_wrong_header_and_private_text_are_refused() {
        let twice = tempfile::tempdir().unwrap();
        write_dir(twice.path(), &[lane("twice", &[("a", json!(1), json!(1)), ("a", json!(2), json!(2))])]).unwrap();
        assert!(matches!(verify(twice.path()).unwrap_err(), FixtureError::DuplicateCase { .. }));

        let renamed = tempfile::tempdir().unwrap();
        let mut other = doubling();
        other.lane = "tripling".to_string();
        let bytes = serde_json::to_vec(&other).unwrap();
        let mut manifest = write_dir(renamed.path(), &[doubling()]).unwrap();
        fs::write(renamed.path().join("doubling.json"), &bytes).unwrap();
        manifest.lanes.get_mut("doubling").unwrap().sha256 = sha256_hex(&bytes);
        fs::write(renamed.path().join(MANIFEST), serde_json::to_vec(&manifest).unwrap()).unwrap();
        assert!(matches!(verify(renamed.path()).unwrap_err(), FixtureError::LaneHeader { .. }));

        let private = tempfile::tempdir().unwrap();
        write_dir(private.path(), &[lane("leak", &[("a", json!("/home/someone/decks"), json!(1))])]).unwrap();
        assert!(matches!(verify(private.path()).unwrap_err(), FixtureError::Private { .. }));
    }

    #[test]
    fn a_port_right_only_in_the_files_order_is_caught() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = write_dir(dir.path(), &[doubling()]).unwrap();
        // It doubles the largest number it has been asked so far, which is the question itself for as long as the
        // questions grow: as they do in the file.
        let largest = std::cell::Cell::new(0);
        let remembers = |input: &Value| {
            largest.set(largest.get().max(input.as_i64().unwrap()));
            json!(largest.get() * 2)
        };
        let outcome = run_lane(dir.path(), &manifest, "doubling", &remembers).unwrap();
        let wrong: Vec<&str> = outcome.mismatches.iter().map(|m| m.case.as_str()).collect();
        assert_eq!(wrong, ["two (asked again, last case first)", "one (asked again, last case first)"]);
        assert_eq!(outcome.compared, 3, "a case asked twice is one case");
        assert!(outcome.report().contains("2 of 3 cases differ"), "{}", outcome.report());
    }

    #[test]
    fn a_wrong_case_is_named_once_however_often_it_is_asked() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = write_dir(dir.path(), &[doubling()]).unwrap();
        let outcome = run_lane(dir.path(), &manifest, "doubling", &|_: &Value| json!(4)).unwrap();
        let wrong: Vec<&str> = outcome.mismatches.iter().map(|m| m.case.as_str()).collect();
        assert_eq!(wrong, ["one", "three"]);
    }

    /// Writes `text` as the lane's file and makes the manifest's hash right for it, as a hand that knew how would.
    fn by_hand(dir: &Path, manifest: &mut Manifest, lane: &str, text: &str) {
        fs::write(dir.join(format!("{lane}.json")), text).unwrap();
        manifest.lanes.get_mut(lane).unwrap().sha256 = sha256_hex(text.as_bytes());
        fs::write(dir.join(MANIFEST), serde_json::to_vec(manifest).unwrap()).unwrap();
    }

    #[test]
    fn a_key_given_twice_is_refused_however_deep() {
        let whole =
            r#"{"lane":"doubling","kotlin":"test.doubling","cases":[{"name":"one","input":1,"expect":EXPECT}]}"#;
        let twice = |error: FixtureError| match error {
            FixtureError::Json { error, .. } => error.contains("twice"),
            _ => false,
        };
        // Two readers may each keep a different one of two equal keys, so the file means two things.
        for expect in [r#"{"a":2,"a":3}"#, r#"[{"deep":{"a":2,"b":0,"a":2}}]"#] {
            let dir = tempfile::tempdir().unwrap();
            let mut manifest = write_dir(dir.path(), &[lane("doubling", &[("one", json!(1), json!(2))])]).unwrap();
            by_hand(dir.path(), &mut manifest, "doubling", &whole.replace("EXPECT", expect));
            assert!(twice(verify(dir.path()).unwrap_err()), "{expect}");
            assert!(twice(run_lane(dir.path(), &manifest, "doubling", &double).unwrap_err()), "{expect}");
        }
        // The same file with each key once is a fixture.
        let dir = tempfile::tempdir().unwrap();
        let mut manifest = write_dir(dir.path(), &[lane("doubling", &[("one", json!(1), json!(2))])]).unwrap();
        by_hand(dir.path(), &mut manifest, "doubling", &whole.replace("EXPECT", r#"{"a":2,"b":{"a":2}}"#));
        verify(dir.path()).expect("an inner object may use an outer one's key");

        // A manifest that names one lane twice would be read as its second entry.
        let dir = tempfile::tempdir().unwrap();
        let manifest = write_dir(dir.path(), &[doubling()]).unwrap();
        let entry = serde_json::to_string(&manifest.lanes["doubling"]).unwrap();
        let text = serde_json::to_string(&manifest).unwrap();
        let doubled =
            text.replace(&format!("\"doubling\":{entry}"), &format!("\"doubling\":{entry},\"doubling\":{entry}"));
        assert_ne!(doubled, text, "the entry was found in the manifest's text");
        fs::write(dir.path().join(MANIFEST), doubled).unwrap();
        assert!(twice(read_manifest(dir.path()).unwrap_err()));
    }

    #[test]
    fn a_manifest_of_another_format_or_with_a_path_for_a_name_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mut manifest = write_dir(dir.path(), &[doubling()]).unwrap();
        manifest.format = 2;
        fs::write(dir.path().join(MANIFEST), serde_json::to_vec(&manifest).unwrap()).unwrap();
        assert!(matches!(read_manifest(dir.path()).unwrap_err(), FixtureError::Format { found: 2 }));

        manifest.format = crate::FORMAT;
        manifest.lanes.get_mut("doubling").unwrap().file = "../doubling.json".to_string();
        fs::write(dir.path().join(MANIFEST), serde_json::to_vec(&manifest).unwrap()).unwrap();
        assert!(matches!(read_manifest(dir.path()).unwrap_err(), FixtureError::UnsafeName { .. }));

        manifest.lanes.clear();
        fs::write(dir.path().join(MANIFEST), serde_json::to_vec(&manifest).unwrap()).unwrap();
        assert!(matches!(read_manifest(dir.path()).unwrap_err(), FixtureError::NoLanes));
    }

    #[test]
    fn a_fresh_export_is_compared_with_the_committed_folder_lane_by_lane() {
        let committed = tempfile::tempdir().unwrap();
        write_dir(committed.path(), &[doubling()]).unwrap();

        let same = tempfile::tempdir().unwrap();
        write_dir(same.path(), &[doubling()]).unwrap();
        assert!(compare_dirs(same.path(), committed.path()).unwrap().is_empty());

        let changed = tempfile::tempdir().unwrap();
        corrupted_copy(committed.path(), changed.path(), "doubling", 0).unwrap();
        let words = compare_dirs(changed.path(), committed.path()).unwrap();
        assert_eq!(words.len(), 1, "{words:?}");
        assert!(words[0].starts_with("lane doubling: Kotlin now answers"));

        let more = tempfile::tempdir().unwrap();
        write_dir(more.path(), &[doubling(), lane("new", &[("a", json!(1), json!(1))])]).unwrap();
        let words = compare_dirs(more.path(), committed.path()).unwrap();
        assert_eq!(words, ["lane new: Kotlin exports it and it is not committed"]);
        let words = compare_dirs(committed.path(), more.path()).unwrap();
        assert_eq!(words, ["lane new: committed, and Kotlin no longer exports it"]);
    }
}
