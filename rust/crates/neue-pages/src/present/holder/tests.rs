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
fn a_write_that_fails_is_said_and_made_good_by_the_next() {
    let (_dir, root) = folder();
    root.create_dir("present").expect("made");
    root.write("present/p.json", b"a later build's").expect("written");
    let mut present = holder(&root);
    present.create(talk("p"));
    present.flush();
    let said = settle(&mut present);
    assert!(said.len() == 1 && said[0].starts_with("Presentation could not be saved. "), "{said:?}");
    assert!(present.saving() && present.save_problem.is_some());
    assert_eq!(present.wakes(), Some(i64::MAX), "it does not ask again by itself");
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
fn a_picture_added_is_seen_at_once_and_read_again_another_day() {
    let (_dir, root) = folder();
    let mut present = holder(&root);
    let name = present.put_media(png(12), "PNG").expect("kept");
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
