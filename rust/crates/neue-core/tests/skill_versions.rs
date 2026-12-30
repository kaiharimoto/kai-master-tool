//! Every text a skill of Ai's has had (`ai/better/skills/<name>.json`): nothing written over is lost, going back takes nothing away,
//! and a skill in place of the app's says so once the app's own has changed.

use neue_core::ai::better::skill_versions::{
    self, AI, APP, BACK, Back, CREW, Change, DELETED, FOUND, History, KEPT, PERSON, SHIPPED, SYNC, Standing, WHY_MAX,
    WROTE,
};

const OLD_APP: &str = "---\nname: made-up\ndescription: Do it\n---\n\nThe app's way.\n";
const NEW_APP: &str = "---\nname: made-up\ndescription: Do it\n---\n\nThe app's better way.\n";

fn wrote(at: i64, text: &str) -> Change<'_> {
    let why = "The last three plans\nforgot the time limit";
    Change { at, by: AI, how: WROTE, why, mode: "chat", session: "s1", text: Some(text) }
}

fn person(at: i64) -> Change<'static> {
    Change { at, by: PERSON, ..Change::default() }
}

/// What each version says, the newest first.
fn said(of: &History) -> Vec<(String, String, Option<String>)> {
    of.versions().into_iter().map(|(_, v)| (v.by, v.how, v.text)).collect()
}

fn row(by: &str, how: &str, text: Option<&str>) -> (String, String, Option<String>) {
    (by.to_string(), how.to_string(), text.map(String::from))
}

/// As it is once each version is written to a file of its own and all are read again, in any order.
fn again(of: &History) -> History {
    let mut files: Vec<(String, String)> = of
        .since(&History::default())
        .into_iter()
        .map(|(id, v)| (format!("{id}.json"), skill_versions::write(&v).expect("writes")))
        .collect();
    files.sort_by(|a, b| b.cmp(a));
    let one =
        |(name, text): &(String, String)| Some((skill_versions::id_of(name)?.to_string(), skill_versions::read(text)?));
    let back = History::of(files.iter().map(|file| one(file).expect("reads")).collect());
    assert_eq!(back.versions(), of.versions(), "what is written reads as it was");
    back
}

/// Two devices' versions, once a sync has brought each the other's files.
fn both(a: &History, b: &History) -> History {
    let mut all = a.since(&History::default());
    all.extend(b.since(a));
    History::of(all)
}

fn id(of: &History, text: Option<&str>) -> String {
    of.versions().into_iter().find(|(_, v)| v.text.as_deref() == text).expect("kept").0
}

#[test]
fn each_version_is_a_file_of_its_own() {
    assert_eq!(skill_versions::FOLDER, "better/skills");
    assert_eq!(skill_versions::folder("Made Up!"), "better/skills/made-up");
    assert_eq!(skill_versions::path("Made Up!", "5-ab"), "better/skills/made-up/5-ab.json");
    assert_eq!(skill_versions::id_of("5-ab.json"), Some("5-ab"));
    for other in [".json", "a/b.json", "a.writing-1.json", "a.txt"] {
        assert_eq!(skill_versions::id_of(other), None, "{other}");
    }
    // What a change adds is all that is written, so what is there is never written again.
    let one = History::default().changed(None, Some(OLD_APP), &wrote(10, "one"));
    let two = one.changed(Some("one"), Some(OLD_APP), &wrote(20, "two"));
    assert_eq!(two.since(&one).into_iter().map(|(_, v)| v.text).collect::<Vec<_>>(), [Some("two".to_string())]);
    assert_eq!(one.since(&two), []);
}

/// The report's fault: Ai writes over its skill, and the old text is gone.
#[test]
fn what_is_written_over_is_kept_with_when_by_whom_and_why() {
    let first = History::default().changed(None, None, &wrote(10, "one"));
    let second = again(&first.changed(Some("one"), None, &Change { by: CREW, ..wrote(20, "two") }));
    assert_eq!(said(&second), [row(CREW, WROTE, Some("two")), row(AI, WROTE, Some("one"))]);
    let newest = &second.versions()[0].1;
    assert_eq!((newest.at, newest.mode.as_str(), newest.session.as_str()), (20, "chat", "s1"));
    assert_eq!(newest.why, "The last three plans forgot the time limit", "one line");
    let long = "x".repeat(WHY_MAX + 50);
    let of = History::default().changed(None, None, &Change { why: &long, ..wrote(1, "one") });
    assert_eq!(of.versions()[0].1.why.len(), WHY_MAX);
    // Taken away, it is kept too, and the same text again is no change.
    let gone = second.changed(Some("two"), None, &Change { how: DELETED, text: None, ..wrote(30, "") });
    assert_eq!(said(&gone)[0], row(AI, DELETED, None));
    assert_eq!(second.changed(Some("two"), None, &wrote(40, "two")), second);
}

