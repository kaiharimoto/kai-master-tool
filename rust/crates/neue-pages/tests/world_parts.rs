//! What the World's page works out with nothing drawn: Files' tree, the icons' cells, the taskbar's names and clock, what the
//! launcher finds, the desktop's own keys, a chart's axis. Kotlin's are in `:neue` (`neue-lanes/tests/world_pins.rs`).

mod common;

use common::window::Window;
use common::worlds;
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::world::AI;
use neue_pages::builder::Form;
use neue_pages::pages::world::boards::{axis, numeric};
use neue_pages::pages::world::{
    Opens, cell_under, clock_words, default_cells, desk_key, editor_summary, files_rows, found, language_of, run_words,
    taskbar_cells, terminal_summary, tree,
};
use neue_pages::shell::App;
use neue_pages::world::{LineKind, Worlds};

fn list(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_string()).collect()
}

fn seeded() -> Window {
    let mut w = Window::bare(Form::Desk, (1366, 768), 1.0);
    worlds::seed(&mut w.hands.app, false);
    w
}

fn world<R>(w: &mut Window, does: impl FnOnce(&mut Worlds, &mut App) -> R) -> R {
    w.hands.app.with(does)
}

#[test]
fn a_folder_is_named_once_however_its_files_came() {
    let files = list(&["notes/b.md", "a.js", "lib/x.js", "notes/a.md", "lib/deep/y.js", "a.js", "Z.js"]);
    let said: Vec<(String, i32, bool)> = tree(&files).into_iter().map(|r| (r.name, r.depth, r.folder)).collect();
    let row = |name: &str, depth, folder| (name.to_string(), depth, folder);
    let expected = [
        row("Z.js", 1, false),
        row("a.js", 1, false),
        row("lib", 1, true),
        row("deep", 2, true),
        row("y.js", 3, false),
        row("x.js", 2, false),
        row("notes", 1, true),
        row("a.md", 2, false),
        row("b.md", 2, false),
    ];
    assert_eq!(said, expected);
    let folders: Vec<String> = tree(&files).into_iter().filter(|r| r.folder).map(|r| r.path).collect();
    assert_eq!(folders, ["lib/", "lib/deep/", "notes/"]);
}

#[test]
fn ai_s_apps_stand_under_the_world_s_files_with_their_code() {
    let mut w = seeded();
    let paths = world(&mut w, |x, _| {
        x.desk.apps = vec![AppManifest::new("dice")];
        files_rows(x).into_iter().map(|r| (r.path, r.app)).collect::<Vec<_>>()
    });
    assert_eq!(paths[0].0, "files/");
    let last: Vec<(&str, Option<&str>)> =
        paths[paths.len() - 3..].iter().map(|(p, a)| (p.as_str(), a.as_deref())).collect();
    assert_eq!(last, [("apps/", None), ("apps/dice/", None), ("apps/dice/main.js", Some("dice"))]);
}

#[test]
fn an_icon_s_cell_is_the_one_under_its_corner() {
    let apps: Vec<AppManifest> = ["a", "b", "c"].iter().map(|slug| AppManifest::new(slug)).collect();
    let cells = default_cells(&apps, 2);
    assert_eq!((cells[0].0.as_str(), cells[0].1, cells[7].1), ("files", (0, 0), (0, 7)));
    assert_eq!(cells[8..].iter().map(|c| c.1).collect::<Vec<_>>(), [(1, 0), (1, 1), (2, 0)]);
    assert_eq!(cells[8].0, "app:a");
    // The first column begins at 16; the others stand 28 lower, under their name.
    assert_eq!((cell_under(16.0, 16.0), cell_under(-90.0, -300.0)), ((0, 0), (0, 0)));
    assert_eq!((cell_under(63.0, 55.0), cell_under(65.0, 57.0)), ((0, 0), (1, 0)));
    assert_eq!((cell_under(112.0, 16.0 + 28.0 + 240.0), cell_under(16.0, 16.0 + 239.0)), ((1, 3), (0, 3)));
}

#[test]
fn the_taskbar_has_the_pinned_then_the_opened_each_once() {
    let cells =
        taskbar_cells(&list(&["files", "editor"]), &list(&["app:a", "gone"]), &list(&["editor", "app:a", "library"]));
    assert_eq!(cells, ["files", "editor", "app:a", "library"]);
}

