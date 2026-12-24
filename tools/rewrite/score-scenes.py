"""The made-up sets of fixtures/scores/asked.json: questions with known answers, and what a made-up model says to them. Written
again with `python3 tools/rewrite/score-scenes.py fixtures/scores/asked.json`, and then played by Kotlin (`ScoreFixtureTest`).
A puzzle, an optimization and a picture are the app's own, named by their ids alone."""
import json, sys

def call(tool, /, **i): return {"name": tool, "input": i}
def talk(*rounds, say="", **more): return {"rounds": [list(r) if isinstance(r, (list, tuple)) else [r] for r in rounds], "say": say, **more}
def item(id, prompt, **grader): return {"id": id, "prompt": prompt, "grader": grader}
def mine(set, id): return {"of": set, "id": id}
ODDS = item("odds", "How likely is it to open a Lantern Warden?", percent=[0.7134, 1])
YES = item("yes", "Is Lantern Warden a monster?", yesNo=True)
MANY = item("many", "How many cards does Hollow Archive draw?", number=2)
LIST = item("list", "Read this list: three of Lantern Warden, two of Hollow Archive.", decklist={"Lantern Warden": 3, "Hollow Archive": 2})
def claims(*all): return "```json\n" + json.dumps({"claims": [dict(claim=c, verdict=v, correction=k, source=s) for c, v, k, s in all]}) + "\n```"

