# kai's week, for the two of us

What has to be true before each day, and what we do when a line of [kai's page](kais-week.md) does not go as it says. For the lead and `release-prep/installs`.
kai reads only the other page.

**The week's commit is `b670a5dabc`** (1.90.3, files of run 53069356885, at GitHub for thirty days). 1.90.2 was `fc173d07f9`, of run 52941355315. The old versions are 1.3.9 and 1.5.15.

## When anything has to be mended

1. **On the week's commit, never on the joined tree**: a `claude/**` branch from `b670a5dabc`, or from the newest 1.90's commit. The mend, its test that failed first, nothing else.
2. A reader's yes. For storage, sync or installing: Reviewer C.
3. **The lead starts five at once**, on that branch: `rust.yml`, `rust-android.yml`, `rust-switch-trial.yml` and `rust-release.yml` with the next number as `version` (1.90.4 after 1.90.3) and no `publish`, and where a page below names one,
   its walk. **A little over four hours**: `rust.yml` was the longest on 31 December (3 h 57), the release's trial took 3 h 28, the switch trial two hours.
   Then `rust-week-boxes.yml` with `trial=` that release run, 8 minutes. A run that only lost its network is started again; one test that fell is a no for the commit.
   **If a 1.90.4 is made for anything**, these go in with it, each a commit that lies on the week's by itself and has been tried there: `87652b8731` (B1664), `b2b8ff8eb3` (B1668), `aaed1b1ddd`, `d976adfe8f` (B1701, with its test), `caf4288663` upon it (B1717, with its test; reviewer A has read it), `fb1ebe9028` with `27745b9bfe` upon it (B1747, a full disk: the X asks first, and an update that has begun is held up by nobody; never the first alone; reviewer A: yes to both, 13:23 UTC, run upon the week's commit; without `3d6f92fd9c`, a Mac's, which was run on none), and, each once it is named here, rel-installs' mend of B1710 (a sync cut off, by force or by a cloud that is late: its one patch for this version, docs/rust/handoff/release-prep-installs/b1710-on-the-weeks-version.patch on release-prep/installs at `0d45a3b152`, tried there; hunt/platform reads its last line), r62-book's smallest piece of B1707, and hunt/ai's `6c0403a491` and `72573935c3` (B1728 to B1730, B1733: a budget in dollars counts too little on Grok, Gemini and OpenAI's long requests; tried on the week's commit yet by nobody). None of them is a reason to make one. B1810's mend (a played duel dealt over on a full disk) too, `d485315f3d`, once reviewer A has read it. B1815's (`6053bba669`, a deck the library refused as a phone's app is left), once it has been built there and read. B1829's one name (the Lounge's lobby scrolls at the desk), once it is named and read. **If kai plays a best of three in the Lounge as its host:** the board for siding cannot be scrolled there, so make the room one of one game.
4. `python3 -I tools/release/passed.py <the whole id>` says yes. Then kai gets the new run's page, its number, and which days to do again. **Every device that has a 1.90 takes the new one**, also where only the tablet was wrong: 2.0.0 is built from the one commit all of them ran.
5. The mend is joined to the lead's line, and from there to the joined tree, after kai has the file.

**So a fault told by noon can be back with kai the same evening, one told in the evening the next day.** Meanwhile the PC stays on the old Neue only where the table says so.

**First, always**: kai's words, the time, and the file from *Save the file* (its log and a crash's place). Nobody asks kai for the data folder, a deck or a backup.

## From 1.90.2 to 1.90.3, where kai has begun

| kai has got to | Again with 1.90.3 |
| --- | --- |
| Line 6, or not begun | Nothing: the new link and the new number from the start |
| Line 7 or 8, the files | Lines 7 and 8 from the new link, and the two 1.90.2 files out of `Neue week`. The old Neue's file from line 9 stays |
| Boxes 10 to 14, half way | The same; then 10 to 15 from the start. Box 11 begins by taking the older program away, so it is never unpacked over that one |
| Line 15: both files given to us | The same as half way: **they are made again with 1.90.3**, since it reads two things of the data another way (`neue-store/src/prefs.rs` for B1549 and B1566, and `neue-core`'s `fx_library.rs`). The rule for any later 1.90: `git diff --stat <the one checked> <the new one> -- rust/crates/neue-store rust/crates/neue-core/src rust/crates/neue-profile` shows nothing, or both checks again |
| Lines 17 to 21 | Nothing. After more than a day, or a change of decks, 18, 20 and 21 once more |
| Day 1: 1.90.2 is on the PC | Close Neue, open the new `.msi` over it, and day 1's lines 3 to 7. Nothing is removed first. No copy is made and nobody says "This is the new Neue" again; a backup "Before 1.90.3 (from 1.90.2)" is |

## The two files, before day 1

**`python3 -I tools/release/read-week.py <neue-check.txt> <neue-move.txt> <Files> <FAILED>`** puts every line to its row here and ends with *yes*, *no* or *a person has to look*. It takes them as a PC writes
them, in either order. **The two numbers are from kai's picture of box 10's table**: the row *Files* under *Total*, and the largest under *FAILED*. Both files say "good" of a copy that was broken off half way, since
neither knows the folder it was made of, so without the table there is no yes. Where kai has closed that window: boxes 10, 13 and 14 again. Neither file says how many bytes there are.
Two more things it cannot know, and says so: whether kai has as many decks as the files say, and which 1.90 wrote them, since neither file names its version. Its own test is `read-week-test.py`.

`neue-check.txt`, by its last lines:

| It says | It means | We |
| --- | --- | --- |
| `nothing lost of the database, the backups and the files read as data` | Good | Go on |
| `nothing lost, but reading moved N stored values…` | A value was outside what the app allows, and is read as the nearest that it does. The lines `settings X: … m moved:`, and `<a kind>: <key> (in N)` for files, name each place, never the value | Hold each place against the port's own rules (`sanitised()`, lane `stored-docs`; [R2](../rust/R2.md), point 5 of its list). Each one found there: good. **One that is not: day 1 waits.** Half an hour |
| `lost`, and lines under it | Something would not come back: which deck by its number, and which part; which key of the settings | **Day 1 waits.** Made again with a made-up row of that shape, mended in `neue-core` or `neue-store`, and a new 1.90 as above. kai makes the check again with it, boxes 11 to 15 |
| under `lost`: `<a kind>: N of M do not read` | Files of Ai's, of a duel, of Present and the like that the new app cannot read. They would be moved byte for byte and never written over, but would not be seen | **Day 1 waits until we know whether the old Neue reads them.** The check names no file. Which one it is, the same program finds on the copy: the folder's files taken out of `neue-copy` one after another, by a box we write for kai. One the old app cannot read either is no fault of the move |
| `settings neue.ui` (or `neue.webs`, `neue.prep`) `: kept as it is: it does not read`, or `it holds keys this build does not know` | The new Neue could not read the settings, the webs or Prep, or would never save over them: a change would last only while it is open. **It stands further up, and the last line can say `nothing lost` all the same.** For `deckbuilder.ui` the line is always there, and good | **Day 1 waits**: mended as above |
| under `lost`: `backup …: does not read`, `did not restore`, `N decks said, M back`, or a file `left` | An old backup was cut off long ago, or is no backup | No fault of the move: a folder is moved whole, read or not. kai is told which file. Only where the newest backup is the one, kai makes a new *Export* first |
| `the check did not run: …` | The copy has no library, or it does not open; "lies beside the database" is a Neue that was open | Boxes 10, 13 and 14 again, with Neue closed. Box 10 begins by taking the old copy away: what lay beside its library would stay there else, and the check refuse again |
| `… is the Kotlin app's own data folder, or inside or round it` | It was given Neue's own folder, and has read nothing | Boxes 10, 13 and 14 again, as they stand on the page |

**kai's box shows no line at all where something stands under `lost`**, whatever it is: the page says to go on with 14 and 15 then, and that is right.
**Where anything stands under `lost`, the values that moved in files are not in the file**: the program names them only where nothing is lost. So a fault that is none, such as an old backup, is not yet a yes:
kai takes that backup out of `neue-copy\backups` (never out of Neue's own folder) and does 13 and 14 again. Not box 10, which would bring it back. The table then says one file more.
`not read as data yet` lists files the check only counts. That is no loss: `neue-move.txt` compares them byte by byte.

`neue-move.txt`, by its last line:

| It says | We |
| --- | --- |
| `each of them is as it was; the folder you gave was only read` | Go on. A line before it, that a write not finished was settled on the copy, is good too |
| no room | It has made a second copy beside the first. Make room, and box 14 again |
| `N of M files did not come back as they were`, or `the database did not come back as it was kept` | **Day 1 waits.** First look whether a backup program or a cloud's client was at `neue-copy`: boxes 10, 13 and 14 again. The same twice is a fault in `neue-store/src/adopt.rs`: mend as above, with `power-cut.sh` and `first-start.sh` here (minutes) before the runs |
| any other `move-check: …`: a file in use, one that cannot be read, `N files to keep, M kept` | The copy was not still, or not whole. Neue closed and box 10 again (its *FAILED* must be 0), then 13 and 14. The same words twice: **day 1 waits**, the words name the file or the count, and I make it again here |

**What neither file can say:** a deck whose payload or cards do not read, and classic settings that do not, are compared as they were read, so they count as come back. The old Neue writes none such.

A link in Neue's folder, to another drive or a cloud, is in neither file: `robocopy` copies what it leads to. The new Neue says it at its first start and changes nothing ("… is a link to another place"): back to 1.3.9, and we look at it.

Both good: the lead tells kai so, with the three numbers. That is the yes for day 1.

## Each day

| Day | Has to be true before | Likely, and what we do |
| --- | --- | --- |
| **Before** | Run 53069356885 is still there, with its five files. All three devices sync, on 1.3.9 and 1.5.15 | A device on an older one: it updates by its own button, else we look at it first. Sync does not end well: **not our build**, but day 1 waits until it does |
| **1** | Both files good. Sync *By itself* is off on the PC. An export lies in `Neue week`, and kai has the number of decks | **Windows warns of the file**: as the page says; it is not signed. **"Files are in use"**: the old Neue is still ending. **The first start is slow**: the window counts, and that is no fault ([how long](SLOW.md#a-slow-disk)). It is quicker in `f9b64c85e2`, which joins after the week. **The number is smaller, or a deck is missing: stop, back to 1.3.9**, the whole folder is kept in `backups/before-1.3.9`. The log says what was not read. **It does not open**: where it says that another program uses a file, a virus scanner held it for a moment (B1652): open Neue again, nothing is lost. Else back to 1.3.9, its words name the cause |
| **2** | Day 1 good | **1.3.9 will not go over it**: nothing is removed by hand. The switch trial did this on Windows many times, so it is this PC: the installer's own log (`msiexec /i <file> /l*v <log>`) before anything else. **1.3.9 lacks a deck made in 1.90**: stop, the way back is what the week rests on. Kotlin opens the same shape in a test here first, then a mend in the Rust app's writing |
| **3** | Day 2 good, on the new Neue again | Something looks or works otherwise: a note, no stop. Whether it is meant is asked of the port's pages before it is mended. All small ones go into one newer 1.90 after day 4, not one each. **A page that ends the app**: a new 1.90 that day |
| **4** | The keys were moved: line 1 shows it. A plan's app (Claude Code) is still logged in | **"No connection"**: nothing is typed anew before we know why, since the key may be there and unread. Its file stays where it lay, and the copy in `backups/before-1.3.9` never holds keys. **The swarm asks or goes past its amount**: a stop, *Stop* there, and a 1.90 before any other night. **Claude's restart does not come back**: `operator/update.log`; `rust-operator-walk.yml` with the mend (an hour and a half). **It says it crashed after the shutdown**: the log has what Windows said; a wrong sentence, no lost work, one of the small ones |
| **5** | 1 to 4 good, the tablet and phone still on 1.5.15, sync still off by itself | **"A file another device sent is missing"**: the cloud's client is late: wait. **A deck is missing on one**: all closed, *By itself* off, kai does the page's own list; we read the log's sync lines and play the same edits in `two_years.py` with both apps. **Two of a deck**: right, both were changed. A fault in a merge waits with day 6, however small: after it the tablet cannot go back |
| **6** | **1 to 5 good, all of them, and each device's export seen from the PC.** No newer 1.90 under way | **"App not installed"**: nothing removed. Its certificate and code are right (the release's trial held them), so: room, a second Neue in another profile, or the file cut off. The size is held against the run's page. **It opens and lacks something, or closes**: it stays closed; its data is untouched in the copy the first start kept. **There is no older app for it**: only a newer 1.90 mends it, so this is where the four hours count, `rust-day-six.yml` (45 minutes) with the five. **Letters, tilt, camera**: notes. **The phone waits until the tablet is good** |
| **7** | Everything above, on **one** version everywhere | The night: the log has memory by the minute, and we read whether it stayed level. **It grew**: `rust-soak.yml` on the week's commit, a night, before 2.0.0. **One device says "the older app"**: it has not synced since, or is an old one: no 2.0.0 for new features' sake, but 2.0.0 itself may go |

**A missing or wrong deck, and a start that fails, count the days again from day 1.** Everything else: the days the mend touches.

## Who does what

| | |
| --- | --- |
| kai | The page, the two files, the sentences on the screen, "The week is done." |
| The lead | Reads kai, says go or stop, names who mends, starts the runs, gives the new link |
| `release-prep/installs` | Says what a line means within the hour it is asked, makes it again here with made-up data, mends installing, the first start, updates and the way back |
| Reviewer C | Reads each mend before the runs are started, so that four hours are not spent twice |

**The hours in the log.** From the first start of the new app on, `logs/neue.log` and the names in `crashes/` are in UTC and not by kai's clock; the lines the old app wrote before are in kai's own time (B1573, mended after the switch). Whoever reads the log in the week turns the hours first.

## What has been asked of the three devices together (1 January, 09:49 UTC)

release-prep/installs walked kai's page line by line over one sync folder with 1.90.3 (`b670a5dabc`) beside 1.3.9, then 140 weeks from a seed, 89 ways back of
the PC while the others had moved on, 60 weeks with syncs cut off and 60 with a slow cloud. The check found no loss, every document was read by each, and all three were the
same after every step. With the slow cloud alone a sync said 69 times "A file another device sent is missing from the store", and the next one
had it: that sentence on day 5 is no fault, and a second sync is the answer.

**That check saw less than it said (r76b, 10:37 UTC), so this is no answer yet.** Called on made-up holdings it passed over six kinds of loss: an entry that stood before the
week; an entry back at its old words; an added report; a pin; one version of a deck that was changed on two devices; and a game, which was only counted. No loss has
been found in either app. The check is mended, each of the six is planted and has to be found, and the weeks are played again before day 1.

**Played again, and read by r76b (13:17 UTC): still no whole answer, and no loss found in either app.** 140 weeks; 27,339 things taken out by hand were each found, 65 kinds. Nothing was lost for good but B1710's two
chapters; kai has been told how not to meet that on day 5. But the check's own edit of a deck emptied its Extra and Side Deck, so no edited deck had one to lose; what goes missing in the very moment a person edits was taken for their
doing; a game or a file changed on one device and deleted on the other, and gone, was counted as a rule; and a loss put right before the three met again is not told. rel-installs mends these four, 20 to 30 weeks are
played again, and r76b reads at once. Day 1 waits for it.

**Mended and played once more (14:16 UTC, rel-installs, `4cd7939cd6`; r76b reads it now).** All seven of r76b's points are in, each with its case as a test, and every file and every row of the library is held before and after each
change of app, also what never travels. 42 new weeks: nothing lost for good, nothing gone on the way to the new app and back, no edit lost to a deletion. One thing is added to B1710: where the other device is **ended by force between two
changes of one deck**, the older list stands under the deck's name and the newer beside it as "(from …)". Three in 182 weeks, and the newer one was there each time. So on day 5 a deck with "(from …)" beside it is opened and the two are
compared before either is deleted.

**r76b: yes (14:47 UTC).** It tried the mended check by hand on spoiled holdings (its first seven, a copy nobody asked for, the same copy twice, another order, a deck that vanishes in its own edit) and played five weeks on seeds of its own, with
forced ends and a late cloud together, 1.90.3 and 1.3.9 both built there: 999 losses made by hand, each found; nothing wrong, nothing gone on the way, no B1710. It held beside it two things the tool passes over, a device's own settings and
connections over a sync, and who asked for a "(from …)": both stood. **What the check still cannot see:** a list put in another order; when a deck or a web was last saved; a wrong value that stood on one device for a while and was right again
when they met; what is on the screen, for it reads what is stored. So nothing is known that kai's three devices lose for good without telling, but B1710's. **Day 1 waits for kai's two files alone.**

Not asked: a real Android device, Google Drive, and *Put back* in Backups, which the page says not to press (B1088).
