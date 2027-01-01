# Where this stands (31 December)

1. **126, the question tray**, whole: up to 0f2346d7ec with reviewer B's yes, its point on what Ai read outside with release-prep/security's (e27eeee8c8).
2. fd6c4a1647 and 92f53ad327 are one mend: the first does not build by itself.
3. 126's kept answers are 8464c33c72, with reviewer B's yes: made anew where it is joined.
4. **LATER 68**, a siding plan's wordings and sources nobody read: reviewer B's yes to 3669c102b3.
5. **LATER 69**, what the person taught, and **one question for all that a swarm wrote**, a chapter read as words: reviewer B's yes to e9277b66d5, all before it included.
6. The kept answers of `swarm-keep` (three cases), the last commit, alone. **Waits for reviewer B's word.** Core, pages, ai and runs whole at 68f716e2cc: 5,381 passed, one fell, mended in e9277b66d5.
7. *Taint means Keep* stands everywhere until 126 is joined whole.
8. Known and left: a line is always a question; a taking back is forgotten once its review is cleared; the app's own form is not told to Ai as it writes.
9. For kai, before it joins: the tray's look, and the new question whether an entry is what they told Ai. Nothing here can only be settled by them.
10. **The lead's job on B1452**: `docs/rust/handoff/backup-paths.patch`, one commit on 8a531d49b4 (`git am`), a patch because this session pushes to this branch alone. The lane `backup-paths`
    steps aside only for B1452's reasons; `guides/` refused by mistake is caught now and was not before. Reviewer A's yes, on one reason narrowed as asked. Beside it, in
    `neue_core::backup::paths`' tests, every file Ai's folder has by the function that names it, and a source that names one with no row there falls. Reviewer A's yes to that half too, at 4c43f6bfaf.
11. **Ai's room to ask beside a night's writes** (hunt/ai): 0bc77630ed with 21fad9e7e2, never one alone. Reviewer B's yes to both.
12. **On the joined tree (3903b9609f), from docs/harness/NEXT.md**: the tray with a hundred questions over four decks (`tests/tray_hundred.rs`). By the keys a question took twelve presses, for the mark was
    lost after each answer: four at most now (a dialog says where they go on, `Dialog::leads`: *Next*, then *Later*, which decides nothing). No key scrolled a dialog, so that a long question could
    not be read to its end: the arrows, Page Up and Down, Home and End do, in every dialog. Answers older than the newest sixty are within reach. The phone says how many wait at the desk.
    **For kai before it joins**: where the keys go on, and the row "60 older, of 340". Waits for reviewer B.
    On a phone's own screen, upright, small and lying down, with letters twice as large: two taps a question, and nothing to press out of sight; held, nothing to mend.
    **LATER 43 and 63 are done already**: 47d23e8b7c; e3185d3d87 with 817a1eb0c0.
13. **A card of Ask me first names what it asks for**: de37fc98f2 and ee2572b869, its kept answers alone in d95c29ffe9; what reviewer B found, add28074b6. Reviewer B's yes, then release-prep/security. For kai: the fuller card.
14. **The list of what a swarm wrote**, usability's five notes: 85a6a14ea3. Waits for reviewer B. For kai: the list's new look.
15. **kai's pick 7**: over the question stands how much the app proved, which is in, with an Undo (`tray:out:`), and why more than twenty a run wait. It stands too where nothing
    waits, the five newest runs. Undo takes out those entries alone, and names what somebody changed since, which stays. On a phone the head says that Undo is on the desk. Proved is
    `proven_alone::guide`, unchanged but for a count. Reviewer B's yes, 1a85168123. For kai: the head in its three states.
16. **The card of Ask me first**, two more of the lead's: *Show all*, a number to each list, and a yes to a file of a World is to what it held: 5e9b393c6a and what stands after it.
    `world_app` is not held so yet. An Undo makes no room for others: 6d22e733bb.
17. **For kai, eight pictures**: `for-kai-r67c/`, the head of a swarm's question (1 to 4, and 8 on a phone), the card of Ask me first (5, 6), the tray by keys (7).
    What waits is in already, and the words say so: where it is, what Yes does, what No does. Reviewer B's yes to all before those words.
18. 48de9d7a5f and the commit "A chapter that is put in is no change of the book's order" are one mend: the first alone fails a test of neue-runs. Whole: core 1,091, ai 607, runs 268 at 421d66229e;
    the pages' tests, in batches as this went on, none failed at the end. `neue-runs`, core and ai were not run whole since.
19. Whole at c79d1b39da: core 1,095, ai 607, runs 269 with one down, `a_week_goes_by_on_each_plan`. **It was the test's**: it asked for the time after it had opened the app, and the schedule may have
    begun by then. Mended in 63f152a6de, a test alone. The app lost no report by it.
20. **B1640**, found by reading beside it: a scheduled run's report whose conversation does not read was dropped without a word. It is tried five times more, a second apart; then the log and a quiet
    note say where it stands. For after the switch. Runs 271 and ai 607 whole with it, none down.
21. The card of Ask me first: a script's name is read as the run reads it (e99a828dec), and a yes to an app of a World is to its code as it was (488ec35e02). Wait for reviewer B.
22. Next: what kai says of the pictures.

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
  `guide_filled`, `report` and `stop` (a line played out was stopped at the table) are what the tools tell it; `guide_start`, `served` and `desk_writes` are what it tells them. So `Told::Asks` is made by whoever joins the run to the panel, from `Host::asking()`: `neue-ai`'s `Talk` has none.
- **Also the panel's**: call the World's `desk.turn_end` when a run ends, and close Ai's setup screen when the page changes.
- **To add a group**: a file with `impl Group`, one line in `Host::make`, its names out of `NOT_YET` (`tests/tools_law.rs`), its
  Kotlin files in `neue-lanes/tests/tools_pins.rs`, and its scenes: a `…ToolScenes.kt` beside `DeckToolScenes.kt`, a test in
  `ToolsFixtureTest.kt`, `held("…")` in `tests/tools.rs`. What runs a model is given by `Host::join`, which goes first.
- **The web** (`tools/outside.rs`): whoever opens the window hands over how a page is asked for, `tools::read_by(app, fetch)`, made of
  `neue_ai::web::page` over `network`, whose own `search` nobody needs now. Until then a tool says that the network did not answer.
- **Write the fixture** (about a minute, once built): `tools/rewrite/studio-setup.sh`, `tools/rewrite/maven.sh`, then
  `cd app && ANDROID_HOME=~/android-sdk NEUE_TOOLS_WRITE=1 ./gradlew -Pmastertool.android=true :neue:jvmTest --tests '*ToolsFixtureTest' --rerun`.
  With `NEUE_TOOLS_WHOLE=<folder>` both sides write the long texts there, to be laid beside each other.

**The groups, and whose.** Mine, in this order; a second session may take any not begun, from the end.

