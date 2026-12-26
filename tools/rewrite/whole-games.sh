#!/usr/bin/env bash
# The only whole games there are, as Kotlin played them: the engine's trace (every move of a table and what it left), the ladder's
# games at Fast and Strong, and the Mapper's maps at the app's own budgets (500 hands a deck, a stress run, three puzzles). Written by Kotlin's last run, just before `switched.sh`, and kept from then on in `fixtures/whole/`.
#
# And beside them a made-up folder with one of every store in it, as the Kotlin app writes it (`stores.sh --home`), and a plainer one: what
# `tools/soak/library.py` makes a year's library of, and what a power cut is tried on.
#
#   tools/rewrite/whole-games.sh        writes them: 20 to 30 minutes, silent once Gradle says `:core:jvmTest`, and no Android SDK is used
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
[ ! -e "$root/fixtures/SWITCHED" ] || { echo "whole-games: fixtures/SWITCHED is there: Kotlin writes no answers any more" >&2; exit 1; }
at="$(mktemp -d)"
trap 'rm -rf "$at"' EXIT
mkdir "$at/trace" "$at/ladder" "$at/mapper"
(cd "$root/app" && NEUE_PERF_TRACE="$at/trace" NEUE_LADDER_TRACE="$at/ladder" NEUE_MAPPER_TRACE="$at/mapper" ./gradlew :core:jvmTest -Pmastertool.android=false \
    --tests '*EngineTraceTest' --tests '*LadderTraceTest' --tests '*MapperTraceTest' --rerun)
files=(trace/trace.jsonl trace/kotlin.txt ladder/games.jsonl ladder/cues.jsonl ladder/kotlin.txt mapper/cases.jsonl mapper/kotlin.txt)
for file in "${files[@]}"; do [ -s "$at/$file" ] || { echo "whole-games: Kotlin wrote no $file; nothing is kept" >&2; exit 1; }; done
for file in "${files[@]}"; do
    mkdir -p "$root/fixtures/whole/${file%/*}"
    # With no name and no time in it, so that the same games are the same file.
    gzip -9 -n -c "$at/$file" > "$root/fixtures/whole/$file.gz"
done
"$root/tools/rewrite/stores.sh" --home "$at/stores"
tar -C "$at/stores" --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -cf - home home-plain | gzip -9 -n > "$root/fixtures/whole/home.tar.gz"
du -sh "$root/fixtures/whole"
