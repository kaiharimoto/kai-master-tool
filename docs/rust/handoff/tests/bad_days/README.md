# The services' bad days

A made-up Google Drive app folder and WebDAV server on 127.0.0.1 (`server.py`) that go wrong as `plan.txt` says, at each request of a
sync, once and from then on. Two devices with edits, new decks and deletions sync four times through it, then the service is well again
and they sync three times more. Each line of the outcome says what each sync asked and said, and how the two ended: `well`, or what was
lost (`LOST`), came back though it was deleted (`BACK`), or was kept twice (`copies`). Both apps go through their own clients.

    python3 -I server.py 47811 &
    cp bad_days.rs ../../../../../rust/crates/neue-net/tests/          # Rust: never committed there
    BAD_DAYS=http://127.0.0.1:47811 PLAN=$PWD/plan.txt OUT=/tmp/rust.txt cargo test -p neue-net --test bad_days
    cp BadDaysTest.kt ../../../../../app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/sync/
    BAD_DAYS=… PLAN=… OUT=/tmp/kotlin.txt ./gradlew -Pmastertool.android=true :neue:jvmTest --tests '*.BadDaysTest'

Two and a half minutes in Rust, about as long in Kotlin once it is built. A server each, if both run at once. `tried.diff` is what was
tried in Rust for B1161, B1162, B1164 and B1165: with it only B1163's two and a file that is listed and cannot be had are left.

The device's side is a small one in memory (`SyncLocal`), so what the app does around a sync was read, not played: when it asks again
(10 s after a failure, doubling to 3 minutes; a save asks at once), and the token it keeps.
