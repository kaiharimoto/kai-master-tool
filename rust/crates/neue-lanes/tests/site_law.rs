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
    &["site_publish", "site_head", "SitePublish", "SiteHead", "SiteState", "core::site", "crate::site"];

/// The files that may: the site's own, the lane that asks it and that lane's lists. The dialog where the person says yes
/// joins them by name when it is ported. Nothing under `ai/` ever does.
const MAY: &[&str] = &[
    "neue-core/src/site/mod.rs",
    "neue-core/src/site/site_head.rs",
    "neue-core/src/site/site_publish.rs",
    "neue-lanes/src/lib.rs",
    "neue-lanes/src/mutants/site.rs",
    "neue-lanes/src/site.rs",
    "neue-lanes/tests/coverage.rs",
    "neue-lanes/tests/site_law.rs",
    "neue-pages/tests/guide_pins.rs",
];

/// The check of a copied data folder reads `site/site.json` and writes it again beside it, in memory. That is all of the site
/// it may name: with these three taken out of it, nothing that reaches the site is left.
const CHECKS: (&str, [&str; 3]) = (
    "neue-store/src/files.rs",
    ["use neue_core::site::site_publish;", "site_publish::read(Some(t))", "site_publish::write(&"],
);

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
        if file.ends_with(CHECKS.0) {
            for allowed in CHECKS.1 {
                assert_eq!(text.matches(allowed).count(), 1, "{} names {allowed} once", CHECKS.0);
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
