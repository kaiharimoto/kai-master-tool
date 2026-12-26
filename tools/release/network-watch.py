#!/usr/bin/env python3
"""What the app asks of the network before the person has said yes to anything.

    tools/release/network-watch.py [--home <folder>] [--seconds 90] [--out <folder>] [--java] -- <the app and its arguments>

The app is started in a network of its own, where every name is this computer: nothing leaves. Every request is written down and answered
with made-up cards and one grey picture, so the app goes on as it would. Nobody touches the app: a new folder stands at the first question of the
setup. Anything asked that is not in ALLOWED below fails, and so does a request with a body, a header or a word after its "?" that is not
there, or the computer's name, the person's or their folder's. So does a run in which too little was asked: then the watch saw nothing.
network-watch-try.py holds this program to that, fault by fault.

--home is a folder kept from another run (a new one is made otherwise), --java gives a Java app the made-up certificate, and --out keeps
the requests (requests.jsonl), the app's own words and a picture of its window. docs/release/privacy.md tells people what is in ALLOWED: change both
or neither.

Needs Linux, root or sudo, Xvfb, openbox, strace, openssl and iproute2; ImageMagick for the picture; keytool for --java.
"""
import argparse, collections, http.server, json, os, pathlib, re, shutil, signal, socket, socketserver, ssl, struct, subprocess, sys, tempfile, threading, time
import urllib.parse
import zlib

HERE = "10.9.9.1"
PERSON, COMPUTER, MACHINE = "watched-person", "watched-computer", "5ec0de5ec0de5ec0de5ec0de5ec0de5e"

NEWER = "99.0.0"
LISTS = {region: [f"January 2026 Lists ({region})", f"July 2025 Lists ({region})"] for region in ("TCG", "OCG")}
MORE = "more"
LAST = "the-watch-s-own-last-look"

# Who, what (the path), what may stand after its "?" and as what, and for what. Every one is a GET, over TLS. What is not here is refused.
ALLOWED = [
    ("db.ygoprodeck.com", r"/api/v7/checkDBVer\.php", {}, "the list of cards, its version"),
    ("db.ygoprodeck.com", r"/api/v7/cardinfo\.php", {"misc": "yes", "format": "genesys"}, "the list of cards"),
    ("images.ygoprodeck.com", r"/images/cards_small/\d+\.jpg", {}, "a small picture of a card on screen"),
    ("yugipedia.com", r"/api\.php", {
        "action": "query", "format": "json", "list": "categorymembers", "cmtitle": r"Category:(TCG|OCG)[A-Za-z_ &]+", "cmnamespace": "0", "cmlimit": "500",
        "cmprop": "title", "cmcontinue": MORE, "prop": "revisions", "rvprop": "content",
        "titles": "|".join(re.escape(title.replace(" ", mark)) for titles in LISTS.values() for title in titles for mark in " _"),
    }, "where cards were printed, and the banlists"),
    ("api.github.com", r"/repos/kaiharimoto/kai-master-tool/(releases|git/matching-refs/tags/neue-(rs-)?v)", {"per_page": r"\d{1,3}"}, "a newer version"),
    ("api.github.com", rf"/repos/kaiharimoto/kai-master-tool/releases/tags/neue-(rs-)?v{re.escape(NEWER)}", {}, "what is new in it"),
]
SEVERAL = {"titles"}  # one or more of them, with a bar between
# Each header, and all it may say.
HEADERS = {
    "host": r"[a-z0-9.]+(:443)?", "accept": r"\*/\*|(application/(vnd\.github\+)?json,?)+", "accept-encoding": r"[a-z, ]+", "accept-charset": "UTF-8",
    "connection": "(?i:keep-alive|close)", "x-github-api-version": r"[0-9-]{10}", "content-length": "0",
    "user-agent": r"ktor-client|neue-preview|NeueMasterTool(/\d+\.\d+\.\d+( \(Yu-Gi-Oh! deck builder; https://github\.com/kaiharimoto/kai-master-tool\))?)?",
}

