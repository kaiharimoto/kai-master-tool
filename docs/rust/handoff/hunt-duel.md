# hunt/duel: bugs in the duel engine and the table

Brief: `docs/harness/briefs/hunt-duel.md`. Numbers B200 to B299; the next free one is **B230**.

- **Found.** B200, B205 to B211 (in both, or in Kotlin alone), B202 and B204 (Rust's, mended with their
  tests), B203 (Rust's, open). B201 and B212 went to the lead by message, as
  FLEET asks of a fault one player could use on another; they are not in the list.
- **Kotlin against Rust, no difference.** `ParityStir` now also makes long walks for `duel-rules`, `duel-log` and `duel-view`
  (160 moves, undone and redone at random), forks along them, tables wandered to at random for the lanes of words and verbs,
  each beside its twin, and strewn tables for the engine, the search, the mapper, the stress tests and the puzzles. CI makes
  0 to 199 of each; tried by hand: 5000-5399 and 10000-10799 of the table's (8,432 cases), 3000-4199 of the rest (3,354).
  One case differed, and it was the exporter: a search key written through a Double loses its bits when they are a NaN's.
- **The real window** runs under Xvfb with `--scene fixtures/ui/builder`; it needs `libxkbcommon-x11-0`, and `xdotool` drives it.
  A storm of keys and drags, the window made 60 by 40 mid-drag and put away with a key held: it goes on, at 0 % at rest.
- **Looked at, nothing found.** Random hands on the table's page (mouse, fingers, keys, lines, verbs, replays, a window of any
  size, 1 by 1 included): about 90 seeds of 350 steps. A guest's messages, made up or spoiled: 2,300. A host's, spoiled: 140
  that read. A duel's file and a replay, spoiled: 160 that read. No panic, the kept file always level with the log, no name a
  seat had not seen.
- **Known and left.** A practice game taken out of Prep by its note's Undo comes back when the app is started again while the
  finished duel still stands on the table. What an Ai's seat of a room remembers of its turn (`RoomAiMemo`) is not lowered when a
  move is taken back.
- **Known and left.** A table that holds one card twice never stops drawing. A damaged file no longer makes one
  (`DuelSetup.sound`); a spoiled message from a host still can.
- **Read, with nothing more found.** The Lounge's rules and server (Kotlin's; no server in Rust yet), Ai at a room's table, the
  match's score, the records and the ledger, the simulated series and their reading.
- **Mended since, a commit each, Kotlin and Rust:** B205, B207, B200 and B208. A Deck laid open at a table of two is mended in Rust alone
  (`pages/duel/look.rs`, `net.rs` `keep_look`): what is owed is read off the log, however the Deck was shut, and a take-back refuses
  to go behind it.
- **R7.10c, the Lounge** (`docs/harness/briefs/r710c.md`), is whole at `49a11f0f1`, on the base `39a44602d` and reviewer A's mends: the door, the tunnel, the desk's side and the page.
  `docs/rust/LOUNGE-PAGE.md` has how the page is built, what CI has to do, what is left out and what was decided.
  B209 and B210 are mended in both; B211 in Rust alone; B213 to B216 and B220 to B225 are Kotlin's.
