#!/usr/bin/env bash
# Takes the Kotlin app out of the tree, once: what the Rust app still used of `app/` moves beside the crates, its paths are put
# right, and what held one app to the other goes. Nothing is lost: the tag of the last Kotlin release has it all.
#
#   tools/rewrite/after-the-switch.sh             says what it would need, and changes nothing
#   tools/rewrite/after-the-switch.sh --do-it     changes the working tree, and commits nothing
#
# When: the way back to the Kotlin app is closed (docs/rust/R8.md), which only kai says. Why each thing goes or stays:
# docs/rust/start/switch.md. It stops at the first thing that is not as it was when this was written, with the tree as it
# is then: `git reset --hard && git clean -fd fixtures rust docs tools .github` puts everything back. Run it on a branch of its own, and after it:
#
#   cd rust && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings
#   ../tools/release/every-test.py && cargo xtask parity && cargo xtask notices --check && cargo xtask deps
#   gradle -p crates/neue-android/apk lint          (needs an SDK, whose licence is kai's)
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"

if [ "${1:-}" != "--do-it" ]; then
    sed -n '2,17p' "$0"
    exit 2
fi
[ -z "$(git status --porcelain)" ] || { echo "after-the-switch: the tree has changes of its own. Commit them first; if they are a run's that stopped: git reset --hard && git clean -fd fixtures rust docs tools .github" >&2; exit 1; }
[ -d app ] || { echo "after-the-switch: there is no app/ here: it has been run" >&2; exit 1; }
case "$(git branch --show-current)" in
    main) echo "after-the-switch: not on main: on a branch, to be checked" >&2; exit 1 ;;
esac

python3 - after-the-switch <<'P'
import re, subprocess, sys
from pathlib import Path

sys.path.insert(0, "tools/rewrite")
from tree import *

if not Path("fixtures/SWITCHED").is_file():
    stop("fixtures/SWITCHED is not there: tools/rewrite/switched.sh comes first")
if "true-words" not in Path("fixtures/SWITCHED").read_text() or "as_the_studio" in Path("rust/crates/neue-pages/src/places.rs").read_text():
    stop("the pages' tests still say Kotlin's names of places: tools/rewrite/true-words.sh comes first")

# ---- what the Rust app carries ------------------------------------------------------------------------------------------

TABLE, NEUE = "app/table/src/commonMain/composeResources", "app/neue/src/commonMain/composeResources"
APK = "rust/crates/neue-android/apk"
for font in sorted(Path(TABLE, "font").iterdir()) + sorted(Path(NEUE, "font").iterdir()):
    move(str(font), f"rust/assets/fonts/{font.name}")
MOVED = [
    (f"{TABLE}/drawable/card_back.png", "rust/assets/card_back.png"),
    (f"{NEUE}/files/chessy", "rust/assets/chessy"),
    (f"{NEUE}/files/guide", "rust/assets/guide"),
    (f"{NEUE}/files/site", "rust/assets/site"),
    ("app/neue/icons", "rust/assets/icons"),
    ("app/neue/src/jvmMain/resources/operator", "rust/assets/operator"),
    ("app/androidApp/src/main/res", f"{APK}/src/takesOver/res"),
    ("app/androidApp/keystore", f"{APK}/keystore"),
]
for old, new in MOVED:
    move(old, new)
PATHS = MOVED + [(f"{TABLE}/font", "rust/assets/fonts"), (f"{NEUE}/font", "rust/assets/fonts"),
                 ("app/gradle.properties", f"{APK}/signing.properties")]

# The key's four words, out of a file of Gradle's settings: whoever builds an update needs them, as before.
words = [line for line in Path("app/gradle.properties").read_text().splitlines() if re.match(r"mastertool\.(store|key)", line)]
if len(words) != 4:
    stop("app/gradle.properties does not have the key's four lines")
Path(APK, "signing.properties").write_text(
    "# What every build that updates the installed app is signed with (keystore/README.md).\n" + "\n".join(words) + "\n")
git("add", f"{APK}/signing.properties")

# ---- what held one app to the other ---------------------------------------------------------------------------------------

# The three little apps the World's pictures have, as files.
studio = Path("app/studio/src/jvmMain/kotlin/com/kaiharimoto/mastertool/studio/WorldAppsStudio.kt").read_text()
FOES = {"Snake-Eye": "Foe One", "Tenpai": "Foe Two", "Yubel": "Foe Three"}
for name, file in [("HAND_ODDS", "hand-odds"), ("COMBO_LINES", "combo-lines"), ("MATCHUP_TRACKER", "matchups")]:
    code = studio.split(f'val {name} = """\n')[1].split('"""')[0]
    for real, made_up in FOES.items():
        code = code.replace(real, made_up)
    to = Path(f"fixtures/ui/world/apps/{file}.js")
    to.parent.mkdir(exist_ok=True)
    to.write_text(code)
    git("add", str(to))
