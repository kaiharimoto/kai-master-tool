# A night with Neue open

After five hours the Rust app held 174 MB of memory on Windows, 162 on a phone's emulator, and with a year's library 229 on Linux and 147 on
<<<<<<< HEAD
Windows. On a Mac it was 175, by the system's own count. It drew nothing while nobody was there.
=======
Windows. It drew nothing while nobody was there. The Mac has had half an hour, which shows that the run works and not that nothing leaks.
>>>>>>> 0357a9490

| What was run | How long | What it held: first, most, last | Drawn while nobody was there | What it cannot say |
| --- | --- | --- | --- | --- |
| Windows (Server 2022), one deck | 5 hours, 25 December 2026. Passed | 158, 174, 174 MB | Nothing, in 132 minutes | What a large library does, or a real computer |
| Linux, one deck | 2 hours, 24 December 2026. The memory passed, the run did not \* | 168, 192, 192 MB | Nothing, in 30 minutes | Whether the 192 is where it stops |
| Linux, a year's library | 5 hours, 26 December 2026. Passed | 193, 246, 229 MB | Nothing, in 131 minutes | Whether the 28 MB its crews left grow with more of them |
| Windows (Server 2022), a year's library | 5 hours, 26 December 2026. Passed | 186, 186, 147 MB | Nothing, in 130 minutes | What a real computer does |
| Android 14, an emulator, one deck | A day of 35 minutes, twenty rounds, 25 December 2026. Passed | 169 MB at rest once warm, 170 after the day | Nothing, in the two minutes looked at | What hours do |
| Android 14, an emulator, one deck | 5 hours, 26 December 2026. Held; one line was red for the emulator's own Bluetooth \*\* | 127, 229, 162 MB | Nothing, in the 183 minutes looked at, 53 of them with the screen off | A real phone's battery and pictures |
<<<<<<< HEAD
| Mac (macOS 15), one deck | 5 hours, 26 December 2026. One bound was passed by a little \*\*\* | 100, 201, 175 MB by the system's count | Nothing, in 125 minutes | Whether its one step of 18 MB comes again on another night |

The numbers of one system are not to be held against another's. Windows and Linux say what is the app's alone, Android its share of what it
uses with others too, and the Mac its own count, which leaves out what the app let go of: at the end that was 175 MB,
where the app and `ps` said 374.
=======
| Mac (macOS 15), one deck | Half an hour, 26 December 2026. Passed | 104, 158, 156 MB by the system's count | Nothing, in 4 minutes | How fast it rises: too short for a line |

The numbers of one system are not to be held against another's. Windows and Linux say what is the app's alone, Android its share of what it
uses with others too, and the Mac its own count, which leaves out what the app let go of: at the end that was 156 MB, where the app and `ps` said 247 and 245.
>>>>>>> 0357a9490

\* Four of the crew's 46 tasks were cut off by a key the run itself pressed. That is mended in the run: the five hours on Linux since had all of theirs.

\*\* Android's own Bluetooth crashed three times in the last minutes; a night is held to the app's own crashes since. The 229 MB are at
Chessy's one takeover of the page, after Ai's fifth answer. Two half hours went before it, and what was red in the first was the run's own.
<<<<<<< HEAD

\*\*\* 12.7 MB an hour while it was used before the crews, where 12 is the most. It is one step: 149 MB for the first half hour, 167 fifteen
minutes later, and from there 170 at two hours and 175 at five. After the crews it rose 3.6 MB an hour, over the second half 2.2 MB in all, the
crews left 2 MB, and in the last hour it did not move. The run is
[51910700994](https://github.com/kaiharimoto/kai-master-tool/actions/runs/51910700994), of the code at `ceea8c5d9`.
=======
>>>>>>> 0357a9490

## What a night is

The app as it ships, on made-up data and with no network but its own computer's. Its pages are used for five minutes of every quarter of
an hour. On a computer it has 14,000 cards with their pictures and one deck, crews work against a made-up model in the third hour, and in
the last the app stands behind another window. A year's library is that with 200 decks, 40 guides with their books and 300 replays. On a
phone it has 60 cards and one deck, a made-up model answers Ai's questions, and the screen is off for the last hour.
[PERFORMANCE.md](../PERFORMANCE.md) §4 says what fails it.

## The Windows night

| | Measured | At most |
| --- | --- | --- |
| Rise while it was used, before the crews | 3.0 MB an hour | 12 |
| Rise while it was used, after them | 1.6 MB an hour | 12 |
| What nine crews left behind (106 tasks) | 8 MB | 36 |
| Rise over the second half of the night | 3.2 MB | 30 |
| Rise in the last hour, behind another window | 0 MB | 10 |

It ended by being closed, and no minute is missing from its log. The run is
[51769619448](https://github.com/kaiharimoto/kai-master-tool/actions/runs/51769619448), of the code at `64793eba6` (25 December, 10:03 UTC).
What was changed since has not had a night.

## The other nights of five hours

| | Linux, a year's library | Windows, a year's library | Android | At most |
| --- | --- | --- | --- | --- |
| Rise while it was used, before the crews | 6.2 MB an hour | -1.0 | 0.6, all night | 12 |
| Rise while it was used, after them | 1.6 MB an hour | 0.4 | | 12 |
| What nine crews left behind (106 tasks) | 28 MB | 11 MB | No crews | 36 |
| Rise over the second half of the night | 4.2 MB | 1.7 MB | -1.7 MB | 30; Android 15 |
| Rise in the last hour, left alone | 0 MB | 0 MB | -0.9 MB | 10 |

The runs are [51906244023](https://github.com/kaiharimoto/kai-master-tool/actions/runs/51906244023),
[51906242309](https://github.com/kaiharimoto/kai-master-tool/actions/runs/51906242309) and
[51906240529](https://github.com/kaiharimoto/kai-master-tool/actions/runs/51906240529), of the code at `b6530722a`.

## What it does not say

- GitHub's machine has no graphics card. The Rust app draws by the processor on every desk, so it is drawn there as on yours, but on another
  processor.
- One deck, no guides and no replays is a small library: two of the nights had a year's. [SLOW.md](SLOW.md) has the times with a large one.
- Five hours are not eight. At the rate it rose while it was used, three more would add some 5 to 10 MB.

## To run one

At GitHub: *A night of the Rust app* (`rust-soak.yml`: the system, 30 to 300 minutes, one deck or a large library), and *Rust preview, a long
day on a phone* (`rust-android-day.yml`, `night`). Run half an hour first; it says whether the run works there. Its summary has the numbers
of this page, and the log of every minute is in what it leaves behind. How they are judged is in `tools/soak/night.py` and
`rust/crates/neue-android/night.py`, with the bounds and the reason for each.
