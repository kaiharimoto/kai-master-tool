//! What the page's script calls. Everything the script says is a message of JSON, or a file's bytes, written into the one room
//! kept for it ([`room`]); everything asked of it is JSON again, and a frame is its pixels. No pointer is ever read here: the
//! room is this side's own.

#![allow(unsafe_code)] // The names the linker keeps for the script, and nothing more.

use std::cell::RefCell;

use crate::view::{View, when};

/// What stands between two calls.
#[derive(Default)]
struct Doors {
    view: Option<View>,
    /// What the script writes, before it says how much it wrote.
    room: Vec<u8>,
    /// What it reads, once asked.
    asks: Vec<u8>,
}

thread_local! {
    static DOORS: RefCell<Doors> = RefCell::default();
}

fn with<R>(does: impl FnOnce(&mut Doors) -> R) -> R {
    DOORS.with(|doors| does(&mut doors.borrow_mut()))
}

/// Room for `long` bytes, for the script to write before [`tell`] or [`gives`].
#[unsafe(no_mangle)]
pub extern "C" fn room(long: u32) -> *mut u8 {
    with(|doors| {
        doors.room.resize(long as usize, 0);
        doors.room.as_mut_ptr()
    })
}

/// The room holds a message. The first opens the page.
#[unsafe(no_mangle)]
pub extern "C" fn tell() {
    with(|doors| {
        let Ok(message) = serde_json::from_slice(&std::mem::take(&mut doors.room)) else { return };
        match &mut doors.view {
            Some(view) => view.told(&message),
            None => doors.view = View::open(&message),
        }
    });
}

/// The room holds what was fetched: the cards for 0, else the picture of the card with that passcode. Nothing in it is one
/// that could not be had.
#[unsafe(no_mangle)]
pub extern "C" fn gives(passcode: i32) {
    with(|doors| {
        let bytes = std::mem::take(&mut doors.room);
        if let Some(view) = &mut doors.view {
            view.given(passcode, bytes);
        }
    });
}

/// What is wanted of the browser since this was last asked, as a list in JSON: where it is, for [`long`] bytes.
#[unsafe(no_mangle)]
pub extern "C" fn asks() -> *const u8 {
    with(|doors| {
        doors.asks = doors.view.as_mut().map(View::asks).unwrap_or_default().into_bytes();
        doors.asks.as_ptr()
    })
}

/// The page for a screen reader, where it is another than was last told: where it is, for [`long`] bytes, or nothing.
#[unsafe(no_mangle)]
pub extern "C" fn said() -> *const u8 {
    with(|doors| match doors.view.as_mut().and_then(View::said) {
        Some(said) => {
            doors.asks = said.into_bytes();
            doors.asks.as_ptr()
        }
        None => std::ptr::null(),
    })
}

/// How long that list is, or that page.
#[unsafe(no_mangle)]
pub extern "C" fn long() -> u32 {
    with(|doors| doors.asks.len() as u32)
}

/// The page drawn as it stands at `now`, in milliseconds: its pixels, four bytes each, or nothing while nothing changed.
#[unsafe(no_mangle)]
pub extern "C" fn frame(now: f64) -> *const u8 {
    with(|doors| doors.view.as_mut().and_then(|view| view.frame(now as i64)).map_or(std::ptr::null(), <[u8]>::as_ptr))
}

/// When a frame is next wanted though nothing is done, on the same clock; less than none for never.
#[unsafe(no_mangle)]
pub extern "C" fn wakes(now: f64) -> f64 {
    with(|doors| when(doors.view.as_ref().and_then(|view| view.wakes(now as i64))))
}

/// Every door named, so that a linker with no script to ask keeps what they lead to.
#[cfg(guests_alone)]
pub fn all() {
    let doors = [room as *const (), tell as _, gives as _, asks as _, said as _, long as _, frame as _, wakes as _];
    std::hint::black_box(doors);
}
