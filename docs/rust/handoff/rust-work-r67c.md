# R6.7c, every tool Ai has, answered

- **Where it is.** `rust/crates/neue-pages/src/tools/`: `mod.rs` (`Host`, held by the app; `Group`, `Reply`, `Calls`, `Runner`),
  `policy.rs` (`AiHost.run` and `dispatch`), `crews.rs` (what the policy asks of crews), one file or more a group, `files.rs`
  (Ai's folder, and all that goes with a deleted deck). `neue_core::ai::asked` has the question and its answer.
- **How a call goes.** A run's thread asks through `Host::calls()`; `Runner` is its `ToolRunner`, whose `until` is
  `|ends| Box::new(stop.also(ends))`. The window answers on `Input::Tick` (`tools::hear`), one call at a time while it still
  owes a page or an action. A group answers `Reply::Done`, `Threw`, `Asks` (with what goes on once the person has said) or
  `Waits` (asked again at each tick: long work goes through `work.rs`, whose waker ticks the window).
- **For the panel** (R7.8b): put the conversation in `Host::talk` (`session`, `run_connection`, `own_loop`), show
  `Host::asking()`, answer with `Host::say`; `talk.working`, `tool`, `found`, `activity`, `compact`, `renamed`,
  `guide_filled` and `report` are what the tools tell it; `guide_start`, `served` and `desk_writes` are what it tells them. So `Told::Asks` is made by whoever joins the run to the panel, from `Host::asking()`: `neue-ai`'s `Talk` has none.
- **To add a group**: a file with `impl Group`, one line in `Host::make`, its names out of `NOT_YET` (`tests/tools_law.rs`), its
  Kotlin files in `neue-lanes/tests/tools_pins.rs`, and its scenes: a `…ToolScenes.kt` beside `DeckToolScenes.kt`, a test in
  `ToolsFixtureTest.kt`, `held("…")` in `tests/tools.rs`. What needs the network is given by `Host::join`.
- **Write the fixture** (about a minute, once built): `tools/rewrite/studio-setup.sh`, `tools/rewrite/maven.sh`, then
  `cd app && ANDROID_HOME=~/android-sdk NEUE_TOOLS_WRITE=1 ./gradlew -Pmastertool.android=true :neue:jvmTest --tests '*ToolsFixtureTest' --rerun`.
  With `NEUE_TOOLS_WHOLE=<folder>` both sides write the long texts there, to be laid beside each other.

**The groups, and whose.** Mine, in this order; a second session may take any not begun, from the end.

| Group | State |
| --- | --- |
| The policy | done |
| Decks, cards, the app, proposals (`AiDeckTools`) | done, but `run_instrument` (with the World) |
| Webs and siding (`AiWebs`) | done |
| Memory, skills, sessions, recall, the guide (`AiMemoryTools`), `context_status`, `compact` | done |
| The harness, the web, rulings, banlists, the meta (`AiHarness`, `AiBanlist`, `AiMeta`) | next |
| Prep, predictions, Shootout, the Mapper | |
| Effects, the goldfish, training | |
| The duel | |
| Present | needs `core/present` merged |
| The World and its apps | needs R7.6b |
| The brain, code, sleep, learning, courses, seminars, usage, crews, schedules, a word to Claude, videos | |

**Decided**
- `Law` is what Claude at the desk is held to (`OperatorDeckLaw`, `DecisionLaw`): given with the operator (R6.8b), so an
  `Operator` caller cannot be made without one.
- `show_in_pool` keeps its facets with the search they came with (`BuilderState::pool_filter`): another search typed lets them go,
  until R7.13 brings the panel that shows and clears them.
- A setting whose value does not fit is refused with Kotlin's own words; Kotlin passes on its JSON library's when they are short.
- `library::delete` now takes everything Ai learned with a deck, by the button too, from `DeckLearning`'s one list.

**Left for others**: Chessy's copies beside a tool (R7.8e), the site's guide coming down with its deck (R7.10b), the mapped boards
a cut breaks (R7.5), the crews themselves (R6.7d: `Host::crews`).

**CI must watch** `app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/**`, `app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/tools/**`
and `fixtures/tools/**` for the Rust jobs.

**Ran**: `ToolsFixtureTest`; `neue-pages`' `tools` (602 calls) and `tools_law` (12); clippy on `neue-pages`.
