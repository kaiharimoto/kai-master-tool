
"""Ai World's helper (written by the app; edits are overwritten). The same names as JavaScript's ygo.*."""
import json, math, os, random, sys

_HERE = os.path.dirname(os.path.abspath(__file__))
_DATA = None
SHOW_MARK = "@@ygo-show "


def _data():
    global _DATA
    if _DATA is None:
        with open(os.path.join(_HERE, "ygo_data.json"), encoding="utf-8") as f:
            _DATA = json.load(f)
    return _DATA


def decks():
    return _data().get("decks_list", [])


def deck(id=None):
    d = _data()
    return d.get("decks", {}).get(id or d.get("open") or "", None)


def card(name):
    for dk in _data().get("decks", {}).values():
        c = dk.get("cards", {}).get(name)
        if c:
            return c
    low = str(name).lower()
    for dk in _data().get("decks", {}).values():
        for n, c in dk.get("cards", {}).items():
            if n.lower() == low or str(c.get("id")) == low:
                return c
    return None


def comb(n, k):
    return math.comb(int(n), int(k)) if 0 <= k <= n else 0


def hypergeo(N, K, n, k):
    if k < 0 or k > n or k > K or n - k > N - K:
        return 0.0
    return comb(K, k) * comb(N - K, n - k) / comb(N, n)


def at_least(N, K, n, k):
    return min(1.0, sum(hypergeo(N, K, n, i) for i in range(max(k, 0), min(n, K) + 1)))


def at_most(N, K, n, k):
    return min(1.0, sum(hypergeo(N, K, n, i) for i in range(0, min(k, n) + 1)))


def hand_odds(groups, deck, hand=5, need=()):
    """Exact: the chance a hand meets every {group, min, max} at once (multivariate hypergeometric)."""
    names = list(groups)
    sizes = [int(groups[g]) for g in names]
    rest = deck - sum(sizes)
    lim = {g: (0, hand) for g in names}
    for r in need:
        lo, hi = lim.get(r["group"], (0, hand))
        lim[r["group"]] = (max(lo, r.get("min", 0)), min(hi, r.get("max", hand)))
    total = 0.0

    def walk(i, left, ways):
        nonlocal total
        if i == len(names):
            if 0 <= left <= rest:
                total += ways * comb(rest, left)
            return
        lo, hi = lim[names[i]]
        for k in range(lo, min(hi, sizes[i], left) + 1):
            walk(i + 1, left - k, ways * comb(sizes[i], k))

    walk(0, hand, 1)
    return total / comb(deck, hand)


def rng(seed):
    return random.Random(seed)


def deal(cards, seed, hand=5):
    lib = list(cards)
    random.Random(seed).shuffle(lib)
    return {"hand": lib[:hand], "library": lib[hand:]}


def wilson(k, n, z=1.96):
    if n <= 0:
        return (0.0, 1.0)
    p = k / n
    d = 1 + z * z / n
    c = (p + z * z / (2 * n)) / d
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / d
    return (max(0.0, c - h), min(1.0, c + h))


def rate(xs):
    xs = list(xs)
    k = sum(1 for x in xs if x)
    lo, hi = wilson(k, len(xs))
    return {"k": k, "n": len(xs), "p": k / len(xs) if xs else 0, "low": lo, "high": hi}


def show(kind, body, title=None, id=None, note=None):
    """Pins a board: chart, graph, flow, table, stat, markdown, cards, board, line, image."""
    print(SHOW_MARK + json.dumps({"kind": kind, "body": body, "title": title, "id": id, "note": note}), flush=True)