worlds = f"{crates}/neue-pages/tests/common/worlds.rs"
edit(worlds,
     ('        let source = std::fs::read_to_string(file(STUDIO)).expect("the studio\'s apps");\n', ""),
     ('kotlin_text(&source, "MATCHUP_TRACKER")', 'studio_app("matchups")'),
     ('        let own = |name: &str| kotlin_text(&source, name);\n', ""),
     ('own("HAND_ODDS")', 'studio_app("hand-odds")'), ('own("COMBO_LINES")', 'studio_app("combo-lines")'),
     ("[" + ", ".join(f'"{foe}"' for foe in FOES) + "]", "[" + ", ".join(f'"{foe}"' for foe in FOES.values()) + "]"))
cut(worlds, "/// Where the studio's own apps are written.", "/// `seedLibrary`'s", '''/// One of the apps the pictures have.
fn studio_app(name: &str) -> String {
    let file = super::folder().join(format!("../world/apps/{name}.js"));
    std::fs::read_to_string(file).expect("the studio's apps")
}

''')

# Tests that read Kotlin's own words: what each held for good is written out, the rest goes.
cut(f"{crates}/neue-core/tests/lint.rs", "\n/// The last Kotlin app knows no rules,")
cut(f"{crates}/neue-core/tests/edition.rs", "/// What Kotlin's sources name the entries", new="""/// The names a desk starts the app by. An installed app is found, replaced and switched off by them: they never change.
#[test]
fn the_app_starts_by_the_names_it_always_had() {
    let app = edition::NEUE.starts;
    let names = [app.task, app.agent, app.run, app.login, app.autostart];
    let kept = [
        "Neue Master Tool keep running",
        "info.kaiharimoto.neue.keeprunning",
        "NeueMasterTool",
        "com.kaiharimoto.neue.login",
        "neue-master-tool.desktop",
    ];
    assert_eq!(names, kept);
    let preview = edition::PREVIEW.starts;
    for name in [preview.task, preview.agent, preview.run, preview.login, preview.autostart] {
        assert!(!kept.contains(&name), "{name} is the app's");
    }
}
""")
wiring = f"{crates}/neue-android/tests/wiring.rs"
edit(wiring,
     ('    let kotlin = plain(include_str!("../../../../app/androidApp/src/main/AndroidManifest.xml"));\n    let ours = plain(include_str!("../apk/src/main/', '    let ours = plain(include_str!("../apk/src/main/'),
     ("    assert_eq!(lent(&ours), lent(&kotlin));\n", ""),
     ("/// again, for whatever Kotlin's is not made again for: a new one", "/// again: a new one"),
     ("fn the_activity_is_made_again_for_nothing_kotlin_s_is_not()", "fn the_activity_is_made_again_for_none_of_these()"),
     ('    let kotlin = own(include_str!("../../../../app/androidApp/src/main/AndroidManifest.xml"), ".MainActivity");\n', """    let never = [
        "orientation", "screenSize", "screenLayout", "smallestScreenSize", "keyboard", "keyboardHidden", "navigation", "density",
        "uiMode", "fontScale", "fontWeightAdjustment", "locale", "layoutDirection", "colorMode", "touchscreen", "mcc", "mnc",
    ];
"""),
     ('    assert!(kotlin.len() > 10, "{kotlin:?}");\n    assert_eq!(ours, kotlin);\n', "    assert_eq!(ours, never);\n"))
# Kotlin's walk of its APK goes with it, and the test that every walk refuses a person's phone asks the others.
edit(f"{crates}/neue-android/tests/walks.rs",
     ('    let (walk, kotlins) = (at("rust/crates/neue-android/walk.sh"), at("tools/android/walk.sh"));\n', '    let walk = at("rust/crates/neue-android/walk.sh");\n'),
     ('        ("kotlins", vec!["bash", &kotlins]),\n', ""), ("[(&str, Vec<&str>); 19]", "[(&str, Vec<&str>); 17]"),
     # Day 6 of the week is over, and is walked no more. Its tools stay beside switch-folder.py, which presses and reads by them.
     ('    let (six, made_up) = (at("tools/rewrite/day_six.py"), at("tools/android"));\n', ""),
     ('        ("six", vec!["python3", "-B", &six, "out", "--kotlin", "a.apk", "--rust", "b.apk", "--home", &made_up]),\n', ""),
     ('        ("tools/rewrite/day_six.py", "phone.front()\\n        phone.wait(25)"),\n', ""))
