#!/usr/bin/env python3
"""What the night's reading passes and refuses (night.py `read`), on nights made up here: python3 tools/soak/test_night.py"""
import datetime
import json
import pathlib
import tempfile
import unittest

import hands
import model
import night

BEGAN = 1_790_000_000.0


def made(folder, minutes=300, mb=lambda at: 200, frames=lambda at, rest: 0 if rest else 900, last="closed",
         line=lambda at: True, shown=lambda n, page: page, task=lambda n: "done", every=50, resident=None, **did):
    """A night of `minutes` kept in `folder`: its memory and its frames by the minute, which lines were written, the page each
    round showed, and how the crews' tasks ended, one `every` so many seconds. With `resident` it is a Mac's, whose app says
    that alone, and `mb` is what the system counts."""
    plan, rests, rounds, at = night.Night(minutes), [], [], 0
    while at < plan.last:
        end = min(at + plan.round, plan.last)
        page = night.PAGES[len(rounds) % 7][2]
        rounds.append({"from": at, "to": at + plan.busy, "left": page, "seen": shown(len(rounds), page)})
        rests.append({"from": at + plan.busy + 130, "to": end - 2, "behind": False})
        at = end
    rests.append({"from": plan.last + 130, "to": plan.end - 2, "behind": True})
    kept = {"minutes": minutes, "began": BEGAN, "rests": rests, "rounds": rounds, "refused": [], "up": True, "covered": True,
            "crews": [{"at": plan.crew[0], "said": "in conversation c-1"}], "answers": 2_000, "ended": plan.crew[1], **did}
    if resident:
        kept.setdefault("footprint", [[at, mb(at)] for at in range(20, plan.end, 60)])
    lines = []
    for minute in range(1, minutes + 1):
        now = minute * 60 - 5
        quiet = any(r["from"] <= now <= r["to"] for r in rests) and not plan.crew[0] <= now < plan.crew[1] + 300
        stamp = datetime.datetime.fromtimestamp(BEGAN + now).strftime("%Y-%m-%d %H:%M:%S")
        drew = frames(now, quiet)
        drawn = "" if drew is None else f" \u00b7 {drew} frames in the last minute, software"
        if line(now):
            said = f"resident {int(resident(now))} MB" if resident else f"private {int(mb(now))} MB, working set 90 MB"
            lines.append(f"{stamp}  memory the computer 9000 MB free of 16000 \u00b7 process {said}{drawn} \u00b7 page: Prep")
    lines.append(f"{stamp}  {last} \u00b7 memory the computer 9000 MB free of 16000 \u00b7 process private 200 MB, working set 90 MB")
    (folder / "logs").mkdir()
    # What came before is in the older file, as it is once the log is full.
    (folder / "logs" / "neue.1.log").write_text("\n".join(lines[:len(lines) // 3]) + "\n", encoding="utf-8")
    (folder / "logs" / "neue.log").write_text("\n".join(lines[len(lines) // 3:]) + "\n", encoding="utf-8")
    (folder / "crews" / "c-1").mkdir(parents=True)
    ends = [{"seq": n, "at": int(1000 * (BEGAN + at)), "from": f"t{n}", "kind": "ended", "state": task(n), "text": "Why."}
            for n, at in enumerate(range(plan.crew[0] + every, plan.crew[1], every))]
    # What the end of the crews' part cut off.
    ends.append({"seq": 999, "at": int(1000 * (BEGAN + plan.crew[1] + 2)), "from": "t999", "kind": "ended", "state": "cancelled"})
    told = [{"seq": 0, "at": 0, "from": "root", "kind": "spawned", "text": "It ended."}, *ends]
    (folder / "crews" / "c-1" / "log-1.jsonl").write_text("".join(json.dumps(each) + "\n" for each in told), encoding="utf-8")
    (folder / "night.json").write_text(json.dumps(kept))
    return folder


def used(at, an_hour, until=1e9):
    """MB held after `at` seconds where `an_hour` MB is lost in each hour that passes, but only while somebody uses the app."""
    rounds, into = divmod(min(at, until), 900)
    return 200 + an_hour / 4 * (rounds + min(into, 300) / 300)


class Reading(unittest.TestCase):
    def read(self, **of):
        with tempfile.TemporaryDirectory() as folder:
            text, wrong = night.read(made(pathlib.Path(folder), **of))
            self.assertEqual("**Passed.**" in text, not wrong)
            return text, "; ".join(wrong)

    def wrong(self, **of):
        return self.read(**of)[1]

    def test_a_flat_night_passes_and_so_does_one_that_fills_early(self):
        self.assertEqual(self.wrong(), "")
        self.assertEqual(self.wrong(mb=lambda at: min(240, 200 + at / 10)), "")
        # What comes and goes with the page on show is no climb, nor is what a crew brings once.
        self.assertEqual(self.wrong(mb=lambda at: 200 + 6 * (at // 900 % 2 if at < 14_400 else 0)), "")
        self.assertEqual(self.wrong(mb=lambda at: 200 + 12 * (at > 8_000)), "")

    def test_a_climb_is_told_however_slow(self):
        self.assertIn("with nobody there", self.wrong(mb=lambda at: 200 + 13 * at / 3600))
        self.assertIn("over the second half", self.wrong(mb=lambda at: 200 + 20 * at / 3600))
        self.assertIn("with nobody there", self.wrong(mb=lambda at: 200 + max(0, at - 14_400) * 15 / 3600))
        # Kotlin's at its least, six MB a second.
        self.assertIn("climbs", self.wrong(mb=lambda at: 200 + 6 * at))

    def test_a_climb_while_it_is_used_is_told_though_the_last_hour_is_still(self):
        for behind in (14_400, 1e9):
            found = self.wrong(mb=lambda at: used(at, 24, behind))
            self.assertIn("used, before the crew", found)
            self.assertIn("used, after the crew", found)
        # Only once a crew has been.
        self.assertIn("used, after the crew", self.wrong(mb=lambda at: used(max(0, at - 10_800), 24, 3_600)))

    def test_one_frame_at_rest_is_told(self):
        for at in (2_695, 17_695):
            self.assertIn("drawn at rest: 1 at", self.wrong(frames=lambda now, rest: int(now == at) if rest else 900))

    def test_a_crews_frames_are_its_own(self):
        crew = night.Night(300).crew
        self.assertEqual(self.wrong(frames=lambda at, rest: 0 if rest and not crew[0] <= at < crew[1] else 700), "")

    def test_a_line_without_its_frames_is_no_still_minute(self):
        self.assertIn("300 minutes do not say", self.wrong(frames=lambda at, rest: None))
        self.assertIn("1 minutes do not say", self.wrong(frames=lambda at, rest: None if at == 2_695 else 0 if rest else 900))
        self.assertIn("drew 0 frames", self.wrong(frames=lambda at, rest: 0))
        self.assertIn("at 45 min drew 0 frames", self.wrong(frames=lambda at, rest: 0 if rest or 2_700 <= at < 3_600 else 900))

    def test_a_page_that_did_not_come_is_told_in_whichever_round(self):
        self.assertIn("another page", self.wrong(shown=lambda n, page: page if n < 3 else "Builder"))
        self.assertIn("nothing for", self.wrong(shown=lambda n, page: page if n != 9 else ""))
        self.assertIn("0 rounds of 16", self.wrong(rounds=[]))

    def test_minutes_that_were_not_written_are_told(self):
        self.assertIn("says nothing from 98 to 249 min", self.wrong(line=lambda at: not 5_990 < at < 14_990))
        self.assertIn("says nothing", self.wrong(line=lambda at: at < 17_700))
        # One alone, and one here and there.
        self.assertIn("says nothing from 97 to 99 min", self.wrong(line=lambda at: at != 5_935))
        self.assertIn("says nothing from 7 to 9 min, 17 to 19 min", self.wrong(line=lambda at: at % 600 != 535))

    def test_a_crew_that_hardly_asked_is_no_crew(self):
        self.assertIn("asked the model 130 times", self.wrong(answers=130))
        self.assertIn("no crew", self.wrong(crews=[]))

    def test_a_crew_whose_tasks_came_to_nothing_is_no_crew(self):
        # A model that only refuses, though the one that leads was answered often enough.
        found = self.wrong(task=lambda n: "failed")
        self.assertIn("71 of the crews' tasks did not end well: failed at 120 min: Why.", found)
        self.assertIn("0 of the crews' tasks were done", found)
        self.assertIn("1 of the crews' tasks did not end well: cancelled", self.wrong(task=lambda n: "cancelled" if n == 9 else "done"))
        self.assertIn("23 of the crews' tasks were done, and a crew at work does 60", self.wrong(every=150))

    def test_a_night_that_was_stopped_is_told(self):
        self.assertIn("was stopped: the app's window did not", self.wrong(stopped="the app's window did not come in front"))

    def test_what_the_crews_leave_is_held(self):
        crew = night.Night(300).crew

        def after(left):
            return lambda at: 200 + left * min(max(at - crew[0], 0) / 1_500, 1)

        self.assertEqual(self.wrong(mb=after(30)), "")
        for left in (40, 80, 200, 400):
            self.assertIn(f"the crews left {left} MB behind", self.wrong(mb=after(left)))

    def test_what_the_app_refused_is_told(self):
        self.assertIn("refused what was asked of it: desk_set_prefs", self.wrong(refused=["desk_set_prefs: no"]))

    def test_an_end_that_was_not_one_is_told(self):
        self.assertIn('"closed"', self.wrong(last="memory guard"))
        self.assertIn("before it was asked", self.wrong(up=False))
        self.assertIn("behind another window", self.wrong(covered=False))

    def test_a_short_night_says_that_it_is_one(self):
        text, wrong = self.read(minutes=30)
        self.assertEqual(wrong, "")
        self.assertIn("not a whole night", text)
        self.assertNotIn("not a whole night", self.read()[0])


    def test_a_macs_night_is_judged_by_what_the_system_counts(self):
        # What is let go of stays in what the app says until another program needs it.
        text, wrong = self.read(resident=lambda at: 200 + 40 * at / 3600)
        self.assertEqual(wrong, "")
        self.assertIn("(physical footprint), first minute, most, last | 200, 200 (at 0 min), 200 MB", text)
        self.assertIn("What the app itself says is in memory, first minute, most, last | 200, 399, 399 MB", text)
        self.assertIn("climbs over the second half", self.wrong(resident=lambda at: 300, mb=lambda at: 200 + 20 * at / 3600))
        # Without its count there is no judging it, and one that was not said here and there is told too.
        self.assertIn("did not say what the app held in 300 minutes, the first at 0 min", self.wrong(resident=lambda at: 300, footprint=[]))
        whole = [[at, 200] for at in range(20, 18_000, 60) if not 6_000 < at < 6_300]
        self.assertIn("in 3 minutes, the first at 100 min", self.wrong(resident=lambda at: 300, footprint=whole))
        self.assertIn("drawn at rest", self.wrong(resident=lambda at: 300, frames=lambda at, rest: 1 if rest else 900))

    def test_a_years_library_is_named_and_held_as_one_deck_is(self):
        text, wrong = self.read(library=True)
        self.assertEqual(wrong, "")
        self.assertIn("with a year's library", text)
        self.assertIn("climbs over the second half", self.wrong(library=True, mb=lambda at: 500 + 20 * at / 3600))
        self.assertIn("drawn at rest", self.wrong(library=True, frames=lambda at, rest: 1 if rest else 900))

    def test_a_linux_line_is_read_by_what_is_the_apps_alone(self):
        for said, held in (("resident 201 MB, anonymous 100 MB", "100"), ("private 7 MB, working set 9 MB", "7"), ("resident 8 MB", "8")):
            line = f"2026-12-26 01:02:03  memory the computer 1 MB free of 2 \u00b7 process {said} \u00b7 5 frames in the last minute"
            self.assertEqual(night.MINUTE.match(line).groups()[1:], (held, "5"))

    def test_a_macs_own_words_are_read(self):
        told = "Process: x\nPhysical footprint:         %s\nPhysical footprint (peak):  900.0M\n"
        self.assertEqual([hands.footprint_of(told % said) for said in ("85.3M", "1.5G", "512K")], [85.3, 1536, 0.5])
        self.assertIsNone(hands.footprint_of("vmmap: no such process"))

    TABLE = (
        "Physical footprint:         %s\n\n"
        "                                VIRTUAL RESIDENT    DIRTY  SWAPPED VOLATILE   NONVOL    EMPTY   REGION\n"
        "REGION TYPE                        SIZE     SIZE     SIZE     SIZE     SIZE     SIZE     SIZE    COUNT (non-coalesced)\n"
        "===========                     ======= ========    =====  ======= ========   ======    =====  =======\n"
        "CG image                           8.0M     8.0M     %s       0K       0K       0K       0K        2\n"
        "MALLOC_LARGE (reusable)           30.0M    30.0M       0K       0K       0K       0K       0K        3\n"
        "MALLOC metadata                    1.0M     512K     512K     512K       0K       0K       0K        9         see MALLOC ZONE table below\n"
        "TOTAL                             39.0M    38.5M     8.5M     512K       0K       0K       0K       14\n\n"
        "                                 VIRTUAL   RESIDENT      DIRTY    SWAPPED ALLOCATION      BYTES DIRTY+SWAP          REGION\n"
        "MALLOC ZONE                         SIZE       SIZE       SIZE       SIZE      COUNT  ALLOCATED  FRAG SIZE  %% FRAG   COUNT\n"
        "DefaultMallocZone_0x1              30.0M      30.0M      20.0M         0K      90000      20.0M         0K      0%%       3\n")

    def test_a_macs_kinds_of_memory_are_what_was_written_to_or_packed_away(self):
        self.assertEqual(hands.kinds_of(self.TABLE % ("9.0M", "8.0M")), {"CG image": 8.0, "MALLOC metadata": 1.0})
        self.assertEqual(hands.kinds_of("vmmap: no such process"), {})

    def test_a_step_of_a_macs_count_is_told_by_its_kinds(self):
        tables = [self.TABLE % (whole, image) for whole, image in (("9.0M", "8.0M"), ("10.0M", "9.0M"), ("25.0M", "24.0M"))]
        did = {"footprint": [[60 * i, hands.footprint_of(t)] for i, t in enumerate(tables)],
               "kinds": [[60 * i, hands.kinds_of(t)] for i, t in enumerate(tables)]}
        self.assertEqual(list(night.steps(did)), ["at 2.0 min +15.0 MB: CG image +15.0"])
        self.assertEqual(list(night.steps({})), [])

    def test_a_macs_words_on_who_has_the_keys(self):
        self.assertEqual(hands.pid_of('"pid"=1655\n'), 1655)
        self.assertIsNone(hands.pid_of("[ NULL ] \n"))


class Hands:
    """A window that comes in front when it is asked to, or never does; what was sent, and whether it was in front then."""

    def __init__(self, comes):
        self.comes, self.there, self.sent = comes, False, []

    def front(self):
        self.there = self.comes

    def in_front(self):
        return self.there

    def screen(self):
        return 1600, 900

    def move(self, x, y):
        pass

    def key(self, key, **_):
        self.sent.append((key, self.there))
        # Another window comes over it now and then.
        self.there = len(self.sent) % 5 != 0

    def wheel(self, down):
        self.key("wheel")


class Driving(unittest.TestCase):
    def run_of(self, comes):
        one = object.__new__(night.Run)
        one.hands, one.did, one.touched = Hands(comes), {"began": night.time.time()}, 0
        one.up = lambda: True
        return one

    def test_nothing_is_sent_to_another_window(self):
        one = self.run_of(True)
        one.uses(1, 0, 1)
        self.assertGreater(len(one.hands.sent), 20)
        self.assertTrue(all(there for _, there in one.hands.sent))

    def test_a_window_that_never_comes_ends_the_night(self):
        one = self.run_of(False)
        self.assertRaises(SystemExit, one.uses, 1, 0, 1)
        self.assertEqual(one.hands.sent, [])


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
