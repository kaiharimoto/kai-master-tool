"""The made-up trials of fixtures/lab/trials.json: what is asked of the harness lab and what a made-up model answers. Written
again with `python3 tools/rewrite/lab-scenes.py fixtures/lab/trials.json`, and then played by Kotlin (`LabFixtureTest`)."""
import json, sys

DECK = "lantern-deck"
def call(tool, /, **i): return {"name": tool, "input": i}
def guide(action, /, **i): return call("reader_guide", action=action, **i)
def text(t): return {"type": "text", "text": t}
def section(title, *blocks): return {"title": title, "blocks": list(blocks)}
def chapter(title, *sections, **more): return {"title": title, "sections": list(sections), **more}
def write(c, **more): return guide("write_chapter", chapter=c, **more)
def line(name, *steps): return {"type": "line", "line": {"name": name, "steps": [{"card": c, "action": a, "stoppedBy": s} for c, a, s in steps]}}

ROLES = [{"name": "Starters", "cards": [{"card": "Lantern Warden", "copies": 3}, {"card": "Lantern Keeper", "copies": 2}]},
         {"name": "Payoffs", "cards": [{"card": "Lantern Ward", "copies": 1}, {"card": "Quiet Harbour", "copies": 1}]}]
WARD = line("The warden's walk", ("Lantern Warden", "Normal Summon: add Lantern Keeper.", ["Tidecaller Nix"]),
            ("Lantern Keeper", "Special Summon: add Lantern Ward.", []))
LINES = chapter("Lines", section("Warden first", text("Open [[Lantern Warden]] and add [[Lantern Keeper]]."), WARD), summary="How the deck opens.")
AGAIN = chapter("Lines", section("Keeper first", text("Hold [[Lantern Keeper]] until the harbour is set."), WARD), summary="Another way to open.")
FRONT = guide("set_front", title="The Lantern Handbook", big_idea="Light one, keep the rest.", roles=ROLES)
OUTLINE = guide("set_outline", chapters=[{"title": "Opening"}, {"title": "Lines"}, {"title": "Against the field"}])

def talk(*rounds, say="Written.", **more):
    return {"rounds": [list(r) if isinstance(r, (list, tuple)) else [r] for r in rounds], "say": say, **more}
def verdict(teaches, reads, why, **more):
    return talk(say=json.dumps({"teaches": teaches, "reads": reads, "why": why}), **more)

WRITER = talk(
    call("skill_view", name="Write guide"), [FRONT, call("todo_write", items=["[x] The front", " ", "Lines", "[X] The outline"])], OUTLINE,
    [write(LINES), call("memory", action="add", scope="guide", text="The warden opens the deck.")],
    [call("web_search", query="lantern"), call("get_deck"), call("hand_odds", copies=5), call("memory_read", scope="guide", query="warden")],
    [call("memory", action="add", scope="guide", text="It opens 73.1% of hands."), call("memory", action="replace", scope="guide", old_text="Game plan", text="Game plan: the warden, then the keeper."),
     call("memory_read", scope="user"), call("memory", action="add", scope="user", text="They like short books.")],
    say="Written: Lines. Left: Opening, Against the field.", served="scripted-1", usage=[1000, 200, 3000])
OTHER = talk(
    [FRONT, call("skill_view", name="nothing-like-it"), call("memory", action="forget", scope="guide"), call("memory", action="remove", scope="guide", old_text="Side"),
     call("memory", action="remove", scope="guide"), call("memory", action="add", scope="guide"), call("memory", action="replace", scope="guide", text="x"),
     call("memory", action="replace", scope="guide", old_text="Game plan"), call("memory", action="replace", scope="guide", old_text="no such words", text="y")],
    [OUTLINE, write(chapter("Lines", section("Bad", text("Open [[No Such Lantern]].")))), guide("nothing")],
    [write(AGAIN), call("get_siding"), call("get_deck", deck_id="tide-deck"), call("card_info", cards=["Lantern Warden"]), call("calculate", expression="2^10"),
     call("memory", action="add", scope="guide", text="It is 1024 to one."), call("list_webs"), call("search_cards", query="lantern"), call("resolve_cards", names=["lantern wardn"])],
    [call("open_deck", deck_id="tide-deck"), call("playbook_search", query="warden"), call("playbook_read", id="e1"), call("mcp__neue__get_deck"), call("get_web", web_id="none")],
    say="Written: Lines.", served="scripted-2", usage=[2000, 100, 0])

BOOK = json.dumps({"title": "The Lantern Handbook", "bigIdea": "Light one.", "roles": ROLES, "chapters": [
    {"id": "opening", "title": "Opening", "summary": "The first turn.", "sections": [{"id": "s1", "title": "What to open", "blocks": [{"type": "text", "id": "b1", "text": "Open the warden."}]}]}],
    "updatedAt": 1765000000000})
