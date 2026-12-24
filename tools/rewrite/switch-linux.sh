#!/usr/bin/env bash
# The switch on Linux, there and back, with the real packages (docs/release/INSTALLERS.md):
#   switch-linux.sh <the Kotlin .deb> <the Rust .deb> <a made-up library (switch-read.py)> [<a report to write>]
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
# The files a person made: their sums, sizes and names. Not the library, which the app that is running writes, nor the copies
# the Rust app's first start is to make. What was in backups/ before is a person's too.
sums() { (cd "$data" && find . -path "./backups/before-*" -prune -o -type f -name 'made-up*' -print | sort | while read -r file; do echo "$(sha256sum < "$file" | cut -d' ' -f1) $(wc -c < "$file" | tr -d ' ') $file"; done); }
# Whether they are as they were. Each that is not is said as it was (<) and as it is (>): all of it is made up.
as_before() {
  [ "$(sums)" = "$before" ] && return
  echo "$before" > "$1/before.txt"; sums > "$1/after.txt"
  diff "$1/before.txt" "$1/after.txt" | grep '^[<>]' | while read -r line; do say "$line"; done
  return 1
}
# The data in the home of its own. Java takes the password entry's home and not HOME, so the folder is named by the one variable both apps ask.
opens() { env XDG_DATA_HOME="$home/.local/share" HOME="$home" "$@" timeout -k 5 300 xvfb-run -a "$exe" > "$home/said.txt" 2>&1 & }
reads() { python3 "$here/switch-read.py" "$1" "$data" "$wrote" "$2"; }

# What every desktop has and a bare server lacks: without a menu to add to, the Kotlin package's own script fails.
mkdir -p /etc/xdg/menus/applications-merged /usr/share/desktop-directories /usr/share/applications

old=$(dpkg-deb -f "$kotlin" Version) new=$(dpkg-deb -f "$rust" Version)
dpkg --compare-versions "$new" gt "$old" || fail "$new is not above $old"
apt-get install -y -q --no-install-recommends xvfb xauth procps python3 libpulse0 > /dev/null
reads lay "$old"
mkdir -p "$data/ai/guides" "$data/duel/replays"
echo '{"made":"up"}' > "$data/ai/guides/made-up.book.json"
echo '{"made":"up"}' > "$data/duel/replays/made-up.json"
echo 'made up' > "$data/backups/made-up.zip"
before=$(sums)
# Start at login, switched on in the Kotlin app: its file in its own words (`LoginStart`).
login=$home/.config/autostart/neue-master-tool.desktop
mkdir -p "$(dirname "$login")"
printf '[Desktop Entry]\nType=Application\nName=Neue Master Tool\nExec="%s"\nX-GNOME-Autostart-enabled=true\n' "$exe" > "$login"
login_was=$(sha256sum < "$login")
starts_once() { [ "$(ls "$(dirname "$login")")" = "$(basename "$login")" ] && [ "$(sha256sum < "$login")" = "$login_was" ] && [ -x "$exe" ]; }

apt-get install -y -q "$kotlin" > /dev/null
[ "$(version)" = "$old" ] && is_kotlin && [ "$(entries)" = 1 ] || fail "the Kotlin app did not install"
say "Kotlin $old installed, one menu entry"

apt-get install -y -q "$rust" > /dev/null
[ "$(version)" = "$new" ] || fail "the version is $(version)"
is_kotlin && fail "the Kotlin app's runtime is still there"
[ -x "$exe" ] || fail "no program at $exe"
[ "$(entries)" = 1 ] || fail "$(entries) menu entries"
as_before "$home" || fail "the data changed"
say "Rust $new over it: the same program path, one menu entry, nothing of the old app left, the data as it was"
missing=$(ldd "$exe" | grep 'not found' || true)
[ -z "$missing" ] || fail "libraries missing: $missing"
say "every library the program needs is there"

# Opened for the first time, on the folder the Kotlin app left.
opens
took=0
reads opened "$new" > "$home/read.txt" 2>&1 || took=$?
open=$(pgrep -f "^$exe" || true)
pkill -f "^$exe" || true
wait || true
[ "$took" = 0 ] || { cat "$home/read.txt" "$home/said.txt"; fail "the Rust app did not take the Kotlin app's data over"; }
[ -n "$open" ] || { cat "$home/said.txt"; fail "the Rust app took the data over and then closed by itself"; }
[ ! -e "$home/.local/share/neue-rs-preview" ] || fail "the Rust app made the preview's folder"
as_before "$home" || fail "opening the Rust app changed a person's files"
say "$(cat "$home/read.txt")"
starts_once || { ls -la "$(dirname "$login")"; fail "the entry that starts it at login is not the one there was"; }
say "The entry the Kotlin app made to start at login starts the Rust app, and there is no other"

apt-get install -y -q --allow-downgrades "$kotlin" > /dev/null
[ "$(version)" = "$old" ] && is_kotlin || fail "the Kotlin app did not come back"
[ "$(entries)" = 1 ] || fail "$(entries) menu entries after going back"
as_before "$home" || fail "the data changed on the way back"
say "Kotlin $old back over it: one menu entry, the data as it was"

# And it opens the folder as the Rust app left it. No graphics card here, so Skia draws by itself.
opens SKIKO_RENDER_API=SOFTWARE
read=0
reads read "$old" > "$home/read.txt" 2>&1 || read=$?
pkill -f "^$exe" || true
wait || true
[ "$read" = 0 ] || { cat "$home/read.txt" "$home/said.txt"; fail "the Kotlin app did not read what the Rust app left"; }
say "$(cat "$home/read.txt")"

starts_once || fail "the entry that starts it at login is not the Kotlin app's any more"

apt-get install -y -q "$rust" > /dev/null
apt-get remove -y -q neue-master-tool > /dev/null
[ ! -e "$exe" ] && [ "$(entries)" = 0 ] || fail "something is left once it is removed"
as_before "$home" || fail "removing the app changed the data"
say "removed: nothing of the program left, the data as it was"
rm -r "$home"
