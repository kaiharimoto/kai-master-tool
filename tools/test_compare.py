"""tools/compare.py: what it could not compare is said and fails, and what is in the folder before alone is said and does not.

    python3 -m unittest discover -s tools -p 'test_compare.py'
"""
import pathlib
import subprocess
import sys
import tempfile
import unittest

from PIL import Image

TOOL = pathlib.Path(__file__).resolve().parent / "compare.py"


class Compare(unittest.TestCase):
    def run_on(self, before, after, *more):
        """`before` and `after`: each shot's size and shade. The exit code, and what was printed."""
        with tempfile.TemporaryDirectory() as at:
            folders = []
            for folder, shots in (("before", before), ("after", after)):
                folders.append(pathlib.Path(at) / folder)
                folders[-1].mkdir()
                for name, (size, shade) in shots.items():
                    Image.new("RGB", size, (shade,) * 3).save(folders[-1] / f"{name}.png")
            ran = subprocess.run([sys.executable, str(TOOL), *map(str, folders), str(pathlib.Path(at) / "out"), *more], capture_output=True, text=True)
            self.assertEqual(ran.stderr, "")
            return ran.returncode, ran.stdout

    def test_the_same_shot_passes(self):
        code, said = self.run_on({"a": ((8, 8), 10)}, {"a": ((8, 8), 10)})
        self.assertEqual(code, 0)
        self.assertIn("identical", said)
        self.assertNotIn("not compared", said)

    def test_a_shot_that_moved_fails_only_where_it_is_asked_to(self):
        shots = {"a": ((8, 8), 10)}, {"a": ((8, 8), 12)}
        self.assertEqual(self.run_on(*shots)[0], 0)
        self.assertEqual(self.run_on(*shots, "--fail-over", "0.05")[0], 1)

    def test_a_shot_of_another_size_fails_and_is_named(self):
        code, said = self.run_on({"a": ((8, 8), 10), "b": ((8, 8), 10)}, {"a": ((9, 8), 10), "b": ((8, 8), 10)})
        self.assertEqual(code, 1)
        self.assertIn("not compared: a.png (another size)\n", said)

    def test_a_shot_with_none_before_it_fails_and_is_named(self):
        code, said = self.run_on({"a": ((8, 8), 10)}, {"a": ((8, 8), 10), "b": ((8, 8), 10)})
        self.assertEqual(code, 1)
        self.assertIn("not compared: b.png (new)\n", said)

    def test_one_page_held_to_a_whole_folder_passes_and_the_rest_are_named(self):
        code, said = self.run_on({"a": ((8, 8), 10), "b": ((8, 8), 10)}, {"a": ((8, 8), 10)}, "--fail-over", "0.05")
        self.assertEqual(code, 0)
        self.assertIn("only before: b.png\n", said)


if __name__ == "__main__":
    unittest.main()
