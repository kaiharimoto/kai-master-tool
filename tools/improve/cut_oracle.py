"""The critic's check of still_asks.rs: whole events played, and how often what a record was told came true.
Pairing by score, floats down, no rematch asked of it, tie-breakers a coin. python3 tools/improve/cut_oracle.py"""
import random, sys
from collections import defaultdict
from math import comb

def line(r, cut, n):
    cum, safe = 0.0, -1
    for k in range(r + 1):
        nxt = cum + n / 2 ** r * comb(r, k)
        if nxt > cut + .5: break
        cum, safe = nxt, k
    return safe, cum

def asks(r, cut, n, won, lost):
    left = r - won - lost
    safe, fits = line(r, cut, n)
    if won + lost == 0 or left < 0 or cut == 0 or n <= cut or safe >= r: return None
    some = safe < 0 or cut - fits >= .5
    spare = safe - lost
    if spare >= left: return 'makes it already'
    if spare >= 0: return 'win some or all'
    if spare < -1 or not some: return 'short of it'
    return 'tie-breakers'

def event(rng, n, r, cut, draws, drops):
    pts, w, l = [0] * n, [0] * n, [0] * n
    alive, said = set(range(n)), defaultdict(dict)
    for _ in range(r):
        order = sorted(alive, key=lambda p: (-pts[p], rng.random()))
        if len(order) % 2: b = order.pop(); pts[b] += 3; w[b] += 1
        for a, b in zip(order[::2], order[1::2]):
            if rng.random() < draws: pts[a] += 1; pts[b] += 1; l[a] += 1; l[b] += 1
            else:
                x, y = (a, b) if rng.random() < .5 else (b, a)
                pts[x] += 3; w[x] += 1; l[y] += 1
        for p in list(alive):
            s = asks(r, cut, n, w[p], l[p])
            if s: said[p][s] = said[p].get(s, 0) + 1
            if l[p] >= 3 and rng.random() < drops: alive.discard(p)
    top = set(sorted(range(n), key=lambda p: (-pts[p], rng.random()))[:cut])
    return said, top

ROWS = [(9,16,4,4),(17,32,5,4),(33,64,6,8),(65,128,7,8),(129,256,8,8),(257,512,9,8),(129,256,11,8)]
if __name__ == '__main__':
    rows = eval(sys.argv[1]) if len(sys.argv) > 1 else ROWS
    for draws, drops in ((0, 0), (.04, .4)):
        print(f'draws {draws:.0%}, players at three losses who leave {drops:.0%}')
        for lo, hi, r, cut in rows:
            rng, yes, all_ = random.Random(lo), defaultdict(int), defaultdict(int)
            worst = {}
            sizes = sorted({lo, (lo + hi) // 2, hi, lo + (hi - lo) // 4, lo + 3 * (hi - lo) // 4})
            for n in sizes:
                y, a = defaultdict(int), defaultdict(int)
                for _ in range(max(60, 24000 // n)):
                    said, top = event(rng, n, r, cut, draws, drops)
                    for p, s in said.items():
                        for k in s: a[k] += 1; y[k] += p in top
                for k in a:
                    rate = y[k] / a[k]
                    bad = rate if k == 'short of it' else 1 - rate
                    if k in ('makes it already', 'short of it') and bad > worst.get(k, (0, 0))[0]: worst[k] = (bad, n)
            print(f'  {lo}-{hi} players, {r} rounds, Top {cut}: ' + '; '.join(f'"{k}" wrong {b:.1%} at worst ({n} players)' for k, (b, n) in sorted(worst.items())))
