//! The library's build id, a hash of what was linked, on Android alone: Android's trace of a crash gives it with every
//! frame, and it says which unstripped library names the frames the shipped one does not (`README.md`).

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo::rustc-link-arg-cdylib=-Wl,--build-id=sha1");
    }
}
