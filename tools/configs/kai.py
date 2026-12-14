#!/usr/bin/env python3
"""kai's configurations: the states kai's PC is really in, run in CI (docs/harness/CONFIGS.md).

    tools/configs/kai.py check                         the list against itself, the studio and kai's desk
    tools/configs/kai.py shoot --out DIR [--summary F] every ready entry shot by the studio, held to its budget and to its
                                                       ratio to the plain builder shot in the same job (IMPROVEMENTS #51)
    tools/configs/kai.py soaks [ID ...]                memory-soak.yml's matrix: one run per ready soak form, or those named
    tools/configs/kai.py seed --data DIR --id ID       (soak) the deck and the entry's preferences into the app's database
    tools/configs/kai.py soak-verdict DIR ID           (soak) the run held to its entry's soak budget
    tools/configs/kai.py observe [--status F] [--prefs F]   `observed` refreshed from a reading of kai's desk

Why it exists (A8): the studio held rest to 0 "on every page" while kai's PC drew 235 frames a second visible and 63
minimised on 1.2.20 (DECISIONS.md 2026-12-08). The studio measured a state kai's PC is never in. Every entry here is a
state kai's PC is in, with a budget; `check` fails an entry with no budget, and an entry with a flag the studio does not
read (shoot.sh passes unknown flags on, and the studio ignores them: a test that passes because nothing was tested).

An entry that needs something the studio or the soak cannot do yet names it (`needs`). It waits, said in the summary,
and runs by itself once the studio's sources show the need met (each need's `met`, a pattern over app/studio's sources).
Exit codes: 0 good, 1 a breach or an error in the list, 2 a usage error.
"""
import datetime
import json
import math
import pathlib
import re
import sqlite3
import subprocess
import sys

REPO = pathlib.Path(__file__).resolve().parents[2]
LIST = REPO / "tools" / "configs" / "kai.json"
STUDIO = REPO / "app" / "studio" / "src"
# Budget keys tools/budgets.py holds are read from its CHECKS, so a check it gains (perf's parkedRestFps, carryP90) is
# one an entry may use at once; awakeFps is held here, after budgets.py, since budgets.py does not hold it.
BUDGETS_PY = REPO / "tools" / "budgets.py"
OWN_BUDGET_KEYS = {"awakeFps"}
RULE_KEYS = {"restFramesPerMinute", "restWhy"}
# IMPROVEMENTS #51: a timed check is judged against the same run. The plain builder at kai's raster is shot first and last
# in the job (`reference`); each entry's frame times are read as a multiple of their mean, and the absolute ms budgets
# stay only as a loose ceiling. Runs on the same runner image read 153-170 ms and 440-457 ms medians (48001603745,
# 48007393004): the runner, not the app.
# The median only (the orchestrator, 2026-12-08): a p95 of 30 frames is the second-worst frame, so one stray frame moves it
# by half (kai-desk-parked read 1.54 times the reference at p95 and 1.11 at the median in run 48040632409); p95 stays only
# in the absolute ceiling.
RATIO_KEYS = ("medianMs",)
# The reference's two shots further apart than this, and the runner changed speed inside the job: the ratios are said
# to be less sure, never failed for it.
REFERENCE_DRIFT = 1.25
RATIO_RUNS = 3


def budget_keys(src=None):
    """The keys tools/budgets.py holds (its CHECKS), with the ones held here and the rules' own."""
    files = src.glob("tools/budgets.py") if src is not None else [("tools/budgets.py", BUDGETS_PY.read_text())]
    text = files[0][1] if files else ""
    block = text[text.index("CHECKS"):text.index("\n\n", text.index("CHECKS"))] if "CHECKS" in text else ""
    return set(re.findall(r'\("(\w+)",', block)) | OWN_BUDGET_KEYS | RULE_KEYS
SOAK_BUDGET_KEYS = {"growthMbPerS", "framesPerMinute", "framesPerMinuteMost", "faces", "page"}
WINDOWS = {"normal", "unfocused", "minimized"}
STALE_DAYS = 14
# Flags shoot.sh or this runner adds, which the studio reads under these names.
OWN_FLAGS = {"out", "measure", "name"}
# How the studio reads a flag: map["x"], map.get("x"), "x" in map, map.containsKey("x"), map.getOrElse("x", …).
READ = re.compile(r'(?:map|args)\[\s*"([a-z0-9-]+)"\s*\]|map\.(?:get|containsKey|getOrElse|getOrDefault)\(\s*"([a-z0-9-]+)"|"([a-z0-9-]+)"\s+in\s+map\b')


def load():
    return json.loads(LIST.read_text())


