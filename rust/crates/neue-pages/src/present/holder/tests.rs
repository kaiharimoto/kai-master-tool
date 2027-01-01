use neue_core::present::present_model::{Element, Presentation, Slide};
use neue_profile::DataRoot;
use skia_safe::{EncodedImageFormat, surfaces};

use super::*;

fn folder() -> (tempfile::TempDir, DataRoot) {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(dir.path()).expect("a data folder");
    (dir, root)
}

fn holder(root: &DataRoot) -> Presentations {
    Presentations::new(Files::new(Some(root.clone())), Waker::default())
}

fn talk(id: &str) -> Presentation {
    let element = |id: &str| Element::new(id, Element::TEXT);
    let slide = |id: &str| Slide { elements: vec![element("a"), element("b")], ..Slide::new(id) };
    Presentation { slides: vec![slide("s1"), slide("s2"), slide("s3")], ..Presentation::new(id, "A made-up talk") }
}

/// Everything its threads are at, waited for; what they had to say.
fn settle(present: &mut Presentations) -> Vec<String> {
    let mut said = Vec::new();
    while !present.busy.is_empty() {
        said.extend(present.follow().0);
        std::thread::yield_now();
    }
    said
}

fn on_disk(root: &DataRoot, id: &str) -> Option<Presentation> {
    Files::new(Some(root.clone())).read_all().library.iter().find(|p| p.id == id).map(|p| (**p).clone())
}

#[test]
fn an_edit_is_written_a_moment_after_the_last_of_them() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    present.create(talk("p"));
    assert_eq!(present.wakes(), Some(i64::MIN), "it has not been told the time");
    present.tick(1_000);
    assert_eq!(present.wakes(), Some(1_400));
    present.rename("Second");
    present.tick(1_300);
    present.tick(1_699);
    assert!(present.saving() && present.busy.is_empty(), "the clock began again");
    present.tick(1_700);
    assert_eq!(present.wakes(), None, "it is being written");
    assert_eq!(settle(&mut present), Vec::<String>::new());
    assert!(!present.saving());
    assert_eq!(on_disk(&root, "p").expect("written").name, "Second");
}

#[test]
fn closing_loses_nothing_not_even_what_is_on_its_way() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    present.create(talk("p"));
    present.flush();
    present.rename("Typed as it was written");
    present.flush_now();
    assert!(!present.saving() && present.busy.is_empty());
    assert_eq!(on_disk(&root, "p").expect("written").name, "Typed as it was written");
    // And another's, made just before.
    let copy = present.duplicate(&talk("p"));
    present.rename("Last");
    present.flush_now();
    assert_eq!(on_disk(&root, "p").expect("written").name, "Last");
    assert_eq!(on_disk(&root, &copy.id).expect("written").name, "A made-up talk (copy)");
}

#[test]
fn one_put_away_is_written_at_once() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    present.create(talk("p"));
    present.rename("Put away");
    present.close();
    assert_eq!(settle(&mut present), Vec::<String>::new());
    assert_eq!(on_disk(&root, "p").expect("written").name, "Put away");
}

#[test]
fn a_new_one_and_a_copy_come_first_and_a_name_of_blanks_is_no_name() {
    let mut present = Presentations::new(Files::default(), Waker::default());
    present.create(talk("p"));
    present.create(talk("q"));
    let copy = present.duplicate(&talk("p"));
    let listed: Vec<_> = present.library.iter().map(|p| (p.id.as_str(), p.name.as_str())).collect();
    let name = "A made-up talk";
    assert_eq!(listed, [(copy.id.as_str(), "A made-up talk (copy)"), ("q", name), ("p", name)]);
    for blank in ["", "  ", "\u{a0}"] {
        present.rename(blank);
    }
    assert_eq!((present.open().expect("open").name.as_str(), present.steps().0), (name, None));
}

#[test]
fn a_look_chosen_ends_the_run_of_typing_before_it() {
    let mut present = Presentations::new(Files::default(), Waker::default());
    present.create(talk("p"));
    let look = present.open().expect("open").theme.clone();
    present.rename("First");
    // The look it has already: no step of its own.
    present.apply_theme(&look);
    present.rename("Second");
    assert!(present.undo());
    assert_eq!(present.open().expect("open").name, "First");
}

