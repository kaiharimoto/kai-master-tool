# Android

Paths are under `rust/crates/`. Building it: `neue-android/README.md`.

**What it does.** The same app on a tablet and a phone: the pages and the host are the desk's, in an activity, drawn on OpenGL ES. Java does
only what Android gives to nobody else: the pickers, the camera, the share sheet, the Keystore, services.

## The files that matter

| File | What |
| --- | --- |
| `neue-android/src/shell.rs` | The activity's events run into the host |
| `neue-android/src/keys.rs`, `typing.rs` | A plugged-in keyboard's keys; the soft one's words, told apart by the number of the telling they were made from |
| `neue-android/src/stops.rs` | Android kept waiting, as the app goes out of sight, until all is kept |
| `neue-android/src/platform.rs` | Every call between Rust and Java, in one file, with the only `unsafe` code beside the browser page's |
| `neue-android/src/asks.rs` | What the app asks of Java, by number, and what comes back |
| `neue-android/apk/src/main/java/rs/neue/preview/` | The Java. `NeueActivity.ask` answers a number |
| `neue-pages/src/menus.rs` (`Ask`) | What a page asks of whatever holds it: a file, a copy, a share. The desk answers the same list |
| `neue-pages/src/fingers.rs`, `phone.rs`, `dock.rs` | A finger; a phone's builder |
| `neue-android/walk.sh` | The walk on an emulator, a picture at each step |

## Add something only the system can do

1. A line in `Ask`, asked for by the page as `app.asked.push(Ask::…)`.
2. The desk's answer in `neue-host/src/system.rs`, or words that say why a desk has none.
3. Android's: a number in `asks.rs`, the same number in `NeueActivity.ask`, and what comes back through `Rust.java`.
   `neue-android --test wiring` holds the numbers to each other.
4. A step in `walk.sh`. No test on a desk runs the Java.

## Make a page right for a finger

Ask `app.builder.form`: `touch()`, `phone()`. A phone lying down is still a phone. Whatever a pointer learns by standing still, a finger needs
another way to: a tap that reads, a press that is held, a menu. Rows that may not fit 360 dp wrap. Back puts away one thing at a time: a
dialog does so by itself; what is a page's own it says in `unwinds` and puts away in `unwind` (`shell/page.rs`).

## What breaks when done wrong

- **The app gone at any moment.** Android ends it without a word once it is out of sight. What must not be lost is written as it changes, or as
  the activity stops.
- **A letter lost, or twice.** What a field holds is told to the input method by `NeueActivity.tells` and comes back by `Rust.wrote`, each with its
  number, and never by the library's own way, which gives none. A keyboard's own keys go past the input method where a letter is a key
  (`goesStraight`). `typing/tests.rs` plays both sides: put a new case there first.
- **Android's thread waited for** in what is done as the activity stops: it is waiting for that itself, and both stand still for five seconds.
- **Work out of sight** without the service and its notification (`neue-android/src/work.rs`): it is soon frozen.
- **The launcher's name changed**: `com.kaiharimoto.mastertool.MainActivity` is what an icon on a home screen points at.
- **The two builds mixed up.** `-PneueTakesOver=<version>` makes the APK that replaces the app, with its id and its key. Without it the build is
  the preview, which stands beside it.

**With no phone at hand**: Settings › Diagnostics & performance › Phone preview draws the phone's layout in a second window, on the same deck and
settings (`docs/PHONE.md`). It has no Java, no permissions and no soft keyboard.

Its tests: `neue-android/tests/`; `neue-pages --test fingers --test phone --test large_letters`; the walk, by `rust-android.yml`.
**Green tests on a desk say nothing of the Java, the permissions or the libraries.**
