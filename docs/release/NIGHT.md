# A night with Neue open

The Rust app held 174 MB of memory after five hours on Windows, and drew nothing while nobody was there. Linux has had two hours. Android,
the Mac and a large library have had half an hour each, which shows that the run works and not that nothing leaks.

| What was run | How long | What it held: first, most, last | Drawn while nobody was there | What it cannot say |
| --- | --- | --- | --- | --- |
| Windows (Server 2022), one deck | 5 hours, 25 December 2026. Passed | 158, 174, 174 MB | Nothing, in 132 minutes | What a large library does, or a real computer |
| Linux, one deck | 2 hours, 24 December 2026. The memory passed, the run did not \* | 168, 192, 192 MB | Nothing, in 30 minutes | Whether the 192 is where it stops |
| Linux, a year's library | Half an hour, 26 December 2026. Passed | 199, 199, 152 MB | Nothing, in 3 minutes | How fast it rises: too short for a line. It has no bounds of its own yet |
| Android 14, an emulator, one deck | A day of 35 minutes, twenty rounds, 25 December 2026. Passed | 169 MB at rest once warm, 170 after the day | Nothing, in the two minutes looked at | What hours do |
| Android 14, an emulator, one deck | Half an hour, twice, 26 December 2026. Two bounds red at first \*\*; all of it held the second time | 143, 176, 170 MB the second time | Nothing, in 7 minutes | The same |
| Mac (macOS 15), one deck | Half an hour, 26 December 2026. Passed | 104, 158, 156 MB by the system's count | Nothing, in 4 minutes | How fast it rises: too short for a line |

The numbers of one system are not to be held against another's. Windows and Linux say what is the app's alone, Android its share of what it
uses with others too, and the Mac its own count, which leaves out what the app let go of: at the end that was 156 MB, where the app and `ps` said 247 and 245.

\* Four of the crew's 46 tasks were cut off by a key the run itself pressed. That is mended in the run, and Linux has not been asked again.

\*\* Both were the run's own, and the run is mended. Asking Android what the app holds wakes the app. And Chessy takes the page over once,
after Ai's fifth answer: at that moment the first held 233 MB.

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

## What it does not say

- GitHub's machine has no graphics card. The Rust app draws by the processor on every desk, so it is drawn there as on yours, but on another
  processor.
- The library is small in all but the one half hour: one deck, no guides and no replays. [SLOW.md](SLOW.md) has the times with a large one.
- Five hours are not eight. At the rate it rose while it was used, three more would add some 5 to 10 MB.

## To run one

At GitHub: *A night of the Rust app* (`rust-soak.yml`: the system, 30 to 300 minutes, one deck or a large library), and *Rust preview, a long
day on a phone* (`rust-android-day.yml`, `night`). Run half an hour first; it says whether the run works there. Its summary has the numbers
of this page, and the log of every minute is in what it leaves behind. How they are judged is in `tools/soak/night.py` and
`rust/crates/neue-android/night.py`, with the bounds and the reason for each.
