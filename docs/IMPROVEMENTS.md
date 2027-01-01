# Improvements — the running list

Claude keeps this list. Whenever Claude notices something in the app that could work better, it adds an entry here: while
building, while watching a run through Claude at your desk, or after reading a log. kai picks what gets built. Nothing
here ships until kai says so.

Claude at your desk's own instructions (`OperatorTools.INSTRUCTIONS`) ask for this on every connection, so the list
grows whenever Claude is working on kai's desk, not only while building.

**The lens** (kai, 2026-12): the app is Claude's own tool, an extension of Claude working for kai. Judge every
entry by what it saves Claude and kai over years: fewer tokens and calls to learn the same thing, fewer runs that end in
nothing, fewer decisions a model makes that code could make, and results that can be checked. Prefer:
- a compact read over a long one;
- one call that answers over five that browse;
- code that decides over a prompt that asks;
- a checklist the engine holds over a brief it hopes for.

The standing loop kai plans (24/7, autonomous) runs under `docs/AUTONOMY.md`: its loop artifacts A1–A14 and the rules
against them. An entry that builds part of that loop names the rule it serves.

**How an entry is written**
- **What happened**: what was seen, and where.
- **Change**: the change proposed.
- **Size**: S (an hour), M (a day), L (more).
- **Release**: whether it needs one. Any change to `app/` does, on its track.

The bugs among these entries, with every other bug the Rust rewrite found, are listed by how serious they are in
[docs/rust/BUGS.md](rust/BUGS.md).

Entries move to **Done** with the release that shipped them. An entry that turns out wrong is struck through with a
word on why, never deleted.

## Open

### 2. Claude at your desk can choose a connection's model (not its address)
- **What happened** (2026-12-04): kai asked for Fable as the overnight orchestrator. The orchestrator is the panel's
  connection, and its model is `ai.connections[].model`. `OperatorReach.REFUSED_AI_PREFS` refuses all of
  `ai.connections`, because the list holds addresses keys are sent to. Changing the model needed kai's own click.
- **Change**: a narrow exception. A patch that changes only `model` (and `effort`) of an existing connection, with every
  other field byte-identical, is allowed. Held by `OperatorLawTest`. **kai's yes: 31 December.** Claude says so in a note each
  time, for a dearer model costs more. Built in the Rust app, after the switch (r68a).
- **Size**: S. **Release**: yes.

### 3. An orchestrator that survives a plan limit
- **What happened**: kai is at 98% of the weekly plan. A root on Claude Code that hits the limit ends the whole crew;
  only the agents have routes.
- **Change**:
  - The orchestrator gets a fallback route. When the root's connection refuses for a usage limit (a typed signal, never
    the model's words), the run carries on with the root on the fallback connection, and says so in the log.
  - First read what `CliBackend` reports on a limit, from a real capture.
- **Size**: M. **Release**: yes.

### 4. Seminar audio that heard nothing is said at once
- **What happened** (seminar `s1796368540242`, 2026-12-03): Whisper turned 130 lines of silence into "Thanks for
  watching!". Ai found out only overnight and learned from the actions alone.
- **Change**:
  - Check the microphone's level during a seminar and warn while recording ("no sound for 30 s").
  - Mark segments Whisper is known to invent over silence as noise, not words (`CommandClip` has the list).
- **Size**: S–M. **Release**: yes.

### 5. Ai's own computed odds pass the playbook's number check
- **What happened** (overnight run): "the playbook's number checker won't take my computed odds, so I'm writing the
  entry without the number". A number Ai computed with a tool was refused.
- **Change**:
  - Find why `Evidence.judge` missed the proof: the wrong conversation scope, rounding, or a percentage written
    differently from the tool's output.
  - Add the case to the evidence tests.
- **Size**: S. **Release**: yes.

### 6. The field reader skips spam lists
- **What happened** (overnight run): the field scout reported YGOPRODeck's recent lists for the format as unusable
  (spam). The field web had to be built from names.
- **Change**:
  - Filter tournament lists that are not real decks (fewer than 40 Main Deck cards, repeated junk, no tournament
    placement).
  - Say how many were dropped and why.
- **Size**: S. **Release**: yes.

### 7. "Always allow" for Claude at your desk, set from the app
- **What happened** (2026-12-04): kai wanted Claude's calls into the app to stop asking. Every operate tool is marked
  destructive, so the Claude app asks each time. Claude cannot change its own permission settings, and should not.