FIRST = 900000001
CARDS = {"data": [{
    "id": n, "name": f"Made-up Card {n - FIRST + 1}", "type": "Effect Monster", "frameType": "effect", "desc": "A made-up card.",
    "atk": 1000, "def": 1000, "level": 4, "race": "Warrior", "attribute": "LIGHT",
    "card_images": [{"id": n, "image_url": f"https://images.ygoprodeck.com/images/cards/{n}.jpg",
                     "image_url_small": f"https://images.ygoprodeck.com/images/cards_small/{n}.jpg"}],
    "misc_info": [{"formats": ["TCG", "OCG"], "tcg_date": "2020-01-01", "ocg_date": "2020-01-01"}],
} for n in range(FIRST, FIRST + 2000)]}


def picture(wide=168, high=246):
    """A grey PNG: both apps go by what is in a picture and not by its name."""
    def part(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    rows = b"".join(b"\0" + b"\x90" * wide for _ in range(high))
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", wide, high, 8, 0, 0, 0, 0)) + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b"")


def yugipedia(path):
    """What Yugipedia would say: its answers in two parts, and lists of the shape it keeps, so that what follows a good answer is watched too."""
    ask = {k: v[0] for k, v in urllib.parse.parse_qs(path.partition("?")[2]).items()}
    region = "OCG" if "OCG" in ask.get("cmtitle", "") else "TCG"
    if "titles" in ask:
        def page(title):
            of = "OCG" if "OCG" in title else "TCG"
            start, end = ("January 1, 2026", "") if "2026" in title else ("July 1, 2025", "December 31, 2025")
            text = f"{{{{Limitation list\n| start_date = {start}\n| end_date = {end}\n| medium = {of}\n| format = Advanced Format\n| forbidden =\nMade-up Card 1\n| limited =\nMade-up Card 2\n}}}}"
            return {"title": title, "revisions": [{"*": text}]}
        return {"query": {"pages": {str(n): page(title.replace("_", " ")) for n, title in enumerate(ask["titles"].split("|"), 1)}}}
    titles = LISTS[region] if "Lists" in ask.get("cmtitle", "") else [card["name"] for card in CARDS["data"]]
    half = len(titles) // 2
    part = titles[half:] if "cmcontinue" in ask else titles[:half]
    said = {"query": {"categorymembers": [{"ns": 0, "title": title} for title in part]}}
    return said if "cmcontinue" in ask else {"continue": {"cmcontinue": MORE, "continue": "-||"}, **said}


def release(track):
    """A newer version than any: the app may say that it is there, and fetches it only at a press."""
    files = [f"neue-master-tool-{NEWER}{end}" for end in ("-arm64.dmg", "-x64.dmg", ".deb", ".msi")]
    at = f"https://github.com/kaiharimoto/kai-master-tool/releases/download/{track}{NEWER}"
    return {"tag_name": track + NEWER, "name": f"Neue Master Tool {NEWER}", "body": "Made up.", "draft": False, "prerelease": True, "published_at": "2026-12-01T00:00:00Z",
            "html_url": f"https://github.com/kaiharimoto/kai-master-tool/releases/tag/{track}{NEWER}",
            "assets": [{"name": name, "size": 1000, "state": "uploaded", "digest": "sha256:" + "0" * 64, "browser_download_url": f"{at}/{name}"} for name in files]}


def github(path):
    track = "neue-rs-v" if "neue-rs-v" in path else "neue-v"
    if "matching-refs" in path:
        return [{"ref": f"refs/tags/{track}{NEWER}"}]
    return release(track) if "/releases/tags/" in path else [release(track)]


class Watch:
    def __init__(self, out):
        self.file, self.lock, self.asked = open(out / "requests.jsonl", "w"), threading.Lock(), []
        self.here = threading.local()  # what this connection has been: a thread each

    def say(self, **what):
        self.here.asked = True
        with self.lock:
            self.asked.append(what)
            # What is kept may be shown to anybody: of a header nobody expected its name is enough, and of a body its size.
            kept = {k: v for k, v in what.items() if k != "body"}
            if "headers" in kept:
                kept["headers"] = {k: v if k in HEADERS else "(not kept)" for k, v in kept["headers"].items()}
            self.file.write(json.dumps(kept) + "\n")
            self.file.flush()


def names(watch):
    """Answers every name with this computer (an address of the old kind; the new kind gets none)."""
    door = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    door.bind((HERE, 53))
    while True:
        ask, who = door.recvfrom(4096)
        try:
            answer = named(watch, ask)
        except (IndexError, struct.error):
            watch.say(refused="a packet to the names' door that asks for no name")
            continue
        door.sendto(answer, who)


def named(watch, ask):
    at, parts = 12, []
    while ask[at]:
        parts.append(ask[at + 1:at + 1 + ask[at]].decode("ascii", "replace"))
        at += 1 + ask[at]
    kind = struct.unpack(">H", ask[at + 1:at + 3])[0]
    watch.say(name=".".join(parts).lower(), kind=kind, more=struct.unpack(">H", ask[4:6])[0] != 1)
    answer = ask[:2] + b"\x81\x80" + struct.pack(">HHHH", 1, int(kind == 1), 0, 0) + ask[12:at + 5]
    return answer + b"\xc0\x0c" + struct.pack(">HHIH", 1, 1, 60, 4) + socket.inet_aton(HERE) if kind == 1 else answer


def web(watch, grey):
    class Answers(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def any(self):
            host = (self.headers.get("host") or "").split(":")[0].lower()
            size = int(self.headers.get("content-length") or 0)
            body = self.rfile.read(size) if size else b""
            watch.say(method=self.command, safe=isinstance(self.connection, ssl.SSLSocket), host=host, greeting=getattr(watch.here, "name", ""), path=self.path, headers={k.lower(): v for k, v in self.headers.items()},
                      body=body[:2000].decode("utf-8", "replace"), size=len(body))
            path = self.path.split("?")[0]
            if path.endswith("checkDBVer.php"):
                self.give(200, "application/json", b'[{"database_version":"1.0","last_update":"2026-01-01 00:00:00"}]')
            elif path.endswith("cardinfo.php"):
                self.give(200, "application/json", json.dumps(CARDS).encode())
            elif path.startswith("/repos/"):
                self.give(200, "application/json", json.dumps(github(path)).encode())
            elif host == "yugipedia.com" and path == "/api.php":
                self.give(200, "application/json", json.dumps(yugipedia(self.path)).encode())
            elif path.endswith(".jpg"):
                self.give(200, "image/jpeg", grey)
            else:
                self.give(404, "text/plain", b"no")

        do_GET = do_POST = do_PUT = do_HEAD = do_DELETE = do_PATCH = do_OPTIONS = do_PROPFIND = any

        def give(self, code, kind, body):
            self.send_response(code)
            self.send_header("content-type", kind)
            self.send_header("content-length", str(len(body)))
            self.end_headers()
            if self.command != "HEAD":
                self.wfile.write(body)

        def send_error(self, code, message=None, explain=None):
            # What this server has no answer for was asked all the same.
            watch.say(refused=f"{code} {message or explain or 'not HTTP'}: {self.raw_requestline[:80]!r}")
            super().send_error(code, message, explain)

        def log_message(self, *_):
            pass

    return Answers


class Server(http.server.ThreadingHTTPServer):
    request_queue_size = 128

    def server_bind(self):
        socketserver.TCPServer.server_bind(self)  # without looking its own name up, which would stand among what the app asked

    def __init__(self, at, answers, watch):
        super().__init__(at, answers)
        self.watch = watch

    def handle_error(self, *_):
        wrong = sys.exc_info()[1]
        # A client that hangs up after it asked is no fault. One that breaks off before may not trust the made-up authority: after the
        # greeting that is all there is to see of it.
        if not isinstance(wrong, (ConnectionError, ssl.SSLEOFError, ssl.SSLZeroReturnError)) or not getattr(self.watch.here, "asked", False):
            self.watch.say(refused=f"{getattr(self.watch.here, 'name', '')} {wrong!r}".strip())


class Safe(Server):
    """HTTPS for any name asked: a certificate is made for each, by an authority made for this run."""
    def __init__(self, at, answers, keys, watch):
        super().__init__(at, answers, watch)
        self.keys, self.made, self.lock = keys, {}, threading.Lock()
        run("openssl", "genrsa", "-out", keys / "one.key", "2048")
        self.base = self.context("unnamed.invalid")
        for host in sorted({one[0] for one in ALLOWED}):
            self.context(host)  # before anybody waits for it
        self.base.sni_callback = self.named

    def context(self, name):
        with self.lock:
            if name not in self.made:
                safe = re.sub(r"[^a-z0-9.-]", "_", name)
                one = self.keys / safe
                run("openssl", "req", "-new", "-key", self.keys / "one.key", "-out", f"{one}.csr", "-subj", "/CN=watched")
                pathlib.Path(f"{one}.ext").write_text(f"subjectAltName=DNS:{safe}\nbasicConstraints=CA:FALSE\nsubjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid\n")
                run("openssl", "x509", "-req", "-in", f"{one}.csr", "-CA", self.keys / "ca.pem", "-CAkey", self.keys / "ca.key", "-CAcreateserial",
                    "-days", "2", "-sha256", "-extfile", f"{one}.ext", "-out", f"{one}.pem")
                made = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
                made.load_cert_chain(f"{one}.pem", self.keys / "one.key")
                made.set_alpn_protocols(["http/1.1"])
                self.made[name] = made
            return self.made[name]

    def named(self, link, name, _):
        self.watch.here.name = (name or "").lower()
        if name:
            link.context = self.context(name.lower())

    def finish_request(self, request, client):
        self.watch.here.name = ""
        try:
            safe = self.base.wrap_socket(request, server_side=True)
        except (ssl.SSLEOFError, ConnectionError):
            self.watch.say(left=self.watch.here.name)  # hung up before it asked for anything: a picture no longer wanted
            return
        except (ssl.SSLError, OSError) as wrong:
            # A program that does not trust the made-up authority says so: what it wanted is not known, so it is not passed over.
            self.watch.say(refused=f"{self.watch.here.name}: {wrong}")
            return
        super().finish_request(safe, client)
        if not getattr(self.watch.here, "asked", False):
            self.watch.say(left=self.watch.here.name)


def run(*what):
    subprocess.run([str(w) for w in what], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def connections(trace):
    """Where the app itself tried to go, by the system's own account: what went round the names and the two doors above."""
    gone = collections.Counter()
    for line in open(trace, errors="replace"):
        if "io_uring_setup(" in line:
            gone["a way this watch cannot follow (io_uring)"] += 1
        # An address is written with its port before it, once for each message of a call that sends several.
        for port, to in re.findall(r'sin6?_port=htons\((\d+)\).*?"([0-9a-fA-F.:]+)"', line):
            to, kind = to.removeprefix("::ffff:"), "UDP" if "<UDP" in line else "TCP"
            if not (to.startswith("127.") or to == "::1" or to == HERE and (kind, port) in (("UDP", "53"), ("TCP", "80"), ("TCP", "443"))):
                gone[f"{to} {kind} port {port}"] += 1
    return gone


def inside(asked):
    out = pathlib.Path(asked.out)
    keys = pathlib.Path(tempfile.mkdtemp(prefix="network-watch-"))
    run("ip", "link", "set", "lo", "up")
    run("ip", "addr", "add", f"{HERE}/24", "dev", "lo")
    run("ip", "route", "add", "local", "default", "dev", "lo")
    # The computer's own services have a network of their own: nothing here can ask them to go for it.
    run("mount", "-t", "tmpfs", "tmpfs", "/run")
    socket.sethostname(COMPUTER)
    home = pathlib.Path(asked.home).resolve()
    people = [line for line in pathlib.Path("/etc/passwd").read_text().splitlines() if line.split(":")[2:3] != ["0"]]
    for file, words in (("resolv.conf", f"nameserver {HERE}"), ("nsswitch.conf", "passwd: files\nhosts: files dns"), ("machine-id", MACHINE), ("hostname", COMPUTER),
                        ("passwd", "\n".join([f"{PERSON}:x:0:0:{PERSON}:{home}:/bin/bash", *people]))):
        (keys / file).write_text(words + "\n")
        over = pathlib.Path(f"/etc/{file}").resolve()
        if not over.exists():
            if not str(over).startswith("/run/"):
                continue
            over.parent.mkdir(parents=True, exist_ok=True)
            over.touch()
        run("mount", "--bind", keys / file, over)
    run("openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=Network watch", "-addext", "keyUsage=critical,keyCertSign,cRLSign", "-keyout", keys / "ca.key", "-out", keys / "ca.pem")
    roots = keys / "roots.pem"
    system = pathlib.Path("/etc/ssl/certs/ca-certificates.crt")
    roots.write_bytes((system.read_bytes() if system.exists() else b"") + (keys / "ca.pem").read_bytes())

    watch, grey = Watch(out), picture()
    answers = web(watch, grey)
    threading.Thread(target=names, args=(watch,), daemon=True).start()
    threading.Thread(target=Server((HERE, 80), answers, watch).serve_forever, daemon=True).start()
    threading.Thread(target=Safe((HERE, 443), answers, keys, watch).serve_forever, daemon=True).start()

    env = {k: v for k, v in os.environ.items() if k.lower() not in ("http_proxy", "https_proxy", "all_proxy", "no_proxy", "java_tool_options", "xdg_data_home", "xdg_config_home", "xdg_cache_home", "xdg_runtime_dir",
                                                                         "dbus_session_bus_address") and not k.startswith("SUDO_")}
    # HOME alone is not enough: the app that ships asks the system whose home it is, as Java does, and would open another folder.
    env.update(XDG_DATA_HOME=str(home / ".local/share"), XDG_CONFIG_HOME=str(home / ".config"), HOME=str(home), USER=PERSON, LOGNAME=PERSON, HOSTNAME=COMPUTER, SSL_CERT_FILE=str(roots), DISPLAY=f":{200 + os.getpid() % 300}")
    if asked.java:
        run("keytool", "-importcert", "-noprompt", "-alias", "watch", "-file", keys / "ca.pem", "-keystore", keys / "trust.p12", "-storetype", "PKCS12", "-storepass", "changeit")
        env["JAVA_TOOL_OPTIONS"] = f"-Duser.home={home} -Djavax.net.ssl.trustStore={keys}/trust.p12 -Djavax.net.ssl.trustStorePassword=changeit -Dskiko.renderApi=SOFTWARE"
    quiet = {"stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL, "env": env}
    screen = subprocess.Popen(["Xvfb", env["DISPLAY"], "-screen", "0", "1600x900x24", "-nolisten", "tcp"], **quiet)
    time.sleep(2)
    desk = subprocess.Popen(["openbox"], **quiet)
    began = time.time()
    with open(out / "app.txt", "w") as words:
        app = subprocess.Popen(["strace", "-f", "-qq", "-yy", "-v", "-s", "0", "-e", "trace=connect,sendto,sendmsg,sendmmsg,io_uring_setup", "-o", str(out / "connections.txt"), *asked.app],
                               stdout=words, stderr=subprocess.STDOUT, env=env, start_new_session=True)
        # The time is counted from when it has asked for all it owes, so that a slow machine is no fault; and not without end.
        until = began + 3 * asked.seconds
        while app.poll() is None and time.time() < until:
            time.sleep(0.5)
            if until == began + 3 * asked.seconds and not owed(asked.new) - {what for one in list(watch.asked) if (what := entry(one)[3])}:
                until = min(until, time.time() + asked.seconds)
        lived = app.poll() is None
        if lived and shutil.which("import"):
            subprocess.run(["import", "-window", "root", str(out / "window.png")], timeout=30, **quiet)
        if lived:
            os.killpg(app.pid, signal.SIGTERM)
            try:
                app.wait(10)
            except subprocess.TimeoutExpired:
                os.killpg(app.pid, signal.SIGKILL)
                app.wait()
    # A name of its own, looked up at the end: had the names' door closed on the way, what was looked up after would not be here.
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as door:
        door.settimeout(5)
        door.sendto(struct.pack(">HHHHHH", 1, 256, 1, 0, 0, 0) + bytes([len(LAST)]) + LAST.encode() + b"\0" + struct.pack(">HH", 1, 1), (HERE, 53))
        try:
            door.recvfrom(512)
        except OSError:
            pass
    for one in (desk, screen):
        one.terminate()
        one.wait()
    shutil.rmtree(keys, ignore_errors=True)
    sys.exit(judged(watch.asked, connections(out / "connections.txt"), lived, asked))


def entry(one):
    """The line of ALLOWED that `one` is asked by, or four times nothing."""
    path = one.get("path", "").partition("?")[0]
    here = one.get("method") == "GET" and one["safe"]
    return next((a for a in ALLOWED if a[0] == one["host"] and re.fullmatch(a[1], path)), (None,) * 4) if here else (None,) * 4


def owed(new):
    """What a run must have seen to say anything. Of a new folder all of these are asked, and the list of cards is kept."""
    return {"a newer version"} | ({"the list of cards, its version", "the list of cards", "where cards were printed, and the banlists"} if new else set())


def judged(asked, gone, lived, about):
    told, wrong = collections.Counter(), collections.Counter()
    hosts, seen = {one[0] for one in ALLOWED}, set()
    home = pathlib.Path(about.home).resolve()
    if not any(one.get("name") == LAST for one in asked):
        wrong["the names' door had closed: this watch saw too little"] += 1
    for one in asked:
        if one.get("name") == LAST:
            continue
        if "name" in one:
            if one["name"] not in hosts:
                wrong[f"the name {one['name']} was looked up"] += 1
            elif one["kind"] not in (1, 28, 65) or one["more"]:
                wrong[f"the name {one['name']} was looked up for something else than its address ({one['kind']})"] += 1
            continue
        if "left" in one:
            (told if one["left"] in hosts else wrong)[f"{one['left'] or 'no name'}, hung up before asking"] += 1
            continue
        if "refused" in one:
            wrong[f"a request nobody could read: {one['refused']}"] += 1
            continue
        path, after = one["path"].partition("?")[::2]
        what = f"{one['method']} {one['host']}{re.sub(r'[0-9]{6,}', 'N', path)}"
        found = entry(one)
        if found[3] is None:
            wrong[what if one["safe"] else what + ", not over TLS"] += 1
            continue
        told[f"{what}  ({found[3]})"] += 1
        # The greeting's name goes over the net in the clear, before anything else is said.
        if one["greeting"] != one["host"]:
            wrong[f"{what} greeted {one['greeting'] or 'nobody'}"] += 1
        seen.add(found[3])
        if one["size"]:
            wrong[f"{what} carried {one['size']} bytes"] += 1
        for name, said in urllib.parse.parse_qsl(after, keep_blank_values=True):
            if not all(re.fullmatch(found[2].get(name, "(?!)"), part) for part in (said.split("|") if name in SEVERAL else [said])):
                wrong[f"{what} asked with {name}={said[:60]}"] += 1
        for name, said in sorted(one["headers"].items()):
            if not re.fullmatch(HEADERS.get(name, "(?!)"), said):
                wrong[f"{what} said {name}" + (f": {said[:80]}" if name in HEADERS else "")] += 1
        said = urllib.parse.unquote_plus(json.dumps(one)).lower()
        for word in (PERSON, COMPUTER, MACHINE, str(home).lower()):
            if word in said:
                wrong[f"{what} named the person, their computer or their folder"] += 1
    for to, times in gone.items():
        wrong[f"went to {to}"] += times
    if not lived:
        wrong["the app ended by itself"] += 1
    for one in sorted(owed(about.new) - seen):
        wrong[f"never asked for {one}: this watch saw too little"] += 1
    if about.new and not any(CARDS["data"][-1]["name"].encode() in file.read_bytes() for file in home.rglob("*") if file.is_file() and not file.is_symlink()):
        wrong["the list of cards was not kept: this watch saw too little"] += 1
    print(f"In {about.seconds} s, with nobody's yes:")
    for what, times in told.items():
        print(f"  {times:5}  {what}")
    for what, times in wrong.items():
        print(f"  WRONG  {what}, {times} times")
    print("Nothing else was asked." if not wrong else "Something was asked, or said, that no one had said yes to, or too little was seen.")
    return 1 if wrong else 0


def main():
    read = argparse.ArgumentParser(usage=__doc__.split("\n\n")[1].strip())
    read.add_argument("--home")
    read.add_argument("--seconds", type=int, default=90)
    read.add_argument("--out", default="network-watch")
    read.add_argument("--java", action="store_true")
    read.add_argument("--new", action="store_true", help=argparse.SUPPRESS)
    read.add_argument("--inside", action="store_true", help=argparse.SUPPRESS)
    read.add_argument("app", nargs="+")
    asked = read.parse_args()
    if asked.inside:
        inside(asked)
    out = pathlib.Path(asked.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    asked.new = asked.home is None
    home = pathlib.Path(asked.home).resolve() if asked.home else pathlib.Path(tempfile.mkdtemp(prefix="home-", dir=out)) / PERSON
    home.mkdir(exist_ok=True)
    root = [] if os.geteuid() == 0 else ["sudo", "--preserve-env=PATH"]
    again = [*root, "unshare", "--net", "--mount", "--uts", "--", sys.executable, os.path.abspath(__file__), "--inside", "--home", str(home),
             "--out", str(out), "--seconds", str(asked.seconds), *(["--java"] if asked.java else []), *(["--new"] if asked.new else []), "--", *asked.app]
    sys.exit(subprocess.run(again).returncode)


if __name__ == "__main__":
    main()
