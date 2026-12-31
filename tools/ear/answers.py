"""A made-up model on this computer that gives one answer, in pieces, as an OpenAI-compatible server does. Nothing leaves the machine.

    tools/ear/answers.py <port>
"""
import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

SAYS = [
    "Play **two** more copies of [[Made-up Rafter]]. ",
    "It is what the deck opens with.\n\n",
    "- Cut one [[Made-up Abacus]]\n- Keep the Side Deck as it is\n",
]


class Answers(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        body = json.dumps({"object": "list", "data": [{"id": "made-up", "object": "model"}]}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        self.rfile.read(int(self.headers.get("Content-Length", 0)))
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        pieces = [({"role": "assistant", "content": words}, None) for words in SAYS] + [({}, "stop")]
        for delta, over in pieces:
            piece = {"id": "made-up", "object": "chat.completion.chunk", "model": "made-up",
                     "choices": [{"index": 0, "delta": delta, "finish_reason": over}]}
            self.wfile.write(f"data: {json.dumps(piece)}\n\n".encode())
        self.wfile.write(b"data: [DONE]\n\n")
        self.close_connection = True


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Answers).serve_forever()
