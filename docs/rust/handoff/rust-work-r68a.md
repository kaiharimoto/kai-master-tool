# rust-work/r68a: the operator, running (R6.8b), the app's own health (R7.14) and the operator's logic (R6.8a)

R6.8b's first four pieces were read by critic A, session_01Sk61mTTQeAcP6kqnk8NKru, and its operating half goes to reviewer B,
session_01Sk61mRKqRdxxGtfv68C11u. It begins after `c02cf4d9`. R7.14 begins after `115e434e5`.

## R6.8b, the operator, running: its first four pieces

Brief: `docs/harness/briefs/r68b.md`. The new crate is `rust/crates/neue-operator`; only `neue-app` takes it.

- **Done**:
  - **The server** (`server.rs`), on `neue-net`'s door (R6.7b's): 127.0.0.1 alone, `/mcp`, the token, `Origin`,
    `CF-Connecting-IP`, the two budgets, the lockout, refusals counted a minute at a time, sessions and their tool list.
  - **Its life** (`life.rs`, `tunnel.rs`, `center.rs`): opened from the app's lifetime at every launch while its switch is
    on, never from a window; a port in use tried again after 5 s, 30 s, 2 min, then every 5 min; `alive.json` at launch and
    when it opens; its token made once, and never over a keys file that does not read; missed check-ins; a crash of the last
    week told in the inbox. One app on one folder (`neue-rs-preview.lock`).
  - **The read side** (`tools/`, `files.rs`, `decisions.rs`, `inbox.rs`): all seventeen reading tools.
  - **The sight of the window** (`sight.rs`, `window.rs`): the picture, a part of it, what moved, and its tree. The window
    answers between two events, hidden or not, and owes the screen no frame for it.
  - **Settings' section and the bar's Claude** (`neue-pages/src/operator.rs`, `pages/settings/operator.rs`).
- **One store of keys**: the phone's door (R6.7b) and Claude's each made one of their own over the same file, and two that write
  could lose a key. `neue-app/src/main.rs` makes the one and a test there counts it. R6.7c takes the same.
- **The preview never takes the shipping app's place**: Kotlin's port, 47617, becomes 47619 (`port_here`); a client keeps it as
  `neue-desk-preview`; its folder, lock and keys are the preview's own. Two apps can be on at once.
- **The operating half**, on R6.7c's tools (`operate/`, begins after `ff8f09364`): `desk_ai_tool`, `desk_action`,
  `desk_set_prefs`, `desk_note`, and `desk_crew`'s keep and undo.
  - Each asks, in this order: the answer it had before under the same `request_id` (`requests.jsonl`), the target lock with
    what holds it handed over, then its own refusals and the 30-day law (`operate/law.rs`).
  - What changes the app is done on the window's thread between two events (`Window::does`). An action goes through
    `Host::act`, as its key does. One of Ai's tools goes through `tools::Host::calls` with a `Caller` whose `Operator` is for
    that one call; `law.rs` in the tests holds that nothing else makes one.
  - A crew's write is kept and undone by the one keeper the person's phone uses (`Standing::writes`), handed over as
    `CrewWrites`. Until R6.7d gives `Follows`, a playbook's write cannot be undone, and says so.
  - The phone's preview is seen by `desk_screenshot` and `desk_tree` with `window: phone`, and opened, turned and closed.
- **Seams that wait**, and where each joins:
  - None is left in `window.rs`'s `live`: it tells the crews at work, Heavy Swarm and the Lounge. What runs also needs its line in `guard.rs`'s
    `blockers`, or the memory guard would cut it short (reviewer B).
- **Decided for the operating half**:
  - An inbox file that is there and does not read (`inbox.jsonl`, `channel.json`) holds all that acts, says so once in the log and
    is never written over; it is read again by whoever asks next (reviewer B).
  - A call that acts is written in the app's log as it begins, by its tool and what it was asked, and in the operator's own
    log once it has ended, as Kotlin does. A second line in the operator's log would be counted twice by the digest.
  - A window that began something and is slow is waited for a minute more, and then said not to be known; keeping a write that is
    not there is refused; and a request's answer is kept with no key in it. Kotlin does the same since `add1fc986`.
  - What the person decided within thirty days holds what may take it back while the file that keeps it is there and does not
    read (r64b's builder).
  - Turning the operator off waits on no file. With anything else in the same patch, it is a change like any other. A record of
    Claude's settings that is half written is left as it is (reviewer B).
  - What holds a key, a password or a pairing code says so (`Modifier::HoldsKey`), shown or as dots. In the operator's picture one flat box
    lies over the whole of it before anything is cut or kept, and the tree says `[a key, withheld]`. The person sees no difference.
  - A tool of Ai's is refused while the Duel Companion stands over the window: nothing there would answer it.
  - Claude's settings are judged and kept by the path to each value (`decision_log::changes`), as Kotlin does; R6.7c's tool
    named a map of them whole, so that a patch and `set_setting` were not seen to be the same setting.
- **The window's tree is not Kotlin's**. Kotlin reads what the window tells Java's accessibility. This app tells no system anything
  yet, so what is read is the page's own list of presses and words.
  - It says what Kotlin's does not: why a control is off, what its tip says, that a second button opens a menu, and that
    something stands over it.
  - It does not say what Kotlin's does: the window's own bars, what holds the focus, what is selected or checked, and which
    part stands in which. The builder's own drawn controls (its cards, Filters, the groups' names) are words and pictures, not
    buttons, since they are found by their place.
- **Decided**:
  - A header said twice (`Origin`, `Authorization`, `CF-Connecting-IP`) is refused. Kotlin believes the first.
  - Every key read in this run is withheld until the app closes, one that was changed since too, and all of them when the
    keys file stops reading. Kotlin withholds nothing then.
  - A key is taken out in the forms JSON writes it in, out of what is written down of a call (its input, its client's name,
    a reader's name) and out of the inbox. Kotlin's log keeps it when Claude typed it.
  - A file with a second name on the disk is not read, as the preview's wall has it.
  - Settings offers five ports to choose from; Kotlin's is typed.
  - Settings' words are Kotlin's again, but for claude.ai, which needs the tunnel.
  - A deck, a folder or a picture is read by its real place each time; nothing the operator reads is kept but the last six
    pictures' pixels, in memory.
- **Where it stood, 24 December, 16:30 UTC**:
  - The lead's base `2f3e2c70f` and `678944574` of r64b's builder are merged in: `desk_crew` whole, and the 30-day law's half that asks each file's
    own reader whether it reads.
  - Three tests of pins fail on the base too, none of them the operator's: `duel_pins` (`SearchSeat.kt`), `tools_pins` (`AiHost.kt`,
    `AiDuel.kt`), and `neue-kit`'s law, which still allows `foil.rs` a colour that it no longer has.
  - The quit file, `<data>/operator/quit` (`neue-app/src/crashes.rs`): let go of as the app opens, written as the person quits, and
    not when the system stops the app or it starts itself again. Nothing reads it before Keep Neue running, which is this slice's too.
    Critic A said yes at `7f987c712`. To settle with the keeper, in both apps: on a Mac a logout or a shutdown ends the app as Quit
    does, so it would be written as the person's, and the keeper would not bring the app back after that login. Read, not tried.
- **The tunnel** (`neue-net/src/tunnel.rs`, the Lounge's own, agreed with the duel's hunter): the app makes one and hands it to both
  doors, and `neue-operator/src/tunnel.rs` is gone.
  - Its lines reach the operator's life on a thread of their own, one for each time the door claims it: the holder tells a door
    that joins what is up before it returns, while the life is held.
  - A token pasted while the door waits for one starts the tunnel. In Kotlin the switch has to be turned off and on again.
  - Settings' rows for the door, the hostname, Only Claude's servers, Test and the connector's address are here, and
    `/probe-neue-desk` answers its own number alone. Nothing here has reached Cloudflare: the way round is a test's own.
  - The Service URL that Settings gives is this preview's port, not the shipping app's. A person who pastes the same token in both
    apps runs the one tunnel twice, which Cloudflare allows.
- **Keep Neue running and start at login** (`neue-app/src/launch.rs`), for an installed app alone, under the preview's own names:
  - Windows: the task `Neue (Rust preview) keep running` and the same check in the Startup folder; a Mac: the agent
    `io.github.kaiharimoto.neue-rs-preview.keeprunning`. At the switch these names become Kotlin's, `Unattended.TASK` and `AGENT`.
  - Heavy Swarm's start at login: the Run key, an agent of its own, or an autostart file on Linux.
  - One change at a time, the last press standing; what is left of one while its switch is off is taken away at the next launch.
  - Other than Kotlin: the script is written in UTF-16, since the script host reads UTF-8 by the old code page and an accent in the
    person's name led nowhere; a Mac app opened where it was downloaded is told to move to Applications first, since macOS
    runs it from a place made up for that once; and Linux's `Exec` line is quoted as its rules say.
  - Nothing of it has run on Windows or a Mac: the tests write each system's files into made-up folders and record what
    would be run. A real one is to be tried by the lead's Windows and Mac runs.
- **Restart and update, with a way back** (`operate/versions.rs`, `neue-app/src/{launch,versions}.rs`, `Host::leaving`):
  - `desk_restart` closes the app through its own close and it starts itself, as after the memory guard. No script is needed.
  - `desk_update` reads the preview's own releases after this one, each one's notes too. The installer of the version that runs is
    kept first, and both are held to GitHub's sum. Kotlin's scripts are written beside them and begun as the app goes.
  - At the start, a version an update put here writes its first start, and three crashes within the hour put it out again.
  - Other than Kotlin: a wait or a download ends when the operator is turned off; with `force`, a deck nobody saved is kept in the
    recovered folder and the next start says where; a script for Windows begins with `chcp 65001` and ends its lines as Windows does; the
    notes of every release on the way are read, so a change of the database in between is not missed.
  - An installer is kept as `neue-rs-<version>`: the preview's folder takes no file named as the shipping app's are. At the switch
    `kept_name` becomes `Unattended.keptName`.
  - **Not tried**: an install, a way back or a restart by hand on Windows or a Mac. That is for the packaged preview's own runs.