/// A skill written before any of this, by the Kotlin app or on another device: its text is kept before it is written over.
#[test]
fn a_text_nobody_wrote_down_is_kept_first() {
    let of = again(&History::default().changed(Some("old"), None, &wrote(10, "new")));
    assert_eq!(said(&of), [row(AI, WROTE, Some("new")), row("", FOUND, Some("old"))]);
    // One that another device changed under it, in the middle.
    let of = of.changed(Some("theirs"), None, &wrote(20, "newer"));
    let texts: Vec<_> = of.versions().into_iter().filter_map(|(_, v)| v.text).collect();
    assert_eq!(texts, ["newer", "theirs", "new", "old"]);
    assert_eq!(of.found("newer", None, 30), of, "what is known is not found again");
}

#[test]
fn a_clock_put_back_leaves_the_last_change_last() {
    let of = History::default().changed(None, None, &wrote(1_000, "one")).changed(Some("one"), None, &wrote(5, "two"));
    assert_eq!(said(&of)[0], row(AI, WROTE, Some("two")));
}

#[test]
fn going_back_takes_nothing_away_and_can_be_gone_back_from() {
    let of = History::default().changed(None, None, &wrote(10, "one")).changed(Some("one"), None, &wrote(20, "two"));
    let (back, done) = of.back(&id(&of, Some("one")), Some("two"), None, &person(30)).expect("there");
    assert_eq!(done, Back::Write("one".into()));
    assert_eq!(said(&back)[0], row(PERSON, BACK, Some("one")));
    assert_eq!(said(&back)[1..], said(&of)[..]);
    let (forth, done) = back.back(&id(&back, Some("two")), Some("one"), None, &person(40)).expect("there");
    assert_eq!((done, said(&forth).len()), (Back::Write("two".into()), 4));
    // What stood in the file and nobody wrote down is kept before it is gone back from.
    let (kept, _) = of.back(&id(&of, Some("one")), Some("mine"), None, &person(30)).expect("there");
    assert!(said(&kept).contains(&row("", FOUND, Some("mine"))));
    // To what is there already is no change, and to one that is not there is nothing at all.
    assert_eq!(
        of.back(&id(&of, Some("two")), Some("two"), None, &person(30)),
        Some((of.clone(), Back::Write("two".into())))
    );
    assert_eq!(of.back("nobody", Some("two"), None, &person(30)), None);
    // Back from being taken away, and back to that.
    let gone = of.changed(Some("two"), None, &Change { how: DELETED, text: None, ..person(30) });
    let (there, done) = gone.back(&id(&gone, Some("two")), None, None, &person(40)).expect("there");
    assert_eq!(done, Back::Write("two".into()));
    let (_, done) = there.back(&id(&there, None), Some("two"), None, &person(50)).expect("there");
    assert_eq!(done, Back::Remove);
}

/// The report's other fault: a skill of Ai's stands in place of the app's for good, and a better one never reaches it.
#[test]
fn a_skill_in_place_of_the_apps_says_when_the_apps_has_changed() {
    let of = again(&History::default().changed(None, Some(OLD_APP), &wrote(10, "mine")));
    assert_eq!(said(&of), [row(AI, WROTE, Some("mine")), row(APP, SHIPPED, Some(OLD_APP))]);
    assert_eq!(of.standing(Some("mine"), Some(OLD_APP)), Standing::Same);
    let moved = Standing::Moved { was: Some(OLD_APP.into()) };
    assert_eq!(of.standing(Some("mine"), Some(NEW_APP)), moved);
    // Ai writing over its own again has not looked at the app's: it still says so.
    let of = of.changed(Some("mine"), Some(NEW_APP), &wrote(20, "mine, longer"));
    assert_eq!(of.standing(Some("mine, longer"), Some(NEW_APP)), moved);
    // Left as it is by the person, it stands in place of the new one, and says so again at the next.
    let kept = again(&of.kept("mine, longer", Some(NEW_APP), &person(30)));
    assert_eq!(said(&kept)[0], row(PERSON, KEPT, Some("mine, longer")));
    assert_eq!(kept.standing(Some("mine, longer"), Some(NEW_APP)), Standing::Same);
    assert_eq!(kept.standing(Some("mine, longer"), Some("newest")), Standing::Moved { was: Some(NEW_APP.into()) });
    // Taken for the app's, Ai's goes, and its last text stays to go back to.
    let own = id(&kept, Some(NEW_APP));
    let (back, done) = kept.back(&own, Some("mine, longer"), Some(NEW_APP), &person(40)).expect("there");
    assert_eq!((done, said(&back)[0].clone()), (Back::Remove, row(PERSON, BACK, None)));
    // To what the app's said once, it is Ai's own text from then on, over what it was.
    let (back, done) =
        kept.back(&id(&kept, Some(OLD_APP)), Some("mine, longer"), Some(NEW_APP), &person(40)).expect("there");
    assert_eq!(done, Back::Write(OLD_APP.into()));
    assert_eq!(back.standing(Some(OLD_APP), Some(NEW_APP)), moved);
}

