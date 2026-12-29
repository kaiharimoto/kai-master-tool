# What was left for later, and where it stands

R8's second step ([REMAINING](REMAINING.md)) asks that each thing a stage's page left "for later" is closed or decided. This page
is that list, made on 24 December 2026 from [R1](R1.md) to [R8](R8.md), REMAINING, every note in `handoff/`, the newcomers' notes on
`usability/practice`, and a list of the Kotlin files no Rust file names. Each was looked up at `36217e16f` (`rust-work/r78a`). A
line that names a branch was looked up at that branch's newest commit of 17:50 UTC. Nothing here was run: **closed** means that the
code or its test is there, not that I saw it work. Faults have [their own list](BUGS.md), and only what no row there holds is here.

- **Week?** says whether kai's week could begin without it. "Yes, said" means yes, if kai is told first.
- Paths without a folder in front are under `rust/crates/`.

## Open: nobody has it, or nobody has said so

Most serious first, by the numbers they were first given. Closed since: 1 to 12, 14, 16, 17, 19 to 21, and 35 (a window waits for the library and opens by itself, `neue-app/src/waiting.rs`).
On 24 December the lead gave 13 to `hunt/platform`.

| | What | Said in | What it would take | Week? |
| --- | --- | --- | --- | --- |
| 13 | Windows does not tell the app that it is shutting down, so the next start may say the last one never closed, and the record of crashes counts one. | R7.14 | Small: a hidden window that hears the end of the session, tried on Windows | Yes, said, or the week's "no crash" row misleads |
| 15 | A picture dragged in from a web browser as a link is not taken for a card's own art. Kotlin takes it (`Pictures.jvm.kt`). | R7.2a | Not possible yet: the window's library (winit 0.30) hands on files alone, on every system. Copied and pasted, or saved and dropped, it is taken | Yes |
| 18 | A script of a World whose one step is long goes on after Stop until the engine looks again. Kotlin's too. | R7.6b | Large: the engine in a process of its own | Yes |
| 22 | An item that changed here while its newer version was on its way stops the whole sync: "Something changed here during the sync. Nothing was lost." What came before it is known (`sync/taken.jsonl`), and the next sync settles it as two edits. Something that changed at every sync would hold up all the rest; by reading, nothing that travels does. Kotlin passes that one by and goes on (B144, `NeueSyncLocal.replaced`). | R7.10b | Middling: `SyncLocal::apply` answers written or failed. It needs a third answer, not placed, and Kotlin's `refuse` in `neue-core/src/sync/sync_engine.rs`, with cases in the lane `sync-engine` and its wrong ports; then `window::MOVED` and `GUIDE_MOVED` in `neue-pages/src/sync/` go by it, a guide as Kotlin has it. Decided 25 December: not before the switch | Yes |
| 24 | Every drawing paints the whole window, also where one card's light or the words by the pointer are all that changed: 7 to 20 ms at 3840 by 2160, of which one or two are needed. The largest gain left in drawing. | R7.6b's sessions, [the table](handoff/rust-work-r76b.md) | Middling to large: a kept face must know which part of it is seen (`faces.rs`, `Key::part`), and a window's own buffer must be known to hold the frame before | Yes |
| 25 | In Kotlin a `desk_wait` whose client is gone keeps its place for up to four minutes. Rust gives it back within a second. | [B991](BUGS.md) | Not worth it: Java's own server cannot tell, and the switch ends it | Yes |
| 26 | Three devices that change one settings document unseen of each other can end with the earlier of two values of one setting (48 of 3,000 made-up plays with numbers, 74 with switches). Kotlin's too. | [B901](BUGS.md) | Middling: a manifest's entry keeps, beside the list of what a version came from, which of them was made of which; an older app passes the new field over. The seven plays that both mends got wrong are r62-book's (`handoff/rust-work-r62-book.md`) and come first as tests. With it B1006: what only an older shared version held is taken out of the shared base, so that a thing put back as it was comes back rather than goes, at the price that something taken out on both may now and then come back too. And B1009, one line in `SyncPlan` that needs no new stored field and so can come first; the row has its price. `tools/sync-clocks` plays any commit's engine, in both apps, on clocks that do not agree | Yes |
| 27 | The first start on a slow disk with many files. Measured on Linux with a disk made slow, 1,000, 6,000 and 20,000 files: 40, 131 and 362 s at 80 requests a second; 23, 92 and 231 on a laptop's drive; 5, 25 and 68 on cheap flash. The time is one read a file, one after another, and the wait for each. **A gap beside it**: the files are waited for 45 s at most and the copy is then called whole; a power cut in the moments after could leave a file of it empty, and the way back would refuse that whole copy, while the person's own data stays as it was. Mended since (B1062): the next start looks at such a copy and makes a spoilt file again from the person's own, where that is unchanged. | `handoff/rust-work-r76b.md` | Decided on 25 December: not now. (1) Eight files read at once and (2) on Linux the system told to write everything first: together 23, 114 and 354 s; 15, 72 and 217; 1.7, 6.6 and 19. Written, tested through the power cut's script and taken back (`a616478af`). (3) All files in one, waited for once: the wait for 1,000 goes from 19.8 s to 0.4, but the kept copy has another shape. It was to be spoken of again only if Windows needed more than 60 s for 6,000 files: on GitHub's it takes 25, and 58 for 20,000 (`tools/rewrite/first-start.sh`) | Yes |
| 30 | At Android's largest font and display, with the app's own Text size at its largest over them, a page's title is cut to a letter or gone beside More on an upright phone. Its number and the tabs still say which page it is. Kotlin's too. **Looked at on 26 December, at 2.6 times the letters**: the page's number stands in the bar, and its tab says it under the page. **Again on 28 December, in Rust**: only on a phone 320 dp wide, and wherever an update is offered (its button takes the title's room at 412 too). *Update* gives way first, into *More…*. | `handoff/rust-work-r78h.md` | Small: More gives way first, to its word alone | Yes: only at the very largest |
| 31 | At the same size the deck's name and whether it is legal leave the bar of an upright phone. Kotlin's too. **Looked at on 26 December, at 2.6 times the letters**: *More…* has the deck's legality, and Decks its name; the phone lying down shows both. **Again on 28 December, in Rust**: only while an update is offered; without one both are whole at 320 and 360. The same mend as 30. | `handoff/rust-work-r78h.md` | Small: a line of its own under the bar, which takes height from the deck | Yes: only at the very largest |
| 32 | At the same size "Fitted" is cut to dots on its button over the main deck. Kotlin's too. **Looked at on 26 December, at 2.6 times the letters**: the button is there and opens the same menu, short of its word; *View…* beside it is whole. **Again on 28 December, in Rust**: dots alone at 320 and 360, whole at 412. On a tablet 900 dp wide "Groups" loses its last letter there, and the hints of an empty Extra and Side Deck on a phone are cut through a line. | `handoff/rust-work-r78h.md` | Small: the button wraps under the counts | Yes: only at the very largest |
| 33 | At the same size the main deck's own count gives way beside it. A screen reader still says it. Kotlin's too. **Looked at on 26 December, at 2.6 times the letters**: the three decks are there to be counted, and a screen reader says the counts. | `handoff/rust-work-r78h.md` | Small, with 32 | Yes: only at the very largest |
| 36 | A question the app ended on, by an update or anything else, has no answer. It says so now, in both apps ("No answer came to this, and none will. Send it again to ask.", or that the answer broke off), worked out from the conversation alone. With *Ask again*, small: an answer that broke off between two calls of one step, without a Stop, says nothing yet ("Not run" should count only where every result of the turn says it). Left: *Ask again* beside it, which asks with the conversation as it stands, so that the question is not written twice. | `core/ai/Unanswered.kt`, `neue-core/src/ai/unanswered.rs` | Small, in Rust alone, after the switch: `begin` takes a conversation as it is already, as it does for Claude's turns | Yes |
| 37 | The app asks YGOPRODeck, Yugipedia and GitHub by itself from the first start, and nowhere says so ([what it asks](../release/privacy.md#what-the-app-asks-for-by-itself)). Kotlin's too. **After the switch**: the lines change two pages that Kotlin's answers hold. [The words are ready](#37-what-the-app-says-of-the-network). | The network watched, 25 December | Small: two lines, a link, their pictures. A switch for the update check, if kai wants one, is a setting more | Yes. Before the public release |
| 38 | At a table in the Lounge nothing says what an attack comes to. Both players, the host too, see the arrow from the attacker and its line in the log, and that is all: whoever loses a monster puts it in their GY, and whoever loses life points clicks them and types the loss. At a table of one's own a box beside the life points says it, "Apply 1400 to Robin" or "Destroy Made-up Kettle", and one press does it all. A stranger with the guide open looked for the box after both of their attacks. Read in the code, not tried: at a table of two devices the host has the box and the guest has not, and Kotlin is the same in both, since a table that is only seen has no moves in it (`DuelMirror.game`, `DuelBattle.pending`). | [the Lounge's guide](../help/lounge.md) | Middling: a player at another device sets only their own life points (`DuelHost`), so each side's box must do that side's part | Yes, the guide says it |
| 39 | A call to a model that is cut off, by Stop, by closing or by an agent called off, is paid for and counted nowhere, so a swarm may pass its budget by one call an agent each time the app ends under it. Kotlin's too. | [B1152](BUGS.md) | Small, in Rust alone, after the switch: count what the provider says as its answer begins (Anthropic's `message_start`); elsewhere the run says "a call was cut off, its cost is not known", and a budget counts that call at the size of the one before it, to err on the safe side | Yes |
| 40 | What Ai does by itself after a chat (it reads the chat back and writes to memory) is hard to see and to judge. It is not named as itself where its tools are judged: it goes by whatever conversation is on the panel by then. In deciding whether a chat is long enough it counts messages that Claude or the app wrote there as the person's. What it costs is on the usage page and not in the chat's own usage. Its note, with Undo, stands for 10 seconds, and nothing marks later what it wrote. Kotlin's too. | [B1156](BUGS.md) | Small to middling, in Rust alone, after the switch: the pass is judged by a name of its own; only the person's messages count; its cost is added to its conversation's. For the last: an entry is a line of text with no place for where it came from, so either the line ends in a mark that Ai is told to leave alone, or a file beside the notes keeps each entry's print, its chat and its day, as the guide's ledger does for numbers. The second is better: the words stay the person's to edit, and *Read … memory* could show "from a chat on 25 December" with Undo beside it | Yes |
| 41 | A provider that is busy for some minutes, and does not say for how long, ends a run after two more tries, one second and four seconds on. At the panel the person reads why and sends it again; an agent of the night's swarm has failed (Heavy Swarm and a course's study wait it out, a swarm does not). And a line that has gone dead without closing is noticed after ten minutes, fifteen on Anthropic, with nothing said until then but that Ai works. Kotlin's too. | `fixtures/ai/bad-days.json`, `handoff/hunt-ai.md` | Small, in Rust alone, after the switch: a swarm's agent goes on trying for a quarter of an hour, each wait twice the last; and after a minute with nothing heard the panel says so, with Stop beside it | Yes |
| 42 | A run started from the phone through sync is taken up to three days after it was signed. By then the person may have forgotten it. Kotlin's too. | `neue-core/src/ai/remote/remote_mail.rs` | Small, in Rust alone, after the switch: a Start is good for a day, and one that comes later is refused in words the phone shows. The other messages stay as they are: each is held to what stands on the desk by then | Yes |
| 43 | A swarm started from the phone twice: the first press may have reached the desk though its answer was lost, and the second is another message with a yes of its own. It takes typing the brief again, after "Look at your desk before you send it again". Every other message is held to what stands on the desk. Kotlin's too. | `neue-pages/src/remote.rs`, `neue-ai/src/remote/` | Small, in Rust alone, after the switch: the desk refuses the same brief under the same profile for ten minutes, and says which swarm it began | Yes |
| 44 | Over a slow line, a friend in the Lounge sees nothing for the second or three before their move is made, and *Online* beside it. Pressing again says "That is on its way". Kotlin's page too. | `handoff/rust-work-r712.md` | Small: those words by themselves, once something has waited for two seconds | Yes |
| 45 | **The first look at Ai World reads every world there is, one after another, on the window's thread**: 10 ms for 50 on a good disk, 8.2 s where each file is 150 ms late, and as long as a drive sleeps. Duel reads up to three files at its first look (the duel left, the rulings, the lines), so some 0.5 s there, by reading and not measured. Opening another deck stood for 11 ms there, Shootout with nothing kept for 49, most of it drawing; Present reads beside the window. | [B1189's note](handoff/rust-work-r68a.md) | Middling, after the switch: World and Duel have to stand before their files are read, and say so. A world's name lies in the same one file as the rest of it, so reading the names alone costs the same | Yes on a drive in the computer; not for many worlds on a slow share |
| 46 | A campaign of Heavy Swarm whose account is empty waits as if it were busy, where the maker says it as one that is busy: twenty minutes before its work goes to the next account, and again each time that one is tried; with no other account, all night, one try after another. Nothing is spent. By their own pages, or by what people report where they have none: OpenAI answers 429 with the type `insufficient_quota`, and Gemini 429 `RESOURCE_EXHAUSTED` with "prepayment credits are depleted" in its words alone; Anthropic answers 400 `invalid_request_error`, "credit balance is too low", which pauses the campaign with those words though another account could go on. DeepSeek and OpenRouter answer 402, and that is mended (B483). Kotlin's too. | `core/ai/crew/CrewFailure.kt`, `ai/wire/provider_trouble.rs`, `ai/swarm/campaign_decisions.rs` | Small, after the switch: the wire already tells an empty account (`no_credit`); it says so as a flag beside *key* and *busy*, never by the words, and the campaign takes it as it takes 402. Gemini's and Anthropic's can only be told by their words, which are the maker's own and not a model's | Yes |
| 47 | A friend's page that is told to come again for a card's picture shows the card without it until something else has it drawn anew; and one picture whose maker does not answer holds up the other new ones for up to thirty seconds. Kotlin's too. | `handoff/rust-work-r712.md`, `neue-pages/src/lounge/host.rs` | Small, in Rust alone, after the switch: the page asks again by itself after a few seconds, a few times; and after a failure the rest are told so at once for a while | Yes |
| 48 | What is tight on a phone lying down, and can be used: at 640 by 360 dp with ordinary letters Decks has 80 dp for its decks, a study's kept replays 52, a stress test's results 52 until the page is drawn up, and a page of Settings 124. With the keyboard up the decks found lie under it until it is put away. Upright at 2.6 times the letters the pool has no card at 320 by 640, where the phone lying down has a row. Both apps. | `neue-pages/tests/lying_room.rs`, B1059, B1261 | Small, a page each: its lines scroll away, as the Mapper's do | Yes: each has a row, or a way to one |
| 49 | Dialogs with no action of their own have nothing on them that closes them on a phone, where Esc is not and a tall one leaves no veil to press; Android's Back does: the reader's references, the palette's search and its exclude, Shootout's results, versus and trust, the Mapper's stress and three of its page's, and Replays. *Ai and combos* has its *Done* (B1247). Both apps. | `kit/Overlays.kt` (`NuDialog`), `neue-pages/src/shell/dialog.rs`, B1247 | Small, after the switch: one rule in the kit, that such a dialog on a phone has *Done*, and those dialogs' phone pictures drawn anew | Yes |
| 50 | A swarm that does not go on by itself, cut off as the app was closed. The person's *Go on* has its agents finish, but Ai is not asked to read their reports until the person writes a word in that conversation, and nothing says so. Kotlin's too, by reading. | `neue-ai/src/crews/carry_on.rs` (`resume_root`), `ai/AiCarryOn.kt` (`resumeRoot`) | Small: words in the swarm's block once its agents are done and its answer was cut off, that its report waits for a word of yours. It is never asked by itself: that is the person's choice | Yes |
| 51 | A match of Ai against Ai keeps its record and its replay only as it ends, so an app ended under it loses the game that was paid for. By reading, in both. | `neue-pages/src/pages/duel/matches.rs`, `duel/match/AiMatch.kt` | Middling: the record written as the match goes, marked as not finished, and shown so in the library; it counts for nobody. Going on with it is another matter | Yes |
| 52 | A phone at 200 % letters or lying down, as met in a half hour on 26 December. With an update offered, the deck's legality leaves the upright bar at 200 % (31 has it at the very largest) and its name is a few letters. Lying at 200 % with *Groups* on, the three tabs run together and the count lies over *Details*. Lying at 200 %, the duel's Deck and GY are boxes with no back, count or name. Lying down, the pages are numbers alone. Lying down, nothing found is seen until the keyboard goes, and at 200 % the search line is cut by it. Lying at ordinary letters the pool shows three quarters of a row and its lines stay. Upright at 200 % *tap to side out* loses its last word. The setup's *Next* stands at another height on each page. Seen in Rust. | B1274 to B1277, `handoff/rust-work-r72a-decks.md` | Small, each by itself, after the switch | Yes: each has another way |
| 53 | The app ended in the middle of a restore: the decks are back, the settings are not, and the next start says nothing of it. *Before restoring* is in the list, so nothing is lost for good. By reading; Kotlin's seems the same. | `neue-pages/src/backups.rs`, `core/backup` | Small: a line written as a restore begins and taken away as it ends, and a note at the next start that finds it, with *Restore* | Yes |
| 54 | A second start while the first app holds the library in one write for more than five seconds says that another program has it, and does not raise the window that is open: that is asked before the window is. If the person closes that waiting window it writes `operator/quit` in the folder of the app that still runs, and *Keep Neue running* does not start that one again after a crash until somebody opens it. No work is lost. By reading. | `neue-app/src/main.rs` (`over_no_library`), `src/second.rs` | Small: the running window asked before the library is waited for, which closes both | Yes |
| 55 | An app closed in the second and a half between a root's answer and its cue: the swarm's run ends there though parts of it are open, for its last words read as a whole answer. Both apps (B1302). | `ai/AiCarryOn.kt` (`looks`), `neue-ai/src/crews/carry_on.rs` (`looks`) | Small: the log says that a cue is owed as the look begins, and the launch asks for it again | Yes |
| 57 | A Deep sleep whose dialog is closed while its questions are asked one at a time loses the answers that were paid for. That is 160 small answers at the most, and the lost ones are asked and paid for again the next time; one handed over as a batch loses only what the batch left out. Both apps, by reading. | `neue-ai/src/sleep/deep.rs` (`ask_inline`, `finish`), `ai/AiSleepDeep.kt` | Small, after the switch: each answer kept in the sleep's record as it comes, and only what is missing asked again | Yes |
| 56 | Ai's side panel, opened on the conversation of a duel, shows it as it was written, where the log at the table writes it as the player across may read it. That is right: a person opens it knowing what it is. But nothing there says so. Kotlin's too. | `ai/panel.rs`, `ai/AiChat.kt` | Small: a line in the panel's head, while the duel goes on, that these are Ai's own words | Yes |
| 61 | A tool's answer longer than 16,000 characters is cut in its middle before Ai reads it. So where Ai writes over very long notes of a web or an event, the answer that holds the old ones (B1312) has lost their middle. By reading, in both. | improve-a, at 4ca1506cd; `neue/ai/AiMeta.kt` (`replaced`), `tools/webs.rs` | Small: the notes kept whole beside the conversation, or a page of them to ask for | Yes |
| 62 | Ai's `undo` says what each step was that it took back, in the words of *History*, and whose, and stops before a step of the person's unless they asked for that (B1333). | `neue/ai/AiDeckTools.kt` (`undo`), `DeckBuilderState.kt` (`HistoryEntry`); Rust `tools/edits.rs` and the builder's history | About an hour of a session's, most of it test runs. The words are there already. Whose step it was is kept nowhere: an author on each entry of the history, set where Ai's tools and Claude's change the deck. The tool gets a word for "the person asked for that", so the catalogue's fixtures (`ai-catalogue.json`), the recorded scenes (`fixtures/tools`) and the prompt move, in both apps at once | No, after the switch |
| 58 | The Mapper's training goes on where its switch is turned off while it trains: it has its own Stop, asks no model and costs nothing but the computer's time. Both apps, by reading. | `pages/mapper` (`training.rs`, `switch`), `mapper/TrainingTab.kt` | Small, after the switch: turned off, it stops as Stop stops it | Yes |
| 63 | Settings says of Ai's switch only that Off hides every trace of it, and not that it stops what Ai is doing. The new words: "Off stops it and hides every trace of it; what it remembers is kept." Both apps. | `neue/pages/SettingsPage.kt` (`ConnectionsSettings`), `pages/settings/rows/assistant.rs`, the pin in `ai_setup_pins.rs` | Small, after the switch: the words go on to a third line, so the page's picture (`fixtures/ui/settings/ai-connections`) is drawn again by the studio with them | Yes |
| 64 | On a phone, Duel takes Shootout's place in the tabs along the bottom, and Shootout goes under *More* (B182). kai said yes to it on 23 December (DECISIONS). It is built, with the pictures it moves. | `usability/practice` at `5a66fbce0`, with what the index says of each page | Small. The first of the redesigns to be joined after the switch; the twelve others that are ready, each with what it moves and what waits for kai, are in `docs/usability/ready.md` on that branch. Critic A said yes to 11 again (`561a19b90`), 13 (`d127afc10`) and 14 (`46a151f1a`, which needs 10) by hand on 29 December. **Each is taken by its commit, never the branch merged**: a merge would take B1292's mend and others out again without a clash. Two of `duel_shots`' four pictures move with them and are settled at the join | Yes |
| 65 | The Lounge calls whoever opens it "kai" until they give a name. **Before anything is offered to the public.** A stored document without a name is kai's own, so what is there already must go on saying "kai": the new default holds for a new home alone. | `neue-core/src/duel/lounge/` (`LoungePrefs`), `LoungePrefs.kt` | Small, after the switch: *Lounge* in the setup asks for the name, and until it has one the page says "the host" | Yes |
| 66 | Nine more that a stranger met on the Rust app, the worst first: a second set of synced files where somebody chooses the folder *inside* the shared one, and nothing says so; the other player's dice and the winner's buttons that wait for Tab, unsaid; a wrong answer in Shootout that is changed only behind a card's number. | [before-the-switch.md](../usability/before-the-switch.md) | Each small. The first is the one that could cost somebody an evening: the folder is looked into, and one that is a set of Neue's own is taken for the folder around it, or said | Yes |
| 67 | *Stop all* over a swarm's agents stops the agents alone, and the orchestrator goes on: only the panel's own *Stop* stops it. Kotlin does the same, so nothing is wrong between the two; whether one press should end both is a question of what a person expects (hunt/ai, 29 December) | the agents' *Stop all*: `neue-ai/src/crews/running.rs`, `neue/ai/crew/Crews.kt` | Small, after the switch | Yes |
| 68 | Two things the siding check (B1391) and the source check (B1393) let past in words alone, neither of which reaches a stored plan or Prep: a plan in another wording ("-3 X +1 Y", "Cut 3 X for 1 Y", "Bring in 5 Y", "side out x3 X", "all 3", "up to 3", "three", a table), and a source like "common sense" or "inferred". And one turn given twice in an entry, for two builds of the opponent's deck, is added up and refused with an odd count, though each half is right; so are "Most lists side out 3 X" and "I side in 3 of four rounds" sent back for the form, which a second wording mends (critic A, 29 December) | `MatchupWords.kt`, `matchup_words.rs`; the thirteen wordings are in critic A's message, kept in DECISIONS | Small, after the switch: the red team's plan gives a siding plan fields of its own (IMPROVEMENTS 132), and then no words are read | Yes |
| 69 | What the person taught counts as theirs only where three words in a row stand as they said them (B1398). Told in Ai's own words, with none of theirs in the source's note, it is kept as Ai's account of them, inferred, and Ai is told to put their words in the note; Sleep and the gates guard it no more than any other. In a language written without spaces it is never found (Reviewer C, 29 December) | `PlaybookEdits.fromPerson`, `playbook_edits.rs` | Small, before the app is anybody's: the words found by letters where there are no spaces, and the person asked with one press whether it is what they said | Yes |
| 60 | **The duels in the Lounge's rooms are in memory alone, so an app that crashes or is ended by force loses them,** and the result of a game that ended in the ten seconds before. Closed as a person closes it, it tells the friends and keeps each duel as a replay. After a crash a friend's page knocks, asks for the passcode and their name, and lets them into a Lounge with no rooms: their decks are there, the duel is not, and nothing says that it is lost. Both apps, seen in `tools/lounge`'s evening. | `lounge/LoungeHost.kt` (`tables`), `neue-pages/src/lounge/host.rs` | Middling, after the switch: each room's log written as it is played, as the duel in play's is (`duel/current.json`), in a file of its own, which is taken away as the table is. At the next start what is left becomes a replay, and the friends are told so. Going on with the duel would also need the room, its seats and who sat there; that is another matter | Yes, said |

