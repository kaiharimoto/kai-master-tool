#!/usr/bin/env python3
"""The app on a phone or a tablet updating itself, as a person has it do: told of a newer version, *Download* pressed, the file fetched and
checked, Android's leave asked where it is not given yet, handed over, and open again as the newer one with everything as it was.

    update-on-android.py <out> --old <apk> --new <apk> --other <apk> [--plant N]     on an emulator alone (tools/android/emulator-only.sh)
    update-on-android.py <out> --here <the stand-in> [--tablet] [--plant N]          the app's own half of it, on this computer, as root

The two APKs differ in their version alone, and `--other` is the newer one signed with a key nobody has seen. Everything in it is made up. GitHub's names lead to this
script for the run, and its certificate is trusted by that one emulator. What it holds the app to, by number:

  1  the newer one is offered, fetched and installed, and a deck, a guide, a replay and a key shut in the Keystore are read after it
  2  with Auto save off, a deck renamed and not saved, a note and half a message to Ai are there after it
  3  with no leave to install the app says what to do; once it is given the update goes on, and nothing is fetched again
  4  a download cut off half way, and one that is not what was published: neither is handed over, and the app says so
  5  an update signed with another key is refused by Android, and the app opens as it was
  6  a download that ends while the person is in another app is handed over as they come back

`--plant N`, of 1 to 6, makes the mistake number N is there to find, and ends well only where N fell once it was made, and nothing else did.
"""
import argparse
import atexit
import hashlib
import http.server
import json
import os
import re
import shutil
import socketserver
import sqlite3
import ssl
import subprocess
import sys
import tempfile
import threading
import time

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
sys.path.insert(0, f"{ROOT}/tools/rewrite")
import day_six  # noqa: E402
from day_six import APP, Gone  # noqa: E402

REPOSITORY = "/repos/kaiharimoto/kai-master-tool"
FILES = "release-assets.githubusercontent.com"
NAMES = ("api.github.com", "github.com", FILES)
# The pictures of a walk are public: where the cards come from nobody answers, so there is no real card on them.
SHUT = ("db.ygoprodeck.com", "images.ygoprodeck.com", "ygoprodeck.com", "yugipedia.com", "ms.yugipedia.com")
MODEL = 8099
KEY = "made-up-key-of-nobody"
ANSWER = "Three lanterns hang there."
CARDS = [900_000_001, 900_000_001, 900_000_002]
DECK, NAMED = "rehearsal", "Paper lamps"
GUIDE, REPLAY = f"ai/guides/{DECK}.book.json", "duel/replays/lamps.json"
BOOK = {"title": NAMED, "bigIdea": "Light one and pass.", "chapters": [{"id": "lessons", "title": "Lessons", "sections": [{
    "id": "lessons/a", "title": "The first lamp", "blocks": [{"type": "text", "id": "lessons/a/1", "text": "Hang the paper lamp before the rain."}]}]}]}
SEAT = {"name": "North", "main": CARDS * 6, "extra": []}
GAME = {"name": "The lamp duel", "header": {"id": "lamps", "seed": 11, "seats": [SEAT, dict(SEAT, name="South")], "handSize": 0},
        "entries": [{"i": 0, "at": 10, "seat": 0, "action": {"t": "draw", "seat": 0, "n": 4}},
                    {"i": 1, "at": 11, "seat": 0, "action": {"t": "note", "text": "A lamp was lit here", "seat": 0}}]}
UI = {"start": {"seen": "999.0.0"}, "autoSaveOn": False}
WEBS = {"webs": [{"id": "lamps", "name": "Lamps", "notes": "Room of lamps"}]}


def serve(handler, port):
    class Server(socketserver.ThreadingMixIn, http.server.HTTPServer):
        daemon_threads = True
        allow_reuse_address = True

        def handle_error(self, *_):
            pass

    server = Server(("127.0.0.1", port), handler)
    return server


