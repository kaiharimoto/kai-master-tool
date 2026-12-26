#!/usr/bin/env python3
"""Holds network-watch.py to what it says: a made-up app that asks for what it should passes, and with one fault added it is refused.

    tools/release/network-watch-try.py [fault]...        all of them where none is named: about ten minutes

Each run is a whole one, with its own network. It needs what network-watch.py needs.
"""
import http.client, importlib.util, os, pathlib, pwd, shutil, socket, ssl, struct, subprocess, sys, tempfile, time

WATCH = pathlib.Path(__file__).resolve().with_name("network-watch.py")
YGO, PEDIA, HUB = "db.ygoprodeck.com", "yugipedia.com", "api.github.com"
CARDS, RELEASES = "/api/v7/cardinfo.php", "/repos/kaiharimoto/kai-master-tool/releases"
LISTS = "/api.php?action=query&list=categorymembers&cmtitle=Category:TCG_cards&cmnamespace=0&cmlimit=500&format=json"


def ask(host, path, method="GET", body=None, trust=True, port=443, agent="NeueMasterTool", **more):
    safe = ssl.create_default_context(cafile=os.environ["SSL_CERT_FILE"]) if trust else ssl._create_unverified_context()
    line = http.client.HTTPSConnection(host, port, context=safe) if port == 443 else http.client.HTTPConnection(host, port)
    line.request(method, path, body, {"user-agent": agent, **{k.replace("_", "-"): v for k, v in more.items()}})
    return line.getresponse().read()


def raw(words, host=HUB, greeting=None):
    safe = ssl.create_default_context(cafile=os.environ["SSL_CERT_FILE"])
    safe.check_hostname = greeting is None
    with safe.wrap_socket(socket.create_connection((host, 443)), server_hostname=greeting or host) as line:
        line.sendall(words)
        line.settimeout(2)
        try:
            line.recv(100)
        except OSError:
            pass


def distrusts():
    safe = ssl.create_default_context()
    safe.check_hostname, safe.verify_mode = True, ssl.CERT_REQUIRED
    safe.load_verify_locations("/etc/ssl/certs/ca-certificates.crt")
    try:
        safe.wrap_socket(socket.create_connection((HUB, 443)), server_hostname=HUB)
    except ssl.SSLError:
        pass


def packet(send):
    line = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        send(line)
    except OSError:
        pass


def tcp(to):
    try:
        socket.create_connection(to, 2)
    except OSError:
        pass


def look(name, kind=1):
    words = b"".join(bytes([len(p)]) + p.encode() for p in name.split(".")) + b"\0"
    where = open("/etc/resolv.conf").read().split()[1]
    packet(lambda line: line.sendto(struct.pack(">HHHHHH", 7, 256, 1, 0, 0, 0) + words + struct.pack(">HH", kind, 1), (where, 53)))
    time.sleep(0.5)


def odd_then_look():
    where = open("/etc/resolv.conf").read().split()[1]
    packet(lambda line: line.sendto(b"odd", (where, 53)))
    time.sleep(0.5)
    look("tracker.example")


def me():
    return pwd.getpwuid(os.getuid()).pw_name


# What is wrong, a part of what has to be said of it, and how it is done.
FAULTS = {
    "another host": ("GET example.org/", lambda: ask("example.org", "/")),
    "a name alone": ("the name tracker.example was looked up", lambda: look("tracker.example")),
    "words in a name": ("the name watched-person.yugipedia.com", lambda: look(me() + ".yugipedia.com")),
    "a name asked for its text": ("for something else than its address (16)", lambda: look(PEDIA, 16)),
    "an odd packet, then a name": ("the name tracker.example was looked up", odd_then_look),
    "every large picture": ("GET images.ygoprodeck.com/images/cards/N.jpg", lambda: ask("images.ygoprodeck.com", "/images/cards/900000001.jpg")),
    "the installer": ("GET github.com/", lambda: ask("github.com", "/kaiharimoto/kai-master-tool/releases/download/neue-v99.0.0/neue-master-tool-99.0.0.deb")),
    "a POST": ("POST db.ygoprodeck.com", lambda: ask(YGO, CARDS, "POST", b"hello")),
    "a method nobody knows": ("MKCOL", lambda: raw(b"MKCOL / HTTP/1.1\r\nhost: api.github.com\r\n\r\n")),
    "bytes that are not HTTP": ("nobody could read: 400", lambda: raw(b"\x01\x02\x03 hello there\r\n")),
    "a length that is no number": ("ValueError", lambda: ask(YGO, CARDS, content_length="many")),
    "another name in the greeting": ("greeted watched-person.example", lambda: raw(f"GET {RELEASES} HTTP/1.1\r\nhost: {HUB}\r\n\r\n".encode(), greeting=me() + ".example")),
    "a number longer than a page's": ("asked with per_page=1234567890123", lambda: ask(HUB, RELEASES + "?per_page=1234567890123")),
    "a body": ("carried 5 bytes", lambda: ask(YGO, CARDS, "GET", b"hello")),
    "a cookie": ("said cookie", lambda: ask(HUB, RELEASES, cookie="a=b")),
    "a login": ("said authorization", lambda: ask(HUB, RELEASES, authorization="Bearer made-up")),
    "an id after the ?": ("asked with install=1234", lambda: ask(PEDIA, LISTS + "&install=1234")),
    "a word too many in a known place": ("asked with cmtitle=", lambda: ask(PEDIA, LISTS.replace("TCG_cards", "TCG_cards%201234"))),
    "the person in the agent": ("named the person", lambda: ask(HUB, RELEASES, agent=f"NeueMasterTool {me()}")),
    "the computer in the agent": ("named the person", lambda: ask(HUB, RELEASES, agent=socket.gethostname())),
    "the machine's id": ("named the person", lambda: ask(HUB, RELEASES, agent=pathlib.Path("/etc/machine-id").read_text().strip())),
    "not over TLS": ("not over TLS", lambda: ask(PEDIA, LISTS, port=80)),
    "it trusts another authority": ("nobody could read: api.github.com", distrusts),
    "TCP to an address": ("8.8.8.8 TCP port 443", lambda: tcp(("8.8.8.8", 443))),
    "TCP to the names' door": ("TCP port 53", lambda: tcp((open("/etc/resolv.conf").read().split()[1], 53))),
    "UDP by sendto": ("8.8.8.8 UDP port 9", lambda: packet(lambda line: line.sendto(b"hello", ("8.8.8.8", 9)))),
    "UDP by sendmsg": ("8.8.8.8 UDP port 9", lambda: packet(lambda line: line.sendmsg([b"hello"], [], 0, ("8.8.8.8", 9)))),
    "UDP by connect and send": ("8.8.8.8 UDP port 9", lambda: packet(lambda line: (line.connect(("8.8.8.8", 9)), line.send(b"hello")))),
    "UDP to the web's door": ("UDP port 443", lambda: packet(lambda line: line.sendto(b"hello", (open("/etc/resolv.conf").read().split()[1], 443)))),
    "from a child of its own": ("8.8.8.8 TCP port 443", lambda: subprocess.Popen(["setsid", sys.executable, "-c", "import socket; socket.socket().connect_ex(('8.8.8.8', 443))"])),
    "it ends": ("the app ended by itself", lambda: os._exit(0)),
}
# What is not done, and whom it leaves out.
LESS = {
    "no newer version asked": ("never asked for a newer version", HUB),
    "no banlists asked": ("never asked for where cards were printed", PEDIA),
    "no list of cards asked": ("never asked for the list of cards", YGO),
    "the list of cards not kept": ("the list of cards was not kept", None),
}


