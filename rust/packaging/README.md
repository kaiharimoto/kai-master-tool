# The preview's installers

"Neue (Rust preview)" is its own app on every system, never taken for the Kotlin app (`docs/perf/RUST-PLAN.md` §1,
"Its own track"): its own names, its own Windows upgrade id, its own macOS bundle id and its own Linux package.
`.github/workflows/release-rust-preview.yml` builds these; `cargo test -p xtask` holds every identity here apart from
the Kotlin app's (`app/neue/build.gradle.kts`).

| | The preview | The Kotlin app |
|---|---|---|
| Program | `neue-preview` | `NeueMasterTool` |
| Windows upgrade id | `8E048CB1-6437-4F7F-86E2-2FEEE39438D1` | `4E7A1C52-9B3D-4F0E-8A6B-2D51C0E3F7A9` |
| macOS bundle id | `io.github.kaiharimoto.neue-rs-preview` | `com.kaiharimoto.neue` |
| Linux package | `neue-rs-preview` | `neue-master-tool` |
| Releases | `neue-rs-v*`, pre-release | `neue-v*` and `v*` |

The upgrade id is permanent: a version installed under it is upgraded only by another under it.
