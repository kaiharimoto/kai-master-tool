# The Lounge's page in Rust

The page a friend opens is the app's own table, drawn by Skia in WebAssembly, as Kotlin's page is Compose's. The trial that
decided it, on 23 December 2026: one card, one line in Instrument Sans and presses, served by a plain local server under
`default-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'`, opened in Chromium.

| | The trial |
| --- | --- |
| Built | 4.9 MB of WebAssembly, 65 KB of JavaScript |
| As sent, with gzip | 2.0 MB (Kotlin's whole page: about 5 MB, which is this one's limit) |
| First picture | 0.24 s from nothing, 0.12 s again |
| A press, all drawn anew | 35 ms at 1400 by 680 pixels, by the processor alone |
| Asked of anyone but the door | nothing, and nothing from npm |

The page itself, on the same day and the same machine, at 1280 by 800:

| | The page |
| --- | --- |
| Built | 10.5 MB of WebAssembly, 32 KB of JavaScript, all of it ours or Emscripten's |
| As sent, with gzip | 4.5 MB on the join with the crews (24 December); `tools/lounge/page.sh` fails over 5,000,000 bytes |
| First picture | 0.14 to 0.17 s from nothing |
| The table drawn anew | 5 to 8 ms; 18 to 27 ms for a frame of a glide where both hands lie open (24 December) |
| At rest | no frame at all |

## What is where

- `neue-pages`, `lounge/guest.rs` and `lounge/guest_decks.rs`: the page, with no word of a browser in it. What it wants of one waits
  as a list, and what came of each is told back, so `tests/lounge_guest.rs` walks it against the host's own window.
- `neue-guest`: the page in WebAssembly. `doors.rs` holds the eight names the script calls; `web/index.html` and `web/page.js` are
  the window, the hands, the socket and what is kept in the browser.
- `tools/lounge/page.sh` builds it into `rust/target/lounge-page`. The app takes that folder inside itself when it is built with
  `NEUE_LOUNGE_PAGE` naming it; built without, its door says there is no page.
- `tools/lounge/walk-rust.sh` opens the app's own door over a made-up library and sends two friends and a watcher through it in
  Chromium. It reads every word the door sends each of them.

## What is not in it

The page is the app's own crate, so whatever the shell reaches at every input would be sent to every friend. What a guest never
comes to asks `crate::GUESTS_ALONE` first (`neue-pages/src/lib.rs`, true on WebAssembly alone), at the place where it would begin:
Ai and its panel, Chessy, zen, the takes and the slides, Shootout, the banlists, the palette, the index and the bar, and the
table's dialogs for a new duel, replays, combos and matches. The compiler then leaves out all that only they reach. The code's
font is not in it either. No test of the app sees these lines, for there the constant is false: `tools/lounge/walk-rust.sh` does.

Over its limit again, build it with `LOUNGE_NAMES=1` and `CARGO_PROFILE_PAGE_STRIP=false`. Each function keeps its name, and
`wasm-opt --print-call-graph` says who calls it. The join of 24 December had made it 11.9 MB: `Shell::hears` asked every part of
the app what it had heard, and `App::follow_rules` carried the takes, Shootout and the slides' fonts.

## What CI has to do (only the lead edits `.github/`)

1. In the `web` job or one beside it: the target, emsdk, `tools/lounge/page.sh`, then `tools/lounge/walk-rust.sh` with Playwright.
   The build is about five minutes on four cores. `cargo check --package neue-guest --target wasm32-unknown-emscripten` beside
   the desk's jobs would say at once that something new does not build there.
2. In the desk's release builds: the folder handed over as an artifact, and `NEUE_LOUNGE_PAGE` set to it before `cargo build`.

## Where it is not Kotlin's

- The deck editor has the search and not the builder's filters, which are not in Rust yet (R7.13).
- Ai in a room is R6.7: the rooms say it is not on, and the page asks it nothing.
- A friend has no library, so neither combos nor their word over the log, a new duel or a turn solved, nor the keys for them.
- A card's original picture is not in this version, so the small one stands for it.
- On a screen that is touched the page is drawn at no more than 2.625 pixels a point, and typing goes through a field of the
  browser's own, so a phone's keyboard comes up.
- The page draws its own caption at the pointer. The pointer is the browser's.

## Choices, where Kotlin's Lounge was changed or could not be followed

- Whoever is away for three minutes leaves, and their name is free (B209, in both now).
- The host's own seat keeps its library deck's id, so a game counts for the deck (B210, in both now).
- A game's end stands for ten seconds, and the room is told, before it is written down or siding begins (B211, Rust alone).
- Whoever has watched a duel with both hands in view takes no seat in it (kai, 2026-12-24; `Room.watched`, `Room.barred`, in
  both). Whoever was shown nothing sits down straight from the lobby (*Take the seat*, `Sit.room`), since going in to watch is
  seeing: a newcomer, a player who left, and one cut off for longer than their three minutes, whom the clock that lets their seat
  go puts in the lobby (`LoungeRules.tick`). The host holds it, by the member a token names. In a room whose watchers see only what is face-up nothing changes, and it all ends with the duel.
- One connection is one member: another `hi` on it leaves the first away (B214).
- A connection that falls 24 MB behind is ended, where Kotlin drops what is over 64 messages without a word (B215).
- The door remembers 200 guests at most.
- While the person's window is in a room, a table of two devices they had open waits, and is there when they leave.
- `cloudflared` is ended by force. One left behind by a crash of the app is not cleaned up.
- The phone's remote by way of the tunnel is not here; it belongs to that slice.
- A watcher of a room that is not "face-up only" is sent the whole table, both Decks in order among it, as Kotlin's is
  (`docs/SECURITY.md`).

## Building it

1. `rustup target add wasm32-unknown-emscripten`, for the toolchain `rust/rust-toolchain.toml` pins.
2. emsdk **4.0.23**, from Google's storage (356 MB to fetch, so CI keeps it between runs): `./emsdk install 4.0.23`,
   `./emsdk activate 4.0.23`, then `source emsdk_env.sh`. `EMSDK` must be set. It brings a Node of its own.
3. Skia comes ready made: `skia-binaries` has 0.93.1 for this target with the features the workspace asks for
   (`jpegd-jpege-pdf-textlayout`), and with `gl` before them.
4. `panic = "abort"` for this build, and a linker script in `emcc`'s place.

**The linker script** is `tools/lounge/link/emcc.sh`. Skia's ready-made archive holds JPEG code that leaves by Emscripten's own `setjmp`. Rust asks `emcc` for
WebAssembly's exceptions, and the two do not link together. So the script

- leaves `-fwasm-exceptions` out,
- adds `-sSUPPORT_LONGJMP=emscripten`,
- adds one object that names the tag `__cpp_exception`, which Rust's standard library mentions and, with `panic = "abort"`, never
  throws with. It is made from three lines of assembly by `emcc -c`:

```
	.globl	__cpp_exception
	.tagtype	__cpp_exception i32
__cpp_exception:
```

## Work off the frame's thread

The page has one thread. Threads in a browser need headers that the door would have to send and Cloudflare to keep, so they are
not used. A guest starts little work of its own: no search, no goldfish, no library. `Work` cannot begin there, and says so in the
words it says anywhere a thread cannot be had: "no thread could be started".
