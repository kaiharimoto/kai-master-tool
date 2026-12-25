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

AMBIENT = "app/table/src/commonMain/kotlin/com/kaiharimoto/neue/kit/Ambient.kt"
CURSOR_TEST = "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/cursor/CursorRestTest.kt"

# The studio as main has it: flags read the way NeueStudio.kt reads them, and nothing of the waiting needs.
MAIN = '''
    val map = args.mapNotNull { it }.toMap()
    map["page"]; map["width"]; map["height"]; map["density"]; map["scale"]; map["theme"]; map["groups"]; map["arrange"]
    map["persona"]; map["ai"]; map["select"]; map["ai-working"]; map["hover"]
    if (map["measure"] == "true") { Ambient.restNow() }
'''
BUDGETS = 'CHECKS = (("medianMs", "median", "ms"), ("p95Ms", "p95", "ms"), ("heapMb", "heap", "MB"), ("restFps", "frames at rest", "/s"))\n\n'
BUDGETS_PARKED = BUDGETS.replace('("restFps", "frames at rest", "/s"))', '("restFps", "frames at rest", "/s"), ("parkedRestFps", "parked", "/s"))')
MAIN_FILES = {AMBIENT: "object Ambient {\n    var held by mutableStateOf(false)\n}", "tools/budgets.py": BUDGETS}
# Every need met, as each need's pattern expects to read it.
ALL = MAIN + '''
    if (map["rest"] == "away") Ambient.gone() else if (map["rest"] == "unfocused") Ambient.rest() else Ambient.restNow()
    map["leave"]?.let { leaveAt(it) }
    map["foil"]?.let { foil(it) }
    map["park"]?.let { parkAt(it) }
'''
ALL_FILES = {
    AMBIENT: "object Ambient {\n    var awake = true\n}",
    CURSOR_TEST: "class CursorRestTest {\n    @Test fun leavesMidSnap() {}\n}",
    "app/neue/src/jvmTest/kotlin/x/OvernightRestTest.kt": "class OvernightRestTest {}",
    "app/neue/src/jvmTest/kotlin/x/MinimisedStopTest.kt": "class MinimisedStopTest {}",
    "tools/budgets.py": BUDGETS_PARKED,
}


def sources(studio=MAIN, files=None):
    return kai.Sources(studio=studio, files=MAIN_FILES if files is None else files)


def errors(cfg, src=None):
    return kai.check(cfg, src or sources())[0]