class Sources:
    """What the list is checked against: the studio's sources, and any file of the repository by glob. A test hands in
    its own ([studio] text, [files] {path: text})."""

    def __init__(self, studio=None, files=None):
        self.files = files
        self.studio = studio if studio is not None else "\n".join(p.read_text(errors="replace") for p in sorted(STUDIO.rglob("*.kt")))
        self._globbed = {}

    def glob(self, pattern):
        if pattern not in self._globbed:
            if self.files is not None:
                import fnmatch
                self._globbed[pattern] = [(k, v) for k, v in self.files.items() if fnmatch.fnmatch(k, pattern)]
            else:
                self._globbed[pattern] = [(str(p.relative_to(REPO)), p.read_text(errors="replace")) for p in sorted(REPO.glob(pattern)) if p.is_file()]
        return self._globbed[pattern]


def studio_text(root=STUDIO):
    return "\n".join(p.read_text(errors="replace") for p in sorted(root.rglob("*.kt")))


def studio_reads(text):
    return {next(g for g in m.groups() if g) for m in READ.finditer(text)}


def flag_name(flag):
    return flag.removeprefix("--").split("=", 1)[0]


def flag_value(flags, name):
    for f in flags:
        if flag_name(f) == name:
            return f.split("=", 1)[1] if "=" in f else "true"
    return None


def as_sources(src):
    return src if isinstance(src, Sources) else Sources(studio=src, files={})


def met(need, src):
    """A need is met when its pattern is in the studio's sources (a string), or in (or, with absent, gone from) the files
    of a glob. A glob that matches no file is never met: a moved file must not read as a removed line."""
    m, src = need.get("met"), as_sources(src)
    if not m:
        return False
    if isinstance(m, str):
        return re.search(m, src.studio) is not None
    files = src.glob(m["in"])
    if not files:
        return False
    found = any(re.search(m["pattern"], text) for _, text in files)
    return not found if m.get("absent") else found


def waiting(names, needs, src):
    """The needs among [names] that block and are not met yet."""
    return [n for n in names if needs.get(n, {}).get("blocks", True) and not met(needs.get(n, {}), src)]


def pointer_flags(pointer):
    """Where the pointer was last, as studio flags: resting inside at x,y, or gone out of the window there."""
    if "inside" in pointer:
        return ["--park=%g,%g" % tuple(pointer["inside"])]
    if "leftVia" in pointer:
        return ["--leave=%g,%g" % tuple(pointer["leftVia"])]
    return []


def pointer_word(pointer):
    if "inside" in pointer:
        return "inside@%g,%g" % tuple(pointer["inside"])
    if "leftVia" in pointer:
        return "left@%g,%g" % tuple(pointer["leftVia"])
    return "never"


def test_declared(name, src):
    """The test source files that declare class [name] (any module's jvmTest, commonTest or androidTest)."""
    return [(path, text) for path, text in as_sources(src).glob("app/*/src/*Test/**/*.kt") if re.search(rf"\bclass\s+{re.escape(name)}\b", text)]


