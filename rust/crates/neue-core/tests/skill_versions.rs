//! Every text a skill of Ai's has had (`ai/better/skills/<name>.json`): nothing written over is lost, going back takes nothing away,
//! and a skill in place of the app's says so once the app's own has changed.

use std::collections::BTreeSet;

use neue_core::ai::better::skill_versions::{
    self, AI, APP, BACK, Back, CREW, Change, DELETED, FOUND, Here, History, KEPT, PERSON, SHIPPED, SYNC, Standing,
    Version, WHY_MAX, WROTE,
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
    let one = |(name, text): &(String, String)| {
        let id = skill_versions::id_of(name).filter(|id| skill_versions::fits(id, text))?;
        Some((id.to_string(), skill_versions::read(text)?))
    };
    let all: Vec<_> = files.iter().map(|file| one(file).expect("reads")).collect();
    let here = all.iter().map(|(id, _)| id.clone()).filter(|id| of.is_here(id)).collect();
    let back = History::of(all, here);
    assert_eq!(back.versions(), of.versions(), "what is written reads as it was");
    back
}

/// The versions of `a`, on the device that wrote them, once a sync has brought `b`'s files.
fn both(a: &History, b: &History) -> History {
    let mut all = a.since(&History::default());
    let here = all.iter().map(|(id, _)| id.clone()).collect();
    all.extend(b.since(a));
    History::of(all, here)
}

/// The same files on a device that wrote none of them.
fn elsewhere(of: &History) -> History {
    History::of(of.since(&History::default()), BTreeSet::new())
}

fn id(of: &History, text: Option<&str>) -> String {
    of.versions().into_iter().find(|(_, v)| v.text.as_deref() == text).expect("kept").0
}

#[test]
fn each_version_is_a_file_of_its_own() {
    assert_eq!(skill_versions::FOLDER, "better/skills");
    // What other devices sent is read up to so much: a text of a megabyte, 32 at a look.
    assert_eq!((skill_versions::LONGEST, skill_versions::MOST), (1 << 20, 32 << 20));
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
    // One found in place of the app's says so, whichever the app's is, until the person has left it as it is.
    let of = History::default().found("mine", Some(OLD_APP), 10);
    for app in [OLD_APP, NEW_APP] {
        assert_eq!(of.standing(Some("mine"), Some(app)), Standing::Unknown);
    }
    assert_eq!(of.standing(Some("mine"), None), Standing::Alone);
    let kept = of.kept("mine", Some(OLD_APP), &person(20));
    assert_eq!(kept.standing(Some("mine"), Some(OLD_APP)), Standing::Same);
    assert_eq!(kept.standing(Some("mine"), Some(NEW_APP)), Standing::Moved { was: Some(OLD_APP.into()) });
    // Written over by Ai, nobody has looked at the app's for it.
    let next = of.changed(Some("mine"), Some(OLD_APP), &wrote(20, "next"));
    assert_eq!(next.standing(Some("next"), Some(OLD_APP)), Standing::Moved { was: None });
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
        // Its own, and no word of the other's about the same text.
        let of_a = out.is_here(&id(&a, Some("x")));
        assert_eq!(
            out.versions().iter().map(|(_, v)| v.at).collect::<Vec<_>>(),
            if of_a { [20, 20] } else { [10, 10] }
        );
    }
    let known = History::default().changed(None, Some(OLD_APP), &wrote(5, "x"));
    assert_eq!(said(&both(&known, &a)), [row(AI, WROTE, Some("x")), row(APP, SHIPPED, Some(OLD_APP))]);
    // Nor does a text that is found here go for one that another says it wrote.
    assert_eq!(said(&both(&a, &known)).len(), 3);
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
        let version = Version { by, how, text, why: "You wrote it".into(), ..Default::default() };
        let theirs = skill_versions::words(&version, false, version.text.as_deref(), "Rin");
        let gone = version.text.is_none();
        assert_eq!(
            theirs,
            if gone { "Taken away on another device" } else { "From another device" },
            "whatever it says"
        );
        skill_versions::words(&version, true, Some("x"), "Rin")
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
    assert_eq!(said(APP, SHIPPED, Some("y")), "What the app's own was before");
    assert_eq!(said("a newer word", "tried", Some("x")), "Another version of the app wrote it");
}