class CheckTest(unittest.TestCase):
    def setUp(self):
        self.cfg = kai.load()

    def test_the_list_as_committed_is_sound(self):
        self.assertEqual([], errors(self.cfg))
        self.assertEqual([], errors(self.cfg, sources(ALL, ALL_FILES)))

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

    def test_an_entry_that_does_not_say_where_the_pointer_was_fails(self):
        cfg = copy.deepcopy(self.cfg)
        del cfg["configs"][0]["pointer"]
        self.assertTrue(any("says no pointer" in e for e in errors(cfg)))

    def test_a_named_test_that_does_not_exist_fails(self):
        cfg = copy.deepcopy(self.cfg)
        cfg["configs"][0]["tests"] = {"names": ["NoSuchRestTest"]}
        self.assertTrue(any("no test class NoSuchRestTest" in e for e in errors(cfg)))

    def test_a_budget_key_is_held_once_its_need_is_met(self):
        files = dict(ALL_FILES, **{"tools/budgets.py": BUDGETS})
        self.assertTrue(any("kai-desk-parked: budget keys nothing holds: ['parkedRestFps']" in e for e in errors(self.cfg, sources(ALL, files))))

    def test_a_named_test_switched_off_fails(self):
        files = dict(ALL_FILES)
        files[CURSOR_TEST] = "@Ignore\nclass CursorRestTest {}"
        self.assertTrue(any("switched off" in e for e in errors(self.cfg, sources(ALL, files))))

    def test_a_form_that_waits_on_a_need_waits_instead(self):
        rows = {r["id"]: r for r in kai.plan(self.cfg, sources())}
        self.assertEqual(["rest-away"], rows["kai-desk-minimized"]["studio"]["waits"])
        self.assertEqual(["pointer-leave"], rows["kai-pointer-left-card"]["studio"]["waits"])
        self.assertEqual(["cursor-rest-test"], rows["kai-pointer-left-card"]["tests"]["waits"])
        self.assertEqual(["held-gone"], rows["kai-ai-working-idle"]["studio"]["waits"])
        self.assertEqual([], rows["kai-desk-idle"]["studio"]["waits"])
        self.assertEqual(["foil-off"], rows["kai-desk-idle"]["studio"]["unmetSoft"])
        self.assertNotIn("--foil=off", rows["kai-desk-idle"]["studio"]["flags"])

    def test_a_met_need_lets_its_form_run_by_itself(self):
        rows = {r["id"]: r for r in kai.plan(self.cfg, sources(ALL, ALL_FILES))}
        self.assertTrue(all(not r["studio"]["waits"] for r in rows.values() if "studio" in r))
        self.assertEqual([], rows["kai-pointer-left-card"]["tests"]["waits"])
        self.assertIn("--foil=off", rows["kai-desk-idle"]["studio"]["flags"])
        self.assertIn("--leave=0.3,0.25", rows["kai-pointer-left-card"]["studio"]["flags"])
        self.assertIn("--park=0.3,0.25", rows["kai-desk-parked"]["studio"]["flags"])
        self.assertEqual([], rows["kai-overnight"]["tests"]["waits"])
        self.assertIn("--rest=away", rows["kai-overnight"]["studio"]["flags"])

    def test_a_removal_is_met_only_while_its_file_is_there(self):
        need = self.cfg["needs"]["held-gone"]
        self.assertFalse(kai.met(need, sources(files={})))  # the file moved: not a removed line
        self.assertFalse(kai.met(need, sources(files=MAIN_FILES)))
        self.assertTrue(kai.met(need, sources(files=ALL_FILES)))

    def test_a_list_that_stops_matching_kais_desk_fails(self):
        for key, value in (("persona", "ai"), ("scale", 1.0), ("theme", "PAPER")):
            cfg = copy.deepcopy(self.cfg)
            cfg["observed"][key] = value
            self.assertTrue(any(f"kai's desk reads {key}" in e for e in errors(cfg)), key)

    def test_a_stale_reading_warns(self):
        cfg = copy.deepcopy(self.cfg)
        cfg["observed"]["on"] = "2026-01-01"
        self.assertTrue(any("last read" in w for w in kai.check(cfg, sources())[1]))

    def test_the_real_repository_satisfies_the_list(self):
        if not kai.STUDIO.exists():
            self.skipTest("no studio sources here")
        self.assertEqual([], errors(self.cfg, kai.Sources()))


