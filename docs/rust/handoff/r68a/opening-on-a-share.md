# B1601: how a data folder on a share is opened

The form, 1 January 2027, for critic A to read before anything is built. Its terms are the lead's (DECISIONS, 31 December 21:27 UTC, and EARLY.md, 1 January 03:31 UTC); what the trial showed is in
[on-a-share.md](on-a-share.md). Windows, and the app itself: the preview refuses a share as ever, and a mounted share on Linux or a Mac stays what it is, a plain path.

**What is a share**: a folder whose real path begins `\\server\share`, so a mapped drive too. Every other word below is for such a folder alone: on a disk of the computer's own nothing changes, not one call more.

## At the opening, in this order

Nothing is written before step 5 but the lock's own file.

1. **The lock**, as today, waited for 20 s. Another has it: who it is, is read from `open/` (below). *Neue is open on "Desk" since 14:10, with the same folder on your network drive. Close it there first.* Nothing opens.
   No lock to be had at all: *Neue could not hold its folder on the network drive for itself, so it did not open. Nothing was changed.*
2. **Who was here.** `open/` holds one small file for each computer. One of another computer that is not closed, though we have the lock: that Neue was ended by force, or Offline Files gave both of us a lock. Nobody
   can tell which. So it is asked, and the answer that stands ready is no: *Neue was opened on "Desk" on 3 January at 14:10 and last saved at 15:02. It was not closed there. If it is still open there, close it first:
   two computers on one folder lose work.* **Do not open** / *It is closed there*. **The lead's words are "is told that name and opens nothing"**: this is the one place where I would let the person say
   otherwise, or a computer that broke would shut them out of their decks for good.