#[test]
fn the_clock_says_the_turn_s_time_and_a_run_its_tenths() {
    assert_eq!(clock_words("07:48", None), "07:48");
    assert_eq!(clock_words("07:48", Some(42_999)), "07:48 \u{b7} 0:42");
    assert_eq!(clock_words("07:48", Some(605_000)), "07:48 \u{b7} 10:05");
    assert_eq!(clock_words("07:48", Some(-5)), "07:48 \u{b7} 0:00");
    assert_eq!((run_words(0), run_words(12_390)), ("0.0 s".to_string(), "12.3 s".to_string()));
}

#[test]
fn the_launcher_finds_apps_worlds_pages_and_files_in_that_order() {
    let mut w = seeded();
    let kinds = |w: &mut Window, query: &str| {
        world(w, |x, _| found(x, query).into_iter().map(|f| (f.kind, f.title)).collect::<Vec<_>>())
    };
    assert_eq!(kinds(&mut w, "  "), []);
    let opens = kinds(&mut w, " OPEN ");
    let said: Vec<(&str, &str)> = opens.iter().map(|(kind, title)| (*kind, title.as_str())).collect();
    let expected = [("World", "deck openings"), ("Page", "Opens a starter"), ("File", "openings.js")];
    assert_eq!(said, expected);
    assert_eq!(kinds(&mut w, "edit"), [("App", "Editor".to_string())]);
    let first = world(&mut w, |x, _| found(x, "openings.js").remove(0).opens);
    assert_eq!(first, Opens::File("openings.js".into()));
    // Forty at the most.
    world(&mut w, |x, _| x.files = (0..90).map(|i| format!("f{i}.txt")).collect());
    assert_eq!(kinds(&mut w, ".txt").len(), 40);
}

#[test]
fn the_desktop_s_keys_stop_at_its_ends_and_walk_ai_s_apps_after_its_own() {
    let mut w = seeded();
    world(&mut w, |x, _| {
        x.desk.apps = vec![AppManifest { by: AI.into(), ..AppManifest::new("dice") }];
        assert!(!desk_key(x, "enter"), "nothing is picked");
        assert!(desk_key(x, "up"));
        assert_eq!(x.desk.selected_icon.as_deref(), Some("files"));
        assert!(desk_key(x, "left"));
        assert_eq!(x.desk.selected_icon.as_deref(), Some("files"));
        (0..12).for_each(|_| assert!(desk_key(x, "right")));
        assert_eq!(x.desk.selected_icon.as_deref(), Some("app:dice"));
        assert!(!desk_key(x, "tab") && !desk_key(x, "f"));
        x.desk.launcher_open = true;
        assert!(!desk_key(x, "down"), "the launcher has them");
        x.desk.launcher_open = false;
        assert!(desk_key(x, "enter"));
        assert_eq!(x.desk.desk.front.as_deref(), Some("app:dice"));
        assert!(!desk_key(x, "down"), "a window has them");
    });
}

#[test]
fn a_phone_s_line_about_an_app_says_where_it_stands() {
    let mut w = seeded();
    world(&mut w, |x, _| {
        assert_eq!(editor_summary(x), "openings.js \u{b7} line 17");
        assert_eq!(terminal_summary(x), "\u{2014} done in 96 ms, 2 board(s)");
        x.line(LineKind::Out, "x".repeat(100));
        assert_eq!(terminal_summary(x).len(), 80);
        (x.editor_path, x.terminal) = (None, Vec::new());
        assert_eq!((editor_summary(x), terminal_summary(x)), ("No file open".into(), "Nothing has run yet".into()));
    });
    let languages = ["a.js", "a.MJS", "lib/a.py", "notes.MD", "Makefile"].map(language_of);
    assert_eq!(languages, ["js", "js", "py", "md", "text"]);
}

#[test]
fn an_axis_goes_by_ones_twos_and_fives_round_what_it_holds() {
    assert_eq!(axis(0.3, 9.6), [0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
    assert_eq!(axis(-3.0, 11.0), [-5.0, 0.0, 5.0, 10.0, 15.0]);
    assert_eq!(axis(7.0, 7.0), [6.0, 6.5, 7.0, 7.5, 8.0]);
    assert_eq!(axis(100.0, 1_000.0), [0.0, 200.0, 400.0, 600.0, 800.0, 1_000.0]);
}

#[test]
fn a_number_is_figures_with_a_sign_or_a_per_cent_and_no_more() {
    for cell in ["3", "-3.5%", "\u{2212}12", "+1,000 %", "40.0%"] {
        assert!(numeric(cell), "{cell}");
    }
    for cell in ["", "%", "-", "3 of 5", "1e5", "T1", "--3", "4%%"] {
        assert!(!numeric(cell), "{cell}");
    }
}
