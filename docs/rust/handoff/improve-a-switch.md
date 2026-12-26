# kai's week, walked by somebody who had not read it before

26 December 2026. [R8](../R8.md) was followed word by word on Linux with the real programs: Kotlin 1.3.6 from its release, and the Rust app
built with `--features switched` as 1.90.1 from `dcdf59d49` and packed as `rust-release.yml` packs it, without the Lounge's page and without
Google's registration. Made-up data only: a "PC" with one of every store, and Kotlin's desktop app beside it in the tablet's place, both synced
through one folder. **1.3.7 was not out, so 1.3.6 stood for it.** Everything marked *seen* happened on the screen; *read* is by reading alone.

**The short of it**: the move, the way back and forward again, and the sync on day 5 lost nothing. But the page's own rescue for a wrong deck does not
bring the deck back, and the app says that it did. That one has to change before day 1. The Kotlin app's own list of backups was empty besides (B1188).

> **kai's own page is [kais-week.md](../../release/kais-week.md)**, written after this on the lead's word. It takes these findings and critic A's fourteen in. Three things in it differ from R8, on purpose: sync is day 5 and the
> tablet and the phone are day 6, so that they still have the old app while the PC is looked at; the check's answer goes to a file, whose verdict is looked up; and `msiexec` is started by `Start-Process -Wait` with its quotes
> written out, which waits and stands a space in a user's name. **None of its PowerShell has been run on Windows: that is wanted before kai gets the page.**

## 1. "A deck is missing or wrong": the page's rescue brings the wrong data back, and says all is well (seen)

"If something is wrong", the row *A deck or a note is missing or wrong*: "Run the Kotlin installer. If it is wrong there too: 1.90.n again, Settings ›
Backups › Before this Neue › Put back, then close it and open it again".

**Every time the Kotlin app was used and 1.90.n opens again, it makes a new copy, and *Put back* takes the newest one alone.** Done to the letter with
a deck gone: the third start copied the data *without* the deck, Put back put that in place, the deck was still gone, and Neue said "Your decks,
settings and files are as they were before the new Neue."

It is so from day 2 on, for everybody, since day 2 goes back and forward. The row's words stay the same as on day 1, with no day in them, and hold what day 1 left. The true copy,
`backups/before-1.3.6`, stays on the disk, and nothing on the screen reaches it.

**What does bring the deck back**, each done here with a deck deleted from the library:

| Where | What was done | What came of it |
| --- | --- | --- |
| 1.90.1 | *Restore*, the line "Before 1.90.1 (from 1.3.6)" of day 1 | Both decks as the old Neue left them. A deck made since stayed. What it found was backed up first |
| 1.90.1 | *Restore*, the line "Export" of the day before | The same |
| Kotlin 1.3.6 | *Restore* | **The list is empty.** A fault of the Kotlin app (B1188): no backup can be chosen there. Mended for 1.3.7 in `2797da86d` |
| Kotlin 1.3.6 | *Restore*, "From a file", the same file in its own `backups` folder | Both decks back, as above |
| 1.90.1 | *Put back*, before any installer was run | The state of day 2, not of day 0 |

Instead of that row's second and third sentence:

> Do not run an installer. In Neue as it is: Settings › Data & offline › Backups & restore › **Restore**, and in the list the line "Before 1.90.n (from 1.3.7)"
> with the date of day 1: that is everything as the old Neue left it. If all was well after that day, take the last line from before the fault instead. What you made since stays. If the deck is
> still wrong, Restore › From a file, and the file you exported before day 1. Only if that does not help either, run the 1.3.7 installer, and say so.
> **Put back**, the row under it, is not for this: after day 2 it holds what was there on day 2.

Ten backups are kept, and every change of app, every restore and every week makes one, so the line of day 1 may be gone in a week with much going back and forth. The exported file stays.

And on day 1, after "Its Put back is not pressed today": "nor on any other day of this week, unless you are asked to."

**In the app (Rust, `start::kept(..).pop()` in `backups.rs`)**, for whoever has it: the row should say the day of its copy, and offer the first one too where there are
more. The sentence after a put back should name that day. As it is, it is true only for somebody who never went back.

## 2. "One deleted" on day 1 may be a real deck (seen)

