# A window walked by hand, a press at a time

`window-walk.py` walks a road that is written down. This opens the same screen, window manager and reader, and then waits: each
`do.sh` says some lines of Python to it and prints the answer, so that one can look, press, and look again.

```bash
export WK=<a folder> NEUE=<the program>            # cargo build -p neue-app --features switched, with NEUE_VERSION
./open.sh <an empty folder> 1920x1080
echo 'w.start(); said()' | ./do.sh                 # what stands on the screen, by its role, place and name
echo 'w.press("Settings"); w.picture("settings")' | ./do.sh
echo 'w.close()' | ./do.sh; echo 'raise SystemExit' | ./do.sh
```

- A switched build's folder is `<the empty folder>/home/share/neue-master-tool`. `asold.py <seeded> <that folder> <a cloud folder>` lays a folder of
  the example `seeded` there as 1.3.9 leaves it: with a web, a sync folder, and a connection to a model on this computer.
- The window has no network. `tools/rewrite/made-up-model.py` answers as Ai where it is started in the same room: give `NEUE` a script
  that starts it in the background, and then the program.
- The old app's turn in between is its version written by hand into `backups/last-version.txt`.
