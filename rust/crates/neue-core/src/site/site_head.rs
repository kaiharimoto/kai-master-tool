//! `core/site/SiteHead.kt`: the published page's head: the mark as its icon, and what a link's previewer reads.
//!
//! Parity lane: `site-publish`.

use crate::kotlin;

/// `SiteHead.ASSETS`: the mark's files, written beside the page.
pub const ASSETS: &[&str] = &["favicon.svg", "favicon.ico", "apple-touch-icon.png", "mark-192.png", "mark-512.png"];

/// `SiteHead.PICTURE`: what a previewer shows.
pub const PICTURE: &str = "mark-512.png";

/// Where the tags go: straight after the page's charset, which must stay first.
const AFTER: &str = "<meta charset=\"utf-8\">";

/// `SiteHead.MARK`: what says the tags are in already.
pub const MARK: &str = "<meta name=\"neue-site\" content=\"1\">";

/// `SiteHead.tags(title, description, address)`: no picture is named where the address is not known, since a previewer
/// needs the whole of one.
#[must_use]
pub fn tags(title: &str, description: &str, address: &str) -> String {
    let mut out = format!(
        "{MARK}<link rel=\"icon\" href=\"favicon.svg\" type=\"image/svg+xml\">\
         <link rel=\"icon\" href=\"favicon.ico\" sizes=\"16x16 32x32 48x48\">\
         <link rel=\"apple-touch-icon\" href=\"apple-touch-icon.png\">\
         <meta property=\"og:type\" content=\"article\">\
         <meta property=\"og:title\" content=\"{}\">\
         <meta property=\"og:description\" content=\"{}\">\
         <meta name=\"twitter:card\" content=\"summary\">",
        attribute(title),
        attribute(description)
    );
    let at = address.trim_end_matches('/');
    if at.starts_with("https://") {
        let at = attribute(at);
        out.push_str(&format!(
            "<meta property=\"og:url\" content=\"{at}/\">\
             <meta property=\"og:image\" content=\"{at}/{PICTURE}\">\
             <meta property=\"og:image:width\" content=\"512\"><meta property=\"og:image:height\" content=\"512\">\
             <meta property=\"og:image:alt\" content=\"Ai, the guide's assistant\">"
        ));
    }
    out
}

/// `SiteHead.into(page, title, description, address)`: the page with the tags in it, once.
#[must_use]
pub fn into(page: &str, title: &str, description: &str, address: &str) -> String {
    match page.split_once(AFTER) {
        Some((before, after)) if !page.contains(MARK) => {
            format!("{before}{AFTER}{}{after}", tags(title, description, address))
        }
        _ => page.to_string(),
    }
}

/// `SiteHead.description(title, deck)`: the line a previewer shows under the title.
#[must_use]
pub fn description(title: &str, deck: &str) -> String {
    let what =
        if kotlin::is_blank(deck) || deck == title { "A deck guide".to_string() } else { format!("A guide to {deck}") };
    format!("{what}: how it plays, its lines and its choices, made with Neue Master Tool.")
}

fn attribute(text: &str) -> String {
    text.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}
