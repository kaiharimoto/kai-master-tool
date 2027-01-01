# R6.7a, the rest of the harness's logic

- **Done.** `rust/crates/neue-core/src/ai/`: `web/`, `usage/`, `vision/`, `video/`, `advisor/`, `latest_writes.rs`, `meta/`
  (what was left), `library/`, `mcp/`, `cli/`, `eval/`, `ai_demo.rs`. Sixteen lanes: `web-guard`, `ai-spend`, `ai-pictures`,
  `ai-video`, `ai-advisor`, `ai-writes`, `field-words`, `ai-library`, `ai-mcp`, `ai-cli`, `ai-eval`, `ai-eval-sets`,
  `ai-trust`, `ai-trials`, `ai-puzzles`, `ai-optimize`.
- **Left out**, for the slices that open sockets, processes and files: `UrlGuard.get` (whoever follows a redirect must ask
  `url_guard::refusal` of every hop), the MCP server's HTTP side, starting the command-line apps. `EvalItem`'s
  serialisation too, which only a Kotlin test uses.
- **Decided.** `McpServerCore` never runs a tool: `begin` answers, or gives the call to run and what waits for it, and
  `answered` goes on. `LatestWrites` is a queue its host drives (`take_next`, `written`). A search's cancel is a closure.
- **Where Rust does not throw as Kotlin does**: a kept field's name with more days than an Int holds, a stream's end whose
  `is_error` or cost is a list or an object, a decklist's row with a count past an Int. Each is passed by; those inputs are
  not in the fixtures.
- **Small mistakes**, 4,237 planted: 3,826 caught, 326 got through, 15 never reached, 70 do not compile. What is left
  is nearly all the same answer another way, a bound held twice, or a table the puzzles' own cards cannot make. A few are
  words no lane shows: a puzzle card's type line, and the titles the optimization's own bounds propose.
