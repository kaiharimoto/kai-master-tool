#!/usr/bin/env bash
# What a job of rust-release.yml built, told in a line it hands on as its output: another job of the run can put a file in a kept
# one's place, and cannot change an output. On all three systems.
#   sums.sh file <a file>      its SHA-256 and its name, as sha256sum writes them
#   sums.sh page <a folder>    one SHA-256 over every file in it and its name
set -euo pipefail
# Windows' shell on GitHub has the first alone, a Mac the second.
sum() { if command -v sha256sum > /dev/null; then sha256sum -b "$@"; else shasum -a 256 -b "$@"; fi; }
one() { sum "$1" | tr -d '\\' | cut -d' ' -f1; }
case ${1:?file or page} in
  file) [ $# -eq 2 ] && [ -s "$2" ]; echo "$(one "$2")  $(basename "$2")" ;;
  page)
    cd "${2:?a folder}"
    names=$(find . -type f | LC_ALL=C sort)
    [ -n "$names" ]
    while read -r name; do echo "$(one "$name") $name"; done <<< "$names" | sum | cut -d' ' -f1 ;;
  *) exit 2 ;;
esac
