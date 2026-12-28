# usability/practice

**The redesigns to choose from are `docs/usability/ready.md`** (26 December): thirteen commits, each but the last on the lead's base c5d547556 by itself, Rust alone. hand 56959d8e7, paste 04666387b, setup 07311d85d, event 20f10fa4d, duel b048ae6cb, ai 475c4f743, guide ed3a56804, index 5a66fbce0, empty 4567ba75b, whole 655559218, siding 561a19b90, name d127afc10, and two 46a151f1a on top of whole.
They are joined at this branch's tip, which also says how the pasted deck and the shorter setup go together (`start.rs`, `imports.rs`).
What stood here before (`51d58dfd9`, `usability/first-deck`, the event, Ai and the guide on this tip) is in them; take these and not those.

- **Checks:** each alone: fmt, clippy with every target of neue-core, neue-host, neue-lanes and neue-pages, and the tests of what it touches. All together the same, with
  neue-pages' own tests and sixty of its suites, neue-host's system and window, and neue-lanes' coverage. Not run: the workspace whole, the parity lanes themselves, an APK, Kotlin. neue-android's clippy (x86_64) is clean on the pasted deck and on all together.
- **Kept pictures:** at c93e80b3c the base passes `duel`, `settings`, `webs`, `ai`, `ai_setup`, `reader`, `building` and `decks` shots, `frame`, and the scripts of Prep, Siding and Format. The
  page names how many each redesign moves.