#[test]
fn a_write_that_fails_is_said_and_made_good_by_the_next() {
    let (_dir, root) = folder();
    root.create_dir("present").expect("made");
    root.write("present/p.json", b"a later build's").expect("written");
    let mut present = holder(&root);
    present.create(talk("p"));
    present.flush();
    let said = settle(&mut present);
    assert!(said.len() == 1 && said[0].starts_with("Presentation could not be saved: "), "{said:?}");
    assert!(present.saving() && present.save_problem.is_some());
    assert_eq!(present.wakes(), None, "it does not ask again by itself");
    assert_eq!(root.read("present/p.json").expect("read"), b"a later build's", "never written over");
    root.remove_file("present/p.json").expect("moved away");
    present.rename("Again");
    present.flush();
    assert_eq!(settle(&mut present), Vec::<String>::new());
    assert!(present.save_problem.is_none() && on_disk(&root, "p").is_some());
}

#[test]
fn one_drag_is_one_step_of_undo() {
    let mut present = Presentations::new(Files::default(), Waker::default());
    present.create(talk("p"));
    let moved = |x: f32| {
        move |mut p: Presentation, _: &mut Random| {
            p.slides[0].elements[0].x = x;
            p
        }
    };
    for x in [1.0, 2.0, 3.0] {
        present.edit("Move", Some("drag"), moved(x));
    }
    present.seal();
    present.edit("Move", Some("drag"), moved(9.0));
    assert_eq!(present.steps(), (Some("Move"), None));
    let x = |present: &Presentations| present.slide().expect("a slide").elements[0].x as i32;
    assert!(present.undo());
    assert_eq!(x(&present), 3);
    assert!(present.undo() && !present.undo());
    assert_eq!((x(&present), present.steps()), (0, (None, Some("Move"))));
    assert!(present.redo() && present.redo() && !present.redo());
    assert_eq!(x(&present), 9);
    present.edit("Nothing", None, |p, _| p);
    assert_eq!(present.steps().0, Some("Move"), "an edit that changes nothing is no step");
}

#[test]
fn what_is_selected_and_in_view_follows_the_edit() {
    let mut present = Presentations::new(Files::default(), Waker::default());
    present.create(talk("p"));
    present.turn_to(Some("s2"));
    present.camera_picked = true;
    present.selection = vec!["a".into(), "b".into()];
    present.edit("Delete", None, |mut p, _| {
        p.slides[1].elements.remove(0);
        p
    });
    assert_eq!((present.selection.clone(), present.slide_index()), (vec!["b".to_string()], 1));
    present.edit("Delete slide", None, |mut p, _| {
        p.slides.remove(1);
        p
    });
    assert_eq!((present.slide_index(), present.camera_picked), (0, false));
    present.picked = vec!["s3".into(), "gone".into()];
    assert_eq!(present.picked_slides(), ["s1", "s3"]);
}

#[test]
fn a_press_on_one_of_a_group_is_a_press_on_all_of_it() {
    let mut present = Presentations::new(Files::default(), Waker::default());
    let mut p = talk("p");
    for e in &mut p.slides[0].elements {
        e.group = Some("g".into());
    }
    present.create(p);
    assert_eq!(present.group_of("a"), ["a", "b"]);
    present.turn_to(Some("s2"));
    assert_eq!((present.group_of("a"), present.group_of("gone")), (vec!["a".to_string()], vec!["gone".to_string()]));
}

#[test]
fn a_file_changed_from_outside_is_followed_and_undo_never_brings_back_what_was_there() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    present.create(talk("p"));
    present.rename("Mine");
    present.flush_now();
    present.turn_to(Some("s3"));
    let mut theirs = on_disk(&root, "p").expect("written");
    theirs.name = "Theirs".into();
    theirs.updated_at += 5_000;
    theirs.slides.pop();
    Files::new(Some(root.clone())).write(&theirs, 1).expect("written from outside");
    present.load();
    settle(&mut present);
    assert_eq!(present.open().expect("open").name, "Theirs");
    assert_eq!(present.slide().expect("a slide").id, "s1", "the slide in view is gone");
    assert!(!present.undo(), "nothing of before");
}