3. **Two that were open at once.** Where another's times lie across this computer's own last ones by more than ten minutes, it is said once, with the way to the backups. It hinders nothing.
4. **A backup on this computer**, an ordinary `.nmtbackup`, which any Neue restores: in `%LOCALAPPDATA%\NeueKept\<a print of the folder's path>\`, the newest five kept. Where that place is on a share as well, or the disk is
   full, Neue does not open and says so. It is made anew only where the folder has changed since the newest one here, by the library's print and by the names, lengths and times of the files that go into a backup: else
   every start would wait for every picture to come over the line. The window of a first start's copy stands while it is made, and closed it opens nothing.
5. **This computer's own file** in `open/`: `{"id", "name", "opened", "saved", "closed", "run"}`. The id is made up and kept beside the backups, so that two computers of one name are two. `saved` goes forward with a save and at
   most once a minute, never by a clock of its own, so that with nobody there nothing is written.

## While it is open: one state, asked at one door

`DataRoot` gains a **line**, which stands or is cut. Every door that writes (`write*`, `append*`, `put_in_place`, `cut`, `rename`, `create_dir`, `remove_file`) asks it first:

- **Every time**: a byte written by the very handle that has the lock, and waited for. That handle was dead after each of the trial's six cuts. One journey to the server.
- **After a pause** of ten seconds since it last stood: `open/` is read again as well, for Windows may have opened the handle anew by itself (not known, and the third job asks it). Our own file must still bear this start's
  `run`, and no other computer may have opened since.
- **Cut is cut**: from then on every door refuses at once, with one refusal of its own, until the one way back below. No door mends it by itself.
- **The library** goes by SQLite and not by our doors. Its commit hook asks the same line, and a hook that says no makes SQLite roll back: nothing of it is in the file. (rusqlite's feature `hooks`; the refusal is told as a drive
  that is away, which is owed and tried again.)

**What writes by a path and not by a door**: some fifteen places take `file_path` and write themselves. They are two kinds.

- *The person's*: a take's video, the keys, a guide's art in parts, a course's downloads, Ai's traces. They take a new `file_to_write`, which asks the line, and ask once more before the file is given its name.
- *This computer's own*: the folder Claude Code and Codex run in, the browser's profile, a World's Python, updates, the voice models, the trainer. They go to this computer, beside the backups. `cmd.exe` cannot stand in a
  `\\` folder, a browser does not work with its profile on a share, and none of it is anybody's work.

A test reads the sources for who takes `file_path` and then writes, as the one for the waits does (B1599).

## The way back

`library_again` is it, as today: it is tried again by what is owed, and nothing else calls it. On a share, in this order: the old hold let go and the folder held anew; `open/` read; the library opened anew, always; its
print held against the one this window saw last. All as it was: the line stands, and what is owed is written. Anybody was here meanwhile, by `open/` or by the print: theirs stands, the open deck is kept beside it, and all
pages read anew, as it is today for a drive that was elsewhere (`stands_beside`). Held by another now: nothing is written, and the window says who has it. **New: it asks the line first, not SQLite**, for after a cut that found
the app idle, SQLite has not noticed.

## The close

`closed` is set once all is kept. A line that is cut then is not waited for longer than today's close allows; the next opening anywhere asks by step 2.

## What it does not do

- It does not see Offline Files while they part the folder. It says so afterwards (3), and the backup here has the state of each opening. **What was made since the opening, on the copy that Windows drops, is lost** unless a
  backup of that day has it.
- Kotlin's app knows the lock and nothing of `open/`. It keeps us out and we it, without a name: *another computer*.
- A save stays as slow as the line is, and one journey slower. A save over a file that another program reads is refused and owed, as the trial showed.

## How it is held

- A seam in `neue-profile` under `testing`: a folder in the temporary folder taken for a share, whose line a test cuts, mends, or lends to another computer. So all of the above but the real path is tested on every system.
- Each door refuses on a cut line: by a list of the doors, which a test reads off the sources.
- The opening: each of the five steps falling by itself, and nothing written before the fifth. The way back: nothing between, another between, another still there, a handle that is opened anew without a word.
- The wall: `\\server\share` for the app itself and never for the preview; a drive whose real path is one; `..`, devices, `\\localhost\C$`; a home of the person's on a share.
- Six planted faults at the least: the line asked only once; asked after the write; mended by itself; `open/` not read after a pause; the hook left out; the backup made after the first write.

## In which order

1. The line in `neue-profile`, its doors and the seam. 2. The library's hook and the way back. 3. `open/`, the backup here and the opening's words. 4. What is this computer's own. 5. The path: `Lexical` takes a share, for the app
itself. **The refusal goes with the fifth and not before**, so that no half of it opens anything. Then the trial by two computers, and only after it a version.

## What the reading changed

Critic A's yes to the form, with six musts (`docs/rust/handoff/critic-a-share.md` on `improve/a-critic`, 23bc0f51b1), and the lead's bound on the question of step 2 (DECISIONS, 1 January). **Where this part and the one above differ, this
one is what is built.**

1. **The line is asked once more just before a file takes its place**, by the server itself and not by an answer of a moment ago. What is left is the rename alone.
2. **SQLite writes pages into the library before its hook is asked, once its memory is full.** So on a share `cache_spill` is off on every connection that can write, and a write larger than the cache is tried: refused, the file is the same to
   the byte.
3. **A cut line is asked for again by a clock**, every five seconds, on a thread of its own: and that thread is the one that renews this computer's file, every twenty seconds while Neue is open. So on a share, and there alone, something is written
   with nobody there. It draws nothing.
4. **The line has a turn.** Another computer was here: the turn moves, and whatever holds the old one stays cut for good: a run of Ai, sync, a course, the Mapper. The window keeps its open deck beside what stands, and then **Neue starts itself again**.
   That is how everything reads anew, and no list of ours has to name it all. A folder that cannot be locked is away, and nothing goes on without the lock.
5. **The backup reads a copy**: the library and a journal beside it are copied here, and settled on the copy.
6. **The update's script is told** that Neue is at work, as the first start's copy tells it. A start that nobody began by hand, as by *Keep Neue running*, asks nothing: it ends, and is not begun again before the person opens Neue.

**The question of step 2**, by the lead's words: the lock is ours, the file is another computer's, and it stood still for three of its own renewals, a minute, while we watched. It names that computer and when it last wrote, says what may be lost if Neue is
still open on it, and opens on *It is closed there* alone. A file that moves is refused without a question. Our own, from before a crash, is no question. The backup here comes before it.

**A byte each time**, and in a row of writes an answer stands for one second. **The backup is not made anew** where the kept one is found whole at that start and what it is compared by lies inside it; what cannot be read counts as changed. Kept are the
newest five and the last of each of seven earlier days, and never let go is the last from before two were open at once.

**Left for the trial**: whether Windows tells that it works on an offline copy (`FileRemoteProtocolInfo`). To ask it wants `unsafe`, which no crate of the desk may have, so the trial asks it first, by another program.