- **hand, event, index, empty, whole and siding are the mended ones** (26 December, after critic A's record, `docs/improve/eleven-redesigns.md` on `improve/a-critic`). What was offered before them stands at
  `5b883885f`; take these. The other five are as they were.
- **Four strangers on a phone** (upright 27 presses, lying down 44, siding 47, a duel for two lying down 57): the page's last section. What they found in the app as it stands is mended apart, each on the lead's base: B1280 (Kotlin 1093cd388, Rust 0dc9a4853) and B1292 (30ff1a315).
- **B1202** (a phone told that the app waits) and the greeting of the first start (4e6ffdce1) are joined by the lead.

**Below is what was written before that day.**

**The redesigns are at `51d58dfd9`, in this branch's history and no longer at its tip.** From the commit after it the branch is the lead's base
(`ef8d825da`) with these documents, and R7.8f on top, since this session may push to this branch alone. To take the redesigns, join
`51d58dfd9` itself: joining the tip does not bring them.

**The event redesign is on this branch's tip again** (c7dce62bb and after), on the lead's base 56fc9b34a: `docs/usability/event-week.md` has its
four strangers, before and after. It is Rust alone and a proposal, so `prep`'s and Format's recorded windows (`webs_shots`) differ there from
Kotlin's on purpose. To take the faults without it: 28579993f, 983f88705, 042fb1b20 (B980 to B982), and B983 and B984 as the lead is told.
Two worktrees that share one target folder take each other's builds for their own: touch every crate's `lib.rs` when going from one to the other.

**Ai and a guide** (25 December): `docs/usability/ai-and-guide.md`, three strangers, 106 presses to 40 at a desk and 78 on a phone. Built in Rust on this branch alone, from the
designs on `usability/guide-ai`: Ai's setup by who a person is (`ai/setup/way.rs`), cost in money (`ai/context.rs`, `ai/usage.rs`), a guide begun and added to by hand and Share
(`reader/adding.rs`). So `ai_setup_shots`, `ai_shots` and the reader's recorded bars differ from Kotlin's on purpose. Mended in both apps apart from it: B987 to B989, B1030 and B1031 (B1032 was the same as B957 and is taken out). My numbers
go on at B1033, up to B1039. The pretend Google the strangers used is not in the repository: a TLS server for `generativelanguage.googleapis.com` in the app's own network namespace
(`unshare -n -m`, a bound `/etc/hosts`, `SSL_CERT_FILE`), answering by rule in the shape of `tools/perf/fake_deepseek.py`.
**No network** (25 December): a fourth stranger, in the same document. The network's own namespace is started with nothing in `/etc/hosts`, and the pretend Google comes up later.
**Three devices and an update** (25 December): `docs/usability/three-devices.md`. **B1086** (the update window's notes in plain words, `ReleaseNotesText` and `update/notes_text.rs`) is on
this branch, both apps, for the first base after 1.3.7.
**One duel against the app** (25 December): `docs/usability/duel-against-the-app.md`, a stranger on the desk before and one on a phone after. In Rust on this branch, a proposal for kai
(277ad705f, 5bdb17eb6): *The app* in New duel (`pages/duel/setup.rs`), with a deck of plain monsters made from the pool (`plain`), so `duel_shots`' New duel and bar differ from Kotlin's on
purpose. Apart from it, in both apps: B1033 and B1034 (e431a0721, 92f604e8a). B1035 (the search leaves face-down monsters alone) is a row, open in both. My numbers are used up (B1039).
**The user guides for the app as it is** (25 December): `docs/help/README.md` lists them. The first launch, importing and an event are from the lead's base ead288a3a, walked on the desk and followed by one
reader, whose stumbles are mended; the phone's parts of importing are looked at only as far as its menu. `event-redesign.md` is the event as it is in the redesign.
The four after them, `duel.md`, `lounge.md`, `sync.md` and `backup.md`, were each followed by a stranger with that page alone, who reached their goal; what they stumbled on is mended in the words, which
nobody has read since. The Lounge was walked with the desk's app and Chromium in one namespace with a made-up network (a `tap` device at 192.168.1.20): the way with an own address was not walked, no phone was.
Found on the way and mended in both apps: B1036 to B1038 (22ec04b3d); in Rust alone B1039 and the drawer that opened where the last card was left.
**Open:** the friend's page says "kai" whoever hosts (told to r712), and at a shared table no box applies an attack, in both apps.
**The app's turns at *Slow*** have been watched by a stranger, who could follow them (`duel-against-the-app.md`, last section).
**Undo before the app** (26 December): **B1160** is mended in both apps, on the lead's fcde6ddaa: 88fa2aa40 (Kotlin), b64307759 (Rust), 9592ebb2e (pins), 53b123eeb (rows). A table
reached by Undo or Redo cues nobody until the person has moved or asked. Critic A said yes to these. After that reading, 428db3b63 (Kotlin) and 68eaa8bd2 (Rust): an answer to the person's
own words goes on through Undo and moves nothing, and no turn Ai has played is asked for again. B1035's row holds the positions the search's mend is held to.
**The words of sync's deletions, refined** (B1036, B1038): 29e9f5957, 0c9becebc and 5c676875f, on top of 0ff8961f6 to 850d540c5, to be lifted together with them. B1151 is a row alone.
**The guides walked again on the Rust app** (28 December, 5dc23857d) and a new reader on Shootout: `docs/usability/before-the-switch.md`, with ten lines for after it. `install.md` has had its
new reader and is mended. When `siding` 561a19b90 is joined, `docs/help/siding.md` loses its line on the deck that moves, and the name beside Siding as opens the list again.
**Next:** nothing until the switch.

Usability of practising (test hand, duel, replay, Shootout) and preparing (event, field, siding, drills, decklist, the day).

- **Done:** five strangers, one at a time: practising on 1.3.0, the redesigned test hand, preparing on 1.3.0, both redesigns
  together, then a duel with a friend. **The test hand and the event's field have held up.** Findings in `docs/usability/`.
- **Built in Rust, on this branch:** New duel asks who you play; New, Previous and Next hand; a card's menu stays under the
  pointer; two players told apart by name; the deck stays still while siding; Shootout's answers whole on a phone; an event's
  field typed on Plan; Siding lists that field; the Decklist page says when a deck is not legal; rounds logged or removed can
  be undone. To take the pages without the code, take `docs/usability/` by its path.
- **User guides** for the two that held up, as they are in Rust on this branch: `docs/help/test-hand.md`, `docs/help/event-redesign.md`. A
  newcomer has followed both and could do both; what they stumbled on is mended. They go out with the rewrite, not before: 1.3.0 does not work this way.
- **The phone** is counted on the desktop's preview: `docs/usability/phone.md`.
- **The phone has held up:** an eighth stranger did seven of seven goals on the Rust build with no help. The seventh could not type,
  by a fault of my own set-up. For a phone's window take `NEUE_PREVIEW_PHONE=390x800` from `usability/first-deck` (4967c571), with
  `WINIT_X11_SCALE_FACTOR=2`; without a window manager give the window the focus (`xdotool windowfocus`), or no key arrives.
- **B189** (a test hand does not say which deck it is, and its foot is cut): mended here. The deck's name stands where "Player 1" did, on a phone after "Duel" in the bar.
  On a phone the hand stands whole, upright and lying down (`Asked.whole_hand`, not Kotlin's). At a desk a fifth of the hand
  stays under the window's foot, on purpose and the same in Kotlin (`DuelLayout.kt`, `HAND_CUT`); Kotlin says "Player 1" too.
- **Joined** with `usability/first-deck` at 7c5776dd (Duel in the phone's tabs) and the lead's branch at 32886761.
- **One opponent has held up** (pair B's `improve/one-opponent`, 6d637c5d): a ninth stranger on the desktop, a tenth on a phone from an
  empty library, eight of eight. Its guide is `docs/help/siding.md`; it describes that branch, so it goes in with it. A newcomer
  has followed it and could do it; its sentences are mended, and the three faults of the page they met are mended at pair B's
  898b77b2, which the guide now describes. Its pictures are drawn by a copy of that branch's `examples/one_opponent.rs`, all cards made up.
- **Meant to differ from Kotlin:** the last section of `docs/usability/phone.md`.
- **The soft keyboard** (Android), read in the code and mended; **no emulator or phone has shown it yet** (`walk.sh` step 8b does):
  - A page's own field was taken for the Builder's search, so the keyboard's Enter did nothing on Prep, Siding, Format, Shootout, Settings
    and Duel: a deck expected could not be put down. Now it is Enter (`Keys::Page` in `neue-android/src/shell.rs`), a new line in a note,
    and the keyboard put away lets the field go.
  - No page but the Companion moved for the keyboard. Now `App.ime` is taken from the page's foot where the page names its field
    (`Page::typing`: Prep, Format, Siding, Shootout, Settings, and the duel's log), the field is scrolled into sight, and dialogs, the palette and the notes
    stand clear.
  - Checked: neue-android's clippy for x86_64 with the NDK r27d, clean. No APK was built.
- **At the next join:** the pages' hunter mended the fields over the keyboard as well (`hunt/pages` 5681a7239: `log::rail`'s `covered`,
  `Page::typing`, `App::ime`). Take that way and drop the one here, but keep `walk.sh` step 8b and the tests.
- **The walk** on e8afdcca (run 51438204458): the phone passed all 163 checks, 8b among them. The tablet failed 8b alone: its keyboard
  is more than half the page, and the room given up was capped at half. Mended (`LEAST` in `shell/mod.rs`); the walk wants one more run.
- **The whole app walked at `fe9810249`**, desk, phone, a phone lying down and the keyboard alone: `docs/usability/whole-walk.md`. Three faults are the
  rewrite's: a hand not drawn until the pointer moves (the duel's session), Tab and Enter reaching the page under the setup (the pages' hunter),
  and a setup step that says Ai is not here (the lead). Two entries for the running list wait in `docs/usability/for-improvements.md`.
- **R7.8d reviewed: yes at 3112d5497** (`rust-work/r713`, with `dd5d304fe` and `209245f20`). Its record is in `docs/rust/R7.md`; what
  it was tried with is `docs/usability/patches/r78d-*`, and the words a newcomer stumbles on are in `docs/usability/first-connection.md`,
  for both apps at once after the rewrite.
- **R7.6c reviewed: yes at 74b61816f** (`rust-work/r76b`; the branch goes on past it with other work). Its record is in `docs/rust/R7.md`.
- **R7.11's screen reader holds at 431080b57**, on the page's own words and with no real reader run; the lead is told.
- **R7.11's screen reader** read by ear for the lead (f4137606a): `docs/usability/by-ear.md`, twelve findings with its builder, the walk in
  `docs/usability/patches/spoken_walk.rs`. What was found first; the line above is newer.
- **Android's kit:** the NDK r27d stands here; kai accepted Google's licence for the cloud sessions on 24 December (`docs/harness/DECISIONS.md`).
- **Next:** the walk once more, for the tablet (the lead starts it); a newcomer with the guides'
  phone parts, which have a picture each; the next phone stranger, who meets the mends listed in `phone.md`.
- **Others:** improvement pair B was told what is built here and what is free. It builds the opponent shared by
  Siding, Format and Prep, with shares pressed in the event table, on `improve/one-opponent`, from this branch.
- **How to run it:** the newest `neue-v*` `.deb`, `dpkg -x`, `Xvfb` with `openbox`, `xdotool` and `import`; an empty `HOME`
  and `-Duser.home` given through `JAVA_TOOL_OPTIONS`. Rust: `neue-preview --scene fixtures/ui/builder`, which needs
  `libxkbcommon-x11-0`.
- **Checks,** on the join (e55de082, and one test's words after it): clippy and fmt of the workspace, neue-host, every test of neue-pages
  but five that hold pictures to Kotlin's, the rest of the workspace (74 suites, the kit's law run again after its mend), `xtask deps`, and
  parity on `duel-layout`, the one lane whose source changed. neue-android's clippy on f9304091. **Not run:** parity whole, Kotlin, an APK.
  **The pictures differ on purpose:** every one of an upright phone in its tabs (Duel for Shootout, read by their words); `frame`
  (`phone-menu`, `rail`, `rail-dark`, `phone-lying`), `settings_shots` (`start…`, `display-lying`), `decks_shots` (`decks-lying`),
  `duel_shots` (`alone`, `setup`, `phone-card`, `tablet`, `lying`), `webs_shots` (`plan…`, `day…`, `siding-none`, `siding-extra`,
  `trial-phone`, `trial-against-phone`, `trust-phone`, `setup-first-phone`, and every `…-lying`).
- **Decided:** all of it stays on this one branch, the only one this session may push to. Pictures of the real pool stay on
  the machine. New duel always offers the Builder's deck.

## R7.8f: Ai's face on the window, Chessy's ways in, Settings' rows, the setup's steps

**For the record in `docs/rust/R7.md`** (reviewer B copies it):

- **The face** (`ai/face.rs`, one `Faces` for the window): the bar's live badge, the strip on the message box's edge with its status (`FaceStrip`), the greeting of an
  empty conversation, and the mark beside the name in each place Kotlin draws `AiName` or `AiMark` but the World's own, which stay.
  Ai's cues at the duel's table have its mark too. Its expression follows the run and each tool as `MoodTracker` says. Tap, double tap, hold and the hand that stays are Kotlin's.
- **Rest:** a face asks for its next step alone and is painted, never laid out again; it sleeps as the avatar's rig says. `rest_law.rs` has its
  entry and `neue-host/tests/rest.rs` puts it to sleep and counts nothing drawn after. No budget is raised.
- **Chessy:** `/chessy`, `/ai`, `/catmode`, `/takeover`, the fifth reply, a press held on her face (the petting mode), her name that glitches
  (`chessy/glitch.rs`), her copies beside what a tool works on, and her sounds through `neue-sound`. Only the
  person's own words are taken for thanks.
- **Settings:** Who answers, Cat mode, Takeover and Petting sounds work.
- **The setup:** Ai, Ai World and the camera with Kotlin's own choices. All three say they came with **0.4.0**: change that word in `start.rs`
  if the first release that has them is numbered otherwise.
- **Pins:** `neue-lanes/tests/face_pins.rs`. **Tests:** `neue-pages/tests/ai_presence.rs`, and more in `start`, `settings`, `chessy_room`. The pictures
  that set Ai's mark aside as "another's to draw" are judged whole now; only a live face, which is another moment's, is set aside.
- **Files of the panel touched:** `ai/{state,panel,talk,hands,demo,mod,quick,living,tune}.rs`; and `app.assistant()` in some fifty places that
  said the name themselves, so that Chessy is called Chessy.
- **Left out:** the face for listening and speaking (`hearing: false, aloud: false` in `ai/face.rs`: give it `hearing::microphone(app)` and
  `hearing::aloud(app)` when R7.12 is in); "Checking its answer" in the strip; the setup's steps for offline art, voice, seminars and the Lounge, which have all come since.
- **To know:** the window has no damaged part, so each step of a face paints the whole of it. So the faces step together, at most once in
  16 ms (`BEAT_MS`). Critic A measured a debug build painted by the processor at 1920 by 1080: the bar's face 21 frames a second and 12 to 14% of a
  core; the panel open 54 and 34% (80 and 42% before); Chessy with the panel open 31 to 34 and 66 to 68%.

## The setup's last step, the Lounge

**For the record in `docs/rust/R7.md`:** `start.rs` `lounge` and `pages/settings/lounge.rs` `LoungeStep`: the passcode as dots, "Keep this
passcode" with its reason, what is wrong with it, "Later", and the words under it. Offered only where there is a way to a door
(`center::available`) and no passcode kept. `ABSENT`, `here` and `arrived`'s `None` are gone, and its line in `not_here_yet.rs`. It says it came with 0.4.0, as
the others do.

- **Pictures:** eight new ones of Kotlin's (`fixtures/ui/settings/start-{ai,voice,world,record,lounge,lounge-dark,lounge-phone,seminar}`), drawn by the
  studio with no network on the made-up scene, and ours is the same to the pixel in each. The steps of R7.8f had had none.
- **Told apart from Kotlin:** a passcode's hash is made off the window's thread, so one that cannot be kept is said on the Lounge's own page.
- **Mended:** the bar's face moved on under the setup (about 20 frames a second); it holds still under whatever covers the window. A
  test of the setup on a phone failed one run in six, by when the camera's name came; it waits and scrolls now.
- **The walk of the whole setup** and what is proposed from it, none of it built: `docs/usability/setup.md` on the branch `usability/practice`.

- **B756** (a passcode typed and lost by Next): mended in both, a commit each. Next and Done keep it as "Keep this passcode" does, and stay with the reason.
  Kotlin `start/StartScreen.kt` `PasscodeStep`, `StartPasscodeTest` (two of its three fail without the mend); Rust `start.rs`, `tests/start.rs`.
- **B872** (Rust): a card the pool does not know says its number where it stands. **B871** (Rust): several decks dropped together are asked about once, and all come;
  the question outlives the page the first of them turns to. **B870 and B873** (both): core's `ydk/DeckFile` reads UTF-16 by its mark or its zeros and refuses a file
  with no deck in it; lane `deck-file`, 108 cases. On Android Rust's layer asks `Rust.words` for a file's words. **B874** stays open until the switch.
- **The walk of somebody from another tool:** `docs/usability/other-tools.md` on the branch `usability/practice`, with B870 to B874.

- **The walk of somebody with nothing:** `docs/usability/from-nothing.md`. Two strangers, 94 actions at a desk and 82 at 360 dp, both there without help; nothing mended.
  To walk a phone's window: apply `4967c571d`'s change to `neue-app/src/main.rs` and set `NEUE_PREVIEW_PHONE=360x800`.

## The 2 GB of card pictures are asked about first (kai, 24 December)

- **The rule** (`start/ArtAsked.kt`; Rust `start.rs` `art_unanswered`, `art_put_off`, `art_library.rs` `enables`): the originals are fetched only while `hdArt` is on and
  the setup's step about them is not still to be offered on this device. No new setting; `hdArt` stays on by default, as documents that leave it out are read.
- **No** is Skip, Next, *Not on this device*, Later on any step before it is answered, Esc and Back. Only *Download them* is a yes. An app closed in the middle asks again,
  and nothing was fetched meanwhile. Settings has the switch, and says "off"; "paused" is a phone off its Wi-Fi.
- **Somebody updating goes on.** The step came long before what they have seen, so it is not to be offered. The same person looking at the steps again is not stopped by Skip
  or Later there. A Kotlin older than 1.0.69 kept no record of what it had seen: there the step is offered as before, and the download waits for its answer.
- **A backup restored on another device** brought its `hdArt` with it: on a new one that had said no, two gigabytes began. A restore now keeps this device's word, both ways.
- **Rust over Kotlin's folder**: it reads Kotlin's settings as they stand. Kotlin 1.3.5 seen, Rust 2.0.0: nothing is asked, and what was on goes on. Left in the middle of
  Kotlin's setup: Rust asks, and has fetched nothing. Back to Kotlin after 2.0.0: nothing is asked either. This rests on the number being above Kotlin's (R8, D1).
- **Not waited for**: the small pictures as cards are looked at, and the originals of the cards in a picture, a crop or a guide's export that somebody asks for.
- **A thing that changed**: "Show the setup again" offers the pictures' step no more after a no, since the switch counts as the answer.

## For kai: a card dropped in the Spell & Trap row

- **What Kotlin does** (`DuelDrop.kt`, 99 to 119; Rust the same): any card dragged from the hand onto a Spell & Trap zone is activated
  and joins the chain, whatever it is. Alt sets it. While it is held there, the zone says "Activate in S/T 3".
- **What the strangers expected:** three dragged a card there. Two dragged a Trap and meant to Set it, as a Trap is played from the
  hand. One dropped a monster there while following the guide: it was activated and listed under "Chain", and they did not know how to
  clear it. Undo did. A finger has no Alt; its way to Set is the card's menu.
- **Recommended:** a Trap dropped there is Set, and Activate stays in its menu and on the chain. A Spell is activated, as now. A monster
  that is no Pendulum Monster is placed there and starts no chain. It changes what someone who knows the app has learned, for Traps
  only, and the zone already says which it will be before the card is let go.
- Nothing is changed until kai says so.

## Bugs found, for the hunters

1. **A card's menu slides from under the pointer** in Kotlin (`DuelChrome.kt`, `VerbStrip`) and in Rust. Test hand, click a card
   in the hand, go to its menu: the menu drops two rows. Mended here in Rust.
   **The mend alone, for the reviewer:** `docs/usability/patches/card-menu.patch`, one commit with its test, made on the lead's
   b6a9d70b (`git am`). The lead asked for it on `hunt/card-menu`; this session may push to its own branch only.
2. **A menu of choices covers the window's width**, its words at the far left: New duel, Across the table; Prep, The field.
   `NuKit.kt:324` gives the list a least width and no greatest, where every other menu has one of 320. Not looked for in Rust.
3. **A duel is lost to the next one** unless kept by hand, though New duel says "The duel is kept as you play"
   (`Duels.start` saves over `current.json`). In both by the code.
   Tried in 1.3.0: New duel, Shuffle and draw, both dice thrown, New duel, Shuffle and draw. `current.json` then held only the
   new duel, no other file had the first, and Replays said "No replays yet".
4. Format says "Star the decks you play" beside a button named "Mine".
5. On a phone a card's "ATK / DEF" is cut after the stroke on the table for two.
6. **Rust only: the card panel in the Builder presses nothing.** Its `−` and `+` for copies and its folds are drawn with no press
   (`neue-pages/src/inspector.rs`, `amount` and `fold`). In Kotlin they work. Neither REMAINING nor BUGS names it.
7. **Rust only: a duel begun from a dialog stayed half-dealt** until something was pressed. Mended here (`pages/duel/mod.rs`, `settle`).
8. **Rust only, Linux: a new account may have nothing kept.** Where `~/.local` does not exist yet, the preview refuses to make its own
   folder ("it holds …/neue-master-tool, which the Kotlin app uses") and runs with no library, no pool and no settings. Seen
   with an empty home; it works once `~/.local/share` is there. `neue-profile/src/lib.rs`, where `make` checks each folder on
   the way down as if it were the preview's own.
9. **Rust only, Linux: Import does nothing where the system has no file chooser** (no `zenity`), and says nothing.
10. **Rust only: a bullet in a card's text is an empty box** in the Builder's card panel.
11. An event with no games says "Practise next: … against" and a long code, where the deck has no games yet
    (`PracticePlan`, the name falls back to the key). In both; mended here in Rust.
12. **Rust only: nothing in a field can be selected.** Ctrl A and a double-click do nothing, so a value is cleared only by holding
    Backspace. In Kotlin Ctrl A selects.
13. Taken back: joining with an old code does not fail in silence. It leads back to the game that has ended, without a word. Mended
    here in Rust.
14. **The caption "Edit" stays where a field was** after the page has moved, over other words: the rounds' results on Prep's day,
    and the note at a networked table. Seen by three strangers, in both.
15. **Rust, on a phone: the Gestures page cannot be read.** Its three columns are kept side by side at 390 dp, so what a gesture does is
    cut to a letter with the gesture's name over it. Not looked at in Kotlin.
16. **A friend who joins again with the code while still seated is turned away once.** The guest leaves and dials in one press, and
    the host, which may not have heard of the leaving yet, lets the new connection go (`net.rs`, `guest_arrived`, by the code). The
    friend reads "The table closed. Join again with the same code", and the second press works. By the same rule a friend whose
    network died with no goodbye would be kept out until the host notices; not tried. A token that is the seat's own could take
    the place of the old connection.
17. **On a phone a card's words cannot be read to their end** (The card, from Read it): the drawer did not scroll, and a finger on it
    slid the verbs behind. Mended here in Rust. Not looked at in Kotlin.
18. **"8-0 or better makes Top 8"** of eight rounds: nothing is better (`Policy.cutRecord`). In both; mended on Prep's pages in Rust.
