# A crash that keeps coming back tells kai (entry 24, with the table of 27)

**Now.** On 1.2.18 the app ended 17 times in 43 hours with one fingerprint, and told nobody. The note at opening is made
from `crash.txt`, which only a crash the app caught writes. An end the system made leaves an entry in the crash journal alone,
and nothing reads the journal but Claude, when asked.

**What will happen.** One pure function, `crash::crash_pattern`, reads the journal's entries into runs and patterns:
- **A run is a launch, counted once.** Entries of one launch are one run, under the kind that says most: caught, then native,
  then unclean. The memory guard's entries never count.
- **A pattern** is a fingerprint's runs: how many, the first and the last, and the middle gap between their starts. A run's
  start is its own "started" stamp, never the entry's time, which for an unclean end is the next launch's.
- **It is worth a note** when three of its runs were written down within 24 hours of now. One note a fingerprint a day, kept in
  `crashes/told.json`: this device's, like the journal.

**The words**, on the desk at opening, once the journal has this launch's own entry:
- A crash: "Neue has closed after the same error 17 times in 43 h, about every 2 h 30 m. Claude at your desk can read it:
  crash c51fbdbd8f."
- An end the app could not catch, whose one fingerprint covers the PC being switched off too: "Neue has ended without closing 5
  times in 20 h, about every 4 h. If you did not switch the PC off, something is ending it."

**For Claude.** The same function gives `desk_crashes` its pattern in a line and 27's table: for each run its start, how long it
ran, version, page and what was running. How long it ran is read from the last line of its own log.
The operator's server and the daily digest are not in Rust yet (R6.8): the lines are made and tested, and wait for them.

**Touches.** `neue-core/src/crash/crash_pattern.rs`, new; `neue-host/src/crash.rs` (reading, and what was told);
`neue-app` (the note, after the journal's thread is done).

**Proof.** Entries made as the 17 were; one launch with two entries; a guard's entries; three ends in 25 hours, which say
nothing; a second launch the same day, which says nothing; a `told.json` that cannot be read, which tells once more; a clock
set back.

**Lanes that move.** None. It stands beside `crash-journal` and `crash-status`.

**What it does not do.** Make Keep Neue running wait longer between starts: that changes a script nobody watches, and is a piece of its own.
Say memory: the Rust log has no line a minute yet (R8).
