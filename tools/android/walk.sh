#!/usr/bin/env bash
# The emulator walk, run from app/. Leaves smoke-failed beside it when the walk failed. What it is given goes to Gradle:
# -Pandroid.testInstrumentationRunnerArguments.class=<a test class> walks that one alone.
#
# A slow emulator sometimes never starts the app: Android kills it for "timeout publishing content providers",
# no test begins, the crash log is empty and Gradle says only "Process crashed" (three times on 2026-12-07, on three
# branches). That is the emulator, so the walk is tried once more and the summary says so. A crash with a trace, or a
# test that began and failed, fails at once.
set -u
ANDROID_SERIAL=$("$(dirname "$0")/emulator-only.sh") || { touch smoke-failed; exit 2; }
export ANDROID_SERIAL
walk() {
  ./gradlew :androidApp:connectedDebugAndroidTest -Pmastertool.android=true \
    -Pandroid.injected.androidTest.leaveApksInstalledAfterRun=true "$@" --stacktrace 2>&1 | tee walk.log
  return "${PIPESTATUS[0]}"
}
# A class named and walked has to have run: Gradle is content with one whose every test was passed over.
ran() {
  [ $# -eq 0 ] && return 0
  python3 - androidApp/build/outputs/androidTest-results <<'PY'
import pathlib, re, sys
ran = 0
for file in pathlib.Path(sys.argv[1]).rglob("TEST-*.xml"):
    for tests, skipped in re.findall(r'<testsuite [^>]*?tests="(\d+)"[^>]*?skipped="(\d+)"', file.read_text(encoding="utf-8")):
        ran += int(tests) - int(skipped)
print(f"{ran} tests ran")
sys.exit(0 if ran else 1)
PY
}
walked() {
  rm -rf androidApp/build/outputs/androidTest-results
  if walk "$@" && ran "$@"; then return 0; fi
  if grep -q 'Starting 0 tests' walk.log && [ -z "$(adb logcat -d -b crash 2>/dev/null | tr -d '[:space:]')" ]; then
    echo "No test began and the crash log is empty: the emulator never started the app. Trying once more."
    [ -n "${GITHUB_STEP_SUMMARY:-}" ] && echo "The walk was run twice: the first time the emulator never started the app." >> "$GITHUB_STEP_SUMMARY"
    if walk "$@" && ran "$@"; then return 0; fi
  fi
  touch smoke-failed
  return 1
}
rm -f smoke-failed
if [ $# -gt 0 ]; then walked "$@"; exit 0; fi
# Every walk, in two processes. A walk's cold start leaves the app's state before it behind (MasterToolApplication.dropHoldersForTest:
# the app itself makes one set a process), about 20 MB of the 192 the emulator's phone allows, and with these two in it the
# process of the others ran out (28 December 2026). A class of walks not named here is walked with the others.
of=-Pandroid.testInstrumentationRunnerArguments
own=com.kaiharimoto.mastertool.BackWalkTest,com.kaiharimoto.mastertool.QuestionWalkTest
walked "$of.class=$own"
# Their pictures now, should the second install take the app's folder with it.
mkdir -p smoke && adb pull /sdcard/Android/data/com.kaiharimoto.mastertool/files/. smoke/ >/dev/null 2>&1
rm -rf walk-first && mkdir walk-first
mv androidApp/build/outputs/androidTest-results walk-first/ 2>/dev/null
mv androidApp/build/reports/androidTests walk-first/ 2>/dev/null
walked "$of.notClass=$own"
mkdir -p androidApp/build/outputs/androidTest-results && mv walk-first androidApp/build/outputs/androidTest-results/first
exit 0