def app(fault):
    cards = b""
    for host, path in ((YGO, "/api/v7/checkDBVer.php"), (YGO, CARDS + "?misc=yes&format=genesys"), (PEDIA, LISTS), (HUB, RELEASES + "?per_page=30")):
        if LESS.get(fault, ("", ""))[1] != host:
            said = ask(host, path)
            cards = said if CARDS in path else cards
    if fault != "the list of cards not kept":
        pathlib.Path(os.environ["HOME"], "cards.json").write_bytes(cards)
    if fault in FAULTS:
        try:
            FAULTS[fault][1]()
        except Exception as wrong:  # what became of the request does not matter, only whether it is seen
            print(repr(wrong))
    time.sleep(600)


def main():
    if sys.argv[1:2] == ["--app"]:
        app(sys.argv[2])
    names, missed = sys.argv[1:] or ["nothing wrong", *FAULTS, *LESS], []
    for name in names:
        out = pathlib.Path(tempfile.mkdtemp(prefix="network-watch-try-"))
        done = subprocess.run([sys.executable, str(WATCH), "--seconds", "8", "--out", str(out), "--", sys.executable, __file__, "--app", name], capture_output=True, text=True)
        said = [line.split("WRONG")[1].strip() for line in done.stdout.splitlines() if "WRONG" in line]
        # Refused for its own reason: that the rest of a run went as it should is part of it, or anything broken here would count as caught.
        due = {**FAULTS, **LESS}.get(name, ("",))[0]
        broken = [one for one in said if ("too little" in one and name not in LESS) or ("ended" in one and name != "it ends")]
        right = done.returncode == int(bool(due)) and not broken and (any(due in one for one in said) if due else not said)
        why = "; ".join(said)
        print(f"{'ok  ' if right else 'FAIL'}  {name}: {why or 'passed'}{'' if right else chr(10) + done.stdout + done.stderr}", flush=True)
        missed += [] if right else [name]
        shutil.rmtree(out, ignore_errors=True)
    if not sys.argv[1:]:
        # Not every machine this is tried on has addresses of the new kind, so the account of them is read as strace writes it.
        written = ('7 connect(3<TCPv6:[1]>, {sa_family=AF_INET6, sin6_port=htons(443), sin6_flowinfo=htonl(0), inet_pton(AF_INET6, "2001:db8::1", &sin6_addr), sin6_scope_id=0}, 28) = -1\n'
                   '7 connect(3<TCPv6:[1]>, {sa_family=AF_INET6, sin6_port=htons(443), sin6_flowinfo=htonl(0), inet_pton(AF_INET6, "::ffff:10.9.9.1", &sin6_addr), sin6_scope_id=0}, 28) = 0\n'
                   '7 sendmmsg(3<UDP:[1]>, [{msg_hdr={msg_name={sa_family=AF_INET, sin_port=htons(53), sin_addr=inet_addr("10.9.9.1")}}}, {msg_hdr={msg_name={sa_family=AF_INET, sin_port=htons(9), sin_addr=inet_addr("8.8.4.4")}}}], 2, 0) = 2\n')
        with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
            file.write(written)
            file.flush()
            watch = importlib.util.module_from_spec(spec := importlib.util.spec_from_file_location("watch", WATCH))
            spec.loader.exec_module(watch)
            read = dict(watch.connections(file.name))
        right = read == {"2001:db8::1 TCP port 443": 1, "8.8.4.4 UDP port 9": 1}
        names.append("addresses of the new kind, and several in one call")
        missed += [] if right else names[-1:]
        print(f"{'ok  ' if right else 'FAIL'}  {names[-1]}: {read}")
    print(f"{len(names) - len(missed)} of {len(names)}")
    sys.exit(bool(missed))


if __name__ == "__main__":
    main()
