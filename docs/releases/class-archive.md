# Release notes fragment — the class archive (`claude/perf`): **not in any release**

*Nothing here goes into release notes. Rejected for checkpoint 3 on its proof's numbers (the orchestrator, 2026-12-08);
`docs/PERFORMANCE.md` §2.5b.*

The class archive (Windows: the JVM writes a file of the app's classes beside it as the first run of a version ends, and
maps it at every start after) is built and proven to work (`class-archive.yml`, run 48017205923), and **stays out**: it is
off unless a build is asked for it (`-Pneue.classArchive=true`), and no release build asks. On the proof's runner:

| start | first frame | private |
|---|---|---|
| as releases are (no archive) | 6.3–7.0 s | 757–771 MB |
| the archive loaded | 3.0–4.9 s | 888–905 MB |
| the start that writes it (the first of every version) | 23.2–23.8 s | 780–915 MB |

About 2.5 s saved on an ordinary start, against about 16.5 s on the first start after every update and about 140 MB more on
every run. It comes back only if a variant measures with no memory cost and no slow start.

A release built from this branch changes nothing for anyone: no launcher option, no file beside the app, no preference,
schema or deck-file change.
