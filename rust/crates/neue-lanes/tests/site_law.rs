//! `SiteLawTest`: the person's guide goes up on their own site only by their click, so nothing of Ai's, no action, no tool
//! and no setting names what publishes it.

use std::fs;
use std::path::{Path, PathBuf};

use neue_core::ai::ai_tools;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::site::{site_head, site_publish};
use neue_core::stored::generated::NeuePreferences;

/// What a source names to reach the site.
const REACHES: &[&str] =
    &["site_publish", "site_head", "SitePublish", "SiteHead", "SiteState", "core::site", "crate::site", "pages::site"];

/// The files that may: the site's own, the dialog where the person says yes and the settings where they update it and take it
/// down, the lane that asks it and that lane's lists, and the memory guard's test, which waits for a made-up site taken down.
/// Nothing under `ai/` ever does.
const MAY: &[&str] = &[
    // What an older build reads of each made-up document, the site's file among them: a tool of the desk's, in no app.
    "xtask/src/older_kinds.rs",
    // The round trip of every store: a made-up guide put up on a stand-in, by its Publish.
    "neue-app/tests/every_store.rs",
    "neue-app/tests/every_store/stands.rs",
    // What the memory guard waits for, a guide on its way up among it.
    "neue-host/tests/waits.rs",
    // The help's pictures: what the dialog and Settings say, over a made-up repository that answers nothing. No guide goes up.
    "neue-pages/examples/help_pictures.rs",
    "neue-core/src/site/mod.rs",
    "neue-core/src/site/git_blob.rs",
    "neue-core/src/site/site_head.rs",
    "neue-core/src/site/site_publish.rs",
    "neue-core/tests/git_blob.rs",
    // A made-up site taken down, to see that a restart for memory waits for it.
    "neue-host/tests/waits.rs",
    "neue-lanes/src/lib.rs",
    "neue-lanes/src/mutants/site.rs",
    "neue-lanes/src/site.rs",
    "neue-lanes/tests/coverage.rs",
    // Every reader of a stored file handed a hurt one: it reads the site's file and writes it as text, and puts nothing up.
    "neue-lanes/tests/hurt/again.rs",
    // Names the file's path alone, among those whose sentences say the settings' old places until the switch.
    "neue-lanes/tests/settings_places.rs",
    "neue-lanes/tests/site_law.rs",
    "neue-lanes/tests/sync_pins.rs",
    "neue-pages/src/pages/settings/site.rs",
    "neue-pages/src/site.rs",
    "neue-pages/tests/guide_pins.rs",
    "neue-pages/tests/site.rs",
];

