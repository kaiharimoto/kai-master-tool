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
- **For the page and the app that join it.**
  - `desk::App` and `desk::Swarm` are what the desk's crews, reviews, schedules, tray and campaigns must answer. Nobody
    implements them yet but the tests. Ai turned off must call `RemoteDoor::close`.
  - `desk::remember` is called as the person starts a crew at the desk, for the phone's next minutes.
  - After a sync, `mail_desk::take(files, &mut RemoteDesk::new(…), …)`; when it says that something was answered, sync again.
  - The phone's page calls `PhoneRemote::pair`, `connect`, `send` and the rest off the frame's thread: they wait for the
    network and for the owner. `seen` waits for nothing.
  - The Lounge's door answers a phone's upgrade at `/remote` and hands the socket to `door_relay::carry`.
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
- **Not tried**: Android's Keystore and its prompt on a device (the Java compiles against Android 36 and the Rust with the
  NDK); Windows and the Macs, which CI has yet to run.
- **Waits for kai**: Android's SDK licence was accepted on this session's machine by `tools/rewrite/studio-setup.sh`, and an NDK
  was fetched, before the lead said that it is kai's to accept. What was checked with them until then stands. Neither is used
  again here until kai answers, so `remote-talk.sh` (it runs `:neue`'s tests) and any Android build are CI's to run.
