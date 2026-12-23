//! The Kotlin lines the Rust guide must carry, held to the Kotlin source.
//!
//! The guide's custom home is rendered by `:neue` (`GuideHomePage`, `GuideComponent`) and here (`reader/home_page.rs`)
//! from the same `home.html` and `component.js`; what comes of them is held by `guide_edits.rs`. When a line here changes,
//! this fails, and the change is made in the Rust port and here as well.
//!
//! Every way a custom home leaves the app goes through that renderer: the preview (`openGuideHome`), the HTML export
//! (`deliverBookHtml`) and publishing (`SitePublisher`, which only adds `SiteHead`'s tags). So the Rust port keeps them
//! on one renderer too. What it must keep, from pull request 22 and the protections it rests on:
//!
//! - **The cover pulse.** The trusted stylesheet defines `guide-cover-pulse` outside the design's `@scope`, before the
//!   design's own CSS, so a placeholder can pulse before the artwork arrives. The design still may not define keyframes
//!   of its own (`GuideHome.safeCss`). The artwork and its styling stay the guide's own (`GuideHome.css`, its pack).
//! - **The ready signal.** Only the illustration's sandbox gets `guideArtworkReady`. The page accepts the message only
//!   from that frame, sets a fixed marker, reads no data, and stops listening after the first.
//! - **Words found in the guide.** The search reads a section block by block, a table's cells apart (`36% · Keep`),
//!   and shows a hit with whole words round it, no character cut in half (pull request 24, `navigation.js`).
//! - **The sandboxes.** The artwork runs in an opaque-origin frame with `allow-scripts` alone and no referrer, under its
//!   own policy, and the page's policy allows no network.

use std::fs;
use std::path::PathBuf;

const HOME: &str = "app/neue/src/commonMain/composeResources/files/guide/home.html";
const NAVIGATION: &str = "app/neue/src/commonMain/composeResources/files/guide/navigation.js";
const COMPONENT: &str = "app/neue/src/commonMain/composeResources/files/guide/component.js";

/// A Kotlin file, and the lines of it the Rust guide must carry.
const PINS: &[(&str, &[&str])] = &[
    (
        HOME,
        &[
            r#"<meta http-equiv="Content-Security-Policy" content="default-src 'none'; frame-src 'self' about:; img-src data: blob:; connect-src data: blob:; media-src data: blob:; worker-src blob:; font-src data:; style-src 'unsafe-inline' data:; script-src 'unsafe-inline' data: blob:; base-uri 'none'; form-action 'none'">"#,
            "@keyframes guide-cover-pulse {",
            "  0%,100% { opacity:1 }",
            "  50% { opacity:calc(1 - .7 * clamp(0, var(--guide-pulse-strength,.37), 1)) }",
            "@scope (#landing) {",
            "__HOME_CSS__",
        ],
    ),
    (
        COMPONENT,
        &[
            r#"window.guideArtworkReady = () => parent.postMessage({type:"guide-artwork-ready"},"*");"#,
            r#"if (event.source !== frame.contentWindow || event.data?.type !== "guide-artwork-ready") return;"#,
            r#"frame.setAttribute("data-art-painted", "");"#,
            r#"window.removeEventListener("message", artworkReady);"#,
            r#"window.addEventListener("message", artworkReady);"#,
            r#"'<meta http-equiv="Content-Security-Policy" content="frame-src \'none\'; object-src \'none\'; form-action \'none\'; base-uri \'none\'">' +"#,
            r#"layer.setAttribute("sandbox","allow-scripts");"#,
            r#"layer.referrerPolicy = "no-referrer";"#,
        ],
    ),
    (
        NAVIGATION,
        &[
            r"const blocks = /^(?:address|article|aside|br|dd|div|dl|dt|figcaption|figure|h[1-6]|li|ol|p|section|summary|table|td|text|th|tr|ul)$/;",
            "if (node.nodeType !== 1 || /^(?:script|style|template)$/.test(node.localName)) return;",
            "if (/^(td|th)$/.test(node.localName) && node.previousElementSibling) chunks.push(' \u{b7} ');",
            "let start = Math.max(0, at - 20), end = Math.min(text.length, at + length + 48);",
            r"if (/[\uDC00-\uDFFF]/.test(text.charAt(start))) start--;",
            r"if (/[\uDC00-\uDFFF]/.test(text.charAt(end))) end++;",
            "const text = searchableText(section);",
            "snippet.textContent = excerpt(text, at, word.length);",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/GuideComponent.kt",
        &[r#"<iframe class="guide-art" id="guide-component" sandbox="allow-scripts" referrerpolicy="no-referrer""#],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/GuideHomePage.kt",
        &[
            r#"val script = component.script(text("component.js"))"#,
            r#"values["HOME_CSS"] = home.css"#,
            r#"return template("home.html", values)"#,
        ],
    ),
    (
        "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/ai/report/book/GuideHome.kt",
        &[
            r#"!safeCss(css) -> "Use balanced CSS rules with local styles only. The allowed groups are @media, @supports and @container.""#,
        ],
    ),
];

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn read(file: &str) -> String {
    fs::read_to_string(repository().join(file)).unwrap_or_else(|error| {
        panic!("{file} cannot be read ({error}). The Rust guide must carry what it held: find where it went and pin it here.")
    })
}

#[test]
fn the_kotlin_lines_the_rust_guide_must_carry_are_still_there() {
    let mut held = 0;
    for (file, lines) in PINS {
        let source = read(file);
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nCarry the change into the Rust guide's plan (docs/rust/R4.md, the guide), then pin the new line here."
            );
            held += 1;
        }
    }
    assert!(held >= 19, "pinned lines were lost: {held}");
}

#[test]
fn the_pulse_is_trusted_and_comes_before_the_designs_own_css() {
    let home = read(HOME);
    let at = |text: &str| home.find(text).unwrap_or_else(|| panic!("home.html has no {text}"));
    assert!(at("@keyframes guide-cover-pulse") < at("@scope (#landing)"));
    assert!(at("@scope (#landing)") < at("__HOME_CSS__"));
    assert_eq!(home.matches("@keyframes").count(), 1, "the trusted stylesheet defines one set of keyframes");
}

#[test]
fn only_the_illustration_frame_is_given_the_ready_signal() {
    let component = read(COMPONENT);
    let ready = component.find("window.guideArtworkReady").expect("the ready signal");
    // The second sandbox (the viewport) has its own branch, before the illustration's.
    let viewport = component.find("window.GuideFX = {").expect("the viewport's branch");
    let otherwise = component[viewport..].find("} else {").map(|i| viewport + i).expect("the illustration's branch");
    assert!(otherwise < ready, "guideArtworkReady is defined only in the illustration's branch");
    assert_eq!(component.matches("guideArtworkReady").count(), 1);
    assert!(!component.contains("allow-same-origin"));
}
