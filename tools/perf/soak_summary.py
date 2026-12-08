#!/usr/bin/env python3
"""A memory soak's reading (docs/PERFORMANCE.md §1).

    tools/perf/soak_summary.py <soak_dir> "<what was run>"

Reads samples.csv (seconds, privateMb, workingSetMb every 10 s) and the app's log from
memory-soak.yml, and prints Markdown: the growth of private bytes in MB a second (a least
squares line after the first two minutes, when the pool and fonts have loaded), the first
and last readings, and the app's own minute lines (frames drawn and the render API).
"""
import csv
import pathlib
import re
import sys


def slope(xs, ys):
    n = len(xs)
    if n < 2:
        return None
    mx, my = sum(xs) / n, sum(ys) / n
    den = sum((x - mx) ** 2 for x in xs)
    return None if den == 0 else sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / den


def main(argv):
    if len(argv) != 3:
        print(__doc__)
        return 2
    soak = pathlib.Path(argv[1])
    rows = []
    # The app's own minute lines first: they read the JVM's process, where a sampler outside may read the launcher's.
    stamps = []
    for log in sorted(soak.glob("neue*.log")):
        for line in log.read_text(errors="replace").splitlines():
            m = re.search(r"^(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d).*process (?:private|resident) (\d+) MB, (?:working set|anonymous) (\d+) MB", line)
            if m:
                stamps.append((m.group(1), int(m.group(2)), int(m.group(3))))
    if stamps:
        import datetime
        t0 = datetime.datetime.strptime(stamps[0][0], "%Y-%m-%d %H:%M:%S")
        rows = [(int((datetime.datetime.strptime(t, "%Y-%m-%d %H:%M:%S") - t0).total_seconds()) + 60, a, b) for t, a, b in stamps]
    elif (soak / "samples.csv").exists():
        with open(soak / "samples.csv") as f:
            for r in csv.DictReader(f):
                rows.append((int(r["seconds"]), int(r["privateMb"]), int(r["workingSetMb"])))
    print(f"### Memory soak: {argv[2]}\n")
    if not rows:
        print("No samples: the app did not start.")
        return 1
    late = [r for r in rows if r[0] >= 120] or rows
    sp = slope([r[0] for r in late], [r[1] for r in late])
    sw = slope([r[0] for r in late], [r[2] for r in late])
    print("| | private MB | working set MB |")
    print("|---|---|---|")
    print(f"| first ({rows[0][0]} s) | {rows[0][1]} | {rows[0][2]} |")
    print(f"| last ({rows[-1][0]} s) | {rows[-1][1]} | {rows[-1][2]} |")
    print(f"| growth after 120 s, MB/s | {sp:.3f} | {sw:.3f} |" if sp is not None and sw is not None else "| growth | — | — |")
    lines = []
    for log in sorted(soak.glob("neue*.log")):
        for line in log.read_text(errors="replace").splitlines():
            if "frames in the last minute" in line or "renderer:" in line:
                lines.append(line)
    print("\nThe app's own lines:\n\n```")
    print("\n".join(lines[-30:]) or "(none)")
    print("```")
    frames = [int(m.group(1)) for m in (re.search(r"(\d+) frames in the last minute", l) for l in lines) if m]
    if frames:
        print(f"\nFrames a minute: median {sorted(frames)[len(frames) // 2]}, last {frames[-1]}.")
    # A soak's crews (docs/PERFORMANCE.md §2.2d): each crew's end and a minute after, with the process and the JVM then.
    crews = []
    for log in sorted(soak.glob("neue*.log")):
        for line in log.read_text(errors="replace").splitlines():
            if " soak: " in line:
                crews.append(line)
    if crews:
        print("\nThe crews (private bytes after each, and what the JVM holds: heap committed, non-heap, direct, threads):\n\n```")
        print("\n".join(crews))
        print("```")
        ends = [int(m.group(1)) for m in (re.search(r"soak: a minute after crew \d+ .*process (?:private|resident) (\d+) MB", l) for l in crews) if m]
        print("\nA hosted runner has no GPU: Direct3D there is Microsoft's WARP adapter (or Skia's software path), so Skia's GPU "
              "caches and glyph atlases do not sit in a graphics driver's memory as on kai's card, and what they cost may read "
              "differently there. The heap, the JVM and the app's own native memory read the same.")
        if len(ends) >= 3:
            per = (ends[-1] - ends[1]) / (len(ends) - 2)
            print(f"\nPrivate bytes a minute after each crew: {', '.join(map(str, ends))} MB; after the second, {per:+.1f} MB a crew.")
    if any(soak.glob("hs_err*")):
        print("\n**A native crash report was written** (hs_err in the artifact).")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
