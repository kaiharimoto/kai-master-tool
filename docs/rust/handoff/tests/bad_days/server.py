#!/usr/bin/env python3
"""A made-up Google Drive app folder and a made-up WebDAV server on 127.0.0.1 that misbehave when told to.

    python3 server.py PORT

`/ctl/reset` empties both. `/ctl/arm?kind=K&type=T&k=N&persist=0|1` has the N-th request of type T (T token, L list, R read, W write,
M make a folder; or * for any) go wrong as K says, once or from then on. `/ctl/heal` ends it. `/ctl/trace` says what was asked since
the last of these, a letter each. Everything is made up; no request leaves this computer.
"""
import hashlib, json, socket, sys, threading, urllib.parse as up
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

LOCK = threading.RLock()
HTML = b"<!DOCTYPE html><html><head><title>Sign in</title></head><body>Sign in to this network</body></html>"


class World:
    def __init__(self): self.reset()

    def reset(self):
        self.files, self.dav, self.folders, self.old = [], {}, set(), {}
        self.n, self.fault, self.trace, self.seen = 0, None, "", {}
        self.drive_past, self.dav_past, self.ghosts, self.hit = [[]], [{}], set(), False

    def arm(self, q):
        self.fault = dict(kind=q["kind"], type=q["type"], k=int(q["k"]), persist=q["persist"] == "1")
        self.trace, self.seen, self.hit = "", {}, False

    def heal(self): self.fault, self.trace, self.seen = None, "", {}

    def wrong(self, t):
        """What goes wrong with this request of type t, or none."""
        self.trace += t
        self.seen[t] = self.seen.get(t, 0) + 1
        self.seen["*"] = self.seen.get("*", 0) + 1
        f = self.fault
        if not f or f["type"] not in (t, "*"): return None
        at = self.seen[f["type"]] - 1
        if at == f["k"] or (f["persist"] and at > f["k"]):
            self.hit = True
            return f["kind"]
        return None

    def stamp(self):
        self.n += 1
        return "2026-01-01T%02d:%02d:%02d.000Z" % (self.n // 3600 % 24, self.n // 60 % 60, self.n % 60)

    def keep(self):
        self.drive_past.append([dict(f) for f in self.files])
        self.dav_past.append(dict(self.dav))


W = World()
DRIVE_ERR = {
    401: ("authError", "Invalid Credentials"), 403: ("forbidden", "The user does not have sufficient permissions for this file."),
    429: ("rateLimitExceeded", "Too many requests"), 500: ("backendError", "Backend Error"),
}


class H(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    disable_nagle_algorithm = True
    wbufsize = -1

    def log_message(self, *a): pass

    def say(self, code, body=b"", kind="application/json", more=(), length=None):
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body) if length is None else length))
        for k, v in more: self.send_header(k, v)
        self.end_headers()
        if self.command != "HEAD": self.wfile.write(body)
        self.wfile.flush()

    def cut(self):
        self.close_connection = True
        try: self.connection.shutdown(socket.SHUT_RDWR)
        except OSError: pass

    def refuse(self, code, drive, more=(), reason=None):
        if not drive: return self.say(code, b"<html>%d</html>" % code, "text/html", more)
        r, m = DRIVE_ERR.get(code, DRIVE_ERR[500])
        r = reason or r
        self.say(code, json.dumps({"error": {"errors": [{"domain": "global", "reason": r, "message": m}], "code": code, "message": m}}).encode(), more=more)

    def plain(self, wrong, drive):
        """The faults any request may meet. Whether it was answered here."""
        codes = dict(s401=401, s403=403, s429=429, s500=500, s502=502, s503=503, s504=504)
        if wrong in codes: self.refuse(codes[wrong], drive)
        elif wrong == "s429ra": self.refuse(429, drive, [("Retry-After", "120")])
        elif wrong == "rate403": self.refuse(403, drive, reason="userRateLimitExceeded")
        elif wrong == "drop": self.cut()
        elif wrong == "html": self.say(200, HTML, "text/html")
        else: return False
        return True

    def handle_any(self):
        n = int(self.headers.get("Content-Length") or 0)
        if (self.headers.get("Transfer-Encoding") or "").lower() == "chunked":
            body = b""
            while True:
                size = int(self.rfile.readline().strip() or b"0", 16)
                body += self.rfile.read(size)
                self.rfile.readline()
                if not size: break
        else: body = self.rfile.read(n)
        url = up.urlsplit(self.path)
        q = {k: v[0] for k, v in up.parse_qs(url.query).items()}
        with LOCK:
            if url.path.startswith("/ctl/"): return self.ctl(url.path[5:], q)
            if url.path == "/token": return self.token(body)
            if "/drive/v3/files" in url.path: return self.drive(url.path, q, body)
            return self.webdav(url.path, body)

    do_GET = do_POST = do_PATCH = do_PUT = do_DELETE = do_PROPFIND = do_MKCOL = handle_any

    def ctl(self, what, q):
        if what == "reset": W.reset()
        elif what == "arm": W.arm(q)
        elif what == "heal": W.heal()
        self.say(200, (("+" if W.hit else "-") + W.trace).encode())

    def token(self, body):
        wrong = W.wrong("T")
        if wrong == "revoked": return self.say(400, b'{"error":"invalid_grant","error_description":"Token has been expired or revoked."}')
        if wrong == "tokenbusy": return self.say(503, b'{"error":"temporarily_unavailable"}')
        if self.plain(wrong, False): return
        self.say(200, json.dumps({"access_token": "a%d" % W.n, "expires_in": 3599, "scope": "https://www.googleapis.com/auth/drive.appdata", "token_type": "Bearer"}).encode())

    # ---- a download, and what a download can be instead
    def give(self, wrong, data, others, before):
        if wrong == "short":
            self.send_response(200)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data[: len(data) // 2])
            self.wfile.flush()
            return self.cut()
        if wrong == "shortok": data = data[: len(data) // 2]
        if wrong == "other": data = next(iter(others), data)
        if wrong == "old": data = before or data
        self.say(200, data, "application/octet-stream")

    # ---- Google Drive's app folder
    def drive(self, path, q, body):
        upload, fid = path.startswith("/upload"), path.rsplit("/files", 1)[1].strip("/")
        if self.command == "GET" and not fid: return self.drive_list(q)
        t = "R" if self.command == "GET" else "W"
        wrong = W.wrong(t)
        if self.plain(wrong, True): return
        f = next((f for f in W.files if f["id"] == fid), None)
        if t == "R":
            if wrong == "s404" or not f: return self.refuse(404, True)
            folder = f["name"].split("/")[0]
            return self.give(wrong, f["data"], [g["data"] for g in W.files if g["name"].split("/")[0] == folder and g["name"] != f["name"]], W.old.get(f["name"]))
        if self.command == "DELETE":
            W.files = [g for g in W.files if g["id"] != fid]
            W.keep()
            return self.say(204)
        if self.command == "PATCH":
            if not f: return self.refuse(404, True)
            W.old[f["name"]] = f["data"]
            f.update(data=body, mod=W.stamp())
        else:
            mark = b"--" + self.headers["Content-Type"].split("boundary=")[1].encode()
            parts = body.split(mark)
            meta = json.loads(parts[1].split(b"\r\n\r\n", 1)[1])
            data = body.split(b"application/octet-stream\r\n\r\n", 1)[1][: -len(b"\r\n" + mark + b"--\r\n")]
            assert meta["parents"] == ["appDataFolder"]
            for _ in range(2 if wrong == "twin" else 1):
                f = dict(id="id%d" % (len(W.files) + 1 + W.n * 1000), name=meta["name"], data=data, mod=W.stamp())
                W.files.append(f)
        W.keep()
        if wrong == "t500": return self.refuse(500, True)
        if wrong == "t503": return self.refuse(503, True)
        if wrong == "tdrop": return self.cut()
        self.say(200, json.dumps({"id": f["id"]}).encode())

    def drive_list(self, q):
        wrong = W.wrong("L")
        if self.plain(wrong, True): return
        files = W.files
        if wrong == "stale": files = W.drive_past[max(0, len(W.drive_past) - 4)]
        if wrong == "empty": files = []
        if "name contains 'devices/'" in q.get("q", ""): files = [f for f in files if f["name"].startswith("devices/")]
        out = [dict(id=f["id"], name=f["name"], md5Checksum=hashlib.md5(f["data"]).hexdigest(), modifiedTime=f["mod"]) for f in files]
        if wrong == "dup": out = [e for e in out for _ in (0, 1)]
        if wrong == "nosums": out = [{k: v for k, v in e.items() if k in ("id", "name")} for e in out]
        size, at = 5, int(q.get("pageToken") or 0)
        o = {"files": out[at : at + size]}
        if at + size < len(out): o["nextPageToken"] = str(at + size)
        self.say(200, json.dumps(o).encode())

    # ---- WebDAV
    def webdav(self, path, body):
        alt = path.startswith("/alt/")
        name = up.unquote(path[4:] if alt else path)
        if W.fault and W.fault["kind"] == "upper":
            low = {k.lower(): k for k in list(W.dav) + list(W.folders)}
            name = low.get(name.lower(), name)
        if self.command == "PROPFIND": return self.dav_list(path, name)
        if self.command == "MKCOL":
            wrong = W.wrong("M")
            if self.plain(wrong, False): return
            if wrong == "redir": return self.say(301, more=[("Location", path)])
            there = name in W.folders
            W.folders.add(name)
            return self.say(405 if there else 201)
        t = "R" if self.command == "GET" else "W"
        wrong = W.wrong(t) if not alt else None
        if self.plain(wrong, False): return
        if wrong == "redir": return self.say(302 if t == "R" else 308, more=[("Location", "/alt" + path)])
        if t == "R":
            if wrong == "s404" or name in W.ghosts or name not in W.dav: return self.refuse(404, False)
            folder = name.rsplit("/", 1)[0]
            return self.give(wrong, W.dav[name], [d for n, d in sorted(W.dav.items()) if n.rsplit("/", 1)[0] == folder and n != name], W.old.get(name))
        if self.command == "DELETE":
            W.dav.pop(name, None)
            W.keep()
            return self.say(204)
        if name.rsplit("/", 1)[0] + "/" not in W.folders: return self.refuse(409, False)
        if wrong == "nofolder":
            return self.refuse(409, False)
        if name in W.dav: W.old[name] = W.dav[name]
        if wrong == "half": W.dav[name] = body[: len(body) // 2]
        elif wrong == "ghost": W.dav[name] = body; W.ghosts.add(name)
        else: W.dav[name] = body; W.ghosts.discard(name)
        W.keep()
        if wrong in ("t500", "ghost"): return self.refuse(500, False)
        if wrong == "t503": return self.refuse(503, False)
        if wrong in ("tdrop", "half"): return self.cut()
        self.say(201)

    def dav_list(self, path, name):
        wrong = W.wrong("L")
        if self.plain(wrong, False): return
        if wrong == "redir": return self.say(301, more=[("Location", path.rstrip("/"))])
        if name not in W.folders: return self.refuse(404, False)
        files = W.dav
        if wrong == "stale": files = W.dav_past[max(0, len(W.dav_past) - 4)]
        if wrong == "empty": files = {}
        def form(p):
            if wrong == "percent": return "".join("%%%02x" % b if b in b"-._" else chr(b) for b in p.encode())
            if wrong == "upper": return p.upper()
            if wrong == "whole": return "HTTP://127.0.0.1" + p
            return p
        own = name.rstrip("/") if wrong == "percent" else name
        entry = lambda p, inner: "<D:response><D:href>%s</D:href>%s</D:response>" % (form(p), inner)
        ok = "<D:propstat><D:prop>%s</D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat>"
        out = [entry(own, ok % "<D:resourcetype><D:collection/></D:resourcetype>")]
        for n, d in sorted(files.items()):
            if not n.startswith(name): continue
            e = entry(n, ok % ("<D:resourcetype/><D:getcontentlength>%d</D:getcontentlength>" % len(d)))
            out += [e, e] if wrong == "dup" else [e]
        if wrong == "badentry": out.insert(1, entry(name + ("0" * 64 if "blobs" in name else "x.json"), "<D:status>HTTP/1.1 403 Forbidden</D:status>"))
        if wrong == "badform": out.insert(1, "<D:response><D:href>%s%%ZZ</D:href></D:response>" % name)
        self.say(207, ('<?xml version="1.0"?><D:multistatus xmlns:D="DAV:">%s</D:multistatus>' % "".join(out)).encode(), "application/xml")


if __name__ == "__main__":
    ThreadingHTTPServer.request_queue_size = 64
    ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
