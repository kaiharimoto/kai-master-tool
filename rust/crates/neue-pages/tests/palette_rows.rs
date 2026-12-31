//! What a row of the palette says of itself, for Claude at the desk runs one by its words (improvement 28).

mod common;

use common::window::Window;
use neue_core::json;
use neue_core::kotlinx::{self, Config};
use neue_core::operator::decision_log;
use neue_pages::builder::Form;
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;

/// Every row that is no action and does not say that it is the person's is run, on each page: none moves a setting, which the 30-day law
/// would never hear of, and none opens the system's own window for a file.
#[test]
fn a_row_that_changes_a_setting_or_asks_for_a_file_says_so() {
    // How a pane stands is no decision of anybody's: what is opened there opens it.
    const VIEWS: &[&str] = &["ai.panelOpen"];
    let settings = |w: &Window| {
        let app = &w.hands.app;
        let config = Config { encode_defaults: true, ..Config::DEFAULT };
        let text = kotlinx::encode(app.settings(), &config).expect("settings");
        let of = json::parse(&text).expect("JSON").as_object().expect("an object").clone();
        (of, format!("{:?} {:?}", app.builder.prefs.foil, app.builder.format))
    };
    let mut ran = Vec::new();
    for page in PageId::ALL {
        let rows = |w: &Window| w.hands.shell.commands(&w.hands.app);
        let open = || {
            let mut w = Window::bare(Form::Desk, (1920, 1200), 1.0);
            common::ai::connected(&mut w.hands.app);
            w.hands.app.go(page, None);
            w.settled();
            w
        };
        for row in rows(&open()).into_iter().filter(|row| row.action.is_none()) {
            if ran.contains(&row.label) {
                continue;
            }
            ran.push(row.label.clone());
            let mut w = open();
            let before = settings(&w);
            w.hands.app.asked.clear();
            (*row.does)(&mut w.hands.app);
            let after = settings(&w);
            let mut sets: Vec<String> =
                decision_log::changes(&before.0, &after.0, 0).into_iter().map(|change| change.path).collect();
            sets.retain(|path| !VIEWS.contains(&path.as_str()));
            sets.extend((after.1 != before.1).then(|| "the builder's own".to_string()));
            let file = |ask: &Ask| {
                matches!(ask, Ask::ImportFile | Ask::ChoosePicture | Ask::ChooseTalk)
                    || matches!(
                        ask,
                        Ask::Keep { .. } | Ask::KeepPicture { .. } | Ask::KeepDocument { .. } | Ask::KeepFile { .. }
                    )
            };
            let asks = w.hands.app.asked.iter().any(file);
            assert_eq!(
                !sets.is_empty() || asks,
                row.kais.is_some(),
                "\u{201c}{}\u{201d} on {page:?}: settings {sets:?}, a file {asks}",
                row.label
            );
        }
    }
    assert!(ran.len() > 30 && ran.iter().any(|row| row == "Play Genesys"), "{ran:?}");
}
