# Two versions on one sync folder

Two or three made-up devices, each run by the tests' program of one version, do what a seed draws (decks, Ai's memory, webs, games, settings, conversations, replays) and
sync by one folder. At the end all hold the same, a further sync has nothing to say, and nothing that was added and never deleted is gone.

1. In a worktree of each version: `zz_cross.rs` as `rust/crates/neue-pages/src/sync/tests/zz_cross.rs`, `mod zz_cross;` in `sync/tests.rs`, and
   `cargo test --locked -p neue-pages --lib --no-run`. Give each worktree a build folder of its own. Never commit either.
2. The two programs as `cross.old` and `cross.new` in one folder, and `CROSS_ROOT=<it> python3 drive.py 1 400 new,old,new 0`.
   The last word is `1` to have a device change its version on the way, which is going back and forward. `PLANT=1` deletes a replay now and then: it must be caught.

What came of 1.90.3 (`b670a5dabc`) beside the second tree (`d65cebbe03`) is in [`review-a.md`](../review-a.md).