#[test]
fn an_edit_not_written_yet_stands_over_what_is_read() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    present.create(talk("p"));
    present.flush_now();
    present.rename("Typed since");
    present.load();
    // Only what was read: the edit still waits.
    while !present.loaded {
        present.follow();
    }
    assert_eq!(present.library.len(), 1);
    assert_eq!((present.library[0].name.as_str(), present.saving()), ("Typed since", true));
    assert_eq!(present.open().expect("open").name, "Typed since");
}

#[test]
fn one_deleted_stays_deleted() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    present.create(talk("p"));
    present.flush();
    present.rename("On its way");
    present.delete("p");
    settle(&mut present);
    present.flush_now();
    assert!(present.library.is_empty() && present.open().is_none() && on_disk(&root, "p").is_none());
}

/// A folder in the place of `id`'s file, which nothing can be written over or removed as a file.
fn in_the_way(root: &DataRoot, id: &str) {
    root.create_dir(&format!("present/{id}.json/kept")).expect("made");
}

fn cleared(root: &DataRoot, id: &str) {
    std::fs::remove_dir_all(root.file_path(&format!("present/{id}.json")).expect("a place")).expect("taken away");
}

#[test]
fn one_that_could_not_be_deleted_is_written_as_any_other() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    in_the_way(&root, "p");
    present.library = vec![Arc::new(talk("p"))];
    present.delete("p");
    let said = settle(&mut present);
    assert!(said.len() == 1 && said[0].starts_with("Presentation could not be deleted: "), "{said:?}");
    cleared(&root, "p");
    present.create(talk("p"));
    present.rename("Edited since");
    present.flush();
    assert_eq!(settle(&mut present), Vec::<String>::new());
    assert_eq!(on_disk(&root, "p").expect("written").name, "Edited since");
}

#[test]
fn a_read_that_began_before_a_delete_does_not_bring_it_back() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    present.create(talk("p"));
    present.create(talk("q"));
    present.flush_now();
    let saw = present.files.read_all();
    present.reads += 1;
    present.delete("p");
    let ids = |present: &Presentations| present.library.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    // Before it is gone from the folder, and after.
    let number = present.reads;
    present.took(number, Read { library: saw.library.clone(), unread: Vec::new() });
    assert_eq!(ids(&present), ["q"]);
    settle(&mut present);
    present.took(number, saw);
    assert_eq!(ids(&present), ["q"]);
    // Another device had an edit of it, and it comes back with the folder: it is kept from then on.
    Files::new(Some(root.clone())).write(&talk("p"), 1).expect("synced");
    present.load();
    settle(&mut present);
    assert!(ids(&present).contains(&"p".to_string()));
    let back = present.library.iter().find(|p| p.id == "p").cloned().expect("it");
    present.open_it(&back);
    present.rename("Edited again");
    present.flush_now();
    assert_eq!(on_disk(&root, "p").expect("written").name, "Edited again");
}

/// One saved while the folder is read is in the list as it was saved, not as the reading saw it, and a newer one from elsewhere
/// stands.
#[test]
fn a_read_that_began_before_a_save_does_not_bring_the_older_back() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    present.create(talk("p"));
    present.rename("Read");
    present.flush_now();
    let mut saw = present.files.read_all();
    present.reads += 1;
    let number = present.reads;
    present.rename("Saved since");
    present.create(talk("q"));
    present.flush_now();
    let names = |present: &Presentations| {
        let mut names: Vec<_> = present.library.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
        names.sort();
        names.into_iter().map(|(_, name)| name).collect::<Vec<_>>()
    };
    present.took(number, Read { library: saw.library.clone(), unread: Vec::new() });
    assert_eq!(names(&present), ["Saved since", "A made-up talk"]);
    let later = Presentation { name: "From elsewhere".into(), updated_at: i64::MAX / 2, ..talk("p") };
    saw.library = vec![Arc::new(later)];
    present.took(number, saw);
    assert_eq!(names(&present), ["From elsewhere", "A made-up talk"]);
    // A reading that begins after it is believed, though what it finds is older: a backup put back.
    Files::new(Some(root.clone()))
        .write(&Presentation { name: "Put back".into(), ..talk("q") }, i64::MAX)
        .expect("restored");
    present.load();
    settle(&mut present);
    assert_eq!(names(&present), ["Saved since", "Put back"]);
}

