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

**Beside an older app** (`mixed.sh`, in Rust alone):

```
tools/sync-clocks/mixed.sh <commit of before> build/as-now.txt 111      # every device runs that commit's engine
tools/sync-clocks/mixed.sh <commit of before> build/mixed.txt 010 150   # the tablet does, the desk and the phone run this tree's
cmp build/as-now.txt build/mixed.txt                                    # beside an older app all goes as it did
```

Who runs what is a figure for the desk, the tablet and the phone: 0 this tree's, 1 the older one's, 2 the older one's until a step in the
middle, 3 the other way about. `CUTS=1` has the store go away now and then in the middle of a sync, `SEED=20` plays that one alone, and `SHOW=1` says
each step of it. Two kinds are added: `shared`, a setting every device may set, and `marks`, a guide's notes. The older engine there is the Rust app's;
that Kotlin's does the same is what `play.sh` with `cmp` and the lane `sync-engine` say.

Not played: settings one level down.