def check(cfg, src):
    """Errors (the list is wrong) and warnings (the list may be out of date)."""
    src = as_sources(src)
    errors, warnings = [], []
    needs = cfg.get("needs", {})
    reads = studio_reads(src.studio) | OWN_FLAGS
    base = cfg.get("base", {}).get("studio", [])
    base_needs = cfg.get("base", {}).get("needs", [])
    for n in base_needs:
        if n not in needs:
            errors.append(f"the base needs {n!r}, which the list does not describe")
    seen = set()
    for c in cfg.get("configs", []):
        i = c.get("id", "?")
        if not re.fullmatch(r"kai-[a-z0-9-]+", i):
            errors.append(f"{i}: an id is kai- and lower case words")
        if i in seen:
            errors.append(f"{i}: two entries share the id")
        seen.add(i)
        for k in ("state", "seen"):
            if not c.get(k):
                errors.append(f"{i}: says no {k} (A8: every state names where it was seen)")
        ptr = c.get("pointer")
        if not isinstance(ptr, dict) or sum(k in ptr for k in ("never", "inside", "leftVia")) != 1:
            errors.append(f"{i}: says no pointer (never, inside [x, y] or leftVia [x, y]): a state is where the pointer was last too")
        elif any(not (0 <= v <= 1) for k in ("inside", "leftVia") for v in ptr.get(k, [])):
            errors.append(f"{i}: a pointer's x and y are fractions of the window")
        studio, soak, tests = c.get("studio"), c.get("soak"), c.get("tests")
        if studio is None and soak is None and tests is None:
            errors.append(f"{i}: no studio, soak or test form, so nothing holds it")
        if studio is not None:
            b = c.get("budget")
            if not isinstance(b, dict) or "restFps" not in b:
                errors.append(f"{i}: no budget (each studio entry holds at least restFps)")
            elif set(b) - budget_keys(src) - {k for n in studio.get("needs", []) for k in needs.get(n, {}).get("budgetKeys", []) if not met(needs.get(n, {}), src)}:
                # A key a waiting need brings (perf's parkedRestFps with --park) is accepted while its form waits.
                errors.append(f"{i}: budget keys nothing holds: {sorted(set(b) - budget_keys(src))}")
            elif "restFramesPerMinute" in b and not b.get("restWhy"):
                errors.append(f"{i}: frames allowed at rest need their reason (restWhy)")
            if not c.get("budgetWhy"):
                errors.append(f"{i}: a budget with no reason (budgetWhy)")
            covered = {f for n in studio.get("needs", []) + base_needs for f in needs.get(n, {}).get("flags", []) if not met(needs.get(n, {}), src)}
            for f in base + studio.get("flags", []) + (pointer_flags(ptr) if isinstance(ptr, dict) else []):
                n = flag_name(f)
                if n not in reads and n not in covered:
                    errors.append(f"{i}: the studio does not read --{n}, so it would be ignored; name the need it waits on")
        if tests is not None:
            names = tests.get("names", [])
            if not names:
                errors.append(f"{i}: a test form names no test")
            covered = {t for n in tests.get("needs", []) for t in needs.get(n, {}).get("tests", []) if not met(needs.get(n, {}), src)}
            for t in names:
                found = test_declared(t, src)
                if not found and t not in covered:
                    errors.append(f"{i}: no test class {t} in any module's tests, and no need it waits on names it")
                for path, text in found:
                    if re.search(r"@(Ignore|Disabled)\b", text):
                        errors.append(f"{i}: {t} ({path}) is switched off with an annotation: a test that does not run holds nothing")
        for form, block in (("studio", studio), ("soak", soak), ("tests", tests)):
            for n in (block or {}).get("needs", []):
                if n not in needs:
                    errors.append(f"{i}: its {form} form needs {n!r}, which the list does not describe")
        if soak is not None:
            sb = soak.get("budget")
            if not isinstance(sb, dict) or not {"growthMbPerS", "framesPerMinute"} <= set(sb):
                errors.append(f"{i}: its soak has no budget (growthMbPerS and framesPerMinute)")
            elif set(sb) - SOAK_BUDGET_KEYS:
                errors.append(f"{i}: soak budget keys nothing holds: {sorted(set(sb) - SOAK_BUDGET_KEYS)}")
            if soak.get("window", "normal") not in WINDOWS:
                errors.append(f"{i}: a soak's window is one of {sorted(WINDOWS)}")
            if not soak.get("budgetWhy"):
                errors.append(f"{i}: a soak budget with no reason (budgetWhy)")
    ref = cfg.get("reference")
    if not isinstance(ref, dict) or not ref.get("id") or not ref.get("studio") or not ref.get("why"):
        errors.append("no reference shot (reference: id, studio, why): each entry's frame times are read against it (IMPROVEMENTS #51)")
    else:
        if ref["id"] in seen:
            errors.append(f"the reference shares its id with an entry ({ref['id']})")
        for f in ref["studio"]:
            if flag_name(f) not in reads:
                errors.append(f"reference: the studio does not read --{flag_name(f)}, so it would be ignored")
    ratio = cfg.get("ratio")
    limits = ratio.get("limits") if isinstance(ratio, dict) else None
    if not isinstance(limits, dict) or not limits or set(limits) - set(RATIO_KEYS):
        errors.append(f"ratio.limits names each of {', '.join(RATIO_KEYS)} (a multiple of the reference, or null until set)")
    else:
        for k, v in limits.items():
            if v is not None and (isinstance(v, bool) or not isinstance(v, (int, float)) or v <= 0):
                errors.append(f"ratio.limits.{k} is a positive multiple of the reference, or null")
        if any(v is not None for v in limits.values()) and len(ratio.get("from", [])) < RATIO_RUNS:
            errors.append(f"a ratio limit is set from at least {RATIO_RUNS} runs' readings, named in ratio.from")
        if not ratio.get("why"):
            errors.append("ratio: a limit with no reason (why)")
    for n, need in needs.items():
        if not need.get("what") or not need.get("who"):
            errors.append(f"need {n}: says what it is and who would make it")
        m = need.get("met")
        if isinstance(m, dict) and not {"pattern", "in"} <= set(m):
            errors.append(f"need {n}: a pattern in files names its pattern and its files (in)")
        for pattern in ([m] if isinstance(m, str) else [m.get("pattern", "")] if isinstance(m, dict) else []):
            try:
                re.compile(pattern)
            except re.error as e:
                errors.append(f"need {n}: its pattern does not compile ({e})")
    # The list shoots kai's desk as it was last read (A10: ground truth from outside the loop).
    obs = cfg.get("observed", {})
    for key, flag, word in (("persona", "persona", str), ("theme", "theme", lambda v: str(v).lower()),
                            ("groupArrangement", "arrange", lambda v: str(v).lower()), ("scale", "scale", lambda v: "%g" % float(v))):
        if key in obs and flag_value(base, flag) not in (None, word(obs[key])):
            errors.append(f"kai's desk reads {key} {obs[key]}, but the list shoots --{flag}={flag_value(base, flag)}")
    if obs.get("panelOpen") and flag_value(base, "ai") is None:
        errors.append("kai's desk has Ai's panel docked, but the list shoots no --ai panel")
    try:
        age = (datetime.date.today() - datetime.date.fromisoformat(obs.get("on", ""))).days
        if age > STALE_DAYS:
            warnings.append(f"kai's desk was last read {age} days ago ({obs['on']}): read it again (tools/configs/kai.py observe)")
    except ValueError:
        errors.append("observed.on is not a date")
    return errors, warnings