/// An edit of one whose clock was ahead is the newer of the two, and a read that ends after a later one is let go of.
#[test]
fn an_edit_stands_over_a_clock_ahead_and_the_last_read_begun_is_taken() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    let far = Presentation { updated_at: now() + 3_600_000, ..talk("p") };
    present.files.write(&far, 1).expect("written");
    present.ensure_loaded();
    let far = present.library.first().cloned().expect("read");
    present.open_it(&far);
    let saw = present.files.read_all();
    present.reads += 1;
    let number = present.reads;
    present.rename("Edited here");
    present.flush_now();
    present.took(number, Read { library: saw.library.clone(), unread: Vec::new() });
    assert_eq!(present.library.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Edited here"]);
    assert_eq!(present.open.as_ref().expect("open").name, "Edited here");
    // The later first, which another device's deletion came before.
    present.reads += 2;
    present.took(present.reads, Read { library: Vec::new(), unread: Vec::new() });
    present.took(present.reads - 1, saw);
    assert!(present.library.is_empty());
}

#[test]
fn each_talk_s_last_edit_waits_for_its_own_file() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    in_the_way(&root, "a");
    present.create(talk("a"));
    present.flush();
    // The other is made before the first's answer is heard.
    present.create(talk("b"));
    let said = settle(&mut present);
    assert!(said.len() == 1 && said[0].starts_with("Presentation could not be saved: "), "{said:?}");
    present.flush_now();
    assert!(on_disk(&root, "b").is_some() && present.saving() && present.save_problem.is_some(), "a is still unsaved");
    assert!(present.library.iter().any(|p| p.id == "a"));
    cleared(&root, "a");
    present.flush_now();
    assert!(on_disk(&root, "a").is_some() && !present.saving() && present.save_problem.is_none());
}

#[test]
fn closing_waits_for_what_is_kept_and_for_no_job() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    let (ends, waits) = std::sync::mpsc::channel::<()>();
    present.job("A long export", move || {
        let _ = waits.recv();
        Err("let go".into())
    });
    present.create(talk("p"));
    let (name, _) = present.put_media(png(12), "png").expect("a picture");
    present.flush_now();
    assert!(on_disk(&root, "p").is_some() && Files::new(Some(root)).intact(&name));
    assert_eq!((present.busy.len(), present.job), (1, Some("A long export")), "it goes on by itself");
    drop(ends);
    settle(&mut present);
}

#[test]
fn a_restyle_undone_puts_back_the_look_alone() {
    let mut present = Presentations::new(Files::default(), Waker::default());
    present.create(talk("p"));
    let before = present.open().cloned();
    present.restyle_before = before;
    present.apply_theme(themes::ARENA);
    assert_eq!(present.steps().0, Some("Style: Arena"));
    present.rename("Written since");
    present.undo_restyle();
    let open = present.open().expect("open");
    assert_eq!((open.theme.as_str(), open.name.as_str()), (themes::PAPER, "Written since"));
    assert!(present.restyle_before.is_none());
}

fn png(side: i32) -> Vec<u8> {
    let mut surface = surfaces::raster_n32_premul((side, side)).expect("a surface");
    let image = surface.image_snapshot();
    image.encode(None, EncodedImageFormat::PNG, None).expect("a PNG").as_bytes().to_vec()
}

