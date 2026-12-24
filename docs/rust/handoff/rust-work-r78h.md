# R7.8h: Ai on a phone and a tablet, on `rust-work/r67b-apps`

The brief is `docs/harness/briefs/r78h.md`. What ran Ai behind the desk's window alone runs behind both windows now.

| Piece | Where | Held by |
| --- | --- | --- |
| 1. One place for both | `neue-runs`: `talk`, `crews`, `crew_tools`, `brains`, `scores`, `seats`, `model`, `machine`, moved by themselves in one commit | Their own tests, moved with them; the laws name the new places |
| 2. The run on Android | `neue_runs::Place` says what the device is; `neue-android/src/shell.rs`, `given` | `neue-runs/src/crews_tests.rs`: a phone answers with a helper and no agents; a plan's app says where it runs |
| 3. What else asks a model | Shootout, Test scores, the lessons, Sleep and two seats of Ai's go through the same place. Sleep holds the phone awake as Kotlin's does | The desk's tests of each |
| 4. Out of sight | `neue-android/src/work.rs`, `neue_pages::ai::notice`, `DeskFollow.java` | `neue-android/tests/work.rs`; the walk's step 20c |

**Decided**

- Agents run where a plan's command-line app does (`AiDesk.canRunCli`), so `Place::runs_agents` asks that and nothing of the
  screen. The tools offered went by the screen's form before, which took them from a computer with a touch screen.
- A phone has no crews, schedules or Heavy Swarm. `delegate`, `consult` and Shootout's questions are asked by themselves there.
- The service is `DeskFollow`, which followed a paired desk already and has B537's mend: Ai's work is one more name in
  `ways::AWAKE`. That Ai answered is told on a channel of its own, before the hold is let go of.
- Ai's instructions say the device it is on (`phone`, `tablet`, `desktop`), as Kotlin's do. The Rust desk always said `desktop`.
- The walk's model is `neue-android/walk-model.py`, on the runner, reached at 10.0.2.2. `neue.ai` names its address, read in a
  debug build alone, as `neue.seed` is. No line of the workflow changes.
- The activity destroyed ends the run, and the hold with it. In Kotlin the run outlives the activity, since its state is the
  process's; here the window's state goes with `android_main`.

**Not here**: the fact-check after an answer (`rust-work/r78a`) and Ai's own seat at the table (the same). Neither is on the desk.

**Not run**: the walk, for want of an emulator, and the APK was not built. The changed Java compiles against Android 36, but for
`NeueActivity`, which needs the libraries.

**The base 2f3e2c70f is merged**, with `learning.rs` moved beside the rest in `neue-runs`. Three laws of the base were mended in the
merge: the order of two reasons in `neue-host/src/guard.rs`, now Kotlin's, and two allowances nothing needs any more.

**On Kotlin's APK and nowhere here, with no owner found**

| What | Where it stops |
| --- | --- |
| Installing a newer version (`AndroidAppUpdater`) | the preview is told of one, and `updates::installers_by` is not given |
| Choosing a presentation, a card's own art or a file of findings, and opening the guide's page | `neue-android/src/asks.rs` says "not here" |
| The data folder lent to the Files app (`DataFolderProvider`) | `Ask::DataFolder` does nothing |
| Android's own calendar for a day (`pickDay`) | not asked for |
| The screen for a library that cannot be opened (B519) | the desk's alone |
| Card art waiting for a network that costs nothing | nothing tells the app which network it is on |

The study's browser, the lab, the Lounge's door, the operator and the crews are the desk's alone in Kotlin too.
