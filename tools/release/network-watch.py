#!/usr/bin/env python3
"""What the app asks of the network before the person has said yes to anything.

    tools/release/network-watch.py [--home <folder>] [--seconds 90] [--out <folder>] [--java] -- <the app and its arguments>

The app is started in a network of its own, where every name is this computer: nothing leaves. Every request is written down and answered
with made-up cards and one grey picture, so the app goes on as it would. Nobody touches the app: a new folder stands at the first question of the
setup. Anything asked that is not in ALLOWED below fails, and so does a request with a body, a login, a cookie or a word of the
computer's name, the person's or their folder's. So does a run in which the list of cards was not asked for: then the watch saw nothing.

--home is a folder kept from another run (a new one is made otherwise), --java gives a Java app the made-up certificate, and --out keeps
the requests (requests.jsonl), the app's own words and a picture of its window. docs/release/privacy.md tells people what is in ALLOWED: change both
or neither.

Needs Linux, root or sudo, Xvfb, openbox, strace, openssl and iproute2; ImageMagick for the picture; keytool for --java.
"""
import argparse, collections, http.server, json, os, pathlib, re, shutil, signal, socket, socketserver, ssl, struct, subprocess, sys, tempfile, threading, time
import urllib.parse
import zlib

HERE = "10.9.9.1"
PERSON, COMPUTER = "watched-person", "watched-computer"

# Who, what (the path, without what is asked of it), and for what. Every one is a GET.
ALLOWED = [
    ("db.ygoprodeck.com", r"/api/v7/checkDBVer\.php", "the list of cards, its version"),
    ("db.ygoprodeck.com", r"/api/v7/cardinfo\.php", "the list of cards"),
    ("images.ygoprodeck.com", r"/images/cards_small/\d+\.jpg", "a small picture of a card on screen"),
    ("yugipedia.com", r"/api\.php", "where cards were printed, and the banlists"),
    ("api.github.com", r"/repos/kaiharimoto/kai-master-tool/(releases|git/matching-refs/tags/neue-(rs-)?v)", "a newer version"),
]
HEADERS = {"host", "accept", "accept-encoding", "accept-charset", "accept-language", "connection", "user-agent", "x-github-api-version", "content-length"}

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


class Watch:
    def __init__(self, out):
        self.file, self.lock, self.asked = open(out / "requests.jsonl", "w"), threading.Lock(), []

    def say(self, **what):
        with self.lock:
            self.asked.append(what)
            self.file.write(json.dumps(what) + "\n")
            self.file.flush()


def names(watch):
    """Answers every name with this computer (an address of the old kind; the new kind gets none)."""
    door = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    door.bind((HERE, 53))
    while True:
        ask, who = door.recvfrom(4096)
        at, parts = 12, []
        while ask[at]:
            parts.append(ask[at + 1:at + 1 + ask[at]].decode("ascii", "replace"))
            at += 1 + ask[at]
        kind = struct.unpack(">H", ask[at + 1:at + 3])[0]
        watch.say(name=".".join(parts).lower(), kind=kind)
        found = kind == 1
        answer = ask[:2] + b"\x81\x80" + struct.pack(">HHHH", 1, int(found), 0, 0) + ask[12:at + 5]
        if found:
            answer += b"\xc0\x0c" + struct.pack(">HHIH", 1, 1, 60, 4) + socket.inet_aton(HERE)
        door.sendto(answer, who)