#[test]
fn a_picture_added_is_decoded_beside_the_window_and_read_again_another_day() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    let (name, size) = present.put_media(png(12), "PNG").expect("kept");
    assert_eq!(size, (12, 12), "its size is known at once");
    assert!(present.picture(&name).is_none() && !present.settled([name.as_str()]));
    present.fetch();
    assert_eq!(present.busy.len(), 1, "it is not asked of the folder as well");
    assert_eq!(settle(&mut present), Vec::<String>::new());
    assert_eq!(present.picture(&name).expect("seen").width(), 12);
    assert!(present.put_media(b"not a picture".to_vec(), "png").is_err());
    present.flush_now();
    let mut later = holder(&root);
    assert!(later.picture(&name).is_none() && !later.settled([name.as_str()]));
    later.fetch();
    settle(&mut later);
    assert_eq!(later.picture(&name).expect("decoded").width(), 12);
    assert!(later.settled([name.as_str(), "../no name"]));
}

#[test]
fn a_picture_too_large_or_of_no_pixels_is_refused_in_words() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    let sized = |w: i32, h: i32| {
        let mut surface = surfaces::raster_n32_premul((w, h)).expect("a surface");
        surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None).expect("a PNG").as_bytes().to_vec()
    };
    let refused = |present: &mut Presentations, bytes: Vec<u8>| present.put_media(bytes, "png").expect_err("refused");
    let sides = "Use a picture of at most 8192 pixels per side and 24 megapixels.";
    assert_eq!(refused(&mut present, sized(8_193, 1)), sides);
    assert_eq!(refused(&mut present, sized(1, 8_193)), sides);
    assert_eq!(refused(&mut present, sized(6_000, 4_001)), sides);
    assert_eq!(refused(&mut present, vec![0; 16 * 1024 * 1024 + 1]), "Use a picture up to 16 MB.");
    assert!(present.busy.is_empty() && present.put_media(sized(8_192, 1), "png").is_ok());
    settle(&mut present);
    // One whose head can be read and whose pixels cannot is said when it is known. A damaged one is drawn as far as it goes.
    let name = media_name(b"made up", "png").expect("a name");
    let said = present.did(Done::Kept(name.clone(), None, Ok(())));
    assert_eq!(said.as_deref(), Some("That is not a picture Neue can read."));
    assert!(present.picture(&name).is_none() && present.settled([name.as_str()]));
}

#[test]
fn one_that_cannot_be_written_is_not_tried_at_every_edit_of_another() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    in_the_way(&root, "a");
    present.create(talk("a"));
    present.flush();
    assert_eq!(settle(&mut present).len(), 1);
    present.create(talk("b"));
    settle(&mut present);
    present.tick(0);
    for at in 1..=50 {
        present.rename(&format!("Named {at}"));
        assert!(present.busy.is_empty(), "no thread for each edit");
        present.tick(at);
    }
    let due = present.wakes().expect("b's own");
    // It is tried once beside the other's own write, and what was said is not said again.
    present.tick(due);
    assert_eq!(present.busy.len(), 2);
    assert_eq!(settle(&mut present), Vec::<String>::new());
    assert!(present.saving() && present.save_problem.is_some() && present.wakes().is_none());
    cleared(&root, "a");
    present.rename("Once more");
    present.tick(due);
    let due = present.wakes().expect("b's own");
    present.tick(due);
    settle(&mut present);
    assert!(on_disk(&root, "a").is_some() && !present.saving() && present.save_problem.is_none());
}

#[test]
fn a_picture_that_is_not_here_is_asked_for_once_until_the_folder_is_read_again() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    let name = media_name(&png(9), "png").expect("a name");
    assert!(present.picture(&name).is_none());
    present.fetch();
    settle(&mut present);
    assert!(present.picture(&name).is_none() && present.settled([name.as_str()]));
    present.fetch();
    assert!(present.busy.is_empty(), "it is not asked for at every frame");
    Files::new(Some(root.clone())).put_media(&name, &png(9)).expect("it came");
    present.load();
    settle(&mut present);
    assert!(present.picture(&name).is_none());
    present.fetch();
    settle(&mut present);
    assert!(present.picture(&name).is_some());
}

