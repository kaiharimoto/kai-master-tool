#!/usr/bin/env python3
"""A made-up model for the walk (walk.sh): it answers on this computer alone, as an OpenAI-compatible server does, and knows
one answer. The first word is said at once and the rest after <seconds>, so the walk can put another app in front meanwhile; after
five minutes where the last thing asked is to take its time.

    walk-model.py <port> <seconds> <log>
"""

import http.server
import json
import sys
import time

PORT, SECONDS, LOG = int(sys.argv[1]), float(sys.argv[2]), sys.argv[3]


def note(words):
    with open(LOG, "a", encoding="utf-8") as log:
        log.write(words + "\n")


class Model(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))))
        seconds = 300 if "take your time" in json.dumps(asked.get("messages", [])[-1:]) else SECONDS
        note(f"asked with {len(asked.get('tools', []))} tools")
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Connection", "close")
        self.end_headers()
        try:
            self.say({"choices": [{"delta": {"content": "Three "}}]})
            for _ in range(int(seconds * 2)):
                time.sleep(0.5)
                self.wfile.write(b": still here\n\n")
                self.wfile.flush()
            self.say({"choices": [{"delta": {"content": "lanterns, all made up."}}]})
            self.say({"choices": [{"delta": {}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 9, "completion_tokens": 5}})
            self.wfile.write(b"data: [DONE]\n\n")
            self.wfile.flush()
            note("answered whole")
        except OSError as why:
            note(f"cut off: {why}")

    def say(self, event):
        self.wfile.write(f"data: {json.dumps(event)}\n\n".encode())
        self.wfile.flush()

    def log_message(self, *_):
        pass


http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Model).serve_forever()
