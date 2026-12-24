#!/usr/bin/env bash
# The switch on Linux, there and back, with the real packages (docs/release/INSTALLERS.md):
#   switch-linux.sh <the Kotlin .deb> <the Rust .deb> <what the Rust app wrote (switch-read.py)> [<a report to write>]
# It installs and removes packages, so it runs only as root on a machine made to be thrown away (CI's, or a container),
# and asks for that to be said: NEUE_THROWAWAY=1. The data is made up, in a home of its own.
set -euo pipefail
[ "${NEUE_THROWAWAY:-}" = 1 ] || { echo "NEUE_THROWAWAY=1 says this machine may be changed"; exit 2; }
kotlin=$(realpath "$1") rust=$(realpath "$2") wrote=$(realpath "$3") report=${4:-/dev/null}
here=$(cd "$(dirname "$0")" && pwd)
exe=/opt/neue-master-tool/bin/NeueMasterTool
home=$(mktemp -d)
data=$home/.local/share/neue-master-tool
export DEBIAN_FRONTEND=noninteractive

say() { echo "$*" | tee -a "$report"; }
fail() { say "FAILED: $*"; exit 1; }
version() { dpkg-query -W -f '${Version}' neue-master-tool; }
# One menu entry, by whichever hand it was put there.
entries() { find /usr/share/applications /usr/local/share/applications -name '*[Nn]eue*aster*ool*.desktop' 2>/dev/null | wc -l; }
# The Kotlin app is a Java runtime and a folder of jars; the Rust one is a single program.
is_kotlin() { [ -d /opt/neue-master-tool/lib/runtime ]; }
sums() { (cd "$data" && find . -type f -print0 | sort -z | xargs -0 sha256sum); }

# What every desktop has and a bare server lacks: without a menu to add to, the Kotlin package's own script fails.
mkdir -p /etc/xdg/menus/applications-merged /usr/share/desktop-directories /usr/share/applications

mkdir -p "$data/ai/guides" "$data/duel/replays"
echo '{"made":"up"}' > "$data/ai/guides/d1.book.json"
echo '{"made":"up"}' > "$data/duel/replays/r1.json"
head -c 40960 /dev/urandom > "$data/kai_master_tool.db"
before=$(sums)

old=$(dpkg-deb -f "$kotlin" Version) new=$(dpkg-deb -f "$rust" Version)
dpkg --compare-versions "$new" gt "$old" || fail "$new is not above $old"

apt-get install -y -q "$kotlin" > /dev/null
[ "$(version)" = "$old" ] && is_kotlin && [ "$(entries)" = 1 ] || fail "the Kotlin app did not install"
say "Kotlin $old installed, one menu entry"

apt-get install -y -q "$rust" > /dev/null
[ "$(version)" = "$new" ] || fail "the version is $(version)"
is_kotlin && fail "the Kotlin app's runtime is still there"
[ -x "$exe" ] || fail "no program at $exe"
[ "$(entries)" = 1 ] || fail "$(entries) menu entries"
[ "$(sums)" = "$before" ] || fail "the data changed"
say "Rust $new over it: the same program path, one menu entry, nothing of the old app left, the data as it was"
missing=$(ldd "$exe" | grep 'not found' || true)
[ -z "$missing" ] || fail "libraries missing: $missing"
say "every library the program needs is there"

# Opened for the first time on a computer that has the Kotlin app's folder and not yet the preview's.
apt-get install -y -q --no-install-recommends xvfb xauth procps > /dev/null
library=$home/.local/share/neue-rs-preview/neue-rs-store.db
env -u XDG_DATA_HOME HOME="$home" timeout -k 5 90 xvfb-run -a "$exe" > "$home/said.txt" 2>&1 &
for _ in $(seq 60); do [ -f "$library" ] && break; sleep 1; done
sleep 5
open=$(pgrep -f "^$exe" || true)
pkill -f "^$exe" || true
wait || true
if [ ! -f "$library" ]; then
  cat "$home/said.txt"
  ls -la "$home/.local/share"
  fail "the Rust app was opened and kept no library in a minute"
fi
[ -n "$open" ] || { cat "$home/said.txt"; fail "the Rust app kept its library and then closed by itself"; }
[ "$(sums)" = "$before" ] || fail "opening the Rust app changed the data"
say "The Rust app opened beside the Kotlin app's folder, and has a library of its own"

apt-get install -y -q --allow-downgrades "$kotlin" > /dev/null
[ "$(version)" = "$old" ] && is_kotlin || fail "the Kotlin app did not come back"
[ "$(entries)" = 1 ] || fail "$(entries) menu entries after going back"
[ "$(sums)" = "$before" ] || fail "the data changed on the way back"
say "Kotlin $old back over it: one menu entry, the data as it was"

# And it opens what the Rust app wrote. No graphics card here, so Skia draws by itself.
apt-get install -y -q --no-install-recommends python3 libpulse0 > /dev/null
kept=$(mktemp -d) && cp -a "$data" "$kept/data"
python3 "$here/switch-read.py" put "$data" "$wrote" "$new"
env XDG_DATA_HOME="$home/.local/share" HOME="$home" SKIKO_RENDER_API=SOFTWARE timeout -k 5 240 xvfb-run -a "$exe" > "$home/said.txt" 2>&1 &
read=0
python3 "$here/switch-read.py" read "$data" "$wrote" "$old" > "$home/read.txt" 2>&1 || read=$?
pkill -f "^$exe" || true
wait || true
[ "$read" = 0 ] || { cat "$home/read.txt" "$home/said.txt"; fail "the Kotlin app did not read what the Rust app wrote"; }
say "$(cat "$home/read.txt")"
rm -r "$data" && cp -a "$kept/data" "$data" && rm -r "$kept"

apt-get install -y -q "$rust" > /dev/null
apt-get remove -y -q neue-master-tool > /dev/null
[ ! -e "$exe" ] && [ "$(entries)" = 0 ] || fail "something is left once it is removed"
[ "$(sums)" = "$before" ] || fail "removing the app changed the data"
say "removed: nothing of the program left, the data as it was"
rm -r "$home"
