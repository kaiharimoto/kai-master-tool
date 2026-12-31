# B1601: a data folder on a share or a mapped drive

31 December 2026. Nothing is built. *Read* is from our code, SQLite's source as it is built here (3.50.2) or a page named below; nothing was tried on Windows or on a share.

**My view: open there, in the app itself, on Windows, after the switch, and only with the folder held.** A school or a company chooses such a folder for the person (Folder Redirection of AppData), and
Kotlin opens it. A refusal protects nothing they have: it is an app without their decks. The preview goes on refusing.

## Today

- `lexical.rs` refuses `\\server\share` and `\\?\UNC\...`. A mapped drive (`Z:`) is refused too, for its real path is the second (read). On Linux and a Mac a mounted share is a plain path, and is
  opened already: nobody decided that, and most of what stands below is true of it now.
- The person reads: *"\\\\server\\..." cannot be Neue Master Tool's data folder: it is a network path*. It names no way on.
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
| **The drive that goes away** | `library_again`: held anew, opened anew, and where another wrote meanwhile, theirs stands and the open deck is kept beside it | The same case | Built. Never tried with a share |

## The two that worry me

1. **Offline Files.** Windows may keep a copy of the folder on each computer and work on that. The lock is then that computer's own, both computers open, and Windows later asks which *whole library* to
   keep. Kotlin has the same hole. I know no way to see it from safe Rust, so it has to be said and not hidden.
2. **Waiting.** Each saved file asks for its real path several times and is waited for, and each deck saved is waited for more than once (`synchronous = EXTRA`). Every one is a journey to the server: with
   30 ms a journey, a save may take a second. Whatever of it is on the window's thread would be felt. This wants a figure before a word is promised.

## What is said

- Open there, once, in Settings beside the folder: *Your decks are on a network drive. Use Neue on one computer at a time, and keep a backup on this one.*
- No lock: *Neue could not hold its folder on the network drive for itself, so it did not open. Nothing was changed. Close Neue on your other computers, or ask whoever looks after the drive whether it
  allows files to be locked.*
- Held by another computer: today's words send the person to the taskbar of this one. Instead: *Neue is open on another computer with the same folder. Close it there first.* `neue.open` does not say which
  computer it is on, so this wants a second file beside it, for Kotlin reads that one too.
- The drive goes away and comes back: as now.
- Until any of this is built, the refusal alone could say more: *Neue cannot keep its data on a network drive yet. The version before this one can.*

## The work, in this order

1. **A trial, before a line of the app.** A Windows runner can share a folder with itself (`New-SmbShare`, `\\localhost\...`, `net use Z:`). Try the lock from two processes, the rename over a file that
   is open, a thousand small writes with their time, and the share taken away in the middle of a write. This wants a workflow, so it is yours to start. It shows no slow line, no other server and no
   Offline Files.
2. `Lexical` learns `\\server\share` as a drive, for the app itself and not for the preview, with the wall's tests for both. `localhost\C$` stays shut for the preview.
3. What is started *in* a folder there: `cmd.exe` cannot stand on a `\\` path, so Python, Claude Code and the like want their working folder on this computer.
4. The words above, and the second file.

Most of it is the wall's tests. If the trial shows a lock that lies or a rename in two steps, my view turns: then refuse with the last words above, and offer to put the
folder on this computer.

**Sources:** [SQLite over a network](https://sqlite.org/useovernet.html), [SQLite's WAL](https://www.sqlite.org/wal.html), [Offline Files, as Microsoft tells it](https://techcommunity.microsoft.com/blog/FileCAB/demystify-offline-files/425572),
read as a search gave them and not whole. That a lock goes with its connection, and that `cmd.exe` refuses a `\\` folder, is what I know and not what I looked up.
