# R6.7f, the phone remote

On `rust-work/r67b-apps`, the one branch this session may push to, after R6.7b's pieces there. Brief:
`docs/harness/briefs/r67f.md`.

- **Done.**
  - `rust/crates/neue-net/src/`: `identity.rs` (Kotlin's certificate byte for byte, keys, signatures, pinning over `rustls`,
    sealed letters), `line.rs` (a line of JSON over a handshake), `remote_server.rs` (the desk's server, its door end, and
    `addresses`), `phone_link.rs` (the phone's end), `door_relay.rs` (both ends of the way through the Lounge's door).
  - `rust/crates/neue-ai/src/remote/`: `phone_remote.rs` (the phone's state, and its letters through sync), `mail_desk.rs`
    (the desk's side of those), `desk.rs` (what a phone is shown and what each message does), `remote_door.rs` (the desk's
    switch).
  - `rust/crates/neue-android/`: `PhoneKeys.java` (the Keystore's two keys and the owner's prompt), `remote_keys.rs` (Rust's
    way to it), `approvals.rs` (its answers in Kotlin's words).
- **Joined to the app.**
  - `neue-pages/src/remote.rs` holds what Settings shows, and `pages/settings/remote.rs` draws it as Kotlin's topic is drawn: on
    a desk the switch, the network, the pairing code and the phones; on a phone the desk it is paired with. The network is in
    neither: a `Desk` and a `Phone` are handed in.
  - `neue-app/src/remote.rs` is the desk's door: `RemoteDoor` over `Standing`, its identity among the app's keys. A keys file
    that does not read keeps the door shut, and is not written over.
  - Ai turned off shuts the door at once, wherever it is turned off: `remote::follow` is called as any settings are taken on.
  - `neue-ai/src/remote/standing.rs` is `desk::App` over the files: schedules and a crew's writes
    (`neue-ai/src/crews/`), and the person's taps.
  - `neue-android/src/remote.rs` is the phone's side: `PhoneRemote` over the app's files and `PhoneKeys.java`, its scan of a
    desk's code asked through `asks.rs` as a deck's is, and read for no deck.
  - On `rust-work/r67b-apps` alone, 39e4e8371, to be joined after `hunt/duel`: `neue-app/src/lounge.rs`, the Lounge's door
    carrying a paired phone to the desk's own while the person has "Also through your door" on and both doors are open.
  - `neue-pages/src/remote/panel.rs` and `swarm.rs`: the phone's page (`RemotePanel`, `SwarmPanel`), opened from Settings. Every
    press is called by what it is on, and a print is worked out from the feed the page drew. R7.8c leaves both to this branch.
  - `DeskFollow.java`: with the page closed, a foreground service keeps the line while something goes on the desk, and a
    notification says when it asks or a run ends, naming nothing (`AiWorkService.kt`'s part for the remote; Ai's own answers
    out of sight are not in it). It brings four permissions, which the Android check now counts.
  - Held once by hand to Kotlin's picture `desk-tall` of `rust-work/r713` (bd74601cc): every row of words on the same pixel. As
    those pictures reach this branch: a test over all of them, then `neue-pages/src/ai/remote/`, a second drawing of the same
    page made there meanwhile, is taken out, and what its tests ask more is kept.
- **Waits for others.**
  - The window's own crews. R6.7d (`rust-work/r64b-studying`, which owns `neue-ai/src/crews/`) has answered `standing::Runs`:
    `remote::on_desk::OnDesk`, to stand in place of `NoneRuns` in `neue-app/src/remote.rs`, with `Standing::over(crews)` so that
    one hand holds the reviews and the schedules. It wants a `Begins` of the window's (a new conversation with the brief, its
    crew begun) and its `Follows`, which come when the window makes the crews. Until then a phone that starts one is told that
    it does not run in this version yet. `desk::remember` is called as the person starts a crew. Undoing a book's write takes
    the book's lock in Kotlin; whether it does there is to be looked at as the two are joined.
  - R7.10b (`release-prep/installs`), two calls from its sync centre: `neue_pages::remote::synced(app)` as a sync ends (a desk
    takes in its phones' letters on a thread; a phone's open page reads what came), and, as the window ticks,
    `neue_pages::remote::owes_a_sync(app)`: true once after a letter or an answer was written, to be synced quietly where the
    person lets it by itself (`prefs.auto`).
  - R7.8d: the switch that turns Ai off.
- **Kotlin and Rust talk both ways**: `tools/rewrite/remote-talk.sh`, every kind of message.
  `fixtures/remote/kotlin.json` is what `RemoteExchangeTest` writes; every key in it is made up.
- **Decided.**
  - It has a listener of its own, not `door.rs`: it speaks lines over TLS, not HTTP.
  - No session is carried on (no tickets): each connection shows its certificate again.
  - A line that breaks off before its end is not done, where Kotlin does one that still reads. A phone that says nothing in
    the pairing window is no failure of the window's, as in Kotlin.
  - Dates are not judged, as in Kotlin: a pin is the whole judgement, so a certificate that has run out still opens.
  - No thread watches the handshakes: each has its deadline on its own socket.
  - Through the door, TLS goes inside the WebSocket's frames themselves, with no port on the phone as Kotlin's has.
  - `if-addrs` lists the desk's networks, since the standard library lists none. On Windows it says "Wi-Fi", where Java says
    the adapter's description.
  - A line opened anew while the owner still thinks is not closed by the old one's end, which Kotlin's may be.
  - On Android an activity that goes while its prompt waits answers no; in Kotlin the wait goes with the screen.
  - When a phone was last here is written `yyyy-MM-dd HH:MM`, where Java writes it as the computer's language does.
  - A line that ends by itself (the network lost, the desk gone) is said to be gone at once, and nothing is followed over it;
    Kotlin finds out at its next message.
  - A handshake that fails is logged, at most once a minute; Kotlin says nothing of it.
  - What cannot be written is said, and nothing is done on it: a letter is not done before it is written down as seen, and a phone
    whose certificate could not be kept is not paired. A file that is there and does not read is not taken for none, nor
    written over. A letter done whose answer could not be written is not done again; since
    24 December its answer is owed and said at the next sync.
- **Taken from other branches, as they stand**: `lock.rs` of neue-profile, and `secrets.rs` of neue-store with its test and its
  place in the coverage law (r68a); `qr.rs` and its fixture (r712).
- **Checked for Android here** (24 December, after kai accepted the SDK's licence at 04:22 UTC): clippy for `aarch64-linux-android`
  over neue-android; `DeskFollow.java`, `PhoneKeys.java`, `Rust.java` and `Say.java` against Android 36; the manifest and the
  resources linked, with seven permissions; the signatures Rust calls by are those Java has. The whole APK is CI's: its
  build fetches the platform verifier's Java half from another project on GitHub, which this session may not reach.
- **Not tried**: anything on a device or an emulator: the Keystore, its prompt, the service, a refused `startForeground`, and a
  run followed for over half an hour (B540, on `hunt/platform`, comes first). Windows and the Macs, which CI has yet to run.