"A deck made, one changed, one deleted." The app asks and says "This cannot be undone". With sync on again on day 5 the deletion went to the tablet as well.

> Make two new decks and give them names nobody else's have. Change one, delete the other. Your own decks are not needed for this.

## 3. A deck changed on the tablet between day 1 and day 5 becomes two (seen)

Nothing on the page says that the devices are apart for four days. Lanterns was changed on both. On day 5 the tablet's version kept the name, and with it the place its web,
guide and notes point to, and the PC's four days of work were in "Example Lanterns (from PC)". Nothing is lost, and "no deck is missing" is true, but it looks like a fault.

Before day 1, under the switch beside "By itself":

> From now until day 5 change decks on the PC alone. One changed on another device too is there twice on day 5: once under its name, and once with "(from PC)" after it.

On day 5: "**No deck is missing**, and any with "(from …)" after its name was changed on two devices: keep the one you want."

## 4. "Every deck there" cannot be checked by looking (seen)

The note at the first start says "Your 2 decks are here". The page Decks said "1 deck" at the same moment: it leaves out the decks of a web, which are on Format. Somebody
who compares the two believes that decks are gone. The page does not mention the note at all, which is the best proof there is.

Before day 1:

> In the old Neue, Settings › Data & offline › Backups & restore › Restore shows how many decks each backup holds. Write down the number beside the newest line, and press Cancel.

Day 1:

> A note at the bottom right says "This is the new Neue. Your … decks are here." It is the number you wrote down. Decks shows fewer if some of yours are in a web: those are
> under Format.

## 5. The copy of the folder may go to the web (read)

