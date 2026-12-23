"""The critic's answers for entry 22: a hand of H cards, then the cards that follow it in the Deck, exactly.

An independent method on purpose: whole deals counted as fractions, kind by kind, and nothing taken from the app.
A question is a function of (hand, windows): how many of each kind are in the hand and in each stretch after it.
Run it: python3 tools/improve/look_oracle.py
"""
from fractions import Fraction
from math import comb
import random


def deals(kinds, size, stretches):
    """Every way `stretches` (their lengths, in order) can be dealt from a deck of `kinds`, with its chance."""
    counts = list(kinds.items()) + [("rest", size - sum(kinds.values()))]
    ways_all = 1
    left = size
    for n in stretches:
        ways_all *= comb(left, n)
        left -= n

    def spread(k, room):
        """Each way k or fewer cards of one kind go into the stretches."""
        if not room:
            yield (), 0
            return
        for n in range(min(k, room[0]) + 1):
            for tail, used in spread(k - n, room[1:]):
                yield (n, *tail), used + n

    def go(i, room, ways, got):
        if i == len(counts):
            if not any(room):
                yield got, Fraction(ways, ways_all)
            return
        name, k = counts[i]
        for put, _ in spread(k, room):
            w, l = ways, k
            for n in put:
                w *= comb(l, n)
                l -= n
            yield from go(i + 1, tuple(r - n for r, n in zip(room, put)), w, {**got, name: put})

    yield from go(0, tuple(stretches), 1, {})


def chance(kinds, size, stretches, met):
    total = hit = Fraction(0)
    for got, p in deals(kinds, size, stretches):
        total += p
        if met(got):
            hit += p
    assert total == 1, total
    return hit


def simulated(kinds, size, stretches, met, trials=200_000, seed=7):
    deck = [k for k, n in kinds.items() for _ in range(n)]
    deck += ["rest"] * (size - len(deck))
    rng, hits = random.Random(seed), 0
    for _ in range(trials):
        top, at, parts = rng.sample(deck, sum(stretches)), 0, []
        for n in stretches:
            parts.append(top[at:at + n])
            at += n
        hits += met({k: tuple(p.count(k) for p in parts) for k in kinds})
    return hits / trials


# Trap: what is wanted. Dig: a card in the hand that looks at the next three. Pull: one that draws one card.
K = {"trap": 9, "dig": 3, "pull": 3}
CASES = [
    ("trap in hand", K, 40, (5,), lambda g: g["trap"][0] >= 1),
    ("trap in hand or the next one", K, 40, (5, 1), lambda g: sum(g["trap"]) >= 1),
    ("dig in hand, trap in the next 3", K, 40, (5, 3), lambda g: g["dig"][0] >= 1 and g["trap"][1] >= 1),
    ("trap in hand, or dig and trap in the next 3", K, 40, (5, 3),
     lambda g: g["trap"][0] >= 1 or (g["dig"][0] >= 1 and g["trap"][1] >= 1)),
    ("the same going second", K, 40, (6, 3),
     lambda g: g["trap"][0] >= 1 or (g["dig"][0] >= 1 and g["trap"][1] >= 1)),
    ("pull draws 1, then dig looks at the 3 after it", K, 40, (5, 1, 3),
     lambda g: g["pull"][0] >= 1 and g["dig"][0] + g["dig"][1] >= 1 and g["trap"][2] >= 1),
    ("exactly 1 trap in the next 3, none in hand", K, 40, (5, 3), lambda g: g["trap"] == (0, 1)),
    ("a deck of 6: the next 3 run past its end by 2", {"trap": 1, "dig": 1}, 6, (5, 1),
     lambda g: g["dig"][0] >= 1 and g["trap"][1] >= 1),
]

if __name__ == "__main__":
    for words, kinds, size, stretches, met in CASES:
        p, s = chance(kinds, size, stretches, met), simulated(kinds, size, stretches, met)
        assert abs(float(p) - s) < 0.006, (words, float(p), s)
        print(f"{words:52} {float(p):.10f}  simulated {s:.4f}")
    # What a hand multiplication gives for the fourth, taking the hand and the look as strangers to each other.
    a = chance(K, 40, (5,), lambda g: g["trap"][0] >= 1)
    d = chance(K, 40, (5,), lambda g: g["dig"][0] >= 1)
    look = chance(K, 40, (3,), lambda g: g["trap"][0] >= 1)
    print(f"{'the fourth, multiplied by hand':52} {float(a + (1 - a) * d * look):.10f}")
