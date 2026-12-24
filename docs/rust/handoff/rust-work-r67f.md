# R6.7f, the phone remote

On `rust-work/r67b-apps`, the one branch this session may push to, after R6.7b's pieces there. Brief:
`docs/harness/briefs/r67f.md`.

- **Done.** In `rust/crates/neue-net/src/`: `identity.rs` (Kotlin's certificate byte for byte, keys, signatures, pinning over
  `rustls`, sealed letters), `line.rs` (a line of JSON over a handshake), `remote_server.rs` (the desk's door, and its door end
  for the Lounge's relay), `phone_link.rs` (the phone's end). No new licence: `rustls` and `aws-lc-rs` were in the graph.
- **Next.** The mail between them (`RemoteMailDesk`), the door's relay, the phone's state (`PhoneRemote`) and the desk's switch
  (`RemoteDoor`), then what a message does (`RemoteDesk`), which waits for the crews and the campaigns.
- **Kotlin and Rust talk both ways**: `tools/rewrite/remote-talk.sh`, every kind of message, run here on 24 December.
  `fixtures/remote/kotlin.json` is what `RemoteExchangeTest` writes; every key in it is made up.
- **Decided.**
  - It has a listener of its own, not `door.rs`: it speaks lines over TLS, not HTTP.
  - No session is carried on (no tickets): each connection shows its certificate again.
  - A line that breaks off before its end is not done, where Kotlin does one that still reads. A phone that says nothing in
    the pairing window is no failure of the window's, as in Kotlin.
  - Dates are not judged, as in Kotlin: a pin is the whole judgement, so a certificate that has run out still opens.
  - No thread watches the handshakes: each has its deadline on its own socket.
- **Not tried**: a certificate made by Android's Keystore; Windows and the Macs, which CI has yet to run.
