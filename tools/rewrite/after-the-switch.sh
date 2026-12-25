#!/usr/bin/env bash
# Takes the Kotlin app out of the tree, once: what the Rust app still used of `app/` moves beside the crates, its paths are put
# right, and what held one app to the other goes. Nothing is lost: the tag of the last Kotlin release has it all.
#
#   tools/rewrite/after-the-switch.sh             says what it would need, and changes nothing
#   tools/rewrite/after-the-switch.sh --do-it     changes the working tree, and commits nothing
#
# When: the way back to the Kotlin app is closed (docs/rust/R8.md), which only kai says. Why each thing goes or stays:
# docs/rust/start/switch.md. It stops at the first thing that is not as it was when this was written, with the tree as it
# is then: `git reset --hard` puts everything back. Run it on a branch of its own, and after it:
#
#   cd rust && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings
#   cargo test --workspace && cargo xtask parity && cargo xtask notices --check && cargo xtask deps
#   gradle -p crates/neue-android/apk lint          (needs an SDK, whose licence is kai's)
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"

[ -d app ] || { echo "after-the-switch: there is no app/ here: it has been run" >&2; exit 1; }
if [ "${1:-}" != "--do-it" ]; then
    sed -n '2,17p' "$0"
    exit 2
fi
[ -z "$(git status --porcelain)" ] || { echo "after-the-switch: the tree has changes of its own. Commit them first" >&2; exit 1; }
case "$(git branch --show-current)" in
    main) echo "after-the-switch: not on main: on a branch, to be checked" >&2; exit 1 ;;
esac

python3 - <<'P'
import re, subprocess, sys
from pathlib import Path

def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout

def stop(why):
    sys.exit(f"after-the-switch: {why}")

def move(old, new):
    if not Path(old).exists():
        stop(f"{old} is not there")
    Path(new).parent.mkdir(parents=True, exist_ok=True)
    git("mv", old, new)

def edit(file, *changes):
    """Each (old, new) of `file`, which has `old` once."""
    text = Path(file).read_text()
    for old, new in changes:
        if text.count(old) != 1:
            stop(f"{file} has {text.count(old)} of: {old[:90]}")
        text = text.replace(old, new)
    Path(file).write_text(text)

def cut(file, start, end=None, new=""):
    """`file` without what stands from `start` up to `end`, which stays, or to its own end."""
    text = Path(file).read_text()
    if text.count(start) != 1:
        stop(f"{file} has {text.count(start)} of: {start[:90]}")
    at = text.index(start)
    to = text.find(end, at + len(start)) if end else len(text)
    if to < 0:
        stop(f"{file}: nothing ends what starts at: {start[:90]}")
    Path(file).write_text(text[:at] + new + text[to:])

def gone(*paths):
    git("rm", "-r", "-q", *paths)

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

crates = "rust/crates"
gone(*[line for line in git("ls-files", f"{crates}/*pins.rs").splitlines()])
gone(f"{crates}/neue-lanes/tests/duel_words.rs", f"{crates}/neue-pages/tests/builder_words.rs", f"{crates}/neue-net/tests/browser_scripts.rs")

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
coverage = f"{crates}/neue-lanes/tests/coverage.rs"
edit(coverage, ('/// Where the Kotlin lines [`OUTSIDE`] was read from are pinned, and that they are pinned by name.\nconst OUTSIDE_PINS: &str = "tests/companion_pins.rs";\n', ""))
cut(coverage, "    let pins = fs::read_to_string(here.join(OUTSIDE_PINS))", "    let (own, port)")
waits = f"{crates}/neue-host/tests/waits.rs"
cut(waits, "\n// ---- held to Kotlin's list")
edit(waits, ("use std::path::{Path, PathBuf};", "use std::path::PathBuf;"))
shapes = f"{crates}/neue-store/tests/old_shapes.rs"
cut(shapes, "\n/// While Kotlin's `OldDataTest` is there")
edit(f"{crates}/neue-store/tests/old_data/mod.rs", (" Kotlin's `OldDataTest` writes the file while it is there.", ""))
wiring = f"{crates}/neue-android/tests/wiring.rs"
edit(wiring,
     ('    let kotlin = plain(include_str!("../../../../app/androidApp/src/main/AndroidManifest.xml"));\n', ""),
     ("    assert_eq!(lent(&ours), lent(&kotlin));\n", ""),
     ("/// again, for whatever Kotlin's is not made again for: a new one", "/// again: a new one"),
     ("fn the_activity_is_made_again_for_nothing_kotlin_s_is_not()", "fn the_activity_is_made_again_for_none_of_these()"),
     ('    let kotlin = own(include_str!("../../../../app/androidApp/src/main/AndroidManifest.xml"), ".MainActivity");\n', """    let never = [
        "orientation", "screenSize", "screenLayout", "smallestScreenSize", "keyboard", "keyboardHidden", "navigation", "density",
        "uiMode", "fontScale", "fontWeightAdjustment", "locale", "layoutDirection", "colorMode", "touchscreen", "mcc", "mnc",
    ];
"""),
     ('    assert!(kotlin.len() > 10, "{kotlin:?}");\n    assert_eq!(ours, kotlin);\n', "    assert_eq!(ours, never);\n"))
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

