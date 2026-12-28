"""The made-up crews of fixtures/crews/scripts.json: what the person starts, and what the made-up model of each agent says and
calls, round by round. Written again with `python3 tools/rewrite/crew-scenes.py fixtures/crews/scripts.json`, then played by
Kotlin (`CrewFixtureTest`) and by the port (`neue-runs/src/crews_played_tests.rs`).

A rule speaks for whoever's first message holds its `when`, the first that does. A round may wait `after` another rule was asked
so many times, or `rests` so long, for what begins as another is answered; and one that `holds` is never answered.

`beside` is what the person starts meanwhile, a moment after a rule was asked so often (`at`), once the crew is `over`, or before it: a self-study or the
writing pass in the panel, Shootout's reading of the deck, or a course's study, which goes on `until`. `crews`: a study runs as one."""
import json, sys

DECK = "lantern-deck"
ROLES = [{"card": c, "role": r} for r, cs in (("Light", ("Lantern Warden", "Lantern Keeper")), ("Rest", ("Tidecaller Nix", "Quiet Harbour", "Lantern Ward"))) for c in cs]

def call(name, **i): return {"name": name, "input": i}
def does(*calls, **more): return {"calls": list(calls), **more}
def says(words, **more): return {"say": words, **more}
def rule(name, when, *rounds): return {"name": name, "when": when, "rounds": list(rounds)}
def scene(name, brief, profile, *rules, **more):
    return {"name": name, "brief": brief, "profile": profile, "rules": list(rules), **more}

LOOK = {"name": "look-only", "budget": {"kind": "clock", "minutes": 30}}
WRITES = {"write": "allow", "outward": "allow", "destructive": "ask"}
FREE = {"name": "free-hand", "tiers": WRITES, "scope": ["*"], "budget": {"kind": "clock", "minutes": 30}}
STUDY = {**FREE, "name": "study", "scope": [f"deck:{DECK}"]}

def spawn(role, brief, **more): return call("agent_spawn", role=role, brief=brief, **more)
def wait(*ids, **more): return call("agent_wait", ids=list(ids), **more)
def play(title, notes):
    return call("playbook_write", deck_id=DECK, op="add", entries=[{"kind": "principle", "title": title, "body": notes, "sources": [{"ref": "the person"}]}])

GOOD = "Hold the Lantern Keeper until the other player has used their one answer, since it is the only body that brings the ward back."
MORE = "Open on the Lantern Colossus only when two bodies are left over, for the board without it still keeps the harbour lit."