class ObserveTest(unittest.TestCase):
    def test_a_desk_reading_refreshes_only_what_it_says(self):
        status = ("App: Neue Master Tool 9.9.9 on windows (Windows 11 10.0)\n"
                  "Running for: 5 min · heap 1 of 2 MB · process private 3 MB, working set 4 MB · 12 frames in the last minute, OPENGL\n"
                  "Page in view: Duel\n")
        prefs = {"theme": "PAPER", "scale": 1.0, "foil": "holo", "ai": {"persona": "ai", "panelOpen": False}, "sync": {"account": "never@written"}}
        cfg = kai.load()
        with tempfile.TemporaryDirectory() as d:
            (pathlib.Path(d) / "status.txt").write_text(status)
            (pathlib.Path(d) / "prefs.json").write_text(json.dumps(prefs))
            saved, kai.LIST = kai.LIST, pathlib.Path(d) / "kai.json"
            try:
                with contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(0, kai.cmd_observe(cfg, ["--status", f"{d}/status.txt", "--prefs", f"{d}/prefs.json"]))
                written = json.loads(kai.LIST.read_text())
            finally:
                kai.LIST = saved
        o = written["observed"]
        self.assertEqual(("OPENGL", "Duel", "PAPER", 1.0, "ai", False), (o["renderer"], o["page"], o["theme"], o["scale"], o["persona"], o["panelOpen"]))
        self.assertEqual(240, o["displayHz"])  # not in the reading: kept
        self.assertNotIn("never@written", json.dumps(written))
        # and the list no longer shoots that desk, so the check says so
        self.assertTrue(any("kai's desk reads persona" in e for e in errors(written)))


    def test_the_rust_apps_reading_says_as_much(self):
        status = ("App: Neue Master Tool 9.9.9 on windows (Windows 11 Home)\n"
                  "Running for: 5 min · process private 3 MB, working set 4 MB · 12 frames in the last minute, software\n"
                  "Page in view: Duel\n")
        cfg = kai.load()
        with tempfile.TemporaryDirectory() as d:
            (pathlib.Path(d) / "status.txt").write_text(status)
            saved, kai.LIST = kai.LIST, pathlib.Path(d) / "kai.json"
            try:
                with contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(0, kai.cmd_observe(cfg, ["--status", f"{d}/status.txt"]))
                o = json.loads(kai.LIST.read_text())["observed"]
            finally:
                kai.LIST = saved
        self.assertEqual(("Windows 11 Home", "software", "Duel"), (o["os"], o["renderer"], o["page"]))


class SeedTest(unittest.TestCase):
    def test_the_deck_and_preferences_are_merged_into_the_apps_database(self):
        with tempfile.TemporaryDirectory() as d, contextlib.closing(
            sqlite3.connect(pathlib.Path(d) / "kai_master_tool.db")
        ) as db:
            db.execute("CREATE TABLE preferenceEntity (prefKey TEXT NOT NULL PRIMARY KEY, prefValue TEXT NOT NULL)")
            db.execute("CREATE TABLE deckEntity (id TEXT NOT NULL PRIMARY KEY, name TEXT NOT NULL, main TEXT NOT NULL DEFAULT '', "
                       "extra TEXT NOT NULL DEFAULT '', side TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '', extendedJson TEXT, "
                       "createdAtEpochMs INTEGER NOT NULL, updatedAtEpochMs INTEGER NOT NULL)")
            db.execute("INSERT INTO preferenceEntity VALUES ('neue.ui', ?)", (json.dumps({"sound": True, "ai": {"name": "Ai", "persona": "ai"}}),))
            db.commit()
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(0, kai.cmd_seed(kai.load(), ["--data", d, "--id", "kai-desk-idle"]))
            prefs = json.loads(db.execute("SELECT prefValue FROM preferenceEntity").fetchone()[0])
            self.assertEqual("chessy", prefs["ai"]["persona"])
            self.assertEqual("Ai", prefs["ai"]["name"])  # kept: merged, never replaced
            self.assertTrue(prefs["sound"])
            self.assertEqual(1.25, prefs["scale"])
            self.assertFalse(prefs["hdArt"])  # a soak measures kai's desk, not a first install's art download
            main, extended = db.execute("SELECT main, extendedJson FROM deckEntity WHERE id = 'kai-configs'").fetchone()
            self.assertEqual(40, len(main.split(",")))
            json.loads(extended)


