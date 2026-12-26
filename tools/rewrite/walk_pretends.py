"""What `operator-walk.py` puts around the apps in place of the world: GitHub with one newer release on each track, a model that
always says the same, and a `cloudflared` that goes nowhere. All of it on this machine's loopback."""

import hashlib
import http.server
import json
import os
import re
import socketserver
import ssl
import subprocess
import threading
from pathlib import Path

import walk_systems as systems

SAID = "Three lanterns hang there."
INSTALLER = b"no installer at all\n" * 60_000
AT = "https://github.com/kaiharimoto/kai-master-tool/releases"
HOSTS = ("api.github.com", "github.com", "release-assets.githubusercontent.com")
# A tunnel that says it is connected and goes nowhere. Each one writes its process, what it was asked and its token's length.
TUNNEL = """use std::io::Write;
fn main() {
    let asked: Vec<String> = std::env::args().skip(1).collect();
    let token = std::env::var("TUNNEL_TOKEN").unwrap_or_default().len();
    let mut runs = std::fs::File::options().append(true).create(true).open(env!("WALK_RUNS")).unwrap();
    writeln!(runs, "{} {} {token}", std::process::id(), asked.join(" ")).unwrap();
    for i in 0..4 {
        eprintln!("2026-01-01T00:00:00Z INF Registered tunnel connection connIndex={i} location=made01");
    }
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1000));
    }
}
"""


class GitHub:
    """A way out that leads to a made-up GitHub, and nowhere else: a proxy both apps are given."""

    def __init__(self, folder, versions, java):
        folder.mkdir(parents=True, exist_ok=True)
        self.trust, self.java, self.asked = folder / "trust.pem", folder / "trust.p12", []
        # In that folder and by plain names: openssl on Windows opens no path with letters the computer's old code page lacks.
        def made(*words):
            subprocess.run(words, check=True, capture_output=True, cwd=folder)

        # In a file of its own: what a system's openssl adds by itself is not the same everywhere.
        about = folder / "about"
        about.write_text("[req]\ndistinguished_name=name\nprompt=no\nx509_extensions=ca\n[name]\nCN=A made-up authority\n"
                         "[ca]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign\nsubjectKeyIdentifier=hash\n")
        made("openssl", "req", "-config", "about", "-x509", "-newkey", "rsa:2048", "-sha256", "-nodes", "-days", "2",
             "-keyout", "ca-key.pem", "-out", self.trust.name)
        # By a name of its own: Windows takes one whose name is its maker's for one signed by itself, and refuses it.
        about.write_text(about.read_text().replace("A made-up authority", "A made-up GitHub"))
        made("openssl", "req", "-config", "about", "-newkey", "rsa:2048", "-nodes", "-keyout", "key.pem", "-out", "asks.pem")
        names = ",".join(f"DNS:{host}" for host in HOSTS)
        (folder / "names").write_text(f"subjectAltName={names}\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n")
        made("openssl", "x509", "-req", "-in", "asks.pem", "-CA", self.trust.name, "-CAkey", "ca-key.pem", "-CAcreateserial",
             "-sha256", "-days", "2", "-extfile", "names", "-out", "cert.pem")
        if java:
            self.java.unlink(missing_ok=True)
            made("keytool", "-importcert", "-noprompt", "-alias", "made-up", "-file", self.trust.name, "-keystore", self.java.name,
                 "-storetype", "PKCS12", "-storepass", "made-up")
        self.context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        self.context.load_cert_chain(folder / "cert.pem", folder / "key.pem")
        self.releases = [release(tag, version) for tag, version in versions.items()]
        self.server = serve(self.handler())
        self.port = self.server.server_address[1]

    def handler(self):
        github = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_CONNECT(self):
                host = self.path.removesuffix(":443")
                if host not in HOSTS:
                    self.send_error(502)
                    return
                self.send_response(200)
                self.end_headers()
                try:
                    with github.context.wrap_socket(self.connection, server_side=True) as inside:
                        github.answers(inside, host)
                except OSError:
                    pass
                self.close_connection = True

            def do_GET(self):
                self.send_error(502)

            do_POST = do_GET

            def log_message(self, *_):
                pass

        return Handler

    def answers(self, inside, host):
        asked = inside.makefile("rb")
        while line := asked.readline().decode():
            while asked.readline().strip():
                pass
            path = line.split(" ")[1].removeprefix("/repos/kaiharimoto/kai-master-tool")
            self.asked.append(path)
            if host != HOSTS[0]:
                # A release's file: sent on to where the files are, and there.
                there = host == HOSTS[2]
                head = f"200 OK\r\nContent-Length: {len(INSTALLER)}" if there else f"302 Found\r\nLocation: https://{HOSTS[2]}/a-file\r\nContent-Length: 0"
                inside.sendall(f"HTTP/1.1 {head}\r\n\r\n".encode() + (INSTALLER if there else b""))
                continue
            answer = self.answer(path)
            body = json.dumps(answer if answer is not None else {"message": "Not Found"}).encode()
            head = f"HTTP/1.1 {'200 OK' if answer is not None else '404 Not Found'}\r\nContent-Type: application/json\r\nContent-Length: {len(body)}\r\n\r\n"
            inside.sendall(head.encode() + body)

    def answer(self, path):
        if path.startswith("/git/matching-refs/tags/"):
            begins = path.removeprefix("/git/matching-refs/tags/")
            return [{"ref": f"refs/tags/{of['tag_name']}"} for of in self.releases if of["tag_name"].startswith(begins)]
        if path.startswith("/releases/tags/"):
            return next((of for of in self.releases if of["tag_name"] == path.removeprefix("/releases/tags/")), None)
        if re.match(r"/releases\?", path) or path == "/releases":
            return self.releases
        return None


