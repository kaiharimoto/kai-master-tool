#!/usr/bin/env bash
# Gradle, asked again where a library could not be fetched and for nothing else: a server with too many callers cost a build of
# twenty minutes and the emulator's part after it (run 51829048264). What was built stands, so asking again is a moment.
#   gradle-again.sh <a log to write> <gradle's own arguments...>
set -uo pipefail
log=$1
shift
for wait in 30 90 0; do
  gradle "$@" --console=plain 2>&1 | tee "$log"
  # Never the exit code alone, which a pipe takes (CLAUDE.md).
  grep -q 'BUILD SUCCESSFUL' "$log" && exit 0
  grep -qE "Could not (GET|HEAD|resolve all)|Received status code (429|5[0-9][0-9])|Read timed out|Connection (reset|refused)" "$log" || exit 1
  [ "$wait" = 0 ] && exit 1
  echo "A library could not be fetched: asked again in $wait seconds"
  sleep "$wait"
done