def plan(cfg, src):
    """Each entry's studio command, soak run and tests, or what each waits on."""
    src = as_sources(src)
    needs = cfg.get("needs", {})
    base_needs = cfg.get("base", {}).get("needs", [])
    rows = []
    for c in cfg["configs"]:
        row = {"id": c["id"], "state": c["state"]}
        s = c.get("studio")
        if s is not None:
            names = base_needs + s.get("needs", [])
            flags = cfg["base"]["studio"] + pointer_flags(c.get("pointer", {})) + s.get("flags", [])
            flags += [f for n in names if met(needs.get(n, {}), src) for f in needs[n].get("adds", [])]
            row["studio"] = {"flags": flags, "waits": waiting(names, needs, src),
                             "unmetSoft": [n for n in names if not needs.get(n, {}).get("blocks", True) and not met(needs[n], src)]}
        k = c.get("soak")
        if k is not None:
            row["soak"] = {"waits": waiting(k.get("needs", []), needs, src)}
        t = c.get("tests")
        if t is not None:
            row["tests"] = {"names": t.get("names", []), "waits": waiting(t.get("needs", []), needs, src)}
        rows.append(row)
    return rows


def reference_flags(cfg, src):
    """The reference's studio flags, with what the base's met needs add (the foil as the entries draw it)."""
    src = as_sources(src)
    needs = cfg.get("needs", {})
    flags = list(cfg["reference"]["studio"])
    flags += [f for n in cfg.get("base", {}).get("needs", []) if met(needs.get(n, {}), src) for f in needs[n].get("adds", [])]
    return flags


def judge_ratios(cfg, refs, measured):
    """Each entry's frame times as a multiple of the reference shot in the same job (IMPROVEMENTS #51).

    refs: the reference's measures, first and last; measured: {entry: its measure}. Returns the reading
    ({"reference": …, "drift": …, "entries": {entry: {key: ratio}}}), the summary's lines and the breaches."""
    limits = cfg.get("ratio", {}).get("limits", {})
    refs = [r for r in refs if r]
    lines, breaches = ["### kai's configurations against the plain builder in this job", ""], []
    if not refs:
        breaches.append("the reference was not measured, so no entry could be read against it")
        return {}, lines + ["**The reference was not measured**, so no ratio could be read."], breaches
    base = {k: sum(r[k] for r in refs) / len(refs) for k in RATIO_KEYS if all(r.get(k) for r in refs)}
    medians = [r.get("medianMs") for r in refs if r.get("medianMs")]
    drift = max(medians) / min(medians) if medians else None
    reading = {"reference": base, "shots": [{k: r.get(k) for k in RATIO_KEYS} for r in refs], "drift": drift, "entries": {}}
    shots = ", ".join(f"{r.get('medianMs')}/{r.get('p95Ms')}" for r in refs)
    lines.append(f"The reference ({cfg['reference']['id']}, {cfg['reference'].get('what', 'the plain builder')}) drew "
                 f"{base.get('medianMs', 0):.1f} ms median and {base.get('p95Ms', 0):.1f} ms p95, the mean of its shots first "
                 f"and last ({shots} ms). Each entry below is a multiple of it; the absolute budgets above are only a loose "
                 f"ceiling.")
    if drift and drift > REFERENCE_DRIFT:
        lines.append(f"\n**The runner changed speed inside this job**: the reference's two shots are {drift:.2f} times apart, "
                     f"so these ratios are less sure than usual.")
    lines += ["", "| entry | " + " | ".join(f"{k} | × reference (limit)" for k in RATIO_KEYS) + " | verdict |",
              "|---|" + "---|---|" * len(RATIO_KEYS) + "---|"]
    for name, m in measured.items():
        if not m:
            continue
        cells, over, ratios = [], [], {}
        for k in RATIO_KEYS:
            if k not in base or m.get(k) is None:
                cells += [str(m.get(k, "—")), "—"]
                continue
            r = m[k] / base[k]
            ratios[k] = round(r, 3)
            limit = limits.get(k)
            cells += [f"{m[k]} ms", f"{r:.2f} ({limit if limit is not None else 'not set'})"]
            if limit is not None and r > limit:
                over.append(f"{k} {r:.2f} times the reference, over {limit}")
        reading["entries"][name] = ratios
        breaches += [f"{name}: {o}" for o in over]
        lines.append(f"| {name} | {' | '.join(cells)} | {'over: ' + '; '.join(over) if over else 'within'} |")
    if all(v is None for v in limits.values()):
        lines.append(f"\nNo ratio limit is set yet: they are set from {RATIO_RUNS} runs' readings (`kai-ratios.json` in each "
                     f"run's kai-configs artifact), and this run is one of them.")
    else:
        lines.append(f"\nLimits set from {', '.join(cfg['ratio'].get('from', []))}.")
    return reading, lines, breaches