/// Two edits wait as a restore puts both back: the copy kept of the first wrote the second over what came back (B1337).
#[test]
fn of_two_that_wait_neither_is_written_over_what_a_restore_put_back() {
    for order in [["p", "q"], ["q", "p"]] {
        for refused in [true, false] {
            let (_dir, root) = folder();
            let mut present = holder(&root);
            for id in ["p", "q"] {
                present.create(talk(id));
                present.flush_now();
            }
            let files = Files::new(Some(root.clone()));
            let as_it_was = files.read_all().library;
            for id in ["p", "q"] {
                let one = as_it_was.iter().find(|p| p.id == id).expect("there");
                present.open_it(one);
                present.rename(&format!("{id} edited"));
                if refused {
                    root.remove_file(&format!("present/{id}.json")).expect("gone");
                    in_the_way(&root, id);
                    present.flush_now();
                }
            }
            if refused {
                for one in &as_it_was {
                    cleared(&root, &one.id);
                    files.write(one, 1).expect("put back");
                }
            }
            present.open = None;
            let waited = present.pending.len();
            let back = order.map(|id| Presentation::clone(as_it_was.iter().find(|p| p.id == id).expect("there")));
            let said = present.put_back(back.to_vec());
            present.flush_now();
            settle(&mut present);
            assert_eq!(said.matches("is kept as").count(), waited, "{said}");
            let here = Files::new(Some(root.clone())).read_all().library;
            assert_eq!(here.iter().filter(|p| p.name.ends_with(" edited (copy)")).count(), waited);
            if refused {
                assert_eq!(waited, 2);
                assert!(["p", "q"].iter().all(|id| on_disk(&root, id).is_some_and(|p| p.name == "A made-up talk")));
            }
        }
    }
}

/// A write that waits for its turn at the file as the restore ends landed on what came back (B1337).
#[test]
fn a_write_already_on_its_way_is_not_put_over_what_a_restore_put_back() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    present.create(talk("p"));
    present.flush_now();
    let kept = root.read("present/p.json").expect("kept");
    present.rename("Changed since");
    let (late, turn) = (Arc::clone(&present.pending[0].of), present.pending[0].turn);
    present.came_back([("present/p.json", kept.as_slice())].into_iter());
    present.files.write(&late, turn).expect("passed over");
    assert_eq!(root.read("present/p.json").expect("there"), kept);
    // What is changed after is written as ever.
    present.rename("Changed after");
    present.flush_now();
    assert_eq!(on_disk(&root, "p").expect("there").name, "Changed after");
}

/// The library shows what a restore put back too, and no other's: opened from there as it was, the next edit of it would be of the
/// version it replaced.
#[test]
fn what_a_restore_put_back_is_what_the_library_opens() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    for id in ["q", "p"] {
        present.create(talk(id));
        present.flush_now();
    }
    let kept = root.read("present/p.json").expect("kept");
    for id in ["q", "p"] {
        let it = present.library.iter().find(|p| p.id == id).cloned().expect("there");
        present.open_it(&it);
        present.rename(&format!("{id} since"));
        present.flush_now();
    }
    present.rename("p refused");
    present.open = None;
    root.write("present/p.json", &kept).expect("put back");
    present.came_back([("present/p.json", kept.as_slice())].into_iter());
    let called = |id: &str| present.library.iter().find(|p| p.id == id).map(|p| p.name.clone());
    assert_eq!((called("p").as_deref(), called("q").as_deref()), (Some("A made-up talk"), Some("q since")));
}

/// The editor goes to a slide the restored one has, and holds nothing of what it had on the one before; a slide that is there still
/// stays in view.
#[test]
fn a_restored_presentation_is_open_at_a_slide_it_has() {
    for (at, then) in [("s2", "s2"), ("s9", "s1")] {
        let (_dir, root) = folder();
        let mut present = holder(&root);
        present.create(talk("p"));
        present.flush_now();
        let kept = root.read("present/p.json").expect("kept");
        present.edit("A slide more", None, |mut p, _| {
            p.slides.push(Slide { elements: vec![Element::new("z", Element::TEXT)], ..Slide::new("s9") });
            p
        });
        present.flush_now();
        present.turn_to(Some(at));
        (present.selection, present.writing) = (vec!["z".into()], Some("z".into()));
        root.write("present/p.json", &kept).expect("put back");
        present.came_back([("present/p.json", kept.as_slice())].into_iter());
        assert_eq!(present.slide().map(|slide| slide.id.as_str()), Some(then), "from {at}");
        assert_eq!((present.selection.len(), present.writing.as_deref()), (0, None));
    }
}

