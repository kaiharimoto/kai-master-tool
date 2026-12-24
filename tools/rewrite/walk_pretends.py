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

SAID = "Three lanterns hang there."
INSTALLER = b"no installer at all"


def run(*words):
    subprocess.run(words, check=True, capture_output=True)


class GitHub:
    """A way out that leads to a made-up GitHub, and nowhere else: a proxy both apps are given."""

    def __init__(self, folder, versions):
        folder.mkdir(parents=True, exist_ok=True)
        self.trust, self.java, self.asked = folder / "trust.pem", folder / "trust.p12", []
        key, sign, cert = folder / "key.pem", folder / "ca-key.pem", folder / "cert.pem"
        run("openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=A made-up authority",
            "-addext", "basicConstraints=critical,CA:TRUE", "-addext", "keyUsage=critical,keyCertSign",
            "-keyout", str(sign), "-out", str(self.trust))
        run("openssl", "req", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=api.github.com", "-keyout", str(key), "-out", str(folder / "asks.pem"))
        (folder / "names").write_text("subjectAltName=DNS:api.github.com\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n")
        run("openssl", "x509", "-req", "-in", str(folder / "asks.pem"), "-CA", str(self.trust), "-CAkey", str(sign), "-CAcreateserial",
            "-days", "2", "-extfile", str(folder / "names"), "-out", str(cert))
        self.java.unlink(missing_ok=True)
        run("keytool", "-importcert", "-noprompt", "-alias", "made-up", "-file", str(self.trust), "-keystore", str(self.java),
            "-storetype", "PKCS12", "-storepass", "made-up")
        self.context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        self.context.load_cert_chain(cert, key)
        self.releases = [release(tag, version) for tag, version in versions.items()]
        self.server = serve(self.handler())
        self.port = self.server.server_address[1]

    def handler(self):
        github = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_CONNECT(self):
                if self.path != "api.github.com:443":
                    self.send_error(502)
                    return
                self.send_response(200)
                self.end_headers()
                try:
                    with github.context.wrap_socket(self.connection, server_side=True) as inside:
                        github.answers(inside)
                except OSError:
                    pass
                self.close_connection = True

            def do_GET(self):
                self.send_error(502)

            do_POST = do_GET

            def log_message(self, *_):
                pass

        return Handler

    def answers(self, inside):
        asked = inside.makefile("rb")
        while line := asked.readline().decode():
            while asked.readline().strip():
                pass
            path = line.split(" ")[1].removeprefix("/repos/kaiharimoto/kai-master-tool")
            self.asked.append(path)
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
    name = f"nothing-{version}-x64.deb"
    at = "https://github.com/kaiharimoto/kai-master-tool/releases"
    asset = {"name": name, "browser_download_url": f"{at}/download/{tag}/{name}", "size": 5_000_000,
             "digest": "sha256:" + hashlib.sha256(INSTALLER).hexdigest()}
    return {"tag_name": tag, "name": tag, "body": "A made-up release.", "draft": False, "prerelease": True,
            "html_url": f"{at}/tag/{tag}", "assets": [asset]}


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
        self.asked = asked = []

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_POST(self):
                asked.append(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.send_header("Connection", "close")
                self.end_headers()
                done = {"choices": [{"delta": {}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 10, "completion_tokens": 5}}
                for one in ({"choices": [{"delta": {"content": SAID}}]}, done):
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


def cloudflared(folder):
    """A tunnel that says it is connected and goes nowhere. Each one writes its process and its token's length beside itself."""
    folder.mkdir(parents=True, exist_ok=True)
    program = folder / "cloudflared"
    program.write_text(f"""#!/bin/sh
echo "$$ $* ${{#TUNNEL_TOKEN}}" >> "{folder}/runs"
for i in 0 1 2 3; do echo "2026-01-01T00:00:00Z INF Registered tunnel connection connIndex=$i location=made01"; done
exec sleep 100000
""")
    program.chmod(0o755)
    return folder / "runs"


def alive(pid):
    try:
        os.kill(pid, 0)
        return Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0] != "Z"
    except (OSError, IndexError):
        return False
