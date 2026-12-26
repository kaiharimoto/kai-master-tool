#!/usr/bin/env python3
"""What a provider answers on its bad days, as the bytes it sends: fixtures/ai/bad-days.json, which both apps' tests are answered
with (Kotlin's BadDaysTest, Rust's bad_days_tests). Run from anywhere; it writes the file whole."""
import json, os

OK = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n"


def fails(status, body, more=""):
    body = body if isinstance(body, str) else json.dumps(body)
    kind = "application/json" if body[:1] in "[{" else "text/html"
    return f"HTTP/1.1 {status}\r\nContent-Type: {kind}\r\n{more}Content-Length: {len(body.encode())}\r\nConnection: close\r\n\r\n{body}"


def openai(*chunks, done=True):
    return "".join(f"data: {json.dumps(c, ensure_ascii=False)}\n\n" for c in chunks) + ("data: [DONE]\n\n" if done else "")


def delta(d, finish=None):
    return {"choices": [{"delta": d, "finish_reason": finish}]}


def call(index, id, name, args):
    c = {"index": index, "function": {}}
    if id is not None: c["id"] = id
    if name is not None: c["function"]["name"] = name
    if args is not None: c["function"]["arguments"] = args
    return delta({"tool_calls": [c]})


USED = {"choices": [], "usage": {"prompt_tokens": 100, "completion_tokens": 10}}


def event(kind, **of):
    return f"event: {kind}\ndata: {json.dumps({'type': kind, **of}, ensure_ascii=False)}\n\n"


START = event("message_start", message={"id": "m", "type": "message", "role": "assistant", "model": "lamp", "content": [],
                                        "stop_reason": None, "stop_sequence": None, "usage": {"input_tokens": 100, "output_tokens": 1}})


def text(n, words, stop=True):
    return (event("content_block_start", index=n, content_block={"type": "text", "text": ""}) +
            event("content_block_delta", index=n, delta={"type": "text_delta", "text": words}) +
            (event("content_block_stop", index=n) if stop else ""))


def use(n, id, name, args, stop=True):
    return (event("content_block_start", index=n, content_block={"type": "tool_use", "id": id, "name": name, "input": {}}) +
            event("content_block_delta", index=n, delta={"type": "input_json_delta", "partial_json": args}) +
            (event("content_block_stop", index=n) if stop else ""))


def ends(why):
    return event("message_delta", delta={"stop_reason": why, "stop_sequence": None}, usage={"output_tokens": 10}) + event("message_stop")


ONE = '{"action":"add","scope":"agent","text":"One lantern."}'
TWO = '{"action":"add","scope":"agent","text":"Two lanterns."}'
out = []


def day(name, wire, *replies, stop=False):
    """`replies` in turn, each its bytes, or [bytes, how many of the last are never sent, whether the line then stays open]."""
    replies = [[r, 0, False] if isinstance(r, str) else r for r in replies]
    out.append({"name": name, "wire": wire, "stop": stop,
                "replies": [{"says": s, "short": n, "hangs": h} for s, n, h in replies]})