class SoaksTest(unittest.TestCase):
    def soaks(self, *ids):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = kai.cmd_soaks(kai.load(), sources(ALL, ALL_FILES), list(ids))
        return code, out.getvalue()

    def test_named_entries_soak_alone(self):
        code, out = self.soaks("kai-crews-chessy-minimized")
        self.assertEqual(0, code)
        runs = json.loads(out)
        self.assertEqual(["kai-crews-chessy-minimized"], [r["id"] for r in runs])
        self.assertEqual(("minimized", "8"), (runs[0]["window"], runs[0]["crews"]))

    def test_a_name_with_no_ready_soak_is_refused(self):
        code, out = self.soaks("kai-crews-chessy-minimized", "kai-nosuch")
        self.assertEqual(1, code)
        self.assertIn("kai-nosuch", out)

    def test_no_names_is_every_ready_soak(self):
        code, out = self.soaks()
        self.assertEqual(0, code)
        self.assertIn("kai-desk-idle", [r["id"] for r in json.loads(out)])


class SoakVerdictTest(unittest.TestCase):
    def run_verdict(self, frames, faces="chessy 132 dp", entry_id="kai-desk-idle", samples=None):
        cfg = kai.load()
        with tempfile.TemporaryDirectory() as d:
            lines = [f"2026-12-08 01:{m:02d}:00  memory heap 100 of 4096 MB · process private {700 + m // 10} MB, working set 400 MB · "
                     f"{f} frames in the last minute, DIRECT3D · live faces: {faces} · page: Builder" for m, f in enumerate(frames)]
            (pathlib.Path(d) / "neue.log").write_text("\n".join(lines) + "\n")
            if samples is not None:
                (pathlib.Path(d) / "samples.csv").write_text("seconds,privateMb,workingSetMb,foreground,iconic\n" + "".join(f"{n},1,8,{s}\n" for n, s in enumerate(samples)))
            # Quiet: its ::error lines would read as the job's own annotations.
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                return kai.cmd_soak_verdict(cfg, [d, entry_id])

    def test_a_quiet_soak_passes(self):
        self.assertEqual(0, self.run_verdict([1100, 300] + [0] * 20))

    def test_frames_at_rest_fail(self):
        self.assertEqual(1, self.run_verdict([1100] + [320] * 20))

    def test_a_soak_not_in_the_state_claimed_fails(self):
        self.assertEqual(1, self.run_verdict([1100, 300] + [0] * 20, faces="ai 36 dp"))

    def test_a_minimised_soak_must_have_been_minimised(self):
        self.assertEqual(1, self.run_verdict([1100, 300] + [0] * 20, entry_id="kai-desk-minimized", samples=["1,0"] * 20))
        self.assertEqual(0, self.run_verdict([1100, 300] + [0] * 20, entry_id="kai-desk-minimized", samples=["0,1"] * 20))

    def test_minimised_is_a_hard_stop_every_minute(self):
        self.assertEqual(1, self.run_verdict([1100, 300] + [0] * 10 + [4] + [0] * 9, entry_id="kai-desk-minimized", samples=["0,1"] * 20))
        self.assertEqual(0, self.run_verdict([1100, 300] + [0] * 10 + [4] + [0] * 9, entry_id="kai-desk-idle"))


