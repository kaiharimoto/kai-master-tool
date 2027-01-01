import importlib.util, os, pathlib, sys
spec = importlib.util.spec_from_file_location("ww", os.environ["WW"]); ww = importlib.util.module_from_spec(spec); spec.loader.exec_module(ww)
ww.ROOM = tuple(int(x) for x in os.environ.get("ROOM", "1920x1080").split("x"))
out = pathlib.Path(os.environ["OUT"])
os.environ["WK"] = os.environ["WK"]
ww.held(out, [sys.executable, os.environ["WK"] + "/serve.py"])
