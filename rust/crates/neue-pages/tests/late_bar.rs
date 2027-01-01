//! What comes into the bar while the window is looked at moves no press that stands in it (B1738): *Update*, once GitHub has answered, a
//! download's figure and the word of a sync.

use neue_pages_common as common;

use common::window::Window;
use neue_pages::builder::Form;
use neue_pages::shell::{PageId, Work};

/// What gives its room: a name, with the word on its legality that stands at its end, and the command line at rest.
const GIVES: [&str; 3] = ["action:deck-name", "action:legality", "duel:bar:command"];

/// Every press in the bar, and where it stands.
fn presses(w: &Window, foot: f32) -> Vec<(String, [f32; 4])> {
    let all = w.hands.page.presses().into_iter().filter(|(_, at)| at[3] <= foot && at[2] > at[0]);
    all.map(|(press, at)| (press.name.clone(), at)).filter(|(name, _)| !GIVES.contains(&name.as_str())).collect()
}

fn came(w: &mut Window, what: &str) {
    let app = &mut w.hands.app;
    match what {
        "update" => app.update = Some("9.9.9".into()),
        "sync" => app.syncing = true,
        _ => {
            app.work =
                Some(Work { label: "Updating cards".into(), figure: "12%".into(), detail: "From YGOPRODeck".into() });
        }
    }
    w.settled();
}

/// What moved or went as `what` came, by name.
fn moved((form, size, density): (Form, (i32, i32), f32), page: PageId, name: &str, what: &str) -> Vec<String> {
    let mut w = Window::over(form, size, density, page);
    w.hands.app.builder.name = name.into();
    w.settled();
    w.settled();
    let foot = 60.0 * density;
    let was = presses(&w, foot);
    came(&mut w, what);
    let now = presses(&w, foot);
    let same = |a: &[f32; 4], b: &[f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01);
    was.iter().filter(|(name, at)| !now.iter().any(|(n, b)| n == name && same(at, b))).map(|(n, _)| n.clone()).collect()
}

#[test]
fn what_comes_late_moves_no_press_that_stands() {
    let forms = [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Desk, (1440, 900), 1.0),
        (Form::Desk, (1366, 768), 1.0),
        (Form::Desk, (1280, 800), 1.0),
        (Form::Desk, (1000, 720), 1.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Tablet, (1600, 2560), 2.0),
        (Form::Phone { tall: true }, (1080, 2340), 3.0),
        (Form::Phone { tall: true }, (1236, 2676), 3.0),
        (Form::Phone { tall: false }, (2340, 1080), 3.0),
    ];
    let mut wrong = Vec::new();
    for of in forms {
        for page in PageId::ALL {
            for what in ["update", "work", "sync"] {
                // The builder's bar holds the most, and a name of each length leaves something else of it.
                let names = [
                    "deck",
                    "Paper Lanterns",
                    "Paper Lanterns, second of its name",
                    "Lanterns of the whole long harbour, spring",
                ];
                for name in names.into_iter().take(if page == PageId::Builder { 4 } else { 1 }) {
                    let moved = moved(of, page, name, what);
                    if !moved.is_empty() {
                        wrong.push(format!("{:?} {page:?} {name} {what}: {moved:?}", of.1));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} moved:\n{}", wrong.len(), wrong.join("\n"));
}

/// With letters as large as they go nothing of it is lost either, whether there is room to stand still or not.
#[test]
fn what_comes_late_is_there_in_every_bar_and_hides_nothing() {
    for (form, size, density) in [
        (Form::Desk, (1440, 900), 1.0),
        (Form::Tablet, (1600, 2560), 2.0),
        (Form::Phone { tall: true }, (1080, 2340), 3.0),
        (Form::Phone { tall: true }, (720, 1280), 2.0),
    ] {
        for page in PageId::ALL {
            for letters in [1.0, 2.0] {
                let mut w = Window::over(form, size, density, page);
                w.hands.app.font_scale = letters;
                w.settled();
                came(&mut w, "update");
                let at = w.hands.page.press_at("shell:update");
                let at = at.unwrap_or_else(|| panic!("{size:?} {page:?} at {letters}: no Update"));
                assert!(at[0] >= 0.0 && at[2] <= size.0 as f32, "{size:?} {page:?} at {letters}: {at:?}");
                let over: Vec<_> = presses(&w, at[3].max(60.0 * density))
                    .into_iter()
                    .filter(|(name, b)| name != "shell:update" && b[0] + 0.5 < at[2] && at[0] + 0.5 < b[2])
                    .filter(|(_, b)| b[1] < at[3] && at[1] < b[3])
                    .collect();
                assert!(over.is_empty(), "{size:?} {page:?} at {letters}: {at:?} over {over:?}");
            }
        }
    }
}