- **R6.7e, courses, exams, the lab, Test scores' runs and seminars, running** (`docs/harness/briefs/r67e.md`), is here,
  a commit a piece, all seven.
  - *The browser* is R7.2a's (`neue-net/src/browser/`), which was read by the security session, without its `guided.rs`: the
    study itself judges and paces here. What it reads of a page is read between two looks at where the page is, a press is judged
    again with the pointer over it, a page's pictures take the place of those kept before only once the page is known to be the
    course's, and a login that stands on another site is named to the person (`Shown::problem`, a course's note). The browser is
    closed and opened anew once the job that ran is stopped. Kept from the browser written here first: the proof its socket gives
    is checked, and how a program that is no browser is said (`tests/browser_starts.rs`).
  - *A study a step at a time* (`neue-pages/src/study/`, `neue-app/src/study.rs`, `neue-ai/src/connect.rs`). `fixtures/study/`
    holds 14 made-up courses with the pages, the answers and what Kotlin did with them (`StudyFixtureTest`), one of them cut off at
    each of its 35 pages and answers and gone on with by an app opened again; `neue-pages/tests/study.rs` plays the same and leaves
    the same files, tells each step the same and asks for the same pages. `CourseStudies` was given three seams for it (the
    browser, whether there is one, and its waits). Alone in Rust: Pause, Stop and Try now while a job ends, nothing over Codex, the
    held-out replay never told, and every tool of every step asked with misshapen words.
    Found so: B217, mended in both, and in the port alone a Pause that a page still loading did not hear when the browser had
    been opened for the login.
  - *Exams* (`study/exams.rs`): eight more scenes of the fixture (sat, stopped, gone on with, the control, another model set on the
    way, a model that fails, an older version's sitting, nothing to ask). Left: `recheckGuide`, a stale number worked out again in
    the background, which the guide's own reading in Kotlin starts; here such a number is marked stale and stays so.
  - *The replays* (`study/shelf.rs`): the library added to, searched, read, played on the Duel page and taken from.
  - *The lab* (`neue-pages/src/lab/`): `fixtures/lab/` holds six scenes of trials (`LabFixtureTest`, `neue-pages/tests/lab.rs`):
    made and refused, run to their end, judged, read, picked, decided, kept in the guide and undone; stopped, void beside another
    run, out of budget, on a deck that changed; every option of a variant; a price and a model that fails. What the model is sent,
    what the lab answers and every file left are Kotlin's. `lab_law.rs` holds that nothing of Ai's reaches it. Its threads ask the
    window only through one queue, so a trial never waits on a window that closed. Mended in both: B218. Left for their windows
    (R7): the settings' section and the pick's dialog, with the two pages it opens side by side. Left for Claude's door: `desk_lab`.
  - *Test scores' runs* (`neue-ai/src/scores.rs`, `trials.rs`): `fixtures/scores/` holds six scenes of sets, puzzles, the planted
    mistakes and the two trials (`ScoreFixtureTest`, `neue-ai/tests/scores.rs`), what is about real cards by its sum alone;
    every set passes an oracle and fails a guesser. The checker is `Helper::check`, the chat's own. A question's scouts are asked
    one after another, where Kotlin asks them at once: only an item's time differs. The pictures (`neue-pages/src/eval_pictures.rs`)
    are drawn in the app's own faces, where Kotlin takes the system's.
  - *A video* (`neue-pages/src/tools/video.rs`, `neue-app/src/videos.rs`) and *the playbook's series*
    (`neue-pages/src/playbook_series.rs`), which the table's search seat now asks before it reads a deck's lines. Mended in both:
    B219. Whoever wires Test scores to a window begins them with `scores::begin` and sets `Talk::scoring` while they run, which
    the lab waits for; the key's box is asked for by `Talk::video_key_asked`. Not here: a series with a prior of Ai's own code
    (R6.7d), and the puzzles' score by search, which the window works out.
  - *Seminars* (`neue-pages/src/seminars/`): `fixtures/seminars/` (`SeminarFixtureTest`, `neue-pages/tests/seminars.rs`) holds a
    seminar taught step by step (pages, deck edits, cards, groups, two duels with a move taken back) with the same events and the
    same duels kept, six folders an app left behind as it closed, with the same files after, and the words. Alone in Rust, with
    a made-up microphone and voice model: the sound, a pause, a failed write, the app closing, a deck deleted under it, a
    reading that yields, stops, goes on or is made again. `session_readers.rs` is `SessionReadersLawTest`. A microphone that
    stops by itself is said, which Kotlin does not do; the recording's header stands empty until it is converted, as Kotlin's
    does after a crash. `DataRoot::put_in_place` is new, for a sound too long to be held whole. Left for its windows (R7): the
    dialog that begins one, the bar, the list and the viewer; `Ctrl Shift .` and `Ctrl Shift B` stop and mark one already.
    Left for R7.8: a microphone and a voice model (`seminars::ways`), without which the app records what is done and says that
    it has no voice; whoever listens there asks `Seminars::holds_the_microphone` first.
  - *On the base with the panel, the World and the crews* (`fe9810249`): a course's tools have one answerer, the study
    (`study/tools.rs`), asked by the base's own fixture too (`tests/common/studies.rs`). The panel's windows for a study, an exam,
    a seminar and the lab are the base's and still say "Not in this version yet" where they begin one. The memory guard waits for a
    study, an exam, a trial and the playbook's series already (`neue-host/src/guard.rs`); a seminar's line comes with its window.
  - Not here yet: the claims on the crews' board and `studyAsCrew` (R6.7d); a voice model that listens to a video, so one without
    captions waits as it does in Kotlin without the model; a study going on by itself as the app opens, until a panel can show and
    stop it (R7.8b, `Studies::reopen`); the review and the saved copy wait in the app for the panel.
  - *On the base with the crews, Sleep and Heavy Swarm* (`fe032db40`): today's app judges a page and a press as this one does, and
    both run one press script. A player that writes its place in the address is watched to its end, `here` and a turn that is not
    answered are asked once more. The study's page is never brought to the front: that takes the
    keyboard from whoever sits there. What the page itself opened late is closed before a picture instead (behind another, a
    page is drawn once and then no more). The tests
    for the mistakes the review planted are in `study.rs`, `seminars.rs`, `neue-ai/tests/scores.rs`, `lounge_guest.rs` and
    `lounge_desk.rs`.
    `StudyFixtureTest`'s made-up browser was changed to the new `WebSurface` and **not compiled here** (no Android SDK).
- **The host's own Deck laid open at a table of two devices** (`pages/duel/look.rs`, `keep_look`): said in the log, shuffled once it
  is shut, and nothing behind it taken back. Written, tested and read by a reviewer. Today's app does not do it.
  Known of it: words that take from the top (`mill 2`) move the
  cards just seen, and the log tells both players which; a card put on top of the Deck while it is open is shuffled away as it is
  shut, so an effect that searches and then sets a card on top goes by the hand.
- **The guest's page is small again** (`docs/rust/LOUNGE-PAGE.md`, *What is not in it*): the join with the crews had made it 11.9 MB
  as sent. A new page or a dialog asks nothing of anyone; only what the shell itself reaches at every input needs a line.
- **Checked on the last tree.** Clippy over the workspace, `deps`, the pins, `stale`, `coverage`, the lanes `lounge-table`,
  `lounge-rules` and `duel-wire` here and with `ulp.sh`, the five pictures of the Lounge, and `tools/lounge/walk-rust.sh`. Every lane
  answers as Kotlin does. The other crates' tests pass but for `webs_shots`, which was stopped after eight minutes: in a build
  not optimised it fits Shootout's whole model for each picture, and it was as slow before this slice.
  44 mistakes were planted over the slice: 28 were caught at first, 11 more after tests were added for them. Five change nothing
  anybody sees: a held seat and an absence end together; only the host's saves name a library deck; a connection's number is
  never used twice; a refused token is refused again; a seat said again is the same seat.
  Not run: Android's clippy (no NDK on this machine), the browser's build in CI, the whole set of wrong ports.
- **Stopped.** The last pass, over the twins' differences, brought nothing new.
- **Decided.** Maven refuses many requests at once (429): run Gradle again until it has all it needs. A debug build of the
  workspace's tests fills the container's disk: build with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0`.
- **The engine's memo is `Arc`, not `Rc`** (`FxTag.memo`, 24 December), so that a duel's log crosses to the thread that saves it.
  Measured once, not to be again: release `xtask`, the old commit and the new at the same moment on a core each, the cores swapped
  each time, new time over old. `trace-gate`, 50 pairs: median 0.95 (mean 0.98 ± 0.06). The mapper, one bench deck of 500 hands,
  24 pairs: 0.99 (1.02 ± 0.06). `ladder-gate`, 156 games over 200 ms: 0.99 (1.02 ± 0.03), and the 48 at Strong 1.00 (1.02 ± 0.05).
  No slowdown was seen; a machine whose single runs swing by a fifth cannot prove one of 2 %. The lead: leave it.
- **A duel over a bad line** (`neue-pages/tests/duel_line.rs`: two whole apps, a line on the test's own clock;
  `NEUE_LINE_MINUTES=60 … -- --ignored` for as long as it is given). Three faults, each with a test that fails without its mend: a
  Pass on its way answered the next window, which its player had not seen; a link resolved by both at once took the one under it;
  a key pressed again before the answer did the thing twice. Two optional fields mend them, `Intent.seen` (the cursor of the table a
  move was made at, read by `DuelHost.late`) and `Update.heard` (the last move answered, read by `Asked`). The protocol's number
  stays 1, since an app that does not know them skips them:

  | Host | Guest | What happens |
  |---|---|---|
  | new | new | A late Pass or Resolve is refused in a sentence; the same move is not asked twice before it is answered; a guest whose line died is told that its last move may be lost |
  | new | 1.3.5 or older | As in 1.3.5: the guest says no `seen`, so nothing is refused for being late, and does not read `heard` |
  | 1.3.5 or older | new | As in 1.3.5: the host does not read `seen`, and says no `heard`, so the guest holds nothing back |

  `DuelHost.settle` is the new host's alone, whatever the guest: a card Set or activated from the guest's own Deck goes where such a
  card goes. With no room there it is done as it was asked, which says nothing of the card.
- **A line that goes without a goodbye is ended by the system** (B212, `neue-net/src/alive.rs`, Rust alone). Both ends of a table's
  socket, and the Lounge's door, are asked after once they are quiet for 10 seconds, every 5, three times. The other system answers, not
  its app, so an app of any version does. On Linux and Android a word that waits for its answer is held to the same 25 seconds
  (`TCP_USER_TIMEOUT`), since the system asks nothing while it sends again; without it a move made as the lid shuts holds the link
  for a quarter of an hour. Windows is said to give up by itself in that case, and macOS takes minutes; neither was tried here.
  The price: a network gone for longer than 25 seconds now ends the link, and the guest joins again with the same code.
  Behind the tunnel the door's socket is `cloudflared`'s, on this computer, and says nothing of a friend's line.
  `unshare -rn cargo test -p neue-net --test table -- --ignored a_line_gone --nocapture` drops every packet of a link and times it.
- **Open:**
  A take-back followed by another move can bring the cursor back to the number it was, and then a move on its way is not seen to be
  late. It needs the consent of both and a move in between: left.

## A hot-seat, and Ai's seat

- `neue-pages/tests/duel_hot_seat.rs` plays each duel twice by the same keys, presses and lines, the cards of the seat that is not
  looking of one kind in the first and of another in the second. While none of them was seen, the two windows are one to the pixel and
  in every word drawn, read aloud, by the pointer or in a note; and Ai's sixteen tools at the table answer alike, as does the copy of
  the table a script is handed. The seat across acts too while the table is turned to it, and what it leaves behind is held to the
  same. Ai's words are given its own card's name to say. Two ignored tests go on as long as `NEUE_SEAT_MINUTES` says.
- Found: B227, B228, B229.
- **There is no cover between turns, in either app.** *Tab* and the seat's button turn the table at once, so the next hand is on the
  screen before the players have changed places. Nothing is said to be hidden there, so nothing was changed: it would be new, in one
  app or both, and is for kai to want.
- The window's title is the app's name alone, and the duel has no picture of its own to take.
- Not looked at: the panel's own view of the duel's conversation, which shows Ai's words whole to whoever opens it, as in 1.3.5.

## Left for after the switch, because they change what the search plays

- B13 and B97 (`Seen.cut` and its links), B57's "who chooses" (`FxSteps.choose`) and B58's unknown places (`Carry.carried`). Each is a few
  lines, and each may make the app's own player choose another move. That is a new player on the ladder (`LadderPlayers`,
  `SearchVersion`), judged by `LadderQuestion(gate = true)` against the one in use, never a mend put into it.
- Seen beside B29 and not changed, for the same reason: a link put on by hand by a card with no script counts as Spell Speed 2, so an
  effect of Spell Speed 2 may answer a Counter Trap that was put on that way.
- A word this build cannot read is written back by `as_it_came` in Rust, in seven places: the six families of `card_script.rs` and the
  goldfish's board conditions. A new family that keeps such words writes them through it too.

## An evening of whole duels, both apps

- `DuelEveningTest` and `neue-lanes/src/duel_evening/` play the same seeded duels, decks dealt from every reference card, by the
  app's Search, the ladder's greedy player and a wanderer that makes any move it is offered with any answer. Each writes a line a duel.
  Two are the lane `duel-evening`; a thousand are `cargo run --release -p xtask -- duel-gate`, held to the prints of Kotlin's lines
  (`fixtures/duel-evening/prints.txt`), so it needs no Kotlin. `--from 7 --to 7 --logs <folder>` plays one and says each step.
  Kotlin's: `NEUE_EVENING=1-1000 NEUE_EVENING_OUT=<file>`.
- A thousand: every one ended, the longest in turn 70. No card lost or doubled, no chain left standing (but under a cost that took the last life points: duel 517), every kept log tells the same
  duel, and no move offered that no answer could make, but for one that nobody sees: before the opening roll's winner has chosen, the
  engine lists the turn's phases, and the table refuses them.
- `room.rs` and `RoomEvening` play each again at the Lounge's room table: moves taken back and made again, a player or a watcher
  joining again in the middle, four screens each sent only what is theirs. In the same thousand, some 32,000 moves were taken back and
  49,000 screens sent everything again, and nothing was found. Two faults planted in it (a card named that its seat cannot see, a move
  not really taken back) were caught.
- Two more that improve-a planted went by it, so it asks more now: a line sent to a seat names no card of which it sees no copy,
  before the move or after (but a card shown to it, for that moment), and no material stays under a card that has left the field. All
  four stand as wrong ports of the lane.
- `duel_evening/judge.rs` (Rust alone) holds each duel's log to the game's rules without asking the engine: it reads the moves, the table
  they fold to and the cards' scripts. One Normal Summon or Set a turn and one more a grant; Tributes by Level; once a turn used once;
  no Spell Speed 1 on the other's turn or on a chain, and none under the link it answers; no Trap or Quick-Play on the turn it was
  Set; an effect used where its card is; one attack a monster, and what it comes to by the ATK and DEF printed; the turn's card, and
  what an effect draws by its text; the phases in order. Reviewer A planted six mistakes in the engine that went by the recorded lines'
  own checks; each shows by these rules alone. `duel-gate --rules` asks for them alone, and `--write` is refused while one is broken. It
  does not read targets, materials, costs, or what a search finds: those are the lanes' and the prints'.
- `duel-gate --typed --to 100` (`typed.rs`, Rust alone) plays matches of Ai against Ai through `duel_moves` and `duel_act`, as a
  model does, and counts what the table lets by (B1068). It never fails: there it is a choice. A room's log is asked to hold the same
  moves in the same order as the duel it plays again, so what the judge says of one holds of the other.
- What it found: the app's Search can Set a second monster in a turn (B232). And two monsters of equal ATK destroy the attacker alone
  in a match (B1069). The gate lets both by, says how often, and must stop doing so when they are mended (`known` in
  `xtask/src/duel.rs`).
- `HandsEvening` and `duel_evening/hands.rs` do what the app's players do not: some 160 presses a table, any row or key of the verbs on
  any card in reach by either seat, with phases, chain, dice, coins, tokens, locks, proposals and battle between; each taken back and
  made again, and the whole back to the start and forward. Then the replay (stepped both ways, cut, branched), the record, and a match of
  three with siding. Eight are the lane `duel-hands`; a thousand are `duel-gate --hands`, held to `hands.txt`, in under a minute.
  Kotlin's: `NEUE_HANDS=1-1000 NEUE_HANDS_OUT=<file>`. No card was lost and nothing was taken back wrongly; reading what each verb came
  to found B234 to B236. It presses no key itself: `neue-pages/tests/duel_pressed.rs` does, rows and keys, in a small window and on a
  phone lying down, and Kotlin's page is not walked.
- `NEUE_EVENING` in Kotlin runs through Gradle's test task, so nothing else of Gradle's runs beside it.
- Found: B230 to B233, all in how a seat the app plays is cued or plays. When they are mended the prints are written again
  (`duel-gate --write`), and the "did not resolve" lines are the ones that should go.

## The two apps at one table for two

- `tools/rewrite/pair-duel.py` sits Kotlin's app and Rust's at one table over a real socket, each in its own program, by the real pair
  code: `Duels.host` and `join` in Kotlin, the setup dialog's own buttons in Rust. No window is opened. It stands between them as the
  wire. After every step both show one table, one log and one wait, each side reads the other's messages and would write them back the
  same, and no card the guest may not see is sent by its passcode, its name or its own number, nor the duel's seed.
- What was played: a duel with everything in it, then random ones, with either app as the host: Rust against 1.3.6 as it is out, against
  this branch's Kotlin, and with B1095's `look` against 1.3.6 and against itself. An older app passes `look`, `looks` and `deck` by,
  and its guest is told why its Deck shows backs. A message, a field and a kind of move nobody knows never end the table.
- The table for two has no rematch and no side decks: for another duel the host leaves it and opens a new one, in both apps. Matches
  with siding are the Lounge's, whose page comes from the host's own app, so the two sides there are always one version. The host alone
  keeps the duel's record, in both apps: a guest holds what it was shown and writes nothing.
- An older release's Kotlin compiles in some twelve minutes the first time (`git worktree add <dir> neue-v1.3.6`).

## A whole duel by hand

- `rust/crates/neue-android/duel.py` plays one by finger, `tools/rewrite/window-duel.py` the same by mouse in the real window: the roll, a
  drag from the hand, a Set by its verb, an effect answered in the Shortcut window, a pile, life points, undo and redo, an attack, the menu,
  the app ended and brought back, the replay. Each step is held to the duel the app keeps in `duel/current.json`; the times are said and
  held to nothing. `rust-phone-duel.yml` runs both, as its files change on a `claude/**` branch or by hand: a phone upright, the same lying down, a tablet, and the window on half
  of two cores.
- The walk finds the table's zones, and a card's verbs by their words, in what the app says of its page while a walk watches
  (`src/named.rs`, `src/spoken.rs`). A card's number at the table is its place in the deck, so the walk knows what it holds.
- Tried here: all three forms on the stand-in (a page drawn with no phone, so nothing is measured), and the window for real: a press seen
  after about 30 ms in the middle and 80 at most.

## What was kept over a year, and combos

- `tools/rewrite/long-ago.py` has seven old releases write what they kept of duels, each with its own code, and both of today's apps read it:
  the table, the refusals and the words at every step, combos, rulings, results, puzzles, and the page over the whole folder. 420 duels,
  39,581 steps, no difference. Two duels of each release stand in `fixtures/old/duels`; `told.txt` is the print of what Kotlin makes of
  each, so a rule of the table, a word of the log or a combo's wording that changes writes it again (the tool's `.now` files).
- A combo's steps are read by 1.3.6 too, since combos sync: what is written anew must be in words it plays rightly, or stops at.
- What a kept step says since B1234, B1235 and B1242: the other side's card is "their X" and its zones `om4`, `os2`; one of two copies side
  by side, and a card its player could not read where it stood, goes by its zone; a card turned over in a pile is `flip X from banished`;
  "opp" is the other player to who keeps the combo. Every move of sixty old duels said again and played: none that was right is worse.
  4,946 made-up lines (reviewer C's) play as they were but for 61, moves the table does not offer, alike in both apps.
- Left: a step for counters says neither how many nor which kind (`counter X`), and a combo the second seat kept before B1242 stays wrong.
- A drop of a Field Spell over one's own says that the old one goes: "Set in the Field Zone, <its name> to the GY" (`DuelDrop.gone`, `drop.rs`).
- The column beside the table (`chrome.rs`, `beside`) sets its words no larger than it has room for (B1241). *End turn* on a phone lying down: B1257.
- Played again on 26 December, after the kept steps, the drag and B1258: 22 duels between the Rust app and neue-v1.3.6, each hosting 11, 2,624
  steps, none at fault; and 280 more duels of the seven old releases (numbers 201 to 240), 26,341 steps, read alike by both of today's apps.

## Entry 131: whether a night made Ai play better

**Where it stands (30 December 2026).** Both halves are whole and read: Reviewer A's yes up to ca9b1fc703, the lead's for 6463cd1169. It joins
after kai's week, in its place in `docs/harness/EARLY.md`, after r62-book. From 2498ec9d00 on the commits can be taken one by one; the merge
a702c850e5 below them is the lead's line and holds nothing of this. Never run: Windows, a Mac, the real Claude Code, the studio's
`restFps`.

- **The form** is `neue-core/src/duel/matches/series/nights.rs` (what is kept and how it is judged) and `night_rest.rs` (when it
  may be played), with `neue-core/tests/nights.rs` and `night_rest.rs`. What it keeps is `ai/brain/<deck>/nights.json`, one
  file a deck, and the switch `ai/brain/nights.json`.
- **For the morning report and the goals.** `nights::read` gives a deck's `Nights`. `last()` is the last answer: `says()` is
  better, worse or not shown, `words(day)` says it with its count, its range and since when it is measured (`day` says a moment as
  the page does), `came` and `went` are the lines that changed, and
  `losses` are the games lost by opponent and turn, each with its seed, its opener and its place in the match, so it can be dealt again.
  Those hands may be studied: no later run ever plays them.
- **What is compared.** The app's own search reads the lines a run proved (`Play.check`) and nothing else of a playbook. So a
  night that brought principles alone has nothing to play, and that is no answer about it. This is the search with the lines
  against the search with the lines before; it is not Ai itself, and no model is asked.
- **What it is held against** is what was known when a night last was better or worse, or at the first look at the deck. After a "not
  shown" it stays, and the next night is weighed with all that came since: Reviewer A played 960 deals on the bench and found that a
  change right four times in five shows in about one night in eleven, so ten small gains would else be ten times nothing. What
  was weighed is not weighed again by itself.
- **An edited deck** is begun with anew: a night of it would weigh the edit. Its lines lose their proof with the edit and are proved again one
  by one; those are no news, and are counted as known before (`former`).
- **The answer** is of 48 deals (24 seeds, both openers), each a best of three played by both. Better or worse only where the whole
  exact 95 % range of the deals that differed lies on one side of even: six to nothing is the least. Declared before the
  first, judged once. The two deals of a seed lean the same way more often than not, so the range is a little narrower than it says
  (2 to 6 % false answers by resampling, against 5 %).
- **When.** Ten minutes without a hand on the app, a round of the decks an hour, one deck at a time, one thread. Not beside
  what `restartBlockers` names, but for the few of `guard.rs`'s `BESIDE` (an open Lounge would else keep it from ever playing).
  A deal is stopped after three looks, a quarter of a minute, at other programs taking two processors or 35 % of a small computer,
  and played again after three quiet minutes. What cannot be read counts as heavy.
- **Decided here, the smaller choice each time.** On until the person says no. Kept on this device alone and in no backup, as
  `playbook-series.json` beside it. Not in the memory guard's list, which is Kotlin's: a restart costs a deal. Android and a friend's
  browser play none. Where it is shown is Test scores, after the playbook's series.
- **On a second device.** Each plays its own nights of a synced deck, held against what it last knew itself, and shows its own answer:
  the file does not travel. One that has played none says that nothing is weighed on this computer yet. The two answers are of
  other hands, so they may differ, and neither is wrong.
- **What a night leaves alone.** Nobody's games: the test compares the whole data folder before and after a night, and Prep's games. It draws
  nothing while its section is not on show, not even as a deal ends.
- **Left out.** A laptop on its battery is not told from one on the mains, and a game that asks the graphics chip for more than
  the processor is not seen.
- **Still to do.** Laying it on the referee's patches, which change how both play and so nothing here: a run is
  declared under the search's name, the app's version and a print of the effects of every card in it, and another of any begins it anew.
  Tried on `rust-work/r62-book` at 99dd4e83ea: `nights`, `ai_vs_ai`, `match_mends`, `ai_nights`, `duel_match`, `lounge_ai` and the seats all pass; one
  conflict, in `coverage.rs`, where both add rows at the end.

### The second half: a plan's command-line app at a seat of Ai against Ai

- **How.** Each such seat has a tool server of its own for as long as the match lasts, as a course's step has one, with the seat's tools and no
  other. A call comes in on the server's thread and is answered on the match's, which alone holds the table
  (`neue-pages/src/pages/duel/seat_calls.rs`, `neue-runs/src/seats.rs`). So what a seat reads is what the table shows that seat, whoever
  asks. Outside its own cue nothing it asks is run.
- **Bounded** as any seat is: the cue's time, after which the program is ended; the match's rounds as `--max-turns`; and four calls a round
  at most. Its conversation is its own (`--resume`), and a new page begins another.
- **Who may.** Claude Code, whose own tools are turned off (`--tools=`). Not Codex, which has a shell (`BlindWork`), in words of its own: the duel
  is kept on this computer, the other hand in it. Not on a phone, and not in the Lounge, where what a guest types would reach a program here.
- **Core's part** is small: `ModelBackend::turn_with` hands a run's tools to a backend whose loop is its own, and is `turn` for every other;
  `AgentPlayer` keeps the program's conversation. No lane moved. Kotlin plays no such seat, and its words for why are gone here.
- **Left out.** What a program had spent when its cue was cut is not known, so it is not counted. Neither real app was ever run: the tests' program
  is made up and speaks Claude Code's lines.

## B176: a match between two devices

**Where it stands (31 December 2026).** Done whole: Reviewer C's yes to the form and the page, every commit from 3a93ba1dff up to f36e89f41b,
one by one. Nothing of it joins before kai's week has ended well, and kai sees its pictures first.

1. **What it is**: `two-device-match.md`. Rules in `neue-core/src/duel/net/net_match.rs`; the page in `neue-pages/src/pages/duel/net_games.rs`
   and `net_siding.rs`; the strip of the board is `lounge/sides.rs`, a room's too. Kotlin needs nothing.
2. **Tests**: `neue-core/tests/net_match.rs`; `neue-pages/tests/duel_net.rs` from "game after game" (two apps over a socket) and
   `duel_link.rs`. Some forty mistakes were planted in the rules and the page, and each now falls.
3. **Pairs**: `pair-duel.py` plays a match of three first. Against Kotlin 1.3.9 40 duels and against itself 26, none at fault.
4. **Pictures**: `NEUE_SHOTS_OUT=<folder> cargo test -p neue-pages --test duel_net a_match_as_it_is_seen`: seven, made-up cards.
5. **Records**: the host's stay in memory until another match begins, the table is left or the app closes; one that crashes in a match loses
   those replays.
6. **In hand**: nothing of it.
7. **Left as it is**: a slide on practice (`present/module_data.rs`) names the opponent without quotation marks, for its audience; the name is one
   plain line by then.

## IMPROVEMENTS 105: a match at one table

**Where it stands (31 December 2026).** Done: Reviewer C's yes up to 7a063999ec. Its commits: 3e9bac1d4f, ade77fd3db, df500a3648, 883d14de31.

1. **What it is**: where a duel of two decks ends on this screen, the next game, by the rules of B176 (`NetMatch`), both seats readied by one hand:
   `neue-pages/src/pages/duel/own_match.rs`. Who lost says who goes first; the board lays out the plan its Siding holds for that matchup and turn.
2. **Nothing new is kept.** A deck's Side Deck is found in the builder or the library as the game ends, by its very cards; a deck changed since is
   played on with, unsided. The score lives as long as the app: one started again counts the ended duel on its table as the first game.
3. **Prep** has each game as before, now with its number in the match; "the match as one" would have needed a field, so it is not there.
4. **Ai across the table** plays the next game as it plays a new duel; the person sides its deck, or leaves it.
5. **Tests**: `neue-pages/tests/duel_own_match.rs`; sixteen mistakes planted, each falls. Pictures: `NEUE_SHOTS_OUT=<folder>` with its last test.

## B1341: the host's app ended in the middle of a duel

**Where it stands (31 December 2026).** Done: Reviewer C's yes to dae930b52c "with two small mends", and to the mends, 31e8c2b876,
bb9ea7c94c and 0228a768f6.

1. **What it is**: `neue-pages/src/pages/duel/net_again.rs`, with `OpenTable` in `neue-core/src/duel/net/net_match.rs`. The table is written as the guest sits
   down, at each deal and as their setting for waiting changes, and goes when the table is left or another duel is dealt.
2. **The file** is `duel/net/current.json`, on this device alone: no sync takes it along and no backup carries it, either way.
   A duel of two devices that is over and still on the table is in no backup either: until it is kept in Replays, this device alone has it.
3. **Not by itself**: nothing is opened to the network until the person presses *Open the table again*.
4. **Lost all the same**: who was ready between two games, and the replays of a match's earlier games, which only memory held.
5. **Tests**: four in `duel_net.rs`, and `pair-duel.py`'s scripted duel ends the host's app, a Kotlin guest coming back among them.

## B1453: a room's deck that is dealt and never sided

Mended in Rust (31 December 2026), one commit, 8ae983280d, Reviewer C's yes: a room judges a siding by `net_match::check`, as a table of two devices does, so what
was brought always passes. `lounge_match::check` and its lane are as they were. Test: `a_deck_as_it_was_brought_is_played_on_with`
(`lounge_host.rs`). Its row in `BUGS.md` is on the lead's line and not on this branch: Kotlin's half is open.

## The jobs of NEXT.md, the row of this branch

**Where it stands (31 December 2026).**

1. **Tables of mixed versions**: `pair-duel.py --before <an older commit's folder>` and `--host other|rust|both`. The joined tree with the week's commit and
   with Kotlin's 1.3.9, each as host and as guest: 54 duels and 54, 7,442 steps each, 0 at fault.
2. **A bad line**: `neue-pages/tests/duel_bad_line.rs` plays whole duels at two devices over a line that loses, holds and breaks off; one is kept in CI,
   `NEUE_EVENING=<folder>` plays a folder of them. It found B1553 (the lost welcome), whose mend is 73942e70f6 and cc40ae211a.
3. **B1571** (cbc590631f) and **B1572** (7a32d4370e): on the line for the week. **B1548** (0e992d27a2): reviewer B's yes; a word they asked for, that
   a night ends the game it is at, came after it.
4. **B1573** (85ee7a8373, 3b46e4c2ba): built. The log, the crashes' names and what the desk says of both are in the person's time; `log::Stamps` alone knows
   which versions wrote UTC. **At the first release with it, `LOCAL_SINCE` in `neue-host/src/log.rs` is that release's number.**
   Kotlin's app under one of our numbers (the way back) is told by its first line's own words (91c7a6aa6d, b312406a26).
5. **Readers**: reviewer C has said yes to 73942e70f6, cc40ae211a, `duel_bad_line.rs` and `pair-duel.py`'s `--before`; release-prep/installs to B1573,
   once b312406a26 is in, as it is. Not read yet: the word of point 3, and two lines added to `duel_line.rs` and `duel_link.rs`.
6. **The thousand random duels over a bad line are played, 0 at fault** (358,376 moves, 85,517 messages lost, the line gone 25,844 times). The two devices
   were held to each other 80,533 times on the way, whenever the line had been calm for ten beats, log and table. 992 in one go; eight stopped at a check
   that was too strict and were played again with it put right: a guest whose welcome was lost has no token, and waits until its old link has ended.
   Played once more with reviewer C's check, that at a calm moment no move and no question of a take-back is still open: 974 passed, and 26 stopped at a
   take-back's question. In all 26 it was the test's: it asked again in the beat the move went back, or looked before the other had had a beat to answer.
   Put right, those 26 pass; the 974 were not played again, since the check only asks less now.
   For later, and small: a host's question whether it may take a move back goes from the guest's screen when the line drops, and is not said again with
   the table. The host presses again.
7. **Eleven mistakes planted in the link.** The bad line sees six of them, `duel_link` and `duel_line` three more (a stranger dealt anew, an answer to an
   older ask, a yes that comes twice). Two change nothing that can be seen, since another line does the same work: `asks.again`, and the guest's lines past
   the table's end.
8. **The match of three**: reviewer C's mend of a choice that stayed pressed is here, 6b1c0f484c.
9. **How long a guest whose first welcome was lost is told that a duel is in play**: until the host's computer knows that the old link ended. A goodbye, or a
   guest's app that closed, says so at once. Where the network died without a word, by the code (`neue-net/src/alive.rs`, not measured): 25 seconds at the
   most with a host on Linux or Android; about half a minute on Windows, whose own rule that is; on a Mac some minutes, for macOS lets no app set it. It is
   sooner where the guest comes back at the same address: its device answers the host's next try that no such link is there.
10. **Next**: what kai's week needs.

## The night of 1 January 2027

1. **Laid on the joined tree**: 22 commits, `8a6c809e28..01989b1243^2`, reviewer C's yes. The referee's and the search's mends were in that tree already.
   neue-pages and neue-lanes whole, and the laws, pass on it.
2. **Old duels in the new tree**: `tools/rewrite/there-and-back.py`, forty duels. Kotlin 1.3.9's core, `b670a5dabc` (1.90.3) and this tree, each
   going on with what the last one left, five times round and all three reading after each: some 29,000 steps read by each, **no difference**. In them every
   kind of move, one of a version still to come, results of every kind, forks, and tables between two devices that were left. Kotlin takes part by its
   core alone: its page was not run. A result's `byHand`, which this tree writes for a match of Ai's, is unknown to both older apps and dropped
   by them as they write; they read the rest.
3. **B1670**, found by it: a second *what if* from one moment deleted the first one's result and its game on Prep. Mended.
4. **B1653 to B1657**, reviewer C's from playing: mended, each with a test seen to fall. LATER 84 (*Did you mean* and Enter) waits for kai.
   Fourteen lanes' kept answers move by them, and every kind of change was read; they are written last.
5. **The fresh thousand** (duels 1001 to 2000 of the same seed, `cargo xtask duel-gate`): one broken rule, B1703, mended. The same thousand between two
   devices over a line that loses, doubles and delays: one fault, an ask from before a move was taken back, put again (`e9f21d9f98`).
6. **B1709**: a way with many battles leaves the other ways their share of the search. Read by `neue-lanes/tests/search_road.rs` over a thousand
   moments, nothing known of the other deck, against the tree before it. Moments with no choice at all in one's own Main Phase 1: Fast 5, Strong 3, Max 1
   before, **none** after. Moments chosen otherwise: 15, 9 and 8. The ladder's own decks, both seats: of 137 deals 136 even and one worse, so **the
   ladder says neither better nor worse**; it cannot see a mend this small. Reviewer C found that a battle that leaves an effect waiting was worth its table past the
   share: mended, and five of the moments at Fast are chosen as before by it.
7. **B1753 to B1758**, reviewer C's from reading. A kept game counts, and a kept pass holds good, by one rule: `match_table::played_as_now`. Three documents say by which rules they were
   made, in a field of their own that is 2 where it is absent: a ladder's verdict, a playbook's run and a replay's review. A version is in use while what it beat is
   (`search_version::in_use`); one whose parent fell is asked anew as a version of its own, once. The print of the written effects names a card the other player chooses in, so
   that only what was worked out of such a card is stale.
   Left as it is: of two versions made from the same one, the newer that passed is in use, though they never met. It was so in Kotlin.
8. **Ten games read as a player would**, the app's search at Strong against the same search that knew its deck. The app won five. Three things came of it that are mended:
   B1808 (no attack on a monster whose loss sets off an effect), B1809 (whose effect it is was never asked, in a match of two Ais) and B1824 (on the ladder and in a series the app was
   asked on activations alone, and lost with its Traps Set). Played against itself, the one asked at every moment was better in 45 of 121 paired deals and worse in 2; 240 had been set. What is left is LATER 97 and 98. For
   a person's own table there is [a form](hunt-duel/asked.md) for kai to see first.
9. **B1810, B1811, B1819** and the shared screen's cover are mended, each with its test.
10. **LATER 97, kept apart**: [the patch](hunt-duel/later-97.patch) over `0e0c9b7b62` has the next battle's count, the weight `next`, the version that carries it, its tests and the paired trial
    (`zz_next.rs`, a scratch file that is never joined). Of 330 paired deals it was better in 53 and worse in 22; of the ladder's own 24, better in 4 and worse in 3, which its gate refuses. It waits for a gate
    of 240 deals, settled before any candidate is asked. By an exact count such a gain passes 24 deals 11 times in 100, 120 deals 65 times and 240 deals 91 times (85 as the second candidate); an equal
    passes 1, 3.5 and 4 times.
11. **The gate of 240, what it needs**: deals of its own that nobody has looked at, for every candidate alike; Tune's steps on 24 deals of their own, kept as steps and never as passes (an older app takes any
    version with a pass into use), and one candidate made of what the tuning ends with; the steps left out of `attempts`; the time said before *Play*, by this computer's own pace.
12. **LATER 107** is built, [its pictures](hunt-duel/two-here/) beside this note.