# The list of every store stays, for the tests that keep and restore one of each; where Kotlin's source named them goes, with the
# command that looked there.
# `cargo xtask stored` wrote the settings' declarations from Kotlin's; they are written by hand now, and it would undo that. What it
# held a release to is `cargo xtask kept`'s.
gone(f"{crates}/xtask/src/stores.rs", f"{crates}/xtask/src/stored.rs")
declared = f"{crates}/neue-core/src/stored/generated.rs"
cut(declared, "//! The stored documents' classes, generated by", "\n#![allow", "//! The settings documents people have, field by field: `\"the stored name\" => pub field: Type = default`. A field is only ever\n//! added, with a default: `cargo xtask kept <the last release's tag>` holds it to that.\n")
stores = f"{crates}/neue-store/tests/stores.txt"
move(f"{crates}/xtask/src/stores.txt", stores)
rows = [line for line in Path(stores).read_text().splitlines() if not line.startswith(("#", " ", "- "))]
Path(stores).write_text("""# Every store the app keeps: `<path under the data folder> | <what it holds> | <state> | <file under rust/crates> :: <words in it>`.
# `neue-store --test homes` makes one of each, backs it up, moves it and puts it back. A new store is a new row.
#   opened    the app opens it
#   rebuilt   made again when it is missing: losing it costs time or a download, never work
#   device    this device's own workings: a lock, a log, a key, a script
""" + re.sub(r"\n{3,}", "\n\n", "\n" + "\n".join(rows)) + "\n")
edit(f"{crates}/neue-store/tests/homes.rs", ('join("../xtask/src/stores.txt")', 'join("tests/stores.txt")'), ("(`cargo xtask stores`)", "(`stores.txt`)"))
main = f"{crates}/xtask/src/main.rs"
edit(main, ("mod stored;\n", ""), ("mod stores;\n", ""), ("cargo xtask stores [--check]\n", ""),
     ("cargo xtask stored [--check] [--from <folder>] | --against <tag or file>…\n", ""),
     ('        Some("stored") => stored::run(&args[1..]),\n', ""), ('        Some("stores") => stores::run(&args[1..]),\n', ""))
cut(main, "//! - `stores [--check]`", "//! - ")
cut(main, "//! - `stored [--check]", "//! - `kept")
edit(f"{crates}/xtask/tests/workflow.rs", ('"fixtures/**", "app/**",', '"fixtures/**",'))

# The APK's project, whose key and pictures are its own now.
edit(f"{APK}/build.gradle.kts",
     ('repository.resolve("app/gradle.properties")', 'rootDir.resolve("signing.properties")'),
     ('repository.resolve("app/androidApp").resolve(', "rootDir.resolve("),
     ('    // The Kotlin APK\'s own icon, from its own resources.\n    if (takesOver != null) sourceSets["takesOver"].res.srcDir(repository.resolve("app/androidApp/src/main/res"))\n', ""))

# ---- workflows and tools ----------------------------------------------------------------------------------------------------

flows = ".github/workflows"
gone(*[f"{flows}/{name}.yml" for name in (
    "release-neue", "release", "build-app", "android-smoke", "class-archive", "memory-soak", "shots",
    "android-release-rehearsal", "android-key-rehearsal")])
gone("tools/rust", "tools/shoot.sh", "tools/budgets.json", "tools/budgets.py", "tools/configs", "tools/lounge/smoke.sh", "tools/lounge/walk.js",
     "tools/perf/class_archive_proof.ps1", "tools/perf/memory-linux.sh", "tools/perf/soak-linux.sh", "tools/perf/soak_summary.py",
     "tools/perf/starts-linux.sh", "tools/perf/proposals", "tools/neue-ui")
