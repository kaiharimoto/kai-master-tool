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

`neue-core`, `neue-kit` and `neue-pages` pass `cargo check` for the target as they stand. The real table's size and speed are
not measured yet.

## Building it

1. `rustup target add wasm32-unknown-emscripten`, for the toolchain `rust/rust-toolchain.toml` pins.
2. emsdk **4.0.23**, from Google's storage (356 MB to fetch, so CI keeps it between runs): `./emsdk install 4.0.23`,
   `./emsdk activate 4.0.23`, then `source emsdk_env.sh`. `EMSDK` must be set. It brings a Node of its own.
3. Skia comes ready made: `skia-binaries` has 0.93.1 for this target with the features the workspace asks for
   (`jpegd-jpege-pdf-textlayout`), and with `gl` before them.
4. `panic = "abort"` for this build, and a linker script in `emcc`'s place.

**The linker script.** Skia's ready-made archive holds JPEG code that leaves by Emscripten's own `setjmp`. Rust asks `emcc` for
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
not used. A guest starts little work of its own: no search, no goldfish, no library. `Work` does a job there a step at a time on
the frame, or refuses it by type, and never waits.