def describe_waits(cfg, names):
    return ", ".join(f"`{n}`" for n in names)


def cmd_check(cfg, src, out=sys.stdout):
    src = as_sources(src)
    errors, warnings = check(cfg, src)
    rows = plan(cfg, src)
    o = cfg["observed"]
    print("### kai's configurations: the list\n", file=out)
    print(f"kai's desk as last read ({o['on']}): {o.get('os')}, {o.get('renderer')}, {o.get('displayHz')} Hz, {o.get('display')}, "
          f"interface scale {o.get('scale')}, {o.get('persona')} docked on the {o.get('page')}.\n", file=out)
    print("| entry | pointer | studio | tests | soak |", file=out)
    print("|---|---|---|---|---|", file=out)
    for r, c in zip(rows, cfg["configs"]):
        s = r.get("studio")
        st = "—" if s is None else ("waits on " + describe_waits(cfg, s["waits"]) if s["waits"] else "runs")
        if s is not None and s["unmetSoft"] and not s["waits"]:
            st += " (without " + describe_waits(cfg, s["unmetSoft"]) + ")"
        t = r.get("tests")
        ts = "—" if t is None else ("waits on " + describe_waits(cfg, t["waits"]) if t["waits"] else "held by " + ", ".join(t["names"]) + " (its module's test job)")
        k = r.get("soak")
        sk = "—" if k is None else ("waits on " + describe_waits(cfg, k["waits"]) if k["waits"] else "runs when soak=kai is dispatched")
        print(f"| {r['id']} | {pointer_word(c.get('pointer', {}))} | {st} | {ts} | {sk} |", file=out)
    unmet = [(n, x) for n, x in cfg.get("needs", {}).items() if not met(x, src)]
    if unmet:
        print("\nWhat the waiting forms need:\n", file=out)
        for n, x in unmet:
            print(f"- `{n}`: {x['what']}. Who: {x['who']}.", file=out)
    for w in warnings:
        print(f"\n**Warning:** {w}", file=out)
        print(f"::warning title=kai's configurations::{w}", file=sys.stderr)
    if errors:
        print("\n**The list is wrong:** " + "; ".join(errors), file=out)
        for e in errors:
            print(f"::error title=kai's configurations::{e}", file=sys.stderr)
        return 1
    return 0


