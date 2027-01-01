//! The Lounge's page in a friend's browser (`docs/rust/LOUNGE-PAGE.md`): the page itself is [`neue_pages::lounge::guest`], and this
//! holds it in a window the browser draws, on one thread, by the processor alone.
//!
//! - [`view`]: the window: its size, its hands, its pictures and its frame.
//! - [`heard`]: the page as a screen reader in the browser is told it.
//! - [`keys`]: a key by the name the shortcut table writes it in.
//! - [`doors`]: what the page's script calls. The script is `web/index.html`'s; nothing else is loaded.

#[cfg(any(target_os = "emscripten", guests_alone))]
mod doors;
#[cfg(any(target_os = "emscripten", guests_alone, test))]
mod heard;
#[cfg(any(target_os = "emscripten", guests_alone, test))]
mod keys;
#[cfg(any(target_os = "emscripten", guests_alone, test))]
mod view;

fn main() {
    // The same doors stand open where a build is only read for what it holds (`cargo xtask guest`).
    #[cfg(guests_alone)]
    doors::all();
    #[cfg(not(target_os = "emscripten"))]
    eprintln!("The Lounge's page runs in a browser: tools/lounge/page.sh builds it.");
}