### 37: what the app says of the network

In the setup, under "A few choices before you start. Each one can be changed later in Settings.", in quiet ink:

> Neue gets its cards and their pictures from YGOPRODeck, card dates and banlists from Yugipedia, and news of updates from GitHub. These requests
> don't include your name or your deck lists, but YGOPRODeck can tell which cards you looked at. **Privacy →**

In Settings, a row of its own above *Version*:

> **What Neue asks for by itself**
> The card list and the pictures of cards you look at, from YGOPRODeck. Card dates and banlists, from Yugipedia. Whether there is a newer version, from GitHub,
> each time it opens. These requests don't include your name or your deck lists, but
> YGOPRODeck can tell which cards you looked at. **Privacy →**

*Privacy* opens the public page in the browser. It is up ([its text](../../site/privacy.html)). `tools/release/network-watch.py`
holds what is asked before a yes to its list at every release; what is added there is added to these lines.

**For kai: should the update check have a switch?** With one, "Look for updates by itself", on, in the same row; off, only *Check now* asks. For it: some people want no
program to call out by itself. Against it: someone who turns it off stays on a version with a known fault and is not told.
Proposed: yes, on unless turned off, and the setup says nothing of it. The card list and the banlists need none: without them the app cannot do its work.

**Tests that are owed**, none of which stops the week:

- A stop during a summary and a slash command, by the names Kotlin's `AiQueueTest` has (`handoff/rust-work-r713.md`).
- The full disk that ends the four threads which fetch pictures (R7.2c). Tickets, kept sessions, a let-go phone's nonces, a pairing's
  place and a closed server, in the phone's remote (R6.7f).
- `neue_pages::phone`, the logic of the builder on a phone (R5), pinned and held by pictures, not asked case by case.
- Mistakes planted in review that nobody has read again: some 816 in the Mapper's pages (R7.5) and those of
  R7.8c, where none was planted at all in the pages themselves.

## Mended together after the switch: how the app's own players are cued and play

B13, B57's "who chooses", B58's unknown places, B97, B174, B230 to B233 and B1069 each make a player of ours play another way, or
the referee cue it another way. So they are one new player and one new rule, and the ladder is played once anew. `BUGS.md` has each
one's mend. **The order:** B1069 first, since two fifths of the duels hold it; then B232 and B230 to B233 with the rest of these;
then B1068's count beside a match's result; and only then the ladder played anew and version 1 of the search asked again. Until then no
one should conclude anything fine from a ladder rating, a match of Ai against Ai or a simulated series: B1069's row says which rest
on such games. What judges them is an evening of whole duels, which both apps play alike:

```bash
cd app && NEUE_EVENING=1-1000 NEUE_EVENING_OUT=/tmp/k.txt ./gradlew -Pmastertool.android=false :core:jvmTest --tests '*DuelEveningTest'
cd rust && cargo run --release -p xtask -- duel-gate --out /tmp/r.txt
diff <(sort -n /tmp/k.txt) <(sort -n /tmp/r.txt)
```

Take `k.txt` away first: Kotlin adds to it. The gate holds Rust's to `fixtures/duel-evening/prints.txt`, Kotlin's thousand by their
prints, so once Kotlin is gone it is the judge alone. It holds each log to the game's rules too, and lets by B232 and B1069 (`known` in
`xtask/src/duel.rs`), whose words come out of there with their mends. A line is a duel: its number, its players (S the search, G the greedy one, W one
that makes any move it is offered), how it ended, the print of its log, and after the last bar what it was refused. Before the mends some
sixth of the duels between S and G say "did not resolve its link"; after them none should. Read the lines first, then `duel-gate --write`
keeps the new prints. `--logs <folder>` keeps the logs. Two of the duels are the lane `duel-evening`, asked at every commit.

## Being built

Nearly all of what stood here on the afternoon of 24 December has joined: the operator both ways, the ladder, speaking and seminars, a
course studied and its exam, the lab, presentations built with Ai, its face, Ai on a phone, the door to the real folder, the round
trip of every store. What is left:

