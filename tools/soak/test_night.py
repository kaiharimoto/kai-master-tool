#!/usr/bin/env python3
"""What the night's reading passes and refuses (night.py `read`), on nights made up here: python3 tools/soak/test_night.py"""
import datetime
import json
import pathlib
import tempfile
import unittest

import model
import night

BEGAN = 1_790_000_000.0


def made(folder, minutes=300, mb=lambda at: 200, frames=lambda at, rest: 0 if rest else 900, last="closed", **did):
    """A night of `minutes` kept in `folder`, its memory and frames a minute by the two functions."""
    plan, rests, at = night.Night(minutes), [], 0
    while at < plan.last:
        end = min(at + plan.round, plan.last)
        rests.append({"from": at + plan.busy + 250, "to": end, "behind": False})
        at = end
    rests.append({"from": plan.last + 130, "to": plan.end, "behind": True})
    kept = {"minutes": minutes, "began": BEGAN, "rests": rests, "crews": [{"at": plan.crew[0], "said": "s-1"}], "turned": 90,
            "seen": ["page: Decks", "page: Duel", "page: Prep"], "up": True, "covered": True, "ended": plan.crew[1], **did}
    lines = []
    for minute in range(1, minutes + 1):
        now = minute * 60 - 5
        quiet = any(r["from"] <= now <= r["to"] for r in rests) and not plan.crew[0] <= now < plan.crew[1] + 300
        stamp = datetime.datetime.fromtimestamp(BEGAN + now).strftime("%Y-%m-%d %H:%M:%S")
        lines.append(f"{stamp}  memory the computer 9000 MB free of 16000 \u00b7 process private {int(mb(now))} MB, working set 90 MB"
                     f" \u00b7 {frames(now, quiet)} frames in the last minute, software \u00b7 page: Prep")
    lines.append(f"{stamp}  {last} \u00b7 memory the computer 9000 MB free of 16000 \u00b7 process private 200 MB, working set 90 MB")
    (folder / "logs").mkdir()
    (folder / "logs" / "neue.log").write_text("\n".join(lines) + "\n", encoding="utf-8")
    (folder / "night.json").write_text(json.dumps(kept))
    return folder


class Reading(unittest.TestCase):
    def wrong(self, **of):
        with tempfile.TemporaryDirectory() as folder:
            text, wrong = night.read(made(pathlib.Path(folder), **of))
            self.assertEqual("**Passed.**" in text, not wrong)
            return "; ".join(wrong)

    def test_a_flat_night_passes_and_so_does_one_that_fills_early(self):
        self.assertEqual(self.wrong(), "")
        self.assertEqual(self.wrong(mb=lambda at: min(400, 200 + at / 20)), "")
        # Memory that comes and goes with what is on show is no climb.
        self.assertEqual(self.wrong(mb=lambda at: 200 + 40 * (at // 900 % 2 if at < 14_400 else 0)), "")

    def test_a_climb_is_told_however_slow(self):
        self.assertIn("over the second half", self.wrong(mb=lambda at: 200 + 20 * at / 3600))
        self.assertIn("with nobody there", self.wrong(mb=lambda at: 200 + max(0, at - 14_400) * 15 / 3600))
        # Kotlin's at its least, six MB a second.
        self.assertIn("climbs", self.wrong(mb=lambda at: 200 + 6 * at))

    def test_one_frame_at_rest_is_told(self):
        for behind in (False, True):
            at = 17_695 if behind else 2_695
            self.assertIn("drawn at rest: 1 at", self.wrong(frames=lambda now, rest: int(now == at) if rest else 900))

    def test_a_crews_frames_are_its_own(self):
        crew = night.Night(300).crew
        self.assertEqual(self.wrong(frames=lambda at, rest: 0 if rest and not crew[0] <= at < crew[1] else 700), "")

    def test_an_end_that_was_not_one_is_told(self):
        self.assertIn('"closed"', self.wrong(last="memory guard"))
        self.assertIn("before it was asked", self.wrong(up=False))

    def test_a_night_in_which_nothing_happened_does_not_pass(self):
        self.assertIn("no night", self.wrong(turned=0))
        self.assertIn("no night", self.wrong(seen=["page: Builder"] * 9))
        self.assertIn("no crew", self.wrong(crews=[]))
        self.assertIn("behind another window", self.wrong(covered=False))


class Model(unittest.TestCase):
    def test_a_crew_is_led_and_ends(self):
        tools = [{"function": {"name": name}} for name in ("agent_spawn", "agent_wait", "search_cards", "card_info")]
        said, talk = [], [{"role": "user", "content": "x"}]
        for _ in range(50):
            _, calls = model.answer({"tools": tools, "messages": talk})
            said.append([name for name, _ in calls])
            if not calls:
                break
            talk += [{"role": "assistant"}, {"role": "tool"}]
        self.assertEqual(said, [["agent_spawn", "agent_spawn"], ["agent_wait"]] * model.ROUNDS + [[]])
        # An agent looks cards up, and reports.
        self.assertEqual(model.answer({"tools": tools[2:], "messages": [{"role": "assistant"}] * model.LOOKS})[1], [])


if __name__ == "__main__":
    unittest.main()