# A course's video, whose numbers stand below by themselves: what they were read off goes.
cut(f"{crates}/neue-app/src/study.rs", "        let kotlin = concat!(", "        assert_eq!((level(&[]), level(&[0.5; 7])", "")
edit(f"{crates}/neue-app/src/study.rs", ("    fn its_numbers_are_kotlins() {", "    fn its_numbers_are_what_they_were() {"))
# It presses and reads by day_six.py, which stands beside it then.
edit("tools/release/update-on-android.py", ('sys.path.insert(0, f"{ROOT}/tools/rewrite")\n', ""))
# The folder that goes there and back is the one the Kotlin app last wrote, and what it is made and walked with has moved.
edit("tools/release/there-and-back.py",
     ("    tools/rewrite/stores.sh --home <made>                                        a folder with one of every store, as Kotlin writes it\n",
      "    tar -xzf fixtures/whole/home.tar.gz -C <made>                                a folder with one of every store, as Kotlin last wrote it\n"),
     ('REWRITE = Path(__file__).resolve().parents[1] / "rewrite"\nsys.path.insert(0, str(REWRITE))\n',
      'TOOLS = Path(__file__).resolve().parents[1]\nsys.path.insert(0, str(TOOLS / "walk"))\n'),
     ('str(REWRITE / "year.py")', 'str(TOOLS / "soak/year.py")'))
# What is said of a deck that could not be read was Kotlin's sentence: it stays one.
edit(wiring,
     ('    let kotlin = include_str!("../../../../app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/platform/HandedFile.kt");\n    let words =\n', "    let words =\n"),
     ('    assert!(kotlin.contains(&format!("const val UNREAD = \\"{words}\\"")), "{words}");\n',
      '    assert!(words.len() > 20 && words.ends_with(\'.\'), "a sentence: {words}");\n'))
# How a take's video is played stays as it is: the words, and the one folder that is lent.
edit(wiring,
     ('    let kotlin = include_str!("../../../../app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/NeueState.kt");\n    assert!(\n        asks.contains("Nothing on this device opens {name}")\n            && kotlin.contains("Nothing on this device opens ${file.name}")\n    );\n',
      '    assert!(asks.contains("Nothing on this device opens {name}"));\n'),
     ('    let kotlin = lent(include_str!("../../../../app/androidApp/src/main/res/xml/file_paths.xml"));\n    assert_eq!(kotlin, ["present/"]);\n', ""))
# A take's words were held to Kotlin's own beside the test's: they stay as the test has them.
edit(wiring,
     ('    // Kotlin\'s own sentences, and nowhere the name of an error\'s class.\n    let kotlin = include_str!(\n        "../../../../app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/present/record/TakePaths.kt"\n    );\n',
      "    // Sentences, and nowhere the name of an error's class.\n"),
     ('assert!(java.contains(said) && kotlin.contains(said), "{said}");', 'assert!(java.contains(said), "{said}");'),
     ('assert!(takes.contains("\\"it gave no reason\\"") && kotlin.contains("\\"it gave no reason\\""));', 'assert!(takes.contains("\\"it gave no reason\\""));'))
# A deck's file is offered to the app by the lines Kotlin's manifest had, written out while it is there.
def plain(text):
    return " ".join(re.sub(r"<!--.*?-->", "", text, flags=re.S).split())

def rust(text):
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'

manifest = Path("app/androidApp/src/main/AndroidManifest.xml").read_text()
lines = [line.strip() for line in manifest.splitlines() if line.strip().startswith("<data android:") and "signed-in" not in line]
edit(wiring,
     ('    let kotlin = include_str!("../../../../app/androidApp/src/main/AndroidManifest.xml");\n    let ours = include_str!("../apk/src/main/AndroidManifest.xml");\n    for (whose, manifest) in [("Kotlin\'s", kotlin), ("ours", ours)] {\n',
      '    let ours = include_str!("../apk/src/main/AndroidManifest.xml");\n    {\n        let (whose, manifest) = ("ours", ours);\n'),
     ("    assert_eq!(data(ours), data(kotlin));\n", "    let always = [" + ", ".join(rust(line) for line in lines) + "];\n    assert_eq!(data(ours), always);\n"))
if "fn the_app_in_the_old_one_s_place_opens_by_its_door_all_that_did" in Path(wiring).read_text():
    door = plain(manifest).split('android:name=".MainActivity"')[1].split("</activity>")[0]
    door = door[door.index("<intent-filter>"):].rstrip()
    Path(f"{crates}/neue-android/tests/door.txt").write_text(door + "\n")
    word = re.search(r"const val OPEN_COMPANION = (.*)", Path("app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/companion/CompanionPlatform.kt").read_text())[1]
    named = sorted(re.findall(r'const val CHANNEL_\w* = "([^"]*)"', Path("app/androidApp/src/main/kotlin/com/kaiharimoto/mastertool/AiWorkService.kt").read_text()))
    if len(named) != 3:
        stop(f"the notices' channels were three: {named}")
    text = Path(wiring).read_text()
    at = text.index("fn the_app_in_the_old_one_s_place_opens_by_its_door_all_that_did")
    head, tail = text[:at], text[at:]
    for old, new in (
        ('    let kotlin = plain(include_str!("../../../../app/androidApp/src/main/AndroidManifest.xml"));\n', ""),
        ('    let old = opens(&kotlin, ".MainActivity", "</activity>");\n', '    let old = neue_core::kotlin::trim(include_str!("door.txt"));\n'),
        ('    let word =\n        include_str!("../../../../app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/companion/CompanionPlatform.kt");\n', ""),
        ('    let word = word.split("const val OPEN_COMPANION = ").nth(1).and_then(|rest| rest.lines().next()).expect("its word");\n', f"    let word = {rust(word)};\n"),
        ('    let kotlin = include_str!("../../../../app/androidApp/src/main/kotlin/com/kaiharimoto/mastertool/AiWorkService.kt");\n', ""),
        ('channels(kotlin, "const val CHANNEL_")', "[" + ", ".join(map(rust, named)) + "]")):
        if tail.count(old) != 1:
            stop(f"{wiring} has {tail.count(old)} of: {old[:90]}")
        tail = tail.replace(old, new)
    Path(wiring).write_text(head + tail)
