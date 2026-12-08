# Proposals waiting for a decision (docs/PERFORMANCE.md §2.2, docs/perf/HANDOFF.md §7)

Measured and written, not in the app until the coordinator (and kai, where it changes what kai sees) says yes. Each applies
with `git apply tools/perf/proposals/<name>.patch` from the repository's root.

- `zen.patch`: zen's float holds still where it last drew when the window loses focus or Ambient is away (minimised,
  locked, ten minutes without input), and floats on from there at the next input (`ZenClockwork`, `Ambient.isAway`).
  Studio proof (`--perf=zen`): away, 0 frames in 3 s; the float's clock 4.8 s when away began, 4.8 s after 30 frames away,
  5.3 s after 30 frames back.
- `ambient-loops.patch`: Chessy's room (aura, clock), the gift drawer and World's waiting ring wait on
  `Ambient.awaitAwake()`, and take up where they stopped.
- `AmbientLoopLawTest.kt`: the law, for `app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/`. Every loop in shipped code
  whose body sleeps (`delay`) or waits for a frame waits on Ambient or says `// not ambient: <why>` on its line or the one
  above. Adopting it means marking the ~70 loops that are work or content, in the same commit.
