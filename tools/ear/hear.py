"""Keys pressed in the window of tools/ear/ear-linux.sh, and what Orca says of each.

    tools/ear/hear.py <out> [Tab|ctrl+k|"=words typed"|".seconds to wait"] ...
"""
import os
import pathlib
import subprocess
import sys
import time


class Ear:
    def __init__(self, out):
        self.out = pathlib.Path(out)
        for line in (self.out / "env").read_text().splitlines():
            name, value = line.split("=", 1)
            os.environ[name] = value
        self.says = pathlib.Path(os.environ["EAR_SAYS"])
        self.at = self.says.stat().st_size

    def new(self, quiet=0.9, most=8.0):
        """What is said from here until it has been quiet a moment."""
        began, last, got = time.time(), time.time(), []
        while time.time() - last < quiet and time.time() - began < most:
            time.sleep(0.05)
            with open(self.says, "rb") as f:
                f.seek(self.at)
                come = f.read()
            whole = come[: come.rfind(b"\n") + 1]
            if whole:
                self.at += len(whole)
                got += [line.split("\t", 2)[1:] for line in whole.decode().splitlines()]
                last = time.time()
        return [(kind, words) for kind, words in got if kind not in ("--", "began")]

    def does(self, step):
        if step.startswith("="):
            subprocess.run(["xdotool", "type", "--delay", "120", step[1:]], check=True)
        elif step.startswith("."):
            time.sleep(float(step[1:]))
        else:
            subprocess.run(["xdotool", "key", step], check=True)
        return self.new()


if __name__ == "__main__":
    ear = Ear(sys.argv[1])
    for step in sys.argv[2:]:
        said = ear.does(step)
        print(step, "->", " | ".join(w if k == "says" else f"({k}: {w})" for k, w in said) or "(nothing)", flush=True)