lounge = f"{crates}/neue-app/src/lounge.rs"
cut(lounge, '        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/table");\n', "        let same = served(KOTLINS_BACK)",
    '''        let theirs = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/card_back.png")).expect("the picture");
''')
# `cargo xtask older` goes on asking the Kotlin releases, since a device may stay on one: what it puts into their tests is kept beside it.
runner = f"{crates}/xtask/kotlin/OlderReadsTest.kt"
move("app/core/src/jvmTest/kotlin/com/kaiharimoto/mastertool/core/compat/OlderReadsTest.kt", runner)
older = f"{crates}/xtask/src/older.rs"
edit(older, ("&repository().join(&at))?;", f'&repository().join("{runner}"))?;'))
packaging = f"{crates}/xtask/src/packaging.rs"
cut(packaging, "    #[test]\n    fn the_preview_s_identities_are_its_own() {", "    /// The app that takes the Kotlin one's place", "")
edit(packaging,
     ('    fn the_app_s_identities_are_the_kotlin_app_s() {\n        let kotlin = read("app/neue/build.gradle.kts");\n', "    fn the_app_s_identities_never_change() {\n"),
     ('        let upgrade = between(&kotlin, "upgradeUuid = \\"", "\\"");\n        assert_eq!(upgrade, "4E7A1C52-9B3D-4F0E-8A6B-2D51C0E3F7A9", "permanent");\n', '        let upgrade = "4E7A1C52-9B3D-4F0E-8A6B-2D51C0E3F7A9";\n'),
     ('between(&kotlin, "packageName = \\"", "\\"");\n        assert_eq!(between(&wxs, "<Product', '"NeueMasterTool";\n        assert_eq!(between(&wxs, "<Product'),
     ('between(&kotlin, "bundleID = \\"", "\\"")', '"com.kaiharimoto.neue"'),
     ('between(&kotlin[kotlin.find("linux {").expect("its Linux")..], "packageName = \\"", "\\"")', '"neue-master-tool"'),
     ('        let gradle = read("app/androidApp/build.gradle.kts");\n', ""),
     ('between(&gradle, "applicationId = \\"", "\\"")', '"com.kaiharimoto.mastertool"'),
     ('between(&kotlin, "menuGroup = \\"", "\\"")', '"Neue Master Tool"'),
     ('            assert_eq!(words(&plist), words(&kotlin), "{said}");\n', '            assert!(words(&plist).is_some_and(|why| why.len() > 20), "{said}: why it is asked for");\n'),
     ('        for sdk in ["minSdk", "targetSdk"] {\n            let version = between(&read("app/gradle/libs.versions.toml"), &format!("\\n{sdk} = \\""), "\\"").to_string();\n            assert!(ours.contains(&format!("{sdk} = {version}")), "{sdk}: a phone that ran the old app runs this");\n        }\n',
      '        for sdk in ["minSdk = 26", "targetSdk = 36"] {\n            assert!(ours.contains(sdk), "{sdk}: a phone that has the app runs the next");\n        }\n'))

# The APK's project, whose key and pictures are its own now.
edit(f"{APK}/build.gradle.kts",
     ('repository.resolve("app/gradle.properties")', 'rootDir.resolve("signing.properties")'),
     ('repository.resolve("app/androidApp").resolve(', "rootDir.resolve("),
     ('    // The Kotlin APK\'s own icon, from its own resources.\n    if (takesOver != null) sourceSets["takesOver"].res.srcDir(repository.resolve("app/androidApp/src/main/res"))\n', ""))

# ---- workflows and tools ----------------------------------------------------------------------------------------------------

gone(*[f"{flows}/{name}.yml" for name in (
    "release-neue", "release", "build-app", "android-smoke", "class-archive", "memory-soak", "shots",
    "android-release-rehearsal", "android-key-rehearsal", "switch-scripts", "rust-week-boxes", "rust-day-six")])