FILES = {
    f"ai/guides/{DECK}.md": "# The guide to Lanterns\n\n- Game plan: open on Lantern Warden.\n- Side: the snare comes in against Tide.\n",
    f"ai/guides/{DECK}.book.json": BOOK,
    f"ai/decks/{DECK}.md": "# Lanterns\n\n- The harbour is a flex slot.\n",
    "ai/USER.md": "# You\n\n- They play on Sundays.\n",
    "ai/MEMORY.md": "# Notes\n\n- Say the odds first.\n",
    "ai/SOUL.md": "# Nova\n\nYou are Nova, and love duelling. Duelling is best.\n",
    "ai/skills/short-books/SKILL.md": "---\nname: short-books\ndescription: Write short.\n---\n\nKeep a chapter to a page.\n",
    f"ai/playbooks/{DECK}.json": json.dumps({"deckId": DECK, "entries": []}),
}
def ai(**more):
    return {"connections": [{"id": "made-up", "provider": "custom", "model": "made-up", "baseUrl": "http://127.0.0.1:1/v1"},
                            {"id": "priced", "provider": "openai", "model": "gpt-4o-mini"}, {"id": "reads", "provider": "custom", "model": "reader", "baseUrl": "http://127.0.0.1:1/v1"},
                            {"id": "plan", "provider": "claude-code", "model": ""}, {"id": "box", "provider": "codex", "model": ""}, {"id": "odd", "provider": "nobody", "model": "x"},
                            {"id": "deep", "provider": "custom", "model": "deep", "baseUrl": "https://api.deepseek.com/v1"}, {"id": "small", "provider": "custom", "model": "small", "baseUrl": "http://127.0.0.1:1/v1", "window": 9000}],
            "active": "made-up", **more}
def plan(id, *arms, **more):
    return {"id": id, "deckId": DECK, "connection": "made-up", "arms": list(arms), "repeats": 1, "seed": 7, "why": "A/A", **more}
def variant(id, note="Another way.", **more): return {"variant": json.dumps({"id": id, "note": note, **more})}
SAME = variant("same", "The baseline again under another name.")
YES = {"allowed": True}
def decision(d, trial, v="same", evidence="chosen, 1 of 1"): return {"decide": {"variant": v, "decision": d, "trial": trial, "evidence": evidence, "by": "claude for kai"}}