def cmd_shoot(cfg, src, argv):
    outdir = pathlib.Path(opt(argv, "--out") or sys.exit("shoot needs --out DIR"))
    summary = opt(argv, "--summary")
    outdir.mkdir(parents=True, exist_ok=True)
    sink = open(summary, "a") if summary else sys.stdout
    status = cmd_check(cfg, src, sink)
    if status:
        return status
    budgets, failed = {"about": "Written by tools/configs/kai.py from tools/configs/kai.json: each ready entry's budget.", "pages": {}}, []

    def shoot(name, flags):
        cmd = [str(REPO / "tools" / "shoot.sh"), f"--out={outdir}", "--measure=true", f"--name={name}", *flags]
        print("[kai-configs] " + " ".join(cmd[1:]), flush=True)
        if subprocess.run(cmd).returncode != 0 or not (outdir / f"{name}.measure.json").exists():
            failed.append(name)

    ready = [r for r in plan(cfg, src) if r.get("studio") is not None and not r["studio"]["waits"]]
    # The reference is shot first and last, so a runner that changes speed inside the job is seen (IMPROVEMENTS #51).
    ref_names = [f"{cfg['reference']['id']}-first", f"{cfg['reference']['id']}-last"] if ready else []
    if ready:
        shoot(ref_names[0], reference_flags(cfg, src))
    for r in ready:
        budgets["pages"][r["id"]] = next(c["budget"] for c in cfg["configs"] if c["id"] == r["id"])
        shoot(r["id"], r["studio"]["flags"])
    if ready:
        shoot(ref_names[1], reference_flags(cfg, src))
    (outdir / "kai-budgets.json").write_text(json.dumps(budgets, indent=2) + "\n")
    print("", file=sink)
    if not budgets["pages"]:
        print("No entry is ready for the studio yet.", file=sink)
        sink.flush()
        return 0
    held = subprocess.run([sys.executable, str(REPO / "tools" / "budgets.py"), str(outdir), str(outdir / "kai-budgets.json")],
                          capture_output=True, text=True)
    print(held.stdout.replace("### Frame and memory budgets", "### kai's configurations: measured"), file=sink)
    sys.stderr.write(held.stderr)
    own = []
    for name, b in budgets["pages"].items():
        m = outdir / f"{name}.measure.json"
        if m.exists() and "awakeFps" in b:
            got = json.loads(m.read_text()).get("awakeFps")
            if got is None or got > b["awakeFps"]:
                own.append(f"{name}: frames awake {got} /s over {b['awakeFps']}")
    if own:
        print("\n**Over budget (held here):** " + "; ".join(own), file=sink)
        for o in own:
            print(f"::error title=Over budget::{o}", file=sys.stderr)
    def measure(name):
        m = outdir / f"{name}.measure.json"
        return json.loads(m.read_text()) if m.exists() else None

    reading, lines, ratio_breaches = judge_ratios(cfg, [measure(n) for n in ref_names],
                                                  {name: measure(name) for name in budgets["pages"]})
    reading["limits"] = cfg["ratio"]["limits"]
    (outdir / "kai-ratios.json").write_text(json.dumps(reading, indent=2) + "\n")
    print("\n" + "\n".join(lines), file=sink)
    if ratio_breaches:
        print("\n**Over the ratio limit:** " + "; ".join(ratio_breaches), file=sink)
        for b in ratio_breaches:
            print(f"::error title=Over the ratio limit::{b}", file=sys.stderr)
    for f in failed:
        print(f"\n**{f}: the studio did not measure it** (its log is above in the job).", file=sink)
        print(f"::error title=kai's configurations::{f}: the studio did not measure it", file=sys.stderr)
    sink.flush()
    return 1 if failed or own or held.returncode or ratio_breaches else 0


def cmd_soaks(cfg, src, ids=()):
    """memory-soak's matrix: one run per ready soak form, or only the entries named (kai:<id>,<id>)."""
    rows = plan(cfg, src)
    if ids:
        known = {r["id"]: r for r in rows}
        wrong = [i for i in ids if i not in known or known[i].get("soak") is None or known[i]["soak"]["waits"]]
        if wrong:
            print(f"no ready soak form for {', '.join(wrong)}: an entry's id, with a soak that waits on nothing")
            return 1
        rows = [r for r in rows if r["id"] in ids]
    runs = []
    for r in rows:
        k = r.get("soak")
        if k is None or k["waits"]:
            continue
        soak = next(c["soak"] for c in cfg["configs"] if c["id"] == r["id"])
        runs.append({"id": r["id"], "renderer": soak.get("renderer", "auto"), "minutes": str(soak.get("minutes", 25)),
                     "motion": soak.get("motion", "rest"), "ambient": "normal", "window": soak.get("window", "normal"),
                     "crews": str(soak.get("crews", 0)),
                     "pointer": pointer_word(next(c for c in cfg["configs"] if c["id"] == r["id"]).get("pointer", {}))})
    print(json.dumps(runs))
    return 0 if runs else 1


def merge(into, patch):
    for k, v in patch.items():
        into[k] = merge(into.get(k) if isinstance(into.get(k), dict) else {}, v) if isinstance(v, dict) else v
    return into


def read_ydk(path):
    """A .ydk/.ydkx: its sections as comma-separated passcodes, and the extended payload's JSON, if any."""
    sections, extended, at = {"main": [], "extra": [], "side": []}, None, None
    lines = path.read_text().splitlines()
    for n, line in enumerate(lines):
        s = line.strip()
        if s == "#ydkx-extended":
            extended = "\n".join(lines[n + 1:]).strip() or None
            break
        if s in ("#main", "#extra", "!side"):
            at = s.strip("#!")
        elif s.isdigit() and at:
            sections[at].append(s)
    return {k: ",".join(v) for k, v in sections.items()}, extended


