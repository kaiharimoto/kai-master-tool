# B1601: a data folder on a share or a mapped drive

31 December 2026. Nothing is built. *Read* is from our code, SQLite's source as it is built here (3.50.2) or a page named below. What was tried since is [below](#what-the-trial-said).

**My view: open there, in the app itself, on Windows, after the switch, and only with the folder held: at the opening, and anew after every cut, before a byte is written.** A lock alone is not enough for
two computers with copies of their own, so the file for each computer and a backup on this one come with the opening, and not after it (critic A). A school or a company chooses such a folder for the person (Folder Redirection of AppData), and
Kotlin opens it. A refusal protects nothing they have: it is an app without their decks. The preview goes on refusing.

**Decided by the lead, 31 December 2026**: Neue opens there only when the lock is held, and is asked for again before the first write after any cut; when a file there says which computer has it open and since
when, so that another is told that name and opens nothing; and when a backup on this computer was made at that opening. All of it comes with the opening, or none.

## Today

- `lexical.rs` refuses `\\server\share` and `\\?\UNC\...`. A mapped drive (`Z:`) is refused too, for its real path is the second (read). On Linux and a Mac a mounted share is a plain path, and is
  opened already: nobody decided that, and most of what stands below is true of it now.
- Until fcb8bf608a the person read: *"\\\\server\\..." cannot be Neue Master Tool's data folder: it is a network path*. 
- An update to the Rust app ends there, and the old one is put back (read in `main.rs`, not tried). Whoever installs it by hand has no app that opens.
- The refusal was made for the preview: `\\localhost\C$\Users\...` is a second way into Kotlin's folder, and safe Rust on Windows cannot tell that two paths are one folder. The app itself wants that
  very folder, so that reason is gone there.

## What would have to hold

| Thing | Here | On a share | Where it does not |
| --- | --- | --- | --- |
| **The lock** `neue.lock` | `LockFileEx`, as Java's | The server keeps it, so two computers keep each other out. It goes with the connection | Over a folder taken from Kotlin the app already ends where it has no lock. Keep that. Kotlin opens without: the one place where we would be stricter |
| **The rename** | A new file beside, put in its place, three tries more | One step at the server. A cut line may leave it done and called failed | The next write is the same file again. Not a loss |
| **The wait for the disk** | `settled` | The server is asked to; whether it does is its own affair | Cannot be seen. A power cut at the server may lose the last write |
| **SQLite's journal** | The old kind, beside the file, never WAL: nothing turns WAL on, and WAL is the one that cannot work there | Works as far as the server's locks are true. SQLite says that this differs from server to server, and that it does not test it | A journal left by a cut line is played back at the next opening, as after a crash |
| **The drive that goes away** | `library_again` holds the folder anew and opens the library anew; where another wrote meanwhile, theirs stands and the open deck is kept beside it. It looks **only once a write to the library or the settings has failed** | The lock went with the connection. What goes by path, as Ai's files do, may be written once the line is back, with the folder another's by then | Not enough as it is. After a cut nothing may be written, by any door, until the folder is held anew; where it cannot be, nothing is. Today it goes on without, but over a folder taken from Kotlin |

## The two that worry me