for wire in ("openai", "anthropic"):
    a = wire == "anthropic"
    err = lambda kind, words: {"type": "error", "error": {"type": kind, "message": words}} if a else {"error": {"message": words, "type": kind}}
    busy = err("rate_limit_error", "Too many lanterns at once.")
    day("busy once", wire, fails("429 Too Many Requests", busy))
    day("busy, and says for how long", wire, fails("429 Too Many Requests", busy, "Retry-After: 2\r\n"))
    day("busy for an hour", wire, *[fails("429 Too Many Requests", busy, "Retry-After: 3600\r\n")] * 4)
    day("busy for minutes", wire, *[fails("529 Overloaded" if a else "503 Service Unavailable", err("overloaded_error", "Overloaded"))] * 4)
    day("a page of the web in its place", wire, *[fails("502 Bad Gateway", "<html><head><title>502 Bad Gateway</title></head><body><center><h1>502 Bad Gateway</h1></center></body></html>")] * 4)
    day("nothing left to pay with", wire, *[fails("400 Bad Request" if a else "429 Too Many Requests",
        err("invalid_request_error" if a else "insufficient_quota", "Your credit balance is too low." if a else "You exceeded your current quota, please check your plan and billing details."))] * 4)
    calls = START + use(0, "t1", "memory", ONE) + ends("tool_use") if a else openai(call(0, "t1", "memory", ONE), delta({}, "tool_calls"), USED)
    day("the key refused in the middle", wire, OK + calls, fails("401 Unauthorized", err("authentication_error", "invalid x-api-key")))
    day("too long", wire, *[fails("400 Bad Request", err("invalid_request_error", "prompt is too long: 210000 tokens > 200000 maximum" if a else
        "This model's maximum context length is 8192 tokens. However, your messages resulted in 9001 tokens."))] * 3)
    day("busy in the middle of its first event", wire, OK + (event("error", error={"type": "overloaded_error", "message": "Overloaded"}) if a else
        openai({"error": {"code": 503, "message": "Overloaded"}}, done=False)))
    day("busy after its first words", wire, OK + (START + text(0, "The lanterns", stop=False) + event("error", error={"type": "overloaded_error", "message": "Overloaded"}) if a else
        openai(delta({"content": "The lanterns"}), {"error": {"code": 503, "message": "Overloaded"}}, done=False)))
    if a:
        think = (START + event("content_block_start", index=0, content_block={"type": "thinking", "thinking": "", "signature": ""}) +
                 event("content_block_delta", index=0, delta={"type": "thinking_delta", "thinking": "Three, or four?"}))
    else:
        think = openai(delta({"reasoning_content": "Three, or four?"}), done=False)
    day("cut while it thinks", wire, OK + think)
    day("busy while it thinks", wire, OK + think + (event("error", error={"type": "overloaded_error", "message": "Overloaded"}) if a else
        openai({"error": {"code": 503, "message": "Overloaded"}}, done=False)))
    # On the other wire Kotlin's client may lose what it had read with the line, and asks again: either is right.
    if a: day("the line lost while it thinks", wire, [OK.replace("Connection: close", "Content-Length: 100000") + think, 0, False])
    if a:
        day("cut in the middle of a call", wire, OK + START + use(0, "t1", "memory", ONE[:24], stop=False))
    else:
        day("busy in the middle of a call", wire, OK + openai(call(0, "t1", "memory", ONE[:24]), {"error": {"code": 503, "message": "Overloaded"}}, done=False))
        day("in arrears, by a number of its own", wire, OK + openai({"error": {"code": "1113", "message": "Your account is in arrears."}}, done=False))
        day("a balance of nothing", wire, fails("402 Payment Required", {"error": {"message": "Insufficient Balance", "code": "invalid_request_error"}}))
        day("a page of words in an error", wire, fails("400 Bad Request", {"error": {"message": "No.\r2026-12-26 10:00:00  closed\n" + "lantern " * 60000}}))
    day("refused", wire, OK + (START + ends("refusal") if a else openai(delta({}, "content_filter"), USED)))
    day("refused in the middle of a call", wire, OK + (START + use(0, "t1", "memory", ONE[:24], stop=False) + ends("refusal") if a else
        openai(call(0, "t1", "memory", ONE[:24]), delta({}, "content_filter"), USED)))
    day("refused before a call's input", wire, OK + (START + use(0, "t1", "undo", "", stop=False) + ends("refusal") if a else
        openai(call(0, "t1", "undo", ""), delta({}, "content_filter"), USED)))
    day("at its length in the middle of a call", wire, OK + (START + text(0, "Written: ") + use(1, "t1", "memory", ONE[:24]) + ends("max_tokens") if a else
        openai(delta({"content": "Written: "}), call(0, "t1", "memory", ONE[:24]), delta({}, "length"), USED)))
    day("at its length before a call's input", wire, OK + (START + use(0, "t1", "undo", "") + ends("max_tokens") if a else
        openai(call(0, "t1", "undo", ""), delta({}, "length"), USED)))
    words = START + text(0, "Hang three ランタン", stop=False) if a else openai(delta({"content": "Hang three ランタン"}), done=False)
    day("silent for ever after its first words", wire, [OK + words, 0, True], stop=True)
    day("silent for ever", wire, [OK, 0, True], stop=True)
    day("cut in the middle of a character", wire, [OK + words, 7 if a else 9, False])
    day("cut in the middle of a character before any word", wire, [OK + words, len(words.encode()) - words.encode().index("ラ".encode()) - 1, False])
    day("cut after its words", wire, OK + words)
    whole = START + text(0, "Hang three.") + ends("end_turn") if a else openai(delta({"content": "Hang three."}), delta({}, "stop"), USED)
    odd = event("lantern_lit", brightness={"of": 3}) if a else openai({"object": "lantern.lit", "brightness": 3}, done=False)
    day("an event nobody knows", wire, OK + odd + ": a remark\n\nretry: 10\n\n" + whole.replace(START, START + odd) + odd)
    if a:
        day("a block and a delta nobody knows", wire, OK + START + event("content_block_start", index=0, content_block={"type": "lantern", "lit": True}) +
            event("content_block_delta", index=0, delta={"type": "lantern_delta", "lit": False}) + event("content_block_stop", index=0) + text(1, "Hang three.") + ends("end_turn"))
        day("a reason to stop nobody knows", wire, OK + START + text(0, "Hang three.") + ends("lantern_out"))
    day("nothing at all", wire, OK + (START + ends("end_turn") if a else openai(delta({}, "stop"), USED)))
    day("not a byte", wire, *[[OK, 0, False]] * 3)
    day("the line closed with nothing said", wire, *["", "", ""])
    two = lambda x, y: START + use(0, x, "memory", ONE) + use(1, y, "memory", TWO) + ends("tool_use") if a else openai(
        call(0, x, "memory", ONE), call(1, y, "memory", TWO), delta({}, "tool_calls"), USED)
    if not a:  # Anthropic names every call itself.
        day("one id for two calls", wire, OK + two("t1", "t1"))
        day("the same id a round later", wire, OK + calls, OK + calls.replace("One lantern", "Two lanterns"))
        day("one index for two calls", wire, OK + openai(call(0, "t1", "memory", ONE), call(0, "t2", "memory", TWO), delta({}, "tool_calls"), USED))
        day("an error in a list, as Google sends it", wire, *[fails("503 Service Unavailable", [{"error": {"code": 503, "message": "The model is overloaded.", "status": "UNAVAILABLE"}}])] * 4)
        day("a key refused as Google does", wire, fails("400 Bad Request", [{"error": {"code": 400, "message": "API key not valid. Please pass a valid API key.", "status": "INVALID_ARGUMENT"}}]))

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "fixtures", "ai")
os.makedirs(root, exist_ok=True)
with open(os.path.join(root, "bad-days.json"), "w") as f:
    f.write(json.dumps(out, ensure_ascii=False, indent=1) + "\n")
print(len(out), "days")
