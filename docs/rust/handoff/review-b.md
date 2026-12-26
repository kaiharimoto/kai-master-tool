# review/b: reviewer B

**Part**: R6.7, R6.8, R7.6, R7.8, R7.12 and R7.14 ([the brief](../../harness/briefs/review-b.md)).

- **Machine**: JDK 21 and Rust 1.97. Android's SDK is left unused here. `:core`'s tests
  run without it (`-Pmastertool.android=false`, `ANDROID_HOME` unset); the lead starts CI for `:neue`'s tests. Maven answers
  429 at times: wait a minute or more and run Kotlin again.
- **Desktop 1.3.2 and Android 1.5.8**: built from `0bb9bc0bd` with my word. All of `:core` passed on it (5,217).
- **`hunt/ai`'s Rust half**: passed at `f20cfe420` merged with this branch (333 lanes with 0 differing, wrong ports 423 of 423 in
  eleven lanes, tests, clippy, fmt). Its later Kotlin is critic A's.
- **Passed on 24 December** (each read whole; what fails on them is the base's own)
  - R6.7g and the World's conversation, `6a219987b` with `059f3ffc2`: the whole gate, 399 lanes with 0 differing.
  - A package of Ai's code let in only where it answers its own example, `33ae51aa9`: Kotlin and Rust, wrong ports 73 of 73.
  - R7.15, `ea4dcafcd`. `rust-work/r62-book`, Ai's code tools and the sync over the switch, `8888591d1`: the round trip itself
    (`tools/rewrite/stores.sh`) is its builder's run.
  - R7.8f, `b1d17dacf`. Its record is in its builder's note, `usability-practice.md` beside this one, and wants copying to [R7.md](../R7.md).
  - `rust-work/r67c`: `4043369a7` (Present with Ai, a card's effect asked for), `af3a90761` (what a window says that reaches no
    model), `27cf87342` (words picked out by dragging, with `Ctrl C` mended) and `f67060d7a` (its odds and ends, B840 among them).
  - `usability/practice`: `fd637a0df` (the Lounge's passcode in the first setup) and `ca8221a8e` (B756 in Rust).
  - The lead's joins from `f17ad46c3` to `b44d8b3ed`, read by `git show --remerge-diff` and counted line by line: nothing of either
    side is lost.
  - `rust-work/r62-book`, Ai in the Lounge's rooms, `768d173f9`; the Kotlin merged into it is critic A's.
- **`hunt/platform`** is reviewer C's from the hash after `032659dae`.
- **Read, no fault, tests run by others**: R6.8b's operating half at `b3ef1781f`, never run on Windows or a Mac; R7.12 at
  `df686e3e8`, reviewer C's since `7d370c9e5`.
- **To do at the switch** (R8): `sync::take_over` must be called at the first start before anything syncs, or a deck deleted since
  the last sync comes back.
- **On `7e5f5dc36` alone these fail** (24 December, 18:50 UTC): `present_asked` (its kept file is to be written again), `study`
  ("videos that cannot be watched": a picture Kotlin keeps is missing), `settings_remote` (line 501), `ai_panel_pins`,
  `tools_pins`, and `neue-ai`'s `kotlin_pins` (line 309).
- **B720** is mended in both apps and joined (`27012f071`).
- **Passed on 25 December**: `usability/practice` `c6ae72008` (several decks dropped are one question, B871); `rust-work/r67b-apps`
  `32df0f76e` and `292ccb0a5` (a Keystore that is away, on Android 8 to 11), by reading Android's own source and not on a device;
  the lead's joins from `b44d8b3ed` to `bb350779e`, with faults planted where two met. One of those is told by no test: what is half
  written to Ai, kept as the app closes on a desk (`Host::closing`).
- **Sent back**: the soak `27fefe8e2` (since mended and joined; the mends are not read by me), and `rust-work/r713` `97a05095c`. Its script
  is good: with `app/` gone the workspace builds and passes on Linux. Two things in what writes the kept answers are to be mended:
  `NEUE_ANSWERS_INTO` given the repository's own folder writes over them with Kotlin still there, and a picture the Rust app wrote is
  held to the wide bounds made for Kotlin's. On `bb350779e` its script has also to learn of `neue-android/tests/wiring.rs`.
- **On this branch, over `bb350779e`, for the lead to take**: `84c9983eb` (a closing window keeps what a phone out of sight keeps),
  `733b7daff` (B757), `73464284d` (B758), and B759 after it.
- **The merged app as a stranger to it** (`c6ae72008`): about 180,000 made-up presses, keys, drags, drops and waits over all the pages, on
  a desk, a tablet and a phone either way up, and some 85,000 more on Prep's neighbours one at a time (Settings, Decks, the World, Ai's
  panel with no model behind it). Nothing broke, and nothing at rest was drawn otherwise when laid out again. The same on Duel and on
  the builder alone was cut off by its time and had found nothing. It looks for what breaks and not for what is unlike Kotlin.
- **Next**: r713's mends.
- **On this machine**: `rust/target` filled the disk at 38 GB. Its old test programs in `debug/deps` can go; the libraries stay.
- **Two small mends of mine** are on the lead's base at `758caf0c2`: an em space after a name typed at the duel table, and where
  the crew's lane ends a stopped task. Random inputs 62250 to 62499 found both.
- **For the patch after, passed** (oldest first): `255b103b1`, `e858d328a`; `c94041bb6`, `d99f557dd`, `5bbd0f53e`, `173a977bd`;
  `c4a161be5` (B318); the Kotlin of `52f57b6f7` (B521: CI must compile it). `:neue` whole passed on `173a977bd` (739, its builder's
  run). **By reading only, not run**: `4a916a78d` with `4a1f42808` and `61e9a2288`; `4767850be`, `22237b55c`, `cca6c4c32`,
  `3d7115195`, `f605df4e4`, `05087b535`.
- **Small, still open from R6.7a**: `ai/video` reads three answers with `json::parse`, which takes a key without quotes, where
  Kotlin refuses it (`gemini_video.rs` `read` and `names`, `you_tube.rs` `title_of`).
