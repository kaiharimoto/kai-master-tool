//! The program's icon and version on Windows: a compiled resource the release's workflow makes
//! (`rust/packaging/app/windows/neue.rc`) and names in `NEUE_WINDOWS_RESOURCE`. Any other build links none.

fn main() {
    println!("cargo:rerun-if-env-changed=NEUE_WINDOWS_RESOURCE");
    let windows = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if let (true, Ok(resource)) = (windows, std::env::var("NEUE_WINDOWS_RESOURCE")) {
        println!("cargo:rerun-if-changed={resource}");
        println!("cargo:rustc-link-arg-bins={resource}");
    }
}
