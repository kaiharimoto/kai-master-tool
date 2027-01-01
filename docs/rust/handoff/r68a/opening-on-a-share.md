# B1601: how a data folder on a share is opened

The form, 1 January 2027, with critic A's reading (`docs/rust/handoff/critic-a-share.md` on `improve/a-critic`) and the lead's words (DECISIONS, 31 December and 1 January) folded in. Critic A's yes: dc5c3631af. What the trial
showed is in [on-a-share.md](on-a-share.md). Windows, and the app itself: the preview refuses a share as ever, and a mounted share on Linux or a Mac stays what it is, a plain path.

**What is a share**: a folder whose real path begins `\\server\share`, so a mapped drive too. Every other word below is for such a folder alone: on a disk of the computer's own nothing changes, not one call more.

## At the opening, in this order

Nothing is written before step 5 but the lock's own file.

1. **The lock**, as today, waited for 20 s. Another has it: who it is, is read from `open/` (below). *Neue is open on "Desk" since 14:10, with the same folder on your network drive. Close it there first.* Nothing opens.
   No lock to be had at all: *Neue could not hold its folder on the network drive for itself, so it did not open. Nothing was changed.*
2. **A backup on this computer**, an ordinary `.nmtbackup`, which any Neue restores: in `%LOCALAPPDATA%\NeueKept\<a print of the folder's path>\`. It reads a copy: the library and a journal beside it are copied here and settled on the
   copy. Where that place is on a share as well, or the disk is full, Neue does not open and says so. It is not made anew where the kept one is opened and found whole at that start and what it is compared by, the library's print and the files'
   names, lengths and times, lies inside it and is the same; what cannot be read counts as changed. Kept are the newest five, the last of each of seven earlier days, and the last from before two were open at once. The window of a first start's
   copy stands meanwhile, and closed it opens nothing.
3. **Who was here.** `open/` holds one small file for each computer, renewed every 20 s while Neue is open there. Another computer's that is not closed, though we have the lock, is watched for a minute, three renewals, with a window that
   says so. *It moves*: refused, without a question. *It stands still*: the person is asked, and the answer that stands ready is no. *Neue was left open on "Desk", and last wrote there on 3 January at 15:02. If it is still open there, close
   it first, or work may be lost.* **Do not open** / *It is closed or asleep there*. Our own file, from before a crash or a start anew, is no question.
4. **Two that were open at once.** Where another's times lie across this computer's own last ones by more than ten minutes, it is said once, with the way to the backups. It hinders nothing. A way back after a cut begins a new `opened`, or a
   laptop that woke would be told this for nothing.
5. **This computer's own file** in `open/`: `{"id", "name", "opened", "renewed", "closed", "run"}`. The id is made up and kept beside the backups, so that two computers of one name are two.

**Nobody there to answer**: a start that no person began, as by *Keep Neue running*, asks nothing and ends, and is not begun again before the person opens Neue. **An update's script** is told that Neue is at work, as the first start's copy tells it.

## While it is open: one state, asked at one door

`DataRoot` gains a **line**, which stands or is cut. Every door that writes asks it first:

- **Every time**: a byte written by the very handle that has the lock, and waited for. That handle was dead after each of the trial's six cuts. In a row of writes an answer stands for one second.
- **Once more just before a file takes its place**, by the server itself and not by an answer of a moment ago: a write that was held up goes through once the share is back. What is left is the rename alone.
- **After a pause** of ten seconds since it last stood: the others' files in `open/` must be what they were, for Windows may have opened the handle anew by itself.
- **Cut is cut**: from then on every door refuses at once, until the one way back below.
- **The line has a turn.** Another computer was here: the turn moves, and whatever holds the old one (a run of Ai, sync, a course, the Mapper) stays cut for good.
- **The library** goes by SQLite. Its commit hook asks the same line, and a no makes SQLite roll back. SQLite writes pages into the file before that once its memory is full, so `cache_spill` is off on every connection that can write.

**A beat** on a thread of its own, on a share alone: every 20 s it asks the line and renews this computer's file; while the line is cut it asks for the way back every 5 s. It draws nothing.

**What writes by a path and not by a door**: some fifteen places take `file_path` and write themselves.

- *The person's*: a take's video, the keys, a guide's art in parts, a course's downloads, Ai's traces. They take a new `file_to_write`, which asks the line, and ask once more before the file is given its name.
- *This computer's own*: the folder Claude Code and Codex run in, the browser's profile, a World's Python (its files are the person's and stay), updates, the voice models, the trainer, the keeper's own files. They go to this computer, beside
  the backups. `cmd.exe` cannot stand in a `\\` folder, and none of it is anybody's work.

A test reads the sources for who takes `file_path` and then writes.

## The way back

`library_again`, off the window's thread, called by what is owed and by the beat. The old hold let go and the folder held anew, and **nothing goes on without the lock**; `open/` read; the library opened anew, always; its print held against
the one this window saw last.

- *All as it was*: the line stands, and what is owed is written.
- *Another was here* (by `open/`, by the print, or by a last line of the log that is not ours, for Kotlin's app leaves nothing in `open/`): theirs stands. The open deck is kept beside it, and what else was typed and is kept nowhere (Prep, a
  note, a guide's paragraph) is kept beside or said to be lost. Then **Neue starts itself again, and only with the lock in its hands**, so that everything reads anew.
- *Another has it now*, as where a laptop wakes: nothing is written, and the window says who has it.

## The close

`closed` is set once all is kept. A line that is cut then is not waited for longer than today's close allows. Files of computers that closed are cleared after some weeks.

`open/` holds computers' names: in no backup, no sync, no diagnostics file, no log, and not for Ai or the operator to read.

## What it does not do

- It does not see Offline Files while they part the folder; it says so afterwards (4). What was made since the opening, on the copy that Windows drops, is lost unless a backup of that day has it. Windows may be able to tell
  (`FileRemoteProtocolInfo`, flag 0x2); the trial asks it, by another program, for it wants `unsafe`, which no crate of the desk may have.
- It knows of another computer only its last opening. Two that were open at once in one before that are not told of it.
- A web folder may stand under a server's plain name, and only the protocol tells it: Windows writes both alike. What is written with an `@`, or as `DavWWWRoot`, is refused. The trial is to ask the other.
- Kotlin's app knows the lock and nothing of `open/`. It keeps us out and we it, without a name: *another computer*.
- Only Windows' own file server was tried, and no box at home that runs Samba. No word of ours promises it.
- On a share an update's check hears that the new version began, and nothing more. A version that starts and then cannot open the folder is put back by its three crashes alone, or by hand.
- A save is some journeys slower. A save over a file that another program reads is refused and owed.

## How it is held

- A seam in `neue-profile` under `testing`: a folder in the temporary folder taken for a share, whose line a test cuts and mends. So all but the real path is tested on every system.
- Each door refuses on a cut line: by a list of the doors, which a test reads off the sources.
- The opening: each step falling by itself, and nothing written before the fifth. A holder that only renews is refused without a question; one that stands still is asked about after the third beat and not before; our own is no question.
- The way back: nobody between, another between, another still there, a handle opened anew without a word, a laptop that wakes.
- A write larger than SQLite's memory, refused: the file is the same to the byte.
- The wall: `\\server\share` for the app itself and never for the preview; a drive whose real path is one; `..`, devices, `\\localhost\C$`; a home of the person's on a share.
- Planted: the line asked only once; asked after the write; not asked before the rename; mended by itself; `open/` not read after a pause; the hook left out; the backup made after the first write; the beat left out; a run from before the cut that
  writes after another was here.

## In which order

1. The line in `neue-profile`, its doors and the seam. 2. The library's hook, the beat and the way back. 3. `open/`, the backup here and the opening's words. 4. What is this computer's own. 5. The path: `Lexical` takes a share, for the app itself.
**The refusal goes with the fifth and not before**, so that no half of it opens anything. Then the trial by two computers, and only after it a version.
