#!/usr/bin/env bash
# Gradle, asked again where a library could not be fetched and for nothing else: a server with too many callers cost a build of
# twenty minutes and the emulator's part after it (run 51829048264). What was built stands, so asking again is a moment.
#   gradle-again.sh <a log to write> <gradle's own arguments...>          GRADLE=./gradlew for a project's own
set -uo pipefail
log=$1
shift
waits=(30 90)
while true; do
  "${GRADLE:-gradle}" "$@" --console=plain 2>&1 | tee "$log"
  # Never the exit code alone, which a pipe takes (CLAUDE.md). Nothing but this ends it well.
  grep -q 'BUILD SUCCESSFUL' "$log" && exit 0
  # A package whose description is in maven.sh's folder and whose file is not is asked for nowhere else: once more without the folder, then,
  # which is no turn of the network's. It cannot come twice, for the folder is gone.
  folder="${GRADLE_USER_HOME:-$HOME/.gradle}/init.d/neue-maven.gradle"
  if [ -f "$folder" ] && grep -qE "Could not find .+\.(jar|aar|module|pom) " "$log"; then
    echo "::warning::tools/rewrite/maven-files.tsv lacks a file of a package it names: $(grep -oE "Could not find [^ ]+" "$log" | sort -u | head -3 | tr '\n' ' ')"
    "$(dirname "$0")/maven.sh" --off
    [ -f "$folder" ] && exit 1
    continue
  fi
  grep -qE "Could not (GET|HEAD|resolve all)|Received status code (429|5[0-9][0-9])|Read timed out|Connection (reset|refused)" "$log" || exit 1
  [ ${#waits[@]} -gt 0 ] || exit 1
  echo "A library could not be fetched: asked again in ${waits[0]} seconds"
  sleep "${waits[0]}"
  waits=("${waits[@]:1}")
done
