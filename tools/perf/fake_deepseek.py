#!/usr/bin/env python3
"""A stand-in for DeepSeek's Chat Completions server, on this machine, for the Windows soak's crews.

    tools/perf/fake_deepseek.py <port> [rounds] [seconds a piece]

Measuring only (docs/PERFORMANCE.md §2.2d, memory-soak.yml's `crews`): the app's own OpenAI-compatible backend talks to it
over plain http on 127.0.0.1, as it talks to DeepSeek. Each request is read whole, as a server must; the answer streams as
DeepSeek's does: a round's words in pieces, then a call of a reading tool (`search_cards`, then `card_info`, by turns, so
Chessy's copies stand beside the pool and the inspector), until the conversation has had `rounds` answers (24, as kai's
crews had); then a report. Nothing here is the app's, and nothing leaves the machine.
"""
import json
import re
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 18765
ROUNDS = int(sys.argv[2]) if len(sys.argv) > 2 else 24
# DeepSeek streams a round's words over seconds, and the window lays the growing text out with each piece: paced, as it is.
PACE = float(sys.argv[3]) if len(sys.argv) > 3 else 0.15
WORDS = "the line goes like this, and then it turns. " * 12


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def do_GET(self):
        # the model list, if the app asks
        body = json.dumps({"object": "list", "data": [{"id": "deepseek-chat", "object": "model"}]}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        raw = self.rfile.read(length).decode("utf-8", "replace")
        done = len(re.findall(r'"role"\s*:\s*"assistant"', raw))
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-cache")
        self.send_header("Connection", "close")
        self.end_headers()

        def send(obj):
            self.wfile.write(("data: " + json.dumps(obj) + "\n\n").encode())
            self.wfile.flush()

        for _ in range(25):
            send({"choices": [{"index": 0, "delta": {"content": WORDS}}]})
            time.sleep(PACE)
        usage = {"prompt_tokens": 1000 + len(raw) // 4, "completion_tokens": 300}
        if done < ROUNDS:
            tool = "search_cards" if done % 2 == 0 else "card_info"
            args = {"query": "Ash Blossom"} if tool == "search_cards" else {"cards": ["Ash Blossom & Joyous Spring", "Nibiru, the Primal Being"]}
            send({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0, "id": f"call_{done}", "type": "function",
                                                                       "function": {"name": tool, "arguments": json.dumps(args)}}]}}]})
            send({"choices": [{"index": 0, "delta": {}, "finish_reason": "tool_calls"}], "usage": usage})
        else:
            send({"choices": [{"index": 0, "delta": {"content": "Report: every card looked up."}}]})
            send({"choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}], "usage": usage})
        self.wfile.write(b"data: [DONE]\n\n")
        self.wfile.flush()


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
