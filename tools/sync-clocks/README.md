# Devices whose clocks do not agree

Two or three devices change settings, Ai's memory, Prep's games, a deck and Ai's voice, sync now and then, and see each other's
changes late and in part. Their clocks are an hour, a day or a year apart, jump, or one device is put back to an older copy of
itself. Then everything is carried and synced until nobody has more to say, and what was written, taken out by nobody and is
nowhere is lost.

Each setting is set by one device alone, so what it said last should stand. A file that is one thing is lost only when it was
not edited over and no copy of it was kept. The plays are made to tangle: their counts compare two engines, and are not how
often anything is lost in use.

```
tools/sync-clocks/play.sh kotlin <commit> build/one.txt 1000      # the Kotlin app's engine as <commit> has it
tools/sync-clocks/play.sh rust <commit> build/other.txt 1000      # the Rust app's
tools/sync-clocks/told.py build/one.txt build/other.txt           # what each lost, and what only the second did
cmp build/one.txt build/other.txt                                 # the two apps end every play the same
```

`SyncClocksPlay.kt` and `sync_clocks.rs` roll the same dice, so a seed is one play in both languages and on every commit. They are
copied into a checkout of the commit and are no test of the repository. The Rust half needs B900, and so a commit that has it; the
Kotlin half plays older ones too. To try a change, commit it and name that commit.

**Beside an older app** (`mixed.sh`):

```
tools/sync-clocks/mixed.sh <commit of before> build/as-now.txt 111      # every device runs that commit's engine
tools/sync-clocks/mixed.sh <commit of before> build/mixed.txt 010 150   # the tablet does, the desk and the phone run this tree's
cmp build/as-now.txt build/mixed.txt                                    # beside an older app all goes as it did
tools/sync-clocks/mixed.sh <commit of before> build/kotlin.txt 040 150  # the tablet is the Kotlin app of 1.3.9
```

Who runs what is a figure for the desk, the tablet and the phone: 0 this tree's, 1 the older one's, 2 the older one's until a step in the
middle, 3 the other way about. 4, 5 and 6 are 1, 2 and 3 with the Kotlin app's own engine as the older one, of `KOTLIN_AT` or else of `neue-v1.3.9`:
7 is this tree's that goes back to the older one's in the first half and comes forward again a third of the play later, and 8 the same with the Kotlin app's;
its test (`SyncClocksServe.kt`) starts the play and answers it, a sync at a time, over a socket of this computer. `CUTS=1` has the store go away now and then in the middle of a sync, `SEED=20` plays that one alone, and `SHOW=1` says
each step of it, and `WHY=1` of each setting that is lost whether its last word was set unseen of the one that stands (of a switch, which has two words alone, that says nothing). Two kinds are added: `shared`, a setting every device may set, and
`marks`, a guide's notes.

A kept copy of a deck goes out in the sync that makes it, as it does from the app's library (B1236). One device is put back in three ways: "items", its files and not
what it had agreed; "state", both; and "afresh", its files with nothing agreed, which is what the app makes of a library put back alone: the library carries a mark
(`neue-pages/src/sync/memory.rs`). So "items" stands for files beside the library, and for nothing that is in it.

**A device put back** from a newer Rust app to Kotlin's (6) leaves its list as it stands until it has something new to say, where the Rust app writes
it at once; so these plays go other ways than those of 3, and only what is lost can be compared.

Not played: settings one level down.
