"""GitHub's answers about one made-up release, served in a rehearsal alone (tools/android/rehearse-update.sh).

update-server.py <apk> <version> <certificate and key>
"""
import hashlib, http.server, json, ssl, sys

apk, version, pem = sys.argv[1:4]
body = open(apk, "rb").read()
name = f"kai-master-tool-{version}.apk"
release = {
    "tag_name": f"v{version}", "name": f"Rehearsal {version}", "body": "A made-up release.", "draft": False, "prerelease": False,
    "html_url": f"https://github.com/kaiharimoto/kai-master-tool/releases/tag/v{version}",
    "assets": [{"name": name, "size": len(body), "digest": "sha256:" + hashlib.sha256(body).hexdigest(),
                "browser_download_url": f"https://github.com/kaiharimoto/kai-master-tool/releases/download/v{version}/{name}"}],
}


class Answers(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_GET(self):
        path = self.path.split("?")[0]
        if path.endswith("/releases"): kind, out = "application/json", json.dumps([release]).encode()
        elif path.endswith("/releases/latest"): kind, out = "application/json", json.dumps(release).encode()
        elif path.endswith("/" + name): kind, out = "application/octet-stream", body
        else: kind, out = None, b""
        self.send_response(200 if kind else 404)
        self.send_header("Content-Type", kind or "text/plain")
        self.send_header("Content-Length", str(len(out)))
        self.end_headers()
        self.wfile.write(out)


server = http.server.ThreadingHTTPServer(("127.0.0.1", 8443), Answers)
tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
tls.load_cert_chain(pem)
server.socket = tls.wrap_socket(server.socket, server_side=True)
server.serve_forever()