gone("tools/rust", "tools/shoot.sh", "tools/budgets.json", "tools/budgets.py", "tools/configs", "tools/lounge/smoke.sh", "tools/lounge/walk.js",
     "tools/perf/class_archive_proof.ps1", "tools/perf/memory-linux.sh", "tools/perf/soak-linux.sh", "tools/perf/soak_summary.py",
     "tools/perf/starts-linux.sh", "tools/perf/proposals", "tools/neue-ui", "tools/sync-clocks", "tools/android/walk.sh",
     "tools/release/kotlin-stores.sh")  # held a Kotlin release before 2.0.0 opened its folder
# The first pages somebody reads.
text = Path("README.md").read_text()
at, to = text.index("# How it is built\n"), text.index("## License\n")
text = text[:at] + Path("tools/rewrite/after/README-built.md").read_text() + "\n" + text[to:]
Path("README.md").write_text(text.replace("actions/workflows/build-app.yml", "actions/workflows/rust.yml"))
Path("CONTRIBUTING.md").write_text(Path("tools/rewrite/after/CONTRIBUTING.md").read_text())
# And two lines of the areas' pages that name what goes with Kotlin.
edit("docs/areas/duel.md", ("Played from both ends by `tools/rewrite/pair-duel.py`; held by", "Held by"))
edit("docs/areas/storage.md", (": the workflow `rust-switch-trial.yml`, and here `tools/rewrite/stores.sh`.", ": the workflow `rust-switch-trial.yml`."))
key = f"{APK}/keystore/README.md"
edit(key, ("| File | `androidApp/keystore/kai-master-tool.jks`", "| File | `kai-master-tool.jks`, beside this page"),
     ("password is in `app/gradle.properties`", "password is in `../signing.properties`"))
if "EXPECTED_SHA256" in Path(key).read_text():  # gone once the new key is in (tools/android/take-new-key.sh)
    edit(key, ("and `EXPECTED_SHA256` in\n`.github/workflows/release.yml`:", "and the digest\n`.github/workflows/rust-release.yml` asks of the APK:"),
         ("the password in `app/gradle.properties`", "the password in `../signing.properties`"))

# Of what was made for the rewrite, what tries the app's packages stays, with the rest of the release's, and so does what walks the
# app as it really runs; what needs both apps goes, and these scripts with it.
WALKS = {"window-walk.py", "window-walk.ps1", "window-duel.py", "operator-walk.py", "operator-walk.sh", "operator-night.py", "walk_app.py", "walk_clock.c",
         "walk_press.py", "walk_pretends.py", "walk_systems.py", "update-walk.py", "update-walk-android.py", "pack-preview.sh", "power-cut.sh", "power-cut-batch.sh", "power_cut_batch.py",
         "power_cut.py", "ten-minutes.py", "long-use.py", "made-up-model.py", "hands.py", "first-start.sh", "forget.ps1", "as-somebody.ps1", "letters-walk.ps1", "webdav-servers.sh"}
# What makes a year's library of the one folder that is kept, for a night of the app on it.
LIBRARY = {"year.py", "two_years.py", "fortnight.py"}
for file in git("ls-files", "tools/rewrite").splitlines():
    name = Path(file).name
    to = "release" if name.startswith("switch-") or name in ("day_six.py", "ffmpeg-linux.sh", "gradle-again.sh", "maven.sh", "maven-files.tsv", "slow.sh") else "walk" if name in WALKS else "soak" if name in LIBRARY else None
    if to:
        move(file, f"tools/{to}/{name}")
        PATHS.append((file, f"tools/{to}/{name}"))
    else:
        gone(file)
gone(f"{crates}/neue-net/tests/remote_kotlin.rs")
for name, runs in (("fortnight", "fortnight.sh"), ("two_years", "two-years.sh")):
    edit(f"tools/soak/{name}.py", (f"tools/rewrite/{runs} builds what this needs and runs it.", "It played the two apps against each other. What is asked of it now is what a year leaves (library.py)."))
edit("tools/soak/library.py",
     ("    tools/rewrite/stores.sh --home <folder>             the Kotlin app writes one of everything, at <folder>/home\n",
      "    tar -xzf fixtures/whole/home.tar.gz -C <folder>     one of everything, as the Kotlin app last wrote it, at <folder>/home\n"),
     ('sys.path.insert(0, str(HERE.parent / "rewrite"))', "sys.path.insert(0, str(HERE))"))
