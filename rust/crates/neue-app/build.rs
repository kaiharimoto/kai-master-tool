//! The Lounge's page, built apart for the browser (`docs/rust/LOUNGE-PAGE.md`), is put inside the app when its folder is named by
//! `NEUE_LOUNGE_PAGE`; a build without it says so to whoever opens the Lounge's address.
//!
//! And the program's icon and version on Windows: a compiled resource the release's workflow makes
//! (`rust/packaging/app/windows/neue.rc`) and names in `NEUE_WINDOWS_RESOURCE`. Any other build links none.

//!
//! The program's icon and version on Windows: a compiled resource the release's workflow makes
//! (`rust/packaging/app/windows/neue.rc`) and names in `NEUE_WINDOWS_RESOURCE`. Any other build links none.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=NEUE_WINDOWS_RESOURCE");
    let windows = env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if let (true, Ok(resource)) = (windows, env::var("NEUE_WINDOWS_RESOURCE")) {
        println!("cargo:rerun-if-changed={resource}");
        println!("cargo:rustc-link-arg-bins={resource}");
    }
    println!("cargo::rerun-if-env-changed=NEUE_LOUNGE_PAGE");
    let mut files = Vec::new();
    if let Some(folder) = env::var_os("NEUE_LOUNGE_PAGE").filter(|folder| !folder.is_empty()) {
        let folder = PathBuf::from(folder);
        println!("cargo::rerun-if-changed={}", folder.display());
        let there = fs::read_dir(&folder).unwrap_or_else(|why| panic!("{}: {why}", folder.display()));
        for file in there.map(|file| file.expect("a file of the page's").path()).filter(|path| path.is_file()) {
            files.push(fs::canonicalize(file).expect("the page's file"));
        }
        files.sort();
        assert!(files.iter().any(|file| file.ends_with("index.html")), "{} holds no page", folder.display());
    }
    let mut code = String::from("/// The page's files, each by its name.\npub const FILES: &[(&str, &[u8])] = &[\n");
    for file in files {
        let name = file.file_name().and_then(|name| name.to_str()).expect("a name");
        let _ = writeln!(code, "    ({name:?}, include_bytes!({:?})),", file.display().to_string());
    }
    code += "];\n";
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo's own")).join("lounge_page.rs");
    fs::write(out, code).expect("written");

    println!("cargo:rerun-if-env-changed=NEUE_WINDOWS_RESOURCE");
    let windows = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if let (true, Ok(resource)) = (windows, std::env::var("NEUE_WINDOWS_RESOURCE")) {
        println!("cargo:rerun-if-changed={resource}");
        println!("cargo:rustc-link-arg-bins={resource}");
    }
}
