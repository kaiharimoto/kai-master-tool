"""Tests for claude_split.py: a split by moves passes, and a lost, reordered, copied or reworded line fails."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(__file__))
from claude_split import split_check  # noqa: E402

OLD = ["# Rules", "", "- one rule.", "  its history, 1.0.1.", "- two rule.", "  more history, 1.0.2.", "", "## End"]


class SplitTest(unittest.TestCase):
    def test_a_move_passes_and_lists_what_was_added(self):
        kept = ["# Rules", "History is in HISTORY.md.", "", "- one rule.", "- two rule.", "", "## End"]
        moved = ["# History", "", "  its history, 1.0.1.", "", "  more history, 1.0.2."]
        r = split_check(OLD, [("CLAUDE.md", kept), ("HISTORY.md", moved)])
        self.assertEqual([], r["lost"])
        self.assertEqual([], r["misplaced"])
        self.assertEqual([], r["copies"])
        self.assertEqual({"CLAUDE.md": 4, "HISTORY.md": 2}, r["taken"])
        self.assertEqual(["History is in HISTORY.md.", "# History"], [t for _, _, t in r["added"]])

    def test_a_dropped_line_is_lost(self):
        kept = ["# Rules", "- one rule.", "- two rule.", "## End"]
        moved = ["  its history, 1.0.1."]
        r = split_check(OLD, [("CLAUDE.md", kept), ("HISTORY.md", moved)])
        self.assertEqual([(6, "  more history, 1.0.2.")], r["lost"])

    def test_a_reworded_line_is_lost_and_its_new_words_are_listed(self):
        kept = ["# Rules", "- one rule.", "- two rule.", "## End"]
        moved = ["  its history, 1.0.1.", "  more history (1.0.2)."]
        r = split_check(OLD, [("CLAUDE.md", kept), ("HISTORY.md", moved)])
        self.assertEqual([(6, "  more history, 1.0.2.")], r["lost"])
        self.assertIn("  more history (1.0.2).", [t for _, _, t in r["added"]])

    def test_lines_moved_out_of_order_are_caught(self):
        kept = ["# Rules", "- one rule.", "- two rule.", "## End"]
        moved = ["  more history, 1.0.2.", "  its history, 1.0.1."]
        r = split_check(OLD, [("CLAUDE.md", kept), ("HISTORY.md", moved)])
        self.assertEqual(1, len(r["misplaced"]))

    def test_a_line_kept_and_also_copied_is_caught(self):
        kept = ["# Rules", "- one rule.", "  its history, 1.0.1.", "- two rule.", "## End"]
        moved = ["  its history, 1.0.1.", "  more history, 1.0.2."]
        r = split_check(OLD, [("CLAUDE.md", kept), ("HISTORY.md", moved)])
        self.assertTrue(r["misplaced"] or r["copies"])


if __name__ == "__main__":
    unittest.main()
