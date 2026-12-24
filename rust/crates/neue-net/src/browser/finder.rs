//! Where a Chromium browser is on this computer (`ChromeFinder`): the one the person names, else the first of those people
//! have. Nothing is bundled and nothing downloaded.

use std::env;
use std::path::{Path, PathBuf};

/// `WebSurfaces.missing`'s words.
pub const MISSING: &str =
    "No Chrome, Edge or Chromium was found on this computer. Install one, or name yours in Settings.";

/// `ChromeFinder.find(custom)`: the person's own choice alone, when there is one.
pub fn find(custom: &str) -> Option<PathBuf> {
    if !neue_core::kotlin::is_blank(custom) {
        return Some(program(Path::new(custom))).filter(|p| runs(p));
    }
    candidates().into_iter().find(|p| runs(p))
}

/// A Mac app's folder is named for itself: the program is inside it.
fn program(named: &Path) -> PathBuf {
    let app = named.extension().is_some_and(|e| e == "app").then(|| named.file_stem()).flatten();
    match app {
        Some(name) if named.is_dir() => named.join("Contents/MacOS").join(name),
        _ => named.to_path_buf(),
    }
}

#[cfg(windows)]
fn candidates() -> Vec<PathBuf> {
    let roots = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].into_iter().filter_map(env::var_os);
    let of = |root: std::ffi::OsString| {
        [
            r"Google\Chrome\Application\chrome.exe",
            r"Microsoft\Edge\Application\msedge.exe",
            r"BraveSoftware\Brave-Browser\Application\brave.exe",
            r"Chromium\Application\chrome.exe",
        ]
        .map(|app| Path::new(&root).join(app))
    };
    roots.flat_map(of).collect()
}

#[cfg(target_os = "macos")]
fn candidates() -> Vec<PathBuf> {
    let home = env::var_os("HOME").map(PathBuf::from);
    let folders = [Some(PathBuf::from("/Applications")), home.map(|home| home.join("Applications"))];
    let of = |name: &str| {
        let app = format!("{name}.app/Contents/MacOS/{name}");
        folders.iter().flatten().map(|folder| folder.join(&app)).collect::<Vec<_>>()
    };
    ["Google Chrome", "Microsoft Edge", "Chromium", "Brave Browser"].into_iter().flat_map(of).collect()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn candidates() -> Vec<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    // A folder that is not named whole would be whichever the app stands in.
    let whole = env::split_paths(&path).filter(|folder| folder.is_absolute());
    let folders: Vec<PathBuf> = whole.chain([PathBuf::from("/snap/bin")]).collect();
    let names = [
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
        "microsoft-edge",
        "microsoft-edge-stable",
        "brave-browser",
    ];
    names.into_iter().flat_map(|name| folders.iter().map(move |folder| folder.join(name))).collect()
}

/// `isFile && canExecute()`.
#[cfg(unix)]
fn runs(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn runs(path: &Path) -> bool {
    path.is_file()
}
