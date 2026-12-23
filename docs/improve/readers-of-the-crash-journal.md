# Every reader of the crash journal says what it makes of each kind (entry 29)

**Before.** The memory guard's notes went into the journal as a new kind. Three readers counted each as a crash, so three notes after an update would
have rolled it back. A review caught it, not a test.

**Now.** `neue-host/tests/crash_readers.rs` holds two lists:
- **Kinds**: each kind of entry, and whether it is a crash. A kind declared in `crash_entry.rs` with no row fails the test. A kind this build has never
  heard of, as a newer one may write, counts as a crash.
- **Readers**: those that count crashes, each asked with three entries of every kind, and those that only hand entries on or show them. The test
  reads the crates' own code, so a function that starts to read the journal fails until it is on a list.

**Tried.** Five mistakes planted, five caught: a new kind; a new reader; and the guard's notes counted by the pattern, by the crash report at start, and by
the launch that writes down an end nobody caught.

**What it does not see.** A reader that gets the journal under another name, by an import renamed or a type wrapped round it. The Kotlin app's readers: when
the operator's are ported (R6.8), they fail here until they are listed, which is the point.

**Lanes that move.** None. It is a test alone.