#[test]
fn nothing_is_said_of_a_skill_that_stands_in_place_of_none() {
    let of = History::default().changed(None, None, &wrote(10, "mine"));
    assert_eq!(of.standing(Some("mine"), None), Standing::Alone);
    assert_eq!(of.standing(None, Some(OLD_APP)), Standing::Alone);
    assert_eq!(of.standing(Some("theirs"), Some(OLD_APP)), Standing::Unknown);
    // The app gets one of that name later: Ai's stands in its place without having seen it.
    assert_eq!(of.standing(Some("mine"), Some(NEW_APP)), Standing::Moved { was: None });
    // One found in place of the app's is held to the app's of that day.
    let of = History::default().found("mine", Some(OLD_APP), 10);
    assert_eq!(of.standing(Some("mine"), Some(OLD_APP)), Standing::Same);
    assert_eq!(of.standing(Some("mine"), Some(NEW_APP)), Standing::Moved { was: Some(OLD_APP.into()) });
    assert_eq!(of.standing(Some(NEW_APP), Some(NEW_APP)), Standing::Same, "word for word the app's");
}

/// Two devices that changed one skill: the file of the skill is the newer's, and both texts are here, on both.
#[test]
fn two_devices_have_both() {
    let start = History::default().changed(Some("start"), Some(OLD_APP), &wrote(10, "one"));
    let mine = start.changed(Some("one"), Some(OLD_APP), &wrote(20, "mine"));
    let theirs = start.changed(Some("one"), Some(OLD_APP), &Change { by: SYNC, ..wrote(25, "theirs") });
    let of = again(&both(&mine, &theirs));
    assert_eq!(of.versions(), both(&theirs, &mine).versions());
    let texts: Vec<_> = of.versions().into_iter().filter_map(|(_, v)| v.text).collect();
    assert_eq!(texts.len(), 5, "{texts:?}");
    assert_eq!(&texts[..3], ["theirs", "mine", "one"]);
}

/// One text found on each of two devices is one, since the earlier; found where the other had written it down, it is that one.
#[test]
fn a_text_found_twice_is_one() {
    let (a, b) = (History::default().found("x", Some(OLD_APP), 20), History::default().found("x", Some(OLD_APP), 10));
    for out in [both(&a, &b), both(&b, &a)] {
        assert_eq!(out.versions().iter().map(|(_, v)| v.at).collect::<Vec<_>>(), [10, 10]);
    }
    let known = History::default().changed(None, Some(OLD_APP), &wrote(5, "x"));
    assert_eq!(said(&both(&a, &known)), [row(AI, WROTE, Some("x")), row(APP, SHIPPED, Some(OLD_APP))]);
}

/// A torn file, and one of a newer app's that says something else, are passed over; one with a field more reads.
#[test]
fn a_file_that_does_not_read_is_no_version() {
    let of = History::default().changed(None, None, &wrote(1, "x"));
    let good = skill_versions::write(&of.versions()[0].1).expect("writes");
    assert_eq!(skill_versions::read(&good).as_ref(), Some(&of.versions()[0].1));
    for bad in ["", "[]", "{}", "{\"when\":6}", &good[..good.len() - 1]] {
        assert_eq!(skill_versions::read(bad), None, "{bad}");
    }
    let more = good.replacen('{', "{\"tried\":true,", 1);
    assert_eq!(skill_versions::read(&more).as_ref(), Some(&of.versions()[0].1));
}

