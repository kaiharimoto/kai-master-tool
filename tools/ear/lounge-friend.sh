#!/usr/bin/env bash
# What tools/ear/ear-linux.sh opens in the app's place to hear the Lounge's page: a made-up table's door (the test
# `serve_for_a_browser`, the host sitting at it and playing), and a friend's Chromium at it, large enough to stand on the screen.
#
#   LOUNGE_HOUSE=<neue-app's test program, built with NEUE_LOUNGE_PAGE> CHROMIUM=<chromium> \
#     tools/ear/ear-linux.sh tools/ear/lounge-friend.sh <data folder> <out> tools/ear/walk.py lounge <heard.txt>
set -euo pipefail
port="${LOUNGE_PORT:-47391}"
kept="$(mktemp -d)"
trap 'kill 0' EXIT
# The test reads the made-up library from its own crate's folder.
(cd "$(dirname "${BASH_SOURCE[0]}")/../../rust/crates/neue-app" && LOUNGE_HOLD_MS=3600000 "$LOUNGE_HOUSE" --ignored --nocapture serve_for_a_browser) &
for _ in $(seq 60); do (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null && break; sleep 0.5; done
sandbox=(); [ "$(id -u)" != 0 ] || sandbox=(--no-sandbox)
"${CHROMIUM:-chromium}" "${sandbox[@]}" --user-data-dir="$kept" --no-first-run --no-default-browser-check --disable-gpu \
  --force-renderer-accessibility --window-position=0,0 --window-size=1600,900 --app="http://127.0.0.1:$port/"