edit(f"{flows}/rust-soak.yml",
     ("  # A folder the Kotlin app writes, with one of everything, made a year's. The runner has an Android SDK, and nothing here may use it.\n",
      "  # The folder with one of everything that the Kotlin app last wrote, made a year's.\n"),
     ("      - uses: actions/setup-java@v4\n        with:\n          distribution: temurin\n          java-version: '21'\n\n      - name: The folder\n", "      - name: The folder\n"),
     ('env -u ANDROID_HOME -u ANDROID_SDK_ROOT -u ANDROID_NDK_HOME -u ANDROID_NDK_ROOT tools/rewrite/stores.sh --home "$RUNNER_TEMP/kotlin"',
      'mkdir "$RUNNER_TEMP/kotlin" && tar -xzf fixtures/whole/home.tar.gz -C "$RUNNER_TEMP/kotlin"'))
PATHS.append(("tools/rewrite/window-walk.*", "tools/walk/window-walk.*"))
PATHS.append(("tools/rewrite/update-walk*", "tools/walk/update-walk*"))
PATHS.append(("tools/rewrite/switch-*", "tools/release/switch-*"))

# What walked both apps walks the one there is.
walk = "tools/walk/operator-walk.sh"
cut(walk, 'if [ -n "$kotlin" ]; then\n', "xvfb-run -a -s")
edit(walk, ("kotlin=1\n", ""), ("        --rust-only) kotlin= ;;\n", ""),
     ("# Claude at your desk, walked in the two apps as they really run, and their answers laid side by side (operator-walk.py)",
      "# Claude at your desk, walked in the app as it really runs (operator-walk.py)"),
     ("no Android SDK, and leads nowhere out of this machine but for what Gradle and Cargo fetch.", "and leads nowhere out of this machine but for what Cargo fetches."),
     ("operator-walk.sh               both apps: a minute and a half, once they are built (Kotlin's the first time: seven)\n", "operator-walk.sh               under a minute, once it is built\n"),
     ("#   tools/rewrite/operator-walk.sh --rust-only   the Rust app alone\n", ""), ("and every answer of Rust's", "and every answer"))
windows = f"{flows}/rust-window-walk.yml"
job("kotlin", windows)
edit(windows, ("      - 'tools/rewrite/kotlin-window.py'\n", ""),
     ("""# Its last job opens the Kotlin app, for as long as there is one, again and again: a window always comes, and where it should
# (tools/rewrite/kotlin-window.py). It is built here as its installer has it, and nothing of it leaves this workflow but pictures.
""", ""))
# The Kotlin app's last release is asked of GitHub, as the trial of the switch does, and the scripts of the core.
letters = f"{flows}/windows-letters.yml"
cut(letters, "    name: The Kotlin app's newest installer and its scripts\n", "      - uses: actions/upload-artifact@v4\n        with:\n          name: letters-kotlin\n", """    name: The Kotlin app's last installer
    runs-on: ubuntu-latest
    timeout-minutes: 20
    steps:
      # The Kotlin app is every version under 2.
      - name: The release the scripts are tried on
        env:
          GH_TOKEN: ${{ github.token }}
          GH_REPO: ${{ github.repository }}
        run: |
          set -euo pipefail
          last=$(gh release list --limit 1000 --json tagName --jq '.[].tagName' | grep -E '^neue-v1\\.[0-9]+\\.[0-9]+$' | sort -V | tail -1)
          mkdir out
          gh release download "$last" --pattern '*.msi' --dir out
""")
edit(letters,
     ('            cargo xtask exchange --write "$RUNNER_TEMP/exchange")\n', '            cargo xtask exchange --write "$RUNNER_TEMP/exchange"\n            cargo xtask update-scripts "$RUNNER_TEMP/scripts")\n'),
     ('          cp "$RUNNER_TEMP/exchange/rust-wrote.db" "$RUNNER_TEMP/out/"\n', '          cp "$RUNNER_TEMP/exchange/rust-wrote.db" "$RUNNER_TEMP/out/"\n          cp -R "$RUNNER_TEMP/scripts/windows-scripts" "$RUNNER_TEMP/out/scripts"\n'),
     ('$given.Scripts = "$made\\letters-kotlin\\scripts"', '$given.Scripts = "$made\\letters-app\\scripts"'))
guide = "tools/harness/guide.cjs"
edit(guide, ("process.env.GUIDE_PAGES || path.join(root, 'app/neue/build/guide-browser')", "process.env.GUIDE_PAGES"),
     ("// Run :neue:jvmTest --tests '*GuideBrowserTest' --rerun from app/ first, or name a folder of the same pages with GUIDE_PAGES,\n// as tools/guide/walk.sh does with the Rust app's.\n",
      "// GUIDE_PAGES names the folder of the pages, as tools/guide/walk.sh does.\n"))

# What a power cut leaves is tried on a folder Kotlin wrote still, the one that is kept; Kotlin no longer reads the disks after, and is
# itself cut no more inside a batch. The Rust half of that stands alone: it asks for that folder and the test program.
cuts = f"{flows}/rust-power-cut.yml"
step("Kotlin reads the same disks", cuts)
text = Path(cuts).read_text()
java = "      - uses: actions/setup-java@v4\n        with:\n          distribution: temurin\n          java-version: '21'\n      - uses: gradle/actions/setup-gradle@v4\n\n"
if text.count(java) != 2:
    stop(f"{cuts} has {text.count(java)} jobs with Java, where two were")