- **In hand**: R6.7b (`docs/harness/briefs/r67b.md`), on this branch: the session may push to no other.
  - Done: a search's page read (`ai/web/search_results.rs`, lane `web-search`) and where a redirect leads
    (`ai/web/redirect.rs`, lane `web-hops`): 182 cases, 49 wrong ports caught, 300 random inputs of each kind.
  - Done: the crate `neue-ai`, with the folders that are this device's alone (`private_folders.rs`: the command-line apps'
    own, a turn's files, and the move of the keys' file from its place before 1.0.99). The keys are `neue-store`'s
    `secrets.rs`, from `release-prep/installs`: this crate has none of its own.
  - Open from the review of R6.7a, three mistakes no case asks (closed on 24 December, `hunt/ai`): `combos::reach` left out of `puzzle_table::step`; who
    `puzzle_table::greedy` attacks with, and in what order; the words of the optimization's own bounds.
  - Done: requests that stream, `neue-net/src/live.rs`. An answer comes a line at a time from a thread of its own; a stop
    ends it at once in every state and shuts its connection; no redirect is followed; every address a name leads to is
    judged, and the one asked is one that was judged; nothing said of a failure holds a key. Plain http goes to this device
    and its network alone, by the address and not only by the name, which Kotlin does not ask.
  - Done: `OpenAiChatBackend` over it (`neue-ai/src/open_ai.rs`), with the models read live. A server that says a key back
    has it taken out of what is shown. A list of models that sends elsewhere is an error here, where Kotlin follows it.
  - Done: a page as the words on it (`ai/web/html_text.rs`, lane `web-text`) and the web half of `AiHarness`
    (`neue-ai/src/web.rs`): a page read through its redirects, each place judged, and a search with the wiki behind it. A
    redirect takes no query with it, unlike Kotlin's (the lead decided); the lane `web-hops` still holds Kotlin's old way
    and moves with the mend in Kotlin. The three web lanes: 215 cases, 74 wrong ports, 250 random inputs of each kind.
  - Found in Kotlin: `HtmlText` looks a tag up in the page's small letters by its place there, so a letter that grows as it
    is made small (a Turkish capital I with a dot) shifts every place after it: a title loses a letter, and near the page's
    end it throws. Rust does the same but never throws.
  - Reviewed: critic A read the first part (up to `8a6e94ae9`); its five points are mended at `f9cb7ca13`, and it is asked to
    look again, and at what came after. Android's clippy is clean on both crates.
  - **The seam with Ai's panel** (R7.8b, `rust-work/r713`, `neue-pages/src/ai/run.rs`), proposed by it and answered with four
    changes, all agreed: the run holds and saves the conversation and gives it whole at each change
    (`Told::Session`); `stop` gives it back as the stop left it, at once; `Told::Over` ends a run that was not stopped;
    `Begin` takes the settings of that moment. The queue is taken between steps and never after a stop.
  - Done: **Anthropic's wire** (`neue-core/src/ai/wire/anthropic*.rs`, `jackson.rs`; `neue-ai/src/anthropic.rs`), with the
    advisor's. Lanes `anthropic-request` (479 cases) and `anthropic-stream` (1,431). `:core`'s tests compile Neue's own
    `AnthropicBackend.kt` and `AnthropicAdvisor.kt` as they stand (a task in `app/core/build.gradle.kts`), with the official
    library as a test's dependency; the library's own request and reading are what is recorded, its client replaced by one
    that reads and writes memory (`MadeUpAnthropic.kt`). So nothing here needs Google's Maven or a network.
    - Left out: the library's blocks for MCP servers and compaction, which nothing asks for; what the library says of itself
      in its headers. A list of models stops after 50 pages. A list that is the word `null` says our own words.
    - A plain-http address of one's own is refused beyond this network, where Kotlin asks it with the key.
  - Done: **the command-line apps** (`neue-ai/src/program.rs`, `programs.rs`, `cli.rs`), against a stand-in of our own
    (`stand-in/main.rs`, a program that is in nothing that ships). A program heads a group of its own (Linux, macOS) or is in
    a job (Windows); what it began ends with it, when it is stopped, and when the app is killed. Two dependencies: `rustix`
    (already in the lock) and, on Windows, `win32job`. Clippy is clean for Windows (`x86_64-pc-windows-gnu`).
    - Unlike Kotlin: what a program leaves behind is ended when it ends by itself; the login shell is given five seconds,
      where Kotlin reads until it is done; the queue is looked at every 300 ms while Claude Code works, as in Kotlin.
  - **A conversation runs** from `916653fcf` on: the first commit on which a message is sent, queued and stopped against a made-up
    provider, so R6.7c starts there. `neue-ai/src/talk.rs` (`Talker::begin(Begin) -> Talk`, then `next`, `stop`, `reads_queue`),
    `talks.rs` (the conversations kept under `ai/sessions`), `traces.rs` (every run traced, never a word of it).
    - Handed in: the model (`Box<dyn ModelBackend + Send>`) and the `Stop` it was made with, the tools' specs and the
      `ToolRunner` that runs them, a `Desk` for what stands beside a summary, and the `Inbox`. A tool that waits (for the
      person, for a page) should wait on that same `Stop` (`Stop::also`, `Stop::wait`), though a stop never waits for it.
    - Its `Told` is `neue-pages/src/ai/run.rs`'s without the asks, which are the tools' and R6.7c's to add. An empty
      `Status` says the last one is over. A failure is told once, in `Over`.
    - `Talk::change` changes the conversation under way, which nobody else may: the run writes its own over any other. Whoever
      holds the queue keeps a batch it gave until an `Appended` turn with queued words comes.
    - `Work::Correction` answers a fact-check's correction: at the duel table it is offered the tools that look and talk alone,
      and any other is refused though it be called (a safety rule, the red team's R11). `Work::Fresh` sums a conversation up
      for a new one.
  - Done: **the helpers** (`neue-ai/src/helper.rs`): the check of an answer (`check`, `due`, `kept`; the logic is
    `neue-core/src/ai/check/fact_check.rs`, lane `fact-check`), `delegate` and `consult` as they run where no crew does.
    What a helper was not offered is refused before the tools hear of it.
  - Done: a picture shown in a conversation (`Talks::put_picture`).
  - Done: Android's half of the keys: `Keys.java` (AES-GCM under a key of the Android Keystore, the file laid out as Kotlin
    lays it out) and its door, `platform::keystore`. Tried on a desk against a stand-in Keystore; **not yet built or run on
    Android**. Where `neue-store`'s `secrets.rs` comes in, `Seal` is those two calls. When the Keystore has lost its key the
    file can never be opened, and the store refuses to write over it: somebody has to say so to the person and offer to
    start anew.
  - **Three safety rules this slice does not hold yet, R6.7d's**: what a crew's profile lets its root reach (its tools and the
    provider's own web: `profile.offersOutward`, `profile.serverWeb`); the mark on a root whose provider read the web itself
    (`crews.reviews.taint`); and that a fresh start takes over what the old conversation had read from outside
    (`crews.reviews.carry`). `tell_claude` is offered to nobody until the operator's line is built.
  - **Rust is apart from Kotlin on purpose**, each until Kotlin's mend comes from `hunt/ai`: an error in the middle of an
    answer says what it is, and an answer another model took over is read by the table on Anthropic's page
    (`AnthropicStream::as_kotlin` is what the lane asks for; take it out then); an answer ends at `[DONE]`; a call with no id
    is given one no other day's is. **For that merge**: give the `[DONE]` line to the stream first and end on its `done()`.
  - Not transcribed: `AiEndToEndTest`'s tests that need the tools (R6.7c) and `ProviderMixTest` (crews, R6.7d).
  - **Checked**: wrong ports, all caught: 40 in `anthropic-request`, 71 in `anthropic-stream`, 32 in `fact-check`, 5 in
    `ai-strength`. Random inputs 0 to 399 of each kind on the first three: 3,592 cases, 0 differing. Another maths library:
    7 lanes, 0 differing. The mistakes tool over the wire's and the check's files, 1,480 tried: 1,276 caught, and about
    twenty of the rest asked for cases, now there. In `neue-ai` and `live.rs` about 85 planted by hand, and 22 more by
    critic A, who passed the slice at `9da225331`: each that can be told is caught.
  - **Android**: clippy was run here with the NDK on the crates `neue-net` and `neue-ai` on 23 December, before the lead's
    word on the SDK's licence; nothing of Android's has been used since. `neue-android` with `Keys.java` waits for CI.
- **Next**: R6.7d (`docs/harness/briefs/r67d.md`), on this branch, over `rust-work/r67b-apps`' `neue-ai/src/crews/`.
  - The command-line apps and the MCP server are the session's on `rust-work/r67b-apps`, which kept one of the two versions:
    take its files for `program.rs`, `programs.rs` and `cli.rs` when it is merged.
  - Found in Kotlin, in Anthropic's wire (the second and third not followed, see above): with an advisor the request says `fallbacks`
    twice; an error in the middle of a stream ("Overloaded") reads as "Anthropic answered 200" and is not tried again;
    a `fallback` block, or any block the library has no name for, fails the whole answer at its end on the plain wire,
    though the plain request asks for fallbacks; and the network's failures name `api.anthropic.com` whatever the address.
  - Found in Kotlin: a redirect that names no query keeps the last address's, so what was asked of one host is sent to the
    next (`UrlGuard.get`, Ktor's `takeFrom`); a redirect to `?page=2` alone is read as a path. Both ported as they are.

## The record of R6.7a, for `docs/rust/R6.md`

A cloud worker ported what was left of Ai's harness that needs no page, no socket and no process. 16 lanes and 2,569 cases.

- **What it holds.** Which addresses the web may read; what runs used and cost; pictures, card names read off one, and
  videos; which model may advise which; saves in their order; the field and a deck in words; the Library's catalogue, search
  and sections; the app's MCP server; the command-line apps' starting words and their streams; Test scores, the duel puzzles
  with their referee and solver, and the decks with a plant.
- **The lanes**: `ai-puzzles` 548 cases, then `ai-eval-sets`, `ai-eval`, `ai-trust`, `ai-trials`, `ai-optimize`, `ai-library`,
  `ai-mcp`, `ai-cli`, `web-guard`, `ai-spend`, `ai-pictures`, `ai-video`, `ai-advisor`, `ai-writes` and `field-words`.
- **The Library** reads a window at a time: 50 MB in 152 ms in a release build here, the first hit at once.
- **How it was checked.** 548 wrong ports caught, 330 random inputs of each kind, and 4,237 small mistakes planted.
- **Found in Kotlin**: a kept field's name with too many days throws (`meta/FieldArchive.kt`, `key`); an answer's end with
  `is_error` or a cost that is a list or an object is lost (`cli/Cli.kt`, `ClaudeStream.line`); a decklist's row with a count
  past an Int throws (`eval/Eval.kt`, `decklist`); on a line longer than a window the Library may take a word's middle for
  its start, and misses words that stand in separate pieces (`library/LibrarySearch.kt`, `walkOne`).

# R6.7d, crews, schedules and Heavy Swarm, running (`docs/harness/briefs/r67d.md`)

- **In hand**, one commit a piece in the brief's order. Everything is in `rust/crates/neue-ai/src/crews/`.
- Done: **a crew's agents.** `hosted.rs` hosts one engine (a thread a task, one clock thread that sleeps until something is
  due, nothing while nothing runs). `running.rs` and `asked.rs` are `Crews`; what they ask of the app is the trait
  `running::App`. `agent.rs` is one agent's run, `tools.rs` the crew's tools, `seat.rs` an Ai vs Ai seat, `tray.rs` the
  Questions tray, `outside.rs` what each task read from outside, `keeper.rs` the one thread every file is written on.
  Tests: `hosted.rs`, `crews.rs` (`CrewsTest` by name, and the app cut off after every line of a log), `crew_seat.rs`.
  - A plan's command-line app gets a tool server of its own (`mcp_desk::own`) that answers through the same `Answers`.
  - `AgentLoop::together`'s calls are handed over as one (`ToolRunner::run_together`), and an agent's reads run at once.
  - Written against `neue-pages/src/tools/crews.rs` of `rust-work/r67c`: its seam `Crews` is answered by `Crews` here once
    both are on the line (`profile_of`, `before_root_tool`, `claims_of`, `ask`, `reviews().outside()`).
- Done: **a crew's root, its budget and its cues.** `Talker::with_crews(crews)` makes a conversation's own run a crew's root:
  offered what its profile lets it reach, its model calls the crew's budget's, tainted by a provider's own web, and once
  it has answered cued on or its crew's run over (`crews/carry_on.rs`). Whoever stops a conversation also calls
  `Crews::stop`; the host asks `Crews::before_root_tool` before each of its tools. `carry_on::opening` is what `startCrew` says.
- Done: **the reviews and the schedules.** `reviews.rs` records each write with its undo (`snapshot` before, `wrote` after),
  `schedule_runs.rs` runs what is due and is the tool that makes one. The clock ticks only while a schedule of this desk's
  may run, so call `Crews::start_schedules` at launch and whenever the list changes. Tests: `crew_reviews.rs`,
  `crew_schedules.rs`. `remote::standing::Standing` still makes `Reviews` and `Schedules` of its own: they are to be the crews'.
- Done: **Sleep.** `neue-ai/src/sleep/`: the light sleep and the person's Keep (`mod.rs`), Ai's part (`sweep.rs`), a Deep
  one's answer probes (`deep.rs`) and Anthropic's Message Batches over HTTP (`batches.rs`); `memory_room.rs` beside it. What
  Sleep asks of a deck's brain is the trait `sleep::Home`: `brain` and `measure` are `neue-pages/src/tools/`'s `brain.rs` and
  `measure.rs` of `rust-work/r67c`, `save` its playbook writer, `batches` is `batches::of` with the key kept. Tests:
  `sleep.rs` (Kotlin's three files by name), `memory_room.rs`. A plan's app whose tool server does not open is refused in
  words for the answer probes, where Kotlin asks it with the panel's own server.
- Done: **Heavy Swarm.** `neue-ai/src/swarm/`: `unit.rs` (a unit's draft, its overlay), `study.rs` (a unit run as a crew, and
  those started by hand), `keeper.rs`, `judge.rs`, `land.rs` (the gates, the advisor, a Keep proved or taken back),
  `review.rs` and `feed.rs` (the person's and the phone's), `campaigns.rs` and `tick.rs` (the loops), `scheduler.rs`,
  `measures.rs`, `files.rs` (`swarm/desk.lock` by `neue_profile::lock`, which the Kotlin app's hold is seen by). What it asks of
  the app is the trait `swarm::Home`: `check` is `rust-work/r67c`'s `playbook_check` run as the app, `with_book` is
  `BookLocks`, `series` the playbook's paired series. The host answers a unit's `playbook_write` and `playbook_check` through
  `Swarms::unit_of(crew)` (`overlay`, `drafted`, `ran`, `saw`) and refuses its other writes (`DRAFTED`, `ORPHAN`).
  - Call `Swarms::restore` at launch, `switched_off` when either switch goes off, `close` as the app ends.
  - Three-way drafting and the weekly exam are switched off in Kotlin's release, and are not ported beyond `neue-core`.
  - Tests: `swarm.rs` (`SwarmOnPathTest`, `SwarmOffTest`, `ProviderMixTest` by name, whole campaigns, cut off at every line).
- As in Kotlin: a log cut off in the middle of a line gets its next entry on that half line, and loses it.
- Done: **the phone's side.** `remote/on_desk.rs` answers `remote::standing::Runs` (crews, questions, Heavy Swarm), and
  `Standing::over(crews)` makes the desk's reviews and schedules the crews' own. `neue-app/src/remote.rs` still hands over
  `NoneRuns`: it takes `OnDesk::new(crews, swarms, window)` once the window makes the crews; `Begins` is what the window does.
- **Small mistakes** over Sleep and Heavy Swarm: 94 planted, 21 got through; most have a test now. What is left is the same
  answer another way (a unit's own check of a settled draft beside its campaign's, a claim the board lets go of by itself, a
  writer named twice), or needs what no test has: a unit past its 75 minutes, a machine that loses power after a line.
- Left of this slice: `CrewTrialRunTest` (its asking is the Test scores', R6.7e), `StudyCrewProofTest` and
  `WorkerPinnedTest`, whose hosts are `rust-work/r67c`'s; whole crews played by both languages with equal logs, which needs
  `:neue`'s tests and so an Android SDK; mistakes planted over `crews/`; what `r78c-wiring.md` (critic A) asks beyond Kotlin.
- **R6.7b's own hash** is `4472d03b1`: `f97ea20fb` with the lead's `f0505c472` merged and Anthropic's lanes asked five more
  ways another model takes over (six wrong ports had got through). It is in this branch's history, and R6.7d stands on it.
- **An undo of a guide's write** reads the book again once it holds it (`Follows::with_book`, `BookLocks` in Kotlin): the
  window gives that lock, and Heavy Swarm's `Home::with_book` must be the same one.
- **What R7.8c's screens asked** (`improve/a-critic`, `r78c-wiring.md`), done beyond Kotlin: `Crews::start_swarm(form, window)`
  resolves the routes again as Start is pressed and answers in words when nothing began (`Crews::routed`, `routes_moved` for the
  dialog); a campaign's empty order is refused; `Swarms::decided(most)` gives every held decision whatever its age and how many
  there are in all; `Swarms::shown_feed()` is none until the first is read; a crew opened again is shown as its log left it at
  once. `tests/person_law.rs` names who may call Start, Keep, Undo, an answer and a schedule's yes: **a screen that calls one
  joins its list**.
- **Forgetting everything** while an agent was just beginning could leave its transcript behind, about one run in eight here
  (Kotlin reads the run's number at the same late moment): what a forgotten crew writes goes as its task ends.
- **Small mistakes over `crews/`**: 126 planted, 78 got through the first tests; `crew_rest.rs`, `crew_tools.rs` and
  `crew_outside.rs` hold them now. Eleven are left, each because nothing outside shows it: what is let go of twice over (a
  forgotten crew's lines, a full transcript, a second `reopen`), the clock of a crew that was replaced, a wait nobody hears
  any more, which words refuse a task that cannot be taken up, and a blank report, which an agent cannot end with.

## A disk that fails (critic A's five musts on R6.7d, one root)

Kotlin's `AiFiles.known` throws on a file that is there and does not read, and `write` on one whose last read failed; the work
stops there. Here the same is an error every caller must answer. `AiFiles` refuses the write itself, as Kotlin's does: the last
guard. The first is `remote::kept`, asked before anything stands on a file. Held by `tests/crew_disk.rs`, and by the last tests
of `swarm.rs` and `sleep.rs`. Every place in `crews/`, `sleep/` and `swarm/` that let one go, and whether Kotlin stops there:

| Where | Kotlin | Here now |
| --- | --- | --- |
| `outside.rs`: taint, inherit, carry, arrived, begun here | stops | an error; what was not written is kept in memory, read with the record and written with the next |
| An agent offered the provider's web, a note, a conversation's own provider web | stops | does not begin; not sent; the answer ends, said |
| `reviews.rs`: snapshot, wrote, launder, keep, undo, settle | stops | an error: the tool must not run, nothing is decided |
| `reviews.rs`: settle, as a crew begins | the crew does not begin | it begins, what waited still waits, said in the log |
| `schedules.rs`: tick | runs, then writes, before any model | written first; nothing runs that was not |
| `schedules.rs`: add, delete, pause, forget, a yes | writes over nothing: refused by `write` | an error |
| A crew's log that does not read | opens with no profile: no budget, the person's own tiers | starts nothing, its root only looks, until it reads |
| A crew's log line not written | noted | noted |
| An agent's transcript before its calls | stops | its task fails, no call runs |
| Swarm: `journalNow`, `saveDraft`, `append`, `save` | stops | an error: no Keep without its intent, a failed step backs off |
| Swarm: Pause, Go on, a class, an order, a mark | throws, unseen by the person | they are told it is as before |
| Swarm: Stop | throws before it stops anything | stops everything, and says it was not written |
| Swarm: a playbook, journal, log, campaign or gate ledger that does not read | read as none | an error, or the draft waits: never none |
| Swarm: a unit's draft not written | throws | the write is refused to the unit; what it read from outside stays on it |
| Swarm: ratings | read as none, then refused by `write` | worked out again, the kept ones not written over |
| Swarm: the desk's id | a new one | an error: its campaigns wait |
| Swarm: a campaign restored from a backup whose log does not read | taken as one with no log | an error: it must not run |
| Swarm: what a model cost | stops a unit, not the advisor | the same |
| Sleep: marks, archive, the guide's opening | read as none, then refused by `write` | an error before anything is decided |
| Shown only: the feed, the journal as listed, history, what each route came to last time | read as none | the same |

- `Sleep::resume` takes the deck's claim: one hand finishes a batch.
- `Follows`, `Files`, `Runs` and `desk::Swarm` changed with it: `Swarm::go` answers; `Reviews::snapshot`, `settle`, `launder` and
  `Outside`'s writers answer. **R6.7c's host must not run a tool whose snapshot failed, nor give an answer whose taint did.**


# R6.7d’s second half: the crews, schedules, Sleep and Heavy Swarm behind the page

- **Where.** `neue-pages/src/ai/crews/`: the traits a page asks (`Engine`, `Sleeps`, `Campaigns`), what runs asks of the
  window (`wishes.rs`), each tick (`hears.rs`), the panel's rows (`block.rs`). `ai/joined.rs` joins the panel's conversation to
  the tools. `ai/crew/{listed,schedules,route,start}.rs`, `pages/settings/{running,swarm}.rs`, `ai/swarm/`. In `neue-app`:
  `crews.rs` (the window's side and `Engine`), `brains.rs` (Sleep and Heavy Swarm), `crew_tools.rs` (the tools that wait),
  `model.rs` (a connection's model; a command-line app gets a server of the run's own).
- **How it holds.** The page knows no engine: it is tested over a made-up one (`tests/common/crews.rs`). What is decided is the
  person's press: `neue-ai/tests/person_law.rs` holds who may call the engine, `neue-pages/tests/crews_law.rs` who may ask
  it from the page. Files are read off the window's thread, and again when `Beat` says that something is another.
- **Whole-app tests**, over a model of the test's own on this machine (`neue-app/src/crews_tests.rs`): an agent started and its
  report joined, a swarm under its profile with its writes kept and taken back, a schedule's Yes and No, Stop while an agent's
  model has not answered, a campaign begun, paused, gone on with and stopped, and a planted key in nothing that is left.
- **Unlike Kotlin, on purpose.** A write in the review is shown whole with its actions under it, not cut at four lines. A
  question asked while the conversation is empty stands in place of the greeting: in Kotlin the greeting hides it, so a
  schedule confirmed from Settings in a new conversation waits for ever. A connection's models are asked for as an editor
  opens, never at an address the setup would refuse a key.
- **Presses go one after the other** in a lane of their own (`crews::does`, `crews::swarms`), so Pause and then Go on come
  out as they were pressed.
- **Studies as swarms** is a switch now (`rows/assistant.rs`). `ai/crews/learns.rs` is what a study or an exam asks, and
  `neue-app/src/learning.rs` holds a deck to one study, exam or sleep at a time and runs a study as its crew's task. Nothing
  asks it yet: once the studies (`neue-pages/src/study`, R6.7e) are on the base, `mod.rs`, `exams.rs` and `step.rs` there join it
  (`studies` round the loop, `sits` round the exam, `Works.agent` into the caller beside `study`, each round's use into `spent`).
- **Where it stands, 24 December**: joined to the lead's branch as far as `61349e505`; the rest, to `461a54242`, waits to be
  read. After its last merge of the lead's branch clippy and `neue-lanes`' laws were run, and not the pages' whole suite again.
- **Not here yet**, and said where a person would look: "Start when you log in" (the operator's session has the keeper in hand;
  `login_start` in `brains.rs` is its place); an agent that runs Ai's own code (R7.6b); a paired series for Heavy Swarm's
  gates (`Home::series` in `brains.rs`, once the match page's series are on the base, with a test that the deals a gate named
  are the ones played); `engine_busy` once the Mapper is on the base.
- **Claude at the desk and the crews** (`desk_crew`, over `rust-work/r68a` at `8eab99288`, merged in here): `CrewRuns` in
  `neue-operator/src/desk.rs`, answered by `neue-app/src/desk_crews.rs` over the same crews as the page's. What it begins says
  that Claude began it, its brief is Claude's words, and a draft it decides is journalled as the operator's. `start` reads the
  form in the window and begins on the server's own thread: beginning waits for the window. `neue-operator/tests/law.rs` holds
  that nothing but `operate/crew.rs` works the crews.
- **Two mends in Kotlin** with their tests, read by critic A by hash: kept private.
- **One study or exam at a time** also of the same course, and a study says who ended it: by its own stop it is `Stopped`, and
  otherwise `Failed` in the words its course is put on hold with (improve/a's three).
- **Red, and another's**: `tools_pins` for `AiMapper.kt`, changed on the lead's base after the Mapper's tools were ported.
- **improve/a's four planted mistakes**: three are caught now (what learns about a deck, and an Undo behind a slow Keep in the
  same lane). The fourth, `goes_on` in `hears.rs` not looking at what waits in the lane, changes nothing: what goes on there
  stops every later one of the lane by itself.
- **The lead's base `a991ff016` is not merged here**: it clashes widely with what `rust-work/r68a` holds of other branches.
- **"Not in this version yet"** (on the base `5c349adf5`): what is left of the list in `neue-pages/tests/not_here_yet.rs` is
  another session's. Where a window was given nothing at all it says so in other words (`shell::app::no_model`). Settings'
  *Drawing* and *Memory at rest* are gone. `tests/every_action.rs` holds that no key but Ai's voice is said to be for later.
- **A gap found by it**: the key of Editor Suggestions (`GUIDE_EDITOR`) did nothing; it turns the mode on and off now.
- **Voice at the table reached nobody**: both shells give a table its network before the pages their sound, and the first makes
  `Duels`, whose ear was taken only then. `Duels::finds_the_voice` looks for it whenever the table is used.
- **What the shells hand the pages** is a list with a reason, held both ways, in `neue-pages/tests/seams.rs`: a new way in that
  neither shell gives fails there. Read from it: a series with the brain and without said nowhere how far it was (Test scores
  says it now), and one trainer was given twice. No other way in is given by tests alone and wanted by the app.
- **Kotlin's own**: nothing calls `BrainPairsRunner.stop()`, so a series the person stops says that it "ended", there and here.
- **The real window walked** (`tools/rewrite/window-walk.py`, its README says how): nineteen steps on Linux. It found B780 to
  B783, all mended: an input method (`neue-host/src/compose.rs`, drawn by `Kit::making`), a field's words and caret for a screen
  reader (`neue-host/src/reader.rs`), a field with no name, and zen's corner left behind for a reader.
- **Not run by anybody yet**: `window-walk.ps1` (no Windows here) and `window-walk.yml`, which waits in `tools/rewrite/` for the
  lead. No Mac walk.
- **Android's composing region today**: `GameTextInput` hands the whole text, half-made words in it, and the field takes all of it as
  Kotlin's does, so a search runs on half a word there. Only the builder's search and the companion underline it.
- **Ten minutes at the window** (`tools/rewrite/ten-minutes.py`): 360 presses over 14,000 cards with pictures and 300 decks, drawn on
  the processor, four cores of a cloud machine, a release build *without* link-time optimisation (the shipping one needs more memory
  than there is here). Milliseconds from the press until its frame is handed over, the middle and the one 19 in 20 are under; one run
  each, so take a tenth either way.

  | | 1920 by 1080, before | after | 3840 by 2160, before | after |
  | --- | --- | --- | --- | --- |
  | Builder | 16 / 50 | 13 / 49 | 39 / 149 | 28 / 136 |
  | Decks | 27 / 36 | 14 / 22 | 45 / 53 | 21 / 38 |
  | Duel | 12 / 17 | 9 / 15 | 29 / 50 | 17 / 41 |
  | Settings | 7 / 18 | 4 / 7 | 21 / 31 | 8 / 16 |
  | All | 15 / 37 | 12 / 34 | 35 / 107 | 21 / 91 |
  | The worst | 76 | 61 | 188 | 180 |

  Mended: B784, B785, B786. **Still slow**, by where the time goes:
  - *Whatever makes the deck's cards another size* (K, Shift K, F11, a card added) or another ground (Ctrl Shift I, paper and ink), and the first look at the Builder after
    a long while elsewhere): 40 to 55 ms, 115 to 165 at 4K, nearly all of it the foil of every card shaded anew, on one core.
    Shared over the cores now (below); what is left is mostly Skia's, drawing each card on one core.
  - *Opening Decks*, 40 ms, before anything is drawn: the tags of three hundred decks the first time, and a guide's file looked for
    beside each, every time. The guides' could be kept until one is written.
  - *Filters opened* (F), *a card let go of* and *a letter in the search*, 15 to 35 ms before drawing: the page laid out and its words shaped.
  - *The wheel over the pool*, up to 100 ms at 4K when a row of new pictures comes in: opened and shaded in that frame.
  - Not in the numbers: how long a press waits for the window, and what a screen reader is told after each frame (one was on).
- **The foil shaded by several cores** (`neue-foil/src/helpers.rs`): a card's foil is cut in strips of rows, whoever asked takes them
  like the rest and waits only for strips the others took. The helpers sleep on a channel, with no clock; with whoever asks they are one
  fewer than the cores, eight at most, two on Android. Under 8,000 pixels it is done alone. Three at it do a card in half the time. A card's empty middle
  is passed over by runs, which is a fifth less for one alone. To the byte the same, in every kind at three densities.
  With Skia's `graphics::init` put in for the measuring (it is r76b's, not here), one run each, before and after this alone:
  1920 by 1080, Builder 12 / 48 and 12 / 42, the worst 58 and 52; 3840 by 2160, Builder 26 / 112 and 24 / 107, the Duel's
  19 in 20 41 and 29, all pages' 79 and 66, the worst 164 and 132. Only four cores were there to try, so eight is a guess.
- **Guides' files on Decks**: the folder is listed once and only the books there are opened, not one looked for beside every deck.
  Decks from Shootout: 40 to 22 ms, 48 to 30 at 4K.
- **Filters the first time**: the monster types of fourteen thousand cards were sorted to list some twenty-five; each is asked about
  once now, 22 ms before drawing where it was 27 to 38. **A letter in the search** has nothing to mend: 6 ms before drawing, 25 to
  draw, and only the cards that were not in the list before are shaded.
- **Long use** (`tools/rewrite/long-use.py`, the real window on Linux, drawn on the processor, 14,000 cards with pictures): 36 things done two
  hundred times each, a whole book fifty. Every page and most dialogs, the panes, the looks, zen, another deck of three hundred, searches never
  made before, window sizes, a duel begun and given up; and with a year's made-up data (`--data`) the World's programs, a replay, a
  presentation, Ai's conversations and Chessy's room. **Nothing goes on growing**: 85 to 115 MB at the start, at most 60 more after ten rounds,
  and the second half of the rounds adds nothing to speak of. Threads and open files stay as they were (15 to 19, and 17).
  - The most held is after searches: some 300 MB, reached after ninety of them, where the cache of pictures is full (`faces::KEPT`, 400,
    as Kotlin's). It is bounded by a test already; the heights of Decks' rows are now too.
  - *Not to be fooled by*: what Linux calls private counts the program's own file too when no other copy of it runs, 55 MB that
    come and go. The script counts only what was asked for.
  - Found by it: B788, the search's words that went to Ai's box.
  - Not done: Windows and a Mac, where memory is given back otherwise; a graphics chip's own memory; hours of doing nothing and
    crews (`r710a-sync`'s); webs, an event and slides with cards on them, which the made-up folder does not have.
- **Five bugs mended in both apps** (B127, B128, B140, B142, B681; Kotlin's commits apart). What to know:
  - `ShootoutLog::joined` makes two logs one, against what both started from. In a sync a hand missing on one side was erased there; when a
    session writes, the file may only be an older one, so a hand missing from it is kept. The worst of it: a hand erased on another device
    while a session goes on here comes back.
  - The page, its threads and card against card go by `Shootouts::read_deck()`, never by `deck_id`, which is what the person chose.
  - `duel/logged.txt` stays on its device, as `current.json` does.
  - `Host::tick` turns `builder.today`; Prep reads its own clock with `App::zone`. The days the field's lists are kept under are
    UTC's still: they are keys in files already written.
  - Each new test was seen to fail with its mend taken out, in both.
- **Seven more mended in Kotlin** (B625, B626, B630, B633, B634, B646, B647); Rust had six of them right, and B633 is mended in both.
  - `DiagnosticLog.fault` is what goes in the log of an error, `Background.words` what goes on the person's screen.
- **Seven more mended in both** (B129, B130, B131, B174, B181, B36, B924), B37 settled as no fault, B789 open. What to know:
  - `TurnSearch.bare` / `Settings::bare` is a review's alone: with it on for a player, its ways change, and so does the player.
  - `Cholesky::of` reads the lower triangle only, and so does the last jitter (`largest_row`).
  - B924 was why `SeminarFixtureTest` in Kotlin could fail when other test classes ran before it. Its scene saves the new deck now.
  - Shootout's own window tests take some seven minutes together; name the one you want.
- **Nine more mended in both** (B121, B123, B124, B132, B137, B139, B148, B149, B150); B176 is a slice of its own. What to know:
  - `GuideMerge` puts the newer side first, whichever device it runs on; what follows it may no longer ask which is `mine`.
  - The log's list begins at its end by its own first state (`LazyListState`); in Rust `Kept::duel` says whose lines were laid out.
  - Pages are held to the studio by `webs_shots` (four and a half minutes); a change to a page here wants `page_shots.py` first.
- **Four more mended in both** (B166, B167, B718, B732); B171 was B535's already. What to know:
  - A review that comes over another leaves it under itself (`AiState.reviewsUnder`, `AiState::under`); whoever answers one goes
    through `nextReview`, and whoever deletes a deck through `dropReviewsOf` (`review::deck_gone`).
  - In Rust the review waiting (`Talk::review`) and the one on screen are apart: what ends one looks at both.
  - `tools/guide/walk.js` waits two frames after a jump: a page changes its bars on the frame after a scroll.
- **The duel's 120 pictures and Shootout's 44 drawn again from Kotlin at 501890a52**: nothing a person sees has moved on either page.
  Six of the duel's had old words recorded under a dialog or out of sight (host-phone, join-phone, asked-phone, guest-phone,
  at-table-phone, lessons) and are committed again. What differs from one drawing to the next, and is no change: Ai's face, the "Wait" of
  a ping, which goes by the clock, the caret, and cards still gliding by a pixel. `menu.png` is the studio's `menu-mouse0.png`, taken
  while the menu is open; `--check` always finds it otherwise.
- **The words of the first dialogs, on a full disk and with no network** (B1010 to B1013). What to know:
  - A system's error is said through `neue_profile::system_words`, and `Refusal::is_full` tells a full disk; `{why:?}` is for a log alone.
  - GitHub's silence is said through `neue_net::releases::said`.
  - To see it again: a test's folders on a small `tmpfs` (`unshare -rm`, `TMPDIR`), filled by the test; `unshare -rn` for no network, with
    the loopback brought up for Gradle and `--offline`.
  - Not run so: a restore (reviewer A's), a phone, Windows and a Mac, whose systems say these things in words of their own.
- **The keys file held by another program on Windows** (B1012). The old keys stay whole, both apps say "The keys file could not be
  written.", and the step is tried again for some 120 ms first, in Rust too (`write_private`). What to know:
  - Windows's rules can be run here under Wine: `cargo test --no-run --target x86_64-pc-windows-gnu`, then the test program itself with
    `env -i` and a `WINEPREFIX` of its own (under cargo's variables Wine aborts).
  - A Windows Java runs a test of `:neue` the same way through JUnit's `JUnitCore`, with `security.provider.1=SunMSCAPI`: Java's own
    seed asks Wine for something it has not. No workflow runs `:neue`'s tests on Windows, so `SecretFileHeldTest`'s part of it is
    passed over elsewhere.
- **One way for a file to take another's place in Kotlin** (B1082, B1083), and Rust's tries again (B1084). What to know:
  - A file is written with `File.writeWhole` (`core/files/WholeFiles.kt`), or put in place by `WholeFiles.place`; `WholeFilesLawTest`
    names, with its count, each file that may move one otherwise. `RefusedStoresTest` calls each store's own writer with the step
    refused: a new store of files gets a line there.
  - The half-written one is always `.<name>.tmp` beside the file. It is on the disk before it takes the place, so a write takes some
    milliseconds longer: a test that looks right after a stop has to wait for the work's own end (`Labs.atRest`).
  - Java's `renameTo` answers false over a file that is there on Windows, and Wine 9 does the same; a rename in capitals alone is the
    one thing Wine says it did and did not.
- **The seven dialogs a new person meets first are read through** (B1010 to B1016). B1014 (forty issues before the pool has come) is
  improve-a's.
- **What waiting for the disk costs** (`fd.sync`, B1082). Here a file of 2 kB takes 0.23 ms in place of 0.11, one of 200 kB 0.47 in
  place of 0.39: that is this machine's disk, which answers before anything is on it. On a phone's flash it has not been measured.
  What writes often is off the window's thread: the duel at each move, Shootout's hands, the World's files, sync, the companion's
  match, crews, takes and the Mapper. Prep and the settings are the database's and are not touched by it. On the window's thread are
  single writes that follow a press: a mark or an edit in the reader, a proposal answered, a variant of the lab, the site's
  repository, a guest who joins the Lounge, the World's desk as the app closes, and most of what Ai's tools keep. Where another
  program holds such a file on Windows, those wait for up to 120 ms.
  - A write that is refused now throws in Kotlin, `NotReplaced`, where `renameTo` answered false and nobody heard: whoever calls one asks
    what a refusal ends (B1085). `insist` tries for half a minute, for what took hours; in Rust it is `neue_profile::insist`, and
    `Refusal::Held` tells a file that is held from a full disk.
- **The pages' pictures drawn again from Kotlin at a541e168f**: setup, rules, format, siding, decks, prep, zen, frame, building,
  settings and effects show nothing new but Siding's Choose, whose names are as wide as their words (Rust has it so). Prep's and Decks' differ by the day
  they were drawn on. Foil, takes, mapper and reader, drawn at 4e72ac436 and later, show nothing new either (the notes "Saved", dates and the
  made-up camera apart). Still to be drawn: ai, present, ways, world, and the phone's and tablet's of settings, once r72a's B1052 to B1054 are in.
- **What the Kotlin app was cut off in the saving of** (B1082's old harm): the first start over its folder copies each `.x.tmp` with no
  `x` beside it to `recovered/cut-off/` (`neue-store`'s `adopt::recover`, called by `start::keep` once the kept copy is whole). Nothing is
  deleted or put in place, and both notes of that start say how many and where.
  - It does not heed a window that closes: a file or two are soon done, and a folder left half-way would not be "as it was".
  - `recovered/cut-off` is left out of the kept copy (`LEFT`), so a start cut off after it does not keep the data a second time.
- **What costs an hour or money outlives a held file** (B1085, critic A's second reading): a rendered video takes a free name "(2)" and
  the note says so, in both apps; a book saved inside a lab's run, and the judge's reading and its spend, are tried again.
- **The camera's last picture** (after B1071): the second of two that came together at a take's end was put 33 ms past it. No frame of a video
  asks for one there, in either app, so nothing is wrong in what a person sees; Rust's file lets it go (`Writer::close_at`), and Kotlin's
  keeps it.
- **A guide saved while a note of Ai's is judged is not lost** (B1155, so no row): a note's judging never writes the book. `reader_guide`,
  the lab and Heavy Swarm read the book again under its lock and write only over what they read. A note's own file is written only while it
  still says what the note was made from, and is worked out again else (`AiFiles.writeOver`, B429; `NotesAtOnceTest` tries it 200 times). In
  Rust a note is judged and written in one go on the window's thread.
- **What Rust lacked beside it**: sync, on its own thread, looked at a guide, wrote the new one to the disk and only then put it in place, with
  no lock: a save of the person's in between was gone with no word. Sync now holds the book's lock for the guide and the two files beside it
  (`Items.books`), as do a chapter marked reviewed, marks and notes, review decisions and suggestions. `DataRoot::write_if` asks once more
  when the new file is whole beside the old, and sync uses it for every kind of file.
- **Tests a slow machine outran** (b11e13166, c61507a5f, 26e21188a, 8bffec14c): found with 8 copies of each test program at once beside
  4 busy loops on 4 cores. Each waits for the very thing it looks at now. Red only at 24 copies, and left: `a_body_made_to_be_slow_is_not`,
  `a_model_that_hangs_after_its_tool_is_stalled`, `a_silent_caller_gives_its_place_to_whoever_comes`, the browser's.
- **The calendar**: every crate but neue-pages and neue-sound under fifteen clocks, New Year to 2038, both clock changes, Kiritimati and
  Niue. No fault of the app's. libfaketime does not move the disk's dates for Rust (`statx`): a small library before it has to, or whatever
  compares a file's date with the clock is red for nothing. `whole_crews_run_as_kotlin_ran_them` is red from 2033 on, where moments begin
  with another digit than the test sorts out by.
- **The last pictures**: Settings, the duel, `ways` and `present` by touch drawn again from Kotlin at bc39cd54b (a finger's 48 dp line,
  B1052, B1053); Rust agrees whole. The Mapper's have not moved by a pixel. Ai's, World's and zen's are r713's.
- **A night on a Mac** (7fa265c2d, `rust-soak.yml`, `macos`): not proved. Its first half hour never got a machine. Open: whether GitHub's Mac
  lets `hands.py` press keys. Ask the lead before starting any workflow.
- **A night on Android and on a year's library** (28b60fcf7, 79fbea9d7): `neue-android/night.py` with `rust-android-day.yml`'s `night`, and
  `tools/soak/library.py` with `rust-soak.yml`'s `library: large`. Tried here for ten and twelve minutes. A year's library is held to
  the desk's bounds: its first nights of five hours asked for no more.
- **Every deck's first version** (B1225): `library::sweep_versions` goes through the shelf, one job at a time and only while it is idle.
  A job looks at decks for 8 ms at most, or until one had a version made. The deck that is open goes first: were it saved before the sweep
  came to it, the cards it was left with would have no version. Its files are not forced to the disk (`DataRoot::write_again`), since a
  short one reads as none and is made again; in the place of a file that is there one is forced. A close waits for the one deck under way.
- **The first half hours at GitHub** (26 December). No bound was moved.
  - Android: all it did was right. 14.3 wakes a minute in the dark were the script's: `dumpsys meminfo` has the app collect its garbage
    (logcat: "Explicit concurrent copying GC" in the second of each look). Nobody looks in the last minutes of the dark now, and the wakes
    are counted there. +29 MB while used was Chessy's takeover after the fifth answer, once: 158 MB before it, 183 at the next rest, 172 with the
    screen off. Her whole pictures go a minute after she does; of the native heap's 102 MB at the end 30 were free, kept by the allocator. The line begins after it, and fewer than four looks are not judged in a night cut short.
  - The year's library on Linux: passed, 199 MB to 152. Only the upload failed: the app's log folder was root's alone.
  - The Mac: its window was not in front, and what was is not known. `hands.py` now asks it forward in two more ways and says what stands there.
    The second half hour (51900554362) passed: 104 MB, 158 at most, 156 last; the app's own word 247 and `ps` 245 at the end.
- **The step of the Mac's night** (51910700994, +18 MB, a bound passed by 0.7). Not solved.
  - It comes as the third round opens, in both nights: at 10.1 minutes in the half hour's (+9.4), at 30.1 in the five hours' (+14.5). So it goes
    by the round and not by the clock, and nothing in the app was found that is done at the half hour.
  - What that round alone does first is to shut Ai's panel, for the first time since the start: the builder is laid out as wide as the window.
    Linux and Windows rise by 5 MB and 1 MB in the same round, over its minutes of use, and not at once.
  - The app's own count fell by 22 and 32 MB in the last minute of the rest before it, with no frame drawn.
  - A Mac's night now keeps every minute's `vmmap`, `footprint` and `vm_stat` (`memory.txt`), and its summary says of each step of 5 MB which
    kinds of memory moved.
- **The clock, through both apps** (B1305, B1306, B1307, B1329; seven smaller ones in B1330). What to know:
  - Whatever records reads `AwakeClock` at least every few seconds, paused or not. Thirty seconds without a look is sleep, so a test that moves
    its clock moves it a second at a time (`pass`), and `sleeps` is the lid.
  - A budget by the day asks `IsoDate.counts` (`prep_plan::counts`), never whether two days are the same.
  - Whatever waits until a moment of the wall clock asks too whether that moment is further off than it was ever put.

# 129, the morning report (from 30 December; `docs/harness/EARLY.md`)

**It is made, shown and read**: at every end of a run by itself, on one page of the desk and the phone, and by Claude at the desk. Critic A said yes to its form at
`86dfe2fd13`; what was built after that is below. On the question tray's tree (`bf28306bb3`) with 127's commits (`84eea15e81` to `05a05e90d4`) laid on it without its two of kept
answers. `neue-core/src/ai/report/night/`:

- `report`: what is kept, `ai/nights/<deck>/<id>.json`. One file an end, written once by the device whose night it was and never changed; the id is
  made of the moment, the device and the deck. `read` refuses one that is not where its own words put it.
- `taking`: made out of `Records`: the crews' logs and `wrote.json`, the campaigns' logs and journals, the deck's tray, the traces. No model is asked.
- `own`: what this device alone remembers, no sync, no backup: `ai/run/nights.json` (how far each record was told, what it wrote, what is owed) and
  `ai/run/nights-seen.json` (what the person was shown).
- `telling`: any number of reports as one page (kai sees one in the morning, however many ends the night had, on however many devices), its counts, its words,
  and what opens each line.
- `neue-ai/src/nights.rs` makes them, off the window's thread. `neue-pages/src/nights/` is the page and what Claude reads; `neue-runs/src/crews.rs` joins them (`About`).

**What was built after the form**
- **An end is seen, and nobody has to say it.** Every 15 seconds `Crews::at_rest` and the sizes of the campaigns' logs are asked; what rests that did not is an end: done, spent, paused,
  stopped or given up. As the app opens, what was cut off is due too (`taking::due`), after the crews were taken up again. A campaign that goes on is told once a morning (six o'clock here).
- **Each log is a run of its own**: an earlier file of a conversation is an earlier crew.
- **What ended before the first look is history** (`Own::since`), so the version that brings this tells nobody of last year.
- **Never twice, never lost**: how far it was told goes to the disk first, with the report in it (`owed`), and the next look puts that in its place. A `run/nights.json` that is there and does
  not read stops the making: nothing is written over, nothing is told twice, and the page says so. A look that failed is made again five minutes later.
- **How many files**: one an end and deck, 90 days, at most 1,000 on record; only the device that wrote one takes it away, and only while it is as it was written.
- **Goals** are 127's (`Records::aims` is gone: `goals`), each of their words through `one_line`. One that looks reached waits for the person.
- **The page** shows first all that was not seen, as one; what was read together stays together until the app closes. It holds to its reports by their files and to a press by its record, so one that comes
  meanwhile moves nothing under the person. What stands is read again after an Undo, a Keep and an answer. A night that brought nothing is one sentence, with its cost.
- **Undo** goes through the crew's own review (`block::undoes`) and stands only for a write of this device's that waits. A Keep of Heavy Swarm's is undone in its journal, which *See* opens.
- **Claude reads `desk_report`**: the page's sentences and things, names quoted, each with its file. It marks nothing as read.

**Decided**
- **Not in `ai/reports/`.** Fine Tuning's reports are there, and both apps take every `.json` under it for one: a night there would be held back from every sync as a
  file that does not read, and would stand in the Library as a deck's report. `ai/nights/` syncs as any file (the newer), is backed up, and goes with its deck.
- **A record is told by its number and not by the clock**, so what is written in the same moment as a report, or after the clock went back, is told once. Questions
  and traces have no number and go by the time.
- **Whose words**: the only words of others are names (an entry's or chapter's title, a part of the person's, a question), kept apart from the app's
  and shown quoted. What was written after reading outside has none. A crew's own account of itself, its tasks' reasons and a provider's error are not taken; the log
  they stand in is what the line opens.
- **"Proven"** is said of an entry whose run stands on it as it reads now, on this version of the deck, and of nothing else. A part Ai ticked is not left, and is not said to be done.
- **Not known is never nothing**: a record that does not read names the parts it hides, and there a count is "at least" or "not known".
- **What no record keeps**: a siding plan, groups, webs, settings that a crew changed leave nothing to undo (`ReviewTargets::NONE_YET`). They are counted out of the traces and
  said to be so, by the tool. They get lines of their own once asking before a siding plan is changed (kai's third answer) keeps one.
- **Undo** stands beside a line only where this device wrote that very file; the store then undoes by its own rule and shows its own words. From a phone it goes as the signed letter
  there is already.
- A crew that worked for several decks is told once, with its cost, under the empty deck; what it wrote is under each. A campaign's unit crews are told by the campaign alone.

**For whoever builds that Ai asks before it changes a siding plan** (kai's third answer): keep the plan as it was, whole, beside the plan as it is, with a number, the
deck, the opponent, the turn, the conversation and the moment. Today `set_siding_plan` keeps nothing, so nobody can undo it and the report can only say that it ran. With that record it is
a line like any other, with its Undo. The same holds for groups, webs and settings a crew changes.

**Critic A's first reading** (30 December: four musts, four shoulds; all are mended, and each is a test named for it)
- What a crew wrote and does not read is "not known" in every deck it may be of: those its scope names, one it was told for before, or all where neither says.
- A crew's write taken back after it was told has no new number: `Mark::told` keeps those that could still be, and the next report tells it. On a page `taking::now` says how
  a change, a Keep, a draft, a question and a proposal stand by this device's own records, so the page is right after Undo or Keep is pressed on it.
- What was taken back is taken out before anything is laid together, and a row keeps every record that had a part in it (`Row::also`).
- Ai's open proposals wait for the person, and so do an agent that asks and a budget to decide on; with none it says what it looked at: "No question, proposal, draft or change waits for you."
- A run's reason is held to the app's own when a file is read. An answer that comes by a sync later than it was given is told, once (`Reach::settled`). While nothing in the app
  keeps a goal the page says nothing of one. What no record keeps is said by what it is: "siding plans, 2 times".

**Not there yet, and where it goes**: whether Ai plays better (131), new and stopped rules (132), *you were wrong about* (no store keeps evidence against the person's word yet; the
tray's `against` is the nearest), what works differently now (133). Each is a new `part` of a line: a version that does not know one counts it and says so.

- **Kai's fourth answer**: a week without a tap is said in the digest and holds nobody to anything (`feedback::digest`; `held` is gone). `docs/AUTONOMY.md` (A14), `docs/phases/K.md` and
  `CLAUDE.md` still tell the old rule and are the lead's to change as this joins.

- **Critic A's reading of the build** (30 December: one must, two shoulds, one could; all are mended): the page shows *Reading* until what is newest is read, so *Read it* never opens the night
  before; the note comes once the report is laid out, and turns a page that is open to it; *See* leaves the page only once the conversation is on screen, else says why; "2 lines of play".

**Next**: critic A's look at that diff, then the kept answers in one last commit.

**Tried**: `neue-core --test nights` (36), `neue-ai --test nights` (7), `neue-pages --test nights` (11), over the real engine `neue-runs --lib a_swarm_that_ends`, all of neue-operator, the laws in
neue-lanes and neue-pages that read these files, clippy over the crates touched, 26 planted mistakes in what was built after the form: 22 noticed at first, the other 4 once tests were added. The pictures were looked at, desk and phone.
**Not run**: the whole of parity. `ai-words` differs by a deck's folders, `ai-catalogue` and `ai-tiers` by the tray's and the goals' tools, the operator's by `desk_report`: all are written with the last commit.
`docs/release/STORES.md` is made again there too.

# A course's video without captions (B1518), 31 December

## For kai: the first real try on your PC

- **Before it.** Listening needs a speech model, downloaded once. Standard, the one chosen from the start, is 148 MB; Fast is 78, Accurate 488.
  It is asked for at *Settings › Assistant › Voice & teaching › Seminar speech model*, and is the same one the microphone uses: if you have
  spoken to Ai in this app, it is there already. Without it the study goes on, and says at the course: "1 chapter video without captions wait for the
  voice model: download it in …". Once it is there, those chapters are watched next; a study that had ended by then is gone on with by its
  *Go on*.
- **What you see.** The study's own browser plays the video, without sound, at one and a half times its pace; the study says "Watching chapter 3:
  …". Then "Listening to chapter 3: …" and "Transcribing the video's sound on this computer…". There is no bar that says how far it is. After
  that the chapter's text holds what was said, each part with its moment in the video, and the pictures kept.
- **How long it takes.** An hour of video plays for 40 minutes, and that cannot be hurried. Writing it out then took, on the 4 slower cores of the
  machine this was tried on, 65 seconds for 14 minutes of video with Standard: about 5 minutes for the hour. With 8 cores it should be
  less; **that is reckoned, not measured**. Fast took 36 seconds for the same 14 minutes.
- **What is good to know.** The computer is busy while it writes out. Pause and Stop end it at once. Nothing of the sound leaves the computer, and no file
  of it is kept. Names of cards may come out as they sound, so the first notes made of a video are worth a look.
- **When it goes wrong.** The chapter's text and the course's page say so ("Part of chapter 3's video was not heard, so its notes may miss something. Its sound could not be read."),
  and the study goes on with the next. In 1.90.3 only the chapter's text says it.
- **Tried**: once whole on Linux, with a made-up film on a page of that machine. **Not tried**: Windows, a Mac, a real course.

## For whoever goes on with it

- `neue-takes/src/listen.rs` hands the recording to the `FFmpeg` beside the app and takes its sound in pieces; `neue-app/src/study.rs` (`Ears`) writes each out;
  `neue-pages/src/study/watch.rs` (`written_out`) says what became of it. The page decides what is in a recording, so the arguments let in what a
  browser records and nothing else: do not loosen them.
- The whole way by hand: `NEUE_FFMPEG`, `NEUE_WHISPER_MODEL` (the Fast model's file) and `NEUE_VIDEO` (a `WebM` of somebody speaking), then
  `cargo test -p neue-app --bin neue-preview a_recording -- --ignored --nocapture`.
- **Open**: `FFmpeg` ends without an error on a recording that is damaged or cut short, so what is missing is not said. The seconds that came of it, held
  against how far the video played over its pace, would tell.

# Courses that behave badly, 31 December

- **Done**, each with a test in a real Chromium or in the study's own: words counted in a writing without spaces (d50d2b4d0e); a login in a frame, a shadow root or another
  language (e9213f9ef4); a page that brings its next part as one scrolls (c8aae4f9b0); a film with no sound, or whose site keeps it back, played for its pictures
  (5ded06744b); one that does not say how long it is (090de14172); what was not heard told on the course's page (0a8bb8a4d8). Reviewer B has them.
- **Looked at and right as they were**: a page that drips, one that grows by itself, one that loads itself again, one that puts up an alert, redirects in a circle. A page that hangs
  or never stops working is given up after its tries and passed over.
- **What to know**: the scripts in `neue-net/src/browser/scripts/` were Kotlin's to the letter and are not any more: the login, the links, the pictures and the listening. A page is scrolled by the app's clock
  (`Browser::whole`), 20 seconds and 60,000 pixels at most: a page's own timers are slowed as its window is covered (reviewer B measured 57 seconds for 3), so no
  script that reads a page waits by them. The browser is told not to slow, and the page is in view to itself behind another tab (3011bc4a74, b589b29bec). The
  three arguments alone are on the week's line (B1583, 643a9fcb7f).
- **Not looked at**: a login that opens in a window of its own, a video inside another site's frame that has no sound, Windows, a Mac, any real course.
- A seminar that hears nothing (kai's yes, 15) and a match of Ai against Ai kept as it goes (LATER 51) were in the joined tree already.

# Every small mistake in `ai/course`, `ai/exam` and `study`, 31 December

- **neue-core**: 4,103 planted; 3,536 noticed by the lanes, 471 not, 24 never reached. `tests/course_small.rs` (034beeab8b) holds 104 more. What is left and was read is nearly all the
  same answer another way: a check made twice, a word of the log, a bound that no text comes to. It was read by eye and not proved.
- **neue-pages' study**: 3,850 planted. The first 1,000 were drawn by chance; of the other 2,850 the 1,681 that change what is done were tried, and those that change only a word, a
  number by one, the log or an order were left out. Each was asked of ten tests, and what got through of every test that comes by it: 488 got through of these and 93 were never
  reached. All were read by their line. About 45 that would cost a person something are held now: an exam that outlives its deck or Ai, a chapter or replay from elsewhere, a study
  without Ai, notes of another chapter or none, words changed under the notes that cite them, the end of a video's sound, a part of the playbook or the guide cut short, the notes
  of a first part, a replay with no notes, captions that come late, and what the review says was changed.
- **What is left** is mostly the same answer another way (an address judged twice), the words of a tool's answer, and a few bounds nobody comes near. It was read and not
  proved, **and that reading was wrong at least once**: critic A showed that a later part of a chapter or a replay adds to the notes before it only because the study makes it, and
  that a step which forgets to say so would write over them. That, a review that finds another waiting, a guide that cannot be read as a study ends and notes that cannot be read as
  a step adds to them are held now, two of the four tests by critic A.
- The pages' tool is ten times as quick where `settle` in the copy's `tests/study.rs` gives up after 12 seconds: a mistake that hangs waits out its two minutes otherwise.
- **One fault found by it** (b4b3dc998b): captions that roll were cut by letters, so "So" and then "Some lamps" was kept as "me lamps". In Kotlin too.
- `pages.py build --tests study,ai_course` builds those tests alone: all of them together do not fit this machine's disk.
- Known and left: an address like `/add2cart` (a digit between small letters) is not known as one that buys. The study opens only links of the course's own site.

# The app ended in the middle of a course and of a seminar, 1 January

**How it is tried.** The files as they are at a moment are copied and another app is opened on them, as where the system kills an app. What a computer that loses its power had not yet
put on its disk is not tried (reviewer B). The end is set beside a run that was not ended.

- **A course of sixty chapters, from its address to its exam**, ended at 40 of its 2,500 moments; and one of ten chapters at each of its 449. The files were the same every time. At most
  four requests, the one step under way, were asked again and two pages opened again. `tests/study/long.rs`; ten chapters at 24 moments are in the ordinary run, the rest is by hand
  (`--ignored`). Its made-up model looks before it writes, so "nothing twice" is said of the app and of such a model; one that writes the same again is refused by the two tools
  ("already remembered", "already is"), by reading.
- **A seminar from *Record* to the guide**, ended at 78 moments of its recording and its end, at 7 of its writing-out and at each of the 5 requests of its lesson.
  `tests/seminars/ended.rs`, and `whole_tests.rs` of `neue-runs`. What is lost is what had not been written yet: 20 seconds of what was done, a second of sound.
  At most 8 windows of sound are read again. A lesson's made-up model goes by what it was answered; each line stood once.
- **Mended**, each with a test seen to fall, and all three by reading in the Kotlin app too (1.90.3):

| | What | Since when it is right |
| --- | --- | --- |
| B1660 | A seminar's duel was written beside it at Stop, or as another was dealt: a crash took its log. Its moves stood in the timeline, and the duel itself on the Duel page. Wrong at 30 of the 78 moments | it is written with the working copy, each 20 seconds |
| B1661 | Ended just after Stop, before the sound was made small, the recording stayed as the microphone made it (three times as large at 48 kHz, six in stereo), and nothing looked at it until the seminar was written out. Kotlin's `recover` looks at working copies alone | the next start makes it small |
| B1662 | The person keeps no sound, and the app closes or is ended as the last window is written out: the sound stayed for good. Kotlin writes that it is done, then deletes, in the same order | what closes hears the reading's last word; and a mark beside the sound (`<id>.goes`, on this device alone), written before the last line is, tells the next start. A sound kept before the setting was turned off is never touched |

- **Deleted**: a deck or a seminar takes its sound, its working copy, its duels and its mark with it (a test of the tree's own); a file half written by an app that ended is cleared.
- **Left as it is**: a seminar the app closed on is not written out by itself at the next start, as one that is stopped is. The person presses *Write out*. To do it unasked would be new to see.

## A lesson that the app closed on (B1663): for kai to see before it joins

A lesson (Fine Tuning, a seminar, a study of its own, a guide written) ends with *What Ai learned*, where each line is kept or undone. What it was compared with was in memory alone, so **closing
the app in the middle of a lesson, not only a crash, left what Ai had written in the guide and never asked**. By reading Kotlin does the same. Now it is kept in `ai/run/lesson.json`, on this device
alone, in no sync and no backup, and the next start shows the same dialog in the same words:

- `r64b/lesson-at-a-start-desk.png`, `r64b/lesson-at-a-start-phone.png`: one of three lines was changed by the person since.
- A line says first why it comes now: "From your seminar lesson of 31 Dec, 21:40, which Neue was closed in." Of the others: "your Fine Tuning of “deck” on …", "Ai's own study of “deck” on …",
  "Ai's work on the guide of “deck” on …", "your Shootout interview of …", "your Learn About You of …". A course's study goes on by itself at the next start and has its
  own review at its end, so it is not among them.
- Only what the lesson itself wrote is there: what its files said just before each of its tools is set against what they said just after. A line that the person, another device or the app
  wrote meanwhile is none of it, and one changed since stays as it is. Then it says so: "Keep them, or take them back. 1 more was changed since, and stays as it is." Otherwise the
  sentence is today's.
- **Esc, a tap beside the dialog and turning to a page decide nothing**: it is asked again at the next start, until Keep or Undo all is pressed or each line is undone. In the
  same run it does not come twice. Several lessons are asked about one after another. With Ai off they wait until Ai is on.
- **A review that stood open as the app closed**, of a lesson that was over, is asked again in the same way, without "which Neue was closed in". What was taken back line by line before stays
  taken back. Put away by Esc as it first comes, it is kept, as ever.
- One more new sentence, where the disk refuses: "This lesson could not be written down, and is not reviewed if the app closes in it: …".
- **Not done**: a lesson opened again from the history and gone on with is an ordinary conversation, as today: what it writes from then on has no review.

## What anybody else wrote meanwhile (B1719)

A lesson is known by its own writes now, while it is open as at a later start: its files are looked at just before each of its tools and just after. What stood otherwise before is somebody else's.

| A line, a chapter or an entry that came meanwhile | In the review of | Before | Now |
| --- | --- | --- | --- |
| by a sync, in the deck's guide, the notes or a web's | a lesson of any kind (Fine Tuning, a seminar, a study of its own, an interview) | counted as the lesson's: Undo all took it out | left |
| a chapter of the reader's book, new or changed, by a sync | the same | the same | left; one that both changed is somebody's own |
| a skill written anew by a sync | the same | Undo all put the old one back | left whole |
| by the person's hand in *Teaching notes* or the rubric | the same | left | left |
| by another conversation of Ai's that runs beside it, in the notes and in the playbook | the same | the lesson's | left |
| by an agent of the lesson's own crew, in the notes | the same | listed twice, in the lesson's review and in the crew's | in the crew's alone, as its playbook writes were |
| the app's own voice, written down in a first conversation | the same | listed, each line with an Undo | not listed |
| by a sync or the person, in the guide | a course's study | left: it has a list of its own writes | the same, with a test |
| the same | a crew's Undo | left: each write is taken just before and just after | the same, with a test |

Kotlin has the first three rows as they were before, by reading. **While a tool of the lesson waits**, for a page of the web or a run of the engine, the sync tells the lesson what it puts
there (`meanwhile.rs`; the one door is `Items::file` in `sync/items.rs`): what the file said before and after. Those same changes are laid over the lesson's picture of before. Nothing is left in doubt by
it, so nothing is said of it: a sync never writes over a file that changed since it looked, and where the tool writes the same file after it, Undo brings back what the other device wrote. In memory alone,
and only while a lesson is open. **Left**: what the person writes by hand, or another conversation of Ai's, in the seconds in which a tool waits counts as the lesson's.

## A chapter and the deck's rules (B1696)

A chapter that Heavy Swarm drafted was held to the deck's rules as it was written, and not as it was kept. It is asked last of its gates now (G14), of what it says anew alone, by the advisor's Keep and by the
person's: theirs stops the rule, the operator's does not, and rules that do not read make it wait, as with an entry of the playbook. 

**B1706**: a rule made while the advisor thinks, or while a Keep waits, is asked as the Keep is carried out, in one place for an entry and a chapter (`held_by_a_rule` in `neue-ai/src/swarm/land.rs`).
What it refuses is held for the person, with the rule first in the journal and the advisor's own reasons after it. Their Keep then stops the rule and lands.
Where it was the person's own Keep that waited, it is the rule that holds it and not they.

# One match, counted the same everywhere (B1801 to B1804, B1818), 1 January

Reviewer C wrote the same 2–1 down each way it can be and asked every page what it counts. What is so now:

- **The record of a duel has two fields more, with defaults**: `game`, which of its match it was (0: not said), and each seat's `brought`, the print of the deck brought to the match; `deckPrint` stays
  what was dealt. By reading, Kotlin's app reads past both, and writes a record again only where a duel on its own table ends otherwise than it did. So nothing stands beside the file. A game 4 is no
  new thing to it: a table kept one before, and it asks only whether a game is the first.
- **An older record of the Lounge is read by its order**: the dice are rolled for a match's first game alone, so one without a roll follows the last before it of the same two seats, within a day, while
  nobody has won two. It is one of the deck that one was brought with. One with none before it stays a game 1.
- **A sided game is one of the deck that was brought**, in the Lounge, at this screen's table and by hand. Lines kept on Prep before, with the sided print, stay as they are, and are said as what
  they are: "Games with a list Neue has not kept", apart from "Games from before Neue kept your lists". On Prep's page *Earlier* is now *List not kept*.
- **The one ledger is read by** Present's matchups slide, Ai World, `prep_state` (with what is beside it), the rounds scored, *Choose for the field*, the proposals' score in *Test scores* and the count
  `log_game` ends with. `neue-lanes --test games_law` names who else may look at Prep's document, and why.
- **A deck met under its name alone** (the Lounge's of a friend, or one typed) is today's deck of that name in the field. It counted as "an older list" before, and left the row where those are off.
- ***What is weak***: a duel against Ai that has a record is counted by it alone, and a round of an event, a whole match, is no game lost.
- **After a drawn game** it is "game 4 after a draw". The form offers *Game 4* and `log_game` takes it where a drawn one was written down before it and nobody has won two; otherwise it is refused
  with the reason.
- **Found on the way**: *Test scores* looked for the duels' records in `records/`, where there are none, and so never settled what Ai had called of a duel. It reads `duel/records/` now.

- **B1861 and B1862** are in the same commit: the proposals' score read Prep's document alone, and *Test scores* looked in `records/`. By its lines Kotlin has neither (`AiProposals.kt` reads the
  ledger, `AiPredict.kt` the table's results). 1.90.3 (`b670a5dabc`) has both, and B1889 too, by its lines.
- Reviewer C: yes, with a best of three played through the Lounge's own window. Of two matchups with one deck the last made lends its cover cards now, as on every page. **Left**: of a match
  with no Game 1 written down, the draws of an earlier one with the same opponent count too, which offers one *Game* more than there is.

# Who took a line back, and why (B1842), 1 January

Claude at the desk takes back one line of a night's work, with a reason. The morning report said "Taken back", and Ai could not say where the line had gone.

- **The report**: "Taken back by Claude, for you: “It needs three cards, and we hold two”." under the line. Without a reason, "Taken back by Claude, for you." Where the record names nobody it is
  "Taken back", as before: the person's own undo says nothing of itself, and nor does one of Claude's from before B1800. `desk_digest` has the same words.
- **Kept in the night's own file** as two fields of a line, `by` and `why`, empty by default. Only the Rust app makes these files. What stands now is read from the crew's record or Heavy Swarm's
  journal, so a report of yesterday says it too.
- **Ai** answers by `playbook_search`, in the panel and to the person alone: under what it found stands what of a night's work was taken back and is in the playbook no more, by whom and why. Those that
  the query names, or the last five. An exam, the lab and a swarm's agent are told nothing of it.
- **Nowhere the person's own no (B1889)**: in Heavy Swarm an undo of Claude's was counted as theirs, "you reversed 2 of its last 10", which paused the advisor for a kind of draft, and its reason was handed to
  the advisor as the person's. Kotlin does both, by reading. It counts for neither now. The list of decisions names Claude (B1800, r68a).
- **Four small files and a test are r68a's**, taken as they stand there, for `by_claude` and `claudes_reason`: the join has nothing to settle in them. Without r68a's undo that writes the name, nothing
  is said, as today.
- **Left**: what the app kept by itself and Claude took back names nobody, since an older build goes by exactly those words to keep no more by itself (r68a). The review of a crew in the panel still
  shows no more of an undone line.

**The whole of parity on `73906dbb86`**: three lanes of 407 move, all meant and none written here. `ai-catalogue` (1, the words of `log_game`), `prep-odds` (6, a match counted once) and `swarm-journal` (38): each of those 38 journals
has a decision by the operator, and no journal without one moved. All 309 tests of `neue-runs` passed. In `tools` three files move: `prep_state`, `compare_versions` and `duel_records`.

# The small mistakes of the seminars' files, 1 January

1,097 planted that compile; 885 are noticed now (769 before `tests/seminars/small.rs`), 191 get through and 21 are reached by no test. All were read by their line, and this is why each was left. **Read, not proved.**

- **Said in the log alone**, or the last letter of a sentence: over thirty.
- **Held twice**: what goes with a deleted deck or seminar is stopped by the list of what is gone, by the text having to be there, and by the sound's own end; taking away any one changes nothing.
- **The same by another way**: a look at what did not change, a window read once more often, a file whose names are sorted again, a working copy written again.
- **Waits and bounds** a step longer or shorter, or a thread that looks without resting: slower or warmer, never another answer.
- **What cannot be had in a test**: a thread the system will not begin, a microphone of the system's own, the page in a browser.
- **Whether the window is drawn again**: each goes with a note, which draws it.

**Left for another day**: study's, 3,869 planted in the same build and not tried again; its page of 31 December stands.

# Where this stands, 1 January

1. Laid and read: everything to 1782ec46de, which is in rust-work/r710a-sync. This branch stands on that tree at c19ed09a89 since; what comes after is laid on it by being here.
2. For r710a-sync, in this order, once reviewer B has read them: `5331c59315` `32a478347a` `24521430a1` `609b200732` `f38a1fc408`, and the law's line (the commit "The law of rest
   knows…"). `5331c59315` asks `size` where none_law wants `is_none`; that is set right in `14ae82fd71`.
3. B1696 (`7912065659`) once reviewer B has read it. Only after kai has seen it: B1663, `14ae82fd71`, `785462aebf` and the commit "A lesson the app was closed in says which it was…". In `private_folders.rs` the tree's list has one more since: both stay, fourteen.
4. kai sees from 31 December the sentences on a video that was not heard (0a8bb8a4d8).
5. Red on the tree at c19ed09a89, and not by this branch: `neue-host --test killed` does not build, `neue-lanes --test settings_places` names two sentences, and
   `crews_played_tests` of `neue-runs` finds the card said in a question.
6. Not run here: the whole of parity, the whole suite, Windows, a Mac, a real course, a real microphone.

# A course's notes can be read (B1900), 1 January

*Notes…* stands beside *Replays…*, on the strip of a course that has any and where a course is begun. The chapters are on one side and a chapter's notes on the other; on a phone upright one stands in the other's place. Over the notes stands
whose they are and of what ("Ai's notes on chapter 1 of “Lanterns from the beginning” by Robin, last written on 22 December 2026."), the chapter's address, and *Open the chapter*. A card's name opens the card, words can be picked out, nothing is changed. A chapter
with none says why: not read, read and not noted yet, its video waits, or it could not be read. While a study goes on, what it writes comes in and the reader stays where they are. The pages kept of a course are not shown.

- It is `neue-pages/src/ai/course/notes.rs`, held by five tests in `--test ai_course`. New scenes: `course-notes`, `course-notes-dark`, `course-notes-phone` in `fixtures/ui/ai/`; **their pictures are not written yet**, so `ai_shots` and
  `every_picture` are red until the kept answers are made. The pictures `course*`, `teach-course*` and `replays*` change their words as well. kai has not seen it: [the desk](r64b-notes/desk.png), [a phone](r64b-notes/phone.png).
- "Kept on this computer" on a course's strip and in *Replays* is "on this device", and "1 messages" is "1 message".
- A device that has the course and not its notes says "These notes are on the computer that studied this course.", and one with no course at all that notes stay there.

**To carry the notes to the person's other devices** (nothing of it is built):

1. `ai/courses/` is kept back in two places: `sync/items.rs` leaves the whole folder out, and `backup/paths.rs` names `courses` among `AI_FOLDERS`. Only `*/notes/*.md` and `*/replay-notes/*.md` would be let through, by a line of their own in each.
2. A reader needs the chapters' titles and addresses, and `course.json` must not travel: it is a study's queue, written at each step, and two devices would go on with one study. So one small file more a course, its title, author and chapters, written as a study ends.
3. An older app that syncs would carry the new files and show nothing. Deleting a course has to take them from the other devices, and notes on a course somebody sells would lie in the person's own cloud, which is for kai to say yes to.