| What | Whose | Week? |
| --- | --- | --- |
| The first setup's step for the Lounge | `usability/practice` | Yes, said |

## Decided

| What | Where |
| --- | --- |
| 12,800 lines of `:core` that nothing the app runs reaches: the old play stage, samples, probes, Shootout's simulated judges | REMAINING, "Not to be ported" |
| `EngineWarmup`, the class archive, the collector's care, `RestGiveBack`: Java's needs, and the program is compiled | `handoff/rust-work-r68a.md`, "What of Kotlin's care is not needed" |
| The search seat that reads the playbook stays off until a paired series passes it | R6.6b; CLAUDE.md, wave 1 |
| The classic app's settings are not tidied as they are read (`sanitised()`): only the format and the search of the text are written there | R2, "What R2 leaves" |
| Three-way drafting, the weekly exam and the brain's insights are off in Kotlin's release, so they are not here | R6.7d; `handoff/rust-work-r710a-sync.md` |
| mimalloc, which would save about a fifth of the engine's time: not before the switch | The lead, 24 December |
| The desk draws by the processor. Zen on a 4K screen without a graphics card stays slow for now | `docs/harness/DECISIONS.md` (B703) |
| 32-bit phones and Macs before 11 stay on Kotlin; 2.0.0 on both tracks; 30 days of way back | R8, D1 to D5 |
| Google Drive stands among the choices with no registration, and says so. The release's workflow stops without one | R7.10d; `.github/workflows/rust-release.yml:189` |
| Three of the reader's 71 pictures stay out, since they would name a printed card | `docs/harness/DECISIONS.md` |
| As the app closes, Rust tells every friend at the Lounge that kai closed it; Kotlin says nothing. Kept | The lead, 25 December; `lounge/host.rs`, `close` |
| What a guest's page leaves out: Ai, zen, Shootout, takes, the original pictures | [LOUNGE-PAGE](LOUNGE-PAGE.md) |
| Settings' dialogs stand over the whole window; a replay is stepped, saved and dated as R7 says, stage by stage | R7, each "Differences from Kotlin" |
| The dimmed card at 0.354 and the zen picture `zen/drags`, each a hair from Kotlin's: listed, and may only shrink | R3; R7.11 |