# Of what was made for the rewrite, what tries the app's packages stays, with the rest of the release's; this script goes.
JOBS = Path("tools/rewrite/after/added-jobs.yml").read_text().split("\njobs:\n")[1]
TEMPLATE = Path("tools/rewrite/after/pull_request_template.md").read_text()
for file in git("ls-files", "tools/rewrite").splitlines():
    name = Path(file).name
    if name.startswith("switch-") or name in ("ffmpeg-linux.sh", "slow.sh"):
        move(file, f"tools/release/{name}")
        PATHS.append((file, f"tools/release/{name}"))
    else:
        gone(file)
PATHS.append(("tools/rewrite/switch-*", "tools/release/switch-*"))

rust = f"{flows}/rust.yml"

def job(name, file=rust):
    """The job `name` of a workflow, and the comment over it, taken out."""
    text = Path(file).read_text()
    found = re.search(rf"\n(?:  #[^\n]*\n)*  {name}:\n(?:(?:    [^\n]*)?\n)*?(?=(?:  #[^\n]*\n)*  [a-z-]+:\n|\Z)", text)
    if not found:
        stop(f"{file} has no job {name}")
    Path(file).write_text(text[:found.start()] + "\n" + text[found.end():])

def step(name, file=rust):
    """Every step called `name`, and the comment over it, taken out."""
    text = Path(file).read_text()
    pattern = rf"(?:      #[^\n]*\n)*      - name: {re.escape(name)}\n(?:(?:        [^\n]*)?\n)*?(?=(?:      #[^\n]*\n)*      - |(?:  #[^\n]*\n)*  [a-z-]+:\n|\Z)"
    new, count = re.subn(pattern, "", text)
    if not count:
        stop(f"{file} has no step {name!r}")
    Path(file).write_text(new)

for name in ("kotlin", "exchange", "mapper", "specimen"):
    job(name)
for name in (
    "Download what Kotlin answered", "Parity with Kotlin on random inputs", "The stored documents' types are Kotlin's",
    "The ladder's players against Kotlin's at Fast and Strong",
    "Read the database Kotlin wrote", "The copy check on a copy of Kotlin's files", "Write a database for Kotlin to read",
    "Upload the database Rust wrote", "The duel's rules and effects engine against Kotlin's engine trace"):
    step(name)
edit(rust,
     ("      # What a Kotlin release has already written on somebody's computer is read with the port's own names and defaults.\n"
      "      - name: The newest Kotlin release of each track stores nothing the port lacks\n",
      "      # What a release has written on somebody's computer, the next one reads: a stored field is only ever added.\n"
      "      - name: The newest release of each track stores nothing this one lacks\n"),
     ('cargo xtask stored --against "$tag"', 'cargo xtask kept "$tag"'),
     ("    name: Rust (${{ matrix.name }})\n    needs: kotlin\n", "    name: Rust (${{ matrix.name }})\n"),
     ("Parity with Kotlin at this commit", "Every lane, and the comparison itself"),
     ('cargo xtask parity --fresh "$RUNNER_TEMP/reference/parity"\n\n      # What a release', 'cargo xtask parity\n\n      # What a release'),
     ('-- parity --fresh "$RUNNER_TEMP/reference/parity"', "-- parity"))
cut(rust, "name: Rust rewrite\n", "# The two path lists are one list", """name: Checks

# The app, checked: no release, no tag and no commit is made here.
#
#   windows   What only Windows compiles, linted.
#   rust      On Linux, Windows and both Macs: every crate's own tests, every kept answer (cargo xtask parity), the
#             dependency gate, and the pictures of the kit and the builder.
#   mutants   Every wrong version of the code a lane lists, built and held to failing that lane.
#   windows-scripts  What an update runs, run on a real Windows.
#   mapper-trainer   The Mapper's Python, and one round of training from the app's side.
#   lounge    The Lounge's page built for a browser, and two friends playing through it.

""")
text = Path(rust).read_text()
text = text.replace("      # Kotlin is the reference, and the port's tests read its files all over the app: a change to any of it runs the comparison.\n      - 'app/**'\n", "")
text = text.replace("      - 'tools/shoot.sh'\n", "")
Path(rust).write_text(text.rstrip("\n") + "\n\n" + JOBS)

# The release, which was the Rust app's from the first: what it held to a tree with Kotlin in it.
release = f"{flows}/rust-release.yml"
edit(release,
     ("# Kotlin's desktop release has this group too: the two never run at once.\n", "# Two releases never run at once.\n"),
     ("      # A release that reads less than the Kotlin app has written on somebody's computer is not made.\n"
      "      - name: What the newest Kotlin releases store is what this one reads\n",
      "      # A release that reads less than the last one has written on somebody's computer is not made.\n"
      "      - name: What the newest releases store is what this one reads\n"),
     ('cargo xtask stored --against "$tag"', 'cargo xtask kept "$tag"'),
     ("works out the code by release.yml's rule.", "works out the code: 100000 + major * 10000 + minor * 100 + patch."))

