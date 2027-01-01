import re, sqlite3, json, importlib.util, os, pathlib, sys, time, traceback, io, contextlib
spec = importlib.util.spec_from_file_location("ww", os.environ["WW"]); ww = importlib.util.module_from_spec(spec); spec.loader.exec_module(ww)
ww.PROGRAM = pathlib.Path(os.environ["NEUE"])
ww.reader_on()
out = pathlib.Path(os.environ["OUT"]); w = ww.Walk(out)
os.environ["XDG_DATA_HOME"] = str(pathlib.Path(os.environ["HOME"]) / "share"); w.data = pathlib.Path(os.environ["XDG_DATA_HOME"]) / "neue-master-tool"
def said(part=None):
    for t in w.things():
        if t.name and t.box[2] > 0 and (part is None or part.lower() in t.name.lower()): print(f"{t.role:12} {t.box} {t.name[:400]}")
g = dict(globals()); d = pathlib.Path(os.environ["WK"])
(d / "ready").touch()
while True:
    c = d / "cmd.py"
    if c.exists():
        time.sleep(0.1); text = c.read_text(); c.unlink(); b = io.StringIO()
        with contextlib.redirect_stdout(b):
            try: exec(text, g)
            except SystemExit: break
            except Exception: traceback.print_exc(file=b)
        (d / "ans.tmp").write_text(b.getvalue()); (d / "ans.tmp").rename(d / "ans.txt")
    time.sleep(0.1)
