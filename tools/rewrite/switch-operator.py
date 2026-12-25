"""Claude at your desk turned on or off in the app's library, for the switch's trial: an app says that it is alive
(`operator/alive.json`) only while it is on, as Kotlin's does. The app is closed as this runs.

    switch-operator.py <kai_master_tool.db> on|off|keep|loose

`keep` turns Keep Neue running on, and `loose` turns it off.
"""

import json
import os
import sqlite3
import sys

if os.environ.get("NEUE_THROWAWAY") != "1":
    sys.exit("NEUE_THROWAWAY=1 says this machine may be changed")
path = sys.argv[1]
switch, wanted = {"on": ("on", True), "off": ("on", False), "keep": ("keepRunning", True), "loose": ("keepRunning", False)}[sys.argv[2]]
if not os.path.isfile(path):
    sys.exit(f"no library at {path}: the app has not kept one")
library = sqlite3.connect(path)
row = library.execute("SELECT prefValue FROM preferenceEntity WHERE prefKey = 'neue.ui'").fetchone()
settings = json.loads(row[0]) if row else {}
settings.setdefault("operator", {})[switch] = wanted
with library:
    library.execute("INSERT OR REPLACE INTO preferenceEntity(prefKey, prefValue) VALUES ('neue.ui', ?)", (json.dumps(settings),))
library.close()