1. **Offline Files.** Windows may keep a copy of the folder on each computer and work on that. The lock is then that computer's own, both computers open, and Windows later asks which *whole library* to
   keep. Kotlin has the same hole. I know no way to see it from safe Rust as it happens. Afterwards it can be seen: [below](#offline-files).
2. **Waiting.** Each saved file asks for its real path several times and is waited for, and each deck saved is waited for more than once (`synchronous = EXTRA`). Every one is a journey to the server: with
   30 ms a journey, a save may take a second. Whatever of it is on the window's thread would be felt. This wants a figure before a word is promised.

## What is said

- Open there, once, in Settings beside the folder: *Your decks are on a network drive. Use Neue on one computer at a time, and keep a backup on this one.*
- No lock: *Neue could not hold its folder on the network drive for itself, so it did not open. Nothing was changed. Close Neue on your other computers, or ask whoever looks after the drive whether it
  allows files to be locked.*
- Held by another computer: today's words send the person to the taskbar of this one. Instead: *Neue is open on another computer with the same folder. Close it there first.* `neue.open` does not say which
  computer it is on, so this wants a second file beside it, for Kotlin reads that one too.
- The drive goes away and comes back: as now.
- Until any of this is built (fcb8bf608a): *Neue cannot keep its data on a network drive yet. Nothing was changed. Its folder: \\\\server\\...* That the version before could is left out: it would have to be
  taken back once that one is not to be had.

## What the trial said

Run 53063872886, 1 January 2027, `windows-latest`, a share of the machine with itself. All five planted faults were found, and all that must hold did, by the share's path and by a mapped drive.

| | By the path | By the drive | Its own disk |
| --- | --- | --- | --- |
| The lock | Keeps another out; free 5 ms after its program was ended | The same, 6 ms | Not asked |
| 200 saves over a file that is read without a pause | All went through, 180 refusals on the way, 43 s. Never half a file, never none | 178 refusals, 41 s | **Not asked** |
| A save over a file that is kept open | Refused: access is denied | The same | **Not asked** |
| 1,000 files, the middle one | 5.4 ms | 5.5 ms | 4.0 ms |
| 1,000 rows, the middle one | 15.1 ms | 14.9 ms | 15.3 ms |
| Taken away in a save, and back | Nothing lost that was said to be done | The same | - |

- **New**: on a share a save is refused for as long as another program has the file open, and under a reader that never rests nearly every one was refused at first. The app tries four times in an eighth of a
  second and then owes it. Whether the machine's own disk does better in this very trial was not asked, which is a gap in it; `replaced.rs`, whose reader rests a little more on a Windows disk, asks that every save go through in those four tries.
- **The lock of a program that lived through the cut was still there.** That cut was a second or two, and the trial does not show that the program's own line was cut with it. It says nothing of a long
  one, or of a server that starts again. So the rule stands: held anew before the first write.
- The times say nothing of a real line, for there was none.

## What the second trial said

Run 53069997573, 1 January 2027 (53068945984 before it made no share and tried nothing). It is red, by the script alone: the cut for a moment ended in a PowerShell line that failed without a word, and took the
fifth planted fault with it. The rest ran, by the path and by the drive.

- **The refused saves are the share's.** On the machine's own disk none of 200 was refused under the same reader, and a save over a file kept open was done. On the share 192 and 169 were refused at first, and
  one over a file kept open is refused for as long as it is open. So on a share whoever reads Neue's files, a backup program or another computer, holds its saves up.
- **Three minutes away, and the file server stopped and started again**: nothing lost that was said to be done, and the library sound, all four times. The share was used again at once.
- **The line of a program that lived through it was cut, and stayed cut once the share was back.** A file it has open there since before says so at the first write. What goes by a path works again. So a file
  held open beside the lock is how the app can know, before a write, that it has to hold the folder anew.
- **Whether its lock stood.** The run said "kept", to another program of the same computer. I wrote here that the server cannot have said so, its service having been stopped. **That was wrong**: the next run asked
  the server.

What it means for the terms: they stand, and "held anew before the first write after any cut" has a way to be built.

## What the last trial said

Run 53080813576, 1 January 2027, green: all five planted faults found, all that must hold does, by the path and by the drive.

- **The lock was still there at the server** once the share was back, after all six cuts, also where the file server had been stopped and started: a program on the server's own disk was kept out. Why, I do not
  know. Windows may open again by itself what was open over a line that was cut, and lock it again; then the lock was gone for a while, and whoever came in between would have had the folder. Nobody came in
  between here, so this is not shown.
- **The folder is held anew at the first try**, in a millisecond at the most, all six times, and the server knows of it. `library_again`, which asks once and does not wait, would have had it.
- The rename as before: none of 200 refused on its own disk; 208 and 178 on the share, and one over a file kept open is refused.
- Nothing was lost that was said to be done, all six times.

**Not asked, and it matters to how the app is to know of a cut**: every time the file held open was written to *while* the share was away, and was dead from then on. Most cuts will find the app idle. Whether a
file that nobody touched meanwhile is dead too at the next write, or is opened again by Windows without a word, is not known. Until it is, the open file is a sign where it speaks and no proof where it is silent,
and the app must hold the folder anew by another sign as well: the file that says which computer has the folder, read again before a write after any pause.

## Offline Files

**What a person would notice.** Nothing while it happens: both computers open, both save, neither says a word. Once they meet the server again, Windows' Sync Center counts a conflict and asks which version of
`kai_master_tool.db` and of some small files to keep, under names that mean nothing to them; many never see the question. After it, everything made on one of the two since they parted is gone from Neue: a deck, results, a
night of Ai's. No fault is shown, for the library that is left is whole. Backups lie in the same folder under
their time and reason, so those of both computers should come through: the lost work is most likely in the newest one the other computer made, and what is in a backup says which computer that was.

**What the lock file could say.** Not `neue.lock` itself: Windows lets nobody read the bytes another program has locked, and two copies of one file are the very conflict. But a file for each computer can, for
two computers never write the same one: `open/<a made-up id of this computer>.json` with its name, when Neue was opened there, and when it last saved. Then:

- *Before*: a start that finds the lock taken says which computer has it, and since when. That is the second file the words above want.
- *Afterwards*: with a true lock no two of those times can lie across each other. Where they do, both were open on copies of their own, which nothing else would tell. The next start says: *Neue was open on
  this computer and on "Desk" at the same time, on 3 January from 14:10 to 15:02, each with a copy of its own. Windows keeps only one of the two libraries. If something is missing, open Settings › Data &
  offline › Backups & restore: the backup "Desk" made then has it.*
- *Its bounds*: it goes by two computers' clocks, so a few minutes across each other prove nothing. It says it once, afterwards, and mends nothing. A computer's name goes no further than the person's own folder:
  not into the log, nor a report. A program that ended by force leaves its last save as its end.

That is worth having on any drive that travels, not on a share alone: a folder kept by a cloud service parts in the same way.

## The work, in this order

1. **A trial, before a line of the app.** It is written: `tools/rewrite/on-a-share.py`, and the job as text beside this page, `rust-on-a-share.yml.txt`. A Windows runner shares a folder with itself; the
   app's own doors try the lock from two programs, the rename over a file being read and one kept open, a thousand saves with their time beside the same on its own disk, and the share taken away in the
   middle of a save and brought back. Five faults are planted first and must be found, a rename in two steps among them. **Such a share is one computer**: that two computers keep each other out is still untried
   after it, and wants two machines. It shows no slow line, no other server and no Offline Files. It has run: see above.
2. **The hold, for as long as the app lives**, and this before anything opens there: whether the lock still stands is asked at the one door all writes go through, once a write or a read there has met a line that was cut,
   and nothing passes it until the folder is held anew.
3. **With the opening, and not later**: the file for each computer (`open/...`), and backups kept on this computer by themselves, for with Offline Files the lock is true and worth nothing.
4. `Lexical` learns `\\server\share` as a drive, for the app itself and not for the preview, with the wall's tests for both. `localhost\C$` stays shut for the preview.
5. What is started *in* a folder there: `cmd.exe` cannot stand on a `\\` path, so Python, Claude Code and the like want their working folder on this computer.
6. The words above. Only then does the refusal go.

Most of it is the wall's tests. If the trial shows a lock that lies or a rename in two steps, my view turns: then refuse with the last words above, and offer to put the
folder on this computer.

**Sources:** [SQLite over a network](https://sqlite.org/useovernet.html), [SQLite's WAL](https://www.sqlite.org/wal.html), [Offline Files, as Microsoft tells it](https://techcommunity.microsoft.com/blog/FileCAB/demystify-offline-files/425572),
read as a search gave them and not whole. That a lock goes with its connection, and that `cmd.exe` refuses a `\\` folder, is what I know and not what I looked up.
