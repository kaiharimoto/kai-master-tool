#!/usr/bin/env python3
"""week_ledger.py asked of made-up holdings: what it has to tell, and what is the apps' rule. `python3 -B tools/rewrite/week_ledger_test.py`."""
import json
import unittest

import fortnight as f
import week_ledger

ONE, TWO, GAMES, TALK, BOOK = "decks/a.json", "decks/b.json", "prefs/prep.json", "duel/rulings.json", f"ai/guides/{f.DECK}.book.json"


def doc(**what):
    return json.dumps(what).encode()


def deck(name, main, **more):
    return doc(name=name, main=main, **more)


class Holds(unittest.TestCase):
    def setUp(self):
        self.was = {ONE: deck("Moss", [1], extra=[7], extended={"groups": 1}), TWO: deck("Reed", [2]), GAMES: doc(games=[{"id": "g", "note": "won", "first": False}]),
                    TALK: doc(words="one"), BOOK: doc(chapters=[{"id": "c", "summary": "one", "body": "all of it"}])}
        self.ledger = week_ledger.Ledger(self.was)

    def writes(self, who, before, path, held, meant=None):
        after = {k: v for k, v in {**before, path: held}.items() if v is not None}
        self.ledger.wrote(who, before, after, meant)
        return after

    def told(self, holds, aside=()):
        return [(what, why) for what, why in self.ledger.judge(holds, aside)[0]]

    def test_what_goes_in_the_moment_of_an_edit_is_told(self):
        after = {k: v for k, v in {**self.was, ONE: deck("Moss", [1, 3], extra=[7], extended={"groups": 1})}.items() if k != TWO}
        others = self.ledger.wrote("PC", self.was, after, lambda path, changes: set(changes) if path == ONE else set())[1]
        self.assertEqual(others, [(TWO, "deck")])
        self.assertEqual(len(self.told(after)), 1)

    def test_an_edit_that_loses_to_a_deletion_is_told(self):
        for path, held in ((GAMES, doc(games=[{"id": "g", "note": "lost"}])), (TALK, doc(words="two"))):
            self.setUp()
            self.writes("PC", self.was, path, held)
            gone = self.writes("Tablet", self.was, path, doc(games=[]) if path == GAMES else None)
            self.assertEqual(len(self.told(gone)), 1, path)
            self.assertEqual(self.told({**self.was, path: held}), [], path)

    def test_a_version_that_its_own_device_went_on_without_is_told(self):
        self.writes("PC", self.was, ONE, deck("Moss", [1, 2], extra=[7], extended={"groups": 1}))
        theirs = self.writes("Tablet", self.was, ONE, deck("Moss", [1, 3], extra=[7], extended={"groups": 1}))
        self.ledger.synced(["PC", "Tablet"])
        last = self.writes("PC", theirs, ONE, deck("Moss", [1, 3, 4], extra=[7], extended={"groups": 1}))
        self.assertEqual(len(self.told(last)), 1)
        copy = {**last, "decks/c.json": deck("Moss (from PC)", [1, 2], extra=[7], extended={"groups": 1})}
        self.assertEqual(self.told(copy), [])

    def test_a_chapter_without_what_both_had_is_no_merge(self):
        chapter = {"id": "c", "summary": "one", "body": "all of it"}
        self.writes("PC", self.was, BOOK, doc(chapters=[{**chapter, "summary": "two"}]))
        self.writes("Tablet", self.was, BOOK, doc(chapters=[{**chapter, "title": "new"}]))
        self.assertEqual(self.told({**self.was, BOOK: doc(chapters=[{**chapter, "summary": "two", "title": "new"}])}), [])
        self.assertEqual(len(self.told({**self.was, BOOK: doc(chapters=[{"id": "c", "summary": "two", "title": "new"}])})), 1)

    def test_a_setting_written_after_the_other_was_seen_has_no_excuse(self):
        was = {"prefs/neue.json": doc(foil="a")}
        self.ledger = week_ledger.Ledger(was)
        seen = self.writes("PC", was, "prefs/neue.json", doc(foil="b"))
        self.ledger.synced(["PC", "Tablet"])
        self.writes("Tablet", seen, "prefs/neue.json", doc(foil="c"))
        self.assertEqual([why for _, why in self.told(seen)], [None])

    def test_what_stands_for_nothing_is_counted(self):
        told, rule, _ = self.ledger.judge({**self.was, GAMES: doc(games=[{"id": "g", "note": "won"}])})
        self.assertEqual(told, [])
        self.assertEqual([what for what in rule], ["written out or left out, as it stands for nothing: prefs/prep.json: first = false"])

    def test_extra_side_and_groups_are_of_the_deck(self):
        for lost in (deck("Moss", [1], extended={"groups": 1}), deck("Moss", [1], extra=[7])):
            self.assertEqual(len(self.told({**self.was, ONE: lost})), 1)


if __name__ == "__main__":
    unittest.main()