## Closed

**The logic under the pages**

| What was left | What shows it |
| --- | --- |
| R1: `CardArt`, `Hsb`, `DeckVersions`, `DeckWeb`, `GoalCount`, the siding set, the search set and fuzzy names | `neue-core/src/model/card_art.rs`, `neue-core/src/model/hsb.rs`, `neue-core/src/deck/deck_versions.rs`, `neue-core/src/web/deck_web.rs`, `neue-core/src/hand/goal_count.rs`, `neue-core/src/siding/`, `neue-core/src/search/` |
| R1: `CardSetOdds`, `LensOdds`; `OpeningHand` is reached by nothing now | `neue-lanes/tests/tools_pins.rs:163`, `neue-core/src/deck/group_stats.rs` |
| R1, R2: the banlists fetched and kept; `HtmlText`, `Yugipedia` | `neue-pages/src/banlists.rs`, `neue-core/src/cards/banlist_store.rs`, `neue-core/src/ai/web/html_text.rs`, `neue-core/src/ai/rules/yugipedia.rs` |
| R4: `replay/`, `record/`, `text/`, `ai/`, `net/`, `lounge/`, `match/`, `coach/`, `voice/`, the dice's stage, `train/`, `TrainingExport` | their folders in `neue-core/src/duel/`, `neue-core/src/duel/dice/stage.rs`, `neue-core/src/duel/mapper/training_export.rs` |
| R4: `PlaybookOrder`, `LineHints`, `FieldProfile`, the library of effects | `neue-core/src/duel/search/playbook_order.rs`, `neue-core/src/ai/playbook/line_hints.rs`, `neue-core/src/ai/meta/field_profile.rs`, `neue-pages/src/effects/` |
| R4, R8's 2a: the ladder's, puzzles', Mapper's and suites' files read | puzzles, boards and suites: `neue-pages/src/mapper/`; the ladder's: `neue-pages/src/ai/ladder.rs` |
| R2: a Heavy Swarm campaign left out of a restored backup | `neue-store/src/backup.rs` `put_logs`, with its test |
| R2: a backup made by Rust, restored by Kotlin, by hand only | `tools/rewrite/backup.sh` |
| R2: that every shape `OldDataTest` holds is read | `neue-store/tests/old_shapes.rs` |
| R6.7a: the six spots no lane asked about | Three were there: `ai-sleep`, `ai-writes` and `ai-mcp` notice the mistake when it is planted. The puzzles' two are 65 new cases of `ai-puzzles`, with three wrong ports; the optimization's words are a test in `optimizations.rs` |
| R6.7f: a letter from the phone that was done, whose answer could not be written: the answer is owed, and said at the next sync | `neue-ai/src/remote/mail_desk.rs` `OWED`, with four tests in `neue-ai/tests/remote.rs` |
| R1: the phone walk's own failure in Kotlin (`aPhoneHeldUpright`). The walk read an old picture of the window, not the app: it lets go of that picture since 21 December, and no walk has failed there again | IMPROVEMENTS 87; `clearCache` in `NeueSmokeTest.kt` |
| R7.8g: on a phone, a guide edited while the desk's campaign writes it | `neue-pages/src/remote.rs` `desk_writes`, `neue-pages/tests/desk_writes.rs` |
| R6.1b: `LatestWrites` | `neue-core/src/ai/latest_writes.rs` |
| R6.2: who may write a suggestion, held as a law | `neue-pages/tests/reader.rs:1512` |
| R6.7b, R6.7d: `delegate`, `consult`, the crew's and schedules' tools. `NOT_YET` in `tools_law.rs` names them because a bare window has no model | `neue-app/src/crew_tools.rs`, `neue-app/src/crews_tests.rs` |
| R6.7f: the crews behind the phone's remote; letters after a sync | `neue-ai/src/remote/on_desk.rs`, `neue-pages/src/sync/centre.rs` |
| R6.7a: `ai/video` took a key with no quotes | `neue-core/src/ai/video/gemini_video.rs:73` reads strictly |
| B452's Rust half, which the list says nothing of | `neue-ai/src/crews/asked.rs:306`, by reading |
| B454's Rust half | `neue-app/src/table_tests.rs:695` |
| B729's Rust half: a lesson that filled its room says so in a note | `neue-pages/src/ai/lessons.rs` `let_go`, by reading |

