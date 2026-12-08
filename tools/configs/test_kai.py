"""tools/configs/kai.py's check fails where it must (docs/harness/CONFIGS.md).

    python3 -m unittest discover -s tools/configs -p 'test_*.py'
"""
import contextlib
import copy
import io
import json
import pathlib
import sqlite3
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import kai  # noqa: E402

# The studio as main has it: flags read the way NeueStudio.kt reads them, and nothing of the waiting needs.
MAIN = '''
    val map = args.mapNotNull { it }.toMap()
    map["page"]; map["theme"]; map["groups"]; map["arrange"]; map["persona"]; map["ai"]; map["select"]; map["ai-working"]
    if (map["measure"] == "true") { Ambient.restNow() }
'''
# The studio with every need met, as each need's pattern expects to read it.
ALL = MAIN + '''
    if (map["rest"] == "away") Ambient.gone() else if (map["rest"] == "unfocused") Ambient.rest() else Ambient.restNow()
    Ambient.held = h.showsWork()
    val hz = map["hz"]?.toInt()
'''


def errors(cfg, text=MAIN):
    return kai.check(cfg, text)[0]


class CheckTest(unittest.TestCase):
    def setUp(self):
        self.cfg = kai.load()

    def test_the_list_as_committed_is_sound(self):
        self.assertEqual([], errors(self.cfg))
        self.assertEqual([], errors(self.cfg, ALL))

    def test_an_entry_with_no_budget_fails(self):
        cfg = copy.deepcopy(self.cfg)
        del cfg["configs"][0]["budget"]
        self.assertTrue(any("no budget" in e for e in errors(cfg)))

    def test_a_budget_with_no_rest_law_fails(self):
        cfg = copy.deepcopy(self.cfg)
        del cfg["configs"][0]["budget"]["restFps"]
        self.assertTrue(any("no budget" in e for e in errors(cfg)))

    def test_a_soak_with_no_budget_fails(self):
        cfg = copy.deepcopy(self.cfg)
        del cfg["configs"][0]["soak"]["budget"]
        self.assertTrue(any("soak has no budget" in e for e in errors(cfg)))

    def test_a_flag_the_studio_ignores_fails(self):
        cfg = copy.deepcopy(self.cfg)
        cfg["configs"][0]["studio"]["flags"].append("--minimised=true")
        self.assertTrue(any("does not read --minimised" in e for e in errors(cfg)))

    def test_a_flag_named_by_a_waiting_need_waits_instead(self):
        rows = {r["id"]: r for r in kai.plan(self.cfg, MAIN)}
        self.assertEqual(["rest-away"], rows["kai-desk-minimized"]["studio"]["waits"])
        self.assertEqual([], rows["kai-desk-idle"]["studio"]["waits"])

    def test_a_met_need_lets_its_entry_run_by_itself(self):
        rows = {r["id"]: r for r in kai.plan(self.cfg, ALL)}
        self.assertTrue(all(not r["studio"]["waits"] for r in rows.values()))
        self.assertIn("--hz=240", rows["kai-desk-idle"]["studio"]["flags"])
        self.assertIn("--rest=away", rows["kai-overnight"]["studio"]["flags"])

    def test_a_list_that_stops_matching_kais_desk_fails(self):
        cfg = copy.deepcopy(self.cfg)
        cfg["observed"]["persona"] = "ai"
        self.assertTrue(any("kai's desk reads persona" in e for e in errors(cfg)))

    def test_a_stale_reading_warns(self):
        cfg = copy.deepcopy(self.cfg)
        cfg["observed"]["on"] = "2026-01-01"
        self.assertTrue(any("last read" in w for w in kai.check(cfg, MAIN)[1]))

    def test_the_real_studio_reads_every_flag_the_ready_entries_use(self):
        text = kai.studio_text()
        if not text:
            self.skipTest("no studio sources here")
        self.assertEqual([], errors(self.cfg, text))


class SeedTest(unittest.TestCase):
    def test_the_deck_and_preferences_are_merged_into_the_apps_database(self):
        with tempfile.TemporaryDirectory() as d:
            db = sqlite3.connect(pathlib.Path(d) / "kai_master_tool.db")
            db.execute("CREATE TABLE preferenceEntity (prefKey TEXT NOT NULL PRIMARY KEY, prefValue TEXT NOT NULL)")
            db.execute("CREATE TABLE deckEntity (id TEXT NOT NULL PRIMARY KEY, name TEXT NOT NULL, main TEXT NOT NULL DEFAULT '', "
                       "extra TEXT NOT NULL DEFAULT '', side TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '', extendedJson TEXT, "
                       "createdAtEpochMs INTEGER NOT NULL, updatedAtEpochMs INTEGER NOT NULL)")
            db.execute("INSERT INTO preferenceEntity VALUES ('neue.ui', ?)", (json.dumps({"scale": 1.25, "ai": {"name": "Ai", "persona": "ai"}}),))
            db.commit()
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(0, kai.cmd_seed(kai.load(), ["--data", d, "--id", "kai-desk-idle"]))
            prefs = json.loads(db.execute("SELECT prefValue FROM preferenceEntity").fetchone()[0])
            self.assertEqual("chessy", prefs["ai"]["persona"])
            self.assertEqual("Ai", prefs["ai"]["name"])  # kept: merged, never replaced
            self.assertEqual(1.25, prefs["scale"])
            main, extended = db.execute("SELECT main, extendedJson FROM deckEntity WHERE id = 'kai-configs'").fetchone()
            self.assertEqual(40, len(main.split(",")))
            json.loads(extended)


class SoakVerdictTest(unittest.TestCase):
    def run_verdict(self, frames, faces="chessy 132 dp", window="normal", samples=None):
        cfg = kai.load()
        entry = next(c for c in cfg["configs"] if c["soak"].get("window") == window)
        with tempfile.TemporaryDirectory() as d:
            lines = [f"2026-12-08 01:{m:02d}:00  memory heap 100 of 4096 MB · process private {700 + m // 10} MB, working set 400 MB · "
                     f"{f} frames in the last minute, DIRECT3D · live faces: {faces} · page: Builder" for m, f in enumerate(frames)]
            (pathlib.Path(d) / "neue.log").write_text("\n".join(lines) + "\n")
            if samples is not None:
                (pathlib.Path(d) / "samples.csv").write_text("seconds,privateMb,workingSetMb,foreground,iconic\n" + "".join(f"{n},1,8,{s}\n" for n, s in enumerate(samples)))
            # Quiet: its ::error lines would read as the job's own annotations.
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                return kai.cmd_soak_verdict(cfg, [d, entry["id"]])

    def test_a_quiet_soak_passes(self):
        self.assertEqual(0, self.run_verdict([1100, 300] + [0] * 20))

    def test_frames_at_rest_fail(self):
        self.assertEqual(1, self.run_verdict([1100] + [320] * 20))

    def test_a_soak_not_in_the_state_claimed_fails(self):
        self.assertEqual(1, self.run_verdict([1100, 300] + [0] * 20, faces="ai 36 dp"))

    def test_a_minimised_soak_must_have_been_minimised(self):
        self.assertEqual(1, self.run_verdict([1100, 300] + [0] * 20, window="minimized", samples=["1,0"] * 20))
        self.assertEqual(0, self.run_verdict([1100, 300] + [0] * 20, window="minimized", samples=["0,1"] * 20))


if __name__ == "__main__":
    unittest.main()