Path(cuts).write_text(text.replace(java, ""))
edit(cuts,
     ("# made and started on, and Kotlin reads the same ones. One lost item fails it.", "# made and started on. One lost item fails it."),
     ("      # The runner has an Android SDK, and nothing here may use or accept it.\n      - name: The folder Kotlin writes, with one of every store in it\n", "      - name: The folder Kotlin wrote last, with one of every store in it\n"),
     ('          mkdir -p "$WORK"\n          env -u ANDROID_HOME -u ANDROID_SDK_ROOT -u ANDROID_NDK_HOME -u ANDROID_NDK_ROOT tools/rewrite/stores.sh --home "$WORK/kotlin"\n',
      '          mkdir -p "$WORK/kotlin"\n          tar -xzf fixtures/whole/home.tar.gz -C "$WORK/kotlin"\n'),
     ("B1264 to B1267, B1285, B1328), in both apps.\n", "B1264 to B1267, B1285, B1328).\n"),
     ("      # The runner has an Android SDK, and nothing here may use or accept it.\n      - name: What is cut, built as the runner's own user\n        run: |\n"
      "          env -u ANDROID_HOME -u ANDROID_SDK_ROOT -u ANDROID_NDK_HOME -u ANDROID_NDK_ROOT \\\n            tools/rewrite/fortnight.sh \"$PWD/../batch-built\" --build\n",
      "      - name: What is cut, built as the runner's own user\n        run: cd rust && cargo test -p neue-pages --lib --no-run --locked\n"),
     ('sudo -E env -u ANDROID_HOME -u ANDROID_SDK_ROOT -u ANDROID_NDK_HOME -u ANDROID_NDK_ROOT "PATH=$PATH" "HOME=$HOME" \\\n', 'sudo -E env "PATH=$PATH" "HOME=$HOME" \\\n'),
     (' --built "$PWD/../batch-built" --scenes', " --scenes"))
batch = "tools/walk/power-cut-batch.sh"
cut(batch, "for name in ANDROID_HOME", 'python3 "$root/tools/rewrite/power_cut_batch.py"',
    """mkdir "$at/kotlin"; tar -xzf "$root/fixtures/whole/home.tar.gz" -C "$at/kotlin"
rust="$(cd "$root/rust" && cargo test -p neue-pages --lib --no-run --message-format=json 2>/dev/null |
    python3 -c 'import json,sys; print([e for l in sys.stdin for e in [json.loads(l).get("executable")] if e][-1])')"
""")
edit(batch,
     ("a later one and a restore, of the\n# Rust app and of Kotlin's, taken down by strace,", "a later one and a restore, taken\n# down by strace,"),
     ("Linux, as root, with strace and a JDK.", "Linux, as root, with strace."),
     ("[--apps rust,kotlin] [--scenes", "[--scenes"),
     ("# With --built <folder> first, what `fortnight.sh <folder> --build` made is taken and nothing is built. In memory (/dev/shm) it is\n# much sooner done:", "# In memory (/dev/shm) it is much sooner done:"),
     ('--home "$built/kotlin/home-plain" --classpath "$built/classpath" --rust "$rust"', '--home "$at/kotlin/home-plain" --apps rust --rust "$rust"'))

# The release, which was the Rust app's from the first: what it held to a tree with Kotlin in it.
release = f"{flows}/rust-release.yml"
edit(release,
     ("# Kotlin's desktop release has this group too: the two never run at once.\n", "# Two releases never run at once.\n"),
     ("      # A release that reads less than the Kotlin app has written on somebody's computer is not made.\n"
      "      - name: What the newest Kotlin releases store is what this one reads\n",
      "      # A release that reads less than the last one has written on somebody's computer is not made.\n"
      "      - name: What the newest releases store is what this one reads\n"),
     ("works out the code by release.yml's rule.", "works out the code: 100000 + major * 10000 + minor * 100 + patch."))

