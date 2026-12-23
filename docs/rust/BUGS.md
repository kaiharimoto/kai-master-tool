# Every bug found during the Rust rewrite

kai asked for this list on 2026-12-22, to start fixing as soon as the rewrite is done. It holds what was found in the
Kotlin app and in the Rust one, most serious first. It is brought up to date with every review.

- **Found how.** Unless a row says it was seen, it was found by reading the code while porting it, and nobody has met it in
  the app.
- **Fixed?** "Open in both" means Rust copies the fault on purpose, so that the two can be compared. Such a fault is
  fixed in Kotlin, in its fixture and in Rust in one commit.
- **Where.** Kotlin paths begin at `app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/`. Paths that begin
  `neue/` are in `app/neue/src/sharedMain/kotlin/com/kaiharimoto/`.
- `Main.kt`, `InstanceLock.kt` and `MainActivity.kt` are the desktop's and the APK's own.
- **Entry** is the number in [IMPROVEMENTS](../IMPROVEMENTS.md) that says more, with the change proposed.
- A bug keeps its number for good. A new one takes the next number and goes where its seriousness puts it.

## Serious

These can lose work, show what should stay hidden, send a key in the clear, or stop the app.

| No. | What happens | Where | Fixed? |
| --- | --- | --- | --- |
| B1 | Settings, webs or Prep that cannot be read (damaged, or stored by a newer build in a shape this one does not know) are taken as empty, and the next save writes the empty one over them. A web that syncs in unreadable is deleted here. Prep becomes empty the same way from sync and from a backup. | `data/PreferencesRepository.kt:61-63`, `:85`, `:103`; `prep/PrepModel.kt:209-216`; `neue/sync/NeueSyncLocal.kt:158-163`; `neue/backup/BackupCenter.kt:187` (entry 102) | Open in Kotlin. The Rust preview refuses to save over one it could not read. Sync and restore are not ported yet. |
| B102 | A deck's judged hands that cannot be read (a damaged file, or one that names no deck) are taken as none, and the next answer writes a new file over them. Card against card does the same. | `shootout/store/ShootoutLog.kt` (`ShootoutCodec.decode`); `neue/shootout/Shootouts.kt` (`load`); `neue/shootout/ShootoutVersus.kt` (`begin`) | Open in Kotlin. Rust leaves the file alone and says so |
| B118 | A duel left in play that cannot be read (a damaged file, or one from a newer version) is taken as none, and the first move of the next duel writes over it. The table's house rulings are lost the same way. | `app/table/…/neue/duel/Duels.kt:436`; `app/table/…/neue/duel/DuelRulings.kt:21` | Open in Kotlin. Rust leaves the file as it is and says so |
| B2 | A deck changed in the last 1.5 seconds before the desktop window closes is lost. | `neue/NeueApp.kt:770-779`; `Main.kt:428-434`; `neue/NeueEffects.kt:178-186` (entry 93) | Open in both |
| B3 | The app's memory grew on kai's PC until Windows ran out (seen, 7 December). Fixes shipped in neue-v1.2.19 and later. A flat five hours on kai's PC has not been measured yet. | `docs/PERFORMANCE.md` (entries 25, 26) | Not confirmed fixed |
| B140 | A finished duel left on the table is logged to Prep again each time the app is opened and Duel is shown, so your practice numbers count it over and over, even after you undo the first one. Only between two decks the app knows, with logging on. Read from the code, not run. | `neue/duel/DuelAi.kt:96-119`; `neue/duel/DuelPage.kt:145-148`; `duel/Duels.kt:314` (what was logged is remembered only while the app runs) | Open in both (Rust's in R7.3e, not merged yet) |
| B143 | Practice games logged on two devices between two syncs: only the newer device's games are kept, and the older one's are dropped with no copy. Prep syncs as one document merged a key at a time, and its games are one key. Your events in Prep and your lists of cards go the same way. Read from the code, not run on two devices. | `sync/JsonMerge.kt:13-31`; `prep/PrepModel.kt:145-147`; `sync/Sync.kt:185`; `neue/sync/NeueSyncLocal.kt:263` | Open in both |
| B144 | A file that is not a guide, changed on this device in the moment its newer version is being fetched from the store, is written over by what arrives. A guide is checked for this, and a deck open with unsaved edits is kept beside it; nothing else is. Shown on a made-up store. | `sync/SyncEngine.kt:74-77`; `neue/sync/NeueSyncLocal.kt` (`apply`) | Open in both |
| B151 | While a table is open for two devices, anything on the same network that finds its port may use it without the code: it can move the guest's cards, answer for the guest, and is sent the table as the guest sees it at the host's next move. Read from the code, not run against Kotlin; in Rust a test plays the stranger and is turned away. | `neue/duel/DuelNetTable.kt:80-113`, `:142-164`, `:178-185` (only `Hello` asks for the code) | Open in Kotlin. Rust answers nothing before the code |
| B300 | The Rust preview could be opened twice on one data folder. Each window then saved its own copy of the deck and the settings over the other's, without a word. Open the app twice, take cards out in the second window, wait two seconds, then take one card out in the first: the second window's changes are gone from the library. Run twice on the real app, on Linux. A second double-click on the icon is enough to meet it. | `neue-app/src/main.rs`; Kotlin has `InstanceLock.kt` | Rust only. Mended on hunt/pages: a second start waits up to 20 seconds and leaves, as Kotlin's does |
| B4 | An arrow that points at a card which went back to the hand comes back when the chain ends, so the other player sees which card in the hand it is, until the turn ends. | `duel/DuelRules.kt:73-75`, `:84`; `duel/DuelView.kt:94`, `:118` (entry 94) | Open in both |
| B69 | Two moves typed on one line can name the top card of your own Deck before you press Enter: in `mill 1; b gy1` the second move is read on the table the first one leaves, and a card of your own Deck counts as known until a shuffle or a draw. A mill does not count as one. | `duel/text/DuelCommand.kt:191-196`, `:210` | Open in both |
| B76 | A guide whose engine diagram has a loop of cards (a finds b, b finds c, c finds a) beside a card that starts another chain closes the app each time it is opened, and its PDF cannot be made. A web like it that a script draws in the World does the same. | `ai/report/book/EngineLayout.kt:48-51`, `:90-93` | Open in Kotlin. In Rust the words are shown without the diagram |
| B5 | An address on the internet written like a home one (`http://192.168.1.1.example.com`) counts as the home network, so a key could go to it unencrypted. Someone has to type or paste it. | `ai/providers/Providers.kt:327-337` (entry 96) | Open in both |
| B6 | Folding a playbook entry into itself, with a space before its id, deletes the entry. | `ai/playbook/PlaybookEdits.kt:132-135` (entry 101) | Open in both |
| B7 | A text size Ai gives as "NaN" or as a huge number stops that presentation from ever being saved again. | `present/ai/PresentWriter.kt:380`, `:215`; `neue/present/Presentations.kt:449` (entry 99) | Open in both |
| B8 | More than 37 groups that share a first letter hang the app: the search for a free mark never ends. | `deck/GroupMarks.kt:36`, `:66` (entry 91) | Open in both |
| B9 | On Android, a deck opened from another app is opened again when the system remakes the app, over the deck on the builder. The companion's shortcut does the same. | `MainActivity.kt:284`, `:317-319` (entry 97) | Open in Kotlin. Right in Rust. |
| B10 | The course study may press buttons it should not: "Buying", "Add to bag", "Enroll", "Publish", "Confirm", or any word that is not English. It also misses some login pages and reads them as lessons. | `ai/course/BrowseGuard.kt:89-131`, `:146`, `:149` (entry 100) | Open in both |
| B11 | A course link whose host hides another one (`https://evil.example%2f.courses.example/`) passes the study's check. Whether a browser would follow it to the wrong site was not checked. | `ai/course/BrowseGuard.kt:43-55` | Open in both |

## Middling

These give a wrong answer, or stop one piece of work, and someone would notice.

| No. | What happens | Where | Fixed? |
| --- | --- | --- | --- |
| B107 | The window opens where it last stood without asking whether that screen is still there. With a second screen unplugged it can open out of sight. | `neue/Main.kt:226`; `neue-app/src/place.rs` | Open in both |
| B108 | One release whose number is too long to read stops the whole look for a newer version, so no update is offered at all. | `core/update/NeueReleaseTrack.kt:73-84` | Open in both |
| B116 | The backup made before a new version changes anything can fail without a word, and the version is still marked as backed up, so it is not tried again. | `neue/backup/BackupCenter.kt:95-97`; `neue-pages/src/backups.rs` (`opened`) | Open in both |
| B109 | "Backed up" is said without asking whether the file took its name. Two backups for one reason in one minute share a name, and where a file cannot take a name already used, the second is not kept. | `neue/backup/BackupCenter.kt:300` | Open in Kotlin |
| B105 | On a phone lying down, Shootout against an opponent shows neither hand: the words above and the answers below take the whole height, and the question is asked of cards nobody can see. Seen in a picture the studio drew, `fixtures/ui/shootout/trial-lying.png`. | `neue/shootout/ShootoutPage.kt` (`TrialView`, `RateHands`) | Open in both |
| B301 | On an upright tablet about 800 dp wide, and in a desk window under about 1,000, Prep's tabs do not fit the bar: *Practice* is a sliver, and *Drills*, *Decklist* and *The day* have no width at all, so a finger cannot reach them. Show Prep with an event at 1200 × 2000 pixels and 1.5 a dp. Seen in Rust; Kotlin's bar lays them in the same row, read from its code. | `neue/prep/PrepPage.kt:149`; `neue/shell/Shell.kt:108-113` | Open in both |
| B302 | At the same sizes the table of each matchup going first and second, on Prep's Practice, shows its rates and no names: the four fixed columns take the whole width. Seen in Rust; Kotlin gives the columns the same widths. | `neue/prep/LedgerViews.kt` (`RateDots`) | Open in both |
| B127 | With Shootout following the builder's deck (no deck chosen by hand), "Try +1" and "Try −1" do nothing when pressed, "Side it out" is not offered, and the card column in the builder shows none of Shootout's numbers. | `neue/shootout/Shootouts.kt:815-839`; `neue/builder/CardWorth.kt` | Open in both |
| B128 | A deck chosen by hand in Shootout is not read again after its cards or its siding plans change, so hands go on being dealt from the old list until another deck is chosen. | `neue/shootout/ShootoutPage.kt:97-99` | Open in both |
| B142 | The app's day turns at midnight UTC, not yours. West of Greenwich the evening already counts as tomorrow: Prep's countdown says a day too few, and a card or a list that starts tomorrow counts as legal tonight. East of it the morning still counts as yesterday. The days beside a deck's versions are out in the same way. Read from the code, not run. | `neue/prep/Prep.kt:90`; `ui/deckbuilder/DeckBuilderState.kt:411` (in `:builder`); `neue/versions/VersionsDialog.kt:110`; `neue/builder/BuilderPage.kt:640` | Open in both |
| B135 | The World's siding study refuses the form its own help and its form ask for (`out: ["2 <card>"]`): the cards are first read as a change to the deck, where "2 <card>" is no card's name. A list of bare names is taken out twice. Only `{"<card>": 2}` works. | `world/Instruments.kt:254`; `world/HandInstruments.kt:504-511` | Open in both |
| B145 | A deck's file of reports that cannot be read counts as empty when two devices' files are merged, and the merged file, without what could not be read, goes to both. Ai's predictions and your feedback read the same way. | `sync/SyncMerges.kt:108-128` | Open in both |
| B146 | One guide that cannot be read on a device stops everything else on that device from syncing until the file is mended. | `sync/SyncEngine.kt:129-134` | Open in both |
| B147 | A deck that arrives by sync in a shape this version cannot read is passed over but noted as taken, so at the next sync this device's older deck is sent back over the newer one. Read from the code. | `neue/sync/NeueSyncLocal.kt:140`; `sync/SyncEngine.kt` (`take`) | Open in Kotlin. The rewrite's side of it is not written yet (R7.10) |
| B136 | Asked about several conditions at once, the World's opening study can name the wrong group in "the hand most often holds": it counts every condition's cards and names them by one condition's words. | `world/HandInstruments.kt:142-155` | Open in both |
| B119 | On an upright phone, the menu of a card in the hand opens over that card, so the second tap of a double-tap presses whatever line of the menu lies there. | `app/table/…/neue/duel/DuelChrome.kt` (`VerbStrip`) | Open in both |
| B120 | On a phone, the line that asks to go on to the next phase, and the one that says a duel is over, stand over an open panel's head and its Close. Seen in a picture the studio drew, `fixtures/ui/duel/phone-card.png`. | `app/table/…/neue/duel/DuelPlayArea.kt` | Open in both |
| B117 | Two devices on different versions of the app never settle. The older one takes the newer one's settings, keeps only those it knows, and sends its own shorter copy back; the newer one takes that and sends the whole again. Nothing is lost, but each writes to the store at every look, every twenty seconds with Google Drive, for as long as both are open. Found by reading, not yet run. | `core/sync/SyncedPrefs.kt` (`apply`, `extract`); `core/sync/SyncPlan.kt`; `neue/sync/NeueSyncLocal.kt:145` | Open in Kotlin. The Rust port decides the same |
| B12 | One wrong colour, group or fill in Ai's edit of a presentation throws the whole batch away without telling Ai why. | `present/ai/PresentWriter.kt:68`, `:96`, `:273`, `:291` (entry 99) | Open in both |
| B13 | The search's players forget that a hidden card was Set this turn, so they may plan for it to be used at once. | `duel/search/Seen.kt:95-103` (entry 95) | Open in both |
| B14 | Some damaged duel moves crash instead of being refused: a token sent to a seat that is not there, a card that is its own material, a card with no owner. A token numbered at the largest whole number blocks the next one. | `duel/DuelRules.kt:157`, `:357`; `duel/DuelView.kt:89-91` (entry 94) | Open in both |
| B122 | A combo recorded while a monster was dragged from the hand, or typed to a named zone, keeps that summon as a Special Summon, and plays it back as one. The duel's log says only "summons". | `duel/DuelDrop.kt:104`; `duel/ai/Combos.kt:329` | Open in both |
| B71 | A huge number in a typed command (`l99999999999`, a life-point change, a token) throws instead of being refused. | `duel/text/DuelCommand.kt:573`, `:758`, `:1218` | Open in both |
| B70 | When a typed name fits several cards, the names offered follow the order of your own Deck, so the list can tell you which of them comes first. | `duel/text/DuelCommand.kt:1244-1266` | Open in both |
| B81 | On a phone lying down, Format shows its head and the web's notes, and nothing scrolls, so the decks of the web cannot be reached. Upright they can (seen in the studio's picture). | `neue/pages/FormatPage.kt` | Open in both |
| B82 | Format's list of webs does not scroll: webs past the foot of the window cannot be opened from it. | `neue/pages/FormatPage.kt:274` | Open in both |
| B89 | "Practise next", on Prep and in Format's event, names a deck by a long internal id when no game against it has been logged yet. | `core/prep/PracticePlan.kt:52` | Open in both |
| B83 | Siding marks its cards by the region's current list even when the deck is played under Genesys or on a day's list, so a card can look allowed there and fail on the builder. | `neue/pages/SidingBoard.kt:420`; `neue/pages/SidingEditor.kt:773` | Open in both |
| B15 | After a drag, the raised card in the deck and the card in the side column can be two different cards. | `neue/NeueState.kt:96`, `:554`; `neue/builder/DeckColumn.kt:1316`; `neue/builder/NeueDrag.kt:244`; `neue/builder/CardActions.kt:118-119` (entry 92) | Open in both |
| B16 | A search for cards that Special Summon also lists cards that "cannot be Special Summoned". | `search/EffectKinds.kt:40`, `:69` (entry 89) | Open in both |
| B17 | "Legal only" with no day chosen lets in cards that are not out yet. | `search/CardFilter.kt:127` (entry 89) | Open in both |
| B18 | A filter for a monster type also lets in Spells whose type has the same word ("Normal"). | `search/CardFilter.kt:103` (entry 89) | Open in both |
| B19 | "Cards like this" misses cards that mention an archetype of two words in their text. | `search/CardLikeness.kt:128`, `:134` (entry 89) | Open in both |
| B20 | Taking out a card's last copy can warn about combos that never used it, because names are matched by part of a word. | `deck/DeckDependents.kt:33-34` (entry 91) | Open in both |
| B21 | History reads a change of printing as one card added and one taken out. Moving a card held as another printing is refused. | `deck/DeckHistory.kt:30-31`; `deck/DeckEditor.kt:141`, `:149`, `:154` (entry 91) | Open in both |
| B22 | The guide's prose pass drops a better chapter title without saying so. A chapter whose title has no Latin letters is found for any name asked. A planned chapter with "cannons" in its title stops the upgrade. | `ai/report/book/BookProse.kt:84`; `ai/report/book/BookUpgrade.kt:41`, `:115` (entry 98) | Open in both |
| B23 | A deck can hold two siding plans for one matchup, one kept by the opponent's name and one by its deck, and they can disagree (seen, 4 December). | `neue/ai/AiWebs.kt`, `setSidingPlan` (entry 16) | Open in Kotlin. Copied by the siding lane. |
| B24 | Opening the app when it is already open shows nothing for 20 seconds and then nothing at all (seen, 8 December). | `InstanceLock.kt` (entry 50) | Open in Kotlin |
| B25 | Turning the phone remote off can wait up to 30 minutes for a phone that does not hang up (seen in a test, 8 December). | `neue/remote/RemoteServer.kt`, `close` (entry 67) | Open in Kotlin |
| B26 | On a slow Android device the keyboard can stay up with no field to type in (seen on the emulator, 8 December). | entry 64 | Open in Kotlin |
| B27 | Hiding the keyboard on a tablet made one frame last 1.6 seconds (seen on the emulator; a real tablet was not measured). | entry 59 | Open in Kotlin |
| B28 | The app stops everything to collect memory 12 times while its window draws (seen in a soak, 8 December). | entry 75 | Open in Kotlin |
| B29 | A Counter Trap can never answer a chain link put on by hand that the engine has no record of. | `duel/effects/FxChain.kt:170` | Open in both |
| B30 | A version number past the largest whole number makes the update check throw. | `update/AppVersion.kt` (entry 81) | Open in both |
| B31 | A playbook search with an opponent named only in punctuation puts every matchup entry first. | `ai/playbook/PlaybookSearch.kt:107` | Open in both |
| B32 | A test of Ai's own code can count as passed when the "wrong version" it is checked against is the same code: an empty body, or a name that is a Python word. A quoted "NaN" counts as a number, and a list or an object as a case throws. | `ai/code/Mutants.kt:90`, `:96`; `ai/code/Admission.kt:107`, `:121-135` | Open in both |
| B33 | A playbook entry whose source only begins like "the person" ("The Personal Guide") counts as the person's own words, so Sleep keeps it word for word and calls it theirs. | `ai/brain/BrainItems.kt:127`; `ai/brain/sleep/SleepGate.kt:76` | Open in both |
| B34 | A formula in a guide with very many brackets inside each other can crash the app. | `ai/report/book/BookMath.kt` | Open in Kotlin. Rust refuses one past 300. |
| B35 | A pen mark kept across a change of slide is not written into the take, so the video loses it. | `present/record/TakeLog.kt:68` | Open in both |
| B36 | Shootout can stop on a matrix its own comment says it never stops on. A pattern named twice counts a hand twice, and so does a card named twice. | `shootout/math/Matrix.kt:154-159`; `shootout/model/HandRates.kt:65`, `:74`; `shootout/model/ModelSpec.kt:105-114`, `:199` | Open in both |
| B37 | A search told to stop after a time can take up to twice it, and a stress test a fifth more. | `duel/search/TurnSearch.kt:384-397`; `duel/search/Regret.kt:75`; `duel/mapper/stress/StressSearch.kt:128-129` | Open in both |
| B38 | The preview exposes nothing to a screen reader, on the desktop or on Android. | `neue-app`, `neue-android` | Rust only. Open, planned in R7.11. |
| B39 | The preview keeps every picture it loads, with no limit on their size together. | `neue-host` | Rust only. Open. |
| B40 | On Windows, the wall that keeps the preview out of the real app's folder cannot see a second name for one file, or a mounted folder. | `neue-profile` ([R0](R0.md), W5 and W8) | Rust only. Closed on Linux and the Mac, open on Windows. |
| B41 | A crash on one of Android's network threads is shown only when the app is next opened. | `neue-android` ([R5](R5.md)) | Rust only. Open. |
| B42 | A deck file opened from another app is read whole, whatever its size. | `MainActivity.kt`; `neue-android` | Open in both |
| B43 | The Rust banlist history reads every list again for every card. | `neue-core`, `banlists` (entry 86) | Rust only. Open. |
| B91 | A line's "Fusion Summon" or "Ritual Summon" step counts as made when the card reaches the field in any way: "Pond Caller: Fusion Summon", a Normal Spell only activated, comes back verified. A line short of a step should be no proof. | `duel/mapper/LineFollow.kt:295`, `:305` | Open in both |
| B94 | In a match of two sessions, the seat in its Battle Phase may send any card of the other player's to the GY with no effect behind it: a Set Spell or Trap, or a card in the hand. The rule meant for a monster destroyed by battle asks only for the phase and the pile. | `duel/match/MatchLaw.kt:70-72`; `duel/DuelReach.kt` lets a hidden card go to its owner's GY | Open in both |
| B95 | At the table, a hidden card of Ai's own that Ai names is left in plain words whenever the other player can see any copy of that card, their own hand included. They read which card Ai holds, and Ai can tell from its words being left alone that they have one. | `duel/ai/Secrets.kt:33-38` | Open in both |
| B99 | Heavy Swarm leaves a guide alone when a newer version of the app wrote it, but only looks at the outside of the book. Something new inside a paragraph, a table or another block is dropped without a word when the swarm writes its chapter. | `ai/swarm/SwarmBook.kt:34`; `ai/report/book/GuideBook.kt:682-692` | Open in both |

