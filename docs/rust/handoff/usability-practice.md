# usability/practice

## Built before the switch, to be joined after it (30 December)

On the lead's 78dc1dadc1, from the commit "Begin again from the lead's line". Rust alone; no lane's answer moves, and nothing stored gets a field. In the order they need one another:

| Run | Commits | What a person sees |
| --- | --- | --- |
| Tabs and index (8) | a341423b0d, 3c97ce9d70 | A phone's tabs have Duel where Shootout was, and Shootout is under *More…*; lying down they are names. The index out over the page says what each page is for |
| The hand (10, 14) | 09801ecfd1, 784861b3c1, e55947b905, 51124ab604 | The near hand whole on a phone; a table for two lying down has the height of the page |
| Siding (11) | a59749286c | The deck stands still however many cards are sided; the name after "Siding as" opens a list |
| A card's name (13) | a3fc927a82 | It heads what the card can do |
| 113 | 3fa25c4efc, c49c20a066 | A damaged backup says what of it still reads, and gives that back once the person says so |
| 118 | 97487af2b1, a397289198 | After ten hands Shootout says in a sentence which card looks best, or that none does |
| The guides' words | b0241757ad | For all of these |
| Pictures | 2f9c9ab56c, alone | 147 of them, to be made anew at the join. What Reviewer A asked for stands after it and moves none of them |
| Reviewer A's findings | the commits after the pictures | 118 names a card by luck far less often; tests for 113 and for the hand |

**Not as it was read before, so read this first:**

- **3fa25c4efc is fitted to B1370 and what came with it**, which its author had not. As it was written, the app would have gone on believing that a restore was under way after the question
  about a damaged backup, so Auto save stayed off; and *Put back the rest* did not ask first whether what stands open is saved, as every other restore does. Both are mended in that commit
  (`backups.rs`, `restore` and `Hurt::chose`), and the next one has the test: `an_edit_beside_the_question_of_a_damaged_backup_is_neither_held_up_nor_lost`.
- **e55947b905: 10 and 14 met B1241, B1257 and B1376** (`duel_rail.rs`), which are newer. At larger letters, and on the smallest phone, the whole hand took its room from *End turn*, the phase now
  and the names of the piles. The hand for two lying down is whole only where 14's rows give it the room; elsewhere the table is 1.3.9's. The phase now's box has both its lines.
- **51124ab604:** with 14's rows over the column, the cards a question asks for were out of sight at 740 by 360. While a question stands there the rows go across, as in 1.3.9.
- `duel_page.rs`, `a_tap_beside_the_life_points…`: it looks for a card in sight from 170 pixels down, no longer 200, since the table begins at the top of the page. What it holds is as it was.
- `world_page.rs`: a window laid at the left edge calls the index out, which is wider now, so the test's hand leaves it before it takes the window's bar.
- The commits of 113 and 118 come without `docs/IMPROVEMENTS.md` and `improve-a.md`, which are others' to write. `docs/improve/` has their records.

**Read by Reviewer A** on 2f9c9ab56c: yes to the tabs and index, the hand, siding, a card's name and 113. 118 was sent back, for naming a best card by luck. It is mended after the pictures (d6beb78279, with tests in 0c183a62dc and 064a219209), and has its yes too.

**Whoever joins second with `hunt/pages`** runs `keeping.rs` on both together: that branch changes `backups.rs` too.

**Worth a stranger's look:** past five cards sided, a phone's pictures overlap and leave a third of each to press. *List* has no such trouble.

**Redesign 12 is left out:** it waits for kai. Nothing else was left out.

**The pictures moved:** 88 show another tab and nothing else. By folder: building 1, decks 5, duel 29, format 5, frame 6, mapper 6, prep 9, present 1, rules 3, settings 7, setup 3, shootout 14, siding 7,
ways 10, world 41. Five are a desk's: `rail`, `rail-dark`, `siding-none`, `siding-extra`, `siding-alone`. In `prep` and `world` a date or a clock moved with the day they were written. All were looked at beside the old ones.
The scripts of the pages (`_asked`) move no answer: only the names of the tabs, which their reader leaves out (`tests/common/steps.rs`).

**Walked** in the built app: the first nine commits, a phone of 360 by 800 upright and lying down and a desk of 1440 by 900, with made-up decks: a test hand, a duel for two begun, eight cards sided, a backup damaged on purpose
and put back, sixteen judged hands. After e55947b905 the duel for two was begun again lying down at 800 by 360 and 640 by 360; a question's window (51124ab604) is seen in its test and pictures alone. The pictures of `docs/help` still show the old tabs on a phone (`nothing-phone-*`, `phone-siding`): they are taken anew at the join.

**Checks**, on b0241757ad with the pictures: fmt, clippy of the workspace, parity whole, and every test of neue-core, neue-host, neue-lanes, neue-parity and neue-store. Of neue-pages every test was run in the course of
the work, and those that were red again after their mend; it was not run whole a second time on the last commit. **Not run:** neue-android's clippy, an APK, the guest's page in a browser, the other crates' tests.

---

**What was written before that day:**

**The redesigns are at `51d58dfd9`, in this branch's history and no longer at its tip.** From the commit after it the branch is the lead's base
(`ef8d825da`) with these documents, and R7.8f on top, since this session may push to this branch alone. To take the redesigns, join
`51d58dfd9` itself: joining the tip does not bring them.

Usability of practising (test hand, duel, replay, Shootout) and preparing (event, field, siding, drills, decklist, the day).

- **Done:** five strangers, one at a time: practising on 1.3.0, the redesigned test hand, preparing on 1.3.0, both redesigns
  together, then a duel with a friend. **The test hand and the event's field have held up.** Findings in `docs/usability/`.
- **Built in Rust, on this branch:** New duel asks who you play; New, Previous and Next hand; a card's menu stays under the
  pointer; two players told apart by name; the deck stays still while siding; Shootout's answers whole on a phone; an event's
  field typed on Plan; Siding lists that field; the Decklist page says when a deck is not legal; rounds logged or removed can
  be undone. To take the pages without the code, take `docs/usability/` by its path.
- **User guides** for the two that held up, as they are in Rust on this branch: `docs/help/test-hand.md`, `docs/help/event.md`. A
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
- **The walk of somebody from another tool:** `docs/usability/other-tools.md` on the branch `usability/practice`, with B870 to B874.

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
