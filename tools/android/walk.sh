#!/usr/bin/env bash
# The emulator walk, run from app/. Leaves smoke-failed beside it when the walk failed. What it is given goes to Gradle:
# -Pandroid.testInstrumentationRunnerArguments.class=<a test class> walks that one alone.
#
# A slow emulator sometimes never starts the app: Android kills it for "timeout publishing content providers",
# no test begins, the crash log is empty and Gradle says only "Process crashed" (three times on 2026-12-07, on three
# branches). That is the emulator, so the walk is tried once more and the summary says so. A crash with a trace, or a
# test that began and failed, fails at once.
set -u
walk() {
  ./gradlew :androidApp:connectedDebugAndroidTest -Pmastertool.android=true \
    -Pandroid.injected.androidTest.leaveApksInstalledAfterRun=true "$@" --stacktrace 2>&1 | tee walk.log
  return "${PIPESTATUS[0]}"
}
rm -f smoke-failed
if walk "$@"; then exit 0; fi
if grep -q 'Starting 0 tests' walk.log && [ -z "$(adb logcat -d -b crash 2>/dev/null | tr -d '[:space:]')" ]; then
  echo "No test began and the crash log is empty: the emulator never started the app. Trying once more."
  [ -n "${GITHUB_STEP_SUMMARY:-}" ] && echo "The walk was run twice: the first time the emulator never started the app." >> "$GITHUB_STEP_SUMMARY"
  if walk "$@"; then exit 0; fi
fi
touch smoke-failed
