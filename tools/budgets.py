#!/usr/bin/env python3
"""The studio's frame and memory budgets (Phase I, I.7; F5).

    tools/budgets.py <shots_dir> <budgets.json>

Reads every <name>.measure.json the studio wrote with --measure (30 whole repaints
timed once the page has settled, whether it still asked for frames with nothing
moving, and the heap after a collection) and holds each to its page's budget in
budgets.json. Prints a Markdown table for the job's summary. Exits 1 when a page
is over a budget, asks for frames while idle where its budget says it must not, or
was budgeted and not measured; 2 on a usage error.
"""
import json
import pathlib
import sys

CHECKS = (
    ("medianMs", "median", "ms"),
    ("p95Ms", "p95", "ms"),
    ("heapMb", "heap", "MB"),
    ("restFps", "frames at rest", "/s"),
    # The rest again with the pointer left still over the window (--park=x,y).
    ("parkedRestFps", "frames at rest, the pointer still over the window", "/s"),
    # F1's guard (docs/PERFORMANCE.md §2.3): the composables a move of a carried card runs, at the 90th percentile of 80 moves
    # across cells and back (--carry-measure=true). Before F1 a move into a new cell recomposed every card in the deck.
    ("carryP90", "a carry's move (90th percentile)", "composables"),
)


def main(argv):
    if len(argv) != 3:
        print(__doc__)
        return 2
    shots, budgets = pathlib.Path(argv[1]), json.loads(pathlib.Path(argv[2]).read_text())
    pages = budgets.get("pages", {})
    measured = {p.name[: -len(".measure.json")]: json.loads(p.read_text()) for p in sorted(shots.glob("*.measure.json"))}
    rows, breaches = [], []
    for name, budget in pages.items():
        m = measured.get(name)
        if m is None:
            breaches.append(f"{name}: budgeted, not measured")
            rows.append(f"| {name} | — | — | — | — | — | — | — | not measured |")
            continue
        over = []
        budget = dict(budget)
        # Frames allowed at rest by name (a clock): that many in each started minute of the rest window, as frames a second.
        if "restFramesPerMinute" in budget and m.get("restMs"):
            import math
            window = m["restMs"] / 1000.0
            budget["restFps"] = round(budget["restFramesPerMinute"] * math.ceil(window / 60.0) / window + 0.005, 2)
        for key, word, unit in CHECKS:
            if key in budget and m.get(key) is None:
                over.append(f"{word} not measured")
            elif key in budget and m[key] > budget[key]:
                over.append(f"{word} {m[key]} {unit} over {budget[key]}")
        if budget.get("idle") and not m.get("idle", False):
            over.append("asks for frames with nothing moving")
        if m.get("askers"):
            over = [o + (" (waiting: " + "; ".join(m["askers"]) + ")" if o.startswith("frames at rest") else "") for o in over]
        breaches += [f"{name}: {o}" for o in over]
        cells = [f"{m.get(k, '—')} / {budget.get(k, '—')}" for k, _, _ in CHECKS]
        idle = "quiet" if m.get("idle") else "asks for frames"
        rows.append(f"| {name} | {' | '.join(cells)} | {idle} | {'over: ' + '; '.join(over) if over else 'within'} |")
    for name in measured:
        if name not in pages:
            rows.append(f"| {name} | {measured[name].get('medianMs')} | {measured[name].get('p95Ms')} | {measured[name].get('heapMb')} | {measured[name].get('restFps')} | {measured[name].get('parkedRestFps', '—')} | {measured[name].get('carryP90', '—')} | — | no budget |")
    print("### Frame and memory budgets\n")
    print(f"Measured at {next(iter(measured.values()), {}).get('width', '?')}×{next(iter(measured.values()), {}).get('height', '?')}, software Skia: measured / budget.\n")
    print("| page | median ms | p95 ms | heap MB | frames/s at rest | at rest, pointer still | composables a carry's move (p90) | when still | verdict |")
    print("|---|---|---|---|---|---|---|---|---|")
    print("\n".join(rows))
    breaches += material_ground(shots, budgets.get("materialGround"))
    if breaches:
        print("\n**Over budget:** " + "; ".join(breaches))
        for b in breaches:
            print(f"::error title=Over budget::{b}", file=sys.stderr)
        return 1
    return 0


def material_ground(shots, budget):
    """Material's ground on its own (MATERIAL.md §4.3, §4.4): material.ground.json, from the studio's --material-cost=true."""
    if not budget:
        return []
    path = shots / "material.ground.json"
    print("\n### Material's ground\n")
    if not path.exists():
        print("Budgeted, not measured (the studio's `--material-cost=true` writes `material.ground.json`).")
        return ["material ground: budgeted, not measured"]
    g = json.loads(path.read_text())
    over = []
    for key, word, unit in (("groundMs", "the ground's draw a frame", "ms"), ("groundShaderCpuPct", "the shader path's CPU", "% of a core")):
        if g.get(key) is None:
            over.append(f"{word} not measured")
        elif g[key] > budget[key]:
            over.append(f"{word} {g[key]} {unit} over {budget[key]}")
    print(f"Measured at {g.get('width')}×{g.get('height')}, software Skia: measured / budget.\n")
    print("| the ground's draw a frame, ms | the shader path's CPU, % of a core | the CPU path's CPU (its ladder holds it), % | the CPU path's rung | verdict |")
    print("|---|---|---|---|---|")
    print(f"| {g.get('groundMs')} / {budget['groundMs']} | {g.get('groundShaderCpuPct')} / {budget['groundShaderCpuPct']} | {g.get('groundCpuPct')} | {g.get('rung')} | {'over: ' + '; '.join(over) if over else 'within'} |")
    return [f"material ground: {o}" for o in over]


if __name__ == "__main__":
    sys.exit(main(sys.argv))