def web(watch, grey):
    class Answers(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def any(self):
            host = (self.headers.get("host") or "").split(":")[0].lower()
            size = int(self.headers.get("content-length") or 0)
            body = self.rfile.read(size) if size else b""
            watch.say(method=self.command, host=host, path=self.path, headers={k.lower(): v for k, v in self.headers.items()},
                      body=body[:2000].decode("utf-8", "replace"), size=len(body))
            path = self.path.split("?")[0]
            if path.endswith("checkDBVer.php"):
                self.give(200, "application/json", b'[{"database_version":"1.0","last_update":"2026-01-01 00:00:00"}]')
            elif path.endswith("cardinfo.php"):
                self.give(200, "application/json", json.dumps(CARDS).encode())
            elif path.startswith("/repos/"):
                self.give(200, "application/json", b"[]")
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

        def log_message(self, *_):
            pass

    return Answers


class Server(http.server.ThreadingHTTPServer):
    request_queue_size = 128

    def server_bind(self):
        socketserver.TCPServer.server_bind(self)  # without looking its own name up, which would stand among what the app asked

    def handle_error(self, *_):
        pass  # a client that hangs up


class Safe(Server):
    """HTTPS for any name asked: a certificate is made for each, by an authority made for this run."""
    def __init__(self, at, answers, keys, watch):
        super().__init__(at, answers)
        self.keys, self.watch, self.made, self.lock = keys, watch, {}, threading.Lock()
        self.heard = threading.local()
        run("openssl", "genrsa", "-out", keys / "one.key", "2048")
        self.base = self.context("unnamed.invalid")
        for host in sorted({host for host, _, _ in ALLOWED}):
            self.context(host)  # before anybody waits for it
        self.base.sni_callback = self.named

    def context(self, name):
        with self.lock:
            if name not in self.made:
                safe = re.sub(r"[^a-z0-9.-]", "_", name)
                one = self.keys / safe
                run("openssl", "req", "-new", "-key", self.keys / "one.key", "-out", f"{one}.csr", "-subj", "/CN=watched")
                pathlib.Path(f"{one}.ext").write_text(f"subjectAltName=DNS:{safe}\n")
                run("openssl", "x509", "-req", "-in", f"{one}.csr", "-CA", self.keys / "ca.pem", "-CAkey", self.keys / "ca.key", "-CAcreateserial",
                    "-days", "2", "-sha256", "-extfile", f"{one}.ext", "-out", f"{one}.pem")
                made = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
                made.load_cert_chain(f"{one}.pem", self.keys / "one.key")
                made.set_alpn_protocols(["http/1.1"])
                self.made[name] = made
            return self.made[name]

    def named(self, link, name, _):
        self.heard.name = (name or "").lower()
        if name:
            link.context = self.context(name.lower())

    def finish_request(self, request, client):
        self.heard.name = ""
        try:
            safe = self.base.wrap_socket(request, server_side=True)
        except (ssl.SSLEOFError, ConnectionError):
            self.watch.say(left=self.heard.name)  # hung up before it asked for anything: a picture no longer wanted
            return
        except (ssl.SSLError, OSError) as wrong:
            # A program that does not trust the made-up authority says so: what it wanted is not known, so it is not passed over.
            self.watch.say(refused=f"{self.heard.name}: {wrong}")
            return
        super().finish_request(safe, client)


def run(*what):
    subprocess.run([str(w) for w in what], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def connections(trace):
    """Where the app itself tried to go, by the system's own account: what went round the names above."""
    gone = collections.Counter()
    for line in open(trace, errors="replace"):
        m = re.search(r'(?:connect|sendto)\(.*sa_family=AF_INET6?, sin6?_port=htons\((\d+)\).*?"([0-9a-fA-F.:]+)"', line)
        if m:
            port, to = m[1], m[2].removeprefix("::ffff:")
            if not (to.startswith("127.") or to == "::1" or to == HERE and port in ("53", "80", "443")):
                gone[f"{to} port {port}"] += 1
    return gone


def inside(asked):
    out = pathlib.Path(asked.out)
    keys = pathlib.Path(tempfile.mkdtemp(prefix="network-watch-"))
    run("ip", "link", "set", "lo", "up")
    run("ip", "addr", "add", f"{HERE}/24", "dev", "lo")
    run("ip", "route", "add", "local", "default", "dev", "lo")
    for file, words in (("resolv.conf", f"nameserver {HERE}\n"), ("nsswitch.conf", "hosts: files dns\n")):
        (keys / file).write_text(words)
        run("mount", "--bind", keys / file, f"/etc/{file}")
    socket.sethostname(COMPUTER)
    run("openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=Network watch", "-keyout", keys / "ca.key", "-out", keys / "ca.pem")
    roots = keys / "roots.pem"
    system = pathlib.Path("/etc/ssl/certs/ca-certificates.crt")
    roots.write_bytes((system.read_bytes() if system.exists() else b"") + (keys / "ca.pem").read_bytes())

    watch, grey = Watch(out), picture()
    answers = web(watch, grey)
    threading.Thread(target=names, args=(watch,), daemon=True).start()
    threading.Thread(target=Server((HERE, 80), answers).serve_forever, daemon=True).start()
    threading.Thread(target=Safe((HERE, 443), answers, keys, watch).serve_forever, daemon=True).start()

    env = {k: v for k, v in os.environ.items() if k.lower() not in ("http_proxy", "https_proxy", "all_proxy", "no_proxy", "java_tool_options", "xdg_data_home", "xdg_config_home", "xdg_cache_home")}
    home = pathlib.Path(asked.home).resolve()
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
        app = subprocess.Popen(["strace", "-f", "-qq", "-e", "trace=connect,sendto", "-o", str(out / "connections.txt"), *asked.app],
                               stdout=words, stderr=subprocess.STDOUT, env=env, start_new_session=True)
        while app.poll() is None and time.time() - began < asked.seconds:
            time.sleep(0.5)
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
    for one in (desk, screen):
        one.terminate()
        one.wait()
    shutil.rmtree(keys, ignore_errors=True)
    sys.exit(judged(watch.asked, connections(out / "connections.txt"), lived, asked))


def judged(asked, gone, lived, about):
    told, wrong = collections.Counter(), collections.Counter()
    hosts = {host for host, _, _ in ALLOWED}
    for one in asked:
        if "name" in one:
            if one["name"] not in hosts:
                wrong[f"the name {one['name']} was looked up"] += 1
            continue
        if "left" in one:
            (told if one["left"] in hosts else wrong)[f"{one['left'] or 'no name'}, hung up before asking"] += 1
            continue
        if "refused" in one:
            wrong[f"a request nobody could read: {one['refused']}"] += 1
            continue
        path = one["path"].split("?")[0]
        what = f"{one['method']} {one['host']}{re.sub(r'[0-9]{6,}', 'N', path)}"
        why = next((w for h, p, w in ALLOWED if h == one["host"] and re.fullmatch(p, path)), None) if one["method"] == "GET" else None
        if why is None:
            wrong[what] += 1
            continue
        told[f"{what}  ({why})"] += 1
        if one["size"]:
            wrong[f"{what} carried {one['size']} bytes"] += 1
        for more in sorted(set(one["headers"]) - HEADERS):
            wrong[f"{what} said {more}"] += 1
        said = urllib.parse.unquote(json.dumps(one)).lower()
        for word in (PERSON, COMPUTER, str(pathlib.Path(about.home).resolve()).lower()):
            if word in said:
                wrong[f"{what} named the person, their computer or their folder"] += 1
    for to, times in gone.items():
        wrong[f"went to {to}"] += times
    if not lived:
        wrong["the app ended by itself"] += 1
    if not any("cardinfo" in one.get("path", "") for one in asked) and about.new:
        wrong["the list of cards was not asked for: this watch saw nothing"] += 1
    print(f"In {about.seconds} s, with nobody's yes:")
    for what, times in told.items():
        print(f"  {times:5}  {what}")
    for what, times in wrong.items():
        print(f"  WRONG  {what}, {times} times")
    print("Nothing else was asked." if not wrong else "Something was asked, or said, that no one had said yes to." if lived else "The app did not stay.")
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