/// What a presentation goes through, drawn by a seed one thing after another, with the disk refusing what it is given now and then: every
/// other one is as it was after each, the one open is the library's, and once the disk takes them all of them are in their files.
#[test]
fn every_talk_is_as_it_was_left_whatever_is_done() {
    for seed in 1..=150_u64 {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut below = |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            usize::try_from((state >> 11) % n as u64).expect("small")
        };
        let (_dir, root) = folder();
        let [there, away] = ["present", "present-away"].map(|name| root.file_path(name).expect("a path"));
        let mut present = holder(&root);
        present.ensure_loaded();
        let (mut time, mut refuses) = (0, false);
        for id in ["p", "q"] {
            present.create(talk(id));
            present.rename(&format!("The first {id}"));
        }
        let all = |present: &Presentations| -> Vec<(String, String, usize)> {
            let mut all: Vec<_> =
                present.library.iter().map(|p| (p.id.clone(), p.name.clone(), p.slides.len())).collect();
            all.sort();
            all
        };
        for step in 0..50 {
            let before = all(&present);
            time += i64::try_from(below(600)).expect("small");
            let one = present.library.get(below(present.library.len().max(1))).cloned();
            let mut about = present.open().map(|open| open.id.clone());
            match (below(17), one) {
                (0..=3, _) => present.rename(&format!("Name {step}")),
                (4, _) => present.edit("A slide", None, |mut p, random| {
                    p.slides.push(Slide::new(present_ids::next("s", random)));
                    p
                }),
                (5, Some(one)) => present.open_it(&one),
                (6, _) => present.close(),
                (7, _) => present.create(talk(&format!("new{step}"))),
                (8, Some(one)) => drop(present.duplicate(&one)),
                // A folder that is away has nothing to delete, and it comes back with it.
                (9, Some(one)) if !refuses && below(3) == 0 => {
                    about = Some(one.id.clone());
                    present.delete(&one.id);
                }
                (10, _) => drop(present.undo()),
                (11, _) => drop(present.redo()),
                (12, _) => present.flush(),
                (13, _) => present.tick(time),
                (14, _) => drop(present.follow()),
                // As a sync puts it there.
                (15, Some(one)) if !refuses => {
                    settle(&mut present);
                    let came = Presentation { name: format!("Came {step}"), ..(*one).clone() };
                    let text = present_codec::encode(&came).expect("its text");
                    if present.came_elsewhere(&one.id, &text) {
                        about = Some(one.id.clone());
                        root.create_dir("present")
                            .and_then(|()| root.write(&format!("present/{}.json", one.id), text.as_bytes()))
                            .expect("written");
                        present.load();
                    }
                }
                _ => {
                    settle(&mut present);
                    root.create_dir("present")
                        .or_else(|why| if refuses { Ok(()) } else { Err(why) })
                        .expect("a folder");
                    takes(&there, &away, refuses);
                    refuses = !refuses;
                }
            }
            let now = all(&present);
            for was in before.iter().filter(|was| about.as_ref() != Some(&was.0)) {
                assert!(now.contains(was), "seed {seed}, step {step}: {was:?} is gone from {now:?}");
            }
            let open = present.open().map(|open| (open.id.clone(), open.name.clone(), open.slides.len()));
            assert!(open.as_ref().is_none_or(|open| now.contains(open)), "seed {seed}, step {step}: {open:?}");
        }
        settle(&mut present);
        if refuses {
            takes(&there, &away, true);
        }
        present.flush_now();
        assert!(!present.unsaved());
        let mut next = holder(&root);
        next.ensure_loaded();
        assert_eq!(all(&next), all(&present), "seed {seed}");
    }
}

/// The folder `there` put out of reach, a file in its place, or back (`yes`).
fn takes(there: &std::path::Path, away: &std::path::Path, yes: bool) {
    if yes {
        std::fs::remove_file(there).and_then(|()| std::fs::rename(away, there)).expect("back");
    } else {
        std::fs::rename(there, away).and_then(|()| std::fs::write(there, "in its way")).expect("away");
    }
}
