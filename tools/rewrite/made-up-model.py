"""A model on this computer that answers with made-up words, fifty pieces a second: what Ai is given to stream in `hands.py`."""
import json, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
class H(BaseHTTPRequestHandler):
    protocol_version="HTTP/1.1"
    def log_message(self,*a): pass
    def do_GET(self):
        b=json.dumps({"object":"list","data":[{"id":"made-up","object":"model"}],"models":[{"name":"made-up"}]}).encode()
        self.send_response(200); self.send_header("Content-Type","application/json"); self.send_header("Content-Length",str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_POST(self):
        self.rfile.read(int(self.headers.get("Content-Length") or 0))
        self.send_response(200); self.send_header("Content-Type","text/event-stream"); self.send_header("Connection","close"); self.end_headers()
        for i in range(600):
            c={"id":"x","object":"chat.completion.chunk","model":"made-up","choices":[{"index":0,"delta":{"role":"assistant","content":("made up words " if i%12 else "\n\nAnother paragraph. ")},"finish_reason":None}]}
            self.wfile.write(b"data: "+json.dumps(c).encode()+b"\n\n"); self.wfile.flush(); time.sleep(0.02)
        c={"id":"x","object":"chat.completion.chunk","model":"made-up","choices":[{"index":0,"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":10,"completion_tokens":10}}
        self.wfile.write(b"data: "+json.dumps(c).encode()+b"\n\ndata: [DONE]\n\n"); self.wfile.flush(); self.close_connection=True
ThreadingHTTPServer(("127.0.0.1",11434),H).serve_forever()