| Group | State |
| --- | --- |
| The policy | done |
| Decks, cards, the app, proposals (`AiDeckTools`) | done |
| Webs and siding (`AiWebs`) | done |
| Memory, skills, sessions, recall, the guide (`AiMemoryTools`), `context_status`, `compact` | done |
| Numbers, plans and faces, the web, rulings, banlists (`AiHarness`, `AiBanlist`) | done, but `delegate`, `consult` and `watch_video`, which run a model |
| The meta (`AiMeta`), with `PlayerPages` in the core (lane `player-pages`) | done |
| Prep and predictions (`AiPrep`, `AiPredict`), and a deck's brain read (`tools/brain.rs`) | done |
| Shootout's five tools (`AiShootoutTools`) | done, but a hand judged and a deck read by Ai, which run a model, and the interview |
| The Mapper (`tools/mapper.rs`), its puzzles, two versions compared, the ratios | done, on R7.5's holder (`Mappers::asked_as`) |
| Simulated matches (`tools/matches.rs`): offered on the Mapper's page, where the person alone presses Play, and read back | done |
| Training (`tools/training.rs`), on `Training`, with `TrainTools.tuned` in the core | done |
| Effects and the goldfish's targets (`tools/effects.rs`), over `effects/compile.rs` and `effects/writing.rs`: scripts compiled again when they change, the library in every World at `lib/effects/` | done, and the session that writes (`effects/asks.rs`) |
| The duel table (`AiDuel`), its watches, combos and lines played out (`duel/with_ai.rs`) | done, but the ladder and its proposals (`duel_ladder`, `value_propose`: Test scores', on rust-work/r713) |
| Present (`tools/present.rs`), on its real holder: a talk read, edited in one step of Undo, made of a deck, its guide or an outline, and a slide shown as a picture to a model that sees over an API | done |
| The World (`tools/world.rs`): its state, files, windows, a script written and run, its tools, `run_instrument` | done, but `world_app`, and the live apps and what they threw in `world_state` (R7.6c) |
| What Ai learned (`AiLearn`): the playbook, its lines followed on the engine, courses as a reference, replays | done; a Heavy Swarm unit's drafts wait for campaigns |
| The brain (`tools/brains.rs`, `tools/measure.rs`) | done; on the desk `brain_check` is a task of the conversation's crew, and here it runs by itself until the crews come (R6.7d) |
| A course's own record (`tools/courses.rs`), seminars, what the runs used, the roles, the code listed (`tools/roles.rs`) | done |
| What is read in the browser, and the pictures kept of a page (`browser_*`, `course_page_save`, `course_frames`, `course_pictures`) | with the browser (R6.7e) |
| Starting agents, a schedule, a swarm proposed (`agent_*`, `schedule_run`, `profile_propose`) | with the crews (R6.7d) |
| A word to Claude (`tell_claude`) | with the operator (R6.8b) |
| Code proposed, run, admitted, applied (`code_*` but the list) | needs a critic, which is a model |
| `delegate`, `consult`, `watch_video` | run a model: whoever joins the run to the panel adds them by `Host::join` |

**Decided**
- What breaks down inside a tool is let by the app's panic hooks (`tools/held.rs`, read by both `crashes.rs`): a line in the desk's
  log and the tool's answer, never the end of the app. A tool's work on the window's thread always goes through `held`.
- Unlike Kotlin: `hand_odds` refuses a deck of more than 1,000 (B663), a replay any deck's course holds out is no reference (B654),
  and a line let go of between two steps is no longer being played.
- A file of Ai's that is there and does not read is never written over (`files::known`, `write`, `overwrite`; Kotlin's `readToChange`,
  `write`, `whole = true`): `App::unread` keeps which. Kotlin asks three times, forty milliseconds apart; a tool here is answered on
  the window's thread, so it asks once and Ai is told to try again.
- What a call is held to as it runs is on its `Caller::within`, set by the policy alone: `kept_lists` (the banlists as they are kept,
  where the outside is not allowed) and `read_outside` (its task read outside, so the world it changes is marked). An answer's
  `outside` says that a program printed it. A yes is judged again on what is so when it comes (`At::Yes`, `still_about`).
- For `world_app` (R7.6c): the marking and the reading of marks are in `world::before` and `world::reads_outside`, which the policy asks
  whoever answers the tool. The effects' folder is mounted (`Worlds::mounts`), so it is refused as shared.
- A print that is not here stays missing from a profile Ai makes, as from the dialog's: Kotlin asks the art's service for it first and waits up to twelve seconds.
- An outline that is no JSON of one is said in this app's reader's words, not in Kotlin's library's (`tests/present_tools.rs`).
- `world_open`, a script run and a file written are answered once Ai's window stands there, as Kotlin's wait for it.
- While a profile is made away from the window nothing of the batch is held: what the person does to the open talk stands, and a
  profile is not opened over a show begun meanwhile (in Kotlin too). A write whose own reading could not be written down rests on
  that as a source of its own (`Reviews::wrote_unsure`), so it always waits for a Keep.
- `Law` is what Claude at the desk is held to (`OperatorDeckLaw`, `DecisionLaw`): given with the operator (R6.8b), so an
  `Operator` caller cannot be made without one.
- `show_in_pool` keeps its facets with the search they came with (`BuilderState::pool_filter`): another search typed lets them go,
  until R7.13 brings the panel that shows and clears them.
- A setting whose value does not fit is refused with Kotlin's own words; Kotlin passes on its JSON library's when they are short.
- A page of the site's is given without the address it landed on, so a player whom the search sends straight to is found by the
  name on their page, which is how the site writes that address.
- What `:core` has and no lane asks is beside the tool that reads it, pinned whole (`tools/odds.rs`, `tools/past.rs`,
  `tournaments.rs`), and held by the calls.
- Once a crew's task read outside the app, what can neither wait for a Keep nor be taken back is refused it (`ReviewTargets`, from the
  lead's branch); `reader_guide` leaves what it wrote for the review (`BookWrite`).
- `library::delete` now takes everything Ai learned with a deck, by the button too, from `DeckLearning`'s one list.

- `duel_combo` answers a `seat`, as Kotlin's code does, though the catalogue's schema refuses one: the branch is never reached.
- Questions Ai puts at the table always hide its hidden cards, and the first World call after the app opens reads the worlds at once;
  Kotlin does neither the first time (below).

**Faults in Kotlin found on the way**
- `mapper_solve` does not wait for the written effects: the first puzzle solved after the app opens is searched with none, and may keep a
  weaker line, or say that there is none. The port waits.
- `ask_user` in a duel's conversation hides Ai's hidden cards only once the table has been given the pool (the Duel page or a table
  tool does so): before that, a question that names one shows it to the person.
- `session_search` with a blank `query` ends in a `NullPointerException`, said to Ai as such.
- The first World tool after the app opens is asked before the worlds are read: "No world is open", though one is.
- `train_gate` says that no network waits until the Training tab has been opened, or a round begun, since the app started, though one
  does: the deck's rounds are read by those alone. The port reads them first.
- A crew's budget of one card left is said as "allows 1 more card' effects" (`FxAsks.goProfile`); the port says the same.
- `duel_combo` reads a `seat` that its schema refuses.
- `present_edit`, given an operation with no action after others, did none of them and said that they were done. Mended in both.
- An outline read from a file refused a page's partner or a point's card that is not in the list as missing, though the library has it: the port's alone (`service::named`). Mended.
- `SideCoverage` keeps candidates in a `HashMap` by card and turn: an enum's hash is new at each launch, so those that tie come in
  another order each time (`side_coverage`, the Siding page).
- `compact` says that the start will be summed up even where nothing can: a plan's own app, no conversation, no connection.
- `drill` with `kind: mistake` reads the replays a moment before they are read from the disk (`loadReplays()` is not waited for),
  so the first one after the app opens may say there are no mistakes to drill.
- `BanlistPlan.stale` says a region's empty list is always due, so an app with none asks Yugipedia again at every check.
- `shootout_rubric` reaches the rubric by `ai/../shootout/…`, which Linux and macOS cannot follow until there is an `ai` folder:
  before Ai has kept anything the rubric reads as empty and writing it fails.
- A ruling's position is never played: `AiBrainTools.measure` gives it to `LineReach.run`, which refuses whatever is not a line, so
  no ruling can be checked by the engine as W.2b means it to be (`LineReach.kt`, its first `if`).
- `brain_check` on a decision reads the replays with the Duel page's catalogue, which has no names until that page or a tool of the
  table has given it the pool: before then an entry that names a card finds "0 moments".
- A claimed rate is cut to a whole number, not rounded: "29%" is said back as "claims 28 %" (`AiBrainTools.measure`).

- Restyle's way back is offered at the end of any answer while there is a look to go back to, not of the restyle's alone
  (`RestyleWatcher`). The port does the same: it is a restyle gone on with, too.
- "Repair it" and the stress suite's Write these are not off while Ai answers, and the press ends that answer. The port says that Ai
  is answering and begins nothing.
- The reader's "Make a deck profile" says nothing when the talk open on Present cannot be saved. The port says why.
- Start a swarm prices its effects by the model alone, and what was measured is kept by provider and model, so it is always the
  assumed figure (`CrewStart.kt`, `FxCost.perCard`). The port does the same.

**Where no model is reached**: `App::unreached`, `shell::{UNREACHED, UNKEPT}`. Said only where the data folder could not be used; both
windows' hand-over is held in `neue-runs/src/crews_tests.rs`. Android with a folder but a database it cannot open is given its ways all
the same. `tools/mod.rs`'s "not in this version of the app yet" and `study/ways.rs` are `rust-work/r64b-studying`'s.

