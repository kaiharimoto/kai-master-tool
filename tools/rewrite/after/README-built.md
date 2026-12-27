# How it is built

In Rust, drawn with Skia: one window, no web view and no toolkit's widgets. Everything is in `rust/crates/`.

| Crate | What it is |
|---|---|
| **`neue-core`** | Every rule and every format: decks, search, hand odds, the duel and its engine, Ai's tools and memory, sync. It draws nothing, opens no file, reads no clock and reaches no network. |
| **`neue-kit`** | The look, Neue UI: type, colour, layout, the controls. |
| **`neue-pages`** | Every page and dialog. |
| **`neue-host`** | What any window needs: input, saving, the log. |
| **`neue-app`**, **`neue-android`** | The window on a desk; the APK. |

[`CLAUDE.md`](CLAUDE.md) has the rest of them, and what each may never do.

Three ideas do most of the work:

**Nearly everything is in `neue-core`.** The rules are tested with no screen; the pages are a view of them.

**Layout is solved, not negotiated.** Row widths are the input, row counts follow from the deck, and card size is the single free
variable across all three sections in one pass. The gaps between groups and every pixel of the app's own are declared to the fitter, so
the cards pay for them honestly.

**The design language is a test.** `cargo test -p neue-kit --test law` fails on a radius, a shadow, a gradient, a colour or a spring,
except in the files that draw content and are named for it.

## Building

The toolchain is pinned in `rust/rust-toolchain.toml`. On Debian or Ubuntu:
`apt-get install clang cmake libfreetype-dev libfontconfig1-dev libasound2-dev`.

```bash
cd rust

cargo run -p neue-app                                     # the app, on a folder apart from the real one
cargo run -p neue-app -- --scene ../fixtures/ui/builder   # a made-up pool and deck, and nothing is kept
cargo test -p neue-core                                   # the rules
```

The APK: [`rust/crates/neue-android/README.md`](rust/crates/neue-android/README.md). Card data from the
[YGOPRODeck API](https://ygoprodeck.com/api-guide/).

## Repository map

| | |
|---|---|
| `rust/` | The app. |
| `fixtures/` | What the app answers today, kept: a change to it is seen here. |
| `docs/` | [`help/`](docs/help/README.md) for whoever uses the app; `areas/` for whoever changes it; `formats/` for the files people exchange; `neue-ui/` for the look; [`NEUE.md`](docs/NEUE.md) and `HISTORY.md` for how each feature came to be; `classic/` for the tablet app before it. |
| `tools/` | What releases the app, walks it as it really runs, and makes the pictures and sounds it carries. |
| `legacy/` | The archived original: a ~36k-line single-file HTML tool. Kept as a record. |
| `ydk/`, `lab.ydkx` | Sample decks. |
| [`CLAUDE.md`](CLAUDE.md) | The working brief: where a thing goes, and what may never change. |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | How to change something without breaking an installed app. |

## About the signing key

`rust/crates/neue-android/apk/keystore/kai-master-tool.jks` is committed on purpose, with its password in plain text. Android refuses an
update whose signing certificate differs from the installed app's, so the in-app updater only works if every build is signed with the same
key.

It guarantees an update is installable over what you already have. It does **not** authenticate the publisher. The full argument is in
[the key's own page](rust/crates/neue-android/apk/keystore/README.md).
