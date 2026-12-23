#!/usr/bin/env python3
"""Serves the clickable try of docs/usability's redesigns at http://127.0.0.1:<port>/tools/usability/proto.html (?ai: Ai
connected and a deck open). A web page the try would open is only written down, in the file named by the second argument.

    python3 -I tools/usability/serve.py 8123 opened.txt
"""
import os
import sys
import time
import urllib.parse
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8123
OPENED = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else None


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=ROOT, **kwargs)

    def log_message(self, *args):
        pass

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def do_GET(self):
        if self.path.startswith("/open?"):
            if OPENED:
                address = urllib.parse.parse_qs(self.path.split("?", 1)[1]).get("u", [""])[0]
                with open(OPENED, "a", encoding="utf-8") as out:
                    out.write(time.strftime("%H:%M:%S ") + address.replace("\n", " ") + "\n")
            self.send_response(204)
            self.end_headers()
            return
        super().do_GET()


ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
