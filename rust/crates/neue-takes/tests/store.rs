//! Takes on the disk: where Kotlin's app has them, and one cut off, taken away or written late.

use neue_core::present::present_model::Presentation;
use neue_core::present::record::take::Take;
use neue_profile::DataRoot;
use neue_takes::store::Store;

fn take(id: &str, at: i64, finished: bool) -> Take {
    Take { name: format!("Take {id}"), started_at: at, finished, ..Take::new(id, "p") }
}

#[test]
fn takes_are_where_kotlin_has_them_the_newest_first() {
    let dir = DataRoot::scratch().expect("a folder");
    let root = dir.root().clone();
    let store = Store::new(root.clone());
    let p = Presentation::new("p", "A made-up talk");
    for (id, at) in [("t1", 5), ("t3", 9), ("t2", 7)] {
        store.begin(&p, id).expect("begun");
        store.write(&take(id, at, true)).expect("written");
    }
    root.create_dir("present/p/takes/broken").expect("made");
    root.write("present/p/takes/broken/take.json", b"{").expect("written");
    let takes = store.of("p");
    assert_eq!(takes.iter().map(|take| take.id.as_str()).collect::<Vec<_>>(), ["t3", "t2", "t1"]);
    assert_eq!(store.frozen(&takes[0]).expect("frozen").name, "A made-up talk");
    assert!(root.read("present/p/takes/t3/presentation.json").is_ok());
    assert!(store.of("another").is_empty() && store.room().is_some_and(|room| room > 0));
}

#[test]
fn a_late_word_of_a_take_never_undoes_its_last() {
    let dir = DataRoot::scratch().expect("a folder");
    let store = Store::new(dir.root().clone());
    let p = Presentation::new("p", "A made-up talk");
    store.begin(&p, "t").expect("begun");
    store.write(&take("t", 1, false)).expect("so far");
    assert!(!store.of("p")[0].finished);
    let own = store.clone();
    own.write(&take("t", 1, true)).expect("finished");
    store.write(&take("t", 1, false)).expect("passed over");
    assert!(store.of("p")[0].finished);
    // Nor brings one back that was taken away.
    store.delete("p", "t").expect("gone");
    store.write(&take("t", 1, false)).expect("passed over");
    assert!(store.of("p").is_empty() && !dir.root().file_path("present/p/takes/t").expect("a place").exists());
    store.delete("p", "t").expect("one that is not there is gone");
}

#[test]
fn a_presentations_takes_go_with_it_and_no_others() {
    let dir = DataRoot::scratch().expect("a folder");
    let store = Store::new(dir.root().clone());
    for id in ["p", "q"] {
        store.begin(&Presentation::new(id, "A made-up talk"), "t").expect("begun");
        store.write(&Take { presentation_id: id.into(), ..take("t", 1, true) }).expect("written");
    }
    assert!(store.size(&store.of("p")[0]) > 100);
    store.delete_all("p").expect("gone");
    assert_eq!((store.of("p").len(), store.of("q").len()), (0, 1));
    assert!(store.delete("../../..", "x").is_err(), "nothing outside the folder is taken away");
}

#[test]
fn a_video_is_one_by_its_name_and_its_kind() {
    let dir = DataRoot::scratch().expect("a folder");
    let store = Store::new(dir.root().clone());
    store.begin(&Presentation::new("p", "A made-up talk"), "t").expect("begun");
    let says = |name: &str| Take { rendered: Some(name.into()), ..take("t", 1, true) };
    for (name, is) in [("Take 1.mp4", true), ("Take 1.webm", true), ("Take 1.exe", false), ("mp4", false)] {
        std::fs::write(store.place("p", "t", name).expect("a place"), "x").expect("written");
        assert_eq!(store.video(&says(name)).is_some(), is, "{name}");
    }
    std::fs::write(dir.root().file_path("up.mp4").expect("a place"), "x").expect("written");
    for name in ["../../../../up.mp4", "..\\up.mp4", "gone.mp4", ""] {
        assert_eq!(store.video(&says(name)), None, "{name}");
    }
    assert_eq!(store.video(&take("t", 1, true)), None);
}

