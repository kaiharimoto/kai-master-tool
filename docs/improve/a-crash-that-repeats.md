# A crash that keeps coming back tells kai (entry 24, with the table of 27)

**Now.** On 1.2.18 the app ended 17 times in 43 hours with one fingerprint, and told nobody. The note at opening is made
from `crash.txt`, which only a crash the app caught writes. An end the system made leaves an entry in the crash journal alone,
and nothing reads the journal but Claude, when asked.

**What will happen.** One pure function, `crash::crash_pattern`, reads the journal's entries into runs and patterns:
- **A run is a launch, counted once.** Entries of one launch are one run, under the kind that says most: caught, then native,
  then unclean. The memory guard's entries never count.
- **A pattern** is a fingerprint's runs: how many, the first and the last, and the middle gap between their starts. A run's
  start is its own "started" stamp, never the entry's time, which for an unclean end is the next launch's.
- **It is worth a note** when three of its runs were written down within 24 hours of now, and the newest is of the version
  running now: an update may have mended the ones before it. One note a fingerprint a day, kept in
  `crashes/told.json`: this device's, like the journal.

**The words**, on the desk at opening, once the journal has this launch's own entry:
- A crash: "Neue has crashed the same way 4 times in 9 h, about every 3 h. To have it looked at, press Report an issue in Settings and give it this number
  alone, since that page is public: 1a2b3c4d5e."
- An end the app could not catch, whose one fingerprint covers the PC being switched off too: "Neue has ended without closing 17 times in 43 h, about
  every 2 h 30 min. If you did not switch the computer off, something is ending it." And the same way to have it looked at.
- It said "Claude at your desk can look" before, which means nothing to someone who has no operator (pair B's builder, reading as a stranger). When Save
  diagnostics is in Rust, it can be offered beside this: the log goes in a file kai can hand on, never on the public page.
- **It stands until kai presses "Got it"**, and only that writes it down as told. Keep Neue running starts the app at night, and a note
  that went by itself would play to an empty room and then be silent for a day.
- It takes the place of the last crash's own note, and comes after the crash report's window when that stands first.

**For Claude.** The same function gives `desk_crashes` its pattern in a line and 27's table: for each run its start, how long it
ran, version, page and what was running. How long it ran is read from the last line of its own log.
The operator's server and the daily digest are not in Rust yet (R6.8): the lines are made and tested, and wait for them.

**Touches.** `neue-core/src/crash/crash_pattern.rs`, new; `neue-host/src/crash.rs` (reading, and what was told);
`neue-app` (the note, after the journal's thread is done).

**Proof.** Entries made as the 17 were; one launch with two entries; a guard's entries; three ends in 25 hours, which say
nothing; a second launch the same day, which says nothing; a `told.json` that cannot be read, which tells once more; a clock
set back. In the host: three launches that never closed, with no `crash.txt` among them, are told once. **Not tried:** the note in a window, which
needs an app that was really ended three times.

**Lanes that move.** None. It stands beside `crash-journal` and `crash-status`.

**What it does not do.** Make Keep Neue running wait longer between starts: that changes a script nobody watches, and is a piece of its own.
Say memory: the Rust log has no line a minute yet (R8).

**Later.** The critic asks that *Report an issue*, pressed after such a note, already has the crash's number in it. A note keeps its words and one action and nothing of what it is about, so
the app would have to keep the number apart from the note: more than the line or two it was asked for in, and left.
