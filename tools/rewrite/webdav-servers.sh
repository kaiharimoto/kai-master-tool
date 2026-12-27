#!/usr/bin/env bash
# Four real WebDAV servers on this computer alone, for whoever changes the sync's WebDAV store: what each answers is not guessed at.
#
#   tools/rewrite/webdav-servers.sh                    begins them, says where they are, and keeps them until Ctrl C
#   tools/rewrite/webdav-servers.sh <a command> …      begins them, runs the command, and ends them with it
#
# The command finds them in NEUE_WEBDAV, one "<name>=<address>" after another with a space between. They ask for no password, take any,
# begin empty each time, and everything of theirs is in a folder that goes with them.
#
#   wsgidav     Python's own
#   rclone      what many a NAS and home server runs
#   mod_dav     Apache's
#   sabredav    the part Nextcloud and ownCloud answer with
#
# It needs Linux, root (Apache gives its own up), and these from Ubuntu 24.04:
#   apt-get install --no-install-recommends apache2 rclone php-cli php-xml php-mbstring php-curl composer python3-venv
# The rest it fetches itself, from PyPI and Packagist, at the versions below.
set -euo pipefail
WSGIDAV=4.4.1 CHEROOT=11.1.2 SABREDAV=4.7.1

for needed in apache2 rclone php composer curl python3; do
    command -v "$needed" > /dev/null || { echo "webdav-servers: $needed is not here; the head of this script says what to install" >&2; exit 1; }
done
[ "$(id -u)" = 0 ] || { echo "webdav-servers: Apache begins as root alone" >&2; exit 1; }
export no_proxy=127.0.0.1 NO_PROXY=127.0.0.1

at="$(mktemp -d /srv/webdav-servers.XXXXXX)"
begun=()
ends() {
    for one in ${begun[@]+"${begun[@]}"}; do kill "$one" 2> /dev/null || true; done
    wait 2> /dev/null || true
    rm -rf "$at"
}
trap ends EXIT
trap 'exit 130' INT TERM
mkdir "$at"/{wsgidav,rclone,apache,sabre,files,logs}
# Apache reads and writes as another, who has to reach its own folder.
chmod 755 "$at"
chown www-data "$at/files" "$at/apache"

python3 -m venv "$at/python"
"$at/python/bin/pip" -q --disable-pip-version-check install "wsgidav==$WSGIDAV" "cheroot==$CHEROOT"
"$at/python/bin/wsgidav" --host 127.0.0.1 --port 47081 --root "$at/wsgidav" --auth anonymous -q > "$at/logs/wsgidav" 2>&1 &
begun+=($!)

rclone serve webdav --addr 127.0.0.1:47082 "$at/rclone" > "$at/logs/rclone" 2>&1 &
begun+=($!)

cat > "$at/apache.conf" <<A
ServerRoot $at/apache
ServerName 127.0.0.1
Listen 127.0.0.1:47083
PidFile $at/apache/pid
ErrorLog $at/logs/apache
$(for one in mpm_event authz_core dav dav_fs dir mime; do echo "LoadModule ${one}_module /usr/lib/apache2/modules/mod_$one.so"; done)
TypesConfig /etc/mime.types
User www-data
Group www-data
DavLockDB $at/apache/lock
DocumentRoot $at/files
<Directory $at/files>
  Dav On
  Require all granted
</Directory>
A
apache2 -D FOREGROUND -f "$at/apache.conf" > "$at/logs/apache-says" 2>&1 &
begun+=($!)

mkdir "$at/sabre/files"
(cd "$at/sabre" && COMPOSER_ALLOW_SUPERUSER=1 composer -q -n require "sabre/dav:$SABREDAV")
cat > "$at/sabre/server.php" <<'A'
<?php
require __DIR__ . '/vendor/autoload.php';
$server = new Sabre\DAV\Server(new Sabre\DAV\FS\Directory(__DIR__ . '/files'));
$server->setBaseUri('/');
$server->start();
A
php -S 127.0.0.1:47084 "$at/sabre/server.php" > "$at/logs/sabredav" 2>&1 &
begun+=($!)

NEUE_WEBDAV="wsgidav=http://127.0.0.1:47081/ rclone=http://127.0.0.1:47082/ mod_dav=http://127.0.0.1:47083/ sabredav=http://127.0.0.1:47084/"
export NEUE_WEBDAV
for one in $NEUE_WEBDAV; do
    for try in $(seq 1 40); do
        [ "$(curl -s -o /dev/null -w '%{http_code}' -X PROPFIND -H 'Depth: 1' "${one#*=}")" != 207 ] || break
        [ "$try" != 40 ] || { echo "webdav-servers: ${one%%=*} does not answer with a list:" >&2; tail -5 "$at/logs/"* >&2; exit 1; }
        sleep 0.5
    done
done

if [ $# -gt 0 ]; then
    "$@"
else
    echo "webdav-servers: they are there until Ctrl C:"
    printf '  %s\n' $NEUE_WEBDAV
    wait
fi