## Small

These need odd input, or are only words.

| No. | What happens | Where | Fixed? |
| --- | --- | --- | --- |
| B110 | An older version opened over newer settings writes its own number as the last one seen, so the newer version offers its setup steps again. | `neue/NeueHolders.kt:388` | Open in both |
| B303 | In Rust a tab character was drawn as an empty box, in every line of the crash report and wherever a name or a note held one. Make the app crash as it starts, twice, and open it. | `neue-kit/src/text.rs`; `neue-host/src/crash_screen.rs` | Rust only. Mended on hunt/pages |
| B304 | A deck file dropped on the window was refused as "not a deck file" when a comment in it was not UTF-8, as some old programs write. Import reads the same file. Kotlin takes no dropped deck. | `neue-pages/src/shell/app.rs` (`given`) | Rust only. Mended on hunt/pages |
| B111 | One key pressed twice within a fortieth of a second is taken as one press, everywhere, though the wait is only for the Mac's menu. | `neue/NeueKeys.kt:104` (`ActionEcho`) | Open in both |
| B112 | The setup says "Settings › Ai World" and "Settings › The Lounge". Settings has neither topic: they are Ai World's rows and Lounge hosting. | `neue/start/StartScreen.kt:303`, `:340` | Open in both |
| B121 | A duel's log opened part way through a duel stands at its first lines, not its last. | `app/table/…/neue/duel/DuelLog.kt:95` | Open in both |
| B123 | On a tablet or phone, the list of keys beside the duel names what the keys do and shows no keys. Seen in `fixtures/ui/duel/phone-card.png`. Shootout's line of keys on a tablet does the same. | `app/table/…/neue/duel/DuelRails.kt:262`; `neue/shootout/ShootoutPage.kt` | Open in both |
| B141 | With Shootout's "Write into the guide" dialog open, the page's keys still work under it: Enter begins a new session behind the dialog. Read from the code, not run. | `neue/NeueKeys.kt:150-154` (the list of what counts as open does not name it); `neue/shootout/ShootoutReadingView.kt:131`; `neue/shootout/ShootoutPage.kt:886-890` | Open in Kotlin. Rust was never wrong: no key reaches a page under a dialog |
| B152 | A host who starts another duel while a guest is seated shows it to the guest, who may then move in it: the table's updates and the guest's moves go to whatever duel is on the host's table. | `neue/duel/DuelNetTable.kt:142-152`, `:178-185` | Open in Kotlin. Rust sends the guest only the duel they sat down to |
| B153 | Two players, in small: leaving while a table is still being looked for joins it all the same, up to six seconds later; a guest who has since sat at a second table cannot come back to the first, since the app offers the second one's seat; and one connection that says nothing keeps the only seat for as long as it stays. | `neue/duel/DuelNetTable.kt:85-93`, `:188-216` | The first is open in Kotlin alone; the other two in both |
| B129 | Coming back to Shootout's Results with the builder's deck followed shows "No results yet." until the deck has been read again. | `neue/shootout/ShootoutPage.kt:97-99` | Open in both |
| B130 | Under a finger, Shootout gives each hand's head 28 dp and draws it 48 high, so the cards of the hand are squeezed. | `neue/shootout/ShootoutPage.kt` (`HandHead`, `RateHands`) | Open in both |
| B131 | On an upright phone, "Plays through" and "Likely does" on Shootout are cut to one line. | `neue/shootout/ShootoutPage.kt` | Open in both |
| B132 | The field for a few words about a Shootout hand is meant to stop at 760 dp and runs the whole width of the window. | `neue/shootout/ShootoutPage.kt:409` | Open in both |
| B133 | *Test the address* says a Lounge "could not be reached" when something did answer, but with an object or a list where a word belongs. | `duel/lounge/LoungeProbe.kt:91` | Open in Kotlin. Rust says what answered is not a Lounge |
| B137 | The World's ratio study of a group reads 0 % at every step when it starts from no copies. | `world/HandInstruments.kt` (`ratios`) | Open in both |
| B138 | In the World, a card whose text names a Level or an ATK past the largest whole number stops the card web with an error, a stored window of negative width throws when it is dragged, and a stored board of an enormous size is searched round for a very long time. | `world/CardText.kt`; `world/desk/Geometry.kt:38-44`; `world/World.kt:171-178` | Open in Kotlin. Rust passes the text over |
| B139 | In the World, in small: a script reads a copy held by an alternate artwork's number as "#" and the number; an address typed with an emoji turns it into "??"; Optimize's form allows 100 rows where the study allows 50. | `world/WorldApi.kt:521-535`; `world/desk/WorldAddress.kt:94-110`; `world/InstrumentForm.kt:140` | Open in both |
| B148 | Two devices that sync through a folder and always look at the very same moment can hand two versions of one guide to each other without end. One look out of step ends it. Met in 13 of 761 made-up runs. | `sync/SyncEngine.kt` (the guide's merge) | Open in both |
| B149 | If the app closes in the moment between a trained network's promotion and the note that its round is over, the next start judges the network against itself and marks it failed. It stays in use. | `duel/mapper/train/TrainLoop.kt:339`, `:387-391` | Open in both |
| B150 | Sync, in small: an error from Google whose lists are not lists, and a folder listing from a WebDAV server with a badly written address, stop with an error meant for a programmer; the first file ever written to Google Drive keeps an old mark of when it changed, so it is fetched once more than needed. | `sync/CloudStores.kt:36-37`, `:160`; `sync/WebDavStore.kt:124` | Open in both |
| B134 | A duel on two devices: a message from the host that says a Deck holds thousands of millions of cards runs the other player's app out of memory. Only a changed or damaged host would send one. | `duel/net/DuelHost.kt:274` | Open in both |
| B124 | The word "Look" under a card pointed at in the near hand falls off the foot of the window. | `app/table/…/neue/duel/DuelTable.kt` (`Pings`) | Open in both |
| B125 | Three lines on the duel page name a card without asking whether the seat sees it: choosing a target for a chain link, declaring an attack, and the list of a card's materials. No way was found to a card that is still hidden there: an attacker is face-up, and a link's card and a material are everyone's. | `app/table/…/neue/duel/DuelPicks.kt:383`, `DuelChrome.kt:219`, `DuelRails.kt:167` | Open in Kotlin. Rust asks first |
| B126 | A file damaged only inside a part this version does not know is still read by Kotlin, which passes over that part without reading it. Rust reads the whole file and refuses it, so it stays as it was and is said to be unreadable. Found by random inputs; nothing writes such a file. | `rust/crates/neue-core/src/kotlinx.rs` (`decode`); `json.rs` (`parse_stream`) | Open in Rust |
| B113 | Settings says that steps already done are left out when the setup is shown again. Only those the app can see are done are left out. | `neue/pages/SettingsPage.kt:405`; `neue/NeueHolders.kt:385` | Open in both |
| B114 | In immersive mode the corner's title may say "Go to the Builder" where a press would open the index, since it does not ask whether the window is immersive. | `neue/shell/Shell.kt:160-168` | Open in both |
| B115 | Until immersive mode is first used, the top bar's height is taken as nothing, so a press on the bar folds the index and lets go of the deck's name. | `neue/shell/WindowPointer.kt:153`, `:158` | Open in both |
| B44 | A tip shows over a field being typed in, though the comment says it never does. A width of nought divides by it, or never ends. | `input/TriangleCursor.kt:137`, `:159-160`; `layout/GroupRows.kt:43`; `layout/GroupBands.kt:303` (entry 90) | Open in both |
| B45 | A group named with an emoji first gets half of it as its mark. | `deck/GroupMarks.kt:80`, `:82` (entry 91) | Open in both |
| B46 | The palette's row for a card says "Run" where it means "Add". The legality tip says "An issue stop this deck". | `neue/shell/Palette.kt`; the builder's bar | Open in both |
| B88 | Saving the deck's picture under a name without ".png" writes over a file of that name that has it, without asking. The dialog only asked about the name as it was typed. | `neue/shot/DeckShots.jvm.kt:96` | Open in both |
| B73 | On a phone 360 dp wide, a deck that needs several QR codes shows them in two columns of 200 dp, so the second is squashed and may not scan. | `neue/qr/`, the codes' grid | Open in both |
| B47 | This computer's newer address, `http://[::1]`, is refused. | `ai/providers/Providers.kt:333` (entry 96) | Open in both |
| B48 | Ai is told of the brain's check tool with `${LineReach.HANDS}` and `${LineCheck.MOST}` where the numbers should stand. | `ai/BrainTools.kt:56`, `:62` | Open in both |
| B49 | An empty line in a pasted list counts as a card's number. A name with a line break in it can start a new line in Ai's prompt. | `ai/CardWords.kt:31`, `:86`; `ai/prompt/PromptBuilder.kt:133-150` | Open in both |
| B50 | Counts below nought print as "-,123". Digits of other scripts are read as numbers in settings and addresses. Upper case turns "ß" into "SS" in a model's name. | `ai/memory/MemoryBudget.kt`; `ai/AiSettings.kt`; `ai/CardWords.kt:44`; `ai/providers/ModelNames.kt:44`, `:57` | Open in both |
| B51 | A card search in Ai's memory can cut its excerpt in the wrong place when letters change length in lower case. | `ai/memory/Recall.kt`; `ai/memory/MemoryQuery.kt` | Open in both |
| B52 | A chapter Ai sends with a title of null is named "null". An app version of 0.4.92 counts as one that keeps blocks it cannot read. | `ai/report/book/BookWriter.kt:96`, `:670` | Open in both |
| B53 | A playbook update answers with the id as Ai typed it. Sleep counts one thing in two ways, and says "from contradicted to null". | `ai/playbook/PlaybookEdits.kt:96`; `ai/brain/sleep/SleepAnswers.kt:172-174`; `ai/brain/sleep/SleepGate.kt:138` | Open in both |
| B74 | A duplicated deck's first version says "From v1: no change by card", as if it were changed from a version of its own. | `neue/versions/` | Open in both |
| B84 | A deck taken out of a web, and every deck of a web that is deleted, leaves its versions and what Ai learnt of it on the disk. | `neue/web/Webs.kt:211-230` | Open in both |
| B85 | On Matchups, a deck with a reason written for one turn and no card moved still says "Start". | `neue/pages/Matchups.kt:118` | Open in both |
| B86 | Siding's "New opponent" and "Choose for the field" stand lower than every other dialog, and the first empties the page behind it: they are laid in the page's column. | `neue/pages/SidingEditor.kt:269-282`, `:452` | Open in Kotlin. Right in Rust |
| B54 | A wiki heading that holds a template over several lines is lost. A ruling numbered -1 makes a section with no label. A skill saved as `skills/SKILL.md` is taken. | `ai/rules/Wikitext.kt:29`, `:46`, `:174`, `:295`; `ai/rules/YgoOrg.kt:145`; `ai/skills/Skills.kt:53` | Open in both |
| B55 | A damaged sound file, or a take of 0 frames a second, throws. | `present/record/Wav.kt:62`; `present/record/Take.kt:154` | Open in both |
| B68 | A kept DuelingBook replay whose file gives a deck an impossible number of cards throws when it is played, or fills the memory. Found by random inputs. DuelingBook has not been seen to send one. | `duel/replay/DbConvert.kt:200-203` | Open in both |
| B56 | Half an emoji's character counts differently in the browser than on the desktop when the app hashes text. | `sync/Sha256.kt` (entry 85) | Open in Kotlin |
| B57 | The engine: an effect's "who chooses" is never read. A note about trigger order is written before the next trigger is judged. The Fusion search spends its budget after it has an answer. A filter that is not an object is stored in another shape. | `duel/effects/CardScript.kt:546`; `duel/effects/FxSteps.kt:911`; `duel/effects/FxChain.kt:431-435`; `duel/effects/FxProcs.kt:230-238`; `duel/effects/FxCodec.kt:69`, `:109` | Open in both |
| B58 | An attack whose target cannot be read is typed as a direct attack. Two places the search does not know count as one. | `duel/search/SearchPlayer.kt:146`; `duel/search/Carry.kt:36-40` | Open in both |
| B59 | An opening roll with fewer than two lists of dice never settles. | `duel/Opening.kt:61` | Open in both |
| B72 | The duel's words, in small: a card's materials are named whatever the viewer may see; a letter whose length changes in lower case (`İ`) can throw in the preview; a phase nobody knows reads "null Phase"; the box asks for a card's place without the duel's secret, so a card in their hand may get another number there; some of the preview's phrases can never be shown. | `duel/text/DuelAnswer.kt:84`; `DuelPreview.kt:64`; `DuelWords.kt:130`; `Spotlight.kt:402`, `:430`; `ShortcutWindow.kt:182` | Open in both |
| B75 | On a tablet a page's name in the bar stands about 200 px to the right of the page's own left edge: the bar adds the whole index's width where only its strip stands. | `neue/shell/Shell.kt:184` | Open in both |
| B77 | In a guide, a reference written `[[#=term]]` with no words after it cannot be drawn and throws. Nobody writes one by hand; the app's own have the words. | `ai/report/book/BookRefs.kt:114` | Open in Kotlin. In Rust it is shown as plain words |
| B78 | A card-against-card session pinned to a turn its decks cannot deal throws at its first hand, where it should let the pin go: it reads the pin it was given, not the one it has just checked. A pin is kept while a siding plan is deleted, so it can happen. | `shootout/versus/VersusRun.kt:58`; `neue/shootout/ShootoutVersus.kt:217` | Open in both |
| B79 | In Siding's summary across the field, cards sided out (or in) at equal shares change places each time the app is opened. | `siding/SideCoverage.kt:109-110` | Open in Kotlin. In Rust they stand by the turn, then by card number |
| B80 | When results are gathered by opponent, opponents of earlier versions stand in the order of a hash, which is nobody's order. | `prep/OpponentMatch.kt:40` | Open in Kotlin. In Rust they keep the order first met |
| B60 | The Mapper sorts a board not counted yet below one counted as nought, and shows a phone as much as a desk. | `duel/mapper/MapperView.kt:69-74` | Open in both |
| B61 | Comments that say something the code does not do: the unknown version's order, a card's hatches, the greedy player, the ladder's turn limit, a tap in a gap, two notes in the wrong place. | entries 82, 93; `duel/search/ladder/GreedyPlayer.kt:53-55`; `sync/SyncMerges.kt:113`; `docs/NEUE.md` | Open |
| B62 | The duel's own cues to Ai do not say who made them. | entry 40 | Open in Kotlin |
| B92 | Following a line, in small: a step with no verb refuses the card's own Set and then takes it as an arrival, so a Set verifies it. A line that spends a spare card in the End Phase is called leaning, where the same cost earlier in the turn is let by. | `duel/mapper/LineFollow.kt:218`, `:287-290` | Open in both |
| B93 | "Go on" given to a crew's budget after the crew is over is still written in its log. | `ai/crew/CrewEngine.kt:620` | Open in both |
| B96 | A card put face-down in a Monster Zone counts as a Summon only when it is a monster, so the turn's count tells the other player whether it is one. | `duel/DuelTally.kt:61-62` | Open in both |
| B106 | A deck that holds an alternate artwork gets one name from a duel at the table and another from a duel in the Lounge or an Ai vs Ai match, so games of one deck are counted as two versions of it. | `neue/lounge/LoungeHost.kt:416`; `duel/record/DuelResults.kt` (`aiVsAi`); `prep/MatchupLedger.kt:138` | Open in both |
| B103 | A check of a playbook decision that is stopped before its first moment says the entry's choice "does not read as a move", when nothing was read at all. | `ai/brain/DecisionCheck.kt:126` | Open in both |
| B104 | After a concession at an Ai vs Ai table, a seat is still shown its moves, and every one it makes is refused. | `duel/match/MatchTable.kt:259` | Open in both |
| B97 | The app's own search is handed the number of a card on the chain even while that card is still face-down to it. | `duel/search/Seen.kt:110` | Open in both |
| B98 | A guide that says a card has thousands of millions of copies runs the app out of memory when its book is laid out without the deck beside it: the facts deal every copy. No build writes such a number. | `ai/report/book/GuideFacts.kt:101`; `ai/report/book/BookFlow.kt:1711` | Open in Kotlin. Rust deals them only where the guide asks for a figure |
| B100 | A stored Lounge passcode whose hash part is empty lets every passcode in, and a hash written with signs or with another script's digits is read as if it were right. The app never writes one so: the file would have to be damaged or changed on this computer. | `duel/lounge/LoungeAuth.kt:22-33`, `:65-70` | Open in both |
| B101 | Moving a row in an empty list of who decides stops with an error. No button can ask for it today. | `ai/swarm/StartOrders.kt:27` | Open in Kotlin. Rust gives the list back as it is |

## In tests, CI and tools

| No. | What happens | Where | Fixed? |
| --- | --- | --- | --- |
| B63 | `tools/compare.py` passes two pictures it could not compare. | entry 84 | Open |
| B64 | The check of kai's own settings measures against a picture with the foil on, so it is not like kai's desk. | entry 88 | Open |
| B65 | The studio cannot draw High contrast or Material on every page. | entry 83 | Open |
| B66 | Tests that fail now and then: a window handed over, the phone's two-finger undo, the camera's longest wait, a test process that hangs as it ends, the remote's teardown. | entries 58, 60, 62, 63, 72 | Open |
| B67 | Two wrong ports were once reported as missed and caught on the next run. The cause is not known. | `cargo xtask mutants` ([R6](R6.md), R6.2) | Open |
| B90 | Kotlin's studio keeps the field it last read outside the folder a picture is given, so one picture's lists can stand in the next. | `neue/NeueHolders.kt:372`, `studio` (`--data`) | Open. The lead's drawing script clears it |

## Fixed

| What happened | Where | Fixed in |
| --- | --- | --- |
| The phone walk said the card viewer had opened the wrong card. The walk was wrong, not the viewer. | entry 87 | The walk, 22 December |
| Eleven of thirteen holes in the wall between the preview and the real app's folder (the other two are B40). | [R0](R0.md), W1 to W13 | R0 and R2 |
| Two maps with the same things in another order were unequal in Rust, so its search made other moves than Kotlin's. | `neue-core`, `kotlinx` | R4 |
| The preview drew a phone's deck under its dock. | `neue-pages` | R5.1 |
| The preview did not show pictures it already had, lost a crash in native code, and read its start options twice. | `neue-android` | R5.2 |
| The preview left a strip beside the camera on a phone lying down. | `neue-android` | R5.3 |
| In the preview a phone's More could not be scrolled, a dialog opened already scrolled, and help opened over help. | `neue-host`, `neue-pages` | R7.1a |
| Two of the Rust tests judged too finely for the machine they ran on. | `page_time.rs`, `mutants/frame.rs` | R7.7a |
| In the preview, a note's Undo took back whatever was edited last, and a save the person asked for said nothing. | `neue-pages`, `neue-host` | R7.2a |
| Rust read three odd documents otherwise than Kotlin: a bare word with a backslash, a number between spaces in quotes, and a replay's deck of fewer than no cards. No build of the app writes any of them. | `json.rs`, `kotlinx.rs`, `db_convert.rs` | 22 December, by random inputs |
| In Rust a guide lost a calculation, a chart or another block when a number in it was written in quotes with a space beside it, as Ai might write one. The guide's file kept it. | `guide_book.rs`, `Blocks` | R6.3 |
| In Rust, a trial or note in Shootout's log was lost when a number in it stood in quotes with a space beside it. | `neue-core`, `shootout/store` | R7.4a |
| In Rust, a debug build stopped on a guide whose Cannons board gave a hand of about two thousand million cards. A shipped build would have counted as Kotlin does. | `neue-core`, `ai/report/book/lookups` | R7.2b |
| CI could not run one share of the wrong ports: it read a style sheet as Rust. It was fixed on 22 December and undone by the next merge, a few minutes later. | `xtask/src/mutants.rs` | R7.2b, with a test |
| On Windows the Rust preview had no clipboard, so nothing could be copied or pasted there (B87). | `neue-app/src/system.rs` | R7.2b, once kai allowed BSL-1.0 |
| The Android preview did not build in CI on `3e78b3dd`: a lint only its own job runs. The lead's gate now runs it before a merge. | `neue-android/src/asks.rs` | 22 December |