/// What a file says of itself quiets nothing on a device that did not write it, and does so once the person there has said so.
#[test]
fn only_what_this_device_wrote_is_believed_of_itself() {
    let theirs =
        History::default().changed(None, Some(OLD_APP), &wrote(10, "mine")).kept("mine", Some(NEW_APP), &person(20));
    assert_eq!(theirs.standing(Some("mine"), Some(NEW_APP)), Standing::Same);
    let here = elsewhere(&theirs);
    assert_eq!(here.standing(Some("mine"), Some(NEW_APP)), Standing::Elsewhere);
    assert_eq!(here.standing(Some("mine"), None), Standing::Alone);
    // Written over by Ai it still has not been looked at; left as it is by the person here, it has.
    let longer = here.changed(Some("mine"), Some(NEW_APP), &wrote(30, "longer"));
    assert_eq!(longer.standing(Some("longer"), Some(NEW_APP)), Standing::Moved { was: None });
    let kept = here.kept("mine", Some(NEW_APP), &person(30));
    assert_eq!(kept.standing(Some("mine"), Some(NEW_APP)), Standing::Same);
    // And stays so whatever comes after, and on the first device too, which has said it already.
    let mut all = kept.since(&History::default());
    let late =
        Version { at: i64::MAX, by: APP.into(), how: SHIPPED.into(), text: Some("mine".into()), ..Version::default() };
    all.push(("late".into(), late));
    let own = all.iter().map(|(id, _)| id.clone()).filter(|id| kept.is_here(id)).collect();
    let met = History::of(all, own);
    assert_eq!(met.standing(Some("mine"), Some(NEW_APP)), Standing::Same);
    assert!(met.is_here(&met.in_force("mine").expect("it").0));
    let next = met.changed(Some("mine"), Some(NEW_APP), &wrote(40, "next"));
    assert_eq!(next.in_force("next").expect("it").1.at, 40, "no date of another's moves this one's");
    // Nor does a text it says was the app's stand for what the app's own was, or for a newer app's than this one's.
    let forged = Version {
        at: 500,
        by: APP.into(),
        how: SHIPPED.into(),
        text: Some("forged".into()),
        over: "x".into(),
        ..Version::default()
    };
    for over in [skill_versions::print(OLD_APP), skill_versions::print("newest")] {
        let mine = History::default().changed(None, Some(OLD_APP), &wrote(10, "mine"));
        let own: BTreeSet<String> = mine.since(&History::default()).into_iter().map(|(id, _)| id).collect();
        let mut all = mine.since(&History::default());
        all.insert(0, ("forged".into(), Version { over, ..forged.clone() }));
        let met = History::of(all, own);
        assert_eq!(met.standing(Some("mine"), Some("newest")), Standing::Moved { was: Some(OLD_APP.into()) });
    }
    // Taken away there by the person, it says, and written again here by Ai: nobody here has looked at the app's.
    let gone = elsewhere(&theirs.changed(Some("mine"), Some(NEW_APP), &Change { how: DELETED, ..person(25) }));
    let again = gone.changed(None, Some(NEW_APP), &wrote(30, "again"));
    assert_eq!(again.standing(Some("again"), Some(NEW_APP)), Standing::Moved { was: None });
}

/// A version is what its name says: none is changed under its date, by whoever's file.
#[test]
fn a_file_is_a_version_under_its_own_name_alone() {
    let of = History::default().changed(None, None, &wrote(10, "one"));
    let (id, version) = of.versions().remove(0);
    let text = skill_versions::write(&version).expect("writes");
    assert!(skill_versions::fits(&id, &text));
    let other = skill_versions::write(&Version { text: Some("two".into()), ..version.clone() }).expect("writes");
    let later = skill_versions::write(&Version { at: 11, ..version }).expect("writes");
    for (id, text) in [(id.as_str(), other.as_str()), (&id, &later), (&id, "torn"), ("10-", &text), ("x", &text)] {
        assert!(!skill_versions::fits(id, text), "{id}");
    }
    let path = skill_versions::path("made-up", &id);
    assert!(skill_versions::may_stand(&path, &text) && !skill_versions::may_stand(&path, &other));
    assert!(skill_versions::may_stand("skills/made-up/SKILL.md", "anything"));
    // A newer app's, with something more in it, is one too.
    let more = text.replacen('{', "{\"tried\":true,", 1);
    let print = skill_versions::print(&more);
    assert!(skill_versions::fits(&format!("10-{}", &print[..12]), &more));
}

#[test]
fn what_this_device_wrote_is_known_by_all_that_is_in_it() {
    let here = Here::default().and("Made Up", "5-ab", "one");
    let here = Here::read(&here.write().expect("writes")).expect("reads");
    assert!(here.names("made-up", "5-ab") && here.wrote("made-up", "5-ab", "one"));
    assert!(
        !here.wrote("made-up", "5-ab", "two") && !here.wrote("other", "5-ab", "one") && !here.names("made-up", "6-ab")
    );
    for none in ["", "[]", "torn"] {
        assert_eq!(Here::read(none), None);
    }
    assert_eq!(skill_versions::HERE, "run/skill-versions.json");
    assert_eq!(skill_versions::UNREAD, "run/skill-versions.unread.json");
}