scenes = [
    scene("two scouts, a note and their reports", "Count the lanterns.", LOOK,
        rule("deck", "Job one", does(call("calculate", expression="6*7"), after="root:3"), does(call("get_deck", deck_id=DECK), call("calculate", expression="3*14")), says("**Found**: forty-two, by calculate.")),
        rule("cards", "Job two", does(call("search_cards", query="Lantern"), after="deck:2"), does(call("nonsense")), says("**Found**: six of them.")),
        rule("root", "Count the lanterns",
            does(spawn("scout", "Job one: read the deck."), spawn("scout", "Job two: read the cards.")),
            does(call("agent_send", to="t1", text="Count the side deck too.")),
            does(wait()), does(call("agent_status"), call("agent_inbox")), says("Forty-two and six."))),
    scene("a claim refused, and one waited for", "Write the lanterns down.", STUDY,
        rule("first", "Job one", does(play("The Keeper waits", GOOD), after="root:3"),
            does(call("memory", action="add", scope="guide", text=MORE)), says("**Wrote**: one principle.")),
        rule("second", "Job two", does(play("The Colossus last", MORE)), says("**Wrote**: another.")),
        rule("root", "Write the lanterns down",
            does(spawn("worker", "Job one: the Keeper.", claims=[f"write playbook:{DECK}"])),
            does(spawn("worker", "Job three: never.", claims=[f"write playbook:{DECK}"], wait=False),
                 spawn("worker", "Job four: never.", claims=["write playbook:another-deck"]),
                 spawn("worker", "Job five: never.", claims=["write ui"]),
                 spawn("scout", "Job six: never.", claims=[f"write playbook:{DECK}"]),
                 spawn("worker", "Job two: the Colossus.", claims=[f"write playbook:{DECK}"])),
            does(wait()), says("Both are written.")),
        then=[["keep", 1], ["undo", 2], ["undo", 2]]),
    scene("a budget the person lets go on, and met", "Spend the oil.", {**LOOK, "budget": {"kind": "dollars", "dollars": 1.0}},
        rule("lamp", "Job one", does(call("calculate", expression="1+1"), usage=[100, 75000], after="root:2", rests=400), does(call("calculate", expression="2+2"), usage=[100, 27000]),
            does(call("calculate", expression="3+3"), usage=[100, 25000]), says("**Found**: two and four.", usage=[100, 10])),
        rule("root", "Spend the oil", does(spawn("scout", "Job one: burn.")), does(wait()), does(spawn("scout", "Job two: never.")), says("It is spent.")),
        priced=True, person=[True]),
    scene("a budget the person stops at", "Spend the oil.", {**LOOK, "budget": {"kind": "dollars", "dollars": 1.0}},
        rule("lamp", "Job one", does(call("calculate", expression="1+1"), usage=[100, 105000], after="root:2", rests=400), says("**Found**: two.", usage=[100, 10])),
        rule("root", "Spend the oil", does(spawn("scout", "Job one: burn.")), does(wait()), says("They stopped it.")),
        priced=True, person=[False]),
    scene("a budget that cannot be counted", "Spend the oil.", {**LOOK, "budget": {"kind": "dollars", "dollars": 1.0}},
        rule("root", "Spend the oil", does(call("calculate", expression="1+1")), says("It could not be counted."))),
    scene("one that stalls beside one that ends", "Wait for the wick.", LOOK,
        rule("slow", "Job one", does(call("calculate", expression="1+1")), {"holds": True}),
        rule("quick", "Job two", says("**Found**: nothing burns.")),
        rule("root", "Wait for the wick", does(spawn("scout", "Job one: the wick."), spawn("scout", "Job two: the ash.")), does(wait()), says("One of the two.")),
        stall=1200),
    scene("a write after reading outside waits for the person", "Learn from the others.", {**FREE, "tiers": {**WRITES, "outward": "ask"}},
        rule("reads", "Job one", does(call("course_search", query="keeper")), does(call("rulings", card="Lantern Keeper")), does(play("The Keeper waits", GOOD)), says("**Wrote**: one principle.")),
        rule("clean", "Job two", does(play("The Colossus last", MORE)), says("**Wrote**: another.")),
        rule("knows", "Job three", does(call("playbook_read", deck_id=DECK, ids=["principle-t8s27-1", "principle-1b6nn-2"])), says("**Found**: two of them.")),
        rule("root", "Learn from the others",
            does(spawn("worker", "Job two: the Colossus.", claims=[f"write playbook:{DECK}"])), does(wait()),
            does(call("memory", action="add", scope="agent", text="The harbour stays lit without the Colossus.")),
            does(spawn("worker", "Job one: the Keeper.", claims=[f"write playbook:{DECK}"])), does(wait("t2")),
            does(spawn("scout", "Job three: read it back.")), does(wait("t3")),
            does(call("memory", action="add", scope="agent", text="The Keeper waits for the one answer.")), says("Learnt.")),
        person=[False], then=[["keep", 3], ["undo", 4]], again=True),
    scene("a root that stops early is carried on", "Write the two parts.", {**FREE, "parts": ["Part one", "Part two"]},
        rule("root", "Write the two parts", says("I wrote part one."), does(call("todo_write", items=["[x] Part one", "[>] Part two"])), says("Part two is nearly there."),
            does(call("todo_write", items=["[x] Part one", "[x] Part two"])), says("Both parts are written."))),
    scene("a root that only says it is done is let go of", "Write the two parts.", {**FREE, "parts": ["Part one", "Part two"]},
        rule("root", "Write the two parts", *[says(f"It is done, for the {n} time.") for n in ("first", "second", "third", "fourth", "fifth", "sixth")])),
    *[scene(f"cut off in the night, its conversation opened {opened}", "Count through the night.",
        {**FREE, "name": "overnight", "tiers": {**WRITES, "destructive": "off"}, "asks": "assume", "resume": True},
        rule("done", "Job one", says("**Found**: three.")),
        rule("cut", "Job two", does(call("calculate", expression="6*7"), after="root:3"), does(call("get_deck", deck_id=DECK)), says("**Found**: forty-two, as before.", **more)),
        rule("root", "Count through the night", does(spawn("scout", "Job one: the lanterns.")), does(wait()), does(spawn("scout", "Job two: the oil.")), does(wait()), says("Three and forty-two.")),
        cut="cut:2", opened=opened) for opened, more in (("at once", {"after": "root:5"}), ("after its agents ended", {}))],
    *[scene(f"a self-study {how} beside a worker of the same deck", "Write the lanterns down.", {**FREE, "tiers": {**WRITES, "outward": "ask"}},
        rule("first", "Job one", does(call("course_search", query="keeper"), rests=2500, after="root:2"), does(play("The Keeper waits", GOOD), after=then), says("**Wrote**: one principle.")),
        rule("root", "Write the lanterns down", does(spawn("worker", "Job one: the Keeper.", claims=[f"write playbook:{DECK}"])), does(wait()), says("Never said.")),
        rule("study", "think out loud", does(call("playbook_read", deck_id=DECK, ids=["principle-1b6nn-1"])), does(play("The Colossus last", MORE)),
            does(call("memory", action="add", scope="guide", text=MORE)), says("Studied.")),
        beside=beside, crews=crews, then=[["keep", 1], ["undo", 1]])
      for how, crews, then, beside in (
          ("as a crew waits", True, "root:2", [{"does": "study", "at": "root:2"}, {"does": "study", "over": True}]),
          ("goes on", False, "study:3", [{"does": "study", "at": "root:2"}]))],
    scene("the writing pass beside a worker of the guide", "Write the lanterns down.", {**FREE, "tiers": {**WRITES, "outward": "ask"}},
        rule("first", "Job one", does(call("reader_guide", action="outline"), rests=1500, after="root:2"),
            does(call("memory", action="add", scope="guide", text=GOOD), after="writes:3"), says("**Wrote**: a line of the guide.")),
        rule("root", "Write the lanterns down", does(spawn("worker", "Job one: the guide.", claims=[f"write guide:{DECK}"])), does(wait()), says("Never said.")),
        rule("writes", "Intensity:", does(call("reader_guide", action="outline")),
            does(call("reader_guide", action="set_front", title="Lanterns in the fog", big_idea="Keep the harbour lit until the fog is gone.")), says("The front is written.")),
        beside=[{"does": "write", "at": "root:2"}], then=[["undo", 1]]),
    scene("Shootout reads the deck beside a crew that counts its dollars", "Spend the oil.", {**LOOK, "budget": {"kind": "dollars", "dollars": 1.0}},
        rule("lamp", "Job one", does(call("calculate", expression="1+1"), usage=[100, 50000], after="reads:2"), says("**Found**: two.", usage=[100, 10], rests=600)),
        rule("root", "Spend the oil", does(spawn("scout", "Job one: burn.")), does(wait()), says("Two.")),
        rule("reads", "Lantern", does(call("shootout_priors", leans=[{"role": "No such role", "step": 1, "why": "x"}], summary="s"), usage=[100, 90000]),
            does(call("shootout_priors", leans=[{"role": "Light", "step": 1, "why": "It burns."}], roles=ROLES, summary="They all burn."), usage=[100, 90000]), says("Read.")),
        beside=[{"does": "read", "at": "lamp:1"}], priced=True),
    scene("a course's study holds the deck before a worker asks for it", "Write the lanterns down.", STUDY,
        rule("first", "Job one", does(play("The Keeper waits", GOOD)), says("**Wrote**: one principle.")),
        rule("root", "Write the lanterns down",
            does(spawn("worker", "Job none: never.", claims=[f"write playbook:{DECK}"], wait=False)),
            does(spawn("worker", "Job one: the Keeper.", claims=[f"write playbook:{DECK}"])), does(wait()), says("Written.")),
        beside=[{"does": "course", "until": "root:3"}], crews=True),
    scene("how else an agent ends", "Send them all.", LOOK,
        rule("circles", "Job one", *[does(call("calculate", expression="1+1")) for _ in range(5)], says("Round and round.")),
        rule("short", "Job two", *[does(call("calculate", expression=f"{n}+1")) for n in range(6)], says("Never said.")),
        rule("silent", "Job three", says("")),
        rule("fails", "Job four", {"status": 400, "body": json.dumps({"error": {"message": "The lamp went out."}})}),
        rule("stopped", "Job five", {"holds": True}),
        rule("root", "Send them all",
            does(spawn("scout", "Job one: circles."), spawn("scout", "Job two: long.", steps=3), spawn("scout", "Job three: silence.")), does(wait()),
            does(spawn("scout", "Job four: fails.")), does(wait("t4")), does(spawn("scout", "Job five: stopped.")), does(call("agent_cancel", ids=["t5"]), after="stopped:1"),
            does(wait("t5")), does(spawn("nobody", "Job six: never."), spawn("scout", " ")), says("All of them."))),
]
json.dump({"format": 1, "scenes": scenes}, open(sys.argv[1], "w"), indent=1, ensure_ascii=False, sort_keys=True)
open(sys.argv[1], "a").write("\n")
