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