The steps put `neue-copy` on `$env:USERPROFILE\Desktop`. Where OneDrive looks after the desktop, one of two things happens: that folder is copied to OneDrive, or the desktop kai sees
is another folder, so that `neue-copy` is not on it, and step 7 ("Delete `neue-copy` and `neue-try` from the desktop") finds nothing to delete. [The key's page](../../release/android-key.md)
avoids the desktop for this reason.

> Use `$HOME\neue-copy` and `$HOME\neue-try` in every line, and in step 7: `Remove-Item -Recurse "$HOME\neue-copy", "$HOME\neue-try"`.

On a Mac `~/neue-copy` and `~/neue-try`, where iCloud may look after the desktop in the same way.

## 6. Two lines that must not be pasted together stand in one box (read)

Step 4: `msiexec /a …` and, under it, `$neue = (Get-ChildItem …)`. "The first line returns at once: wait until its small window has gone" is written *after* the box. Pasted together, as anyone would, the
second line looks into a folder that is not filled yet, `$neue` is empty, and step 5 fails with words about `&` that say nothing. The same happens to somebody who closes PowerShell and goes on tomorrow.

> Two boxes, with the sentence between them. And before step 5: "If you closed PowerShell since, paste the line that begins `$neue =` again."

If a session with Windows can try it: `Start-Process msiexec -Wait -ArgumentList …` would wait by itself.

## 7. The check's verdict is not where the page says (seen)

The answer had 85 lines. `| more` stops at each screenful until the space bar is pressed, which the page does not say, so the first screen looks like the end. And "**Lost** as the last words, with lines under
it" is two things at once. With "nothing lost, but reading moved" the verdict is followed by a list too.

> Press the space bar until the lines end. Then look upwards for the line that begins `copy-check: ` and says "nothing lost" or "lost". What stands under it are the names that go with it.

`--move-check` has three lines and needs none of this. "Never a deck, a card or a file's name" is nearly true: the backups are named, by their date and reason.

## 8. No path in the week is as it is on the screen (seen)

Settings is a list of six parts, and each page is inside one. The names differ too. *Find a setting* at the top finds each. The app's own note says it rightly.

| The page says | It is, in both apps |
| --- | --- |
| Settings › Sync | Settings › Data & offline › Device sync |
| Settings › Backups | Settings › Data & offline › Backups & restore |
| Settings › Updates | Settings › App & support › Updates & setup. The version alone stands at the foot of the list of pages on the left |
| Settings › Diagnostics & performance | Settings › App & support › Diagnostics & performance |
| "the switch beside By itself" | the words **On** and **Off** beside it, the one in force darker |
| "Synced at" with the time under it | in the row *Status*, at the left |

A phone's settings were not looked at.

## 9. Day 5 looks as if it had failed for up to three minutes (seen)

"A deck changed on the PC reaches the Kotlin app on the tablet": it did, about three minutes after Sync now on the PC. A folder and WebDAV are asked every three minutes, Google Drive every twenty seconds.

> On the tablet press Sync now too, or wait three minutes.

And "None that was deleted is back" can be looked at only after that.

## 10. How the APK gets onto the tablet is not said (read)

It is a `.zip` on GitHub, for somebody signed in there. "The 1.90.n APK opened on the tablet, from its Files app" begins one step too late. Which run is meant is not said either: there will be
several of that name, and a trial that was not whole is one of them.

> The session gives kai one link, to the run. On the PC: both zips downloaded, each opened, and the file in it dragged out into one folder. The `.apk` goes to the tablet by a cable or by the cloud folder kai
> already uses, not by mail, which often refuses one.

"Its real number for `n`" is asked in three places. The link's sentence should give it, and the lines to paste should have it in them already.

## 11. What to do with the next 1.90 is not said (read)

If something is mended in the week, kai is sent 1.90.n+1. Is it installed over the one there? Does the week begin again, or the day? Do the tablet and the PC need the same?

> A newer 1.90 is installed over the one there, as on day 1. No new copy is made and no old Neue is needed in between. You are told which days to do again.

(That it makes no new copy is read from `start.rs`, not tried.)

## 12. The week has no end (read)

After the last tick nothing says what happens: whom to tell, whether to stay on 1.90.n, whether to put 1.3.7 back before 2.0.0.

> When every line is ticked, say "The week is done". Stay on 1.90.n: 2.0.0 is offered in Neue like any update. Keep the 1.3.7 installer and the exported backup until you are told that the way back is closed.

And "the days are counted again" should say from which: "from day 1".

## 13. Day 2's second half is a first start again (seen)

"And 1.90.n the same way" shows the same note as on day 1 and copies everything once more, so the small window may count files a second time.

> It copies your data once more, and says again that this is the new Neue. Both are right.

## 14. The part for kai stands in the middle of the part for us (seen)

kai's first step is at line 338 of 605 ("Trying it on kai's own computer"), the week at line 481, the rescue at line 582, and "Not before the sync release is on every device" is between them. Two lists on the way say the
opposite of what is true now: "**Still missing before the Rust app may open the folder itself**" has the door unticked ("Today only a test can open one") while the build of today opens it, and DATA.md ends with
"The door itself" under *Still open*. A person who reads that stops, rightly.

**Proposed**: a page of its own, `docs/release/kai-week.md`, with nothing but this order: what you need, the days before, day 1 to 7, if something is wrong, the end. No row there says "tried on CI", "B1092" or
"D5". R8 keeps the rest and points to it. The version of the old Neue is written in several places of kai's part; a page of its own could say it once at the top.

## What held, and can be promised

All seen on Linux, on one made-up home or two:

- Export, Sync now, By itself off, and all of it still so after the switch.
- The first start: the note, both decks, the row "Before this Neue" with the right version. The words of the copying window are those on the page.
- Decks made, changed and deleted in one app stood so in the other, back and forward.
- The app ended by force just after its first start opened again as usual, with one whole copy.
- Restore from the list in 1.90.1, and from a file in the released Kotlin 1.3.6, after a deck was gone.
- Neue opened twice: the second one ends, the first goes on. A library that another program holds: it says so in the page's words, and changes nothing. On this machine only in the terminal, since a
  Linux without `zenity` has no window for it.
- "With Tablet (the older app, last changed 26 Dec)" as day 5's last step says.

## Not tried, and only a Windows PC, a tablet or a phone can show it

- All of Windows: `robocopy`, `msiexec /a` without an administrator and with a space in the user's name (the path in `TARGETDIR` then has one, and PowerShell hands such words on in its own way), SmartScreen, both `.msi` over each other, the box with
  "Another program has it open", Neue open while the installer runs, and what `more` does there.
- All of Android: the update from the Files app, the keys after it, the camera, the tilt, TalkBack, a call in a duel.
- 1.3.7 itself. The days with Ai, a crew overnight and Claude at the desk. Day 3's pages one by one. Sync by Google Drive or WebDAV. A real year's data.
- A Mac.