- **The channel between Claude and Ai**, both ways:
  - *Ai's word*: `neue-pages/src/tools/claude.rs` answers `tell_claude` for a call that carries `Caller::claude_line`, and only
    `neue-runs/src/talk.rs` gives a run one: the panel's own reply in a chat Claude opened. A plan's command-line app gets it
    through the tool server of that run alone.
  - *The envelope*: `neue-pages/src/ai/claude.rs` stamps what the window knows, and `neue-operator/src/channel.rs` what is in
    files (what was read outside, what was kept, what Ai's runs used), judges it and keeps it.
  - *Claude's turn* (`operate/say.rs`): written, then its hold kept, then answered. An answer, a refused answer, a stop and an
    app that closed in between each end the hold with something to read.
  - Other than Kotlin: a run that cannot begin ends its turn's hold; an answer lets go of its own turn's hold and never of a
    later one's; no key is kept in a word of Ai's. Mended to be as Kotlin's: a crew's first words from Claude are led as Claude's.
  - Tests: `neue-runs/src/claude_tests.rs`, on the real window, crews and operator with a model of the test's own; the laws in
    `neue-operator/tests/law.rs`. `OperatorTurnsTest`, `OperatorTurnHoldTest`, `OperatorChannelTest`, `OperatorChannelLawTest` and
    `OperatorUnreadInboxTest` are whole, by name.
- **Settings' rows are all here**: Keep Neue running where the app can be kept running, as Kotlin has it, and the door's five where there is a
  tunnel. Neither says any more that it is not in this version.
- **The walk**: `tools/rewrite/operator-walk.sh`, both apps as they really run, in homes of their own with made-up cards. GitHub, the model and
  `cloudflared` are made up (`walk_pretends.py`), and nothing else is reached. What is known to differ is named in `operator-walk.py`'s `KNOWN` with why; any other line fails it. Quit is tried as the system's own
  asking to stop, since no window manager runs there; the window's own close is not.
- **Next**: what critic A finds in the walk.
- **Reviewed**: critic A said yes at `6342a1450`, at `704bef4bf` for the pieces of a cut key and at `7f987c712` for the quit file.
- **Mended since**, from critic A's first round at `5357868ad`:
  - A token inside a document kept with the keys is withheld too, by `ai/withheld.rs`'s own rule (`held`).
  - A file's words leave `files.rs` with every key withheld, so no cut, search or end of a file comes before it. The
    window's tree is made clean before its names are cut.
  - `keys.rs` finds a key as JSON or an address writes it, however many times over. Ten keys in 32 MB take
    about a second, optimised, and no memory for each letter. A key the app
    cut short before it wrote it down is found by its pieces as a file is read (`withheld::keys`, 256 KB at a time): with
    that, 32 MB take three seconds.
  - A picture on the disk of more than 50 million points is refused by what its head says. A batch's second call is not made once the server is off, held by a test.
  - Kept: `REFUSED_FOLDERS` compares case as Kotlin's does, since the real path is what is judged.
- **Left out, and why**: typing a port; `OperatorServerTest`'s probe; `OperatorLawTest`'s sync paths (`InboundPath` comes with sync; a backup and a restore are
  held to leave `operator/` out instead).
- **Checks run**:
  - Kotlin's tests of what is here, by their names: 48 of `OperatorServerTest`, `OperatorLifeTest`, `OperatorTokenTest`,
    `OperatorSightTest`, `OperatorCrashesTest`, `OperatorDigestHostTest`, `OperatorIconsTest`, `OperatorLawTest` and
    `TunnelHolderTest`. `neue-lanes/tests/operator_pins.rs` names each, pins the Kotlin lines, and fails when Kotlin has one more.
  - Four keys planted where the app keeps them, in files that should hold none, in the window and in the settings, one of them
    with characters JSON writes another way: every tool asked six ways, with nothing and with wrong types among them, twice
    each, over HTTP with a real window behind it. None is in an answer, the operator's own files or the log.
  - The operating half: `OperatorOperateTest`, `OperatorDecisionsTest` and `OperatorLooksTest` whole, by name, and 21
    tests more, all on a real window. Every tool that acts is asked with nothing, with wrong types, with a key in every field
    and twice under one `request_id`, and while a word of Ai's waits.
  - Sixty-six small mistakes planted over it. What got through at first and has a test now: which page a step belongs to,
    a route's connection, a World's Python in the editor, a card by another artwork, a write kept on its proofs, a draft
    by its own row, what a scope proves, a long answer's age, a call that waits as the server closes. Four still get through
    and change nothing: each is guarded twice.
  - Found by those tests and mended: a deck that a tool of Ai's changed was not saved by itself, and Undo on Present
    fell through to the builder's deck (`shell/`); a key in a `request_id` was written down.
  - Seventy-six small mistakes planted by a script. What got through at first and has a test now: a HEAD let through, waits that
    outlived the server, how many are answered at once, a key in a client's name, whether a refused file is there, a large
    log's first line, a key that begins another, a key at a page's edge, a crew's older log, the days of decisions and of a
    digest, a guide's id, a picture without paper, a token changed, calls kept and crashes told twice. What still gets through
    changes nothing: which messages are kept as read (the app's own are let go of again), and a call that comes as the
    server stops.
  - The real app under Xvfb with its switch on: every tool that was tried answers in under a tenth of a second, and a second
    start leaves with a word.

## R7.14, the app's own health

Brief: `docs/harness/briefs/r714.md`.

- **Done**, each in its commit:
  - `neue-host/src/health.rs`: a line a minute in `logs/neue.log` (the computer's memory, the process's, the frames of the
    last minute, what draws them, the page), and the hours each version ran. The desk and Android both write it. The desk
    says "closed" when Linux or a Mac asks it to stop.
  - `neue-store/src/diagnostics.rs`, `neue-pages/src/diagnostics.rs`: Settings' one file to send.
  - Frame times on the page (`neue-core/src/motion/frame_stats.rs`, lane `frame-stats`; `shell/meter.rs`).
  - Rest: ambient motion waits for somebody, and a window nobody can see draws nothing (`neue-host/tests/rest.rs`).
  - `guard.rs`, the memory guard: warns, tells the person, starts the app again. `awake.rs`, keeping the computer awake.
  - `neue-app/src/soak.rs`, the soak. `neue-lanes/tests/rest_law.rs` names all that may wake the app at rest, and
    `health_pins.rs` pins the Kotlin.
- **Mended since**, from improve-a's reading: a deck Auto save could not write is tried again and, where it fails, keeps the app from
  starting again; minutes that waited together end it once; a dialog that stands is somebody there; `rest_law.rs` counts every
  wait, wake and frame asked for, however it is written; `main.rs` is held to what it passes on. An empty deck that was
  never saved holds nothing up.
- **Reviewed**: improve-a said yes at `0b936bc1e`.
- **To merge without the operator**: `934bf6c4e`, which this branch holds too. It has the lead's branch of 24 December in it.
- **Joins with `hunt/platform`'s `key_scrub.rs`** (Kotlin's `KeyScrub`, on the lead's branch since; pinned here as it stands):
  `Log::event` is to scrub keys, then what stands in quotes, then folders; and `diagnostics::zip` keys kept here
  (`withheld::keys`), then what reads as one, then folders. Neither leaves a key out by its look until then.
- **The soak** draws every page there is on a desk, a tablet and a phone, at rest and with everything moving, and fails a
  page that grows by more than 8 MB three times over. CI runs it short on every system, as a test of `neue-app`. By hand:
  `NEUE_SOAK_FRAMES=100000 NEUE_SOAK_WINDOW=desk cargo test --release -p neue-app soak -- --nocapture --test-threads=1`.
  Measured here on Linux, as it ships, 100,000 frames of each of 11 pages, at rest and moving: 6.6 million frames. No page
  grew by more than 1 MB. The process's own memory went from 3 to 15 MB on the desk, 3 to 15 on the tablet and 2 to 15 on
  the phone, over all the pages one after another. Each window took 18 to 20 minutes.
  The pages are laid out and painted whole, on a picture scaled down to 256 by 256. A duel is dealt afresh every thousand
  frames. A leak of 34 KB a frame planted in the host fails every page.
- **What this does not say**: that the leak of 7 December is mended. Kotlin's was on Windows with a graphics card; this draws by
  the processor, and five flat hours on kai's PC have not been measured.
- **Checks run**:
  - Lane `frame-stats`: 51 cases, none differing, also with `ulp.sh`. Its ten wrong ports are caught.
  - Small mistakes planted by a script over `frame_stats.rs`, `health.rs`, `log.rs`, `guard.rs`, `awake.rs`, the lines of the
    host's `lib.rs`, both `diagnostics.rs`, `meter.rs`, `ambient.rs` and `place.rs`: what changes an answer is caught. What
    got through at first and has a case now: the script Windows is asked with, a duel over the network and a backup as
    reasons not to start again, which of its restarts the guard counts, settings owed as it starts again, a program left
    holding the computer awake, a window uncovered with nothing changed, the diagnostics file's clock and slowest tools, and
    a place on a screen of two pixels a dp. What still gets through is a limit one off, a pad a pixel wider, and what this
    system never compiles.
  - All tests of `neue-host`, `neue-store`, `neue-pages` and `neue-app`; clippy on every target and for Android; the kit's
    law, `deps`, `coverage`, `stale`. `memory.rs` for Windows and the Mac was compiled and linted here, never run: its test
    runs in CI.
  - `neue-host/tests/planted.rs` plants a deck's name, typed words, a conversation, a key and a folder, uses the app, fails
    its saves and kills it, and finds none of them in anything sent.
- **Decided**:
  - The log leaves out the computer's folders as it is written, and whatever stands in quotes: Rust's errors quote the very
    text they went wrong on. The crash journal's panics too.
  - The guard counts all of the process: there is no collector's heap to take away from it.
  - A window kept on a screen that is gone opens where the system puts it. Kotlin's opens where nobody sees it.
  - The desk draws by the processor alone, so there is no renderer to choose yet. That waits for the desk's graphics card.
  - Nothing asks `awake.rs` to hold yet. In Kotlin only Heavy Swarm does, and starting at login is its too.
- **Not here yet**: Android cannot share the diagnostics file (it says so). Windows tells a program without a console nothing as
  it shuts down, so a launch after a shutdown may say the last one never closed. Minimising was not tried under a real Linux
  window manager.
- **What of Kotlin's care is not needed, and left out**:
  - giving the collector's memory back at rest (`RestGiveBack`), its preference and the JVM's options: there is no collector;
  - the heap and the JVM's own numbers in the minute line: nothing is held apart from the process's memory;
  - the class archive and the warm-up of the engine: the code is compiled before it ships;
  - reaching into Skiko to stop a minimised window's drawing (`MinimisedStop`): the window's own loop is asked;
  - reading memory through `tasklist` and `ps`, a process a minute: the system is asked itself;
  - Material's ground held still past the warning: it is still here;
  - the law on loops that wait for a frame: a page can only say when it next wants a tick, and `rest_law.rs` holds that.
- **Seen on the way, and mended here by the lead's word**: the duel's log laid out every line in every frame. It keeps how
  tall each line is and lays out the ones in view (`pages/duel/log.rs`). With 300 entries a frame takes 2.8 ms here where it
  took 10.7, and the window is the same point for point at 40 places it was scrolled to.

## R6.8a, the operator's logic

Brief: `docs/harness/briefs/r68a.md`. Reviewer B is session_01Sk61mRKqRdxxGtfv68C11u.

- **Done**: every file ported to `neue-core` (`operator/`, `ai/operator/`, `perf/`, `files/`, `background.rs`, `update/`'s
  three), with fifteen lanes, `operator-*`. Exporters `ParityOperatorDesk.kt` and `ParityOperator.kt`, runners
  `neue-lanes/src/operator_desk.rs` and `operator.rs`, wrong ports `mutants/operator.rs`. `neue-net` reads releases through
  the core's `github_release_api`. The lead's branch of 23 December is merged in.
- **Next**: the reviewer's findings. Nothing else is in hand.
- **Checks run**: fifteen lanes, 7,088 cases, none differing, and none on random inputs 1000 to 1599 and 2000 to 2799.
  All 247 wrong ports are caught (eight added after critic A: a line break kept in a header field, one a field). Of 3,874 small mistakes 3,725 are caught, 22 do not compile and 127 get through. Those
  were read one by one: they change nothing, or only the words of an error the lanes hold as "it throws". Format, clippy,
  `coverage`, `stale`, `deps`, the kit's law test and `ulp.sh` pass.
- **Checks not run**: clippy for Android passes on `neue-core`, and could not be run on `neue-net` for want of the NDK. The
  whole `xtask parity` passed on the merged tree (348 lanes, 58,882 cases), but its negative controls were not waited for.
- **Decided**:
  - Kotlin's lock and flow in the inbox are the owner's in Rust; `look` says whether a waiting reader has anything.
  - `delivered.json` is written by key, not in Java's hash order, which no reader looks at.
  - `OperatorRun` is a coroutine's context and is left to R6.8. So are `Background`'s scopes: its words are here.
  - `GitHubReleaseApi`'s Rust half reads an answer; asking the network stays in `neue-net`.
- **Copied from Kotlin as it is, though odd**:
  - `OperatorLock.prefsChange` reads `{"operator":{"on":"false"}}`, in quotes, as turning the server off, and
    `OperatorPatch.refusal` refuses it.
  - `OperatorInbox.post` compares what it is given with what it kept, cut at 600 characters and made one line, so a long
    message, or one whose subject has a line break, is kept again each time it is said.
  - `OperatorFiles.refusal` tells folders apart by their capitals. The host asks it of the real path too, so the wall holds.

## The operator on other systems, and for a night

- **`rust-operator-walk.yml`** walks the preview on Windows and both Macs, and nothing else is in it. None of it had run when this was written: what
  `walk_systems.py` does for Windows and the Mac was written from their documentation. It changes the machine it runs on.
- **Not walked on a Mac**: a person's own Quit, and the button of the box a second start shows. Both need a leave a person gives.
- **`operator-night.py`** ran whole on Linux, in a build made for tests: 756 calls in twelve hours, none refused, none over
  0.9 s of real time. 24 clients that stopped answering cost 6 threads and 21 MB, all let go of within twenty minutes. The tunnel came
  back each of five times, and the app after a close and after an end by force, its campaign with it.
- **Memory** stands at 30 MB of its own, and 130 to 150 once Chessy has come, and is level from then on. Without `MALLOC_ARENA_MAX=1` it climbs to 190 on Linux: glibc keeps
  what threads that ended let go of. Windows and the Mac have other heaps, and were not measured.
- **The campaign**: drafts judged by the gates and by the advisor, kept ones in the playbook, and in the morning one
  undone by Claude's hand and written down as that. Its Keep again was refused until Ai's waiting answer and the campaign itself
  were read. Claude keeps what read from outside only where the app has checked it, and an advisor only with a second of another
  maker; the night's model has no web of its own, so what its units write is not marked.
- **Not in the clock**: the processor's time, the pretend servers' and the files' own dates, which are this computer's. So the
  digest leaves out ends it reads by a log's date.
- **A tunnel left by an end by force** (B815) is ended by the next start, in the walk on every system. `sysinfo` says a process's moment to the
  second and on a Mac follows its link, so Rust ends what Kotlin left, and Kotlin does not end what Rust left.
- **Found by it**: B811 to B814 in `BUGS.md`, and B461 too, which is why no campaign had drafted anything in the Rust app: hunt/ai found it
  first and mended it.
- **Which units are offered the web without a use for it** (for kai's list, not changed): every unit is a worker and is offered the
  same tools, the web's among them. An opponent-read looks its opponent up, and a matchup-study may. A **study-line** works from
  the deck, the playbook and the engine, and a **seminar-read** from the seminar in its brief. Without the web tools, those two
  would write unmarked drafts on Anthropic's connection and Claude Code's as well.

## A campaign that waits for the person's review

kai's decision of 25 December, in both apps; `X.md` §5.4 says the rule. Reader: hunt/ai. For the release after the coming one.

- **Where**: `ForReview` beside `Backlog` (`failover.rs`'s `for_review`) counts, words and tells the turn; `Swarms.reviewing` is
  asked by the advisor's step, the planner's, the lanes and Kotlin's exam; `reviewTurn` writes the log's line and the note.
  Rust has no exam sitting and no three-way to hold back: both are off there.
- **Tests**: `SwarmReviewTest` and two in `neue-ai/tests/swarm.rs`, over a model that counts. Each of the three places that
  ask was opened again in Rust, and the rule was turned off in both: the tests failed each time.
- **Decided**: the note waits out the quiet hours, as every step does; `desk_runs` and the digest say what the app tells kai, since
  their reader is Claude; the computer is still held awake while a campaign waits; a new spell has a note of its own.

## Seven small faults (B93, B405, B418, B663, B666, B819, B828)

The lead's list of 25 December, a test first in Kotlin for each; what each was and how it is mended stands in its row of `BUGS.md`.

- **Decided**: an answer to the budget's question after the run is over is dropped without a word. A schedule from a clock that
  stood ahead is not run at once when the clock is right: its rhythm goes from then, so no run is paid for twice. `createdAt`
  takes the earlier of two on a sync, since nothing ever moves it later.
- **The names held to 1,000 characters** are a list of fields (`ToolArgs.NAMES`) and whatever ends in `_id`: a new tool whose
  name or search goes by another word adds it there. What a tool is given to keep, a note or code, is not among them.
- **Rust had two already**: `hand_odds`' 1,000 cards, and Stop read at the door of a World's script.

## Work lost, in Kotlin (B9, B172, B628, B649, B655, B661)

The lead's second list of 25 December; the rows of `BUGS.md` say what each was. B702 was mended already, with B2.

- **B172 is in both apps**: `DuelGame.begun` and `NetReplay.keepsLeft` decide, `keepLeft` writes, named for the moment it was left.
  The same steps already in the library are not written twice. The duel goes on being replaced where the file could not be
  written, and the app says it was not kept.
- **B661's order was lost in Rust too**, which its row did not say: `DeckGroups::remove` left it out as Kotlin did.
- **B9 is not tried on Android**: `MainActivity` builds only where an SDK is. Its rule is in `:core` with a test (`LaunchIntentTest`);
  the emulator's walk should open a deck file, turn the screen and see the builder's deck stand.
- **A merge of mine did not compile** (`aa5bcaa156`: `Swarms.reviewing` stood twice). Take the commit after it as well.

## The operator's walk of 25 December (run 51769543945)

- **Windows and the Mac with Apple's chip walk whole** with B818's mend. Their nights failed on `desk_wait`, refused since three
  places were held by clients that were gone. That is the app's fault, not the script's, which stands as it was: B991 in `BUGS.md`.
  Rust asks the socket (`door::There`). One who ended only their own half and listens still counts as gone, and is told "Nothing new" early.
- **The Intel Mac was not walked**: GitHub gave it no machine.
- **The Mac's memory** is 130 MB of its own at first and 313 to 316 once Chessy has come, and level from then to the app's close,
  at six hours; the same again after each start. The script allows 170 more than the first half hour, measured on Linux, and the Mac came
  to 186. The bound is as it was: whether the Mac has one of its own is the lead's to say. Windows came to 145 from 26.
- **The night, as the script stood before**, passes unhurried on Linux for six hours with B991 mended. Windows and the Mac have not been asked again.

## Critic A's two (B405, B418)

- **B405**: `Claim.file` is the one spelling, through `WorldPaths.safe`. A path that is not safe is no claim, and an agent's
  `world_write` to one is refused. A World's paths are compared without case on every system, so on Linux `A.js` and `a.js` have one
  writer too.
- **B418**: a schedule is righted after sixty ticks in a row ahead of the clock (`Schedules.ahead`), counted in memory. So one
  that stands ahead waits for a session of an hour: somebody who never has the app open that long keeps it waiting.

## A deleted presentation's unsaved word (B994)

Kotlin alone. `Presentations.unsaid` lets go of the word with the last unsaved one, and one still owed is named again by the next try.
Every other stop of a sync (`SyncException`) was read: each looks at the files or the settings as they are then, so nothing deleted leaves one behind.

## The profile's test that failed under load (B649's other half)

- **The test's own race**: `whatThePersonDoesWhileAProfileIsMadeStands` said that prints were waited for, and in tests none are fetched. A
  second and a half given to the profile makes the old test fail each time. Its deck is now read once the person is done. In the app
  Ai's tools and the person's presses are on one thread, and what is made holds nothing of the open talk while it is made.
- **Found beside it, the app's, in both**: a reading of the folder that ends after a save put the older copy in the list. `Presentations.since`
  and Rust's `written` keep what was saved meanwhile; a file from elsewhere that is newer stands.
- **B1063 beside it**, Kotlin alone: `present_edit`'s `add_module` and `refresh_module` and the slide's own *Refresh* ask the database before they take
  the open talk. `PresentOpsTest` holds the database's answer back until the person has done something.

## The walk of 233f49192 (run 51803461639)

- **Windows** failed in the walk's script: "left its tunnel running" named a number that an earlier tunnel had. The app's own last tunnel had another,
  which it wrote down, and that one had ended. Windows gives a number out again soon, so a tunnel is now known by its program too
  (`App.tunnel_lives`). That the number was another's is worked out from the log and `tunnel.txt`, not seen.
- **Both Macs** walk whole, 70 answers each, and pass the unhurried night of 12 hours, 756 calls. It is played fifty times
  faster, so the app itself was open for some 14 minutes: what grows by real time would not show. No wait was refused for clients that were gone (B991).
  The one crash counted is the end by force that the script makes.
- **Their memory** is under the bound, and on Apple's chip only just: 125 MB at the first half hour, 290.5 at its highest (4.0 h), against
  295 allowed, so 165 more where 170 may be. It was 186 more the last time. It is level from 3.5 h to the close at 6 h (288 to 290), and 276 to 281 after
  each later start. The Intel Mac has 91 at first and 221 at its highest, and comes down again to 120 to 150.
  One run each: a pass by 5 MB may be a failure the next time, and that would not by itself be a new fault.

## What stands in the memory at the end of the night

Read on Linux, in the same unhurried night of 12 hours, with counters that were not kept: the app's own, Skia's, and the C library's
(what is in use, and what was let go of and not handed back to the system).

- **No cache without an end was found.** What is in use is level over the last two real minutes of the first start (44.3 to 44.5 MB), and
  comes to 24 to 25 MB, less the pictures of the window, once Chessy's whole pictures are let go of, at the second start and the third alike.

| What | In use | Its end |
| --- | --- | --- |
| The app before Chessy comes | 9 to 10 MB | level |
| Chessy's 78 whole pictures | 63 MB | let go of a minute after the last copy was made of one (seen at each start) |
| Her smaller copies, 78 to 90 | 13 MB, then 4 | twice what a painting needs; 4 MB may stay |
| `desk_screenshot`'s last pictures | 21 to 24 MB | six are kept for `compare_to`, as in Kotlin |
| Glyphs (Skia) | 0.6 MB, 158 fonts | Skia's own limit |
| Skia's other cache | nothing | the app draws on the processor |
| Her grids (116), words set (at most 1,000) | not weighed; they are in what is left | the grids by her sizes, the words by `set.rs` |

- **What the system still counts** is mostly memory let go of: 113 to 121 MB at the first start when 44 are in use. It creeps while what
  is in use stands still, so it is pieces left between others, in the C library's hands.
- **The Macs**: the Intel one goes down by 58 MB a minute after she comes, which is her whole pictures; Apple's chip does not go down. The same
  program lets go of them there too, so it is taken to be the system's count and not the app's hold. **That is worked out, not seen**: the
  night now prints `vmmap`'s summary on a Mac before the first close and at the end (`inside`), and nothing is held to it.
- **Not met in this night**: cards' pictures (it has none; `soak.rs` with `NEUE_SOAK_WHOLE=1` is for those), and what grows by real time over hours.

## Two that ran the Kotlin app out of its stack from a guide (B34, the rest of B401)

- **They do not close the app**, as was said at first: Ai's tools, the editor's save and the writing pass all catch it, and what was asked for is not done.
  That was read, not run. The reply's table, B401's first half, is another: it is drawn.
- **B34**: `BookMath` refuses a formula nested past 300, in the words Rust had. Before, `BookWriter`'s check of what Ai wrote ran out of its stack.
  Where a formula is drawn, that was caught already and it was set as plain words.
- **B401**: `BookProse.NUMBER` and `ChapterPass`' percentages end in `*+` in place of `*`: the same matches, without a call deeper for each part.
  The test reads 20,000 numbers joined by commas, and ran out of its stack before.
- **Two fixtures written with these are not of these**: `backup-paths` (`freeName`, B1064) and `guide-export` (a chapter whose name only begins with "swarm")
  stood behind their exporters at `330065ae54`, so `ParityFixturesTest` would have failed there. Rust gives the new answers.

## The walk of 330065ae54 (run 51814147697)

- **Windows** walks whole, 70 answers, and passes its night of 12 hours, 756 calls, for the first time. It goes past the close that failed in the
  run before, and no tunnel is left. That the number then was another program's fits with this; it was not itself seen.
- **Its memory** is private bytes, which say what the process holds: 21 MB at first, 126 at most (4.0 h), and down to 60 to 67 a real minute and
  more after Chessy came, as her whole pictures go. The same at each later start: 108 or 109, then 43 to 50. So what the app lets go of there is given back.
- **The Intel Mac** passes as before: 91 MB at first, 213 at its highest, and 119 to 150 once Chessy's whole pictures are gone.
- **The Mac with Apple's chip was not walked**: GitHub had no machine for it. Its second reading is still owed, and so is `vmmap`'s.

## The scripts of an update on Windows, in a folder of any letters (B730)

- **What changed in Kotlin**: `Unattended`'s four Windows scripts begin with `cd /d "%SystemRoot%"` and `chcp 65001`; `cmdFile` and `vbsFile` write them
  (UTF-8 with Windows' line ends; UTF-16 with its mark); `findstr` reads `<"%ALIVE%"` in place of the name; `DeskLaunch.windowsScript` begins a script by
  its name in its own folder. `windowsManual`, a person's own Update, is among them. `MacInstall` is as it was.
- **`%SystemRoot%` and not `System32`**, where Rust's went: the shell looks where it stands before `PATH`, and the harness puts its own `msiexec` in
  front there. Neither folder can be written to without an administrator. Rust's scripts are now the same words, and the lane holds them.
- **Seen on Windows** (run 51831600002, `b5c4f927be`), in both folders: the update went in; it was put back after a build that never answered; the rollback,
  the restart, a person's Update and the keeper did what they do elsewhere. `chcp` did not waver. *unmended*, a person's Update without `chcp`, never
  ended in either folder.
- **The job was red all the same**, for the harness: three scenes had a program name of 26 letters or more, which `tasklist` cuts at 25, so the scripts' wait
  did not find the old build and went on. The app's own have 18 and 16 (`NeueMasterTool.exe`, `neue-preview.exe`), so nothing that ships
  was hit; one that somebody renamed could have been. The scripts now find the process by its number in the list that number and name left, and the harness
  has long names in both folders.
- **What the job runs**, by `build-app.yml`'s job *Windows scripts* on a `claude/**` branch. Six scenes run again in each of the two folders: the
  update that goes in, the one put back after a build that never answers, a rollback, a restart, a person's Update and the keeper.
  *unmended* runs the old way beside them and says what it did; it cannot fail the job.
- **Begun by `cmd /d /c`** (`windowsBegins`, hunt/platform's review): by name in its own folder, and by its whole path where the folder is on a
  server, where the shell cannot stand. `/d` keeps what the computer runs in every shell from moving it. An `&` in a server's path is still open.
- **If `chcp` wavers on Windows** (it is said to make a script unsteady), the paths go over as environment variables and the script is ASCII.
- **Not covered there**: a real `.msi`, `schtasks`, and an account that has such a name.

## A restart beside an update's script (B1114)

- **The scripts do not know of one another**, by number or by name: that they now find the old build by its number changed nothing here. Only the app
  can keep it to one, and it did not in the seconds in which it closes.
- **Once the new build runs**, a restart of it does no harm: the update's script finds `alive.json` within five seconds, and the restart leaves that file as it is.
  The restart's hold on the keeper may be let go of early by the update's; a second start then ends by itself (`InstanceLock`).
- **While the new build has not said it is alive**, nobody can ask it for a restart through the desk where the server was open before, since then its server is not open yet.
- **The operator's walk asks for it** (`one_at_a_time`): a second restart within the first one's last second and a half, in both apps on Linux and in Rust's elsewhere;
  and on Windows and the Macs a restart as soon as an update's script says that it waits. Where the app had gone already it says NOT TRIED. With Kotlin's mend taken out
  the first of them fails.
- `WinScripts`' *restart-beside-update* begins both on purpose and says what came of it. It cannot fail the job, and has not run yet.

## A Mac's own quit (B1115, B1116), and an update that was cut off

- **B1115**: `MacChrome.quits` keeps what is owed and then answers `performQuit`. A fake answer holds it here; the real one is asked by `switch-mac.sh`, which sends both
  apps the Apple event of a logout. Kotlin up to 1.3.7 may answer "called off" there and is told of; a later one may not. It has not run.
- **B1116**: the keeper's check looks at `kern.boottime`. `MacKeeperTest` runs the check itself in a shell, with the Mac's programs played by functions. A script's
  hold that a shutdown left is passed by the same way.
- **An update's script says that it waits** before it does, in `operator/update.log`, on Windows and the Mac: where nothing follows, it was cut off there. The line is
  no outcome, so `desk_status` goes on saying the last one.

## The library on a thread of its own (B1189), and a close with an end (B1181, B576's Rust half)

- **What it was**: every save of the deck and of the settings, and the look at the library's file after it, was made between two frames. With 6,000 cards a
  changed deck held the window for 92 ms on a stick and 130 on a laptop's disk, 240 at the worst, and for as long as a sleeping drive slept.
- **What it is**: `neue_store::shelf::Shelf` holds the one connection. While something is written, a thread has it; it comes back once nothing waits. What is
  asked is done in order. The same asked again before it was begun takes the first's place, so of two saves the last is written.
  **Whoever reads the library waits for it**, by reading, so sync, a backup, the operator and Export find every save that was asked for before.
  `Host::new` turns it on, so the desk, the phone and every test with a host run it alike; there is no switch to forget. Without a host (the pages' own
  tests) all of it is done at once on the thread that asks. With it on in every test, one fault came out: a note that Prep or a web was not saved was said and
  never drawn until something else moved. Mended.
- **What goes that way**: Auto save, Ctrl S, the version kept with a save, the settings, Prep and the webs, the look at the file, the shelf's chapters as Decks
  opens, the field, and what a cut would break. A deck is said to be saved only when that was heard of, and one changed meanwhile is still owed.
- **What does not**: a save that something waits for (before an update, a restart, another deck, a phone going out of sight) is made and waited for.
- **The close**: what lies in files, then the deck, the copy of one that is not in the library (B996), and the settings, before the note that the app was closed; then
  the Lounge, a study and the rest, and all of those once more. Another thread looks on
  (`neue_host::last`): where one step takes more than 15 s (45 for a take), it copies a deck that is still nowhere, writes the log's last line and ends
  the process as hunt/platform's `last_resort.rs` has it (87b3ce5fd, taken in): the window put away first on Linux, then `_exit`, on Windows `taskkill`. Its
  one clock of 5 + 3 s became these steps, so the trainer's time needs no word of its own.
  The line names what was refused and what was still to be written: `closed · not kept in time: the deck · ended while it waited for the deck · memory …`.
  15 s and not Kotlin's five, because a drive that slept may need ten to turn, and the deck is worth them. Until then the window stands, and does not answer:
  one that is gone would tell the person to pull the stick out.
- **How it is held**: `neue-host/tests/asleep.rs`, on a disk that waits because another connection holds the file; `neue-store/tests/shelf.rs`; `last.rs` on its own; and the real app over a
  folder that was stopped under it (`bindfs`, `SIGSTOP`), on Linux alone. Seven pages went on drawing. Closed there by its cross and by SIGTERM it ended after 20 s, three of them for
  the copy and the line,
  where it had never ended before; with the drive back after 6 s and after 11, the card taken out was in the library.
- **A library another program holds** (reviewer A measured a close of 90 s, ended before the World's text was kept). The order is: the deck and the settings are
  asked of the library's thread; a copy of the deck goes to `recovered/`; the duel, the World, the slides, a take and the words typed to Ai are written; and only
  then is the library waited for. Five seconds in all, shared by every statement, one that was under way before too (`Shelf::waits_once`; `tries_again` in
  the place of SQLite's own wait, which asks nobody). Where the library takes the deck after all, the copy and its word go again. Held throughout, with everything
  owed and a write under way, the close ends within nine seconds in the test.
  In the same place: whether the library's drive went (`neue_store::gone`) was asked on the window's thread with a wait of five seconds, at each try for as
  long as another program held the file and Prep, a web or the settings were owed, and not only as the app closed. It waits for nobody now.
- **A deck's first save** is known to have landed or not by all that come after it, so one refused behind it no longer takes its id away, which made a second deck.
- **Duplicate** goes the same way (`library::duplicates`): the copy stands among the decks at once, its row and files are written by the library's thread, and only
  then is it said to be made. Where one of them is refused the row goes again, what was written of it too, and a note says why. A close waits for it.
- **A deck's version** is made of all those before it, each a file to read: 60 of them took 9 s where each file was 150 ms late, in front of the settings, and a close
  could be cut short by it. It is made after all else that waits (`Shelf::ask_last`), one that is there is passed by from its own file alone, and a close
  that takes over a second gives it up (`library::hurries`): the next opening gives the deck the one it lacks. That close now takes 2 s, and 10 without the last.
- **What the person is told**: a close that waits longer than a second says "Keeping your work: the drive is slow." on the window and in its title. Where not all
  could be kept in time the next start says so. A folder that is dead takes no last line, so an empty file in the system's own temporary folder
  (`neue-closed-` and the run's start) says that the run was closed, and the next start counts no crash.
- **What the last line names**: also the World's editor, the slides, the seminar and the words typed to Ai, in Kotlin's words, each refused or not in time.
- **Still so**: the first opening of Duel, World, Shootout and Present and opening another deck use the disk on the window's thread
  (`LATER.md` has what each costs). While the app is open nobody is told that a drive sleeps. On a phone the close and going out of sight wait without an end,
  as they did; the system ends such an app by itself. Neither a Mac nor Windows was tried.
- **Not measured anew**: how long the window is held on a stick and on a laptop's disk with this in. What it waits for by itself is 40 ms at most (`PATIENCE`), as
  Decks opens and as a cut is weighed.

## Who reads the store while the window has newer (B1251 to B1256)

The lead's hunt after B1244, in both apps. Begins after `c5d547556`.

- **Found and mended**, each with a test that failed first: B1251 and B1256 in Rust, B1252 to B1255 in Kotlin. The rows say what each lost.
- **The rule in Rust**: `Webs::deck` and `Library::deck` are what the page shows, and may be a read behind on a slow drive. Whoever writes a deck back whole, or
  hands it out, takes `Webs::as_kept` or `decks::by_id`, which wait for the library's thread. B1251 was the one place that did not.
- **The rule in Kotlin**: Prep, the webs and the settings are the window's (`h.prep.doc`, `h.webs.library`, `h.neue.prefs`); the store is read only before they
  are loaded.
- **Looked at and left**, since nobody can lose anything by it, or it is meant so:
  - Decks' Export (file, YDKe, text), a web's `.ydkw`, the site and Present's "Refresh from the saved deck" take the deck as saved, in both apps, while the QR
    code and a share take the one on the builder.
  - Ai's `duel_setup`, `compare_versions` and Present's `create` with the id of the deck on the builder take it as saved. With Auto save off that can be an
    older list than the one on the screen, and the answer does not say so.
  - Kotlin's sync reads files as they are on the disk: an edit still in its debounce goes with the next sync.
  - Kotlin's copy of a deck out of a web in the milliseconds after its plan was changed can miss that change; the deck itself has it.
  - Shootout's log, written by a worker in Rust, can lack the last answer in a backup made in that same moment.
- **The copy before an update** (`keepAll`, `before_the_installer`), a deck's versions, Ai's siding and guide tools and sync's own reading were read and are sound.
- **Reviewer C's two, mended**: Rust's board names a copy by its place, and the deck is read anew at the press, so the copy pressed is looked for by its card
  (`board::again`); and `BackupCenter.write` writes what waits on the window's thread.
- **Kotlin's Siding was asked the same**: it has no such fault. A click hands over the card and which copy of it (`SidingBoard.kt`, `Copy`), never a place, and
  the deck is not read between. Only a deck that comes in another order between the button's down and its up sides what stands there as it is let go, which is
  what the screen then shows. By reading, not by a test.
- **Not run**: anything of this on a Mac or on Windows, and Kotlin's APK build.

## Two hands on one thing: the person's, Ai's and Claude's (B1311 to B1315)

The lead's seam, over `0357a9490`, by reading first. B1314 and B1315 were taken beyond the three numbers given; no other branch's row was seen under them.

- **Found and mended**, each with a test that failed first: B1311, B1312 and B1314 in both, B1313 in Kotlin, B1315 in Rust. The one half with no test is an undo of
  Claude's (`OperatorDeckLaw.steps`).
- **Read in Kotlin, and beside it in Rust where named**: Ai's tools for the deck, the groups, webs, siding, Prep, Present, the World's files, the settings, memory
  and skills; a proposal's Apply (Rust too); Claude's deck law; the dialogs of Siding, Present (Rust's picture and reasons too), the brain (Rust too) and the guide's
  home, tagline and text; a card carried as the deck changes; the phone's answers, starts, schedules and swarm.
- **Sound, and why**: a World file being typed is refused to Ai, and one changed since it read it; memory is merged by entry; the guide's editors compare what they
  began from under the book's lock; a setting is set on the settings as they are (B427, B636); a drop looks whether the deck is the one it was lifted from; the
  phone signs what it showed, and the desk compares it; a presentation's edits go onto the one open, and Ai's batch is a step of its own.
- **Smaller, and left**, a line each:
  - A proposal's card does not say that the deck changed since it was made. Apply works on the deck as it is, and says what no longer fits.
  - `skill_manage` with `create` writes over a skill of Ai's own that the person edited. A Fine Tuning run's review shows it; a chat does not.
  - In Kotlin a picture being framed goes back to its first crop when Ai changes that same picture.
  - Ai's `set_siding_plan` replaces a turn's plan whole, as it is meant to, and has no Undo.
- **The second half** (the playbook, the rubric, a crew's review, seminars): B1345 in both and B1346 in Kotlin, each with a test that failed first. They were
  B1334 and B1335 until 8edaa6fb7. B1333 is the undo above, open.
  - Sound: a crew's Undo takes back one write, reads the file or the playbook as it is then, and leaves what changed since; a write is decided once, under one lock.
    A change that Sleep proposes looks whether the brain is as it was when it was worked out. A seminar has one writer, and one deleted is not written again.
  - Left: a crew's Undo and Sleep's Keep read and write the playbook on threads of their own in Kotlin, with no lock shared with Ai's tool. The gap is the
    length of a file's write, and I could not make it happen by a test.
- **B1333, how small** (62 in LATER): the words of each step taken back are in the history already (`history()`), so saying them is a few lines in each app and one fixture.
  Whose step it was is written down nowhere: an author on each entry of the history, set where Ai's tools and Claude's change the deck. To stop before a step of
  the person's, the tool needs a word for "the person asked for that", which moves the catalogue's fixtures and the prompt.
- **Not read**: Heavy Swarm's drafts under two hands. The duel's table and the Lounge are r712's and hunt/duel's.

## 28 December, evening: Heavy Swarm under two hands, and a night that goes on by itself

- **Read whole, both apps**: Heavy Swarm's drafts where the person, Claude, the phone, the advisor and a unit act on one draft or one
  playbook at once. Found and mended: B1366 (an edit made while a Keep is checked), B1367 (Rust), B1368 (the 30-day law asked again at a
  decision's turn), B1369 (a deleted deck's playbook begun again).
- **The pause at twenty drafts is gone, and `Rests` came with it** (X.md §5.4, §7.5; DECISIONS). What decides is pure
  (`core/ai/swarm/Rests.kt`, `ai/swarm/rests.rs`, lane `swarm-rate`); what acts on it is `SwarmScheduler.restTurn` and `tick.rs`.
- **B1378**: a connection that refuses a unit is passed over; one that refused the same unit since the last *Go on* is no other to go to.
- **Left as it is, on purpose**: two lines with the same cards count as one though they begin from other hands (`needs`), and an entry
  without cards is compared by its title alone. By title and body together, a unit that words its body anew each time would never rest,
  and that costs money; what rests wrongly is told and wakes on a mark. Looking at `needs` for a line is right, and moves the fixture.
- **The operator's side of what was joined since the 24th**: no new tool, action or setting goes past the target lock, the 30-day law or
  `Reach`. `PRESENT_RECORD` is the person's alone, `lounge.address` is refused, a crew's undo by Claude takes only writes that wait.
  B1368 was the one gap.
- **`Sleep::write`** saves the playbook first. No change of a sleep's writes it together with the guide or the ledger today, so its
  "nothing was written" was never false; it is a matter of order.

## 30 December: entry 130, Claude's seat (built before the switch, joined after it)

Begun again from 78dc1dadc1. Nothing new is stored; Rust alone.

- **Turns** (`operator/claude_channel.rs`, `stands_still`): no limit on how many. Three steps that left no more kept than the most before
  them stop a thread; a turn that brought no answer is a step (its `ai_turn_end` carries `changes` now). What counts as moving is the
  crew's writes kept (`kept_work`): entry 127's own count takes its place in `Center::stamped`, when its form is read. 40 a day, 6 an
  hour from one conversation, the pauses on spend and the lock are as they were.
- **The inbox**: kind `campaign`, told by `Swarms::tells` and by a pause's or an end's line.
- **Held questions** (`operator/held_questions.rs`, over 126's form at a3a8e9ff5e, whose five commits lie before these): kind `question`, as
  the crews' own. `tray::keep` in neue-pages says what changed in a tray written on this device (held, answered, taken back, a yes that
  lapsed, dropped) to `AtDesk::questions`. The claim is quoted; that whoever asks had read outside is said. What Claude asked itself (the
  tray's asker `claude`, `tools/questions.rs`) is told only when it is answered. What came by a sync is told nobody, and is in
  `desk_decisions` (kind `question`), which reads the trays. Claude reads kai's own words with `held_questions`, and answers nothing.
  Critic A's yes at 089e8d7948, and its shoulds after it: the lines come in the order of the presses (one queue in `Center`), a yes that could
  not be carried out or undone is told, and `desk_decisions` and a no's line say that nothing checks Claude's calls against an answer.
  Later: an answer a sync brings to a question open here, told in one line (most of kai's may come from the phone).
  Not held by the 30-day law: a deed Claude makes with another tool after kai's no to it. No kind of deed exists yet; the first one's owner
  can ask the tray by its key. `ai-words` differs by 126's own commits, and is r67c's to write.
- **The rules** (`operator/campaign_seat.rs`): whose a line of a campaign's log is, by its words; what the 30-day law holds of it. Claude's
  own are led by `operator_words::LEAD`. `desk_decisions` lists them (kind `campaign`).
- **`desk_campaign`** (`operate/campaign.rs`, `desk::CampaignRuns`, `neue-runs/src/desk_crews.rs`), and **`desk_crew` say**
  (`Crews::claude_says`), whose note a root is told of by `Policy::claudes_note`.
- **Decided on the way, the smaller choice each time**: Claude may always pause; it ends nothing for good that kai started or went on with
  within thirty days; no start where kai ended one; no Go on for a campaign of another desk or a backup; no WRONG; no order chosen by
  Claude, so a start is refused where any connection the panel's own orders would ask is Codex.
- **Known and left**: a root that waits for its agents reads a note as that wait ends (thirty minutes at most), since waking it is the
  orchestrator's own (127). A note to a task that ends unread is not told; to a root it is.
- **After critic A's reading**: kai's pause stands against an end and a new start too; a mark or a Go on led as Claude's wakes no part that
  rests (`rests.rs`, `last`); one Go on in six hours after a pause since nobody could do the work. With its yes at 89c5c90b43, three more:
  no start on a deck for six hours after Claude's own end; kai's last word is read over all of a deck's campaigns; kai's pause over one of
  the app's is told in the inbox.
- **Weighed with critic A, and left**: Codex is looked for as a campaign starts or goes on, and one added later is kai's own click; a note
  or a brief into a crew kept from outside words may carry what Claude read, as it may into any crew kai starts.
- **Goals** (`operator/goal_seat.rs`, over 127's record), after hunt/ai's fourteen commits 84eea15e81 to 3331fb28a0, laid here by cherry-pick
  behind r67c's five, and its three more, 3253ecadc8, feb71ec695 and 05a05e90d4, behind 7d089d63fb. `desk_goal`: read, set, say, drop, again (`operate/goal.rs`, `goals::changed_at_the_desk` on the window's thread). Refused:
  whatever kai set or ended, in other letters too; the app's own said otherwise; every goal that is reached or met, for only kai calls one
  done. Eight of Claude's open a deck; one that did not move is taken up again once in six hours. A measure of Ai's stays Ai's. What came from
  outside the app is not told to Claude, only that it is there. `goal` through `desk_ai_tool` is refused.
- **After critic A's first reading of the goals** (7b95584c73): a goal that was worked on since it was taken up is taken up again once in six
  hours, whoever put it aside; by a measure of Claude's, as of Ai's, only what is found after it counts (`judge::from_its_measure`, 127's file); a
  word put to what kai put aside is the same goal (`asking::within`, 126's, public for it); one of the app's that Claude put aside comes back
  with another list (`judge::looked_at`); other words for a goal something was proven for need a measure too. A run that has the goal hears its
  new words (`goals::changed_at_the_desk` writes the swarm's `goal.json`).
- **Set here** (`ai/goal/asked.rs`, `ai/run/goals.json`: no sync, no backup): the local proof 127 asks of whoever sets a goal with no run begun.
  129 can write the person's there too.
- **Told**: kind `goal`, from `goals::judges`, as a goal is dropped, reached or met, and when a run found nothing left. `desk_decisions` lists
  what somebody set and what is over. **What moves** (`Crews::moved`): writes kept, and what the conversation proved of its deck's goals.
- **For whoever joins the three**: 126 and 127 both wrote `outside_of`/`outside_here` in `tools/policy.rs` (one is kept here), and
  `question_of` hands `claim_deck` the call since 127. The commits between build only from 519402f454 on.
- **Red until 126's kept answers are written, and by no commit yet** (r67c's note: "written with the last commit"; none stood on
  its branch at f37ea82960): the lanes `ai-words`, `ai-catalogue`, `ai-tiers` and `crew-claims`, three of `neue-pages --test tools`
  (`memory_and_the_guide`, `courses_seminars_and_usage`, `what_the_others_let_by`), and `crews_played_tests::whole_crews_run_as_kotlin_ran_them`. The last
  compares with Kotlin's own recordings, so no write makes it green: 126 has to leave its two tools and a role's words out of what is compared.
- **Seen red once** under load at 38db3dba2c, then green in nine of nine: `goals_tests::a_swarm_keeps_to_its_deck_whatever_the_person_opens` (127's).

## 31 December: the next jobs (EARLY.md), Rust alone, laid on b3b2d4d0e8

Entry 130 above has critic A's yes to its end; its commits stay in this branch's history, its tree is not in this one. What follows is new, asks no
model, and keeps nothing new in settings, webs, Prep or a deck.

1. **IMPROVEMENTS 108** (0ba24b1118): *Run it here instead* on another computer's schedule: a new one of this desk's from today, the old one
   deleted, by the person's yes to the whole of it alone. Known: the old computer may run it once more until it syncs, and two desks that
   both take it over before they sync have two.
2. **B477** (7b42804d28, answers f02eaf5d8b): what is said under a schedule's report is answered in that conversation, by one that has read the
   report. It carries what the run read outside, so its writes wait for the person's Keep; a deck edited there goes by the person's own tiers.
3. **LATER 36** (ca7a951866, answers 5022beb1a8): *Ask again* where no answer came and *Go on* where one broke off. Neither is offered on
   another connection than the one it was asked on; the words say what to do instead.
4. **LATER 67** (79f8315978): the press over the agents stops the answer with them and says so (*Stop Ai and the agents*); with no answer under
   way it is *Stop the agents*. Kotlin's *Stop all* stops the agents alone.
5. **IMPROVEMENTS 4 and 21** (63b55900f9, answers 5ac4717c04): they held here. After 20 s of nothing the bar says that the microphone hears
   nothing, with a note where it never heard anything; what the speech model writes over quiet is left out, in English alone; a sound with no
   words in it is kept, whatever the setting. *you* or *thank you* said by itself is left out too, as at the duel's microphone.
6. **LATER 55**: not built. 123 (hunt/ai, 46aa7f39bf) has it for a night's run. For any other the same second and a half is still open, and its
   mend is one condition on 123's own lines (`restore`, `night`): after 123 joined.
7. **Mends**: of 108 and B477 after critic A (bb91e984c5): the other computer's name is quoted on the card, which says a paused one is; a
   scheduled run's conversation is never read back by itself, on any device; one carried on from it has its writes wait too. Known: where the
   run's conversation was deleted before it was gone on with on another device, nothing there says what it held.
8. **Entry 130 again**, after rel-security: ef52dd3ad8 and b84534efec, laid on 63726c16d6 and in this branch's history by a merge that takes none
   of its tree. Whoever joins 130 takes both. The log's half stands on this tree as well, for that file is older than 130.

Checked: clippy on the crates touched; stale, coverage and rest_law; neue-runs whole at 79f8315978's code with 5's; the pages' tests named in the
messages to critic A. Not run: the whole parity, neue-pages whole, the mutants, a picture of the new words on a phone's width.
Next: whatever critic A and rel-security say of these; then LATER 55 once 123 has joined.

**Whose yes, 31 December 03:40 UTC**: critic A's to 36, 67, and 4 with 21, read at 08948bc362. Waiting: critic A on 7 and on 5ecd12d4a3 (the log
of decisions); rel-security on 8.
**03:45 UTC**: rel-security's yes to 8 (ef52dd3ad8, b84534efec), by reading. Its COULD, a record's place said as the other names are, is the commit
after 5ecd12d4a3 on this tree alone; critic A reads it with that one.
**03:55 UTC**: critic A's yes to 108 and B477 with bb91e984c5, and to 5ecd12d4a3; B477 joins only on kai's own yes, which is not given. 05225b46dd
(one line after 5ecd12d4a3) was sent to it and not named in its answer. Left for later, with 123: in a conversation that this device did not begin,
one carried on from a conversation that is not there could be taken to hold a report. In hand: nothing.
**04:05 UTC**: critic A's yes to 05225b46dd. Its COULD, the same names in the law's other two refusals, is in the two commits after d420fbf545, which
it asked not to have sent back: three kept answers change, each only by quotation marks. In hand: nothing.

## 31 December, 04:05 UTC on: what the port copied from Kotlin on purpose (IMPROVEMENTS 89 to 92 and 94), laid on 94c84acba4

Each point, read in the Rust code. fixtures/parity is Kotlin's still: where ours differs, the lane gives ours back as Kotlin's by a function that says why.

- **89** first (B16), third (B18), last (B19): mended before. Second (B17): met by nobody, left. **What it had left (B1466), mended**: a lock ("cannot
  Special Summon", "cannot be Normal or Special Summoned", "neither player can", "can only") is no Special Summon, 3175e1ae7f; an archetype in the possessive
  and between two apostrophes, 680b782747. No real pool was counted: none is reachable from here.
- **90** (B44): mended before. A share that is no number has nobody to give it: the Rust app never makes the cursor busy.
- **91** marks (B8, B45) and history (B21): mended before; a flag gives half its sign to a mark still, not worth it. **A move within a section of a card
  that is not in it (B1467), mended**, 206a9a8b37: Ai was told *Nothing changed* with no reason. **A longer name (B1468), mended**, d63f1d828a: whole words
  (B20) still found "Reed Otter" in a step that names "Old Reed Otter Pup".
- **92** (B15): mended before; every way a deck changes goes through `follow_selection`. **94** (B4, B14): mended before.
- **Seen and not touched (for B1469, if it is wanted)**: "If this card is Normal or Special Summoned: …" counts as Special Summoning, in both apps. That is
  many more cards than the locks, and it changes what the filter finds enough for kai to be asked.

**The second part (IMPROVEMENTS 28, 24, 27 and 14), 05:15 UTC**:

- **28**, 04d84391fb: `desk_action` runs a palette command that is no action by its words, and names the nearest where it has none. One that is an action is
  sent to its name, where the lock and the law know it; one that may ask a model is refused while Codex is connected.
- **24**: a note as the app starts, at the third crash of a kind in a day and then once a day, read off the journal with nothing new stored; it stands with
  the note of the last crash and that one's *Copy report*. `desk_crashes` says "17 in 42 h, about every 2 h 41 m"; the digest leads with the crashes. **Not
  built: Keep Neue running waiting longer.** Two crashes at the start in a row show the report in place of the app already, and for a slow one,
  every few hours, a wait only makes a night's work stand still.
- **27**: `desk_crashes` with a fingerprint sets up to twenty entries side by side (how long it had run, its memory, the page, what ran); `desk_status` says
  the processor's threads, Windows' commit limit and the screen's rate. No graphics card: the Rust app draws with the processor.
- **14**: closed already by the carrying on (1.3.0). A run with budget left is cued on while its plan has something open, while it has none, or while nothing was
  written. The review pass it also asks for is entry 8, r62-book's.

Where Kotlin answers otherwise, the lane says so by a function of its own (`operator-tools`, `operator-digest`).
**Whole parity**: 0 of 71,714 differ at 3f95212111, the first part; for the second, those two lanes alone.

**05:28 UTC**: critic A's yes to 3175e1ae7f, 680b782747, 206a9a8b37 and d63f1d828a, read at 04d84391fb. Its must on 28 (a palette row that changes a setting passed
round the 30-day law) is mended in the commit before this one: such a row says so (`Command::kais`) and is refused, and `palette_rows` runs every row that says
nothing and finds no setting moved. Waiting for critic A: 28 with that commit, 24 (4764adf0db), 27 (17b05e7a85).

**05:58 UTC**: whole parity at 1267e056a3, both parts: 0 of 71,714 differ. The wrong ports of `effect-kinds`, `card-likeness`, `deck-history` and `operator-digest`:
58 of 59 caught; the one that slipped through came of 3175e1ae7f, whose new rule did an old one's work as well. Mended in the commit before this
one: 6 of 6 in that lane. In hand: nothing.

**06:00 UTC**: critic A's yes to 28 (04d84391fb with 9fe9dbae21), 24 (4764adf0db) and 27 (17b05e7a85). After its reading came 9685c49fe9, above, and the note's way
to the diagnostics in Settings' own words. **For the lead**: B1466 to B1468 are used, B1469 is free or kai's question on "If this card is Special Summoned";
and actions that change a setting (`TOGGLE_THEME`, for one) pass by the 30-day law in both apps, as they did before: a row for LATER.

## 31 December, 06:05 UTC on: LATER 55, 70 and 71, laid on hunt/ai's 30ddab1497 (127 with 123)

- **55** held for every run but Overnight. b646293dfb: the crew's log says already that the app closed on its root (`crew_clock::CLOSED`), so nothing new is
  stored. A run that goes on after a restart is asked what comes next, as it would have been; one that waits for the person is not over while a
  part or its plan is open, so what they say there goes on under its budget. Nobody tells the person of the second; the crew's list shows it.
- **70**, 31907f4d39: that no unit begins without cards was mended before (5080d2d0ce, `a_campaign_waits_for_the_cards`). New: after five minutes with none the person
  is told, once, what brings them.
- **71** held. The commit before this one: a cost names its unit (`unit`, a field the log has), and a part whose unit was paid for and then given up counts as a
  try, three in all. One nobody took still counts for none.
Seen red without the change: 55 and 71; 70's words are new.

**06:50 UTC**: critic A's yes to 9685c49fe9 and b87afafbc3. Checked for the three: neue-ai's swarm (86), crews and crew_rest, neue-runs whole: 213 pass and one falls,
`whole_crews_run_as_kotlin_ran_them`, in the same seven places as on 30ddab1497 itself: it leaves 126's files out by name, and 126 is not under it. With critic
A since then. **For the joining**: improve/a's `journal_law.rs` (75259d35d5) wants a line for `again` in `crash_again.rs` and in neue-host's `crash.rs`, and for `of` and
`crashes` in `operator_digest.rs`: crashes alone, never the guard's word.

**07:00 UTC**: critic A's yes to 55 (b646293dfb), 70 (31907f4d39) and 71 (5122ea2884). Its two suggestions are done: a run that waits for the person after a restart
says so, in one quiet note and to Claude, in place of "taken up again" (the commit before this one, read by nobody yet); and 70's test was seen red with its words taken
out. In hand: nothing.
**06:57 UTC**: critic A's yes to 060bc0a1fe. Nothing of this branch waits to be read.

## 31 December, 07:29 UTC: an evening on the joined tree (b3ccb0b601), with a model of the test's own

The branch is laid anew on it. Four things that are each right alone and odd together; the lead has them and gives the numbers. Nothing of them is mended.
- **A crash's note is put away by the night that goes on.** Closed by force under an Overnight run, opened, another chat on show: the crash's note, with its *Copy report*, is
  replaced within 20 ms by "The swarm in … goes on", and the button is gone. `apart.rs` says it with `app.note`, which puts away one that is to stay;
  `notes.beside` keeps it. The same for "has ended" there, "asks you something" (`tools/mod.rs`) and `Wish::Note` (`hears.rs`).
- **Why a swarm stopped is put away by "has ended".** A run of one minute, beside the panel: "The swarm stopped: Its budget of 1 minutes is spent." and, as soon as its
  last round is over (2.6 s here), "has ended: its answer is in that conversation" in its place.
- **A swarm that asks beside the panel is said for six seconds and then nowhere.** After that the window says "Ai, idle" and nothing on the panel tells of the question;
  Overnight goes on without an answer after ten minutes. In the panel the same question says "waiting on you".
- **One change, on a proposal's card and in the tray.** Proposed in the chat and held as a question, in either order: a No in the tray leaves the card with
  Apply and not a word of the No, also once its conversation is opened again; *Not now* on the card leaves the question asking. Apply does settle both.

Sound: a question asked as the app closed is on show once after the restart; what the chat's Keep decides goes from an open tray; a yes in the tray cannot be undone twice; a
deleted conversation's write is still asked about, and a No takes it out; a night and a schedule missed while the app was shut are taken up at one opening, each once.
The second, the fourth and the fifth are tests now (`proving_tests/one_evening_tests.rs`); the two of the tray were seen red with the tray's own rules taken out, the third when a schedule was
begun before the launch was over, which the app never does. Run: those and all of `proving_tests` (24), clippy on neue-runs, `stale` and `rest_law`. Not run: the
rest of neue-runs, parity, Windows, a Mac, a phone. Not played: a campaign's Keep and Undo by its journal, and the phone's answers. Nobody has read the tests.

## 31 December, 08:26 UTC: the evening's four are mended (B1497, B1498, B1499, and 126 with itself), on b3ccb0b601

6fe52b097d and the commit of this note. Each was seen red without the mend; the tests are `proving_tests/one_evening_tests.rs`.
- **B1497**: `App::note` no longer puts away a note that is to stay: both are said, with the press of the one that stays, and nothing is said twice.
  *The line has it*: the note about keys that cannot be opened, with *Begin anew*, goes at the next note of any kind.
- **B1498**: the note of a swarm let go of beside the panel says why it stopped, where it stopped short. *Not in the line*: nothing goes on beside the panel there.
- **B1499**: what a swarm asks beside the panel is counted in the one line that opens *Your yes or no* and in the word beside the face, and stands in that window beneath
  the rest, with *Answer it there*. With the panel closed it goes before a night's report, for the night waits ten minutes only. A phone is not told of it. *Not in the line.*
- **126 with itself**: a No in the tray is on the card ("You said no", "That is this very change"), which offers *Apply all the same* and no *Not now*; the no taken back, the card is as it
  was. *Not now* on the card leaves no question of that change waiting. It is put down as settled there and **not as a no**: "never asked again" is more than those words say.
  *Not in the line*: it has no tray.

Checked: `proving_tests` (28), clippy on neue-pages and neue-runs, neue-pages' `tray`, `ai_*`, `seams`, `names_told`, `every_press`, `palette_rows`, `phone` and own tests, neue-host's `window` and `guard`, `stale`,
`coverage`, `rest_law`. **Red on b3ccb0b601 itself, the same without this work**: `whole_crews_run_as_kotlin_ran_them` (answered by 1f5dc1a48b), Claude hearing of the tray (0e8e4e05c5), `crews_law` (answered later there),
`builder_asked` (8 of 26 scripts, the arrows' choice), `ai_shots`, `ai_setup_shots` and lint's `what_was_refused_is_read_whole_before_it_is_written`: of these four I do not know whether they are answered. Not run: the rest of neue-pages,
parity, Windows, a Mac, a phone. No picture was made of the new rows.

**08:27 UTC**, the lead's word: *Not now* settles the question and is no no; B1497 waits for after the switch with the rest. **For LATER: a phone is not told what a swarm asks beside
the panel** (B1499's other half). It is more than a line. The desk's feed has two lists, `questions` (what the crews wait for) and `asks` (the tray's), and each is answered by a signed yes or
no over the print of what was shown. A question of `ask_user` has choices or the person's own words for its answer: it needs a kind of its own in the feed (`remote_feed.rs`, which older phones must
read past), a signed message with the words in it (`remote_messages.rs`), the desk's check that it still asks that (`desk.rs`, `apply`), its row on the phone's page and its
prompt, and its notice (`remote_notices.rs`). Shown and not answerable would be less: the desk would have to be asked for what it holds in the window
(`apart::asks`), as the tray's are, and the phone would say *Answer it at your desk*. By reading alone; nothing of it is built.

**08:44 UTC**: critic A's yes to 5e3d25e4eb, B1498, B1499 and 126 with itself; one MUST on B1497, done in the commit of this note. What passes stands beside a note that is to stay for its own time, the newest
alone, and the staying one keeps its words, its press and its time. Three tests in `shell/notes.rs`, seen red with the words joined for good. Waits to be read again.

## 31 December, 15:41 UTC: docs/harness/NEXT.md's row, on the joined tree 3903b9609f

Critic A had said yes to the evening's four (08:53 UTC); they are in this tree. Of the nine IMPROVEMENTS none is left that is both open and ours to build:
- **33 done.** Speaking was held by a test; starting a crew was right and held by none, and is now (seen red with the box emptied).
- **40 done.** The table's cues carry "app:duel" (`cue.rs`), and what kai asks there carries nothing; `table_tests` hold both. The misplay finder reads the duel's log, where who moved stands on each entry.
- **11 done as far as it can be.** `desk_wait` holds until the app has something to say (crew's end, stall, crash, question, Ai's own word). The webhook cannot be built: `watch_url`'s secret is sealed for
  the artifact service, so the app could not sign, and it would send to an address Claude names.
- **30** is a habit for pages of review, and nothing of the app's.
- **3, half done.** An Overnight run waits for its provider, asks again every twenty minutes and goes on, up to a day (`waits_out`). Not: a week's limit, which is longer, nor any other
  preset, which ends. **Waits for kai**: another connection for the orchestrator is another account that pays. And nobody has a real capture of a plan's week used up.
- **2 holds, waits for kai.** All of `ai.connections` is refused to Claude. It would let Claude change `model` and `effort` of a connection that is there, all else the same to the byte; a dearer model costs more.
- **7 holds, waits for kai.** Settings says nothing of where Claude's asking is turned off. It would say it, in one line, and `desk_note` alone would no longer be marked as destroying something.
- **15 holds, waits for kai.** Only kai's click publishes. It would let that click name a time, with a cancel, the app open at it; `SiteLawTest`'s rule gives way by that much.
- **37 holds, and I let it wait too.** `via: "app"` installs with no look whether the new one starts and no way back, at an hour when nobody may be there. That is more than Claude may do today. What it was for, a fault in the
  installed script, is met by kai's own Update as before.
- **LATER 62 is built** (322a90164f): Ai's undo says each step and whose, and stops before the person's; `ais_undo_stops_before_a_step_of_the_persons` passes. Its row in LATER.md still reads as open.

Run: those tests, `claude_tests` (22), `one_evening` (8), clippy on neue-runs, `crews_law`. Nothing else, for nothing else changed. In hand: nothing.

**16:20 UTC**: `docs/rust/start/unnamed.txt`, lines 512 to 815, read for the lead (3697168796): nothing there is missing from Rust, 94 reasons mended, and B1465 is told wrongly (Kotlin does not
name a held control either). **B1236 in Rust**, the commit before this note: a "(from ...)" copy goes out in the very sync that makes it, and a deletion of it stands against the same copy the
other device made. Seen red without either half. Sync's tests of neue-pages (154), `sync_apart`, `critic_apart`, `sync_ahead`, lanes `sync-plan` and `sync-engine` (670 cases, 0 differ), clippy, `stale`, `coverage`.
Not run: `day_five.py` with a Kotlin device. Beside one of the old app the first half holds by itself, but a copy deleted before that device has sent its own comes back once, as before: it is told of no other way.

**16:50 UTC, the note of the day**: every small mistake in neue-core's `ai/remote` (b74a14954f), whole files and not the changed lines alone.

- 986 tried; 3 do not compile. The five lanes caught 846, `questions.rs` 62 of the rest, and the new tests 40. **35 get through and change nothing**: a search from the other end of a
  list that has no doubles, a default in place of the same default, a blank test on words already trimmed, a nonce past its time that `consume` refuses anyway.
- **No fault in what ships.** Held now: the exact words and bytes a phone signs for a yes, a no and several at once; that no name in a list holds a line break; that what is too long for a
  phone has no print to sign; a Start good to the end of its day; the door forgetting an address, and a place, once its connection has ended.
- `run.py build --base 4b825dc642cb6eb9a060e54bf8d69288fbee4904 <path>` (git's empty tree) takes whole files. `remote_signed.rs` cannot judge in that build: it reads the source, which the tool rewrites.
- Run: `remote_edges` (5), the two tests in the files, clippy on neue-core, fmt, `stale`, `coverage`, `rest_law`. No lane was asked again: no line that ships changed.
- **In hand: nothing.** Critic A has f252ed4727 (B1236), 0dea1523b1 and b74a14954f to read.

**17:24 UTC**: laid on the line's tip 435d3e8160. What was only on my branch is not in this tree: f252ed4727 (B1236, **no** from critic A for its second half), b74a14954f (tests of `ai/remote`) and 0dea1523b1
(a test, critic A's yes). They stand in the branch's history, to be taken one at a time.

- **B1550 is built** (the commit after this note): Ai World follows, Typing, Python in Ai World, Python to run, as Kotlin's `WorldSettings` (`settings/world.rs`). `not_here` and `ABSENT` are gone.
  A Python is looked for away from the window when the topic opens and when the path or the switch changes; the path is kept at Enter. A test counts who writes `world.python`: this row and the setup.
- *Remote*, *Agents' models* and *Schedules* now stand only where the app holds what runs them, as Kotlin's `hasRemoteSettings` and `crews.here` have it. In the app they always do on a computer.
- **Next, as the lead has it**: picks 8, 15 (its first three), 14 (B1469) and 22 (LATER 78); B1528, the slow clicker; B1236's first half alone with critic A's probes; then b74a14954f again.

**18:30 UTC**: laid on the joined tree 7a9864973a. **B1550 has the yes of both its readers** at 69afad00cb, on the line's tip; be96d5b8b9 is the same on the joined tree, its conflicts with
"What is weak" settled (`neue-lanes/tests/settings_pins.rs` is gone there, and stays so).

- **8 and the first three of 15**: in the joined tree, with my words; nothing to build.
- **14, B1469**: 2a5262fc91. A card that only waits for a Special Summon is not one that makes one: "if", "when", "each time", "while" or "after", and then "is ... Special Summoned" or "your opponent Special
  Summons" before the next comma, colon or stop. A Special Summoned monster that is only named ("target 1 Special Summoned monster") is still found. Whole parity: 0 of 71,714 differ.
- **22, LATER 78**: 84cf62241e, by the instruction alone, with no switch.
- **B1528 is no fault, and the 500 ms were my mistake**: Compose 1.11.1 counts the clicks in a field by `doubleTapTimeoutMillis`, which its desktop leaves at 300 (read in the published jar; its 500 is the
  long press). Ours is the same. The row can go.
- **B1550's test** of who allows Python, as critic A and rel-security asked: a09b33f4ea counts every naming of the field, a file at a time; both their ways round it are red.
- **B1236, its first half alone**: the commit before this one. Critic A was right on both: a third device kept a deck of its own, and a backup put back was taken away. Their probes are tests, red with the second half.
- b74a14954f (yes) is here as 0a6f18623c.

**19:40 UTC, the note of the day** (it stands for the one of 16:50): critic A's yes to 459e529fa9, a09b33f4ea, 2a5262fc91 and 84cf62241e. What it asked besides is 03a254ab9f and df1f0a32ac.

- **28, IMPROVEMENTS 2**: a89befdf0f. `{"ai":{"connections":{"<id>":{"model":"..."}}}}`, by the connection's id and never as the list: `desk_prefs` leaves the addresses out, so that a list sent back whole would
  take them away. Anything else beside it refuses the whole patch. A connection has no effort of its own: that is `ai.effort`, which a patch could change before. A model is one word, no flag, nothing with `..`.
  What is kept of it (`operator/settings.json`) names the model alone, never the address. The 30-day law holds a connection at a time.
- **29, IMPROVEMENTS 7**: cf61a4e7ec. By the protocol a tool that says nothing of itself is one that destroys, so `desk_note` says `destructiveHint: false`; whether the Claude app asks less for it, only the app shows.
  The line stands under *On claude.ai*: `r68a/on-claude-ai.png` beside this page, on a made-up address. *Always allow* and *Tool permissions* are the words of claude.com/docs/connectors/getting-started, read today.
- Run: neue-operator whole, `connection_model`, `ai_servers`, `kotlins_faults`, the settings' tests, `stale`, `coverage`, clippy on the four crates, whole parity 0 of 71,714. Six planted mistakes in 28 and 29, each red.
- Not run: Windows, Mac, Android, neue-pages whole; no Claude app was connected.
- **Both wait for critic A, and 28 for rel-security; 29's picture for the lead. In hand: nothing.**

**19:55 UTC, the hunt: files, the system and letters**, against what Java does by itself. Told to the lead in one message, nothing mended, no numbers taken.

- Tried here on Linux: a file with a second name on the disk is refused, an art pack that is a zip64 is refused; Kotlin reads both.
- Read only: a sync folder on a network drive on a Mac (`sync_all` has no fallback); APPDATA on a share on Windows; a saved PDF is not opened afterwards; `.jfif`, `.bmp` and `.gif` are not shown
  in the picture dialog; Linux's dialogs hide capital endings; a few small ones.
- The same: 19 time zones at 8,102 moments each, names of files in other letters, zips of the Mac, letters of other scripts in the app's and the slides' fonts.
- Not looked at: a drive full or gone, OneDrive, long paths and the clipboard on a real Windows or Mac.
- **In hand: nothing, until the lead gives numbers.**

**20:15 UTC, for 1.90.3**, on the line's tip a8be053e65, whose tree is laid under this branch (03f1f09c6f):

- **B1599**, 45003449a4: every wait for the disk goes by one door, `neue_profile::settled`; where the full wait is refused with ENOTSUP, EOPNOTSUPP, EINVAL or ENOTTY, a plain `fsync`. A test makes a
  drive refuse, another finds a file that waits by another way. Clippy for `aarch64-apple-darwin` on neue-profile alone; **no Mac and no network drive was tried**.
- **B1600**, 458aedb3bd: `.jfif` and `.jpe` wherever `.jpg` is, and on Linux capitals too, in the desk's dialogs and for a copied file; an art file by such a name is handed on as `.jpg`. A drop asks no name of a
  picture. Mixed letters (`Deck.Ydk`) are still not shown on Linux. No dialog was opened.
- Run: neue-profile, neue-store and neue-sound whole, neue-host's `system`, neue-app's `system`, `stale`, `coverage`, `rest_law`, clippy on what was touched. Planted mistakes, each red.
- Not run: Windows, Mac, Android, parity, neue-ai and neue-pages.
- **Reader: hunt/platform. In hand: nothing.**

**20:20 UTC**: critic A's yes to a89befdf0f, cf61a4e7ec and 03a254ab9f. Its *not yet* to df1f0a32ac is mended by the commit before this one: the trainer's five files may name a world in one way alone, to read
where its Python is. The branch's tree is the joined one again; the two for 1.90.3 are taken by their hashes.

**20:35 UTC**: critic A's yes to 4560e231d9, and with it to df1f0a32ac (never that one alone). rel-security's yes to a89befdf0f by reading, with one thing before it joins, which is the commit before this
one: a model that reads the web by itself is refused where the present one does not. hunt/platform's yes to B1599 and B1600. For later, small: `rustix::fs::fsync` in `neue_profile::settled` does not ask
again after EINTR, as `sync_all` does.

**21:05 UTC**: B1599 and B1600 are in 1.90.3; rel-security's yes to d3b4dec9d9. Read for after the switch, a yes to each: 5ee2b3a50c (B1625), b6af94f5a1, and a06c0ea105 with 546b1fe2ea, which mends its test. Each run
here, and the first two seen to fall with their mend taken out. B1601's page is `r68a/on-a-share.md` beside this one; nothing of it is built. **In hand: nothing.**

**21:10 UTC, B1601**: fcb8bf608a says the refusal in plain words, for the joined tree. The trial is the commit before this one, `tools/rewrite/on-a-share.py`; its job is text beside this page
(`r68a/rust-on-a-share.yml.txt`), for the lead to put in and start. Tried with a plain folder on Linux alone (`--pretend`): the lines that make a share have never run. What Offline Files does to a person, and
what a file for each computer could say of it afterwards, is in `r68a/on-a-share.md`. **In hand: nothing.**

**21:26 UTC**: critic A's yes to fcb8bf608a, and its *not yet* to 5fa3be33c2, all of it right. Mended by the commit before this one: it takes down only what is its own, each step by itself; a rename in two steps is found (a fourth
planted fault), a save that never goes through is one that does not hold, and a second program that gets the folder fails the run. The page now asks for the folder held anew after a cut, and for the
file of each computer with the opening. The lines that make a share have still never run.
The lead has decided the terms of the opening (31 December); it waits until after the week, and the trial until critic A says yes to 307796496e.

**21:50 UTC**: critic A's second reading: three small things, mended in the commit before this one, on which its yes was given beforehand. Nothing of the share itself has run.

**1 January, 00:50 UTC**: the share's trial ran once, run 53063872886, green; what it said, and what it did not ask, is in `r68a/on-a-share.md`. The change to `windows-letters.yml` (d27f058813) is for that trial alone and is never joined.
The run after it is written, for critic A to read; nothing of it has run but `--pretend`.
Critic A's yes to 8bdb631059; its three shoulds and two coulds are the commit before this one.

**1 January, 01:36 UTC**: the share's second run, 53068945984, is red by its script alone: no share was made, so it tried nothing. The mend is the commit before this one.

**1 January, 02:10 UTC**: the third start, 53069997573, tried all but the cut for a moment; `r68a/on-a-share.md` tells it. The script's two mends are the commit before this one, and have not run on Windows.

**1 January, 03:35 UTC**: the share's last run, 53080813576, is green. It corrects what this page's 02:10 and the page on the share said of the lock after a cut: the server still had it. What no run asked is at the end of that part of
`r68a/on-a-share.md`. **In hand: nothing.**

**1 January, 09:30 UTC**: laid on the joined tree 8a6c809e28 (reviewer B's yes to be3e354954 and b9b04255ea). **B1601 is being built**, by `r68a/opening-on-a-share.md` and in its order: the line and its doors e478f28b67; the library's
hook 7bf9b63112 and the beat 804ea19719, with critic A's must in db2ef21a7b; the files of `open/` 48fa9d5b0c, the backup on this computer 91cb71e121 and the start 82eba7d6d2. Where a word of the form became something else:

- **The question stands in a window of Neue's own** (`neue_host::question`). The system's box has no words of ours on its buttons, or the program needs a part of Windows named in its file, without which it would not start at all.
- **Nobody there** is said by a word after the program's name, `--kept-running`, which the keeper's script gives on a share and nowhere else.
- **The data folder is opened in one place of the app** (`folder.rs`): the card pool and the pictures opened it once more, and on a share that one would never have been held.
- **What writes by a path** asks `file_to_write`, or writes on this computer's own side (`of_this_computer`); `neue-lanes --test share_law` reads the sources for it and names the twelve files that do neither, with why.
- **Left as it is, and said here**: a World's Python and the Mapper's training write some files of their own by themselves for as long as they run, also once the line is cut; they are files of that run alone. Two spellings of one server
  (its name and its number) are two folders to this computer: a second set of backups, and one question more than is needed.

**1 January, 11:30 UTC**: critic A's yes to steps 1 and 2 (e478f28b67, 7bf9b63112, 804ea19719 with db2ef21a7b, d8a41f774b and 6804054ea2, only together), and to the order and the build of 3 to 5 with two musts; they and the shoulds are
39d6b2cb42. Whole crates run at 8610c3af1e: operator, profile, store, host, app, ai, takes, sound, prior, and neue-pages to `recheck`, 0 failed; the rest of neue-pages and neue-runs not run to their end. **For kai to see before any of it is joined**:
the question ([share-question.png](r68a/share-question.png)), and the two windows that wait, whose words are in `neue_core::files::open_there`. Still to do: a line in Settings that says where the copies on this computer lie, once kai has seen it.
**The trial by two computers** is written (`tools/rewrite/two-on-a-share.py`, its job `r68a/rust-two-on-a-share.yml.txt`) and not yet pushed: nothing of it has run. Before it come B1690 to B1693, by the lead's word of 09:19 UTC.

**1 January, 12:07 UTC**: this branch stands on the second tree, 7a5a5203c5, with B1601 laid on it (07c994e8a3). **B1690 to B1693** are dbb3340455, e1777330d0, b464fe67a3 and b4829a0d6c; reviewer B's yes to all four, 11:58 UTC. **The trial by two computers** is the commit
after this page's last: `tools/rewrite/two-on-a-share.py`, with the app's part in `neue-host/tests/two_on_a_share.rs`. Here, with a plain folder and programs that are told that their line is cut, all of it holds and both planted faults
are found. On Windows nothing of it has run: the lines that make the shares, cut one session and send a program to sleep are by reading alone. **For the lead**: its job is `r68a/rust-two-on-a-share.yml.txt`, some twenty
minutes after the build, on windows-latest, once critic A has read it.

## A Claude who has never seen Neue (1 January 2027)

[The page](r68a/a-stranger-at-the-desk.md): ten things asked of the operator with its tools' words alone, B1766 to B1771 and B1800, and what each call was before and after.
The trial of two computers on a share (`tools/rewrite/two-on-a-share.py`) has held with `--pretend` and has run on no Windows: its job is not laid in any workflow, and
waits for kai's word. What it still wants is that run.

### Two hands on one deck (B1844 to B1848, B1859, B1860, B1894)

`neue-operator/tests/two_hands.rs` lets the person and Claude at the desk loose on one deck, one siding plan, one chapter and one crew's writes, by a seed
(`NEUE_HANDS=<steps>` for a longer run). Claude is refused a step that is not its own, and a change to a deck or a block that is another than the one it last saw; each
refusal is once, with what stands there now. `tools/seen.rs` knows the deck, and it is remembered for the desk and not for each connection.
- Not yet tried under two hands: Shootout's tools.
- History and the note of the person's own Undo (88a08464f8, 364e896bf2) wait for kai: `r68a/history-whose.png`.
- B1800 alone for r710a-sync's tree: `r68a/b1800-alone.patch`. What the app kept by itself and Claude undid still names nobody: older builds go by those words.
- B1707 (r62-book) is not under this branch. Its question to the person about their own words comes after the refusal of B1894, where both are joined.
- Two tests of `neue-pages --test tools` are red for three kept answers, which r710a-sync writes: `decks.json` "turned off" call 10, `learn.json` "a course read" calls 33 and 34.