def cmd_seed(cfg, argv):
    data = pathlib.Path(opt(argv, "--data") or sys.exit("seed needs --data DIR"))
    entry = next((c for c in cfg["configs"] if c["id"] == opt(argv, "--id")), None) or sys.exit("seed needs --id of an entry")
    dbs = sorted(data.glob("*.db"))
    if len(dbs) != 1:
        print(f"seed: expected the app's one database in {data}, found {[d.name for d in dbs]}")
        return 1
    db = sqlite3.connect(dbs[0])
    tables = {r[0] for r in db.execute("SELECT name FROM sqlite_master WHERE type='table'")}
    if not {"preferenceEntity", "deckEntity"} <= tables:
        print(f"seed: {dbs[0].name} has no preferenceEntity or deckEntity table ({sorted(tables)})")
        return 1
    base = cfg["base"]
    sections, extended = read_ydk(REPO / base["deck"])
    now = int(datetime.datetime.now().timestamp() * 1000)
    deck_id = base["prefs"].get("defaultDeckId", "kai-configs")
    db.execute("INSERT OR REPLACE INTO deckEntity(id, name, main, extra, side, notes, extendedJson, createdAtEpochMs, updatedAtEpochMs) "
               "VALUES (?, ?, ?, ?, ?, '', ?, ?, ?)", (deck_id, "kai's configurations", sections["main"], sections["extra"], sections["side"], extended, now, now))
    row = db.execute("SELECT prefValue FROM preferenceEntity WHERE prefKey = 'neue.ui'").fetchone()
    prefs = json.loads(row[0]) if row else {}
    merge(prefs, base["prefs"])
    merge(prefs, entry.get("soak", {}).get("prefs", {}))
    db.execute("INSERT OR REPLACE INTO preferenceEntity(prefKey, prefValue) VALUES ('neue.ui', ?)", (json.dumps(prefs),))
    db.commit()
    db.close()
    print(f"seed: {dbs[0].name} holds the deck {deck_id} ({len(sections['main'].split(','))} main) and neue.ui for {entry['id']}")
    return 0


MINUTE = re.compile(r"^(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d)\s+memory .*?process (?:private|resident) (\d+) MB.*?(\d+) frames in the last minute(.*)$")


def slope(xs, ys):
    n = len(xs)
    if n < 2:
        return None
    mx, my = sum(xs) / n, sum(ys) / n
    den = sum((x - mx) ** 2 for x in xs)
    return None if den == 0 else sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / den