/// Nothing Ai does makes its skill stop saying that the app's own has changed: not taking it away and writing the same again. What the person
/// takes away is the app's from then on, and what is written after stands in place of the app's of that day.
#[test]
fn only_the_person_makes_it_stop_saying_so() {
    let mine = History::default().changed(None, Some(OLD_APP), &wrote(10, "mine"));
    for by in [AI, CREW, skill_versions::CLAUDE, ""] {
        let gone = mine.changed(Some("mine"), Some(NEW_APP), &Change { by, how: DELETED, text: None, ..wrote(20, "") });
        let again = gone.changed(None, Some(NEW_APP), &wrote(30, "mine"));
        assert_eq!(again.standing(Some("mine"), Some(NEW_APP)), Standing::Moved { was: Some(OLD_APP.into()) }, "{by}");
    }
    // Taken away where nobody wrote it down, by a Kotlin app: not known to be the person's.
    let again = mine.changed(None, Some(NEW_APP), &wrote(30, "mine"));
    assert_ne!(again.standing(Some("mine"), Some(NEW_APP)), Standing::Same);
    let gone = mine.changed(Some("mine"), Some(NEW_APP), &Change { how: DELETED, ..person(20) });
    let again = gone.changed(None, Some(NEW_APP), &wrote(30, "mine"));
    assert_eq!(again.standing(Some("mine"), Some(NEW_APP)), Standing::Same);
}

/// Left as it is on a device with the new app, and read on one that still has the old: that one is behind, and no release changed anything.
#[test]
fn a_device_that_is_behind_says_nothing() {
    let of =
        History::default().changed(None, Some(OLD_APP), &wrote(10, "mine")).kept("mine", Some(NEW_APP), &person(20));
    assert_eq!(of.standing(Some("mine"), Some(OLD_APP)), Standing::Same);
    assert_eq!(of.standing(Some("mine"), Some("newest")), Standing::Moved { was: Some(NEW_APP.into()) });
}

/// What stands in the file for good: a word changed here would make what was kept say something else.
#[test]
fn the_words_that_are_stored_stay_what_they_are() {
    let who = [
        skill_versions::AI,
        skill_versions::CREW,
        skill_versions::CLAUDE,
        skill_versions::PERSON,
        skill_versions::APP,
        skill_versions::SYNC,
    ];
    assert_eq!(who, ["ai", "crew", "claude", "person", "app", "sync"]);
    let how = [
        skill_versions::WROTE,
        skill_versions::DELETED,
        skill_versions::BACK,
        skill_versions::KEPT,
        skill_versions::FOUND,
        skill_versions::SHIPPED,
    ];
    assert_eq!(how, ["wrote", "deleted", "back", "kept", "found", "shipped"]);
    assert_eq!(skill_versions::WHY_MAX, 300);
    let of = History::default().changed(None, Some(OLD_APP), &wrote(10, "mine"));
    let (id, version) = of.in_force("mine").expect("written down");
    assert!(id.starts_with("10-") || id.starts_with("11-"), "{id}");
    assert_eq!(version.over, skill_versions::print(OLD_APP));
    assert_eq!(of.in_force("theirs"), None);
}

/// A text put back stands in place of what it did, not of the app's own of that day.
#[test]
fn a_text_put_back_stands_in_place_of_what_it_did() {
    let of = History::default().changed(None, Some(OLD_APP), &wrote(10, "mine"));
    let of = of.kept("mine", Some(NEW_APP), &person(20)).changed(Some("mine"), Some(NEW_APP), &wrote(30, "worse"));
    let of = of.changed(Some("worse"), Some("newest"), &Change { how: BACK, text: Some("mine"), ..person(40) });
    assert_eq!(of.standing(Some("mine"), Some("newest")), Standing::Moved { was: Some(NEW_APP.into()) });
    assert_eq!(of.standing(Some("mine"), Some(NEW_APP)), Standing::Same);
}

#[test]
fn what_was_done_is_said_and_by_whom() {
    let said = |by: &str, how: &str, text: Option<&str>| {
        let (by, how, text) = (by.to_string(), how.to_string(), text.map(String::from));
        skill_versions::words(&skill_versions::Version { by, how, text, ..Default::default() }, "Rin")
    };
    assert_eq!(said(AI, WROTE, Some("x")), "Rin wrote it");
    assert_eq!(said(CREW, WROTE, Some("x")), "An agent of Rin's wrote it");
    assert_eq!(said(skill_versions::CLAUDE, DELETED, None), "Claude, for you, took it away");
    assert_eq!(said(PERSON, BACK, Some("x")), "You went back to an earlier text");
    assert_eq!(said(PERSON, BACK, None), "You took it away");
    assert_eq!(said("", BACK, Some("x")), "You or Claude went back to an earlier text");
    assert_eq!(said(PERSON, KEPT, Some("x")), "You kept it, though the app's own had changed");
    assert_eq!(said("", FOUND, Some("x")), "It was there already. Who wrote it was not kept");
    assert_eq!(said(APP, SHIPPED, Some("x")), "The app's own");
    assert_eq!(said("a newer word", "tried", Some("x")), "Another version of the app wrote it");
}