/// The files that name one thing of it, and all they may name: with these taken out, nothing that reaches the site is left.
const ONLY: &[(&str, &[&str])] = &[
    // The check of a copied data folder reads `site/site.json` and writes it again beside it, in memory.
    (
        "neue-store/src/files.rs",
        &["use neue_core::site::site_publish;", "site_publish::read(Some(t))", "site_publish::write(&"],
    ),
    // A deck deleted takes its guide down with it.
    ("neue-pages/src/library.rs", &["crate::site::forget_deck(app, id);"]),
    // A deck another device deleted leaves its guide up, and the person is told.
    ("neue-pages/src/sync/window.rs", &["crate::site::deleted_elsewhere(app, id);"]),
    // The reader's Publish asks the person, in a dialog.
    ("neue-pages/src/reader/page.rs", &["crate::site::ask(app, &self.deck)"]),
    // The help's pictures: what the dialog and Settings say, over a made-up repository that answers nothing. No guide goes up.
    (
        "neue-pages/examples/help_pictures.rs",
        &[
            "use neue_pages::site::{self, Reach};",
            "site::ask(&mut w.hands.app, \"d1\");",
            "site::follow(&mut w.hands.app);",
            "site::reached_by(&mut w.hands.app, Arc::new(Empty), secrets);",
        ],
    ),
    // The settings page looks again whether the guide changed as it opens.
    ("neue-pages/src/pages/settings/rows.rs", &["crate::site::refresh(app);"]),
    // The window hears how it ended, and hands over the way there, which goes nowhere by itself.
    ("neue-host/src/lib.rs", &["neue_pages::site::follow(&mut self.app);"]),
    ("neue-app/src/main.rs", &["neue_pages::site::reached_by(app,"]),
    ("neue-app/src/ways.rs", &["use neue_pages::site::Reach;"]),
    ("neue-android/src/shell.rs", &["neue_pages::site::reached_by(&mut host.app,"]),
    ("neue-android/src/ways.rs", &["use neue_pages::site::Reach;"]),
];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a folder of sources") {
        let path = entry.expect("a file").path();
        if path.is_dir() {
            if path.file_name().is_none_or(|n| n != "target") {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn only_the_persons_own_way_reaches_the_site() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().expect("the crates");
    let mut all = Vec::new();
    sources(&crates, &mut all);
    assert!(all.len() > 500, "read {} files", all.len());
    let mut found = Vec::new();
    for file in all {
        let mut text = fs::read_to_string(&file).expect("a source file");
        for (name, only) in ONLY.iter().filter(|(name, _)| file.ends_with(name)) {
            for allowed in *only {
                assert_eq!(text.matches(allowed).count(), 1, "{name} names {allowed} once");
                text = text.replace(allowed, "");
            }
        }
        if REACHES.iter().any(|word| text.contains(word)) {
            found.push(file.strip_prefix(&crates).expect("under the crates").to_string_lossy().replace('\\', "/"));
        }
    }
    found.retain(|f| !MAY.contains(&f.as_str()));
    assert!(found.is_empty(), "these reach the site: {found:?}");
    assert!(MAY.iter().all(|f| !f.contains("/ai/")), "Ai's code is named among them");
}

/// What puts a guide up, updates it or takes it down, and the one place that asks for each: a press of the person's.
#[test]
fn each_way_up_and_down_is_one_press() {
    let pages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../neue-pages/src");
    let mut all = Vec::new();
    sources(&pages, &mut all);
    let texts: Vec<(String, String)> = all
        .iter()
        .map(|file| (file.to_string_lossy().replace('\\', "/"), fs::read_to_string(file).expect("a source file")))
        .collect();
    let asked = |word: &str| -> Vec<String> {
        let each = texts.iter().flat_map(|(name, text)| std::iter::repeat_n(name.clone(), text.matches(word).count()));
        each.collect()
    };
    for (word, place) in [
        ("site::update(", "pages/settings/site.rs"),
        ("site::take_down(", "pages/settings/site.rs"),
        ("site.publish(app, &asking.deck)", "src/site.rs"),
        ("site.publish(app, &deck)", "src/site.rs"),
        // The second yes, to a list that came whole from YGOPRODeck.
        ("site.publish(app, &came.deck)", "src/site.rs"),
    ] {
        let places = asked(word);
        assert!(places.len() == 1 && places[0].ends_with(place), "{word}: {places:?}");
    }
    assert_eq!(asked("site.publish("), asked("site.publish(app, &"), "and there is no other");
    // The dialog where the person says yes, asked for by the reader's Publish.
    let asks = asked("site::ask(");
    assert!(asks.len() == 1 && asks[0].ends_with("reader/page.rs"), "{asks:?}");
}

#[test]
fn the_files_put_up_are_these_and_no_others() {
    assert_eq!(
        site_publish::files(),
        ["index.html", "favicon.svg", "favicon.ico", "apple-touch-icon.png", "mark-192.png", "mark-512.png"]
    );
    assert!(site_publish::files()[1..] == *site_head::ASSETS && site_publish::PAGE == "index.html");
}

#[test]
fn no_action_tool_or_setting_names_it() {
    let action = DeskAction::ENTRIES.iter().map(|a| a.name()).find(|a| a.contains("SITE") || a.contains("PUBLISH"));
    assert_eq!(action, None, "a key or run_action could publish");
    let tools: Vec<&str> = ai_tools::all().iter().map(|t| t.name.as_ref()).collect();
    assert!(tools.len() > 50, "{} tools", tools.len());
    let tool = tools.iter().find(|t| t.contains("site") || t.contains("publish"));
    assert_eq!(tool, None, "a tool reaches the site");
    let settings = kotlinx::constant::<NeuePreferences>("{}")
        .write(&Config { encode_defaults: true, ..Config::DEFAULT })
        .expect("settings are written");
    let settings = settings.as_object().expect("an object");
    let named =
        settings.keys().find(|k| k.to_lowercase().starts_with("site") || k.to_lowercase().starts_with("publish"));
    assert_eq!(named, None, "a setting names the site");
    assert!(site_publish::STATE.starts_with("site/") && site_publish::TOKEN.starts_with("site:"));
}