# The trial of the switch stays for as long as somebody may still have the Kotlin app: this is the only thing that puts the newest
# app over it. The app's last release is asked of GitHub, and its scripts of the core, whose words are the same.
trial = f"{flows}/rust-switch-trial.yml"
cut(trial, "      - uses: actions/setup-java@v4\n        with:\n          distribution: temurin\n          java-version: '21'\n      - uses: gradle/actions/setup-gradle@v4\n      - name: The update scripts", "  desk:\n")
edit(trial,
     ("    name: The Kotlin app's newest installers and its scripts\n", "    name: The Kotlin app's last installers\n"),
     ("      - uses: actions/checkout@v4\n      - id: newest\n", "      - id: last\n"),
     ("steps.newest.outputs.desk", "steps.last.outputs.desk"), ("steps.newest.outputs.apk", "steps.last.outputs.apk"),
     ("          newest() {", "          # The Kotlin app is every version under 2.\n          last() {"),
     ('grep -E "^$1[0-9]+\\.[0-9]+\\.[0-9]+$"', 'grep -E "^${1}1\\.[0-9]+\\.[0-9]+$"'),
     ("--limit 200", "--limit 1000"),
     ("desk=$(newest neue-v) apk=$(newest v)", "desk=$(last neue-v) apk=$(last v)"),
     ("inputs.version || '1.90.0'", "inputs.version || '89.0.0'"), ("default: '1.90.0'", "default: '89.0.0'"),
     ('          cargo xtask exchange --write "$RUNNER_TEMP/exchange"\n', '          cargo xtask exchange --write "$RUNNER_TEMP/exchange"\n          cargo xtask update-scripts "$RUNNER_TEMP/scripts"\n'),
     ("      - uses: actions/download-artifact@v4\n        with:\n          name: kotlin-update-scripts\n          path: ${{ runner.temp }}/scripts\n\n", ""),
     ("          # The certificate release.yml holds every published APK to.\n          expected=$(sed -n 's/^ *EXPECTED_SHA256: //p' \"$GITHUB_WORKSPACE/.github/workflows/release.yml\")\n",
      "          # The certificate rust-release.yml holds every published APK to.\n          expected=$(sed -nE \"s/.*SHA-256 digest: ([0-9a-f]{64}).*/\\1/p\" \"$GITHUB_WORKSPACE/.github/workflows/rust-release.yml\")\n"),
     ("the newest Kotlin release installed, the Rust\n# app put over it under the same names by the Kotlin app's own update scripts",
      "the Kotlin app's last release installed, the Rust\n# app put over it under the same names by the scripts an update runs"))
Path(".github/pull_request_template.md").write_text(TEMPLATE)
edit(".gitattributes", *[(line + "\n", "") for line in Path(".gitattributes").read_text().splitlines() if line.startswith("/app/") or "Kotlin's own lines" in line])

# ---- the app, and the paths ----------------------------------------------------------------------------------------------------

gone("app")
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
        new = new.replace(old, to)
    if new != text:
        Path(file).write_text(new)
# Whatever still names a path in there, and was not known to do it in words or in a made-up one, reads a file that is gone.
WORDS = {f"{crates}/neue-pages/tests/common/answers.rs", f"{crates}/neue-profile/src/tests.rs", f"{crates}/neue-store/src/ends.rs", f"{crates}/xtask/src/parity.rs"}
named = subprocess.run(["git", "grep", "-nE", r"\.\./app/|\.join\(\"app[/\"]|\"app/|/app/(neue|table|core|androidApp|builder|studio|guest)/", "--", "rust/crates", "rust/packaging"],
                       capture_output=True, text=True).stdout.splitlines()
read = [line for line in named if line.split(":")[0] not in WORDS]
if read:
    stop("these read files of the Kotlin app; say above what each is to hold instead\n  " + "\n  ".join(read))
git("add", "-A")
print("after-the-switch: the Kotlin app is out of the tree. Look at `git status`, then check it as the head of this script says.")
print("Still by hand: docs/rust/start/CLAUDE.md takes the place of CLAUDE.md, and its areas go to docs/areas/ (docs/rust/start/switch.md).")
P
(cd rust && cargo fmt --all)
git add -A
