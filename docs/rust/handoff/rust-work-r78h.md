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

**Not run**: the walk, for want of an emulator, and the APK was not built. The Java compiles (below).

**The base 2f3e2c70f is merged**, with `learning.rs` moved beside the rest in `neue-runs`. Three laws of the base were mended in the
merge: the order of two reasons in `neue-host/src/guard.rs`, now Kotlin's, and two allowances nothing needs any more.

**What Kotlin's APK had and this did not** (given to this branch after R7.8h)

| What | Where | Held by |
| --- | --- | --- |
| A newer version installed | `updates::installers_by` in `shell.rs`; `asks.rs` (`install`), `NeueActivity.install` | the desk's own tests of the fetch and the check (`installers.rs`, `keeping.rs`), and `tests/wiring.rs` |
| A presentation, artwork and findings chosen | `Ask::ChooseTalk`, `ChooseArt`, `ChooseFindings`; `limits.rs` has the most each may hold | `neue-host/tests/system.rs` |
| The guide's page opened | `GuideActivity.java`, over the two files `Host::keep_guide` writes | `neue-host/tests/system.rs` |
| Android's calendar | `Ask::PickDay`, `legality::day_picked` | `neue-pages/tests/rules.rs` |
| Full-size artwork on a network that costs | `App::unmetered`: the card shown alone waits. The library of them is R7.2c's, and is to ask the same | `neue-host/tests/companion.rs` |
| A damaged library (B519) | nothing to build: `neue-host/src/builder.rs` sets it aside and says so on both, and the first list was wrong | its own tests |

- An installer is one of the preview's own releases, held to GitHub's size and SHA-256 as on the desk, before Android is asked. Asked
  for again it is not fetched again, but held to them again. Android refuses one signed with another key, so **the preview's APKs must
  all be signed with one key** before this can work: a debug build's is each machine's own.
- Kotlin says "press Install again" over a button that says Download. Here the words name the button.
- A file this device has no memory for closed the app where it was a backup; it is now said, for every file chosen.
- The manifest has two more permissions, `ACCESS_NETWORK_STATE` and `REQUEST_INSTALL_PACKAGES`: `rust-android.yml`'s list of eight
  is to be ten, and is not changed here.

The data folder lent to the Files app is `rust-work/r712`'s. The study's browser, the lab, the Lounge's door, the operator and the
crews are the desk's alone in Kotlin too.

**Not run**: any of it on a device or an emulator. All the Java compiles with its libraries, in a copy without the certificate
verifier's, which this machine may not fetch; the manifest and the resources pack.