def release(tag, version):
    name = f"nothing-{version}-{systems.ARCH}.{systems.THIS.ends}"
    asset = {"name": name, "browser_download_url": f"{AT}/download/{tag}/{name}", "size": len(INSTALLER),
             "digest": "sha256:" + hashlib.sha256(INSTALLER).hexdigest()}
    return {"tag_name": tag, "name": tag, "body": "A made-up release.", "draft": False, "prerelease": True,
            "html_url": f"{AT}/tag/{tag}", "assets": [asset]}


def serve(handler):
    class Server(socketserver.ThreadingMixIn, http.server.HTTPServer):
        daemon_threads = True

        def handle_error(self, *_):
            pass

    server = Server(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


class Model:
    """A model that says `SAID` to whatever it is asked, as an endpoint of OpenAI's kind streams it."""

    def __init__(self):
        self.asked, says = [], self.says
        asked = self.asked

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_POST(self):
                ask = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                asked.append(ask)
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.send_header("Connection", "close")
                self.end_headers()
                delta = {"content": SAID}
                if calls := says(ask):
                    call = {"index": 0, "id": f"c{len(asked)}", "function": {"name": calls[0], "arguments": json.dumps(calls[1])}}
                    delta = {"tool_calls": [call]}
                done = {"choices": [{"delta": {}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 10, "completion_tokens": 5}}
                for one in ({"choices": [{"delta": delta}]}, done):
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

        self.at = f"http://127.0.0.1:{serve(Handler).server_address[1]}/v1"

    def says(self, _):
        """The tool it calls and what it gives it; none where it says `SAID`."""
        return None


def cloudflared(folder):
    """The pretend tunnel's program, where the app finds it, and the file its runs are written in."""
    folder.mkdir(parents=True, exist_ok=True)
    source, runs = folder / "cloudflared.rs", folder / "runs"
    source.write_text(TUNNEL)
    program = folder / ("cloudflared.exe" if os.name == "nt" else "cloudflared")
    # Where the workspace pins its compiler.
    subprocess.run(["rustc", "--edition", "2024", "-o", str(program), str(source)], check=True, cwd=systems.HERE / "rust",
                   env=os.environ | {"WALK_RUNS": str(runs)})
    return runs