scenes = [
    {"name": "a trial from its making to the guide", "files": FILES, "ai": ai(persona="chessy", catMode=True), "talks": [
        WRITER, OTHER,
        verdict("first", "second", "The first walks a line."), verdict("first", "tie", "The first again."),
        OTHER, WRITER, verdict("neither", "tie", "Hard to say."), talk(say="No line of it is JSON."),
     ], "steps": [
        {"make": plan("one", "baseline", "same")}, variant("baseline"), {"variant": "{"}, variant("same", note=""), variant("wide", tools={"add": ["web_search"]}),
        variant("same", prompt=[{"op": "replace_section", "section": "No such heading", "text": "x"}]), SAME,
        {"make": plan("ONE", "baseline", "baseline")}, {"make": plan("two", "baseline", "same", deckId="gone")}, {"make": plan("two", "baseline", "same", connection="gone")},
        {"make": plan("two", "baseline", "same", connection="plan")}, {"make": plan("two", "baseline", "same", connection="box")}, {"make": plan("two", "baseline", "same", connection="odd")},
        {"make": plan("two", "baseline", "same", judge="box")}, {"make": plan("two", "baseline", "same", judge="gone")},
        {"make": plan("one", "baseline", "same", judge="reads", repeats=2)}, {"make": plan("one", "baseline", "same")},
        {"start": "gone"}, {"start": "one"}, {"lab": YES}, {"busy": True}, {"start": "one"}, {"busy": False}, {"next": "one"}, {"start": "one"},
        {"runs": "one"}, {"reading": "one"}, {"status": 1}, {"picks": "one"}, decision("adopt", "one"), decision("adopt", "gone"), decision("keep", "one"),
        {"next": "one"}, {"verdict": ["one", 0, 1, "left", "tie", "clearer"]}, {"verdict": ["one", 0, 1, "right", "tie", "changed"]}, {"verdict": ["one", 0, 3, "left", "tie", ""]},
        {"verdict": ["one", 0, 2, "first", "tie", ""]}, {"verdict": ["gone", 0, 2, "left", "tie", ""]}, {"verdict": ["one", 5, 1, "left", "tie", ""]}, {"next": "one"},
        {"verdict": ["one", 0, 2, "right", "left", "w" * 700]}, {"next": "one"}, {"verdict": ["one", 1, 1, "tie", "right", ""]}, {"verdict": ["one", 1, 2, "right", "right", ""]}, {"next": "one"},
        {"seen": "one"}, {"seen": "one"}, {"pick": ["one", 0, "same", "same", "it teaches"]}, {"pick": ["one", 1, None, None, ""]}, {"picks": "one"}, {"reading": "one"},
        decision("adopt", "one"), decision("adopt", "one"), {"pick": ["one", 1, "baseline", "baseline", "clearer"]}, {"pick": ["one", 0, "baseline", None, "on another day"]}, decision("reject", "one"), decision("revert", "one"),
        {"adoptable": ["one", "00-baseline"]}, {"adoptable": ["one", "09-gone"]}, {"keep": ["gone", "00-baseline", 0]}, {"keep": ["one", "09-gone", 0]}, {"keep": ["one", "00-baseline", 9]},
        {"undo": ["one", "00-baseline", "Lines"]}, {"keep": ["one", "00-baseline", 0]}, {"keep": ["one", "00-baseline", 0]}, {"undo": ["one", "00-baseline", "Lines"]},
        {"keep": ["one", "01-same", 0]}, {"edit": ["Lines", "Their own words."]}, {"undo": ["one", "01-same", "Lines"]}, {"keep": ["one", "00-baseline", 0]},
        {"deck": [1, 1, 2, 2, 13, 4, 6]}, {"keep": ["one", "00-baseline", 0]}, {"make": plan("two", "baseline", "same")}, {"status": 1},
        {"put": {f"ai/guides/{DECK}.book.json": "{\"format\": 9"}}, {"undo": ["one", "01-same", "Lines"]}, {"make": plan("three", "baseline", "same")}, {"make": plan("three", "baseline", "same", startFrom="empty")},
     ]},
    {"name": "a chapter written again, a pair each", "files": FILES, "ai": ai(), "lab": YES, "web": True, "talks": [
        talk(guide("read_chapter", id="opening"), write({**chapter("Opening", section("The first turn", text("Open [[Lantern Warden]].")), summary="What to open."), "id": "opening"}, base="<base>"), served="scripted-1"),
        talk(guide("read_chapter", chapter="opening"), say="Nothing to change."),
        talk(write(LINES)), talk(OUTLINE, write(LINES)),
     ], "steps": [
        SAME, {"make": plan("chapters", "baseline", "same", chapters=["Opening", "Lines"], repeats=2, intensity="standard")}, {"start": "chapters"},
        {"runs": "chapters"}, {"reading": "chapters"}, {"adoptable": ["chapters", "00-baseline"]}, {"keep": ["chapters", "00-baseline", 0]}, {"undo": ["chapters", "00-baseline", "Opening"]},
        {"keep": ["chapters", "00-baseline", 0]}, {"keep": ["chapters", "02-same", 0]},
        {"undo": ["chapters", "00-baseline", "Opening"]}, {"edit": ["Opening", "Their own words."]}, {"keep": ["chapters", "00-baseline", 0]}, {"put": {f"ai/guides/{DECK}.book.json": BOOK}}, {"undo": ["chapters", "02-same", "Lines"]}, {"next": "chapters"},
        {"put": {"lab/trials/chapters/runs/00-baseline/book.json": "not a book"}}, {"next": "chapters"}, {"adoptable": ["chapters", "00-baseline"]},
     ]},
    {"name": "every way a run is made another", "files": FILES, "ai": ai(), "lab": YES, "web": True, "talks": [
        # The whole of a variant's options, against the shipped run on a small window.
        talk(FRONT, OUTLINE, call("search_cards", query="lantern"), call("card_info", cards=["Lantern Warden", "Lantern Keeper", "Tidecaller Nix"]), write(LINES), call("get_deck"), call("get_deck")),
        talk(FRONT, OUTLINE, call("search_cards", query="lantern"),
             write(chapter("Lines", section("Warden first", text("Open [[Lantern Warden]]."), WARD), section("The odds", text("It opens in 12.3% of hands.")), section("The facts", text("Three copies of [[Lantern Warden]].")))),
             call("get_deck"), call("memory_read", scope="guide"), call("card_info", cards=["Lantern Warden"]), call("card_info", cards=["Lantern Keeper"])),
        # What the checklist asks for.
        talk(write(LINES), say="Done, as far as it goes."), talk(FRONT, say="All there."), talk(say="Nothing at all."),
        talk(*[call("get_deck")] * 5),
     ], "steps": [
        variant("whole", "Every option.", gap="H", brief="Write it short.", skillsInPrompt=["short-books"], skills=[{"name": "short-books", "old": "a page", "new": "half a page"}],
                prompt=[{"op": "add_section", "section": "", "heading": "Short", "text": "Write it short."}], tools={"remove": ["web_search"], "describe": {"get_deck": "The deck, as it is."}},
                loop={"maxSteps": 7, "resultCap": 1000, "pruneAt": 0.3, "pruneKeep": 2, "pruneTo": 200, "effort": "high", "intensity": "deep", "clear_written": True, "partial_chapters": True, "facts_up_front": True, "steps_left": 3}),
        {"make": plan("options", "baseline", "whole", connection="small")}, {"start": "options"}, {"runs": "options"},
        variant("checks", "Checked at its end.", loop={"verify": True}), {"make": plan("checks", "checks", "baseline", connection="deep", startFrom="empty")}, {"start": "checks"}, {"runs": "checks"},
        variant("few", "Few rounds.", loop={"maxSteps": 3, "effort": "max", "verify": True}, tools={"only": ["get_deck", "calculate"]}), {"make": plan("few", "few", "checks", connection="deep", brief="textbook", focusCard="Lantern Ward")}, {"start": "few"}, {"runs": "few"}, {"reading": "few"},
     ]},
    {"name": "a trial stopped, spent, void and carried on", "files": FILES, "ai": ai(), "lab": {**YES, "runTokens": 20000, "dayTokens": 45000}, "talks": [
        talk(call("get_deck"), call("get_deck")), talk(write(LINES), usage=[100, 10, 40]), talk(call("get_deck"), usage=[30000, 1, 0]),
        talk(call("get_deck")), talk(say="Again."), talk(say="So it is."),
     ], "steps": [
        SAME, {"make": plan("broken", "baseline", "same", repeats=2)}, {"start": "broken", "at": 2, "does": "stop"}, {"runs": "broken"}, {"start": "broken", "at": 2, "does": "busy"}, {"runs": "broken"}, {"busy": False},
        {"start": "broken"}, {"runs": "broken"}, {"status": 1}, {"reading": "broken"}, {"start": "broken"}, {"lab": {**YES, "runTokens": 20000, "dayTokens": 1000000}},
        {"put": {"lab/variants/same.json": "gone"}}, {"start": "broken"}, SAME, {"deck": [1, 1, 2, 2, 13, 4, 6]}, {"start": "broken"}, {"deck": [1, 1, 1, 2, 2, 13, 6]}, {"start": "broken"}, {"runs": "broken"}, {"start": "broken"},
     ]},
    {"name": "a trial with a price, a weak judge and a model that fails", "files": {}, "ai": ai(), "lab": {**YES, "runCents": 1, "dayCents": 40}, "talks": [
        talk(call("get_deck"), usage=[1000, 100, 0], served="gpt-4o"), talk(say="No key.", fail="Its key was refused."), verdict("first", "second", "One is empty.", usage=[4000, 40, 0]), verdict("second", "first", "One is empty."),
        talk(call("get_deck"), usage=[4000, 100, 0], served="gpt-4o"), talk(say="Fine.", served="nobody-knows"), talk(fail="It would not answer.", say=""), verdict("tie", "tie", "Both."),
     ], "steps": [
        SAME, {"make": plan("priced", "baseline", "same", connection="priced", judge="priced", repeats=2)}, {"start": "priced"}, {"runs": "priced"}, {"reading": "priced"}, {"status": 1},
        {"unplug": "priced"}, {"make": plan("other", "baseline", "same", judge="reads")}, {"start": "priced"}, {"lab": {**YES, "dayCents": 1}}, {"start": "other"}, {"lab": {**YES, "totalCents": 1}}, {"start": "other"}, {"lab": {"allowed": False}}, {"start": "other"},
     ]},
    {"name": "a trial of a deck with nothing written", "files": {}, "ai": ai(), "lab": YES, "talks": [talk(call("memory", action="add", scope="guide", text="The first note.")), talk(say="Nothing.")], "steps": [
        SAME, {"make": plan("blank", "baseline", "same", intensity="deep")}, {"start": "blank"}, {"runs": "blank"}, {"adoptable": ["blank", "00-baseline"]},
        {"put": {"lab/trials/blank/snapshot.json": "{"}}, {"start": "blank"}, {"next": "blank"}, {"keep": ["blank", "00-baseline", 0]},
     ]},
]
out = "{\"format\":1,\n\"scenes\":[\n" + ",\n".join(
    "{\"name\":" + json.dumps(s["name"]) + "".join(",\n\"" + k + "\":" + (("[\n" + ",\n".join(json.dumps(x, ensure_ascii=False, sort_keys=k == "talks") for x in v) + "\n]") if k in ("talks", "steps") else json.dumps(v, ensure_ascii=False)) for k, v in s.items() if k != "name") + "}"
    for s in scenes) + "\n]}\n"
open(sys.argv[1], "w").write(out)