def cmd_soak_verdict(cfg, argv):
    if len(argv) != 2:
        print(__doc__)
        return 2
    soak_dir, entry_id = pathlib.Path(argv[0]), argv[1]
    entry = next((c for c in cfg["configs"] if c["id"] == entry_id), None)
    if entry is None or "soak" not in entry:
        print(f"soak-verdict: {entry_id} is not an entry with a soak form")
        return 2
    soak, budget = entry["soak"], entry["soak"]["budget"]
    rows = []
    for log in sorted(soak_dir.glob("neue*.log")):
        for line in log.read_text(errors="replace").splitlines():
            m = MINUTE.search(line)
            if m:
                rows.append((datetime.datetime.strptime(m.group(1), "%Y-%m-%d %H:%M:%S"), int(m.group(2)), int(m.group(3)), m.group(4)))
    print(f"### kai's configurations: soak {entry_id}\n\n{entry['state']}\n")
    breaches, notes = [], []
    if not rows:
        breaches.append("no minute lines: the app did not run, or its log was not kept")
    else:
        t0 = rows[0][0]
        secs = [(r[0] - t0).total_seconds() + 60 for r in rows]
        late = [(s, r) for s, r in zip(secs, rows) if s >= 120] or list(zip(secs, rows))
        growth = slope([s for s, _ in late], [r[1] for _, r in late])
        rest = [r[2] for s, r in zip(secs, rows) if s >= 180]
        median = sorted(rest)[len(rest) // 2] if rest else None
        print(f"| measure | reading | budget |\n|---|---|---|")
        print(f"| private bytes' growth after 120 s, MB/s | {growth:.3f} | {budget['growthMbPerS']} |" if growth is not None else "| growth | — | — |")
        print(f"| frames a minute from minute 3, median (most) | {median} ({max(rest) if rest else '—'}) | {budget['framesPerMinute']} |")
        if growth is not None and growth > budget["growthMbPerS"]:
            breaches.append(f"private bytes grew {growth:.3f} MB/s, over {budget['growthMbPerS']}")
        if median is None:
            breaches.append("ran under three minutes, so nothing was measured at rest")
        elif median > budget["framesPerMinute"]:
            breaches.append(f"{median} frames a minute at rest (median), over {budget['framesPerMinute']}")
        if rest and "framesPerMinuteMost" in budget and max(rest) > budget["framesPerMinuteMost"]:
            breaches.append(f"{max(rest)} frames in a minute at rest (the most), over {budget['framesPerMinuteMost']}")
        # The state was the one claimed: the app's own words for what it showed (the minute line's notes).
        tail = " ".join(r[3] for r in rows[-5:])
        for key, word in (("faces", "live faces"), ("page", "page")):
            if budget.get(key) and budget[key].lower() not in tail.lower():
                breaches.append(f"the minute lines never say {word} {budget[key]!r}: the app was not in the state claimed")
    window = soak.get("window", "normal")
    samples = soak_dir / "samples.csv"
    if samples.exists() and window != "normal":
        import csv
        with open(samples) as f:
            got = [r for r in csv.DictReader(f) if "foreground" in r]
        if not got:
            breaches.append(f"the sampler kept no window state, so {window} is not confirmed")
        else:
            want = (lambda r: r["iconic"] == "1") if window == "minimized" else (lambda r: r["foreground"] == "0" and r["iconic"] == "0")
            share = sum(1 for r in got if want(r)) / len(got)
            notes.append(f"window {window} in {share:.0%} of {len(got)} samples")
            if share < 0.9:
                breaches.append(f"the window was {window} in only {share:.0%} of the samples")
    elif window != "normal":
        breaches.append(f"no samples.csv, so {window} is not confirmed")
    for n in notes:
        print(f"\n{n}.")
    if breaches:
        print("\n**Over budget or not as claimed:** " + "; ".join(breaches))
        for b in breaches:
            print(f"::error title=Soak {entry_id}::{b}", file=sys.stderr)
        return 1
    print("\nWithin budget, in the state claimed.")
    return 0


def cmd_observe(cfg, argv):
    """Refreshes `observed` from what the operator read on kai's desk: desk_status's text and desk_prefs' JSON, each saved
    to a file by the session that read them. Only what a reading says is changed; the rest keeps its source."""
    obs, said = cfg["observed"], []
    status = opt(argv, "--status")
    if status:
        t = pathlib.Path(status).read_text(errors="replace")
        m = re.search(r"^App: Neue Master Tool \S+ on \w+ \(([^)]*)\)", t, re.M)
        if m:
            obs["os"] = m.group(1)
            said.append("os")
        m = re.search(r"frames in the last minute, ([A-Z0-9_]+)", t)
        if m:
            obs["renderer"] = m.group(1)
            said.append("renderer")
        m = re.search(r"^Page in view: ([^·\n]+)", t, re.M)
        if m:
            obs["page"] = m.group(1).strip()
            said.append("page")
        m = re.search(r"(\d+)\s*Hz", t)
        if m:
            obs["displayHz"] = int(m.group(1))
            said.append("displayHz")
    prefs = opt(argv, "--prefs")
    if prefs:
        p = json.loads(pathlib.Path(prefs).read_text())
        p = p.get("neue.ui", p)
        for key, path in (("theme", ("theme",)), ("scale", ("scale",)), ("foil", ("foil",)), ("hdArt", ("hdArt",)), ("slidesAutoplay", ("slidesAutoplay",)), ("groupArrangement", ("groupArrangement",)),
                          ("groupsPanel", ("groupsPanel",)), ("persona", ("ai", "persona")), ("panelOpen", ("ai", "panelOpen"))):
            v = p
            for k in path:
                v = v.get(k) if isinstance(v, dict) else None
            if v is not None:
                obs[key] = v
                said.append(key)
    if not said:
        print("observe: nothing in the reading changed the list (give --status and/or --prefs files)")
        return 1
    obs["on"] = datetime.date.today().isoformat()
    obs["from"] = f"the operator on kai's desk, {obs['on']}: " + ", ".join(said) + "; the rest as before"
    LIST.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n")
    print(f"observe: {', '.join(said)} read; run `kai.py check` to see whether the list still shoots kai's desk")
    return 0


def opt(argv, name):
    for n, a in enumerate(argv):
        if a == name and n + 1 < len(argv):
            return argv[n + 1]
        if a.startswith(name + "="):
            return a.split("=", 1)[1]
    return None


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 2
    cfg, src = load(), Sources()
    cmd, rest = argv[1], argv[2:]
    if cmd == "check":
        return cmd_check(cfg, src)
    if cmd == "shoot":
        return cmd_shoot(cfg, src, rest)
    if cmd == "soaks":
        return cmd_soaks(cfg, src, rest)
    if cmd == "seed":
        return cmd_seed(cfg, rest)
    if cmd == "soak-verdict":
        return cmd_soak_verdict(cfg, rest)
    if cmd == "observe":
        return cmd_observe(cfg, rest)
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
