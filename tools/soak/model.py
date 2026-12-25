#!/usr/bin/env python3
"""A made-up model on this computer, for the crew of a night's soak (night.py): it answers as an OpenAI-compatible server does.

    tools/soak/model.py <port> [seconds between two pieces of an answer] [a file that grows by a byte for each whole answer]
                        [a file that, once it is there, ends what the leading one does]

The one that leads the crew starts two agents, waits for them, and starts two more, six times over; an agent looks cards up a
dozen times and reports. Every answer is streamed in pieces, as a real one is. It keeps nothing, and nothing leaves the machine.
"""
import json
import os
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 18765
PACE = float(sys.argv[2]) if len(sys.argv) > 2 else 0.15
COUNT = sys.argv[3] if len(sys.argv) > 3 else None
OVER = sys.argv[4] if len(sys.argv) > 4 else None
WORDS = "The line goes like this, and then it turns. "
PIECES = 25
ROUNDS = 6
LOOKS = 12


def called(name, given):
    return name, json.dumps(given)


def answer(asked):
    """What is said next, and the tools called, by what was offered and how often it has answered already."""
    offered = {tool["function"]["name"] for tool in asked.get("tools") or []}
    # Its answers since it was last spoken to: a conversation carried on begins its rounds anew.
    turn = 0
    for message in asked.get("messages", []):
        if message["role"] == "assistant":
            turn += 1
        elif message["role"] == "user":
            turn = 0
    if "agent_spawn" in offered:
        if turn >= 2 * ROUNDS or OVER and os.path.exists(OVER):
            return "Both lists were read, and nothing was changed.", []
        if turn % 2:
            return "I wait for them.", [called("agent_wait", {"seconds": 300})]
        brief = "Look up the made-up cards and say what each does."
        return "I send two to read.", [called("agent_spawn", {"role": "scout", "brief": f"{brief} Part {n}."}) for n in (1, 2)]
    if turn < LOOKS and "search_cards" in offered and turn % 2 == 0:
        return "I look for them.", [called("search_cards", {"query": f"Made-up {turn}"})]
    if turn < LOOKS and "card_info" in offered:
        return "I read them.", [called("card_info", {"cards": ["Made-up Lantern", f"Made-up Heron {60 * turn + 61}"]})]
    return "Report: every card was looked up.", []


class Answers(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def do_GET(self):
        body = json.dumps({"object": "list", "data": [{"id": "made-up", "object": "model"}]}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        raw = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        words, calls = answer(json.loads(raw))
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Connection", "close")
        self.end_headers()

        def send(choice, **more):
            piece = {"id": "made-up", "model": "made-up", "choices": [{"index": 0, **choice}], **more}
            self.wfile.write(f"data: {json.dumps(piece)}\n\n".encode())
            self.wfile.flush()

        try:
            for _ in range(PIECES):
                send({"delta": {"content": WORDS}})
                time.sleep(PACE)
            send({"delta": {"content": words}})
            for n, (name, given) in enumerate(calls):
                call = {"index": n, "id": f"call_{time.time_ns()}_{n}", "type": "function"}
                send({"delta": {"tool_calls": [{**call, "function": {"name": name, "arguments": given}}]}})
            usage = {"prompt_tokens": 1000 + len(raw) // 4, "completion_tokens": 300}
            send({"delta": {}, "finish_reason": "tool_calls" if calls else "stop"}, usage=usage)
            self.wfile.write(b"data: [DONE]\n\n")
            self.wfile.flush()
            if COUNT:
                with open(COUNT, "ab") as count:
                    count.write(b".")
        except OSError:
            pass  # Whoever asked has gone: a crew stopped, or the app closed.
        self.close_connection = True


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", PORT), Answers).serve_forever()
