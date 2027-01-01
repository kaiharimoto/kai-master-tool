# Your week with the new Neue

The new Neue takes the place of the one you have, with the same decks. For a week you try it before anybody else gets it. Your PC goes first, and the tablet and the phone on day 6.

**Do not start before Claude has told you to**, in the session where you talk about Neue. That message also gives you two links, and the three numbers that stand here as **1.90.n** (the new Neue), **1.3.n** (the old one on the PC) and **1.5.n** (the old one on the tablet and the phone).

- One day's part may wait until tomorrow, or next week. Do the days in this order, and never two devices at once.
- When a line does not go as it says here, **stop there**. Look at [If something is wrong](#if-something-is-wrong), or tell Claude in that same session what you did and the words on the screen. A picture of it is best.
- The **old Neue** is the one you have now. The number stands at the foot of the list on the left.

> ### Two things never to do
>
> **Never remove Neue from the tablet or the phone.** That deletes the decks on it. If Android refuses the new one, stop and tell Claude.
>
> **Do not press "Put back"** in the new Neue's settings this week. It takes the decks you made or changed since the new Neue came off your list as well. What to do for one that is wrong is [below](#if-something-is-wrong).

**How to find a setting.** On the PC, click *Settings* at the foot of the list on the left. If there is no list, click the page's name at the top left first. The tablet has the same list at the left. On a phone, press *Settings*, the last word along the foot of the screen (in the strip at the left if you hold it sideways), then *Topics*. This page writes the way like
this: **Settings › Data & offline › Device sync**.

---

## The days before

About an hour, on any day. Nothing of yours is changed. **Open this page on the PC as well**, in its browser: the grey boxes below are copied from there.

### Every device has the old Neue's last version

| | Do this | You see | If not |
| --- | --- | --- | --- |
| 1 | On the PC: Settings › App & support › Updates & setup | 1.3.n | Press *Check now*, install what it offers, and look again. If it offers nothing, tell Claude |
| 2 | The same on the tablet, then on the phone | 1.5.n | The same |

### They all have the same decks

| | Do this | You see | If not |
| --- | --- | --- | --- |
| 3 | On the tablet: Settings › Data & offline › Device sync › *Sync now* | Beside *Status*: "Synced at", and the time it is now | Read what it says there, and tell Claude. Do not go on |
| 4 | The same on the phone, where you press *Topics* in Settings first | The same | The same |
| 5 | The same on the PC, **last** | The same, and "With" and the names of the other two | The same |

### The files

You need a computer signed in to GitHub as you. Click *Start*, type `PowerShell`, and press Enter. A window with text opens: **leave it open until line 16.** Each grey box is one thing: copy it, click in that window, press Ctrl V and
Enter, and wait until the line that ends in `>` comes back.

**6.** A folder for the files, which opens by itself:

```powershell
New-Item -ItemType Directory -Force "$HOME\Neue week" | Out-Null; explorer "$HOME\Neue week"
```

You see an empty folder called `Neue week`. It is in your own folder, the one with your name.

| | Do this | You see | If not |
| --- | --- | --- | --- |
| 7 | Open the first link Claude gave you, and go to the foot of that page. Click `package-windows`, then `package-android` | Two `.zip` files in Downloads | If the page has no such names, it is the wrong one. Tell Claude |
| 8 | Open each `.zip`, and drag the file in it into `Neue week` | `neue-master-tool-1.90.n.msi` and `kai-master-tool-1.90.n.apk` | |
| 9 | Open the second link, the old Neue's page, and download `neue-master-tool-1.3.n.msi`. Drag it into the same folder | Three files there | If the browser holds it back: the three dots beside it, *Keep*, and *Keep anyway*. Only for this file, from this page |

Keep these three files until you are told that you may delete them. GitHub throws two of them away after a month.

### The new Neue reads a copy of your data

**Close Neue first**, by its window's cross; the table that comes does not tell you if you forgot. If you did, close it and paste box 10 again. The rest is in the PowerShell window again.

**10.** The copy:

```powershell
Get-Item "$HOME\neue-copy", "$HOME\neue-check.txt", "$HOME\neue-move.txt" -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction Stop; robocopy "$env:APPDATA\NeueMasterTool" "$HOME\neue-copy" /E /XD card-art card-art-hd voice browser secrets cli-run /XF neue.open /R:1 /W:1
```

You see a table at the end, with *Dirs*, *Files* and *Bytes*. **Under FAILED each must be 0.** Is it so? Then go on with 11; you can open Neue again now.

*Only if not:* where a number under FAILED is not 0, or a line says that a file is being used by another process, Neue may still be open: close it and paste the box again. Where no table came, paste it again too; if none comes twice, tell Claude. The box begins by deleting its own earlier copy and the two files made from it, and nothing else. So after box 10 a second time, do 13 and 14 again as well.

**11.** The new Neue's program, taken out of its installer without installing it. A small window comes and goes:

```powershell
Get-Item "$HOME\neue-try" -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction Stop; $msi = (Get-ChildItem "$HOME\Neue week" -Filter "neue-master-tool-1.90.*.msi" | Sort-Object LastWriteTime | Select-Object -Last 1).FullName; if ($msi) { Start-Process msiexec -Wait -ArgumentList '/a', "`"$msi`"", '/qb', "TARGETDIR=`"$HOME\neue-try`"" } else { "The file is not in Neue week" }
```

If it says "The file is not in Neue week", or that the package could not be opened, do line 8 again, and then this one. If red words come, paste it again, and if they come twice, tell Claude.

If Windows asks for a password, or whether this may change your computer, say **No** and tell Claude. Nothing of yours is touched.

**12.** Where it is:

```powershell
$neue = (Get-ChildItem "$HOME\neue-try" -Recurse -Filter NeueMasterTool.exe).FullName; $neue
```

You see one line that ends in `NeueMasterTool.exe`. If there is none, do 11 again. (If you closed the window and go on another day, open it again and begin here.)

**13.** The first check:

```powershell
& $neue --copy-check "$HOME\neue-copy" | Out-File "$HOME\neue-check.txt"; Select-String "nothing lost" "$HOME\neue-check.txt"
```

You see one line with "nothing lost" in it. **Whether it is good, Claude's answer says and not this line**: more may stand behind it. The line may go on after "nothing lost", with a number and some names under it in the file. That is no fault of your data. Go on with 14 and 15 also if no line comes.

**14.** The second:

```powershell
& $neue --move-check "$HOME\neue-copy" | Out-File "$HOME\neue-move.txt"; Get-Content "$HOME\neue-move.txt"
```

The last line should say "each of them is as it was".

**15.** Give Claude the files `neue-check.txt` and `neue-move.txt`, which are in your own folder (the one with your name). They hold numbers and names of settings, no deck and no card. Send a picture of box 10's table with them: scroll up in the window, and it is still there. If you closed that window, say so instead. **Wait for the answer.** If it is not good, day 1 waits, and nothing has happened to your data.

**16.** After a good answer, take the copies away:

```powershell
Remove-Item -Recurse "$HOME\neue-copy", "$HOME\neue-try"
```

### The evening before day 1

| | Do this | You see | If not |
| --- | --- | --- | --- |
| 17 | If Heavy Swarm, a swarm or the study of a course is under way, let it end. A Heavy Swarm campaign has *Pause*, under *Campaigns*: Settings › Assistant › Studies & memory | Nothing is under way | It goes on after day 3, by *Go on* in the same place |
| 18 | On the PC: Settings › Data & offline › Device sync › *Sync now* once more | "Synced at" and the time | Do not begin. Tell Claude |
| 19 | In the same line, beside *By itself*, press *Off* | *Off* is the bolder word | |
| 20 | On the PC: Settings › Data & offline › Backups & restore › *Export*. Save the file in `Neue week`, or on a USB stick | The file is there | Tell Claude |
| 21 | On the same page press *Restore*. **Only look**: beside the first line stands how many decks it holds. Write that number down, then press *Cancel* | "… decks" | If the list is empty, tell Claude |

**Only if friends use your Lounge:** tell them the evening before to save any deck they are building on its page, and let no duel be under way when you close Neue. After day 1 everybody types the passcode once more, and again after each way back.

**From now until day 5, change decks on the PC only.** One that you change on the tablet as well is there twice on day 5. Nothing is lost by it, but you have to choose.

---

## Day 1: the new Neue on the PC

About a quarter of an hour.

| | Do this | You see | If not |
| --- | --- | --- | --- |
| 1 | Close Neue by its window's cross | It is gone | |
| 2 | In `Neue week`, open `neue-master-tool-1.90.n.msi` | Perhaps "Windows protected your PC". Click *More info*. The name there must be that file's, then *Run anyway* | Another name, or no such button: *Don't run*, and tell Claude |
| 3 | Wait | A small window comes and goes. Nothing opens by itself | "Files are in use": press *Cancel*, close Neue, do 2 again |
| 4 | Open Neue by its usual icon | Perhaps a small window that counts files: "Making a copy of your data before the first start". Let it finish. Then Neue | "Another program is using your library": the old Neue is still ending, or a backup program reads the file. Leave the window open, and Neue opens by itself |
| 5 | Look at the bottom right, soon after it opens | "This is the new Neue. Your … decks are here", and how many of them are on *Format*. **It is the number you wrote down**, or more if you have made one since | It may say before it, or instead, that something could not be read and was kept or left as it is: that is no fault of yours, but tell Claude the sentence. Then, or if the note is gone already, press *Restore* as in line 21 above and look at the first line, then *Cancel*. If it is smaller, and you deleted none since, close Neue and tell Claude |
| 6 | Look at the foot of the list on the left | v1.90.n | Tell Claude |
| 7 | Open the page *Decks*, and *Format* if you have a web | Your decks. *Decks* shows the number less those on *Format* | Tell Claude which deck is missing |
| 8 | Make two new decks. Call them `Week one` and `Week two`, and put a few cards in each. Change `Week one`. Delete `Week two`. (Press Ctrl S after each if you turned *Auto save* off.) **Use none of your own decks for this** | Before it deletes, Neue asks: press *Delete the deck*. (It says that your other devices lose it too. They never had it.) Then `Week one` is in *Decks*, `Week two` is not | Tell Claude |
| 9 | Close Neue and open it again | `Week one` as you left it, and no `Week two` | Tell Claude |

If the counting window is closed, or the power goes, nothing is lost. Open Neue again, and it begins anew.

**The way back today:** close Neue and open `neue-master-tool-1.3.n.msi`. Your decks are there as they are now.

**From day 2, when it comes to stay, the new Neue counts two weeks.** After them it deletes the full logs of Ai's crews that ended more than 30 days ago, for good, as you decided; one line about each stays. A backup does not hold these logs. To keep them, copy the folder
`crews` out of `ai` in the data folder before then: Settings › App & support › Diagnostics & performance › *Data folder* › *Open*.

## Day 2: back to the old one, and forward again

About a quarter of an hour. This is to know that the way back works, before you need it.

| | Do this | You see | If not |
| --- | --- | --- | --- |
| 1 | Close Neue. Open `neue-master-tool-1.3.n.msi`. Windows may ask as on day 1 | The small window comes and goes | Tell Claude. Do not remove anything |
| 2 | Open Neue | v1.3.n at the foot of the list | Close Neue and do 1 again. If it still shows the other, tell Claude |
| 3 | **First** look at Settings › Data & offline › Device sync | Beside *By itself*, *Off* is the bolder word | Press *Off* now |
| 4 | Open *Decks* | Your own, and `Week one` as you left it | Close Neue and tell Claude |
| 5 | If this Neue offers you an update, leave it | | |
| 6 | Close Neue. Open `neue-master-tool-1.90.n.msi` again, then Neue | As on day 1: it copies once more, and says again that it is the new Neue. Both are right | As on day 1 |
| 7 | Look at the decks once more | The same | Tell Claude |

You may stop after line 4 and go on another day. The old Neue works meanwhile as it always did, with *By itself* off.

**The way back today:** as on day 1.

## Day 3: every page

As long as you like. Use each page for something you would really do.

| | Open | Try |
| --- | --- | --- |
| 1 | Builder, Decks | Search, filter, add and remove cards, groups, undo |
| 2 | Siding, Format, Prep | A plan for a matchup, a web, an event |
| 3 | Present | A slide, and showing it |
| 4 | Duel | A test hand, and a few turns |
| 5 | World, Shootout, Mapper | Open what is there |
| 6 | A deck's guide: open the deck in Builder, then press *Guide* above it | Read a chapter |

Whatever looks or works differently from before: tell Claude what it was, and at what time.

**The way back today:** as on day 1.

## Day 4: Ai

| | Do this | You see | If not |
| --- | --- | --- | --- |
| 1 | Ask Ai something about a deck | It answers, and knows what you told it before | If it says that it has no connection, tell Claude. Do not set it up again |
| 2 | In the evening, in Builder open Ai's panel (Ctrl I, or its face at the top right) and press *Swarm…* (if that word is not there, *More…* and then *Start a Swarm*). Write what it should look into, and choose *Overnight*, then *Minutes*. Take out the number that stands there (480, or the one you took last), type `20`, and press *Start the swarm* | It works without asking you anything and stops by itself, after 20 minutes at most. It may be done sooner: that is no fault. Nobody has to stay. Its report is there. What it wrote stands with *Keep* and *Undo* beside it, for you to choose | Tell Claude |
| 3 | Ask Claude, if you use it at your desk, to restart Neue | Neue closes, and opens again by itself | Open it yourself, and tell Claude |
| 4 | Shut Windows down while Neue is open, and start it again | Neue opens as always, and says nothing of a crash | Tell Claude what it says |

**The way back today:** as on day 1.

## Day 5: the PC meets the tablet and the phone

About a quarter of an hour. The tablet and the phone still have the old Neue.

| | Do this | You see | If not |
| --- | --- | --- | --- |
| 1 | On the PC: Settings › Data & offline › Device sync › *Sync now* | "Synced at" and the time, and the names of the other two, each with "the older app" after it | If it says "A file another device sent is missing from the store", your cloud folder is still bringing files: wait three minutes and press *Sync now* again, and change nothing on any device until it has ended well. If it still says it, or says anything else, tell Claude |
| 2 | On the tablet: *Sync now*. Then on the phone, where you press *Topics* in Settings first | "Synced at" and the time | The same |
| 3 | Look at *Decks* on all three | The same decks everywhere. `Week one` has come to the tablet and the phone | Wait three minutes, press *Sync now* on each again, and look once more. If a deck is missing, go to [If something is wrong](#if-something-is-wrong) |
| 4 | A deck with "(from …)" after its name was changed on two devices | Both are there. Keep the one you want, and delete the other | |
| 5 | On the tablet, change a card in `Week one` (and press *Save* there, if you turned *Auto save* off), press *Sync now*, and then *Sync now* on the PC | The change is on the PC | Tell Claude |
| 6 | On the PC, beside *By itself*, press *On* | *On* is the bolder word | |

**The way back today:** first press *Off* beside *By itself* on the PC, then as on day 1.

## Day 6: the tablet, then the phone

About half an hour. **From here the tablet has no way back.** The new Neue stays on it, and what is wrong is mended there. So do this day only if days 1 to 5 went well.

First the tablet, lines 1 to 8. **Only when all of them are good, the same with the phone.**

| | Do this | You see | If not |
| --- | --- | --- | --- |
| 1 | Settings (on the phone, then *Topics*) › Data & offline › Device sync › *Sync now* | "Synced at" and the time | Not today |
| 2 | Settings (on the phone, then *Topics*) › Data & offline › Backups & restore › *Export*. Android shows its list of apps. Choose Drive, or whichever you use to send yourself a file | You can see the file **from the PC**. Its name ends in `.nmtbackup` | Not today |
| 3 | Bring `kai-master-tool-1.90.n.apk` onto the device: by a cable, or by the cloud folder you use. Mail often refuses such a file | It is in the *Files* app | Look under *Downloads* there. If it is nowhere, not today: tell Claude |
| 4 | See that Ai is not in the middle of an answer. Close Neue. In *Files*, tap that file | Android asks once whether *Files* may install apps: allow it. If Google asks to scan the app, let it. Then *Update*, or *Install* | **"App not installed", or anything about a conflict: stop. Do not remove Neue.** Everything is still there. Tell Claude |
| 5 | Open Neue. Its icon is where it was | Your decks, all of them | If it asks for free space, nothing was changed: make room and open it again. Anything else: do not change anything, close it, and go on at the PC. Tell Claude |
| 6 | Type in a search. Scan a deck's code: on the PC in Builder *Export* (or *More…*, then *Export*), then *QR code to scan*; here *Import*, then *Scan a QR code*. Hold a finger on a card until it stands large, and tilt the device | It works as before, and asks for nothing you had allowed already (camera, microphone, notifications) | Go on, and tell Claude. If it asks for sync's folder again, choose the same one, and tell Claude that too |
| 7 | *Sync now* here, and then on the PC | "Synced at". On the PC this device's name has "(1.90.n)" after it, and no longer "the older app" | Tell Claude |
| 8 | Set Android's own letters to the largest, open Builder, Duel and Settings, and set them back | You can read and press everything. With a phone lying down, *Next turn* (or *End turn*) stays low beside the table | Tell Claude which page |

On the phone, three more:

| | Do this | You see | If not |
| --- | --- | --- | --- |
| 9 | Press *More…* at the top right, then *Duel*. Deal a test hand, open Ai, and press *Next turn* | None of the three makes you wait | Tell Claude which, and about how long |
| 10 | Open a duel. Have somebody call you, answer, and hang up | The duel is as it was | Tell Claude |
| 11 | *More…*, then *Present*. Open a presentation, or make a new one, record a short take of it, and be called meanwhile | The take is there and opens. Hear whether its sound is there | Tell Claude |

If you use TalkBack, or know somebody who does: open Builder with it, and tell Claude what it reads out wrongly.

**The way back today:** the tablet and the phone have none. The PC has one, as on day 5, and is then the only one with the old Neue: tell Claude first.

## Day 7: nothing special

| | Do this | You see | If not |
| --- | --- | --- | --- |
| 1 | Use Neue as on any day, and leave it open for a night | It is as quick in the morning | Tell Claude |
| 2 | On the PC: Settings › App & support › Diagnostics & performance › *Save the file*. Give the file to Claude | A file. It holds no deck and no conversation | Tell Claude |
| 3 | On the PC: Device sync › *Sync now* | "With" and your other devices. **None says "the older app"** | An old tablet or phone you no longer use counts too, if it may ever be opened again: update it, or turn sync off on it |

**The way back today:** as on day 6.

**When every line has gone well, tell Claude: "The week is done."** Stay on the new Neue. The real one, 2.0.0, is then offered to you like any update, on every device. Press *Update* yourself: Claude at your desk cannot install this one for you. On the PC Neue closes, a small window comes and
goes, and it opens again by itself. If it first says what still goes on, let that end, or press *Install* again. On every device save the deck you are working on before, if you turned *Auto save* off. Keep the three files and the exported backups until Claude says that they may go.

If Claude gives you a newer 1.90 in the week, open its installer over the one you have, as on day 1. You are told which days to do again.

---

## If something is wrong

**It looks wrong, or does something odd.** Go on. Tell Claude what it was, and at what time.

**It closes by itself.** Open it again. Then Settings › App & support › Diagnostics & performance › *Save the file*, and give the file to Claude.

**It does not open, or says why it cannot.** Nothing of yours was changed. On the PC open `neue-master-tool-1.3.n.msi`, and go on with the old Neue. (From day 5 on, the first thing in it is Device sync, *By itself*, *Off*.) If that one does not open either, stop there and remove nothing. On the tablet or phone leave it closed. Tell Claude the words it said.

**A deck or a note is missing, or is wrong.** In this order:

1. Close Neue on the tablet and the phone, so that the fault does not travel.
2. On the PC, in the Neue you have now: Settings › Data & offline › Device sync, and beside *By itself* press *Off*.
3. **Only one deck is wrong, and you can still open it:** open it in Builder and press *History* (or *More…*, then *History…*). At the foot of that list stands "Saved versions": press the last good one. (*Put back* stands beside it, and here it is safe: it changes this one deck.) Is it not the right one? Press *History* again, and take the one below. Press Ctrl S to keep the good one. If no "Saved versions" stand there, go on at line 4. The other decks stay as they are. (Versions have no
   notes, and one is kept only when the Main or the Extra Deck changed.) Then go on at line 7.
4. **For anything else:** Settings › Data & offline › Backups & restore › *Restore*. A list opens, each line with its day, why it was made, and how many decks it holds.
5. The newest line is on top. Go down from there to the first one that is **older than the fault**, and press *Restore…* beside it. "Before 1.90.n (from 1.3.n)" is everything as the old Neue left it; after day 2 there are two of them, and the lower one is day 1's. It begins at once.
   It says "Restored … decks". **Every deck, note and setting is now as on that day, also those you changed since.** What you made new since is still there, and a deck you deleted since is back. *Decks* then says "just now" beside every deck, and the order is turned round: that is no fault. How things were a moment ago is in the list too, as
   "Before restoring": restore that one if this was worse.
6. If it is still wrong, or the list no longer has that day: *Restore*, *From a file…*, and the file you exported before day 1.
7. Tell Claude, also when it is good again. Do not go on with the days before you have an answer.

Do not use the *Put back* that stands on the page *Backups & restore* for this. It puts everything back as the old Neue left it, and what you made or changed since is set aside in the data folder and is no longer in *Decks*. After day 2 it also asks which of two days you mean.

**Something is wrong on the tablet or the phone.** Leave Neue closed there, and **do not remove it**. Go on at the PC.