class GitHub:
    """GitHub as the app asks it: which tags there are, the release of one, and its file, sent on to the host GitHub keeps files at."""

    def __init__(self, folder, port, track):
        self.folder, self.track, self.asked, self.sent = folder, track, [], []
        self.release, self.body, self.stops, self.holds = None, b"", None, threading.Event()
        self.holds.set()
        os.makedirs(folder, exist_ok=True)
        for name, words in (("ca", "[req]\ndistinguished_name=n\nprompt=no\nx509_extensions=e\n[n]\nCN=A made-up authority\n[e]\nbasicConstraints=critical,CA:TRUE\n"
                                   "keyUsage=critical,keyCertSign\nsubjectKeyIdentifier=hash\n"),
                            ("leaf", "[req]\ndistinguished_name=n\nprompt=no\n[n]\nCN=A made-up GitHub\n"),
                            ("names", f"subjectAltName={','.join(f'DNS:{name}' for name in NAMES)}\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n")):
            with open(f"{folder}/{name}.cnf", "w") as to:
                to.write(words)
        self.made("req", "-config", "ca.cnf", "-x509", "-newkey", "rsa:2048", "-sha256", "-nodes", "-days", "2", "-keyout", "ca.key", "-out", "ca.pem")
        self.made("req", "-config", "leaf.cnf", "-newkey", "rsa:2048", "-nodes", "-keyout", "leaf.key", "-out", "leaf.csr")
        self.made("x509", "-req", "-in", "leaf.csr", "-CA", "ca.pem", "-CAkey", "ca.key", "-CAcreateserial", "-sha256", "-days", "2", "-extfile", "names.cnf",
                  "-out", "leaf.pem")
        self.trust = f"{folder}/ca.pem"
        server = serve(self.handler(), port)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(f"{folder}/leaf.pem", f"{folder}/leaf.key")
        # The handshake in the thread of the one who asks: one that never makes it holds up nobody else.
        server.socket = context.wrap_socket(server.socket, server_side=True, do_handshake_on_connect=False)
        threading.Thread(target=server.serve_forever, daemon=True).start()

    def made(self, *words):
        return subprocess.run(["openssl", *words], check=True, capture_output=True, cwd=self.folder).stdout

    def offers(self, version, body, claims=None, stops=None):
        """`version` is out, and `body` is what is sent for its file, no further than `stops`; `claims` is what was published, where it is another."""
        claims = body if claims is None else claims
        tag, name = f"{self.track}{version}", f"kai-master-tool-{version}.apk"
        at = "https://github.com/kaiharimoto/kai-master-tool/releases"
        self.body, self.stops = body, stops
        self.release = {"tag_name": tag, "name": tag, "body": "A made-up release.\n\n- It hangs one lamp more.", "draft": False, "prerelease": False,
                        "html_url": f"{at}/tag/{tag}", "assets": [{"name": name, "size": len(claims), "digest": "sha256:" + hashlib.sha256(claims).hexdigest(),
                                                                   "browser_download_url": f"{at}/download/{tag}/{name}"}]}

    def handler(self):
        github = self

        class Handler(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def do_GET(self):
                host, path = (self.headers.get("Host") or "").split(":")[0], self.path.split("?")[0]
                github.asked.append(f"{host}{path}")
                release = github.release
                if host == "api.github.com" and path.startswith(f"{REPOSITORY}/git/matching-refs/tags/"):
                    begins = path.rsplit("/", 1)[1]
                    return self.says([{"ref": f"refs/tags/{release['tag_name']}"}] if release and release["tag_name"].startswith(begins) else [])
                if host == "api.github.com" and release and path == f"{REPOSITORY}/releases/tags/{release['tag_name']}":
                    return self.says(release)
                if host == "github.com" and release and self.path == release["assets"][0]["browser_download_url"].removeprefix("https://github.com"):
                    self.send_response(302)
                    self.send_header("Location", f"https://{FILES}/made-up/file?signed=yes")
                    self.send_header("Content-Length", "0")
                    return self.end_headers()
                if host == FILES and release and path == "/made-up/file":
                    return self.sends()
                self.says({"message": "Not Found"}, 404)

            def says(self, what, status=200):
                body = json.dumps(what).encode()
                self.send_response(status)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def sends(self):
                body, stops = github.body, github.stops
                of = re.fullmatch(r"bytes=(\d+)-", self.headers.get("Range") or "")
                start = int(of[1]) if of else 0
                github.sent.append(start)
                self.send_response(206 if of else 200)
                if of:
                    self.send_header("Content-Range", f"bytes {start}-{len(body) - 1}/{len(body)}")
                self.send_header("Content-Length", str(len(body) - start))
                self.end_headers()
                end, half = stops or len(body), len(body) // 2
                for at in range(start, end, 1 << 16):
                    if at >= half:
                        github.holds.wait(300)
                    self.wfile.write(body[at:min(at + (1 << 16), end)])
                # Cut off, as a line that is lost: the rest never comes.
                self.close_connection = bool(stops)

            def log_message(self, *_):
                pass

        return Handler


class Model:
    """An endpoint of OpenAI's kind on this computer, which writes down with what key it was asked, and what."""

    def __init__(self, port):
        self.asked = []
        asked = self.asked

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_POST(self):
                said = self.rfile.read(int(self.headers["Content-Length"])).decode()
                asked.append((self.headers.get("Authorization"), said))
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.send_header("Connection", "close")
                self.end_headers()
                for one in ({"choices": [{"delta": {"content": ANSWER}}]}, {"choices": [{"delta": {}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 9, "completion_tokens": 5}}):
                    self.wfile.write(f"data: {json.dumps(one)}\n\n".encode())
                self.wfile.write(b"data: [DONE]\n\n")

            def do_GET(self):
                body = b'{"data":[{"id":"lamp"}]}'
                self.send_response(200)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *_):
                pass

        threading.Thread(target=serve(Handler, port).serve_forever, daemon=True).start()


class Here(day_six.StandIn):
    """The app on this computer, with GitHub's names led here in a view of the disk of its own. Android's half of it is not there."""

    track = "neue-v"
    port = 443

    def __init__(self, out, program, tablet, trust):
        super().__init__(out, program, tempfile.mkdtemp(prefix="neue-update-app-"), "1.90.0", tablet)
        atexit.register(shutil.rmtree, self.folder, True)
        hosts = f"{out}/hosts"
        with open(hosts, "w") as to:
            to.write("127.0.0.1 localhost\n" + "".join(f"127.0.0.1 {name}\n" for name in NAMES) + "".join(f"127.0.0.2 {name}\n" for name in SHUT))
        with open(f"{out}/stand-in.sh", "w") as to:
            to.write(f'#!/bin/sh\nmount --bind {hosts} /etc/hosts && exec "{program}" "$@"\n')
        with open(f"{out}/alone.sh", "w") as to:
            to.write(f"#!/bin/sh\nexec unshare -m sh {out}/stand-in.sh \"$@\"\n")
        os.chmod(f"{out}/alone.sh", 0o755)
        self.program = f"{out}/alone.sh"
        for name in [name for name in os.environ if name.lower().endswith("_proxy")]:
            del os.environ[name]
        os.environ.update(NEUE_ASKS_GITHUB="1", SSL_CERT_FILE=trust)
        self.leave = False

    def front(self):
        begins = not (self.app and self.app.poll() is None)
        super().front()
        if begins:
            self.does(f"leave {'yes' if self.leave else 'no'}")

    def anew(self):
        if self.app:
            self.ended()
        shutil.rmtree(self.folder)
        # As Android gives them to an app before it runs.
        for name in ("files", "databases"):
            os.makedirs(f"{self.folder}/{name}")
        self.now, self.leave = "1.90.0", False

    def reads(self, path):
        try:
            with open(f"{self.folder}/{path}", "rb") as held:
                return held.read()
        except FileNotFoundError:
            return b""

    def writes(self, path, body):
        os.makedirs(os.path.dirname(f"{self.folder}/{path}"), exist_ok=True)
        with open(f"{self.folder}/{path}", "wb") as to:
            to.write(body)

    def takes_away(self, path):
        os.remove(f"{self.folder}/{path}")

    def there(self, folder):
        return sorted(os.listdir(f"{self.folder}/{folder}")) if os.path.isdir(f"{self.folder}/{folder}") else []

    def asks_leave(self):
        """Whether Android's page for the leave is up. Here the app is told that it was."""
        return True

    def gives_leave(self, given):
        self.leave = given
        self.does(f"leave {'yes' if given else 'no'}")

    def handed(self, seconds):
        """The file handed over, within so many seconds, or None."""
        end = time.time() + seconds
        while time.time() < end:
            said = self.does("handed")
            if said != "nothing":
                return said
            self.wait(0.5)
        return None

    def refuses(self):
        raise NotImplementedError

    def takes_it(self, version):
        """Android's part: the app ended with no word, and the newer one in its place."""
        self.ended()
        self.now = version

    def put_over(self, _, version):
        """The newer one put there from outside, with no word to the app: it is ended as it is."""
        self.takes_it(version)

    def put_away(self):
        self.does("handed")

    def types_at_once(self, one, words):
        l, t, r, b = one[2]
        self.tap((l + r) // 2, (t + b) // 2)
        self.types(words)

    def keeps_log(self):
        """What it said is beside its pictures already, and there is no log of a system's."""
        return None

    def keyboard(self, up, seconds=10):
        """A stand-in has none to look for."""
        return True

    def ends_typing(self):
        self.does("typed")

    def to_the_end(self):
        self.does("key end")


class Emulated(day_six.Emulator):
    track = "v"
    port = 8443

    def __init__(self, out, old, trust):
        super().__init__(out)
        self.old, self.data, self.feet = old, f"/data/data/{APP}", {}
        self.adb("root")
        self.adb("wait-for-device")
        self.wait(3)
        # Room for all of the walk: what a key's field said early on is looked for at the end.
        self.adb("logcat", "-G", "16M")
        # The walk types as a keyboard plugged in does; the soft one is to come up beside it, as it does for a finger.
        self.shell("settings put secure show_ime_with_hard_keyboard 1")
        self.trusts(trust)
        for there, here in ((443, self.port), (MODEL, MODEL)):
            if self.adb("reverse", f"tcp:{there}", f"tcp:{here}").strip() not in ("", str(there)):
                raise Gone(f"the emulator's {there} does not lead here")

    def trusts(self, trust):
        """GitHub's names lead here, and its made-up certificate is taken, on this emulator until it ends. From Android 14 on the certificates are
        in a place of their own (tools/android/rehearse-update.sh), in each program's own view of the disk: the one every app is born with. The
        system's old place is left as it is: by it the app's verifier knows an authority all the world trusts, and asks whether it took one back."""
        name = subprocess.run(["openssl", "x509", "-subject_hash_old", "-noout", "-in", trust], check=True, capture_output=True, text=True).stdout.strip()
        with tempfile.NamedTemporaryFile("w") as hosts:
            hosts.write("127.0.0.1 localhost\n" + "".join(f"127.0.0.1 {one}\n" for one in NAMES) + "".join(f"127.0.0.2 {one}\n" for one in SHUT))
            hosts.flush()
            self.adb("push", hosts.name, "/data/local/tmp/hosts")
        self.adb("push", trust, f"/data/local/tmp/{name}.0")
        held, at = "/data/local/tmp/certs", "/apex/com.android.conscrypt/cacerts"
        said = self.shell(f"""test -d {at} && mkdir -p {held} && mount -t tmpfs tmpfs {held} && cp {at}/* {held}/ && cp /data/local/tmp/{name}.0 {held}/ &&
            chown root:root {held}/* /data/local/tmp/hosts && chmod 755 {held} && chmod 644 {held}/* /data/local/tmp/hosts &&
            chcon u:object_r:system_file:s0 {held} {held}/* /data/local/tmp/hosts && mount -o bind /data/local/tmp/hosts /system/etc/hosts && mount --bind {held} {at} &&
            for z in $(pidof zygote zygote64); do nsenter --mount=/proc/$z/ns/mnt -- /system/bin/mount --bind {held} {at} || exit 1; done && echo trusted""")
        if "trusted" not in said:
            raise Gone(f"the emulator does not trust the made-up GitHub: {said.strip()[-400:]}")

    def words(self):
        """What stands on the screen, without what of the app lies under the system's own bar along its foot: a finger there is the bar's."""
        return [one for one in super().words() if (one[2][1] + one[2][3]) // 2 < self.foot()]

    def foot(self):
        """Where that bar begins, for the way the screen stands now."""
        size = self.size()
        if size not in self.feet:
            kinds = r"InsetsSource.*type=(?:ITYPE_)?(?:NAVIGATION_BAR|navigationBars)\b.*?frame=\[-?\d+,(\d+)\]\[(\d+),(\d+)\].*visible=true"
            bars = [int(top) for top, wide, _ in re.findall(kinds, self.shell("dumpsys window")) if int(top) > size[1] // 2 and int(wide) == size[0]]
            self.feet[size] = min(bars, default=size[1])
        return self.feet[size]

    def types_at_once(self, one, words):
        """A finger on `one`, and the keyboard with no moment between: the letters may come before Android has the input ready (B1431)."""
        l, t, r, b = one[2]
        self.shell(f"input tap {(l + r) // 2} {(t + b) // 2}; input text '{words.replace(' ', '%s')}'")

    def keeps_log(self):
        """The app's own lines of the system's log; and of the whole of it how many lines there are, how many are the text input's own classes'
        (rust/crates/neue-android/apk/build.gradle.kts takes those out), and which have the key that was typed; `adb` may write
        down what this script asks of it."""
        said = self.adb("logcat", "-d", "-v", "time").splitlines()
        lines = [line for line in said if re.search(r" [A-Z]/(Neue\w+|AndroidRuntime)\b", line)]
        with open(f"{self.out}/neue-log.txt", "w", encoding="utf-8") as to:
            to.write("\n".join(lines) + "\n")
        went = {line.split("a keyboard's go ")[1] for line in lines if "a keyboard's go " in line}
        return len(said), sum(bool(re.search(r" [A-Z]/gti\.", line)) for line in said), [line for line in said if KEY in line and "/adbd" not in line], went

    def anew(self):
        self.adb("uninstall", APP)
        put = self.adb("install", self.old)
        if "Success" not in put:
            raise Gone(f"the app was not installed: {put.strip()[-300:]}")
        for right in day_six.RIGHTS:
            self.shell(f"pm grant {APP} android.permission.{right}")

    def reads(self, path):
        return self.bytes(f"{self.data}/{path}") if self.shell(f"test -f '{self.data}/{path}' && echo there").strip() else b""

    def writes(self, path, body):
        at = f"{self.data}/{path}"
        with tempfile.NamedTemporaryFile() as held:
            held.write(body)
            held.flush()
            self.adb("push", held.name, "/data/local/tmp/made-up")
        # Each folder on the way to it is the app's own too.
        said = self.shell(f"o=$(stat -c %u:%g {self.data}); mkdir -p '{os.path.dirname(at)}' && cp /data/local/tmp/made-up '{at}' && chmod 600 '{at}' && "
                          f"chown -R $o {self.data}/files {self.data}/databases && restorecon -R {self.data} && echo laid")
        if "laid" not in said or self.reads(path) != body:
            raise Gone(f"{path} could not be laid: {said.strip()[-300:]}")

    def takes_away(self, path):
        self.shell(f"rm '{self.data}/{path}'")

    def there(self, folder):
        return sorted(self.shell(f"ls '{self.data}/{folder}' 2> /dev/null").split())

    def on_top(self):
        return (re.search(r"topResumedActivity=.*?(\S+)/\S+", self.shell("dumpsys activity activities")) or [None, ""])[1]

    def asks_leave(self):
        for _ in range(15):
            if "settings" in self.on_top():
                return True
            self.wait(1)
        return False

    def gives_leave(self, given):
        """On Android's page for it: the switch pressed, or not; then back to the app, as a person goes."""
        for _ in range(3 if given else 0):
            # Android's own word on it, for a finger may come before its page listens. It is a switch: it is asked for some seconds, since
            # a yes written down late would be taken back by the next finger.
            self.press("(?i)allow from this source", then=2)
            if any(self.has_leave() or self.wait(1) for _ in range(4)):
                break
        self.picture(f"leave-{'given' if given else 'refused'}")
        for _ in range(4):
            if self.on_top() == APP:
                return
            self.back()
            self.wait(2)
        raise Gone(f"{self.on_top()} is in front, and not the app")

    def has_leave(self):
        return "REQUEST_INSTALL_PACKAGES: allow" in self.shell(f"appops get {APP} REQUEST_INSTALL_PACKAGES")

    def handed(self, seconds):
        end = time.time() + seconds
        while time.time() < end:
            if "packageinstaller" in self.on_top():
                return "Android's installer"
            self.wait(1)
        return None

    def installs(self):
        """*Update* pressed on the installer's own page, by its words or by its button's name, since some give it no words that are read."""
        for _ in range(20):
            said = self.shell("rm -f /sdcard/six.xml; uiautomator dump /sdcard/six.xml > /dev/null 2>&1; cat /sdcard/six.xml 2> /dev/null")
            for node in re.findall(r"<node [^>]*>", said):
                if "packageinstaller" not in node or 'enabled="false"' in node:
                    continue
                if re.search(r'resource-id="(android:id/button1|[\w.]*:id/(ok_button|install_button))"', node) or re.search(r'text="(?i:update|install)"', node):
                    l, t, r, b = map(int, re.search(r'bounds="\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]"', node).groups())
                    if r > l and b > t:
                        self.tap((l + r) // 2, (t + b) // 2)
                        return
            self.wait(1.5)
        self.picture("no-button")
        raise Gone("the installer has no button to go on with")

    def takes_it(self, version):
        self.installs()
        for turn in range(1, 61):
            if self.version() == version:
                break
            self.wait(2)
            if turn % 5 == 0:
                self.installs_still()
        self.picture("android-has-installed")
        # Its own page finished and put away first: an app opened while it still works is closed again.
        self.wait(8)
        self.home()
        self.wait(2)

    def installs_still(self):
        """A finger may come before the installer's page listens. Where one look finds its *Update* there still, that very box is pressed again,
        and nothing else: the page goes on by itself, and the same button's next words are *Open* and *Done*."""
        said = self.shell("rm -f /sdcard/six.xml; uiautomator dump /sdcard/six.xml > /dev/null 2>&1; cat /sdcard/six.xml 2> /dev/null")
        for node in re.findall(r"<node [^>]*>", said):
            if re.search(r'package="[^"]*packageinstaller"', node) and 'enabled="false"' not in node and re.search(r' text="(?i:update|install)"', node):
                l, t, r, b = map(int, re.search(r'bounds="\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]"', node).groups())
                if r > l and b > t:
                    self.tap((l + r) // 2, (t + b) // 2)
                    return

    def put_away(self):
        for name in ("com.google.android.packageinstaller", "com.android.packageinstaller"):
            self.shell(f"am force-stop {name}")
        self.wait(1)

    def put_over(self, apk, version):
        self.shell(f"pkill -9 -f {APP}")
        put = self.adb("install", "-r", apk)
        if "Success" not in put or self.version() != version:
            raise Gone(f"adb could not put it over: {put.strip()[-200:]}")

    def refuses(self):
        """What Android says of an update it will not have, *Update* pressed where it asks first; None where it says nothing of the kind."""
        pressed = None
        for turn in range(40):
            words = [one for one, *_ in self.words()] if "packageinstaller" in self.on_top() else []
            said = next((one for one in words if re.search(r"(?i)conflict", one)), None)
            if said:
                self.picture("refused-by-android")
                return said
            if pressed is None and any(re.fullmatch("(?i)update|install", one) for one in words):
                self.picture("another-key")
                self.installs()
                pressed = turn
            elif pressed is not None and (turn - pressed) % 5 == 4:
                self.installs_still()
            self.wait(1.5)
        return None

    def keyboard(self, up, seconds=10):
        """Whether the soft keyboard has come up, or gone, within so many seconds, as Android itself says."""
        end = time.time() + seconds
        while True:
            said = re.search(r"mInputShown=(true|false)", self.shell("dumpsys input_method"))
            if said and (said[1] == "true") == up:
                return True
            if time.time() > end:
                return False
            self.wait(0.7)

    def ends_typing(self):
        """The keyboard put away by Back, as a person does, once: where none stands Back would close what is typed in, and one that stays up
        lies over what is looked for next, where a finger drawn over the page falls on it."""
        if self.keyboard(True, 3):
            self.back()
            if not self.keyboard(False):
                raise Gone("Back did not put the keyboard away")
            self.wait(1)

    def to_the_end(self):
        self.shell("input keyevent KEYCODE_MOVE_END")

    def types(self, words):
        # `input` takes a space by a name of its own, and the device's shell what stands in quotes as it is.
        self.shell(f"input text '{words.replace(' ', '%s')}'")


class Walk:
    def __init__(self, phone, github, model, args):
        self.phone, self.github, self.model, self.args, self.plant = phone, github, model, args, args.plant
        self.fell, self.untried, self.name, self.made = {}, 0, NAMED, False
        self.new = os.urandom(3_000_000) if phone.here else self.apk(args.new)
        self.other = os.urandom(3_000_000) if phone.here else self.apk(args.other)
        self.old_version, self.new_version = "1.90.0", "1.90.1"

    @staticmethod
    def apk(path):
        with open(path, "rb") as held:
            return held.read()

    def note(self, words):
        print(words, flush=True)
        with open(f"{self.args.out}/summary.md", "a", encoding="utf-8") as to:
            to.write(words + "\n")

    def held(self, number, right, words):
        if not right:
            self.fell.setdefault(number, []).append(words)
        self.note(f"- {number}: {words}" if right else f"- **{number} FELL: {words}**")
        return bool(right)

    def mistake(self):
        """The mistake is made now. What fell before it is not its doing, and a walk that fell already has found nothing."""
        self.made = not self.fell

    def skip(self, number, words):
        self.untried += 1
        self.note(f"- {number}, not tried here: {words}")

    # ---- what a person has, and what they do

    def opens(self):
        """The app brought to the front, and its page there."""
        phone = self.phone
        phone.front()
        for _ in range(4):
            if phone.sees("Builder|Download", 45):
                phone.wait(1)
                return
            if not phone.here and phone.on_top() != APP:
                phone.front()
        raise Gone(f"the app does not open; the screen has: {'; '.join(one[0] for one in phone.words())[:300]}")

    def begins(self):
        """The older one, new on the phone, with somebody's things in it."""
        phone, self.name = self.phone, NAMED
        self.github.offers(self.old_version, b"the one that is there")
        phone.anew()
        self.opens()
        phone.clear()
        phone.ended()
        self.lays()
        self.opens()
        phone.clear()
        self.types_a_key()
        phone.press("Builder")
        self.was = {path: phone.reads(f"files/{path}") for path in (GUIDE, REPLAY)}
        self.note(f"- begun: {phone.version()}, with a deck, a guide, a replay, a note, Auto save off, and a key typed in Ai's setup")

    def library(self, does):
        """`does` on the app's library, which is ended, and what stands there then."""
        phone, at = self.phone, "databases/kai_master_tool.db"
        with tempfile.TemporaryDirectory() as folder:
            for end in ("", "-wal", "-journal"):
                if body := phone.reads(at + end):
                    with open(f"{folder}/library.db{end}", "wb") as to:
                        to.write(body)
            library = sqlite3.connect(f"{folder}/library.db")
            library.execute("PRAGMA journal_mode = DELETE")
            with library:
                answer = does(library)
            library.close()
            with open(f"{folder}/library.db", "rb") as held:
                return answer, held.read()

    def lays(self):
        def rows(library):
            library.execute("INSERT INTO deckEntity(id, name, main, createdAtEpochMs, updatedAtEpochMs) VALUES (?, ?, ?, 1797304685000, 1797304685000)",
                            (DECK, NAMED, ",".join(map(str, CARDS))))
            for key, value in (("neue.ui", UI), ("neue.webs", WEBS)):
                library.execute("INSERT OR REPLACE INTO preferenceEntity(prefKey, prefValue) VALUES (?, ?)", (key, json.dumps(value)))

        _, body = self.library(rows)
        for end in ("-wal", "-shm", "-journal"):
            if self.phone.reads(f"databases/kai_master_tool.db{end}"):
                self.phone.takes_away(f"databases/kai_master_tool.db{end}")
        self.phone.writes("databases/kai_master_tool.db", body)
        for path, what in ((GUIDE, BOOK), (REPLAY, GAME)):
            self.phone.writes(f"files/{path}", json.dumps(what).encode())

    def deck(self):
        return self.library(lambda library: library.execute("SELECT name, main FROM deckEntity WHERE id = ?", (DECK,)).fetchone())[0]

    def field(self, name, words, stands=None):
        """`words` typed in the field `name` the moment it was tapped, and read there after it: `stands`, where it does not show them."""
        phone = self.phone
        one = phone.sees(name, 10)
        if not one:
            raise Gone(f"no field \"{name}\" on the screen")
        phone.types_at_once(one, words)
        # What is typed here comes as a keyboard's own keys, which a field takes with none on the screen: a person has only that one (B1447).
        if not phone.keyboard(True):
            raise Gone(f"a finger on \"{name}\" brought no keyboard")
        phone.wait(2)
        phone.ends_typing()
        if not phone.sees(stands or re.escape(words), 5):
            kept = [one[0] for one in phone.words() if one[1].endswith(("EditText", "TextInput", "PasswordInput"))]
            raise Gone(f"not all that was typed in \"{name}\" stands there; the fields have: {'; '.join(kept)[:200]}")

    def types_a_key(self):
        phone = self.phone
        phone.press("Settings")
        if phone.sees("Topics", 2):
            phone.press("Topics")
        if not phone.sees("Connections", 1):
            phone.press("Assistant")
        phone.press("Connections")
        if phone.sees("Done", 1):
            phone.press("Done")
        for name in ("Set up", "Next", "I have an API key", "Another provider"):
            # A step may be longer than the window: its button is drawn up into sight first, as a person does.
            phone.reaches(name)
            phone.press(name)
        for name, words, stands in (("Name, yours for this connection", "Paper Lamp", None), ("API address, up to /v1", f"http://127.0.0.1:{MODEL}/v1", None),
                                    ("Paste the key", KEY, "\u2022{%d}" % len(KEY))):
            phone.reaches(name)
            self.field(name, words, stands)
        phone.reaches("Try the key")
        phone.press("Try the key", then=3)
        phone.picture("key-taken")
        for _ in range(3):
            phone.reaches("Next|Start chatting")
            if phone.press("Next|Start chatting", 20)[0] == "Start chatting":
                break
        phone.wait(1)
        phone.clear()

    def half_done(self):
        """A deck renamed and not saved, a note and half a message written on."""
        phone = self.phone
        phone.press("Builder")
        phone.press(NAMED)
        phone.to_the_end()
        phone.types(" red")
        phone.ends_typing()
        phone.press("Format")
        phone.press("Room of lamps")
        phone.to_the_end()
        phone.types(" blue")
        phone.ends_typing()
        phone.press("Ai, .*")
        self.field("Ask Ai|Ask .*", "Half a question")
        # And once more in the same box, its keyboard put away.
        phone.press("Half a question")
        if not phone.keyboard(True):
            raise Gone("a finger on the message half written brought no keyboard back")
        phone.ends_typing()
        phone.picture("half-done")
        if phone.sees("Send", 1):
            phone.clear()
        phone.press("Builder")

    def offered(self, number):
        """The newer one offered as the app opens, and its page opened."""
        phone = self.phone
        self.github.sent.clear()
        phone.ended()
        self.opens()
        self.asks_for_it(number)

    def asks_for_it(self, number):
        phone = self.phone
        phone.press("Update( .*)?", 30, topmost=True)
        there = phone.sees(f"You have {re.escape(self.old_version)}.*", 5)
        phone.picture(f"{number}-offered")
        return self.held(number, there and phone.sees(f"Neue Master Tool {re.escape(self.new_version)}", 2), "the newer one is offered, over the older")

    def whole(self, number):
        """What the person had, read in the app itself."""
        phone = self.phone
        phone.press("Decks", then=2)
        self.held(number, phone.sees(re.escape(self.name) + "( .*)?", 5), f"Decks has \"{self.name}\"")
        phone.picture(f"{number}-decks")
        if self.held(number, phone.sees("Guide .*1 chapter", 2), "with its guide beside it"):
            phone.press("Guide .*1 chapter", then=3)
            if not phone.sees("01 Lessons", 1):
                phone.press("Contents")
            self.held(number, phone.sees("(01 )?Lessons", 3), "which opens, and has its chapter")
            phone.picture(f"{number}-guide")
            for _ in range(3):
                if phone.sees("Decks", 1) and phone.sees("New deck", 1):
                    break
                phone.back()
                phone.wait(1.5)
        if not phone.sees("Duel( .*)?", 1):
            phone.press("More", topmost=True)
            phone.reaches("Duel The .*")
        phone.press("Duel( The .*)?", then=2)
        phone.press("Replays")
        if self.held(number, phone.sees("The lamp duel", 5), "Replays has the duel that was kept"):
            phone.press("Watch", then=3)
            began = phone.sees("0 of 2", 5)
            phone.press("Play", then=6)
            self.held(number, began and phone.sees("2 of 2", 10), "which opens at its beginning, and plays to its end")
            phone.picture(f"{number}-replay")
        same = [path for path, body in self.was.items() if phone.reads(f"files/{path}") != body]
        self.held(number, not same, "both files are as they were" if not same else f"not as they were: {same}")
        phone.press("Builder")

    # ---- the numbers

    def four(self):
        """Cut off half way, gone on with, and not what was published in the end."""
        phone, github = self.phone, self.github
        wrong = bytearray(self.new)
        wrong[-1000] ^= 1
        wrong = bytes(wrong)
        github.offers(self.new_version, wrong, wrong if self.plant == 4 else self.new, len(wrong) * 6 // 10)
        self.offered(4)
        phone.press("Download", then=0.5)
        said = phone.sees("Download failed: .*", 60)
        phone.picture("4-cut-off")
        self.held(4, said, f"cut off, it says \"{said[0]}\"" if said else "cut off, it says nothing")
        self.held(4, not phone.handed(5) and self.apks() == [], "nothing of it is handed over, and it has not its name yet")
        if self.plant == 4:
            self.mistake()
        github.stops = None
        phone.press("Download", 20, then=0.5)
        said = phone.sees("Download failed: .*thrown away.*", 60)
        phone.picture("4-not-the-one")
        self.held(4, github.sent[:1] == [0] and len(github.sent) == 2 and github.sent[1] > 0, f"it goes on from where it was: {github.sent}")
        self.held(4, said, f"wrong, it says \"{said[0]}\"" if said else "wrong, it does not say so")
        self.held(4, not phone.handed(5) and self.apks() == [], "it is not handed over, and is thrown away")

    def apks(self):
        """What the app keeps under an update's own name, and what it has laid out for Android."""
        return [name for folder in ("files/updates", "cache/updates") for name in self.phone.there(folder) if name.endswith(".apk")]

    def three_six_five(self):
        """No leave yet; then a download that ends out of sight; and it is somebody else's."""
        phone, github, five = self.phone, self.github, self.plant == 5
        body = self.new if five else self.other
        github.offers(self.new_version, body)
        self.offered(3)
        phone.press("Download", then=1)
        if not self.held(3, self.fetched() and phone.asks_leave(), "fetched, and Android's page for the leave is opened"):
            return
        phone.wait(8)
        phone.gives_leave(False)
        said = phone.sees(".*Allow installing updates for Neue Master Tool, then press Download again.*", 5)
        phone.picture("3-refused")
        self.held(3, said, f"refused, and back a while later, it says \"{said[0]}\"" if said else "refused, it does not say what to do")
        if phone.here:
            phone.gives_leave(True)
        else:
            phone.press("Download", then=1)
            if not self.held(3, phone.asks_leave(), "pressed again, the page for it is opened again"):
                return
            phone.gives_leave(True)
        if self.plant == 3:
            self.mistake()
            phone.takes_away(f"files/updates/kai-master-tool-{self.new_version}.apk")
        phone.press("Download", then=1)
        self.held(3, phone.handed(60), "given, the update goes on to Android's installer")
        phone.picture("3-given")
        self.held(3, github.sent == [0], "nothing was fetched again" if github.sent == [0] else f"it was fetched again, from {github.sent}")
        if self.plant == 3:
            return
        phone.put_away()
        self.opens()
        # Out of sight as the last of it comes. The one that is there is taken away, so that it is fetched again.
        phone.takes_away(f"files/updates/kai-master-tool-{self.new_version}.apk")
        github.holds.clear()
        github.sent.clear()
        if not phone.sees("Download", 3):
            self.asks_for_it(6)
        phone.press("Download", then=3)
        phone.home()
        # Android lets an app open a page for some seconds after it was left: it comes once they are over.
        phone.wait(3 if phone.here else 15)
        github.holds.set()
        came = self.fetched()
        phone.wait(1 if phone.here else 4)
        if self.plant == 6:
            self.mistake()
            phone.ended()
        phone.front()
        self.held(6, came and phone.handed(30), "it came while the app was out of sight, and is handed over as the person comes back")
        phone.picture("6-back")
        if self.plant == 6:
            # Nothing was handed over, so there is nothing for Android to refuse.
            return
        if phone.here:
            return self.skip(5, "whose key it is signed with is Android's to look at")
        if five:
            self.mistake()
        said = phone.refuses()
        self.held(5, said and phone.version() == self.old_version, f"Android will not have it: \"{said}\"; the app is {phone.version()} as before" if said
                  else f"Android said nothing against it; the app is {phone.version()}")
        if five:
            return
        phone.put_away()
        self.opens()
        phone.clear()
        if phone.sees("Later", 1):
            phone.press("Later")
        self.whole(5)

    def fetched(self):
        """The whole of it here under its own name."""
        for _ in range(90):
            if any(name.endswith(".apk") for name in self.phone.there("files/updates")):
                return True
            self.phone.wait(1)
        return False

    def one_two(self):
        """The right one, with three things half done as it is pressed."""
        phone, github = self.phone, self.github
        github.offers(self.new_version, self.new)
        github.sent.clear()
        phone.ended()
        self.opens()
        phone.gives_leave(True) if phone.here else phone.shell(f"appops set {APP} REQUEST_INSTALL_PACKAGES allow")
        self.half_done()
        # Saved already it would prove nothing. What is written is looked at in a copy, so the app may go on.
        if self.deck() != (NAMED, ",".join(map(str, CARDS))):
            raise Gone(f"the deck was saved before the update was pressed: {self.deck()}")
        since = self.since()
        if self.plant == 2:
            self.mistake()
            phone.put_over(self.args.new, self.new_version)
        else:
            self.asks_for_it(1)
            phone.press("Download", then=1)
            if not self.held(1, phone.handed(120), "fetched, checked and handed to Android's installer"):
                return
            phone.takes_it(self.new_version)
        if self.plant == 1:
            self.mistake()
            phone.takes_away(f"files/{GUIDE}")
        self.name = f"{NAMED} red"
        self.held(1, phone.version() == self.new_version and self.since() == since and (phone.here or since), f"{self.old_version} is now {phone.version()}, put over it and not in its place")
        self.opens()
        phone.picture("1-opened")
        phone.wait(2)
        self.after_it()

    def since(self):
        return None if self.phone.here else (re.search(r"firstInstallTime=(.*)", self.phone.shell(f"dumpsys package {APP}")) or [None, None])[1]

    def after_it(self):
        phone = self.phone
        # Ai's box first, as a person finds it: the panel opened where the app did not open with it.
        if not phone.sees("Send", 2):
            phone.press("Ai, .*")
        there = phone.sees("Half a question", 8)
        phone.picture("2-ais-box")
        self.held(2, there, "half the message to Ai is in its box")
        if not there:
            self.field("Ask Ai|Ask .*", "A question")
        self.model.asked.clear()
        phone.press("Send", then=4)
        said = phone.sees(f".*{re.escape(ANSWER)}.*", 40)
        phone.picture("1-the-key")
        keys = {key for key, _ in self.model.asked}
        self.held(1, said and keys == {f"Bearer {KEY}"}, "the key is read: Ai answers, asked with it" if keys == {f"Bearer {KEY}"} else "Ai was not asked with the key")
        phone.clear()
        name = phone.press("Format") and phone.sees("Room of lamps blue", 8)
        phone.picture("2-the-note")
        self.held(2, name, "the note has what was written last")
        row = self.deck()
        self.held(2, row == (self.name, ",".join(map(str, CARDS))), f"the deck is saved by its new name, with its cards: {row}")
        if row and row[0] != self.name:
            self.name = row[0]
        self.whole(1)
        if not phone.here:
            crashed = phone.adb("logcat", "-d", "-b", "crash")
            self.held(1, APP not in crashed, "nothing crashed" if APP not in crashed else f"it crashed: {crashed[:300]}")

    def goes(self):
        parts = {None: (self.four, self.three_six_five, self.one_two), 1: (self.one_two,), 2: (self.one_two,), 3: (self.three_six_five,), 4: (self.four,),
                 5: (self.three_six_five,), 6: (self.three_six_five,)}[self.plant]
        try:
            self.begins()
            for does in parts:
                self.note(f"\n### {(does.__doc__ or '').strip()}")
                does()
        except (Gone, OSError, subprocess.TimeoutExpired) as why:
            self.fell.setdefault("the walk", []).append(str(why))
            self.note(f"- **it could not go on: {why}**")
            self.phone.picture("stopped")
            self.note(self.phone.stands())
        if log := self.phone.keeps_log():
            lines, theirs, keys, went = log
            tags = sorted({re.sub(r"\(.*", "", line[19:]).strip() for line in keys})
            self.held("the log", lines > 1000 and not theirs and not keys,
                      f"in {lines} lines of the device's log, {theirs} are the text input's own and {len(keys)} have the key that was typed{': ' + ', '.join(tags) if tags else ''}")
            # Else the letters that stood were no proof of anything but that the input method left them alone (B1431).
            self.held("the log", went == {"straight to the page"}, f"a keyboard's letters went {' and '.join(sorted(went)) or 'nobody knows how'}")
        if self.plant:
            right = self.made and set(self.fell) == {self.plant}
            self.note(f"\nMistake {self.plant} was {'made' if self.made else 'to be made'}, and {'number ' + str(self.plant) + ' fell, and no other' if right else ('' if self.made else 'only after something else fell, or not at all: ') + 'what fell is ' + str(sorted(map(str, self.fell)))}.")
            return right
        self.note(f"\n{sum(map(len, self.fell.values()))} fell, {self.untried} not tried.")
        return not self.fell


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("out")
    for name in ("--old", "--new", "--other", "--here"):
        p.add_argument(name)
    p.add_argument("--tablet", action="store_true", help="with --here: a tablet lying down, and not a phone")
    p.add_argument("--plant", type=int, choices=range(1, 7))
    args = p.parse_args()
    if bool(args.here) == bool(args.old and args.new and args.other):
        p.error("--here, or --old, --new and --other")
    args.out = os.path.abspath(args.out)
    os.makedirs(args.out, exist_ok=True)
    of = Here if args.here else Emulated
    if not args.here:
        # Asked before anything is made or served.
        guard = subprocess.run(["bash", f"{ROOT}/tools/android/emulator-only.sh"], stdout=subprocess.PIPE, text=True)
        if guard.returncode:
            sys.exit(2)
        os.environ["ANDROID_SERIAL"] = guard.stdout.strip()
    made = tempfile.mkdtemp(prefix="neue-update-github-")
    atexit.register(shutil.rmtree, made, True)
    github = GitHub(made, of.port, of.track)
    model = Model(MODEL)
    phone = Here(args.out, os.path.abspath(args.here), args.tablet, github.trust) if args.here else Emulated(args.out, args.old, github.trust)
    walk = Walk(phone, github, model, args)
    shape = "x".join(map(str, phone.size()))
    walk.note(f"## The app updating itself, on {'this computer' if phone.here else 'Android ' + phone.shell('getprop ro.build.version.release').strip()}, {shape}"
              + (f", with mistake {args.plant} made" if args.plant else ""))
    sys.exit(0 if walk.goes() else 1)


if __name__ == "__main__":
    main()