- **Change**:
  - Settings › Claude at your desk explains the one place kai allows it (the Claude app's prompt: "Always allow").
  - `desk_note` alone is marked as not destructive.
  - **kai's yes to both: 31 December.** Built in the Rust app, after the switch (r68a).
- **Size**: S. **Release**: yes.

### 8. A crew's chapters are read back before they count
- **What happened**: a guide written fast is not checked as a whole. kai: "not coherent or intelligent, just a bunch of
  stuff".
- **Change**: a `guide_review` step the engine runs before a writing crew ends. It reads the book whole and checks it
  against the deck's editorial spine, saved with the guide. It reports repetition, chapters about cards the deck's
  groups mark as minor, and lines longer than two cards, as a list the root must answer.
- **Size**: M. **Release**: yes.

### 11. Check-ins that cost nothing while all is well
- **What happened**: Claude watches an overnight run by waking every hour and reading several files, even when nothing
  has changed.
- **Change**:
  - The app sends the one thing Claude needs: a crew end, a stall, a crash or a budget question, through a webhook
    Claude subscribes to (`watch_url`).
  - Claude wakes only then, and reads `desk_runs brief` (#9).
  - kai's idea (2026-12-05): the crew itself can message Claude. A crew's root gets a `tell_claude` tool ("part done",
    "stuck", "the advisor and I disagree") that goes out through the same webhook. It is a message only, never a request
    for permission (O's rule), and it is rate-limited.
  - Today nothing in the app can reach Claude's session, so Claude polls.
- **Size**: M. **Release**: yes.
- **What is left of it is let go of** (1 January 2027; held against the tree by improve-a, read by critic A, [the page](improve/the-open-entries.md)): a webhook cannot be built, since its secret is sealed for another service; `desk_wait` does the work of it, and `tell_claude` is there.

### 13. The orchestrator settles a disagreement with the advisor by a tool, not by its own word
- **What happened** (2026-12-04 20:47, crew `f09ceb8b`): the Fable advisor said "every count 5–19 reachable" was false
  (6 and 16 dead). The DeepSeek root answered that the advisor "forgot Hugin is a Level 2" and kept its sentence. The
  fact-check also marked it UNSURE.
  - **Outcome (Part 4, crew `fc2e97f6`)**: the root re-ran the enumeration with `calculate`, and Claude checked
    `card_info` (Hugin the Runick Wings is a Level 2 Fusion). 6 = Hugin + 2×Rank 2 and 16 = Hugin + 2×Rank 7, so the
    root was right and the advisor was wrong, twice. The fact-checker could not tell, because it was not handed the
    deck list.
  - The lesson is not "trust the root". It is that **no reader's word settles a number; a tool does** (AUTONOMY A1, A4).
    The fact-check should also get the deck it is checking.
- **Change**:
  - When the advisor's report contradicts a claim, the engine requires a tool call (`calculate`, `card_info`, `rulings`)
    on that claim before the chapter is kept.
  - A claim the fact-check leaves UNSURE in a guide write is listed in the review rather than kept silently.
- **Size**: M. **Release**: yes.

### 14. A crew ends as soon as one chapter is written
- **What happened** (2026-12-04 night): each crew wrote its one part and answered in 7–10 minutes of a 2-hour budget.
  kai: "these runs seem to end very quickly". The work was done, but the depth kai wanted (theory, maths, checks)
  needs more passes than the root chooses to make. The same cause as #1, seen from kai's side.
- **Change**: #1's checklist, plus a profile setting "depth": the engine asks for a review pass (#8) and one
  revision after it before a writing crew may end.
- **Size**: with #1. **Release**: yes.

### 15. The site updated at a time kai chooses
- **What happened** (2026-12-05): kai asked for the guide to be updated on labrynth.info when they wake at 7 am. Only
  kai's click publishes, by law (`SiteLawTest`), so it waits for kai to be awake.
- **Change**: kai's own click can schedule a publish ("Publish at 07:00"), shown in the reader with a cancel. The click
  is still kai's; the app carries it out at the time. It needs kai's agreement because it relaxes the site rule.
- **Size**: S–M. **Release**: yes.

### 16. A deck's siding plans are kept under two keys that disagree
- **What happened** (2026-12-04 21:58, crew `79bc8221`): the deck holds two plan sets for the same matchups, one keyed by
  the web's deck ids and one by opponent names. They disagree: the name-keyed plan for one field deck says "out
  nothing". `side_coverage` then weighs the field across both, and the guide had to pick one.
- **Change**:
  - Find where name-keyed plans come from: legacy opponents (`OpponentDialog`), or `set_siding_plan` given a name
    where an id exists.
  - Resolve a name to its web deck id when one matches, so there is one plan per matchup.
  - Have `side_coverage` report a duplicate instead of averaging it.
  - Add `OldDataTest` coverage for the merge.
- **Size**: S–M. **Release**: yes.

### 17. A chapter is never rewritten from a read that was cut short
- **What happened** (2026-12-04 22:07, crew `b35afd98`): `reader_guide` cuts a long chapter to fit ("[… 7290 characters
  cut to fit …]"). The root then rewrote chapters 3 and 4 whole, from what it had seen. Its own reasoning said so: "I
  rewrote ch3 … from partial knowledge — the reads were truncated." There is no undo for a chapter write, and the
  earlier text survives only in the previous crew's transcript. It left a known slip in ch.2 ("the five above" over
  seven traps) because rewriting the whole of ch.2 blind would have cost more (AUTONOMY A4).
- **Change**:
  - `reader_guide` reads a chapter a section at a time, with paging, never silently cut.
  - A `write_chapter` whose chapter was last read truncated is refused, unless the write is a `replace_block` on a
    named block.
  - Add block-level edits (`replace_block`, `replace_text` within a block) so a one-word fix never rewrites a chapter.
  - Keep the previous version of each chapter (`<deck>.book.prev.json`, or a version in the deck's history) so a bad
    rewrite can be undone.
- **Size**: M. **Release**: yes.

### 19. `hand_odds` reads card names with commas
- **What happened** (2026-12-05): `hand_odds` refused `any(…, Lilith, Lady of Lament, …)` and
  `any(Squeeze, the New Moon of Raise Moon, …)`, quoted or not, with "“Lilith” is neither a group … nor a card". Every
  row that needs those cards (a starter and a hand trap, a brick hand) had to be computed outside the app. A crew's
  memory note even says the opposite ("names with commas are fine"), so Ai believes a wrong thing about its own tool.
- **Change**:
  - The condition parser matches the longest card name in the deck first, and accepts `"…"` quotes and passcodes.
  - Add a test with every comma-named card in the sample decks.
- **Size**: S. **Release**: yes.

### 21. A seminar that heard nothing says so
- **What happened** (2026-12-05): kai's seminar on Raise Moon Labrynth kept its actions well, but its speech was Whisper's
  inventions over silence: "Thanks for watching!" and "a a a…". kai's card decisions, the reason for the seminar, were lost.
- **Change**:
  - While recording, warn when the microphone's level stays near zero for 20 s (the wrong input, or muted).
  - Drop the segments Whisper is known to invent over quiet (`CommandClip`'s list, plus runs of one repeated letter),
    using the same filter as the duel's voice.
  - Keep the seminar's audio until the person deletes it, so a fixed transcription can run again.
- **Size**: S–M. **Release**: yes.

### 22. `hand_odds` can count a draw and an excavation
- **What happened** (2026-12-05): "how often is Bright Lights live on their turn" needs Back Jack's look at the top three
  and Squeeze's draw. `hand_odds` deals only the opening hand and ignores `turn`, so each number was built by hand from
  hand-odds strata times `calculate` products. A crew can get those products wrong without noticing.
- **Change**:
  - Add `look: {cards: N, after: k}` (does the next N cards after k leave the Deck hold X) and `draws: N` (N more
    cards) to a condition. Compute both exactly from the remaining Deck.
  - Add a test that reproduces the guide's 60.1% from one call.
- **Size**: M. **Release**: yes.

### 23. The evidence check says why an unchanged number now fails
- **What happened** (2026-12-05): Claude rewrote the guide's chapters one at a time through `desk_ai_tool reader_guide`,
  each write keeping the chapter's numbers as they were. The same numbers passed and then failed. The cause: a
  `desk_ai_tool` write is judged against the newest crew's conversation, so a number passes only while the latest crew
  happened to compute or quote it. The room's shares (22%, 20%, …) passed while the crew that read the web was the newest
  one, and were refused once another crew had started. Claude worked around it by starting a crew per write whose brief
  quotes the numbers and reads the web first, and by dropping the shares from Siding.
- **Change**:
  - A number already in the stored chapter, unchanged and in the same block, passes the check: it was judged when it
    was written.
  - An operator write is judged against its own `OperatorRun` (see #20), never against whichever crew ran last.
  - A refusal names, for each number, what it looked for: this conversation's tools, the ledger, the deck's facts.
  - The event web's shares are a deck fact (the web is the app's own data), so `facts` lists them.
- **Size**: S–M. **Release**: yes.

### 24. A crash that keeps coming back tells kai
- **What happened** (2026-12-07): on 1.2.18 the app ran out of native memory about every 2.5 hours for three days. That
  was 17 crashes of one fingerprint (`c51fbdbd8f`), each followed by Keep Neue running's relaunch. Nothing told kai. The
  crash journal held every one and `desk_crashes` listed the fingerprint with its count, but nobody read it until Claude
  connected for another reason. kai felt it only as "performance issues". This is A7, silent death.
- **Change**:
  - A fingerprint seen three times in 24 hours puts a note on the desk at the next launch: what it is, how often, since
    when. One note a fingerprint a day.
  - `desk_crashes` says the pattern on the fingerprint's line: "17 in 43 h, about every 2 h 30 m".
  - Keep Neue running backs off, and says so, when the same crash repeats. Today only three crashes within the hour
    after an update roll anything back.
  - The daily digest (AUTONOMY §4.2) leads with crashes.
- **Size**: S–M. **Release**: yes.
- **What is left of it is let go of** (1 January 2027; held against the tree by improve-a, read by critic A, [the page](improve/the-open-entries.md)): only that Keep Neue running waits no longer where one crash repeats, which would let a night's work stand still. The rest is built in the Rust app.

### 25. The log's minute line measures the whole process
- **What happened** (2026-12-07): the leak was in native memory. The minute line records the Java heap alone: it read
  140 of 4056 MB while the process held 52 GB. Three days of logs showed nothing wrong, and only the runtime's crash
  reports had the number.
- **Change**: the minute line and `desk_status` carry the process's private bytes, its working set, the frames drawn in
  the last minute and the renderer in use. A steady rise in private bytes over some hours is written as a warning. The
  performance session is building this for the release that fixes the leak.
- **Size**: S. **Release**: yes.

### 26. A page at rest draws nothing, and CI holds it
- **What happened** (2026-12-07): every crash report showed a full garbage collection every 30 seconds for the whole
  life of the run. Skiko's frame watcher asks for one only after 1,000 frames, so the app drew at least 33 frames a
  second with nobody at the PC. The rule "Nothing requests frames while nothing moves" (CLAUDE.md) had no test.
- **Change**: a law test. Each page at rest, with the Ai panel docked and under each persona, requests zero frames once
  it has settled. The frames-per-minute figure in the log (#25) shows the same on kai's machine.
- **Size**: M. **Release**: yes.

### 27. One call tells Claude about a crash across its entries, and about the machine
- **What happened** (2026-12-07): to learn whose memory it was, Claude read seven crash reports a line at a time with
  `desk_read` and a grep, two or three calls each. The diagnosis took about thirty calls.
- **Change**:
  - `desk_crashes` with a fingerprint adds a table across its entries: uptime at death, private bytes, working set, the
    page, what was running.
  - `desk_status` gains a machine block: CPU, RAM, commit limit, GPU, renderer, display rate.
- **Size**: S. **Release**: yes.
- **What is left of it is let go of** (1 January 2027; held against the tree by improve-a, read by critic A, [the page](improve/the-open-entries.md)): only the graphics card in `desk_status`: the Rust app draws with the processor. The rest is built.

### 28. Claude can run a palette command that has no key
- **What happened** (2026-12-07): the palette's "Show frame times" would have measured the frame rate on kai's machine
  in one step. It is a palette command with no `DeskAction`, so `desk_action` cannot run it.
- **Change**: every palette command has a name the operator can run, either as a `DeskAction` or through one tool that
  takes the command's words. The palette and the tool read one list.
- **Size**: S. **Release**: yes.

### 29. A new kind of journal entry is checked against everything that reads the journal
- **What happened** (2026-12-07): the memory guard wrote its notes into the crash journal as kind `guard`. Three readers
  counted every entry as a crash, so three guard notes after an update would have rolled it back. A review caught it,
  not a test.
- **Change**: a test lists every reader of the crash journal and fails when a kind is added that a reader has not been
  told how to treat. The same for any other journal more than one place reads.
- **Size**: S. **Release**: no.

### 30. A page that asks kai to tune something can say what kai chose
- **What happened** (2026-12-07): kai tuned five sliders on the Material round-one page. The values lived only in kai's
  browser, so the next round began from kai's description, not the numbers.
- **Change**: every review page with controls shows one line of its settings to copy, and keeps them where Claude can
  read them back.
- **Size**: S. **Release**: no.
- **Looked at on 31 December 2026**: the Material pages do it (`a599f2da00`). It stands as a habit for every new page.

### 31. A loop that waits by the clock is refused unless it rests with the app
- **What happened** (2026-12-07): the faces, the group slides and the glitching name each ran their own timed loop and
  kept the window drawing while nobody was there.
- **Change**: a law test refuses a `delay` loop in drawing code that does not wait on `Ambient.awaitAwake()`.
- **Size**: S. **Release**: no.
- **Looked at on 31 December 2026**: the Rust app holds it by a law (`neue-kit`'s `rest_law.rs`, `6d2df6d088`); it ships with 2.0.0.

### 32. The index-free mesh goes when the leak upstream is fixed
- **What happened** (2026-12-07): Chessy's mesh is drawn without indices (`MeshFlat`) because the indexed call leaks
  in the drawing library the app ships.
- **Change**: when the library is at a version with the fix, `ChessyMeshLeakTest` says so, and `MeshFlat` is removed.
- **Size**: S. **Release**: yes.
- **Looked at on 31 December 2026**: falls away with 2.0.0. The Rust app draws her itself (`4beff51b34`), and a long run holds its memory (`c0df232d08`).

### 33. Claude starting a crew or speaking never clears what kai was typing
- **What happened** (2026-12-07): `desk_crew` `start` sent its words through the panel's own send, which takes the
  message box for any turn. kai's half-typed message and attached pictures were cleared.
- **Change**: Claude's turns go in by a path that leaves the box alone (`sendTurn`). Built on `claude/operator-loop`;
  ships with the operator workflow release.
- **Size**: S. **Release**: yes, desktop.
- **Looked at on 31 December 2026**: done (`e762b7be26`), and in the Rust app too.

### 34. The cloud build environment compiles the app
- **What happened** (2026-12-07): in Claude's cloud sessions Maven Central answers 429 and the Android SDK is absent, so
  `:neue` does not compile there and every slice's first real compile is CI's. A session found a mirror that answers,
  and was rightly refused when it tried to point Gradle at it by itself.
- **Change**: with kai's agreement, the environment's setup script points Gradle at a mirror of Maven Central and
  installs the Android SDK. This widens what a session reaches, so it is kai's to approve (A5).
- **Size**: S. **Release**: no.
- **Looked at on 31 December 2026**: done for the Rust app, which every session builds and tests (`09970c0b8c`). The APK still wants the Android SDK, which kai allowed on 24 December.

### 35. `desk_tree` is checked on kai's desk
- **What happened** (2026-12-07): `desk_tree` reads the window's controls through the system's accessibility tree. CI
  has no window, so nobody has seen whether Compose's window shows its controls there or only its containers.
- **Change**: check it on kai's PC with the release that carries it. If it shows containers only, read the kit's own
  cursor nodes (label and bounds) instead.
- **Size**: M. **Release**: with the operator workflow release.
- **Looked at on 31 December 2026**: the Rust window tells its controls by name, held by tests and by a real screen reader on Linux. Still nobody has looked at `desk_tree` on kai's PC: in the week.

### 36. The Windows update script runs on a real Windows machine in CI
- **What happened** (2026-12-07): on kai's PC the script 1.2.18 wrote installed 1.2.19 and put 1.2.18 back ten seconds
  later. It waited with `timeout`, which ends at once when there is no console, so the 120 s check waited no time. Every
  test read the script as text; none ran it.
- **Change**: a `windows-latest` job that runs the generated script with no console against a stand-in program that
  writes `alive.json`, once alive and once silent, and reads `update.log` for "alive" and "rolled back".
- **Size**: M. **Release**: with the operator workflow release.

### 37. Claude can start the app's own update
- **What happened** (2026-12-07): an update by Claude runs the installed version's script, so a fault in that script
  cannot be fixed by Claude: kai had to press Update. The in-app updater has no action Claude can run.
- **Change**: `desk_update` takes `via: "app"`, which runs the updater kai's button runs (no check, no rollback),
  said in its preview.
- **Size**: S. **Release**: with the operator workflow release.
- **What is left of it is let go of** (1 January 2027; held against the tree by improve-a, read by critic A, [the page](improve/the-open-entries.md)): what it was for is met by kai's own *Update*. Taken up again only if kai wants it.

### 39. Sources carry no invisible characters
- **What happened** (2026-12-07): the review of Claude's line with Ai found that a line or paragraph separator, or an
  invisible format character, in a string can change what a reader sees against what runs.
- **Change**: a law test refuses U+2028, U+2029 and format characters written raw in a `.kt` source; an escape is fine.
- **Size**: S. **Release**: none (tests).

### 40. The duel's automatic cues say who made them
- **What happened** (2026-12-07): a crew carried on by the app is marked `by` "app:crew". The duel table's own cues to
  Ai (a watch that fired, a turn's start) reach the log with no such mark, so a reader cannot tell them from kai's.
- **Change**: those cues carry `by` "app:duel", and the misplay finder and the records read it.
- **Size**: S. **Release**: any.

### 41. Ai's face never asks for a frame because the pointer moved
- **What happened** (2026-12-07): with the new cursor a sweep across Settings costs 26 frames for the cursor. The
  window still repaints on most pointer moves while input is fresh: the asker is Ai's face in the bar (`FrameAskers`
  names `AiAvatar.kt`), not the cursor.
- **Change**: the face's steps follow its own clock only. A test sweeps the pointer and holds the frames asked to the
  cursor's.
- **Size**: S. **Release**: with the performance round.

### 42. Settings builds a section when it is first shown
- **What happened** (2026-12-07): Settings is the slowest page to open every time: 371 ms for its first frame, with
  6,748 composables built at once.
- **Change**: each section is built when it first comes into view. Same pixels.
- **Size**: M. **Release**: with a performance round.

### 43. The inspector rebuilds less when the card under the pointer changes
- **What happened** (2026-12-07): a hover that changes the inspector's card costs 14 ms at the median and 38 to 53 ms at
  worst. About 23 animated-colour controls and 25 texts re-run because the card changed.
- **Change**: only what depends on the card re-runs; the controls keep their scope. Held by a count of composables a move.
- **Size**: M. **Release**: with a performance round.

### 44. The search keys a table by its fields, not its words
- **What happened** (2026-12-07): in `TurnSearch` the text key takes 45 % of the time and 56 % of the allocation. A key
  of the same fields without text measured 3.5 times faster with a sixth of the allocation.
- **Change**: a structural key in memory, proven to split tables exactly as the text key does on the engine's 11,959
  walk tables; stored files keep the text key.
- **Size**: M. **Release**: with a performance round.

### 45. The app starts from a class archive
- **What happened** (2026-12-07): a cold start draws its first frame 3.3 s after the process begins. With a dynamic
  class archive it measured 1.5 s. The packaged runtime cannot use one yet: the JDK's base archive was left out.
- **Change**: the installers carry the base archive and the launcher writes and reads the app's own. Windows first,
  proven across an update and with the archive unwritable or corrupt.
- **Size**: M. **Release**: yes.

### 46. A garbage collector that does not stop the window during a search
- **What happened** (2026-12-07): during searches G1's pauses were 22.9 ms at the median and 39.6 ms at worst, and they
  stop the window too. Generational ZGC measured 0.05 ms at worst, for 5.5 % less throughput and about three times the
  committed heap.
- **Change**: offered behind a preference and tried on kai's PC once the leak is confirmed gone. Never the default
  before that.
- **Size**: S. **Release**: yes. Needs kai's PC to judge.

### 47. The mesh leak test measures native memory apart from everything else
- **What happened** (2026-12-07): `ChessyMeshLeakTest` reads the whole process's resident memory. Run inside the full
  suite on a small machine it failed two runs of three by 0.4 MB with no change to the code it tests, and passed alone.
- **Change**: it runs in a process of its own, or reads Skia's own resource counts, so other tests' memory cannot move
  it. Its limit stays where it is.
- **Size**: S. **Release**: none (tests).

### 48. Publishing the site's files is one commit
- **What happened** (2026-12-08): the site's icons and page go up through GitHub's contents API, one commit a file, so a
  first publish of five files starts five Pages builds.
- **Change**: the publish writes blobs, one tree, one commit and moves the ref (the Git Data API, within the token's
  Contents scope), so any publish is one commit and one build.
- **Size**: M. **Release**: desktop.
- **What is left of it is let go of** (1 January 2027; held against the tree by improve-a, read by critic A, [the page](improve/the-open-entries.md)): in the Rust app the page goes up alone, and the icon's five files the first time or when the icon changes: five builds of Pages once, for a change to the code that takes things down.

### 50. Opening the app twice shows the window that is already open
- **What happened** (2026-12-08): with the data folder's lock, a second start beside a running app waits 20 s unseen
  and leaves. kai sees nothing happen.
- **Change**: the second start asks the running one to come to the front, then leaves at once.
- **Size**: S. **Release**: desktop.

### 51. A timed test is judged against the same run, never a fixed number
- **What happened** (2026-12-08): three checks failed on a slow build machine with nothing wrong in the app: the
  studio's frames at rest (a settle counted in seconds), the walk's camera rate (a fixed 3 pictures a second), and
  DuelScaleTest's menu (a fixed 3,000 ms, cold on wasm). Each cost a held release or a re-run.
- **Change**: the first two are fixed (settle in studio frames; the take held to the camera's own rate a moment
  before); the third is built on `claude/perf`. The rule for a new timed test: a baseline measured in the same run,
  an absolute bound only where the platform is steady, both numbers in the failure's words.
- **Size**: S a test. **Release**: none (tests).

### 52. A new CI job reaches main before the code it tests
- **What happened** (2026-12-08): the Windows scripts job lived on one branch and the scripts' new parameter on
  another; the merge was the first time they met, and the job failed 5 of 9 on the release candidate.
- **Change**: a new job ships as its own small slice to main first, so every branch runs it from then on.
- **Size**: S. **Release**: none.

### 53. A message to a working session waits for its turn to end
- **What happened** (2026-12-08): the orchestrator's messages reached a session two hours late, because a message is
  read only between turns; the reports crossed and work was redone.
- **Change**: sessions that run long batches end a turn at each natural stop (a push, a run started), and the
  orchestrator sends anything that changes a session's next step with priority `next`.
- **Size**: S. **Release**: none (harness).

### 54. A session pushes once a run, not once a commit
- **What happened** (2026-12-08): a stop hook that asks for every commit pushed, with CI that cancels the run before,
  left commits on two branches without a verdict of their own.
- **Change**: a batch is finished inside one turn and pushed once; the next push waits for the run unless it fixes
  that run's failure. Worth a line in each session's brief.
- **Size**: S. **Release**: none (harness).

### 55. Local builds without Maven Central's rate limit
- **What happened** (2026-12-08): sandboxes get 429 from Maven Central, so two sessions could not run their own new
  tests before pushing and leaned on CI. A mirror in a Gradle init script was refused until kai approves it.
- **Change**: kai's decision. With a yes, Google's public mirror of Central for local builds only, outside the
  repository; CI unchanged.
- **Size**: S. **Release**: none.

### 56. The takeover waits for someone to watch it
- **What happened** (2026-12-08): the takeover plays after the fifth reply whoever is there; on a soak it played to an
  empty room and (before 1.2.21) kept the window drawing for the rest of the night.
- **Change**: it waits while the app rests (`Ambient`) and plays when someone is back. kai's call: it changes when
  Chessy arrives.
- **Size**: S. **Release**: both.

### 57. The portrait tablet takes the phone's pool dock
- **What happened** (2026-12-08, the Neue UI build): at 800 × 1280 the deck is bound by width and a third of the
  height under it is empty, with the pool a layer over the deck.
- **Change**: a portrait tablet uses `TallBuilder`'s dock, as the phone does.
- **Size**: M. **Release**: APK, with Neue UI.

### 58. WindowHandoverTest and the mesh leak test fail now and then
- **What happened** (2026-12-08): `WindowHandoverTest.aHandoverCalledOffBringsTheTreeBack` failed once on a branch
  with no window change and passed on the next run; the mesh leak test did the same before it got its own JVM.
- **Change**: find what the handover test races (it waits on a real clock) and give it a hand clock.
- **Size**: S. **Release**: none (tests).

### 59. Hiding the soft keyboard costs a 1.6 second frame on the tablet
- **What happened** (2026-12-08): on the CI tablet emulator, hiding the keyboard was followed by a 1,607 ms frame (72
  skipped) and then a 1,368 ms one while the deck re-fit to the taller window. A double-tap begun in that time landed its
  second tap on another card, which read as a flaky walk for five runs.
- **Change**: measure it on a real tablet first; if it is real, re-fit the deck once the keyboard is gone, not during.
- **Size**: M. **Release**: both tracks if real.

### 60. RemoteServerTest's teardown hangs when the whole suite runs locally
- **What happened** (2026-12-08): a full local `:neue:jvmTest` stopped in `RemoteServer.close`, waiting on a TLS read over
  loopback. CI has not hung there.
- **Change**: close the socket before joining its reader, or give the read a timeout; a test for the close.
- **Size**: S. **Release**: none unless the app's own close can wait the same way (then desktop).

### 61. The crew soak, minimised
- **What happened** (2026-12-08): kai's night of 7 December ran crews with the window minimised; CI's crew soak
  (`kai-crews-chessy-builder`) runs with the window up.
- **Change**: a minimised variant of the crew soak, judged on growth alone.
- **Size**: S. **Release**: none (CI).

### 62. A windowed test's JVM can hang at exit under Xvfb
- **What happened** (2026-12-08): `MinimisedStopTest` passed and its JVM never ended (libGLX's finaliser against an X
  error handler parked at the exit's safepoint); one build sat 56 minutes. The test now draws in software and the step and
  job have timeouts, so the windowed stop is proved on the software path only.
- **Change**: prove the stop on the OpenGL path where it cannot deadlock (a Windows runner), and give every job a timeout.
- **Size**: S. **Release**: none (CI).

### 63. The phone walk's two-finger undo flakes on the CI emulator
- **What happened** (2026-12-08): `NeueSmokeTest.aPhoneHeldUpright` failed on pixel_7 ("a two-finger tap did not undo
  expected:<40> but was:<39>", run 48063415653) on a commit that changed nothing under `app/`; the same app and walk passed
  on `main` an hour earlier (48063066794). The cause is not known: the walk reads the deck's count once after the tap.
- **Change**: poll for the count to settle, as the walk does elsewhere, and log what `MultiTap` saw when it does not.
- **Size**: S. **Release**: none (CI).

### 64. The keyboard can stay up over no field
- **What happened** (2026-12-08): on a slow emulator the keyboard took 6.1 s to show; a tap on the deck 4.7 s in released
  the field, Android cancelled the hide mid-show, and the keyboard finished showing over nothing (run 48080496229's
  logcat, the Neue UI session's reading).
- **Change**: when the IME finishes showing and no field has focus, hide it.
- **Size**: S. **Release**: both tracks.

### 65. Give unused heap back when the app rests
- **What happened** (2026-12-08): on the Windows crew soaks (48063425900, 48072537680) private bytes stayed where two
  crews left them through 13 minutes at rest; more than half the committed heap was unused. G1 returns committed heap only
  when more than `MaxHeapFreeRatio` (70 %) is free after a collection, so a periodic collection alone returns nothing
  (measured on JDK 21, `docs/PERFORMANCE.md` §2.2j).
- **Change**: once `Ambient` has rested a few minutes, a periodic collection **with `MaxHeapFreeRatio` lowered** (30 was
  measured: about 100 MB less at rest, more collections while working). kai's call, after a soak before and after.
- **Size**: S. **Release**: desktop.

### 66. A press just beside a selected card is lost (shipped in neue-v1.2.22 / v1.4.97)
- **What happened** (2026-12-08): the selected card's 5 % raise scaled a layer that held its hover listeners, so they
  reached about 2.7 px into the neighbour while the deck's press handler stayed on the card's own place; a press there was
  heard by no card (tablet walk run 48092213271: "a drifting double-tap did not remove a copy"). The Neue UI session
  reproduced it on `main` e97da760 with `SelectedCardHitTest` (1 of 2 failing).
- **Change**: the hover listeners move out of the layer (`claude/neue-ui` b536ed46, two files); to `main` once its runs are
  green, released at the next checkpoint.
- **Size**: S. **Release**: both tracks.

### 67. The remote's server takes up to 30 minutes to close a socket whose phone never hangs up
- **What happened** (2026-12-08): `RemoteServerTest`'s teardown hung 24 minutes locally (a jstack by the Neue UI session):
  the JDK's TLS close drains input until the peer's close_notify, timed by the socket's `soTimeout`, which `serve()` sets to
  `IDLE_MS` (30 minutes). The same wait is in the app when the remote is turned off with a phone connected.
- **Change**: in `RemoteServer.close()`, shorten each live socket's `soTimeout` before closing it. Not built.
- **Size**: S. **Release**: desktop.

### 68. The target lock can shut out a Claude whose tool list is older than the app
- **What happened** (2026-12-08): kai's PC went from 1.2.21 to 1.2.22 under a connected session. A crew Claude started left
  Ai's message #15; the next `desk_crew start` was refused "[refused_lock] … Read it first (desk_inbox …)". That session's
  tool list was fetched on 1.2.21 and has no `desk_inbox`, so the message could not be read and every change as kai was
  held without end. Reads and notes stayed open.
- **Change**: the server announces a changed tool list after an update (MCP `tools/list_changed`), and a way through that
  needs no new tool: `desk_read` of the inbox counts as the read, or the refusal carries the message itself (in its
  envelope) and logs that as the read.
- **Size**: S. **Release**: desktop.

### 69. The studio cannot show a section far down a long page
- **What happened** (2026-12-08): Neue UI slice 7 converted Settings > The Lounge, section 7 of Settings, and could not
  photograph it. The studio has no way to scroll a page, and a window tall enough to reach section 7 (7,000 px) ran out
  of the session's memory. At 4,000 px it reached only section 3. The screen went to kai unseen.
- **Change**: a studio flag `--scroll-to=<section>` (and `--scroll=<dp>`). Settings and other long pages register each
  section's anchor (`Modifier.studioAnchor("lounge")`, a no-op outside the studio); the studio scrolls the page's own
  `ScrollState` to it before the frame is taken. Settings' section titles are the first anchors.
- **Size**: S. **Release**: none (the studio is in nothing shipped).

### 70. A study crew Claude starts could change nothing (fixed on claude/operator-loop 11f3bb43, 2e181e92; not released)
- **What happened** (2026-12-08): `desk_crew start` with preset study built its profile with no deck, so its scope was
  empty and every write was refused, `reader_guide`'s outline included; the crew handed its work back as text. kai's
  own Start has the deck (`CrewForm.read`). Each failed crew's report then locked Claude's changes for 30 minutes.
- **Change**: `desk_crew start` reads its profile through `CrewForm.read`; the brief says what the crew may change;
  `reader_guide`'s reading actions are judged as reads.
- **Size**: S. **Release**: desktop and APK (core).

### 71. A profiled crew's root writes land at once, outside review (kai's decision)
- **What**: only an agent's writes are kept in the crew's review; the root's own pass no taint gate, though its taint
  is recorded.
- **The risk**: a root that read the web writes the guide, notes or playbook from outside text with no Keep, and kai
  has no Keep or Undo row for it. An agent doing the same waits ("taint means Keep").
- **Change**: record the root's writes in the crew's review as the task "root", by the path an agent's take, held for
  kai's Keep when the root read outside. Conversations with no profile stay as they are.
- **Size**: S to M. **Release**: desktop and APK. Needs kai's yes.

### 72. The phone walk's take test fails on a 51 ms wait between two camera pictures
- **What happened** (2026-12-08): on claude/operator-loop 2e181e92 (walk 48131200090, pixel 7),
  `NeueSmokeTest.aTakeIsRecordedAndRenderedOnTheDevice` failed: 22 pictures in 4,078 ms, the longest wait between two
  1,051 ms against a bound of 1,000. The camera alone made 4.4 a second just before. Nothing changed since the last
  green walk touches recording. The tablet passed.
- **Change**: bound the longest wait against what the camera alone managed in the same run (as the rate already is),
  not a fixed second; keep a fixed ceiling well above an emulator's stall.
- **Size**: S. **Release**: none (a test).

### 75. Twelve full collections while a window draws, none while minimised

- **Seen**: 2026-12-08, the give-back soak (build-app 48167558243): with the window shown, off and on alike, G1 made 12–13
  full collections (699–740 ms in all) while drawing; minimised it made none. A full collection is a pause the person can
  see, and G1 should rarely need one.
- **Change**: find what asks for them (a `System.gc()` somewhere, humongous allocations from frame-sized buffers, or the
  render API's own calls) from a soak with `-Xlog:gc*`, and stop the cause.
- **Size**: S to find, then as found. **Release**: desktop.

### 80. Carry review history across multiple revisions

- **Seen** during Review Center integration. The latest per-passage decision syncs and retains its old
  revision until it is replaced. An editor needs dated private CSV snapshots to reconstruct an entire
  sequence of corrections later.
- **Change**. Keep a bounded per-passage history with a redacted public errata export. Include reasons
  and consented credits without copying reviewer details into the public guide.
- **Size** M. **Release** Both tracks.

### 81. Say what an oversized version number is

- **Seen** in the Rust rewrite's R0 (`fixtures/parity/app-version.json`): `AppVersion.parse` throws on a number part
  past an `Int`, so a tag such as `v1.99999999999.0` ends the parse with an exception the updater has to catch.
- **Change**. Read such a part as unknown, as a blank tag is, and hold it with a case in the lane.
- **Size** S. **Release** Both tracks.

### 82. An unknown version sorts after `0.0.0-dev`

- **Seen** in R0: by `compareTo` an unknown version is the same as `0` and after `0.0.0-dev`, and the Kotlin comment
  said otherwise. `isNewer` never offers an unknown one, so nothing ships wrong; the next reader of `compareTo` may.
- **Change**. Say it in the comment, or order unknown first and move the lane's answers with it.
- **Size** S. **Release** None.

### 83. Let the studio photograph High contrast and Material everywhere

- **Seen** in R0's specimen: only `--specimen=r0` draws High contrast, and `--kit` cannot draw Material at all.
- **Change**. A `--high` flag for every page and Material for `--kit`, so the studio shots hold both looks.
- **Size** S. **Release** None.

### 84. `tools/compare.py` passes what it could not compare

- **Seen** in R0: it exits 0 when two shots differ in size or one is missing, so "what moved" can say nothing moved.
- **Change**. Exit non-zero on a size mismatch or a missing shot, and say which.
- **Size** S. **Release** None. Built on `improve/a`, with `tools/test_compare.py`: a shot that is in the folder before alone is named and fails nothing, since CI holds one page to a whole folder.

### 85. Half a surrogate pair hashes differently in the browser

- **Seen** in R0's `sha256` lane: on the JVM `Sha256.hex` of text with half a surrogate pair hashes `?` in its
  place; Kotlin's own encoder in the browser build writes U+FFFD (reasoned, not run), so the Lounge's page
  would hash such text differently.
- **Change**. Encode text one way on every target (`encodeToByteArray` with a fixed replacement) and hold it with a
  case in `commonTest`.
- **Size** S. **Release** Both tracks.

### 86. The Rust banlist history reads every list's names again for every card

- **Seen** in R1's port of `BanlistHistory`: Kotlin keeps each list's names resolved through the pool once per lookup
  (`reached`, docs/PERFORMANCE.md §2.3, F2: the inspector read every list for every card hovered). The Rust port
  resolves them on every call, so a card's history through the pool costs every list's names each time. It answers
  the same, and nothing calls it on a hover yet.
- **Change**. Before the Rust inspector shows a card's history (R3), keep the resolved lists per lookup as Kotlin does,
  and hold it with the `banlists` lane and a count of lookups made.
- **Size** S. **Release** None until R3 (the Rust preview).

### 88. kai's configurations, measured with the foil off as kai has it, are 1.5 to 1.6 times the reference

- **Seen** on 2026-12-15, when the studio briefly read a `--foil` flag (the Rust rewrite's builder scene, 3be51208):
  `tools/configs/kai.json`'s need "foil-off" was met by itself, `--foil=off` went onto kai's forms and the reference,
  and build-app.yml's "kai's configurations" failed: kai-desk-idle 1.61, kai-desk-parked 1.60, kai-desk-unfocused 1.59
  and kai-pointer-left-card 1.51 times the reference's median frame, over the budget of 1.46 (job 152350273377). The
  budget was set while both drew the foil, which is most of the plain builder's cost, so the reference fell further than
  kai's forms. The flag was taken out again (the scene turns the foil off itself), so the need waits as before.
- **Change**. Decide what kai's forms are held against once they draw as kai's desk does: a reference also drawn with
  the foil off and a budget set again with that reason in the commit, or the need met only with a new reference. Then
  let the studio read `--foil` again.
- **Size** S. **Release** None: the harness and the studio ship nothing.

### 89. Search's effect kinds and filters answer a few questions wrongly, in Kotlin and the Rust port alike

- **Seen** on 2026-12-15, porting the builder's search to Rust (lanes `effect-kinds`, `card-filter`,
  `card-likeness`, which hold the port to these answers on purpose):
  - "Cannot be Special Summoned" counts as Special Summon (`EffectKinds.kt:40`, `:69`), so a search for cards that
    Special Summon lists cards that never can.
  - "Legal only" with no day chosen reads the day as 9999-12-31 (`CardFilter.kt:127`), so it admits cards not yet
    released.
  - The races filter checks no category (`CardFilter.kt:103`): a Spell whose race is "Normal" passes a monster race.
  - An archetype of two words never matches a card's text (`CardLikeness.kt:128`, `:134` keep only three-word runs),
    so "Cards like this" misses the text tier for most archetypes.
- **Change**. Fix each in Kotlin with a test, move the lanes' fixtures in the same commit and the Rust port with them
  (the lanes fail until both agree).
- **Size** S each. **Release** Both tracks: search runs on the desktop and the tablet.
- **Mended** in both apps on 2026-12-25, waiting for a release: the first, the third and the last (B16, B18, B19). The second (B17) is
  met by nobody, since every search says the day.
- **Left**, small, seen as it was read: "You cannot Special Summon monsters, except…" and "cannot be Normal or Special Summoned" still count
  as Special Summoning. An archetype in the possessive in a card's name does not count for "Cards like this". A text that writes two
  apostrophes for a quotation mark is not met either: count those in a real pool first.

### 90. Edge cases in the cursor and the deck's layout, found porting them to Rust

- **Seen** on 2026-12-15, porting the cursor and the deck's layout to Rust (lanes `triangle-cursor`, `group-bands`,
  which hold the port to these answers on purpose):
  - A tip shows over a text field being typed in (`TriangleCursor.kt:159-160`): the comment says it never does, but
    the code leaves out only NO and NATIVE.
  - `GroupRows.layout` divides by a width of 0 (`GroupRows.kt:43`), and `GroupBands.pack` never ends for a width of 0
    or less (`GroupBands.kt:303`). Nothing found reaches either today; a window made very narrow is where to look.
  - A busy percentage of NaN throws from `roundToInt` (`TriangleCursor.kt:137`), and infinities print as
    2147483647%.
- **Change**. Decide the tip's rule (the comment or the code) and guard the two divisions by a width, each with a
  test; move the lanes' fixtures and the Rust port in the same commit.
- **Size** S. **Release** Both tracks.

### 91. Deck editing's edge cases, found porting it to Rust

- **Seen** on 2026-12-15, porting the deck's editing to Rust (lanes `deck-editor`, `deck-history`, `deck-marks`,
  which hold the port to these answers on purpose):
  - (Mended, B8.) A group's mark never settles when more than 37 groups share an initial (`GroupMarks.kt:36,66`): the search for a
    free mark has 36 suffixes and `first { it !in taken }` then never returns, so the app would hang.
  - A group named with an emoji first gets half of it as its mark (`GroupMarks.kt:80,82` cut by UTF-16 unit).
  - What uses a card is matched by substring and ignoring case (`DeckDependents.kt:33-34`): "Made-up Twin" also
    catches "Made-up Twinkle", so taking out a card's last copy can warn about combos that never used it.
  - History counts by passcode (`DeckHistory.kt:30-31`): swapping a card's printing reads as one card added and one
    taken out.
  - `move` with the same section from and to answers Applied for a card not in the deck (`DeckEditor.kt:141`), and
    moving a copy held as another printing answers NOT_PRESENT (`:149`, `:154`).
- **Change**. Bound the marks' search and cut by character, match dependents by whole name, count history by card
  (`CardIdentity`), each with a test; move the lanes' fixtures and the Rust port in the same commit.
- **Size** S each. **Release** Both tracks.

### 92. A selected deck card can point at two cards, found porting the builder's hands to Rust

- **Seen** on 2026-12-15, playing the builder's gestures through the studio for the Rust port, which copies this on
  purpose (`fixtures/ui/builder/gestures/`):
  - `Selection.InDeck` keeps both the card and its index (`NeueState.kt:96`). The deck raises the card at the index
    (`DeckColumn.kt:1316`) while the side column reads the card (`NeueState.kt:554`), so after a drag reorder moves
    the selected card they can show two different cards.
  - Dropping a deck card on the pool takes it out (`NeueDrag.kt:244`) and leaves the selection as it was, so it can
    point past the end or at the card that slid into its place. A right-click removal clears it only when the selected
    index is at or after the removed one (`CardActions.kt:118-119`).
- **Change**. Move or clear the selection with the card on every edit, in one place, with a test for each path; move
  the gesture fixtures and the Rust port in the same commit.
- **Size** S. **Release** Both tracks.

### 93. A deck changed just before the window closes is lost on the desktop

- **Seen** on 2026-12-15, porting Auto save to Rust, which copies this on purpose: Auto save waits 1.5 s after the
  last change (`NeueApp.kt:770-779`, a `LaunchedEffect` that dies with the window), and the window's close
  (`Main.kt:428-434`) and `NeueEffects.kt:178-186` flush the settings, Prep, the duel, the slides and the seminar, but
  not the deck. An edit made in the last 1.5 s before closing is gone. The APK saves when it leaves the screen
  (`MainActivity.kt:471`), so only the desktop loses it. Smaller: `NeueCard.kt:118-119` still describes hatches the
  card no longer draws.
- **Change**. Save a dirty deck in the close's flush when Auto save is on, with a test; move the Rust port with it.
  Correct the comment.
- **Size** S. **Release** Desktop.

### 94. An arrow at a card that went back to the hand follows it through its new veil, found porting the duel to Rust

- **Seen** on 2026-12-15, porting the duel's rules to Rust (R4.1), which copies all of this on purpose
  (`fixtures/parity/duel-rules.json`, `duel-view.json`):
  - `reveiled` drops every arrow at a card that takes a new veil, so nothing follows it into the hand
    (`DuelRules.kt:264-276`, the red team's second pass in 1.0.85). But `ChainResolve` and `ChainClear` build on
    `rehidden()` and then take `arrows` from the table before it (`DuelRules.kt:73-75`, `:84`), so the dropped arrows
    come back. `DuelView` draws an arrow's end at a hidden card as that card's current veil (`DuelView.kt:94`, `:118`),
    so the other seat sees which card in the hand it points at, until the turn ends and the arrows are cleared.
  - Some actions throw instead of being refused. A token's zone seat is not checked (`DuelRules.kt:357` checks the
    owner's seat only), so a token sent to a seat the table does not have throws IndexOutOfBounds. A card that is
    its own material recurses in `DuelView.of` until the stack overflows (`DuelView.kt:89-91`). A card whose owner is
    no seat, moved to a pile, leaves every list but stays in `cards` (`DuelRules.kt:157`). Whether a guest's message
    or only a damaged file can reach these was not checked.
- **Change**. Build the arrows on the rehidden table in both places, with a test that an arrow at a card back in the
  hand is gone from the other seat's view. Refuse a token whose zone seat is not a seat, a material that is the card
  itself or holds it, and a card whose owner is no seat. Move the fixtures and the Rust port in the same commit.
- **Size** S. **Release** Both tracks.

### 95. The search's worlds forget that the other seat Set a card this turn, found porting the search to Rust

- **Seen** on 2026-12-16, porting the search to Rust (R4.3), which copies this on purpose: `Seen.cut` keeps only the
  cards the viewer can see in every part of the engine's state, `setCards` included (`Seen.kt:95-103`). A card the
  other seat Set face-down this turn is not seen, so it leaves `setCards`, and a world built from the cut may let its
  owner activate it at once, as if it had been Set on an earlier turn. That a card was Set this turn is public: both
  players watched it happen. Whether a search's world has ever made that play was not checked.
- **Change**. Keep "Set this turn" for a hidden card under the card the world puts in its place, so a world cannot
  activate a card the turn it was Set, with a test of a world built across a Set; move the Rust port and its lane in
  the same commit.
- **Size** S. **Release** Both tracks.

### 96. An address on the internet can pass for the home network, and a key would go out unencrypted, found porting Ai's providers to Rust

- **Seen** on 2026-12-21, porting `Providers` to Rust (R6.1b), which copies this on purpose
  (`fixtures/parity/ai-providers.json`). `Providers.plainHttpAllowed` decides whether a plain `http://` address may be
  used, and so whether a connection's key may be sent to it unencrypted (`Providers.kt:327-337`, asked by
  `AiConnections.kt:67` and the setup wizard). It keeps the parts of the host that are numbers and drops the rest, so
  `http://192.168.1.1.example.com`, a name anyone can register, reads as `192.168.1.1`. A person has to type or paste
  such an address for it to matter. No address like it has been seen.
  The same function refuses `http://[::1]`, this computer's own address in its newer form: the host is cut at the
  first colon before the brackets are taken off.
- **Change**. Read the host as four numbers from 0 to 255 and nothing else, and take a bracketed host whole before
  looking for a port. Add both addresses to `AiToolsTest`, and move the fixture and the Rust port in the same commit.
- **Size** S. **Release** Both tracks.

### 97. A deck file opened from another app is opened again when Android remakes the app, found porting the APK to Rust

- **Seen** on 2026-12-22, in the code, porting the APK's front door to Rust (R5.3). It has not been seen on a device.
  `MainActivity.onCreate` reads the file its intent names (`MainActivity.kt:284`) and puts it in the builder, and never
  marks it as done. When Android ends the app in the background and the person comes back to it, Android makes the
  activity again with the same intent. So a deck opened from another app that morning would replace the deck that was
  on the builder. The companion's shortcut opens again in the same way (`MainActivity.kt:317-319`): it is marked as
  done, but only in the copy of the intent that ended with the app.
- **Change**. Read the file and the shortcut only when `savedInstanceState` is null. The Rust preview already does.

### 98. The guide's passes can lose a reworded title, pick the wrong chapter, or stop on an empty one, found porting the guide's book to Rust

- **Seen** on 2026-12-22, in the code, porting the guide's book to Rust (R6.2), which copies all three on purpose. None
  has been seen in a real guide.
  - The prose pass keeps the chapter's old title (`BookProse.kt:84`), though it takes a section's new one. A title Ai
    improved is dropped, and nothing says so.
  - Asked for a chapter by its title, `BookUpgrade.find` (`BookUpgrade.kt:41`) tries whether the asked words hold the
    chapter's. A chapter titled in no Latin letters or digits is empty words there, and every title holds those, so it
    answers for any name asked.
  - A chapter still planned, with no sections, whose title says "cannons" stops the upgrade's plan with an error
    (`BookUpgrade.kt:115`, `sections.last()`).
- **Change**. Take the new title with the chapter's id kept, or say the title was left. Skip chapters whose words come
  out empty. Return no steps for a chapter with no sections. Move the fixtures and the Rust port in the same commit.
- **Size** S. **Release** Both tracks.

### 99. A text size Ai writes as "NaN" stops a presentation from ever being saved again, found porting Present to Rust

- **Seen** on 2026-12-22, in the code, porting Present to Rust (R7.7a), which copies both on purpose. Neither has been
  seen in the app.
  - (Mended, B7.) `PresentWriter` takes any number for a text's size (`PresentWriter.kt:380`, read at `:215`), and `"NaN"` or `1e39`
    reads as one. The JSON writer refuses such a number, so every later save of that presentation fails
    (`Presentations.kt:449`), and what the person does to it after that is lost when the app closes.
  - A colour or a group's name given as a list or an object, or a fill that does not read, throws past `apply`, which
    catches only its own refusals (`PresentWriter.kt:68`, thrown at `:96`, `:273` and `:291`). The whole batch is lost,
    where any other mistake is said to Ai in words and the operations before it stay.
- **Change**. Refuse a size that is not a finite number above nought, and any other number the slide keeps, in words. Read
  those three values the way the others are read. Move the fixture and the Rust port in the same commit.
- **Size** S. **Release** Both tracks.

### 100. The course study's list of words it never presses has gaps, found porting it to Rust

- **Seen** on 2026-12-22, in the code, porting the study to Rust (R6.4b), which copies it on purpose. Not seen in the app.
  - `BrowseGuard.FORBIDDEN` matches whole words, so "Buying" and "Purchases" pass. So do "Add to bag", "Enroll",
    "Publish" and "Confirm", which are not on the list, and any word in another language.
  - A button that carries one of these outside a form may be pressed. A link may be opened while it stays on the course's
    own site.
  - `loginPage` does not know `/log_in`, `/sign_up` or `/login;j=1`, so a login page there with no password field is read
    as a page of the course instead of waiting for the person.
- **Change**. Match the words' other forms, add the missing ones, and read a login word in a path whatever joins it. Move
  the fixture and the Rust port in the same commit.
- **Size** S. **Release** Desktop.

### 101. Folding a playbook entry into itself deletes it, found porting the playbook to Rust (mended, B6)

- **Seen** on 2026-12-22, in the code, porting the playbook to Rust (R6.4a), which copies it on purpose. Not seen in the app.
  `PlaybookEdits.merge` leaves the kept entry out of the ones it folds by comparing ids exactly as they were typed
  (`PlaybookEdits.kt:132-135`), while `Playbook.entry` finds an entry by its id with the spaces taken off
  (`Playbook.kt:30`). Ai's list of ids is not trimmed (`ToolSpec.kt:137-140`, `AiLearn.kt:222`). So `" line-1"` folded into
  `line-1` finds the kept entry itself, and the entry is taken out of the book.
- **Change**. Trim the ids before comparing them, and refuse a fold that names the kept entry. Move the fixture and the
  Rust port in the same commit.
- **Size** S. **Release** Both tracks.

### 102. A stored document that cannot be read is replaced by an empty one, found porting the stored documents to Rust

- **Seen** on 2026-12-22, in the code. Not seen in the app. A document is hard to read when it is damaged, or when a newer
  build stored a value in a shape this one does not know.
  - The settings, Format's webs and Prep read such a document as empty (`PreferencesRepository.kt:61-63`, `:85`, `:103`,
    `PrepModel.kt:209-216`), and the next save writes the empty one over it.
  - A web that arrives by sync and cannot be read is taken out of this device's webs, as if the other device had deleted
    it (`NeueSyncLocal.kt:158-159`). Prep's document becomes empty the same way (`:163`), and so does a restore's
    (`BackupCenter.kt:187`).
- **Change**. Keep the stored text beside the new one before writing over what could not be read, and say so in a note.
  Skip a synced or restored document that cannot be read, and say which. The Rust preview already refuses to save over one.
- **Size** S to M. **Release** Both tracks.

### 103. On a phone, Ai's panel shows how to leave it

- **What happened** (the usability walk of 24 December 2026, phone preview): Ai covers the page and the tabs. Its head has the
  model and "More…", and Close is the last group of what More… opens. The phone's own Back leaves it, and nothing says so.
- **Change**: on a phone, "Close" at the head's right, after "More…". Where the head is too narrow for both, "Close" stays and
  the count of the context goes. The setup's last step, on a phone, says: "Open it any time from More…, on any page."
- **Size** S. **Release** Both tracks.

### 104. An empty guide says what a guide is, and nothing of sync

- **What happened** (the same walk): a deck with no guide opens on "No guide yet" and, before anything else, "On this device.
  Connect both devices in Settings › Sync." There is nothing yet to be on any device.
- **Change**: no line of sync on an empty guide. The words under it are good and come first: "Ai writes a book about this deck
  for you to read…". Where a guide is there and sync is off, the line in Contents says "Only on this device. Sync is off.", and
  pressing it opens Settings › Sync.
- **Size** S. **Release** Both tracks.

### 105. A match played at the table, with siding between its games

- **What happened** (the same walk): when a duel at the table ends, all it offers is "New duel starts another", with the deck as
  it was. The plans for that opponent are on the Siding page, and only the Lounge asks to side. So a practice match cannot be
  played at the table.
- **Change**: "Next game" where a duel ends. It offers the plan for that opponent, lets it be changed, says who goes first (the
  loser chooses), and keeps the score of the match. Prep logs the match as one.
- **Size** M. **Release** Both tracks.

### 106. On a phone the words speak of a finger

- **What happened** (the same walk): on a phone the opening roll says "Throw with a drag, a click, or Shift R", the setup says
  "Present (Ctrl 6)" and "every click", and its last step names "the Ai button in the bar", which a phone has not. "Log a game"
  on Prep stands under everything the games say, and moves down as they grow; on the desk it stands over them.
- **Change**: "Throw with a drag or a tap"; the keys left out and "every tap"; the last step as in 103; "Log a game" over the
  tables on a phone as on the desk.
- **Size** S. **Release** Both tracks.

### 107. The app calls its owner "kai" in words a stranger will read

- **What happens**: about forty sentences of the app name kai: the Lounge tells every friend "Ai is not in this room: kai can let
  it in from the room's page", whoever owns the computer; the harness lab's window, Claude's own tools and the refusals they give
  say "kai's pick", "ask kai". For kai they are right. For anybody else, once the app is free to the public, they name somebody
  they have never heard of, and a friend in the Lounge is sent to the wrong person. Four of Ai's skills also quote kai's own words
  (`DeckSkills.kt`), and anybody who unpacks an installer can read them. The examples in Settings are kai's own addresses too:
  "Type the whole name here: desk.labrynth.info", and the Lounge and the site the same way. Whoever does as they are told
  sends their Claude, and the token it carries, to kai's address.
- **Change**: `desk.example.com` and `duel.example.com` in every example. In the Lounge, the host's own name as the room has it. In what Claude is told, "the owner of this app", with the
  name they gave in their profile where there is one. In the lab's window, "you". The files' own words (`by: "kai"`) stay
  readable. Held by a law that refuses the name in what the app says.
- **Size**: S. **Release**: after the switch, before the public one, in the Rust app alone.

### 108. Take over a schedule whose computer is gone

- **What happens**: a schedule runs on the desk it was made on, and says so. Where that desk's name for itself was lost (B751, up
  to neue-v1.3.5) or the computer is gone, the schedule never runs again: it has to be deleted and made anew by hand. The app
  cannot tell a desk that is gone from one that is asleep, so it must not ask by itself.
- **Change**: in Settings, Schedules, a row made on another desk gets *Run it here instead*. It shows the whole schedule, as
  every yes does. On yes it adds a copy with an id of its own, this desk, today, and nothing run yet, then deletes the old one,
  so that one desk alone runs it. The id must be new: where two devices' lists meet, a schedule changed in place could be
  changed back.
- **Size**: S, about fifteen lines and three tests. **Release**: after the switch (Rust).

### 109. The first setup, for somebody who has never seen the app

- **What happens** (walked whole on 24 December, at a desk and at a phone's size; `docs/usability/setup.md` has each step): the
  2 GB of card pictures begin to download as the app opens, before the step that asks about them, and only *Not on this device*
  stops them. Esc puts every step away for good and does not say that Settings has them. *Later*, *Skip* and *Next* all mean "not
  now" on three steps. Five of the eleven steps ask about pages nobody has seen yet. Some words are an insider's: a file's path,
  "Cloudflare's tunnel", "WebDAV", a line of table notation.
- **Change**: the download waits for its answer (kai asked for this on 24 December: being built in both apps). Leaving says where the steps are kept. One word for "not now". Voice, Python, the
  camera, the Lounge and seminars ask on the first opening of their own page. Plain words. Then the walk again with a newcomer.
- **Size**: M. **Release**: after the switch (Rust), before the public release.

### 110. One way in for the decks somebody brings from another tool

- **What happens** (the walk from another tool, 2026-12-24; `docs/usability/other-tools.md` has each step): Import takes one
  `.ydk` at a time. At a desk nothing takes a `ydke://` code, a decklist as text (but through Ai) or a picture of a QR code,
  though Export writes all three. Two hundred decks are two hundred Imports. The Rust app takes them dropped together and says
  so nowhere, and the same folder dropped twice makes every deck twice.
- **Change**: one Import, "Bring decks in", on Decks, on the builder and in the setup's third step: a field to paste in, files,
  a folder, or anything dropped on the window. The app says what it found. One deck goes onto the builder as now. Several go to
  the library: "38 decks found: 33 new, 3 already here, 2 not read", each with its reason, then "Add 33 decks", and one Undo.
  A deck is already here when its cards are the same, by card and not by name, and is left out until asked for. The same name
  over other cards gets a number, and nothing of the library is replaced. A list's unread lines offer the nearest names. A
  photo with no code in it is offered to Ai.
- **Size**: L; the empty Decks page saying "or drop your .ydk files here" is S by itself. **Release**: after the switch, before
  the public release, in the Rust app alone.

### 111. From an empty builder to a first game, for somebody with nothing

- **What happens** (two strangers from an empty home on 25 December, at a desk and at a phone's size; `docs/usability/from-nothing.md`
  on `usability/practice` has each step): both reached a legal deck, kept, and one turn played without help, in 94 and 82 actions.
  Two places are where a beginner would leave. The empty builder shows 14,752 cards by the alphabet and "1 issue", and nothing says
  where to begin. At the table a Spell resolved and nothing happened, and nothing says that cards are moved by hand. A finished deck
  has no word for playing it.
- **Change**: over an empty deck, *Start from a deck…* and *Import…*. *Test hand* beside "Legal in TCG" from the fortieth card on, and
  in the deck's menu. On the first table: "You move the cards yourself. Neue keeps the zones and the count, not the effects." Then the
  walk again with somebody new.
- **Size**: M. **Release**: after the switch (Rust), before the public release.

### 112. A cover between turns, with two people at one computer

- **What happened** (2026-12): with the table set to show only the near seat's cards, *Tab* and the seat's button turn it at once.
  The next player's hand is on the screen before the two have changed places, so whoever sat there sees it.
- **Change**: turning the table lays a cover over it first: the page's ground with "Sam's turn to look. Press Enter, or tap, when you
  are the only one here." While it is up there is no hand and no Set card anywhere: not on the table, in the log, by the pointer or
  read aloud, and Enter, a tap or a click alone takes it off. Only where one seat's eyes are shown; with both hands open, with Ai at
  the other seat and at a table of two devices, nothing changes. A switch in the Table menu, on. Ending the turn could turn the table
  by itself: a second switch, off.
- **Size**: S. `neue-pages/tests/duel_hot_seat.rs` already plays each duel twice with other hidden cards; the cover joins it.
- **Release**: after the switch (Rust).

### 113. A backup with one damaged entry gives back the rest

- **What happened** (2026-12): one damaged entry in a backup's file refuses the whole of it, in both apps ("invalid checksum"), and
  nothing is put back. That is safe, and it is hardest on whoever has only that file left.
- **Change**: say which entry is damaged and offer to put back everything else, named: "One deck in it is damaged: Lanterns. Put back the
  other 41 decks and everything else?" Nothing is put back before the yes, and a backup of what is here is made first, as always.
- **Size**: S. `neue-store/src/backup.rs` reads every entry before it writes one, so it knows which do not read.
- **Release**: after the switch (Rust).

### 115. A model of the provider's own family is recommended when no known name is there

- **What happened** (2026-12): Ai's setup recommends the first name of the provider's list when none of the names it knows is there,
  whatever that first name is. A stranger with a new key was given a model that only talks (B987, mended by its name). Tried on made-up
  lists, the next new kind of model would be recommended just so.
- **Change**: with no known name there, the first that begins with the provider's own family (gemini-, gpt-, claude-) comes before the
  first of all, and a name with another kind of work in it after both. Where nothing is left, nothing is recommended, and the box for a
  name says so.
- **Size**: S, in `Providers.recommended` and `neue-core/src/ai/providers`, with the lane `ai-providers`.
- **Release**: after the switch (Rust), with the setup in three steps.

### 116. Neue offered for a deck's file

- **What happens now**: a `.ydk` file double-clicked asks "How do you want to open this?", and Neue is not among the answers. Somebody who finds
  the program by hand gets the deck since B574; nobody is led there. Drop, Import and the phone's own opening work.
- **Change**: the installers of the Rust app register it for `.ydk` and `.ydkx`: on Windows as one of the programs offered ("Open with"), without
  taking the files from another that has them; on a Mac and Linux by their own lists of types. And a file opened while the app is open goes to
  the window there is, where a person is told today to drop it.
- **To build with it**: a Mac hands a file over by an event and not by a word after the program's name; Linux' `.desktop` file has no `%f` (reviewer B).
- **To know**: what an installer registers has a name that is kept for good. An uninstall takes it away again.
- **Size**: M. **Release**: the Rust app, before many people have it.

### 117. The number that battles, under a card on the narrowest phones

- **What happens now** (left by B1065, 2026-12-26): on a phone 360 dp wide a card on the duel table is under 40 dp, and its plate is left out. The
  opened card and a screen reader say its ATK and DEF; the table does not.
- **Change**: one number, the one that battles, would fit. Whether it is worth covering that much of so small a card is for a person who holds such
  a phone to say.
- **Size**: S. **Release**: after the switch.

### 118. What the first ten hands of Shootout say, in a sentence

- **What happens now** (a stranger on a phone, 26 December, `docs/usability/shootout.md` on `usability/practice`): after ten hands the results open
  with ten quiet lines about 80 %, 95 %, an axis and a hollow square. The best card was found, but by looking for it.
- **Change**: the page opens with what the numbers say already: "Lantern looks best so far. After 10 hands that is a guess." The sentence is the
  app's own, from the same fit and its called results, never Ai's. The lines about the axis come under it.
- **With it, small**: the hint on a phone says that a long swipe is the clear answer (one meant as "Likely not" was kept as "Bricks"); two hands that
  stand one above the other are not told apart by ← and →.
- **Size**: S. **Release**: after the switch, in the Rust app.

### 119. A switch for the microphone while a take runs

- **What happens now** (found while takes on Android were being tested, 26 December): the microphone is chosen before a take, in the devices' dialog.
  Somebody who has to cough, or to answer another person, can only pause, or use the phone's own switch.
- **Change**: one word in the recording bar, *Mute*, and a key. A take already keeps where the microphone went away and came back (a call does
  that), so the video needs nothing new.
- **Size**: S. **Release**: after the switch, in the Rust app.

### 120. The Lounge's guests, in Settings

- **What happens now**: the host keeps the names and decks of the friends who have been at the Lounge, two hundred of them at most, and Settings shows
  none of it.
- **Change**: a list under Settings › The Lounge: who, when they were last there, how many decks, and *Let go* for each, asked twice, since their decks
  at this Lounge go with them.
- **Size**: S. **Release**: after the switch, in the Rust app.

### 121. A friend in the Lounge's web page chooses when they are asked

- **What happens now** (read on 26 December): the player at the desk chooses how much waits for them, always, on activations or off. The web page has no
  place for it, so a friend is always asked on activations.
- **Change**: the same choice in the page's Table menu. The host already keeps it for each member and sets it at every deal (B1289).
- **Size**: S. **Release**: after the switch.

### 122. An amount a day at which a Heavy Swarm campaign stops, for whoever wants one

- **What happens now**: a campaign has no budget. Its daily line of dollars only warns (D8; kai left it to the lead on 28 December, and it stayed so:
  their runs are to go on, and only going round in circles stops them). Somebody with an API key who does not know that can be sent a large bill.
- **Change**: a choice beside the line in the start card, "Stop for the day at this amount", off unless somebody turns it on. It goes on by itself the
  next day. Calls that have no price are counted as what they are: not known, and said. Before the public release.
- **Size**: S. **Release**: after the switch, in the Rust app.

### 123. A swarm at night goes on after a restart, and keeps the computer awake if you want it to

- **What happens now** (read in both apps on 28 December, table in `docs/rust/handoff/hunt-ai.md`): after a restart or an update the agents go on by
  themselves, but the orchestrator waits until somebody opens its conversation; where no agent was at work at that moment, the swarm is not taken up at
  all, and nobody is told. A swarm doesn't keep the computer awake either; a Heavy Swarm campaign can.
- **Change**: a run on *Overnight* is taken up whole after a restart, whichever conversation is open, and says so. The start dialog gets the switch a
  campaign's card has, *Keep this computer awake*. A night of reading alone, which ends at the fourth answer today, goes on while what is read is new.
- **Size**: M. **Release**: after the switch, in the Rust app, and kai said yes to the whole of it (29 December).

### 134. Ai looks a tool up when it needs one, in place of carrying all 188

- **What happens now**: every request carries the words of 188 tools, some 170,000 letters, and about 48,000 tokens with Ai's instructions (counted by hunt/ai on 1 January, as B1685
  was mended). A model on one's own computer reads 32,000 tokens at once, and cannot work with Ai at all.
- **Change**: the two dozen that most conversations use go along as today, with those of the page in view; the rest are found by a tool that searches them by what they do and hands
  back their words. Nothing Ai can do is taken away. Where a provider looks tools up itself, that is used. More room is left for the deck's notes, and a key's first message costs less.
- **To hold**: no answer gets worse. The regression sets and the scripted nights before and after, with how often a tool that was needed was not found.
- **Size**: M to L. **Release**: after the switch, and with kai's yes first, since it changes how every answer is made.

## Done

### 1. A crew keeps going until its work is done, not until the orchestrator says so
- **What happened** (2026-12-04 overnight run, crew `5ff4ccb0`): the orchestrator wrote all 11 chapters, graded its own
  work 7.5/10 and answered. That ended the run after 37 minutes of an 8-hour budget.
  - `CrewEngine.rootDone` ends a run when the root's answer is done and no task works, by design (O.2a).
  - An overnight brief has nothing to hold it to.
- **Change**: a run profile may carry a checklist of parts (from the brief, or the start dialog). While budget remains
  and a part is not marked done, the engine cues the root again ("Part N is not done: carry on"). It stops after K cues
  that changed nothing, so it never loops for ever. Show the parts in the crew's panel.
- **Size**: M. **Release**: yes, desktop and APK.
- **Done**: in the app by Neue 1.3.0 (`CrewCarryOn` and the profile's `parts`). Found shipped but still listed as open on 2026-12-23.

### 9. A crew's state in one compact read
- **What happened** (2026-12-04): to see how tonight's crew was doing, Claude read desk_runs. Every task came with
  its brief and report (thousands of characters), and the traces needed a separate read.
- **Change**:
  - `desk_runs` takes `brief: true`: one line per task (role, model, state, minutes, cost, last progress), the
    root's state, the parts done (#1), and the last error. Full text only on request.
  - The served model and any refusal come straight from the traces.
- **Size**: S. **Release**: yes.
- **Done**: in the app by Neue 1.3.0 (`RunsBrief`, `desk_runs brief:true`). Found shipped but still listed as open on 2026-12-23.

### 10. The guide read by chapter, not by byte
- **What happened**: the reader's guide is a 210 KB JSON. Reading it through `desk_read` means paging raw JSON to find
  a chapter.
- **Change**: a `desk_guide` read tool for one deck. It returns the chapter list with each chapter's length and last
  edit, or one chapter as plain text. It is read-only.
- **Size**: S. **Release**: yes.
- **Done**: in the app by Neue 1.3.0 (`desk_guide`). Found shipped but still listed as open on 2026-12-23.

### 12. An orchestrator on an API connection runs out of steps mid-work
- **What happened** (2026-12-04 20:38, crew `7fd3d553`): the DeepSeek orchestrator wrote parts 1 and 2, then ended
  "out of steps". `AgentLoop.MAX_STEPS` = 24 for the panel's run, and a crew's root is the panel's run. The last turn
  was a tool result with no answer, and the crew ended there with 6 h of its 7 h budget left. A Claude Code root never
  meets this, because the CLI runs its own loop. Worked around tonight by one crew per part (AUTONOMY A7, A6).
- **Change**:
  - A crew's root takes its step cap from the run profile (e.g. 200 overnight), still under the budget.
  - When a root does run out of steps with budget left, the engine continues it with a "carry on" turn rather than
    ending (#1's cue, bounded by its no-change stop).
  - Log "out of steps" as a crew end reason in `CrewEnds`, so `desk_runs` says it.
- **Size**: S–M. **Release**: yes.
- **Done**: in the app by Neue 1.3.0 (`RunProfile.rootSteps`). Found shipped but still listed as open on 2026-12-23.

### 18. A crew's scouts and workers can read the guide
- **What happened** (same crew): the root asked two scouts for a cold read of the book. Neither had `reader_guide`,
  because it is not in an agent's tool set, so both reported they could not open it. The root did the read itself and
  spent its own limited steps (#12).
- **Change**:
  - Give `reader_guide`'s read actions (outline, read a chapter, paged per #17) to every crew role. They are read-only.
  - Writes stay with the root.
  - Tell the root in its crew note which tools each role has, so it never delegates what an agent cannot do.
- **Size**: S. **Release**: yes.
- **Done**: in the app by Neue 1.3.0 (`ToolTiers.READING_ACTIONS`). Found shipped but still listed as open on 2026-12-23.

### 20. Claude at your desk can prove a number it computed
- **What happened** (2026-12-05): Claude re-ran the guide's odds through `desk_ai_tool hand_odds` and found two rows
  wrong. The corrected chapter was refused: "nothing computed '96.0%'". An operator call's own tool results are not
  evidence: a `desk_ai_tool` write is judged against the newest crew's conversation (its tool results and brief), not
  the operator's calls. The fix had to go through a crew that ran `hand_odds` again.
- **Change**:
  - Operator calls under one `OperatorRun` share a short-lived evidence scope: a `hand_odds` or `calculate` result in
    it proves the number for a write in the same scope.
  - It is still proof by a tool, never by Claude's word (AUTONOMY A1).
- **Size**: S–M. **Release**: yes.
- **Done**: in the app by Neue 1.3.0 (`OperatorEvidence`). Found shipped but still listed as open on 2026-12-23.

### 49. Keep Neue running never starts the app in the middle of an install
- **What happened** (2026-12-08): an update closes the app without the quit file. If the keeper's ten-minute task fires
  while the installer runs, it starts the old or half-replaced build, whose `alive.json` then fails the new one's check
  and rolls a good update back: about one update in ten to twenty with the keeper on.
- **Change**: every update, rollback and restart script holds the quit file while it works and clears it on every way
  out; a start clears it too. Being built for the next release.
- **Size**: S. **Release**: desktop.
- **Done**: in the app by Neue 1.3.0 (`Unattended.HOLD`). Found shipped but still listed as open on 2026-12-23.

### 73. A section cannot be added to a written chapter without rewriting it whole

- **Seen**: 2026-12-08, adding "Changing the count" to a 35-block chapter through `reader_guide`. The only way in is
  `write_chapter` with every old block sent back, and the "said twice in the chapter" check then refused the chapter
  for a sentence two of its own older examples shared, written before that check existed.
- **Change**: an `add_section` action (after a named section, no base needed beyond the chapter's stamp), and the
  repeated-sentence check passing what the replaced chapter already held, as numbers do (#23).
- **Size**: S. **Release**: both tracks (core).
- **Done**: in the app by Neue 1.3.0 (`reader_guide`'s `add_section`, `GuidePages`). Found shipped but still listed as open on 2026-12-23.

### 87. The phone walk's card viewer opens the wrong card about half the time

- **Seen** on 2026-12-14 and 15: `NeueSmokeTest.aPhoneHeldUpright` fails on pixel_7 with "The viewer opened the wrong
  card" after pressing "English text" on the last Side Deck card (runs 49436469869, and on `main` at 89ccab8f), while
  the same app code passes on the next commit (ee0d4ae9, 8d800dcc). Five of the nine finished walks on the Rust branch
  failed, on commits that changed nothing under `app/`, the three whose logs were read with this message; the tablet
  walk passed each time. Not entry 63 (the two-finger undo), a second fault in the same walk. Again on 2026-12-15 in run
  49668967883 on `cec5f6cd`, which changed nothing the APK runs (the duel's Rust port), with the tablet walk passing,
  and on 2026-12-16 in run 49721215716 on `cdb023d0`, which changed only the guide's page files. And on 2026-12-21 in
  run 50895317949 on `58032563`, which changed no Kotlin the APK runs. Its last picture before the failure
  (`phone-10c-face.png`) shows the right card open with its picture drawn, so the message is wrong: what fails is the
  switch to English text after the press. From the next commit the check says every label the window held and keeps a
  picture (`phone-10d-text-missing.png`), so the next failure shows the cause.
- **Cause**, from the next failure (run 50904592433 on `546e4a1e`): the walk, not the viewer. The window held the
  card's words and the button's old label, "English text", at once, which the app never draws, since one state changes
  both; the new label, "Card", was read a moment later. UiAutomation answers from a cache of nodes until an event
  refreshes it. The walk now clears that cache before it reads the window (Android 14's `clearCache`), and waits no
  longer than before. Done once the walk has passed several times running.
- **Change**. Read the viewer's own state when the check fails (which card it shows, and whether "English text"
  reopened the gallery) and log it, then fix what that shows, either the walk's timing or the viewer.
- **Size** S to M. **Release** None if it is the walk; both tracks if it is the viewer.

Done in the walk, no release needed: with the cache cleared before it reads the window, both walks passed on each of the next
three runs (50908360899 on `6cae9fff`, 50940666902 on `2131554a`, 50950765238 on `5918fa30`).

### 74. A crew writing the person's own words is tainted by the provider's own web search

- **Seen**: 2026-12-08, crew 1054d497: a worker told to use no web wrote 16 playbook entries from kai's dictated notes.
  The provider's own web search ran on its connection, so the write is outside-sourced and only kai can keep it; the
  root also looked up rulings against the brief.
- **Change**: a start option "no outside reads" that leaves the provider's web and the rulings tool off for the whole
  crew, held in code, so such a write is reviewable as an inside one.
- **Size**: M. **Release**: both tracks.

Shipped in neue-v1.2.24 / v1.4.99.

### 77. neue's tests share one test home across local runs

- **Seen**: 2026-12-08, operator-loop: UnwatchedScopeTest failed locally after many runs. 3,166 scripted traces had piled up
  in `build/test-home`, which the channel governor read as a spend spike. CI starts with an empty home.
- **Change**: a home of its own for each run, or ai/traces and operator/ cleared for each test class.
- **Size**: S. **Release**: none (tests).

Shipped in neue-v1.2.24 / v1.4.99.

### 78. The phone's crew start has no "nothing from outside the app" switch

- **Seen**: 2026-12-08, after #74: the desk's start dialog and desk_crew have it; the phone's start (RemoteDesk) uses
  CrewForm's default (off).
- **Change**: add the switch to the phone's start, signed with the rest of the start.
- **Size**: S. **Release**: both tracks.

Shipped in neue-v1.2.24 / v1.4.99.

### 76. Give memory back at rest: on, once it is proven free on waking

- **Seen**: 2026-12-08, the same soak: about 130 MB less private memory at rest in either window state, but the first
  minute after waking drew its worst frame at 32.5 ms against 17.1 and made 17 collections against 3, in one pair of runs
  on WARP.
- **Change**: two more pairs of window runs, then on by default with a preference only if waking costs no frame time.
  Until then it stays behind `-Dneue.restGiveBack=true`.
- **Size**: S. **Release**: desktop.

Shipped in neue-v1.2.25 / v1.5.0 (on by default; measured on kai's PC after).

### 79. The soft keyboard put away let go of fields it never served

- **Seen**: 2026-12-08 and 09, neue-ui's focus trace (NeueApp.kt:369 both times): the touch swarm's "keyboard put away,
  field lets go" rule read any fall of the keyboard's inset as the person putting it away. On a tablet walk the first show
  failed and the pool's search let go before the second show finished; on a phone walk a close seen late let go of a field
  taken 0.36 s after it. It is in every shipped APK since the touch swarm.
- **Change**: let go only of the typing session the keyboard served, once it stood up and is put away (`KeyboardLetGo`,
  `softKeyboardState`: settled up, settled down, sliding); keep the trace until a walk proves it. Built as f554866 on
  claude/neue-ui, after neue-v1.2.24.
- **Size**: S. **Release**: both tracks.

Shipped in neue-v1.2.25 / v1.5.0.

- **25, 26** shipped in neue-v1.2.19 / v1.4.95 (2026-12-07): the minute line measures the process, and a page at rest
  draws nothing with the studio holding it to 0. Not yet confirmed on kai's PC: private bytes flat for five hours is
  still owed.
- **38** done 2026-12-08 (CI only, no release): the emulator walk is tried once more when no test began and the crash
  log is empty (`tools/android/walk.sh`), after three such failures in one evening.
