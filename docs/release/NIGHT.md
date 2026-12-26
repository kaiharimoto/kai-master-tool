# A night with Neue open

The Rust app held 174 MB of memory after five hours on Windows, and drew nothing while nobody was there. Linux has had two hours, and the
Mac, Android and a real computer of anybody's none.

| System | How long | What it held: first minute, most, last | Drawn while nobody was there |
| --- | --- | --- | --- |
| Windows (Server 2022) | 5 hours, 25 December 2026. Passed | 158, 174, 174 MB | Nothing, in 132 minutes |
| Linux | 2 hours, 24 December 2026. The memory passed, the run did not \* | 168, 192, 192 MB | Nothing, in 30 minutes |
| Mac | Not run. The soak has no Mac in it | | |
| Android | Not run | | |

\* Four of the crew's 46 tasks were cut off by a key the run itself pressed. That is mended in the run, and Linux has not been asked again.

## What a night is

The app as it ships, on made-up data: 14,000 cards with their pictures, one deck and no network. Its pages are used for five minutes of
every quarter of an hour. In the third hour crews work against a made-up model, and in the last hour the app stands behind another window.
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
- The library is small: one deck, no guides and no replays. [SLOW.md](SLOW.md) has the times with a large one.
- Five hours are not eight. At the rate it rose while it was used, three more would add some 5 to 10 MB.