**Words picked out by dragging** wherever Kotlin has a `SelectionContainer`: a card's text (the inspector, opened large, the search
pop-out), a version's notes, a recovered copy, a study's monitor, a replay's turns and notes, and a crash's trace
(`crash_screen.rs`, which keeps its own). `App::builder.chosen` is what the drawing reads, so what is drawn without the app at hand
has it too (`choosing::chooses_of`). `Ctrl C` is for what stands on top: what was chosen under a dialog waits. Each box's name carries
what its words are of, so another card's or page's are never shown as chosen.

**R7.8g, my half** (Fine Tuning's lessons, the guide written, Shootout's interview and a seminar learned are improve/a's): done.
- The siding guide (`siding_guide.rs`, `reader/exports.rs`, lane `siding-guide`), Present's "Open chapter", the reader's "Make a deck
  profile".
- Present built with Ai and restyled (`pages/present/with_ai.rs`, the dialogs; `ai/slides.rs`, the conversations). What the page is to
  ask next is `Presentations::asks`, since a page turned to puts away the dialogs over it. Present's rows are in the palette.
- Writing a card's effect (`effects/asks.rs`): every press is named by where from, which cards and what for (`fx:write:`), so what
  is asked for is what stood there; a page passes its presses to `asks::chose`. `Host::talk.spent` counts every round
  (`AiState::take`), and an answer's end or its Stop reaches `Effects::ended`.
- A conversation begun by a press elsewhere is `AiState::opens`, then `goes_on_with`; `opens_showing` sends the box's pictures too.

**Merged**: the lead's 5c349adf5 of 24 December, on top of review/c f061ff1b2, which has the lead's base fe032db40, the crews behind the panel and R7.5 joined; wherever R7.5 is concerned its files are
review/c's. By hand on top of it: `effects/goldfish.rs` (a job may have a ticket, for Ai's `fx_target`; Ai's own change moves nothing
the person has on show, `Does::Beside`), `effects/mod.rs` (`Shelf::compiled`), `mapper/series.rs` (what Ai offers, the kept runs read),
`tools/mapper.rs` (`in_play` asks the duel's own record too), `tests/mapper_tabs.rs`.

**Still owed here**: the ends the crews (R6.7d, `Crews`, `sleep::Home`, `swarm::Home`) ask of this host.

**Left for others**: the Mapper's whole library file (R7.5; `tools/measure.rs` reads the few fields a line is looked up by); waking Ai for what a watch saw, and the person's moves waiting on its answer (R7.8); Chessy's copies beside a tool (R7.8e), the site's guide coming down with its deck (R7.10b), the mapped boards
a cut breaks (R7.5), the crews themselves (R6.7d: `Host::crews`).

**CI must watch** `app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/**`, `app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/tools/**`
and `fixtures/tools/**` for the Rust jobs.

**Real names in the fixtures**: only what the app's own words say (`hand_odds`' refusal gives two printed cards as its example).

**Small mistakes planted** (`tools/mistakes`, over the groups' own tests): 8,626 in 35 files before the World, 132 of which do not
compile. 7,248 of 8,494 are caught; 865 change nothing any scene sees and 381 are never reached. What is left is mostly words
for an error of the disk's, limits one off, defaults the schema fills, and places that answer the same. Over the World's file: 343 of 400.

**Ran**: `ToolsFixtureTest` (22 groups, 3,149 calls) and the port over it; `tools_law` (12), `tools_crews` (41), `tools_pins`;
`player-pages`' 12 wrong ports, all caught; every parity fixture written again and the same but that lane.
The whole of `neue-pages`, `neue-ai`, `neue-kit` and `neue-lanes`; clippy on them for the desk and for Android; `xtask deps`; `ulp.sh player-pages`.
`neue-core`'s `a_very_long_line_is_gone_over_once` (the lead's) misses its three seconds here, built with no optimising: 4.8.

**R7.8g's half, on this branch** (the player's guide and the siding guide; Present with Ai; a card's effect written)
- Done: `siding/siding_guide.rs` in the core (lane `siding-guide`), `siding_guide.rs` in the pages, from Format and from Siding;
  a chapter opened from Present's check; "Make a deck profile" from the reader's tools.
- A siding guide goes on being made when its page is left. Kotlin drops it without a word.
- Next: Present built with Ai and restyled, then a card's effect. Both need the panel's run.
- **Joined to the base `275df182c` on 24 December** (`834f3f8b0`), with R7.8k's record written for `rust-work/r713`: the ladder, the
  playbook's series and agents together.
  Reviewer B's one must on the words picked out by dragging is mended after it: what a field is told by the keys lets go of what is
  picked out beside it, and so does shutting its dialog or turning its page. The crash window's own Ctrl C has no test.

**The odds and ends nobody owned** (24 December, evening; a commit each, reviewer B reads)

- Found done, by reading the code: a lost session's queue in `cli_backend.rs`, which has tests; *Play them out* in Siding; a guide's
  files made from the originals; a deck kept before another takes its place (`library::keep_standing`, whose answer must be used);
  the builder's two fields, now `effect` and `typing`; B438 and B441 in Rust; Shootout's Undo, which reads both files before it writes.
- Mended, with a test: the diagnostics file's keys; what a guide says again, in `reader_guide`'s outline (`tests/guide_outline.rs`);
  the training's settings that cannot be kept; the Lounge's guests written at every hello; B840.
- Mended, and not held by a test of its own: a message of the network read off the window's thread; the round that would train on a
  held-out hand; Heavy Swarm's Keep that waits for the Mapper (only `mapper::runs_now` is tested, not the campaign's question).
- Read and left as they are, for B430: the Mapper, the goldfish, the Lounge and the ladder.
- Kotlin writes a World's late answer into the world opened after it: B841, open.
- Ai's duel tools while a match is watched: a test holds `duel_act` alone.

**The 865 mistakes planted in Ai's tools that got through** (24 December, late)

