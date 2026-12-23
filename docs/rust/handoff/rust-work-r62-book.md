# rust-work/r62-book: R7.3e, the duel page past the table

Replays, records, Solve this turn, the misplay finder, a duel on two devices and the app's own player at the table. All six are
in, each a commit of its own, with the fixtures and the tests of each.

- **Where it lives.** `neue-pages/src/pages/duel/`: `replays`, `replay_bar`, `library`, `charts`, `records`, `solve`,
  `reviews`, `lessons`, `net`, `online`, `search_seat`, `seat_dialog`, `setup`; `effects.rs`, `work.rs` and `playbooks.rs`
  beside the pages; the socket in `neue-net/src/table.rs`, handed in by each app (`table_over`).
- **Lanes.** `search-versions`, `search-words`, `table-cue`. What is Kotlin's outside `:core` is pinned in
  `neue-lanes/tests/duel_pins.rs`, and every sentence in `neue-lanes/tests/duel_words.rs`.
- **Tests.** `duel_replays`, `duel_records`, `duel_solve`, `duel_review`, `duel_net` (two apps over a real socket),
  `duel_link` (each message read by hand), `duel_search`, `duel_setup`, `duel_eyes`, `duel_shots`.
- **Where R7.3d joins.** `search_seat::ask_the_person` is the one place a choice of the person's inside a search's move is
  asked, and `seat_dialog::combos` the block of "Ai and combos" that is its own. The dice are set aside in the shots
  (`resting_dice` in `tests/common/decks.rs`).
- **Left for later.** Ai itself at the table and its face (R7.8), the playbook's lines as a move order (W.5d), the ladder's
  own runs (R7.8), series (R7.5), and a script whose source changed since it was compiled, which plays nothing (R7.6).
- **Not run here.** `neue-android` is not compiled on this machine: its `shell.rs` hands in the network, so CI has to.