**The pages**

| What was left | What shows it |
| --- | --- |
| R3: lean, lifts, toasts, the focus mark, the viewer, touch, Material, phone, tablet, settings kept | `fixtures/parity/desk-lean.json`, `neue-pages/tests/` `viewer.rs`, `fingers.rs`, `ground.rs`, `phone.rs`, `tabbing.rs`, `settings.rs` |
| R3: a screen reader hears nothing | `neue-host/src/reader.rs`, `neue-host/tests/reader.rs` |
| R3: the pictures' folder had no limit | `neue-host/src/kept.rs`, `MOST`, 512 MB |
| R3: a deck changed just before the window closes | kept as it closes: `neue-app/src/main.rs:524` |
| R5: a `.ydkw` refused; a huge file read whole; a native crash with no trace; a crash's stack | `neue-host/src/system.rs:56`, `neue-android/src/limits.rs`, `neue-android/apk/src/main/java/rs/neue/preview/Tombstone.java`, `neue-android/build.rs` |
| R7.1a, R7.1b: zen, Tab, Ai's rows in the help, high-resolution art, Diagnostics | `neue-pages/src/zen.rs`, `neue-pages/tests/tabbing.rs`, `neue-pages/src/art_library.rs`, `neue-pages/src/diagnostics.rs` |
| R7.2a: the originals, names stamped in the foil, "Latest set", pictures on Android | `neue-pages/src/art_library.rs`, `fixtures/parity/name-ink.json`, `neue-pages/src/shot.rs:297`, `neue-android/src/asks.rs` |
| R7.2b, R7.4c: "They may bring in", *Play them out*, the siding guide's PDF | `neue-pages/src/pages/siding/theirs.rs`, `neue-pages/src/pages/siding/choice.rs`, `neue-pages/src/siding_guide.rs` |
| R7.3c to R7.3e: Ai at the table and against itself, `duel_opponent`, its watches | `neue-pages/src/pages/duel/at_table.rs`, `answering.rs` beside it, `neue-pages/src/tools/duel.rs:427`, `neue-app/src/table_tests.rs` |
| R7.4b: *Show the position* of a mistake; a proposal's Apply | R7.8g; `neue-pages/src/tools/edits.rs` |
| R7.7a: drawing, takes, the seams for the camera and FFmpeg, and FFmpeg in the installers | R7.7b, R7.7d; `rust/packaging/app/`, `.github/workflows/rust-release.yml:195` |
| R7.8b: words chosen and copied, pictures sent | `209245f20`, `dd5d304fe`; `neue-pages/tests/ai_pictures.rs` |
| R7.8d: Learn About You, Sleep, the questions of Test scores | `neue-pages/tests/ai_interview.rs`, `ai_sleep.rs` beside it, `neue-ai/tests/exams.rs` |
| R7.9a: its pictures not compared | `neue-pages/tests/reader_shots.rs`, 68 of 71 |
| R7.10b: Drive, *Review copies*, a guide's art and home page | R7.10d; `neue-pages/src/sync/art.rs`, `neue-pages/src/reader/recovered.rs` |
| R7.14: Android could not share the diagnostics | `neue-pages/src/diagnostics.rs:76`, `neue-android/src/asks.rs:226`; no device has done it |
| R6.7d: whole crews played by both languages with equal logs | `neue-runs/src/crews_played_tests.rs`, `fixtures/crews/`; it found B751 and B752 |
| Newcomers: nothing kept for a new account on Linux; no word where there is no file chooser; Tab under the setup | `f5e0a25cf`; `neue-host/src/system.rs:387`; `neue-pages/tests/tabbing.rs` |

## What kai alone can do

None of these can be closed here. All but the last two are in R8's lists.

- **Before day 1**: both checks on a copy of the real folder (R2, R8), by the program taken out of 1.90.n's installer. The new Android key, if
  kai takes it.
- **On the PC**: the graphics card and the 240 Hz screen, a real microphone, speaker and camera, a night left open with the memory flat,
  FFmpeg on Windows, *Keep Neue running* and an update by Claude.
- **On a phone and tablet**: a code read through the lens, the tilt, the usual keyboard, TalkBack, the Keystore and its prompt, how a real
  camera turns its picture and how fast a video is made, the Files app showing the Data folder.
- **With a real account**: each of Ai's providers and the plans' own apps (none was asked by a test), Google Drive, WebDAV, GitHub for the
  site, the Lounge through Cloudflare, a paid course, the 2 GB of pictures.
- **On a Mac, if there is one to try**: VoiceOver, the microphone's question, the picture of the installed app.
- **To decide**: signing (R8, D6), the day the way back closes and when a kept copy is deleted, whether a guide's own covers belong in a
  backup (R2: they are not in one, and neither app says so), and whether the first start must read every file (R8, row 22).
- **To feel**: the small taps of 3, once they are there.