scenes = [
    {"name": "a set asked twice an item", "steps": [
        {"run": {"set": "made", "title": "Made up", "items": [ODDS, YES, MANY, LIST]}, "tries": 2, "talks": [
            talk([call("calculate", expression="0.7134*100"), call("card_info", cards=["Lantern Warden"])], [call("edit_deck", add=["Lantern Warden"]), call("mcp__neue__calculate", expression="1/3")], say="I counted.\nANSWER: 71.3%", usage=[1000, 200, 3000]),
            talk(say="ANSWER: 70%"), talk(say="**ANSWER: yes**"), talk(fail="It would not answer."), talk(say="It draws two."), talk(say="ANSWER: 2"),
            talk(say="ANSWER:\n3 Lantern Warden\n2 Hollow Archive"), talk(say="ANSWER:\n3 Lantern Warden\n" + "x" * 500)]},
        {"run": {"set": "made", "title": "Made up", "items": [YES, MANY, ODDS]}, "tries": 1, "stop": 2, "talks": [talk(say="ANSWER: no"), talk(say="ANSWER: 2")]},
        {"run": {"set": "made", "title": "Made up", "items": [YES]}, "tries": 1, "stop": 1, "talks": [talk(say="ANSWER: no")]},
        {"run": {"set": "none", "title": "None", "items": []}, "tries": 1, "talks": []},
     ]},
    {"name": "mistakes planted for the checker", "steps": [
        {"run": {"set": "planted-errors", "title": "Planted", "checker": True, "items": [
            item("wrong", "Lantern Warden is a Level 7 monster. You open it 34% of the time.", planted=[True, ["Level"]]), item("clean", "Lantern Warden is a Level 4 monster, as [[Lantern Warden]] says.", planted=[False, []]),
            item("missed", "Hollow Archive draws 3 cards.", planted=[True, ["draw"]])]}, "tries": 1, "talks": [
            talk([call("card_info", cards=["Lantern Warden"]), call("edit_deck", add=["x"]), call("calculate", expression="34")], say=claims(("It is Level 7", "wrong", "It is Level 4", "card_info"), ("34%", "ok", "", "calculate")), usage=[500, 50, 0]),
            talk(say=claims(("It is Level 4", "wrong", "No", "memory"))), talk(say="It looks right to me.")]},
     ]},
    {"name": "puzzles and a deck to better, each on its own table", "steps": [
        {"run": {"set": "puzzles", "title": "Puzzles", "items": [mine("puzzles", "p01"), mine("puzzles", "p02"), mine("puzzles", "p04")]}, "tries": 1, "talks": [
            talk(call("duel_state"), call("duel_moves"), call("duel_act", ops=["bp", "a m1 direct", "a m2 direct"]), say="Solved."), talk(call("duel_act", ops=["ep"]), call("card_info", cards=["x"]), say="I pass."), talk(say="No idea.")]},
        {"run": {"set": "optimization", "title": "Optimization", "items": [mine("optimization", "brick-for-starter"), mine("optimization", "ALL")]}, "tries": 1, "talks": [
            talk(call("get_deck"), call("hand_odds", group="Starters", turn="first"), call("deck_propose", why="more starters"), call("nothing"), say="Done."), talk(*[call("get_deck")] * 20, say="Done.")]},
     ]},
    {"name": "decklists read from pictures", "steps": [
        {"run": {"set": "decklist-pictures", "title": "Decklists in pictures", "items": [{**mine("decklist-pictures", "FIRST")}]}, "tries": 1, "talks": [talk(say="ANSWER: 3 of nothing")]},
        {"run": {"set": "decklist-pictures", "title": "Decklists in pictures", "items": [{**mine("decklist-pictures", "FIRST")}]}, "tries": 1, "model": "deepseek-chat", "provider": "deepseek", "talks": []},
        {"run": {"set": "made", "title": "Made up", "items": [YES]}, "tries": 1, "loops": True, "talks": []},
     ]},
    {"name": "a lead with scouts against one loop", "steps": [
        {"crew": [ODDS, YES, MANY], "price": [1.0, 5.0], "talks": {
            "0": [talk(call("scouts", questions=["", "What is Lantern Warden?"]), say="ANSWER: 71.3%", usage=[1000, 100, 0]), talk([call("scouts", questions=[" "]), call("open_deck", deck_id="x")], call("scouts", questions=["Is it?"]), call("scouts", questions=["Again?"]), say="ANSWER: yes"), talk(call("scouts", questions=["How many?"]), say="ANSWER: 2", usage=[130000, 10, 0])],
            "1": [talk(call("card_info", cards=["Lantern Warden"]), call("edit_deck"), say="It is a monster."), talk(say="Yes.", usage=[121000, 10, 0]), talk(call("calculate", expression="1+1"), fail="It broke.", failAt=1)],
            "2": [talk(say="ANSWER: 71.3%"), talk(say="ANSWER: no"), talk(say="ANSWER: 2", usage=[120001, 0, 0])]}},
        {"crew": [YES], "price": None, "talks": {"0": [talk(say="ANSWER: yes")], "1": [], "2": [talk(say="ANSWER: yes")]}},
     ]},
    {"name": "an advised model against one alone", "steps": [
        {"advisor": [ODDS, YES], "price": [1.0, 5.0], "talks": {
            "0": [talk(call("consult", question="How likely?", refs=["Lantern Warden", "Hollow Archive"]), say="ANSWER: 71.3%", usage=[1000, 100, 0]),
                  talk(*[call("consult", question="Is it?")] * 5, call("calculate", expression="2+2"), say="ANSWER: yes")],
            "1": [talk(call("card_info", cards=["Lantern Warden"]), call("edit_deck"), say="Seventy-one in a hundred.", usage=[2000, 300, 0]), talk(fail="No advice today."), talk(say=""), talk(say="Yes."), talk(say="Yes."), talk(say="Yes.")],
            "2": [talk(say="ANSWER: 50%"), talk(say="ANSWER: yes")]}},
     ]},
]
out = "{\"format\":1,\n\"scenes\":[\n" + ",\n".join("{\"name\":" + json.dumps(s["name"]) + ",\"steps\":[\n" + ",\n".join(json.dumps(x, ensure_ascii=False, sort_keys=True) for x in s["steps"]) + "\n]}" for s in scenes) + "\n]}\n"
open(sys.argv[1], "w").write(out)