#[test]
fn takes_cut_off_are_offered_once_and_only_those() {
    let dir = DataRoot::scratch().expect("a folder");
    let store = Store::new(dir.root().clone());
    for (of, id, at, finished) in
        [("p", "a", 1, false), ("p", "b", 2, true), ("q", "c", 3, false), ("q", "d", 4, false)]
    {
        store.begin(&Presentation::new(of, "A made-up talk"), id).expect("begun");
        let rendered = (id == "d").then(|| "Take.mp4".to_string());
        store.write(&Take { presentation_id: of.into(), rendered, ..take(id, at, finished) }).expect("written");
    }
    let ids = |takes: Vec<Take>| takes.into_iter().map(|take| take.id).collect::<Vec<_>>();
    assert_eq!(ids(store.cut_off()), ["c", "a"], "neither one that is whole nor one a video was made of");
    assert!(store.cut_off().is_empty());
    // Another start of the app reads the same, and the takes are as they were.
    assert!(Store::new(dir.root().clone()).cut_off().is_empty());
    assert_eq!(ids(store.of("p")), ["b", "a"]);
}

/// The first word of a take may still be on its way to the disk when the person throws the take away.
#[test]
fn a_take_thrown_away_as_it_records_is_not_written_again() {
    let dir = DataRoot::scratch().expect("a folder");
    let store = Store::new(dir.root().clone());
    let takes = || dir.root().file_path("present/p/takes").expect("a place");
    let p = Presentation::new("p", "A made-up talk");
    for id in ["t", "u"] {
        store.begin(&p, id).expect("begun");
        store.write(&take(id, 1, false)).expect("so far");
        store.write(&take(id, 2, false)).expect("so far, once more");
        assert_eq!(store.of("p")[0].started_at, 2, "what is not over is written as it goes on");
    }
    store.delete("p", "t").expect("gone");
    store.write(&take("t", 1, false)).expect("passed over");
    assert!(!takes().join("t").exists() && takes().join("u").exists());
    store.delete_all("p").expect("gone");
    store.write(&take("u", 1, false)).expect("passed over");
    assert!(!takes().exists());
}

#[test]
fn a_take_that_will_not_go_is_said() {
    let dir = DataRoot::scratch().expect("a folder");
    let store = Store::new(dir.root().clone());
    dir.root().create_dir("present/p/takes").expect("made");
    dir.root().write("present/p/takes/t", b"a file where a folder was").expect("written");
    assert!(store.delete("p", "t").is_err());
}

/// A take's file says which video was made of it, and that is a name in its own folder whatever else is there.
#[test]
fn a_video_is_none_by_a_path_even_to_one_that_is_there() {
    let dir = DataRoot::scratch().expect("a folder");
    let store = Store::new(dir.root().clone());
    store.begin(&Presentation::new("p", "A made-up talk"), "t").expect("begun");
    let own = store.folder_of(&take("t", 1, true)).expect("a place");
    std::fs::create_dir(own.join("in")).expect("made");
    for name in ["in/a.mp4", "in\\a.mp4"] {
        std::fs::write(own.join(name), "x").expect("written");
        assert_eq!(store.video(&Take { rendered: Some(name.into()), ..take("t", 1, true) }), None, "{name}");
    }
}

#[test]
fn what_was_cut_off_is_offered_the_newest_first_and_half_a_video_goes() {
    let dir = DataRoot::scratch().expect("a folder");
    let store = Store::new(dir.root().clone());
    let mut halves = Vec::new();
    for (of, at) in [("a", 3), ("b", 6), ("c", 1), ("d", 5), ("e", 2), ("f", 4)] {
        store.begin(&Presentation::new(of, "A made-up talk"), "t").expect("begun");
        store.write(&Take { presentation_id: of.into(), ..take("t", at, false) }).expect("written");
        halves.push(store.place(of, "t", neue_takes::store::HALF).expect("a place"));
        std::fs::write(&halves[halves.len() - 1], "half").expect("written");
    }
    assert_eq!(store.cut_off().iter().map(|take| take.started_at).collect::<Vec<_>>(), [6, 5, 4, 3, 2, 1]);
    assert!(halves.iter().all(|half| !half.exists()));
}

#[test]
fn how_much_room_there_is_is_what_the_disk_says() {
    let dir = DataRoot::scratch().expect("a folder");
    let store = Store::new(dir.root().clone());
    assert_eq!(store.room(), None, "nothing is kept yet, so there is no place to ask of");
    assert_eq!(store.on(std::sync::Arc::new(|| Some(7))).room(), Some(7));
}
