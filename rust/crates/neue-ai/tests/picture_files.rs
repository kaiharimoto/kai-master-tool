//! `PictureFilesTest`, by name: a picture is only ever read out of the pictures' own folder.

use std::fs;
use std::path::Path;

use neue_ai::picture_files::{inside, of_conversation};

fn put(root: &Path, path: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("a folder")).expect("made");
    fs::write(file, "not a picture").expect("written");
}

#[test]
fn a_name_that_leads_elsewhere_is_no_picture() {
    let data = tempfile::tempdir().expect("a folder");
    let ai = data.path().join("ai");
    for file in ["kept.txt", "ai/MEMORY.md", "ai/sessions/s.json", "ai/images-more/s/a.png", "ai/images/s/a.png"] {
        put(data.path(), file);
    }
    assert_eq!(of_conversation(&ai, "images/s/a.png"), Some(ai.join("images/s/a.png")));
    let outside = data.path().join("kept.txt").display().to_string();
    for name in [
        "../kept.txt",
        "images/../../kept.txt",
        "images/s/../../../kept.txt",
        "images/s/../s/a.png",
        "images/./s/a.png",
        "images//s/a.png",
        &outside,
        &format!("images/{outside}"),
        "C:/kept.txt",
        "C:kept.txt",
        "images/C:/kept.txt",
        "images/s/a.png:more",
        "..\\kept.txt",
        "images\\..\\..\\kept.txt",
        "images/s\\a.png",
        "//made-up/kept.txt",
        "\\\\made-up\\kept.txt",
        "MEMORY.md",
        "sessions/s.json",
        "images-more/s/a.png",
        "images",
        "images/",
        "images/s",
        "images/s/",
        "",
        " ",
        "images/s/a.png\0",
        "images/s/none.png",
    ] {
        assert_eq!(of_conversation(&ai, name), None, "{name}");
    }
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_out_is_no_picture_and_the_folder_may_be_one_itself() {
    use std::os::unix::fs::symlink;

    let data = tempfile::tempdir().expect("a folder");
    let ai = data.path().join("ai");
    for file in ["kept.txt", "ai/images/s/real.png"] {
        put(data.path(), file);
    }
    let link = |at: &str, to: &Path| symlink(to, data.path().join(at)).expect("linked");
    link("ai/images/s/a.png", &data.path().join("kept.txt"));
    link("ai/images/away", data.path());
    link("ai/images/s/near.png", &ai.join("images/s/real.png"));
    link("moved", &ai);
    assert_eq!(of_conversation(&ai, "images/s/a.png"), None);
    assert_eq!(of_conversation(&ai, "images/away/kept.txt"), None);
    assert!(of_conversation(&ai, "images/s/near.png").is_some());
    assert!(of_conversation(&data.path().join("moved"), "images/s/real.png").is_some());
}

#[test]
fn a_courses_picture_is_read_in_its_own_folder() {
    let data = tempfile::tempdir().expect("a folder");
    put(data.path(), "courses/c/pictures/1/2.png");
    put(data.path(), "courses/c/course.json");
    let folder = data.path().join("courses/c/pictures/1");
    assert_eq!(inside(&folder, "2.png"), Some(folder.join("2.png")));
    let whole = folder.join("2.png").display().to_string();
    for name in ["../../course.json", "../1/2.png", "", ".", "..", &whole] {
        assert_eq!(inside(&folder, name), None, "{name}");
    }
}
