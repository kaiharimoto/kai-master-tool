#!/usr/bin/env bash
# Kotlin's packages without waiting on Maven Central, which limits how much one address may ask (kai's yes, 23 December 2026).
#
#   tools/rewrite/maven.sh          fetches what is missing, checks it, and tells Gradle where it is
#   tools/rewrite/maven.sh --off    Gradle asks Maven Central again
#
# maven-files.tsv names every file of Maven Central's that this repository's builds use, with the SHA-256 of Maven Central's own
# copy. Each is fetched from Google's mirror of Maven Central, and from no other, and is kept only when its sum is the one in
# the list. Gradle then reads them from a folder on this machine, before it asks anywhere else. A package that is not in the
# list still comes from where the build says. On CI the Rust app's walks on Android run this before Gradle (rust-android, rust-android-day,
# rust-switch-trial, rust-update-walk, rust-android-sign-rehearsal), whose APKs are tried on emulators and released to nobody. What is
# released, and what proves a release (rust-release, release, release-neue, build-app, android-smoke), is not changed by this.
set -u -o pipefail
here="$(cd "$(dirname "$0")" && pwd)"
mirror="https://maven-central.storage-download.googleapis.com/maven2"
folder="$HOME/.neue-maven"
gradle="${GRADLE_USER_HOME:-$HOME/.gradle}/init.d/neue-maven.gradle"

if [ "${1:-}" = "--off" ]; then
    rm -f "$gradle"
    echo "maven: Gradle asks Maven Central again"
    exit 0
fi

one() {
    local path="$1" sum="$2" at="$folder/$1" got
    if [ -f "$at" ] && [ "$(sha256sum < "$at" | cut -d' ' -f1)" = "$sum" ]; then return 0; fi
    mkdir -p "$(dirname "$at")"
    curl -sSf --retry 4 --retry-delay 2 --max-time 300 -o "$at.part" "$mirror/$path" || { rm -f "$at.part"; echo "not fetched: $path"; return 1; }
    got="$(sha256sum < "$at.part" | cut -d' ' -f1)"
    if [ "$got" != "$sum" ]; then rm -f "$at.part" "$at"; echo "NOT Maven Central's file, thrown away: $path"; return 1; fi
    mv "$at.part" "$at"
}
export -f one
export folder mirror

grep -v '^#' "$here/maven-files.tsv" | tr '\t' ' ' | xargs -P 8 -L 1 bash -c 'one "$1" "$2"' _
if [ $? -ne 0 ]; then
    rm -f "$gradle"
    echo "maven: some files are missing or wrong (above), so Gradle was not pointed at the folder"
    exit 1
fi

mkdir -p "$(dirname "$gradle")"
cat > "$gradle" <<'G'
// Written by tools/rewrite/maven.sh: Maven Central's files, checked and kept on this machine, are asked first.
def folder = new File(System.getProperty('user.home'), '.neue-maven')
if (folder.isDirectory()) {
    beforeSettings { settings ->
        settings.pluginManagement.repositories { maven { url = folder.toURI() } }
        settings.dependencyResolutionManagement.repositories { maven { url = folder.toURI() } }
    }
    // The root build script asks for its plugins in a list of its own.
    beforeProject { project -> project.buildscript.repositories { maven { url = folder.toURI() } } }
}
G
echo "maven: $(grep -vc '^#' "$here/maven-files.tsv") files in $folder, each with Maven Central's own sum"
