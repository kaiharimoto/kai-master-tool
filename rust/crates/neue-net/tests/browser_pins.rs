//! What the study's browser is asked, how long it waits and what it says, held to the lines of Kotlin's surface they are read
//! from (R6.7e). When one changes this fails, and the port changes with it. The scripts are `browser_scripts.rs`'s.

use std::fs;
use std::path::PathBuf;

const FOLDER: &str = "app/neue/src";
const SURFACE: &str = "jvmMain/kotlin/com/kaiharimoto/neue/browser/WebSurfaces.jvm.kt";

/// The surface's lines the port answers for (`neue_net::browser`): what it asks, how long it waits, what it says.
const PINS: &[&str] = &[
    "\"No Chrome, Edge or Chromium was found on this computer. Install one, or name yours in Settings.\"",
    "if (f.isDirectory && f.name.endsWith(\".app\")) File(f, \"Contents/MacOS/\" + f.name.removeSuffix(\".app\")) else f",
    "listOfNotNull(System.getenv(\"ProgramFiles\"), System.getenv(\"ProgramFiles(x86)\"), System.getenv(\"LOCALAPPDATA\"))",
    "\"$root\\\\BraveSoftware\\\\Brave-Browser\\\\Application\\\\brave.exe\",",
    "listOf(\"Google Chrome\", \"Microsoft Edge\", \"Chromium\", \"Brave Browser\")",
    "listOf(\"google-chrome\", \"google-chrome-stable\", \"chromium\", \"chromium-browser\", \"microsoft-edge\", \"microsoft-edge-stable\", \"brave-browser\")",
    "+ \"/snap/bin\").map { \"$it/$name\" }",
    "browser: Boolean = false, timeoutMs: Long = 30_000): JsonObject {",
    "error(\"The browser was closed.\")",
    "error(\"The browser did not answer ($method) in ${timeoutMs / 1000} seconds.\")",
    "error(\"$method: \" +",
    "put(\"returnByValue\", true)",
    "put(\"awaitPromise\", true)",
    "error(\"The page's script failed: \" +",
    "send(\"Browser.setDownloadBehavior\", buildJsonObject { put(\"behavior\", \"deny\") }, browser = true)",
    "error(\"The page did not load ($it): $url\")",
    "if (status in 200.0..299.0 && wanted(address)) request.compareAndSet(null,",
    "put(\"maxTotalBufferSize\", 64 * 1024 * 1024); put(\"maxResourceBufferSize\", 32 * 1024 * 1024)",
    "send(\"Network.getResponseBody\", buildJsonObject { put(\"requestId\", requestId) }, timeoutMs = 60_000)",
    "delay(400)",
    "val until = System.currentTimeMillis() + 20_000",
    "steady = if (ready && size == last) steady + 1 else 0",
    "if (steady >= 3) break",
    "PageScripts.at(x / ratio, y / ratio)",
    "error(\"That element is gone: read the page's elements again.\")",
    "error(\"Something else is over that element ($it): it was not pressed.\")",
    "send(\"Page.createIsolatedWorld\", buildJsonObject {",
    "send(\"Page.getNavigationHistory\")",
    "drawn.startsWith(\"chrome-error:\") || drawn.startsWith(\"edge-error:\")",
    "put(\"accept\", leaves)",
    "mouse(\"mouseReleased\", if (stayed) now else buildJsonObject { put(\"x\", -1); put(\"y\", -1) })",
    "\"The page went on to another as it was pressed: read its elements again.\"",
    "\"Only https pages are opened: $start\"",
    "(pages() - before).forEach",
    "delay(700)",
    "it.frame.isEmpty() && it.w >= 8 && it.h >= 8",
    "put(\"quality\", 75)",
    "\"--user-data-dir=${profile.absolutePath}\",",
    "\"--remote-debugging-port=0\",",
    "\"--no-first-run\",",
    "\"--no-default-browser-check\",",
    "\"--disable-sync\",",
    "\"--disable-features=Translate\",",
    "if (visible) null else \"--headless=new\",",
    "\"--window-size=1280,900\",",
    "\"--autoplay-policy=no-user-gesture-required\",",
    "\"--mute-audio\",",
    ".redirectOutput(File(profile.parentFile ?: profile, \"browser.log\"))",
    "val until = System.currentTimeMillis() + 30_000",
    "error(\"The browser closed as it started (is another window of it using this profile?).\")",
    "error(\"The browser did not open in time.\")",
];

fn source(file: &str) -> String {
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(FOLDER).join(file);
    fs::read_to_string(&at).unwrap_or_else(|why| panic!("{}: {why}", at.display()))
}

#[test]
fn the_lines_the_surface_is_read_from_are_still_there() {
    let source = source(SURFACE);
    for line in PINS {
        assert!(source.contains(line), "{SURFACE} no longer holds\n    {line}");
    }
}
