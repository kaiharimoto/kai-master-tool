# Release notes fragment — the class archive (`claude/perf`, checkpoint 3)

*Windows desktop only. No APK. `docs/PERFORMANCE.md` §2.5b. Its proof on Windows: `class-archive.yml`.*

## Neue opens faster on Windows

- **The second start of each version opens in about half the time.** The first time a new version closes, Windows Neue
  writes a file of its own classes, about 90 MB, beside the app in its install folder (`neue-<version>.jsa`). Every start
  after that maps it instead of loading and checking each class again. Measured on Linux: the first frame in 1.7–2.1 s
  instead of 3.7–4.9 s. The memory used afterwards is the same.
- **That first close takes a few seconds longer**, once per version, while the file is written: 2–4 seconds measured. An
  update or a restart waits for it, as it waits for any close.
- **It looks after itself.** At each start Neue deletes the files of versions it replaced, and its own if it was damaged
  (by a power cut while it was written, say); the next close writes it again. The log says what it found:
  "class archive: loaded", "absent, written as this run ends", or "not loaded, deleted".
- **To turn it off** without a new build, put an empty file named `class-archive-off` in Neue's data folder. From the next
  start Neue runs as it did before this version; delete the file to turn it back on.
- Uninstalling leaves the last version's file in the install folder (`%LOCALAPPDATA%\NeueMasterTool\app`); it is safe to
  delete, and a reinstall replaces it.

Stored data: no preference, schema or deck file changes. The app's data folder gains `updates/class-archive.json` only if
the install folder cannot be written; it stays on this computer.