- Planted again in the tools as they are now, by file and by what was changed (`tools/mistakes/pages.py`, all the pages' tests but the
  pictures'): 716 of the 768 different ones still have a line. They stand in 1,174 places that build: 430 are noticed by now, 730 get
  through and 14 are never reached.
- All that got through were read. Most are a limit one off, a thread's name, a space between words, or a default that nothing shows.
- What guards something has a test now: Ai at a table of two, a combo recorded past its own seat, a change proposed on no number, a
  guide or its suggestions that do not read, a deck deleted, groups sorted anew, and a playbook's check of a deck that changed
  meanwhile (`tests/tools_guards.rs`, `duel_net.rs`, `mapper_runs.rs`). So has whose a move is after one of Ai's, and
  Ai's reach for a card it cannot see. Thirteen were planted by hand against these: eight are noticed, and five change nothing, since a second place does the same (`library::gone`, `Duels::line`).
- Not held by a test here: that a search stops when it is told to or its time is up (`learn.rs`, `measure.rs`), and what a tool is
  told of a player's page that does not read (`meta.rs`). The operator's own proofs are held in `neue-operator`'s tests.

# A guide in a real browser (25 December)

- **How.** `tools/guide/walk.sh`; what it asks is in `docs/guide/FORMAT.md` §13. The pages are written by `neue-pages`,
  `tests/guide_walk.rs` (ignored), from `fixtures/ui/reader/browser.json`, which Kotlin's `GuideBrowserTest` writes with
  `NEUE_PARITY_WRITE=1`, and from the reader's `guide.json` through the app's own **HTML**. About ten minutes in Chromium.
- **`tools/harness/guide.cjs`** takes `GUIDE_PAGES`, and so asks the Rust app's pages what it asks Kotlin's. The day Kotlin goes,
  `browser.json` stays as it is, and `beside.py`, `GUIDE_KOTLIN` and the workflow's job `kotlin` go.
- **Held to Kotlin**: ten pages, byte for byte, after B890 and B891. The four `app-*` pages have no Kotlin page beside them: their
  pictures are JPEGs that each app makes with its own encoder.
- **Run here in Chromium alone.** Firefox and WebKit are not on this machine: `.github/workflows/guide-walk.yml` opens the pages in
  them, on `claude/**` branches. Its first run (51736626119) told the walk two of Firefox's ways.
- **Let pass**: the longest name of a card with no picture, cut in the deck's overview (B892). The rows under it say it whole.
- **Then** B6, B7, B8, B660 and B892, in both apps: `docs/rust/BUGS.md` has each.
- **After those** B841, B184, B12, B22, B158, B159, B893 and B894, in both apps. A refused step still stops the rest of a batch of
  slide edits (B12), since a slide is named by its number and the later steps would land on the wrong one.
- **A guide read on a phone** by drawn steps: 360 and 411 dp upright, lying down, letters to 200 %; the contents, the search, a
  reference's sheet, a card, notes, ticks, a hand's answer, turning, Back. B895 to B898 are mended; B899 is kai's to choose.
  Then what a finger writes, with 300 dp of keyboard upright and 220 lying down: B842 to B844, mended.
  Not looked at: a real phone, a real keyboard, and Kotlin's window (its code was read, its parts are tested).
- **The walk in Firefox and WebKit** (run 51769544029, before the mends): 6,865 things asked in each. Firefox gave one warning
  129 times (B845, mended). WebKit gave 24 faults of one kind: it goes on listing the pulse of a cover's place-holder that is no
  longer drawn. The walk now asks whether it is drawn. Both wait for the next run on a `claude/**` branch.
- **B165 and B168**, mended in both apps. Android's note of the pictures missing is compiled and not run.
- **B844's *Keep* and B843's other dialogs**, after the readers' answers: `SuggestionKeptTest`, `LowDialogTest`; `tests/reader.rs`, and
  `Hands::low` for a dialog over a phone's keyboard, asked of the card picker, the replays, Memory, the Review Center and Shootout's
  substitute. The other dialogs with lists of their own were read, not asked. `:table` was not compiled for the browser here.

# The first stranger to `docs/rust/start/` (25 December)

**What was built**, on a branch of this machine alone, after `tools/rewrite/after-the-switch.sh`: no. 112 of `docs/IMPROVEMENTS.md`, a cover
between turns for two people at one computer. Two stored settings, the cover on the Duel page, two rows of its Table menu, `hot_seat` in Ai's
`duel_setup`, four tests, three pictures, the kept answers. It worked by the pages alone; the release notes were not written. About an hour and
a half, most of it waiting, on four cores:

| Step | Took |
| --- | --- |
| The script that takes Kotlin out | 45 s |
| Reading the first page and three areas, and finding the places in the code | 3 min |
| `parity --words --lane stored-docs`, with xtask's first release build | 9 min |
| The change and its own tests, passing | 7 min |
| Every `duel_*` test (`duel_shots` is 2 to 3 of it) | 7 min |
| The whole of `parity`, built and asked | 12 min, and twice for nothing: a time limit of mine, and a `git stash` under it |
| `--write` of the five lanes it named | seconds |
| The new pictures | 3 min a run, four runs |
| `tools`, `tools_law`, `settings`, `sync`, `ai_tools` | 4 min |
| Five of `neue-lanes`' laws; clippy over the workspace; the pages' laws | 1, 3 and 5 min |

The build grew by about 3 GB.

**What stopped me**

- A new line in `shots.json` could not be drawn: a scene that reads its own kept words stopped where there are none. Mended in
  `neue-pages/tests/common/mod.rs`.
- `NEUE_ANSWERS_WRITE=1` writes every picture that differs, and one was red before I began (`spot-wrong` of `duel_shots`): it would have been
  accepted with mine. The pages do not say to run the test first.
- A setting inside another (`DuelPrefs`) takes neither step 2 nor 3 of "Add a setting", and its row was in the page's own menu.
- **Clippy over the whole workspace found that `neue-app` had not built since my B168.** I had named the crates I thought I touched. The page
  is right to ask for all of it.

The whole list went to r713, whose pages they are.

No. 112 as it was built is `docs/rust/handoff/cover-between-turns.patch`; its first lines say what it applies to and what it leaves out.

# The second stranger: something new that is stored (25 December)

**What was built**, by the pages as r713 had mended them (`fd1f80543`): the stored half of no. 80, the decisions of a guide's review that later
ones took the place of. A setting, `reviewHistory` (20; 0 to 100), which syncs and which Ai can set; the history itself, a key of
`guides/<deck>.notes.json`; seven tests; two old documents; three questions of our own in two lanes. No page, no CSV, no errata. It is
`docs/rust/handoff/review-history.patch`. **Every kept answer agreed at the end**, with no Kotlin in the tree.

| Step | Took |
| --- | --- |
| The script, and reading the code (the pages were known) | 1 and 1 min |
| `--words` of `stored-docs`, with its build | 9 min |
| Tests that failed, then the stored half | 3 min |
| Where it is saved, the old documents, six test files | 4 min |
| The whole of `parity`: refused after a build of 9 min; then 1 min with four lanes differing | 10 min |
| `--write` of six lanes | seconds |
| `tools`, twice, and its answers | 7 min |
| `coverage`, `stale`, `rest_law`; clippy over the workspace | 1 and 3 min |
| The whole of `parity` again, agreeing | 7 min |

**Where somebody could have been hurt**

- **"An older build skips what it does not know" is not true of everything.** A decision of a review is read strictly: a field put into one makes
  every older build take that decision for one it cannot read. The pages would have led me to put it there; a comment in the reader stopped me.
  By a search, not studied, two more readers are strict: `ai/swarm/swarm_book.rs` and the remote's `LAST_MINUTES` in `neue-ai/src/remote/desk.rs`.
- **What an older build's sync makes of a new key** is not said. It joins objects key by key, and of two lists that both changed takes one whole.
  So the history is an object by passage and by time, and two devices' decisions both stay, whichever build joins them.
- **No page says how to try a new document on an older build.** `xtask kept` asks the other way round. Mine is held by the reader, which did not change.

**The kept answers with no Kotlin**: they can be changed, by the page alone, but for one thing. A question written into a lane's file by hand
makes the whole run refuse at its start, since the manifest no longer fits; `--write --lane` of that lane first puts it right.

## What this build writes, read by an older one (25 December)

- **`cargo xtask older <tag or commit>`** (`xtask/src/older.rs`, `older_kinds.rs`) makes every stored document with every field set to
  something, every kind and every choice in it somewhere, has the older build read and write each, and says what is refused, lost, changed or
  dropped. A dropped key alone passes: that is a field the older app does not have. The other three fail.
- **Who answers.** The older commit's Rust app, when it has this command, and its Kotlin app, given `OlderReadsTest` when it has none; both when
  both are there. No tag has a Rust app that can be asked yet: the first release with this commit in it is the first.
- **What it says today of v1.5.12**: 98 kinds, 768 documents; nothing refused, lost or changed. It drops three keys: a turn's `taken`
  (`ai/sessions`), a review's `print` (`duel/coach`) and a campaign's `review` in what the desk sends a phone. Three kinds could not be asked (`ended-*.jsonl`, `clearing.json`,
  `companion/match.json`): Kotlin's core has no reader of theirs.
- **It notices.** Three newer things planted here and this commit asked: a new speaker in a conversation was refused by both apps, a new
  way for a window to stand was lost by both, a new field was dropped by both.
- **The samples come from the types** (`neue_core::kotlinx::samples`), so a new field is asked about with no line of its own. Where the reader
  takes a made-up word away, `every_field_is_set_to_something` fails and names the field: it gets a line in `HELD`, or in `UNSET` with why.
- **What it does not do.** It asks what the documents hold, not what two devices make of them in sync. A file that neither `neue_store::files`
  nor `older_kinds.rs` names is not asked. The fourteen cases r62-book and reviewer C wrote of were in no note I could find: this is
  every kind instead. It needs about a gigabyte for a Kotlin tree, more for a Rust one, under `target/older`; nothing takes them away.
- **For r713**: `start/areas/storage.md` could name the command beside `kept`, and the release could run it on the tag before.
- **What r72a found, mended**: a tree asked before is lent today's runner again, and one cut short in the making is made again.
- **The refusal of a lane changed by hand** names the command that writes it.

## Small faults a person meets (25 December)

- **B706, B46, B44, B603, B604, B651, B73** were mended already (`a40a30f9a`, `ddd41f5a1`), **B43** by `f88789538`, **B170** as B710. Only
  their rows were old.
- **B41**: `neue_host::background`, as Kotlin's `Background`. A named thread that breaks down is a line in the log and a note for nine
  seconds, on the desk and on Android, and the app carries on. Android keeps `last-crash.txt` and the journal for its own thread alone. A
  thread of `work.rs` and a tool of Ai's are in the log alone: their own page says it. So is a thread with no name.
- **Not tried** on an emulator or a phone: the walk has no way to break a thread that is not the app's.

## Every row of BUGS.md below B500 (25 December)

- **`bugs-below-500.tsv`**, a line for each of the 367. 157 say plainly that they are mended in both and were not looked into: their note says
  "The row's own word". The other 210 were each looked for in the code of both apps, and no test was run again for them.
- **"Its mend was not followed line by line"**: the function the row names is there, and the row's word for the rest was taken.
- **B23, mended in both**: `against` is the matchup used for an opponent wherever one is asked for. Which of two was made last is told by
  their order in the file, the only thing kept of it. A name that two decks of a web share means neither, and is kept as a name.
- **States the lead did not name**: *Mended. Rust alone had it*, and a few that need a sentence.

## Shootout on a phone lying down (25 December)

- **B105, B1057, B23** are mended in both, on r72a's 65d1ec12f. Upright is r72a's (B1054), lying down is `ShootoutLying.kt` and `beside`.
- **What is asked begins at its top with each hand.** A card read moves no answer: its words stand under the one hand, under a pair's
  question, and over the title for theirs over yours, where a press puts them away.
- **Left on `usability/first-deck`**: a card's whole words on an upright phone.
- **Not done**: after Stop and another opponent, *No results yet* offers no way on but finding Setup. No row yet.
- **Not tried** on an emulator or a phone.

## The same maths on every system (26 December)

- **`neue_core::everywhere`** is `exp`, `ln`, `log10`, `pow`, `sin` and `cos` that give the same bits on every system. What picks, rates,
  groups, orders or calls a thing takes them from there. `what_decides_never_asks_the_system` reads the core for the rest; `LEFT` names
  what only draws, moves, sounds or works out what a person typed.
- **Read, and left as they were**: the Mapper's boards, *Cards like this*, the side chooser, `MatchupLedger` and the instruments' lists
  use only + − × ÷ and a square root, so an equal pair falls alike everywhere.
- **Left**: Kotlin keeps the JVM's maths, and a script's own `Math` in the World is the system's.

## The release after 1.3.7, read as one difference (26 December)

- **One fault**, in 1.3.7 as well: a write begun on the window's thread gave its turn back only there, and the close holds that thread.
  A duel's last move and an event on Prep were lost behind a write under way. `core/async/OneAtATime` (4b7993526, Kotlin); `ClosingBehindAWriteTest`.
- **The drafts of its notes** are `docs/releases/drafts/neue-v1.3.8.md` and `v1.5.14.md`. What each still waits for is at its end.

## What a flush costs a restore and a first sync (26 December)

A made-up year (`year.py`: 988 files, 200 decks), one run each on a cloud server's fast disk, each flush made to wait 0, 10 or 150 ms by a
preloaded library that also counts them. Kotlin by each release's own holders without a window, Rust by its own sync and restore as an
optimised build. Seconds; flushes in brackets. A real disk joins some flushes together, so a fixed wait for each is the worst of it.

| | 1.3.6 | 1.3.7 | Kotlin c3e3ed9dd | Rust c3e3ed9dd |
| --- | --- | --- | --- | --- |
| A backup restored over the folder | 2.3, 10.9, 123 (800) | 2.4, 10.7, 123 (800) | 2.7, 21.8, 272 (1,786) | 2.5, 32.1, 425 (2,808) |
| First sync, all of it sent | 2.1, 1.6, – (4) | 1.8, 1.9, 3.9 (12) | 2.2, 15.5, 187 (1,224) | 1.2, 14.4, 189 (1,244) |
| First sync, all of it received | 2.3, 10.7, 125 (808) | 3.1, 11.6, 127 (820) | 3.6, 27.4, 348 (2,283) | 5.3, 34.9, 433 (2,838) |
| First start after the update, the window drawn | 3.7, 2.6, 2.8 (8) | 3.0, 2.8, 2.9 (12) | not run | its data alone: 0.3, 1.2, 13.8 (1,015) |

- **Where they come from**: a deck costs the library four in every app. Kotlin since `File.writeWhole` flushes each file once, and
  `.outside.json` once for each of 500 conversations received; Rust each file, and its folder too where the system is no Windows.
- **The window's thread** was held 0.11 s at most in Kotlin. In Rust, as a restore ends, 0.28 s at 10 ms and 3.6 s at 150: `put_settings`.
- **Rust's first start flushes a thousand files side by side**, so they cost a tenth: the way for the others too.

### Four waited for at once (B1239, 26 December)

The same year and the same waits, one run each, both apps at cec101794 over c5d547556, Rust as an optimised build. Seconds at 10 and
150 ms a flush; flushes in brackets. The last column is Rust with `synchronous=EXTRA`, as r62-book adds it for B1264.

| | Kotlin | Rust | Rust, EXTRA |
| --- | --- | --- | --- |
| A backup restored over the folder | 5.4, 41 (994) | 4.8, 42 (1,010) | 5.0, 43 (1,013) |
| First sync, all of it sent | 6.9, 58 (1,224) | 5.2, 60 (1,246) | 5.5, 60 (1,248) |
| First sync, all of it received | 8.1, 68 (1,511) | 8.8, 68 (1,122) | 10.2, 68 (1,132) |

The window was held 0.16 s at most in Kotlin; in Rust, as a restore ends, 58 ms at 10 ms a flush and 0.6 s at 150 (0.76 with EXTRA).

- **How**: `WholeBatch` (`core/files/WholeFiles.kt`), `Together` and `Ahead` (`neue-profile/src/together.rs`). The next files are written
  beside their places, four waited for at once, and each is put in its place in its turn, looked at once more as it is. A sync does so for
  32 steps at a time, and only with a folder on this computer; a restore for 64 files or 16 MB.
- **The decks** are one step of the library: all of a restore's, before its files, and those of each 32 steps of a sync. Where the step
  fails each goes by itself. The deck on the builder, and one changed since the sync looked, are always looked at by themselves.
- **Before anything is told of**: Rust waits for the folders (Mac, Linux, Android) and only then writes `sync/taken.jsonl`, one line for
  the 32; the place's folder before this device's list; a campaign's log before the rest of it. Kotlin waits for no folder, as before.
- **An end by force** leaves each file the old or the new whole. **Between two parts** of 32 steps it is no worse than today's between two
  decks: all of the part is in place and has its line (r710a, by reading). **Within a part**, after its decks' step and before its line,
  up to 32 decks or files stand here that nothing says came, where today it is one. The next sync finds what nobody touched since the same
  on both sides and agrees. One another device changed before that has a needless copy beside it, and one another device deleted comes
  back. Nothing is lost, and nothing deleted. It is so for the second or so that a part takes.
- **What such an end leaves** (`*.ahead.tmp`, `*.writing-*.tmp`) goes at the next look: here at once, in the place a day later, since
  another device may be at it. The switch does not take Kotlin's for a file the person was saving (`adopt.rs`).
- **Two devices, or two names**: a file written ahead has a name of its device's own, and of two that differ in capitals alone one is.
- **The settings of a restore** go in by the library's own thread (`Shelf`) in one step, and over what the window wrote meanwhile. What is
  the same as it was is no longer written. What still holds the window is `settle`, which writes what it holds first.
- **After reviewer A and r710a**: a sync holds no more than 16 MB ahead each way, and reads nothing in the place twice; a guide's original
  is on the disk before the guide that takes its place (Rust's folders); and an app closed as a restore's settings go in no longer writes
  the older ones over them (`backups::settling`).
- **Known, and left**: a sync that stops in the middle of a part may leave decks in the library whose turn never came. The next one
  finds them agreed. One that this app writes otherwise than its sender did is then kept twice, as a copy beside.
- **Not as asked**: `.outside.json` is one file for each conversation, so it cannot be written once a sync. Kotlin marks those of the next
  32 steps together, before any of them is in its place.
- **No test of its own**: that a folder is waited for before `taken.jsonl` is written, but in the engine's order (`sync_ahead.rs`). The
  power cut inside a batch on some 40,000 disks is r62-book's (`rust-work/r62-book`), over ce33e3382: no half file and no half restore.

## Kotlin's whole tests over the next base (26 December)

At 801fee545 (c5d547556 and B1239's half): `:neue` 1,605, one failed and one skipped; `:core` 5,595, none failed and one skipped. The one
was `AfterUndoTest.aSearchUnderWayEndsWithUndo`, a test's own: the search thinks for half a second, once, and the test looked for that
between two frames. With frames of a second it fails each time. Mended by looking and undoing on the window's own thread (c72e41691); the
lead's line has r78a's mend of the same.

# Paused on 26 December, 18:16 UTC (kai's word: the week's usage)

- **Pull request 26**: yes with f47492d33a. The walk's "looks otherwise in the dark" is mended too (f0d627d380): it compared files, not pictures.
- **B909 is B1281**, the same hole mended twice, and the two change `coming` in two ways. Keep one: B1281 (5194871b90, 14debb0a38) or B909
  (cc856c7539, f6bfe9a18a). In Rust each was laid over 884ac20bf with this branch, and each holds the other's tests and the play.
- **Whether anything else has that hole**: no, by reading both apps. Only decks are put in place ahead of their turn. Files are laid beside
  and take their place at their turn; webs and settings are written at theirs.
- **The play of B1239, B1281 and B1285 together**, Rust: 60 seeds green over B909's head and over B1281's (411 syncs ended early, 244 with
  decks here ahead, 115 with a deletion said); 116 sync tests, none failed, in each.

# Gone on, 28 December

- **The play is a test in both apps** (B1239, B1281 and B1285 together; `NEUE_PLAYS` plays more): `sync/tests.rs` and `SyncRefusalTest`. Played
  400 seeds each, green: Rust 2,751 syncs ended early, Kotlin 1,508. With B1281 or B1285 taken out it fails in both.
- **What such an end leaves** (`*.ahead.tmp`, `*.writing-*.tmp`, `.name.tmp`) is never sent, never backed up and never read as the file, in
  both apps: each has a test, which fails when the filters are out. The next sync takes its own app's away. The other app's stay until somebody
  deletes them: Kotlin's `.ahead.tmp` under Rust, Rust's `.writing-` under Kotlin.
- Not played: the disk itself cut (r62-book's), and a restore cut in the middle.

# B1375: what either app left half written (28 December, Rust alone)

- `neue_profile::halves` says by its name what a file is a half of: this app's `x.writing-<process>-<n>.tmp`; Kotlin's `.x.<eight>.ahead.tmp`,
  `.x.tmp`, `x.tmp` of long ago, and `.guide-`, `.pack-`, `pending-<n>.tmp`, which do not say of what.
- **As the app opens** (`Backups::opened`, after the first start has kept its copy, on its own thread, the folder held): those a day old, in the
  folders the app writes. Not in a kept copy, a browser's profile or a seminar's sound; not `x.tmp`, which a person may have named so; and not
  `.x.tmp` with no `x` beside it, which may be the last that was written (B1082).
- **With its file, at once** (`DataRoot::remove_file`), there or not; and a folder deleted whole asks `files_and_halves`.
- Left: what `recovered/cut-off` holds of a deck deleted since stays there, as the person was told where it lies.

# What stands open while a sync comes in (B1382 to B1384, 28 December)

The table is hunt/ai's (`hunt-ai.md`). Kotlin's half of the three is this branch's, with r76b's mend over it; Rust's is hunt/ai's with
d954b2f87a over it. Its rule changed: what a screen holds is known to be unsaved by what the save said, never by comparing it with the file,
or what a sync left half way is taken for the person's own. In Rust it now holds an app's code, a written effect and a world not open too.

Not in that table, read and not mended. Each only between the file's coming and the sync's end, and no written words but the last:

| Open here | What may go | Where |
|---|---|---|
| Shootout's leans | The other device's steps, by the next lean changed here | `shootout/ShootoutReading.kt:100`; Rust `shootout/reading.rs` |
| An effect's review | The other device's *seen*, by one pressed here | `effects/Effects.kt:330` |
| A puzzle's answer | The other device's answer | `mapper/MapperPuzzles.kt:228` |
| The World's desktop | Where its windows stood | `world/desk/WorldDeskState.kt:137` |
| One seminar written out on two desks at once | One of the two transcripts of the same sound | `seminar/Seminars.kt:350` |

Well, by reading: combos, house rulings, the lists of effects asked and played, the goldfish, the Mapper's suite, Shootout's hands and rubric,
Ai's proposals, the settings. The duel in play does not travel.

`backups::tests::an_edit_that_was_refused_is_not_written_over_what_a_restore_put_back` fell now and then on a busy machine, before this work
too: the test's own fault, mended on the lead's line (251c92ea76). What is real behind it is B1386.

Done for tonight; r76b reads d954b2f87a. The whole of neue-pages was not run on it, nor Android or the rest of `:neue` on the Kotlin half.

# 126, the question tray (from 30 December; `docs/harness/EARLY.md`)

**The form** is `neue-core/src/ai/questions/`: `tray` (what is kept, `ai/questions/<deck>.json`), `asking` (in, and answered), `doing` (what an answer does,
on this device), `telling` (what Ai and a report are told). For the pieces that stand on it:

- **To ask**: `asking::hold(&tray, &Ask {…}, now)`. A change goes in `does` (`Deed`): its kind, what it changes (`of`), the change and what stands there now
  in your own form, the deck's print, and `key`, **what it comes to** (cards, counts, plan, scope), the same for every way of writing it. By kind, `of` and
  `key` two changes are one. `by`, `outside` and the deck are the run's to say, never a model's.
- **To do**: a row in `neue-pages/src/tray/deeds.rs`. It compares `was`, `deck` and `key` (worked out again from `data`) with what stands, and fails in words
  where they differ. Its undoing is given what it made, and `says` puts the change in words out of the data: the person sees that beside Ai's sentence.
- **What `says` gives is a `Reading`** (`ai/questions/reading.rs`): the app's own words are `&'static str`, and nobody else's can be given as them. A reason, a name or
  a note goes in by `.quotes(…)`, on one line and between marks it cannot close; cards by `.cards(&index, &ids)`, numbers by `.count(n)`. A new kind has a row in
  `every()` of `tray/tests.rs`, with forged words in all that a model chose, or the test falls. What is not a `Reading` (a claim, `changes`) quotes by `reading::quote`.
- **A report and a goal** ask `telling::brought(&tray, from, to)`.

**The file shows, and sets nothing going** (the lead, 30 December). A yes is carried out on the device where it was pressed, at once, by that device's own
record (`ai/run/questions.json`: no sync, no backup). What came of it stands under the question with the device's name. A yes that came by a sync does
nothing here and gives nothing to press. What this device did is undone when the person takes the yes back here, or says no here; after a no from another
device it is theirs to press.

**A yes counts for what was shown**, by its print, wherever more is brought: then it is asked again, with what is new. A no counts whatever is found. The
person's last word is in the print, so a letter that comes twice is taken once.

**A change of the deck's cards** (`cards.rs`; the lead's word, 31 December): `hold_question` takes `ops`, as `edit_deck` does. The app works out what they come to, by card and
section against the deck as it is, and that is the change's key: a no holds for it in any words. A yes to it changes no deck; Ai may propose it then, and Apply is the
person's. `deck_propose` asks the tray first: a no to the very change, or a question of it that waits, and no card is made.
**The person's newer word goes before their older one** (the lead, 31 December): in the panel's own answer to a turn of theirs (`cards::answers_the_person`, by the
turn's own mark; no crew, study, schedule, Claude's turn or turn of the app's) the card is made with that no on it, and their Apply takes the no back (`tray::applied`).
Not now leaves it. A held question stays refused: it is for one who is not there.

**A no in words alone binds nothing by itself.** Where a new question or a proposal is about a card that an earlier no is about (its printed name whole, an *s* after it
allowed; by card, so another artwork is the same), it is made all the same and the no stands beside it, on the proposal's card too, with Ai's word on how it is another
(`unlike`, asked for once; empty, it says *It did not say*). It counts for nothing in the two noes. A proposal keeps this in `beside`, which Kotlin reads past and drops as it writes.

**A no is never asked again**: the same words in other signs or capitals, with words put to them or left out, or the same change under any words. *Not*, *no*
and the like make a claim another. Another change of the same thing is held with the no beside it; after two noes, for one list of the deck, no more.
A claim in quite other words with no change to compare is another question to the code: only Ai's word and the person see that it is not.

Decided: thirty wait at most, a deck. A copy of a deck takes no questions with it. A backup put back is joined with what is there, so a no since then holds.
A run about no saved deck holds nothing and is told so. A crew over several decks asks about the open one. An entry whose id is not made of what it asks is
left in the file and shown to nobody. **Kotlin** never writes the file, syncs it as any other, and leaves it when a deck is deleted or everything forgotten.
**Reviewer B's yes to 126 whole at 237099ff5a (30 December).** The kept answers are the branch's last commit alone; to write `ai-words` anew the lead's
15a0ba21da is needed too, for a case's name with a sign in it. Lanes that move by it, written with the last commit: `ai-words`, `ai-catalogue`, `ai-tiers` and `crew-claims`, no other in the whole of parity; and
`--test tools` (three) and `ai_shots` (33 windows, whose *≈41k* of context is *≈42k* with two tools more). `crews_played` is held to Kotlin's own recordings: what only this app has is left out there by name (`LEFT_HERE`, and
`neue-ai/tests/common/only_here.rs`, which `scores` and `lab` read too), and a name nothing needs any more falls too. It fell for a brief's word, a third tool and a
file, each planted.
Seen once, in the whole run of `neue-ai`, and not in 25 runs by itself: `swarm`'s `a_night_with_an_empty_account_that_says_it_is_busy`, whose page said *busy*
of an account the test looks for as *out for now*. 126 touches nothing of the swarm; not looked into.

**A phone** has its own dialog, whose answers are its own (a yes there does what that phone can do). In *Your desk* it sees its desk's questions one at a
time (`RemoteFeed.asks`; one of more than 2,000 characters goes as a name, to be read at the desk), and sends a signed `decide` (yes and no alike) over the
print of all it showed (`telling::print_ask`): the deck, the question, the change as the desk reads it, the earlier noes. The desk's window
(`tray::decided`) works the print out again and takes it as a press there. Nothing buzzes for a question: it can wait. An older desk says it does not
read that kind of message; an older phone shows nothing of it. What no reader has: a phone's taking back at its desk (it is done at the desk).

Ai reads what was answered by `held_questions`, and is told as it asks; it is put in no prompt, which every run would pay for.

**Kai's second answer: built on this branch; *Taint means Keep* is the rule everywhere until it is joined** (what Ai read on the web goes in without a Keep once the check proves it, with undo; the rest is a
question). *Taint means Keep* stands as it is until this is joined.

- **Who judges**: code alone, as the write is put down, from the write itself, the deck's ledger and its prints. `operator_keep::verified` is the
  start and is not enough: there Claude has read the words, and here nobody has. A proven number may have a sentence beside it that no check knows.
- **The app writes it itself, and takes Ai's only where it is that, letter for letter** (reviewer B's A to G; `ai/crew/proven_alone.rs`). For a guide: a sentence of
  opening odds, from what `hand_odds` was asked and worked out again now, or whole sentences of a card's text under its printed name. No list of allowed words:
  those can still say something false together.
- **No file decides**: ledger and playbook come by sync, so they say what was asked and never what was found. A line's check is run again here.
- **Each entry alone**; the proven of a write go in and the rest of it is the one question. **What takes anything out or another's place** is a question whole.
- **Judged again as it goes in** (its content, and that its place has not changed); at most 20 a deck in a run; **a no holds for the content**, by the check too.
- **A line** (`ai/playbook/own_line.rs`): the app's own title, steps and board, read back to be the same, every other field empty (sources, against and its id too), and
  followed here again. An effect no test has looked at, one that spends a card or uses an effect the line does not
  name is a question. Only first or second, never *either*, as one of them alone is run.
- **The way in** (`neue-pages/src/tray/writes.rs`, on the window's tick as the reviews change): a guide's proven entries become a write of their own, kept with "The app
  proved it: …", their ledger records made on the deck as it is; the rest is one question (`crew-write`), whose yes is the person's Keep and whose no takes it
  out. What the app kept the person can take back in the review. A no holds for the words, and for what `hand_odds` was asked behind them. Decided in the review, it is not
  asked any more. The twenty are counted a conversation and a deck, guide and lines together; a line has none today.
- **Only the desk that holds the write** keeps it, takes it back or says that it is decided: the question names that desk by its own id, and every other device says where it is
  answered. A phone signs to that desk as to any question. What a no took out stays out, so that answer is not taken back.
- **Where a tray or a review does not read**, a no may stand in it: nothing goes in by itself. What the app kept is shown in the review with why and an Undo, is
  the app's decision and not kai's in the decision log, and counts in no keep rate.
- **A line is always a question**: an effect no test has looked at proves nothing (reviewer B), and neither app runs a script's tests. The question says what the engine found.
- To come: the app's own form told to Ai as it writes, and a taking back in the review remembered after that review is cleared.
- **Known, and left**: after *Forget everything* a desk has a new id, so an old question that another device brings back says for ever to answer it on this same desk.
- **Never by itself**: a conversation or task this desk does not know (`Unwatched`), a source that was not written down, a later write to the same place that waits, the
  profile's own Hold, Heavy Swarm's drafts (its two advisors stay).
- **Undo** (`Reviews::undo`) takes back what the check kept too, as long as what it wrote stands.
- **It is said**: "the app proved it: …" with its proofs under the write, apart from the person's own Keep; the report counts them.
- **The rest**: one question a write (kind `crew-write`, `of` its conversation and number, `key` its content), the words whole, where they are from, and before and
  after. Yes keeps it. **No undoes it**, for which `Kind` gets a row of its own; a write is one question and not one for each entry. More than thirty wait in the review as today.

# One question for all that a swarm wrote (31 December, the lead's word)

- **The file is as it was**: a question a write. `tray::items` shows those of one run and one deck that came after reading outside as one, at the desk and to the phone, and
  the count counts it as one. "One by one" shows them singly.
- **What is listed is what is answered**: id and print, thing by thing (`telling::listed`), from what was drawn. One that changed or was decided since is left out, and that is said; what was
  written since is asked after it. The phone signs the same list (`Decide.parts`, id "@").
- **A chapter is read as words** (`ai/questions/chapters.rs`): title, place, paragraphs, a table's cells; what changed by what went and what came. Ids and stamps are left out.
- **No** takes all of it out, the newest first. **A yes can be taken back** now, for one question too: what it let in is taken out as long as it stands as written (`Reviews::takes_out`), and
  what cannot be is named. What a no took out stays out.
- **A swarm's writes take no room from Ai's questions** (hunt/ai's scripted night): Ai's thirty are counted apart from the app's own (`tray::WROTE`), of which a hundred wait a deck; what
  finds no room is asked once there is some. Ai reads how many of them wait and not a line for each. A letter from the phone names thirty at most, and says how many come after.
- **Left**: a hundred answered at once took 5 seconds in a debug build, on the window's thread; not measured in release. What is too long for a phone is left out of its list and counted beside it;
  "Your answers" lists each by itself.

# LATER 68 (from 31 December): a siding plan's other wordings, and sources nobody read

- **Found and not read** (`ai/playbook/siding_words.rs`): "-3 X +1 Y", "Cut 3 X", "Bring in all 3 Y", a table, a line with no colon. They are sent back with the form, for a guess at one
  could judge what was never meant. A verb that also tells of play counts only with a number and a card of the deck that goes that way: out of the main, in from the side alone.
- **"Take out" and "swap" are said of play too**: they count only where nothing but a turn or "you" stands before them, or a card of the side deck comes in for it. A line with no
  colon needs a card that goes that way, or "side" (reviewer B: "you see it in 60% of hands").
- **Let past, unread**: "Replace 3 X with 1 Y", "Remove 3 X, add 1 Y", "Drop 2 X for 1 Y", "3 X -> 1 Y", "OUT 3 X IN 1 Y"; and one plan written twice passes as two builds.
- **Read as the form's own**: "On the play" and "On the draw" as turns.
- **No longer sent back**: "watch out: X", "ways out: 1 X", "Most lists side out 3 X", "I side in 3 of four rounds", and a turn given twice for two builds, where each plan can be played by
  itself. One that could be read as a single plan before still is.
- **No sources**: "common sense", "inferred", "AI analysis", "widely known", "general knowledge #3", a guess, a judgment. "inferred from their list" is one.
- `Held` has the main and the side deck's names. In parity `swarm-keep` alone moves, and nothing in it that was refused passes.

# LATER 69 (from 31 December): what the person taught, known as theirs

- **Without spaces** (`ai/playbook/spoken.rs`): in Japanese, Chinese or Thai their words are found by their letters, in order, six of them or as much as that
  (a word in Latin letters beside them counts two). Words with spaces are found as before: three, whole.
- **In Ai's own words** no code can tell a fair account from another, so they are asked (`ai/questions/taught.rs`, `tray/taught.rs`; kind `taught`): the whole entry
  under the app's quotation marks. Yes makes the source "the person" and *inferred* *stated*; no leaves it Ai's account; either is taken back while the entry stands.
- **Asked only** of a write in a turn of the person's own, by no agent, study or schedule and after nothing read outside; three a write at most. An entry that then says
  another thing, or is gone, takes its question with it. A yes is to the words: what stands is what was read out.
- **A yes is to the words it was given to** (reviewer B): changed by a write or folded into another entry, they are Ai's account again and asked about anew, unless what is new
  in them stands in what the person wrote. A run of katakana is one word, so a name said once makes nothing theirs.
- **For LATER, older than this**: an entry in words the person wrote keeps "the person" when its words are changed (Kotlin too); and a sentence that is only a card's name of
  three words, said once, makes an entry of that title theirs. Such a sentence should count for nothing.
- **Left**: an entry that came by a merge or by Sleep is not asked about; Korean has spaces and is found by whole words, so an ending changed is an account.

# On the joined tree, 1 January

1. **Laid**: `8a6c809e28..2bd87889c3^2`, with Reviewer B to read. Two tests wait for r710a-sync's kept answers: `neue-pages --test tools` (9 calls), `neue-runs` `crews_played` (1 place).
2. **The tray over ten nights** (`neue-runs/src/proving_tests/ten_nights_tests.rs`): a made-up evening after each of ten nights, by dice: each yes, no, Undo, Keep and *Take it back* pressed once,
   twice, or late where another thing may stand by then; a phone's letter late and twice; the app closed and opened; another device's answers; lines the person writes or strikes out by hand; what was
   refused written again. After every step the guide, the reviews and the tray say the same, each line of the person's is there once, and nothing that was taken out goes in by itself. 250 rounds of
   ten nights were run, nothing to mend. Four planted faults each made it fall. Three rounds run with the tests; `NEUE_NIGHTS=<first> NEUE_NIGHTS_MANY=<how many>` asks more, `NEUE_NIGHTS_TOLD=1` prints them.
   *Not in it*: two devices that each ran a swarm, two apps on one folder, and an app ended in the middle of a press.
3. **The help page of a night**: `docs/help/a-night.md`, its seven pictures drawn by `cargo test -p neue-runs --lib draws_the_help_page -- --ignored`, press by press as the page tells it.
4. **A goal called reached or not** (B1683): the report said "1 goal to call reached or not", and nothing in the app let the person call it. *Reached* and *Not yet* stand under it now, and *Take it back*
   on the page until that is closed. *Not yet* opens the goal with no proof set, and the next swarm here goes on with it: what was said did not prove it. Two clicks are one; a word that comes after another device's does nothing and says so; it is
   said in the words of the goal's own file, for a report may come from elsewhere. **For kai before it joins**: `for-kai-r67c/9-a-goal-reached-or-not.png`, before the word and after *Reached*, critic A's reading taken in: the presses under the question, the goal said once. Their word stands in the goal's own line. Claude at the desk hears of it. The help
   page's text and two of its pictures go with it.
5. **Met, not mended**: notes written after reading outside all have one name in the report, so that four stand there alike until *See* is pressed.
6. **A No on which a later write stands** (B1695): it is kept as said, the question says that it waits for the later one, and the window's tick carries it out once that is decided, or the app is opened
   again; one that cannot be carried out then is asked again with the reason. Two neighbours are mended with it: a line that a later write, of the same swarm or another night's, had replaced came back
   with a No to both; and a Yes taken back under a later write was never taken out. One fact stands in one place: `crew_review::is_under` and `rewritten`. The ten nights change lines too now; 150 rounds
   ran through. **Left**: where both of two Yeses are taken back, the older one's first, and the newer had replaced the older's line, that line stands in the guide again. To mend it a review has to know
   when something was taken out.
7. **A Yes taken back under a later write** says that it waits and is carried out like a No, and so does a No said after it. What waits is known by this device's own record.
8. **Siding plans and a web's notes** (`ten_plans_tests.rs`, and a second round of `ten_nights_tests.rs`): ten nights each, pressed twice, late, after a restart, with a plan changed meanwhile by hand or
   by a sync and answers given on another device. 70 rounds of plans and 38 of notes ran through once point 7 was mended, which the notes found. *Not in it yet*: by keys alone, on a phone, and a deck
   taken out of its web before the yes.
9. **Met, not mended**: the second click of two on a dialog's *Close* falls on the page under it. Over Siding it takes a card out of the plan.
10. **How much of what changed is not done yet** (B1778): "Changed: 7 lines of play. 3 of them wait for your yes.", by the swarm's own review as it is now. Of another device's nothing is said. "On …" stands
    under a run only where that was on another device.
11. **An agent's question that is cut** (B1832): *Show all* under it in the swarm's block and, for a swarm beside the panel, in the tray. A paired phone is told how long all of it is and offers no Yes
    to what it was not shown; the desk refuses one, also from a phone that does not know of it, whose print is another. A question that waits for somebody with only their phone is so answered no or
    runs out: nobody's night was found to hang on it, for Overnight never waits for a yes.
12. **Answered, the next question comes by itself** (LATER 93, first half). Over it stands the answer just given in one line, with *Take it back*; Later, No and Yes rest for 700 ms and begin again
    with each press in that time, so that neither a double click nor a key held down answers two. What was put off does not come again by itself. After the last the tray closes and a note says the
    answer with its way back; opened from the Siding page it closes after its one. It stays open where something is left to say: what could not be done, and *Never again* after a No to a siding plan.
    Opening the tray puts its note away, which would stand on its presses. By the keys a question is three presses at most, on a phone one tap. A question is called in that line as it was asked:
    what a swarm wrote was called "It was decided in the swarm's review already." once it was. The remote's page on a phone keeps its *Next*: what comes of an answer there is known by the desk alone.
    **A double click on the last answer falls on what is beneath**, as on any dialog that closes (B1816, r713's: told them). For kai: `for-kai-r67c/10-the-next-comes-by-itself.png`.
    Beside it: `neue-operator --test records` fell once in some hundreds for the made-up name of its own folder; it looks for three letters now.
13. **What Heavy Swarm's advisor held over is a question of the tray** (LATER 93, second half). Which drafts are asked is `swarm::keep::held_over`; they are read from this device's own journals and
    drafts as the campaigns are, and never from a tray's file, so nothing that a sync brings asks or answers one. A yes is the journal's *Keep* and a no its *Undo*, through `Swarms::answer`: the same
    `reverse_if`, gates and all, held to the entry that was shown, so that what was decided meanwhile is left alone. It runs beside the window; the next question comes at once, a note says what came of
    it, and what was not carried out is asked again with its reason. No *Take it back*: a hold cannot be given back, and the journal, one press away, turns either round. They come after the questions of
    the decks, with Heavy Swarm on and at the desk alone; the paired phone has them in its own journal, as before. The morning report counts them with the rest and leads to the tray.
    For kai: `for-kai-r67c/11-a-draft-held-over.png`. Critic A's point 7 (the keys Y, N and L) is not built.
