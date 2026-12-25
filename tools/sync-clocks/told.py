#!/usr/bin/env python3
"""What the plays of two files lost, a line for each kind and clock. See README.md."""
import re
import sys


def read(name):
    plays = {}
    for line in open(name, encoding="utf-8"):
        where, seed, outcome = re.match(r"(.*), seed (\d+): (.*)", line).groups()
        plays.setdefault(where, {})[int(seed)] = outcome
    return plays


def lost(outcome):
    found = re.match(r"lost \[(.*?)\]", outcome)
    return set(filter(None, found.group(1).split(", "))) if found else {outcome}


one, other = read(sys.argv[1]), read(sys.argv[2])
print(f"{'plays that lose something':46}{'first':>7}{'second':>8}{'only the second':>17}{'end otherwise':>15}")
for where, plays in one.items():
    beside = other[where]
    a, b = ({s: lost(o) for s, o in of.items()} for of in (plays, beside))
    print(f"{where:46}{sum(map(bool, a.values())):7}{sum(map(bool, b.values())):8}"
          f"{sum(bool(b[s] - a[s]) for s in a):17}{sum(plays[s] != beside[s] for s in plays):15}")