class RatioTest(unittest.TestCase):
    """IMPROVEMENTS #51: each entry read against the plain builder shot in the same job."""

    def setUp(self):
        self.cfg = kai.load()

    def with_limits(self, median, runs):
        cfg = copy.deepcopy(self.cfg)
        cfg["ratio"]["limits"] = {"medianMs": median}
        cfg["ratio"]["from"] = runs
        return cfg

    def test_a_list_with_no_reference_fails(self):
        cfg = copy.deepcopy(self.cfg)
        del cfg["reference"]
        self.assertTrue(any("no reference shot" in e for e in errors(cfg)))

    def test_a_reference_flag_the_studio_ignores_fails(self):
        cfg = copy.deepcopy(self.cfg)
        cfg["reference"]["studio"].append("--sparkle=true")
        self.assertTrue(any("reference: the studio does not read --sparkle" in e for e in errors(cfg)))

    def test_a_limit_needs_three_runs(self):
        self.assertTrue(any("at least 3 runs" in e for e in errors(self.with_limits(1.5, ["1", "2"]))))
        self.assertEqual([], errors(self.with_limits(1.5, ["1", "2", "3"])))
        self.assertTrue(any("positive multiple" in e for e in errors(self.with_limits(0, ["1", "2", "3"]))))

    def test_p95_is_no_ratio(self):
        # Of 30 frames, p95 is the second-worst: one stray frame moved it by half (run 48040632409).
        cfg = self.with_limits(1.5, ["1", "2", "3"])
        cfg["ratio"]["limits"]["p95Ms"] = 1.6
        self.assertTrue(any("ratio.limits names each of medianMs" in e for e in errors(cfg)))

    def test_the_same_runner_speed_twice_is_the_same_ratio(self):
        # The two runs that read 153-170 and 440-457 ms: a runner 2.7 times slower moves the ratio by nothing.
        for scale in (1.0, 2.7):
            reading, _, breaches = kai.judge_ratios(
                self.with_limits(1.5, ["1", "2", "3"]),
                [{"medianMs": 150 * scale, "p95Ms": 160 * scale}, {"medianMs": 150 * scale, "p95Ms": 160 * scale}],
                {"kai-desk-idle": {"medianMs": 165 * scale, "p95Ms": 180 * scale}})
            self.assertEqual({"medianMs": 1.1}, reading["entries"]["kai-desk-idle"])
            self.assertEqual([], breaches)

    def test_an_entry_over_its_ratio_fails_and_says_both_numbers(self):
        _, lines, breaches = kai.judge_ratios(self.with_limits(1.5, ["1", "2", "3"]),
                                              [{"medianMs": 100, "p95Ms": 110}, {"medianMs": 100, "p95Ms": 110}],
                                              {"kai-desk-idle": {"medianMs": 200, "p95Ms": 150}})
        self.assertEqual(["kai-desk-idle: medianMs 2.00 times the reference, over 1.5"], breaches)
        self.assertTrue(any("200 ms" in l and "2.00 (1.5)" in l for l in lines))

    def test_no_limit_set_reads_and_never_fails(self):
        reading, lines, breaches = kai.judge_ratios(self.with_limits(None, []),
                                                    [{"medianMs": 100, "p95Ms": 110}, {"medianMs": 100, "p95Ms": 110}],
                                                    {"kai-desk-idle": {"medianMs": 900, "p95Ms": 990}})
        self.assertEqual([], breaches)
        self.assertEqual(9.0, reading["entries"]["kai-desk-idle"]["medianMs"])
        self.assertTrue(any("No ratio limit is set yet" in l for l in lines))

    def test_a_runner_that_changed_speed_inside_the_job_is_said(self):
        reading, lines, _ = kai.judge_ratios(self.cfg, [{"medianMs": 100, "p95Ms": 110}, {"medianMs": 150, "p95Ms": 160}],
                                             {"kai-desk-idle": {"medianMs": 130, "p95Ms": 140}})
        self.assertEqual(125.0, reading["reference"]["medianMs"])
        self.assertTrue(any("changed speed inside this job" in l for l in lines))

    def test_the_committed_limit_holds_its_three_readings(self):
        # Each run's largest median ratio read again against the committed limit: all three pass with room.
        limit = self.cfg["ratio"]["limits"]["medianMs"]
        self.assertEqual(3, len(self.cfg["ratio"]["from"]))
        for ref, worst in ((182.5, 202.3), (143.85, 167.9), (264.55, 289.7)):
            _, _, breaches = kai.judge_ratios(self.cfg, [{"medianMs": ref}, {"medianMs": ref}], {"kai-desk-idle": {"medianMs": worst}})
            self.assertEqual([], breaches)
            self.assertLess(worst / ref * 1.2, limit)

    def test_an_unmeasured_reference_is_a_breach(self):
        _, _, breaches = kai.judge_ratios(self.cfg, [None, None], {"kai-desk-idle": {"medianMs": 130, "p95Ms": 140}})
        self.assertEqual(1, len(breaches))


if __name__ == "__main__":
    unittest.main()