# The trial of the switch stays for as long as somebody may still have the Kotlin app: this is the only thing that puts the newest
# app over it. The app's last release is asked of GitHub, and its scripts of the core, whose words are the same.
trial = f"{flows}/rust-switch-trial.yml"
cut(trial, "      - uses: actions/setup-java@v4\n        with:\n          distribution: temurin\n          java-version: '21'\n      - uses: gradle/actions/setup-gradle@v4\n      # Maven Central", "  desk:\n")
edit(trial,
     ("    name: The Kotlin app's newest installers and its scripts\n", "    name: The Kotlin app's last installers\n"),
     ("      - uses: actions/checkout@v4\n      - id: newest\n", "      - id: last\n"),
     ("steps.newest.outputs.desk", "steps.last.outputs.desk"), ("steps.newest.outputs.apk", "steps.last.outputs.apk"),
     ("          newest() {", "          last() {"),
     ("desk=$(newest neue-v) apk=$(newest v)", "desk=$(last neue-v) apk=$(last v)"),
     ("inputs.version || '1.90.0'", "inputs.version || '89.0.0'"), ("default: '1.90.0'", "default: '89.0.0'"),
     ('          cargo xtask exchange --write "$RUNNER_TEMP/exchange"\n', '          cargo xtask exchange --write "$RUNNER_TEMP/exchange"\n          cargo xtask update-scripts "$RUNNER_TEMP/scripts"\n'),
     ("      - uses: actions/download-artifact@v4\n        with:\n          name: kotlin-update-scripts\n          path: ${{ runner.temp }}/scripts\n\n", ""),
     ("the newest Kotlin release installed, the Rust\n# app put over it under the same names by the Kotlin app's own update scripts",
      "the Kotlin app's last release installed, the Rust\n# app put over it under the same names by the scripts an update runs"))
edit(".gitattributes", *[(line + "\n", "") for line in Path(".gitattributes").read_text().splitlines() if line.startswith("/app/") or "Kotlin's own lines" in line])

# ---- the app, and the paths ----------------------------------------------------------------------------------------------------

gone("app", f"{crates}/xtask/src/stores.txt")
subprocess.run(["rm", "-rf", "app"], check=True)
for file in git("ls-files", "rust", "tools", ".github", "docs/fonts", "docs/release").splitlines():
    if not Path(file).is_file():
        continue
    try:
        text = Path(file).read_text()
    except UnicodeDecodeError:
        continue
    new = text
    for old, to in PATHS:
        new = new.replace(old, to).replace(old.replace("/", "\\"), to.replace("/", "\\"))
    if new != text:
        Path(file).write_text(new)
# Whatever still names a path in there, and was not known to do it in words or in a made-up one, reads a file that is gone.
WORDS = {f"{crates}/neue-pages/tests/common/answers.rs", f"{crates}/neue-profile/src/tests.rs", f"{crates}/neue-store/src/ends.rs", f"{crates}/xtask/src/parity.rs", older}
named = subprocess.run(["git", "grep", "-nE", r"\.\./app/|\.join\(\"app[/\"]|\"app/|/app/(neue|table|core|androidApp|builder|studio|guest)/", "--", "rust/crates", "rust/packaging"],
                       capture_output=True, text=True).stdout.splitlines()
read = [line for line in named if line.split(":")[0] not in WORDS]
if read:
    stop("these read files of the Kotlin app; say above what each is to hold instead\n  " + "\n  ".join(read))
git("add", "-A")
# The same of what builds, walks and releases, in either system's way of writing a path: a line that runs, and names the Kotlin app or a
# file that went with it, breaks the day a release is wanted and no sooner. Words about it may stay.
went = {line.split("\t")[1] for line in git("diff", "--cached", "--name-status", "--no-renames", "HEAD").splitlines() if line.startswith("D")}
went = {file for file in went if not file.startswith("app/")}
kotlins = re.compile(r"(?<![\w-])app[/\\](core|neue|table|ui|builder|studio|guest|androidApp|gradle|local\.properties)\b|gradlew|tools[/\\]re" + r"write|"
                     r"\bcd app\b|working-directory: app$|\$root/app\"")
# They make what the app carries, by hand and seldom, and write where Kotlin had it (docs/rust/start/switch.md).
BY_HAND = ("tools/avatar/", "tools/chessy/", "tools/foil/", "tools/sounds/")
# And words: what two folders of pictures were made with, a made-up run of a workflow, and where the mark was first drawn.
SAID = ("tools/compare.py", "tools/harness/test_state.py", "tools/neue/mark.py")
left = []
for file in git("ls-files", ".github", "tools", "rust/packaging", APK).splitlines():
    if file.endswith(".md") or file.startswith(BY_HAND + SAID):
        continue
    try:
        text = Path(file).read_text()
    except UnicodeDecodeError:
        continue
    for n, line in enumerate(text.splitlines(), 1):
        if re.match(r"\s*(#|//|/?\*|::|<!--)", line):
            continue
        said = line.replace("\\", "/")
        if kotlins.search(line) or any(gone_file in said for gone_file in went):
            left.append(f"{file}:{n}: {line.strip()[:150]}")
if left:
    stop("these run what is gone; say above what each is to run instead\n  " + "\n  ".join(left))
P
(cd rust && cargo fmt --all)
echo "The Kotlin app is out of the tree, whole (after-the-switch.sh)." >> fixtures/SWITCHED
# A release asks for the jobs that are left (tools/release/must-pass.json).
python3 -I tools/release/passed-try.py --write
git add -A
echo 'after-the-switch: the Kotlin app is out of the tree. Look at `git status`, then check it as the head of this script says.'
