#!/usr/bin/env python3
"""The two files that kai sends before day 1, read line by line: read-week.py <neue-check.txt> <neue-move.txt> [<Files> <FAILED>]

<Files> and <FAILED> are of box 10's table, of which kai sends a picture: what stands there in the row Files under Total, and under FAILED the
largest number of any row. Both files say "good" of a copy that is not whole, since neither knows the folder it was made of. So there is no
yes without them.

Each line is put to its row of the two tables in docs/release/week-for-us.md, good or not, and why. The last line is one of

    yes                     day 1 may begin, once kai's own count of decks is the one said above it
    no                      day 1 waits, and the rows say for what
    a person has to look    nothing says that it waits, but something is there that this reader cannot answer

and the program ends with 0, 1 or 2. A line that is not known is said, never passed over, and is then the last of the three at the best.

The sentences are the program's own, at b670a5dabc (1.90.3): neue-store's check.rs, files.rs, prefs.rs, trial.rs, adopt.rs and lib.rs.
read-week-test.py holds them to that source and to files that the program wrote. For another 1.90, run it first.

Of a line it does not know, it prints no more than the line says, and no path: what stands in place of one is <a path>.
"""
import re
import sys

GOOD, LOOK, WAIT = 0, 1, 2
WORD = {GOOD: "good", LOOK: "LOOK", WAIT: "WAITS"}
ENDS = {GOOD: "yes", LOOK: "a person has to look", WAIT: "no"}

AGAIN = "close Neue and do boxes 10, 13 and 14 again"
ROWS = {"neue.ui": "the settings", "neue.webs": "the webs", "neue.prep": "Prep", "card.pool": "the record of the card pool", "deckbuilder.ui": "the classic settings"}

# The kinds of file that are read as data (files.rs, KINDS).
KINDS = """ai/sessions/*.json ai/guides/*.book.json ai/guides/*.notes.json ai/guides/*.suggestions.json ai/reports/*.json ai/evidence/*.json
ai/playbooks/*.json ai/exams/*.sitting.json ai/exams/*.json ai/proposals/*.json ai/predictions.json ai/feedback.jsonl ai/traces/*.jsonl
ai/brain/*.checks.json ai/brain/*/items.json ai/brain/*/archive.json ai/brain/*/sleep/*.json ai/brain/*/hypotheses.json
ai/brain/*/admitted.json ai/brain/*/playbook-series.json ai/code/*/manifest.json ai/code/*/readings/*.json ai/code/*/*.json
ai/courses/*/course.json ai/courses/*/pages/*.page.json ai/replays/library.json ai/seminars/*/*.json ai/crews/*/log-*.jsonl
ai/crews/*/wrote.json ai/crewhistory/ended-*.jsonl ai/crews/clearing.json ai/crewhistory/*/*.json ai/schedules.json ai/run/confirmed.json
ai/run/routes-seen.json ai/swarm/*/campaign.json ai/swarm/*/log.jsonl ai/swarm/*/journal.jsonl ai/swarm/*/gates.jsonl
ai/swarm/*/drafts/*.json ai/remote/devices.json duel/current.json duel/replays/*.json duel/rulings.json duel/records/*.json
duel/coach/*.json duel/series/*.json duel/search/value-*.json effects/asked.json effects/goldfish/*.json effects/mapper/*/presets.json
effects/*.review.json effects/played.json effects/*.json shootout/*/*.priors.json shootout/*/*.ablation.json shootout/*/versus/*.json
shootout/*/*.json deckversions/*/*.json present/*/takes/*/take.json present/*/takes/*/presentation.json present/*.json
world/*/world.json world/*/desk.json world/*/log.jsonl world/*/apps/*/app.json companion/match.json site/site.json crashes/*.json""".split()

# The places of `neue.ui` that the app itself puts right as it reads them (`sanitised()`, neue-core's stored/sanitise.rs), and how.
# A value there that moved is explained by that rule, if it was outside it: the file names the place, never the value.
RULES = {
    "legalAsOf": "a day that is none becomes empty",
    "genesysCap": "10 to 1,000",
    "scale": "0.875 to 2",
    "poolWidth": "280 to 960",
    "inspectorWidth": "320 to 640",
    "poolColumns": "0, or 2 to 12",
    "foil": "never empty",
    "foilNames": "never empty",
    "contrast": "one of its words",
    "look": "its spaces taken off, and never empty",
    "groupPalette": "never empty",
    "shotStyle": "one of its words",
    "sidingView": "one of its words",
    "deckZoom": "0.4 to 1",
    "groupGap": "0.4 to 3",
    "groupArrangement": "one of its words",
    "sidingArrangement": "one of its words",
    "covers": "the last three of a deck's covers, each once",
    "arts": "no card with itself as its picture",
    "orientation": "one of its words",
    "phoneDockStop": "one of its words",
    "phoneCardSize": "one of its words",
    "textScale": "the nearest of the sizes there are",
    "window": "a window too small to be one is forgotten",
    "ai.name": "24 letters at the most, and never empty",
    "ai.panelWidth": "320 to 720",
    "ai.effort": "one of its words",
    "ai.active": "a connection that is there",
    "ai.connections": "each connection once",
    "ai.showReasoning": "one of its words",
    "ai.tuneIntensity": "one of its words",
    "ai.voiceModel": "one of its words",
    "ai.speakReplies": "one of its words",
    "ai.speechRate": "0.5 to 2",
    "ai.persona": "one of its words",
    "ai.uses": "not below 0",
    "ai.takeover": "one of its words",
    "ai.chessyGifts": "no gift without a name or a count",
    "ai.tiers.write": "one of its words",
    "ai.tiers.outward": "one of its words",
    "ai.tiers.destructive": "one of its words",
    "ai.routes.preset": "one of its words",
    "ai.routes.roles": "the roles there are, each with words there are",
    "ai.sleep.minutes": "1 to 240",
    "ai.sleep.dollars": "0, or 0.01 to 1,000",
    "ai.sleep.connection": "80 letters at the most",
    "ai.sleep.effort": "one of its words",
    "ai.sleep.merges": "on where both are off",
    "operator.port": "1,024 to 65,535",
    "operator.hostname": "a host's name, or empty",
}

# Keys of files that moved in a made-up home on Windows (run 53087403076) for no other reason than that they held their default, which
# the writer leaves out. In a file that Neue wrote itself a default is not there to begin with, so one of these is odd, but no loss.
DEFAULTS = {
    "ai/crews/*/wrote.json": "state", "ai/exams/*.json": "version", "ai/exams/*.sitting.json": "version",
    "ai/guides/*.book.json": "chapters.sections.blocks.frames chapters.sections.blocks.k", "ai/playbooks/*.json": "next",
    "ai/proposals/*.json": "proposals.version",
    "ai/swarm/*/campaign.json": "bar profile.asks profile.budget.dollars profile.budget.kind profile.budget.minutes profile.budget.planPercent "
                                "profile.resume profile.tiers.destructive profile.tiers.outward profile.tiers.write profile.writeEffects state",
    "ai/traces/*.jsonl": "version", "deckversions/*/*.json": "version", "duel/records/*.json": "ai.seat version",
    "effects/*.json": "effects.targets.n effects.trigger.optional effects.trigger.self summon.normal vocab",
    "effects/*.review.json": "version", "effects/asked.json": "version", "effects/goldfish/*.json": "results.deal results.version version",
    "effects/mapper/*/presets.json": "version", "effects/played.json": "marks.uses version", "present/*.json": "version webcam.mirror",
    "present/*/takes/*/take.json": "finished mirror version", "shootout/*/*.json": "version", "shootout/*/versus/*.json": "version",
    "site/site.json": "branch", "world/*/apps/*/app.json": "api kind size.h size.w slug version",
    "world/*/desk.json": "front tabs.next tabs.selected", "world/*/log.jsonl": "run.ok",
}


def text_of(path):
    """The file's words, whatever PowerShell wrote them in, and what was odd about it."""
    with open(path, "rb") as file:
        raw = file.read()
    odd = []
    if raw.startswith((b"\xff\xfe", b"\xfe\xff")):
        if len(raw) % 2:
            raw, _ = raw[:-1], odd.append("it ends in the middle of a letter")
        text = raw.decode("utf-16", "replace")
    elif raw[:2000].count(0) > len(raw[:2000]) // 4:
        text = raw[: len(raw) // 2 * 2].decode("utf-16-le" if raw[1:2] == b"\0" else "utf-16-be", "replace")
    else:
        try:
            text = raw.decode("utf-8-sig")
        except UnicodeDecodeError:
            text = raw.decode("cp1252", "replace")
    return text.replace("\r\n", "\n").replace("\r", "\n"), odd


def no_path(words):
    """`words` with no path in them: one on a PC or a Mac holds the person's name. What follows a path is kept where it can be told from it."""
    ends = r"(?= (?:is the Kotlin app's|lies beside the database|cannot be|could not be|would leave|is a link)|\. If it is on a drive|\"|$)"
    words = re.sub(r"(?:\\\\\?\\)?\b[A-Za-z]:[\\/].*?" + ends, "<a path>", words)
    words = re.sub(r"\\\\[^\\\s]+\\.*?" + ends, "<a path>", words)
    return re.sub(r"(?<![\w*.])/(?:home|Users|root|tmp|var|private|mnt|media)/.*?" + ends, "<a path>", words)


class Reading:
    def __init__(self, name):
        self.name, self.found, self.facts = name, [], {}

    def say(self, at, level, row, why="", words=""):
        self.found.append((at, level, row, why, no_path(words)[:300]))

    def worst(self):
        return max((level for _, level, *_ in self.found), default=LOOK)

    def told(self):
        """Every line in order, those of one row together."""
        groups = []
        for at, level, row, why, words in self.found:
            if groups and groups[-1][0] == (level, row, why) and at and groups[-1][1][-1][0] == at - 1:
                groups[-1][1].append((at, words))
            else:
                groups.append(((level, row, why), [(at, words)]))
        for (level, row, why), of in groups:
            first, last = of[0][0], of[-1][0]
            where = "the file" if not first else f"line {first}" if first == last else f"lines {first} to {last}"
            print(f"  {where:<15} {WORD[level]:<5} {row}" + (f": {why}" if why else ""))
            for _, words in of:
                if words:
                    print(f"{'':<23} | {words}")


def moved_place(say, at, row, key):
    """One place that reading moves."""
    if row in KINDS:
        if key in DEFAULTS.get(row, "").split():
            return say(at, LOOK, "moved", "most likely a default that stood in the file, which the writer leaves out. No loss if it is that", f"{row}: {key}")
        return say(at, LOOK, "moved", "no reason known here. Day 1 waits until one is found in neue-core's reader of this kind", f"{row}: {key}")
    if row == "neue.ui":
        rule = next((rule for place, rule in RULES.items() if key == place or key.startswith(place + ".")), None)
        if rule:
            return say(at, LOOK, "moved", f"the app has a rule for this place ({rule}), and the old Neue the same", f"{row}: {key}")
    if row in ROWS:
        return say(at, WAIT, "moved", "the app has no rule for this place: its reader drops or misreads it", f"{row}: {key}")
    say(at, LOOK, "a line that is not known", "", f"{row}: {key}")


# What the second check leaves out of its copy (adopt.rs, LEFT): whole folders, kinds of file, and folders of which it is a part.
LEFT = {"card-art", "card-art-hd", "fxcache", "logs", "updates", "voice", "seminar-audio"}
LEFT_KINDS = {"ai/remote/devices.json", "ai/run/confirmed.json", "ai/run/routes-seen.json", "present/*/takes/*/take.json", "present/*/takes/*/presentation.json"}
LEFT_IN_PART = {"ai", "lounge", "operator", "present", "recovered", "beside the database"}


def tally(r, where, files):
    """`files` more that the first check counted: all of them, those the second leaves out, and those that it may."""
    f = r.facts
    f["counted"] = f.get("counted", 0) + files
    f["left"] = f.get("left", 0) + (files if where in LEFT or where in LEFT_KINDS else 0)
    f["perhaps"] = f.get("perhaps", 0) + (files if where in LEFT_IN_PART else 0)
    f["ai"] = f.get("ai", 0) + (files if where == "ai" or where.startswith("ai/") else 0)


def whole_copy(check, move, table):
    """Whether the two are of one copy, and it of the whole folder: what is said of it, and how good that is.

    The table is held against the first file. The second leaves some files out, and says not how many: one of another copy is found only where
    far more or fewer are missing. Box 10 takes both files away as it makes a copy, so there is none of another beside this.
    """
    said = []
    counted = check.get("counted", 0)
    if not check.get("ai"):
        said.append((LOOK, "The copy has no file of Ai's folder. Every Neue that was used has some: was box 10 broken off?"))
    if move["files"] == 0:
        said.append((LOOK, "The second kept no file but the library: was box 10 broken off?"))
    if not counted - check.get("left", 0) - check.get("perhaps", 0) <= move["files"] <= counted:
        said.append((LOOK, f"The first counted {counted} files and the second kept {move['files']}: that cannot be one copy. Boxes 10, 13 and 14 again."))
    due = counted + 1 + check.get("backups", 0)
    told = f"{counted} files, the library and {check.get('backups', 0)} backups are {due}"
    if table is None:
        said.append((LOOK, f"Hold this against box 10's picture: {told}. Its row Files, under Total, says so many, or one more, and under FAILED each is 0.\n"
                           "Then the same again with those two numbers after the files. Neither file says how many bytes there are."))
        return said
    files, failed = table
    if failed:
        said.append((WAIT, f"{failed} under FAILED: the copy is not whole. Neue closed, and boxes 10, 13 and 14 again."))
    if due <= files <= due + 1:
        said.append((GOOD, f"The copy is whole: {told}, and the table says {files}."))
    elif files > due + 1:
        said.append((LOOK, f"The table says {files}, and {told}. Either the copy is not whole, or so many more lie in Neue's folder `backups` that are no .nmtbackup."))
    else:
        said.append((LOOK, f"The table says {files}, and {told}: the table is not of this copy."))
    return said


def lost(r, at, words):
    """One line under `lost`."""
    say = r.say
    if m := re.fullmatch(r"(\S+): (\d+) of (\d+) do not read", words):
        if m[1] in KINDS:
            tally(r, m[1], int(m[2]))
            return say(at, WAIT, "lost, files that do not read", "until we know whether the old Neue reads them", words)
    elif re.fullmatch(r"decks: \d+ read, \d+ back|deck \d+ of \d+: (not back|its (name|cards|notes|payload|created|updated) differs)", words):
        return say(at, WAIT, "lost, a deck", "mended first, and a new 1.90", words)
    elif re.fullmatch(r"cards: (\d+ read, \d+ back, \d+ not as they were|the time the pool was saved differs)", words):
        return say(at, WAIT, "lost, the card pool", "mended first, and a new 1.90", words)
    elif (m := re.fullmatch(r"settings (\S+): (not back|its text differs|(as the app reads it, )?\d+ not as they were: .+)", words)) and m[1]:
        return say(at, WAIT, "lost, settings", "mended first, and a new 1.90", words)
    elif re.fullmatch(r"backup .*: (does not read \(.*\)|did not restore \(.*\)|\d+ decks said, \d+ back|.+ left: .+)", words):
        r.facts["backups"] = r.facts.get("backups", 0) + bool(re.search(r": (does not read|did not restore) \(", words))
        return say(at, LOOK, "lost, in an old backup", "no fault of the move. If it is the newest one, kai makes a new Export first", words)
    say(at, LOOK, "a line that is not known", "under lost", words)


def not_run(say, at, why):
    if "lies beside the database" in why:
        return say(at, WAIT, "the check did not run", f"Neue was open, or ended in a write: open it once, {AGAIN}", why)
    if "written by a newer app" in why:
        return say(at, WAIT, "the check did not run", "the library is a newer Neue's. Which one did kai give, and which was installed?", why)
    if "too little free space" in why or re.search(r"DiskFull|StorageFull|os error (28|112)\b", why):
        return say(at, WAIT, "the check did not run", "no room. Make room, and boxes 13 and 14 again", why)
    say(at, WAIT, "the check did not run", f"the copy has no library, or it does not open: {AGAIN}", why)


def read_check(lines, whole, r):
    say, block, listed, due = r.say, None, 0, 0
    ended = counted = stored = False
    for at, line in lines:
        if line.startswith("  ") and block:
            listed += 1
            if block == "lost":
                lost(r, at, line[2:])
            elif m := re.fullmatch(r"(\S+): (.+?)(?: \(in \d+\))?", line[2:]):
                moved_place(say, at, m[1], m[2])
            else:
                say(at, LOOK, "a line that is not known", "under what moved", line)
            continue
        if not line.startswith("copy-check: "):
            say(at, LOOK, "a line that is not known", "", line)
            continue
        words = line.removeprefix("copy-check: ")
        if ended and not words.startswith("the files counted above"):
            say(at, LOOK, "a line that is not known", "after the last one there ought to be", line)
        elif m := re.fullmatch(r"database: version (\d+), (\d+) decks, (\d+) cards, settings rows (.*)", words):
            r.facts.update(decks=int(m[2]), cards=int(m[3]))
            rows = [row for row in m[4].split(", ") if row]
            if m[1] != "4":
                say(at, LOOK, "the library", "not of the version that the old Neue has, which is 4", words)
            elif m[2] == "0" or "neue.ui" not in rows:
                say(at, LOOK, "the library", "with no deck, or no settings: is it the folder that kai uses?", words)
            else:
                say(at, GOOD, "the library", f"{m[2]} decks, {m[3]} cards")
            for row in rows:
                if row not in ROWS:
                    say(at, LOOK, "the library", "a settings row that this reader does not know", row)
        elif m := re.fullmatch(r"settings (\S+): kept as it is: (.+)", words):
            what = ROWS.get(m[1])
            if m[1] == "deckbuilder.ui" and m[2] == "the preview writes only the format and the effect search into it":
                say(at, GOOD, "settings kept as they are", "the classic ones, always so")
            elif what and m[1] not in ("deckbuilder.ui", "card.pool") and m[2] == "it does not read":
                say(at, WAIT, "settings kept as they are (not on the page)", f"the new Neue cannot read {what}, and would open without", words)
            elif what and m[1] not in ("deckbuilder.ui", "card.pool") and m[2] == "it holds keys this build does not know":
                say(at, WAIT, "settings kept as they are (not on the page)", f"the new Neue would never save {what}: a change lasts only while it is open", words)
            elif m[1] == "card.pool" and m[2] == "it does not read":
                say(at, LOOK, "settings kept as they are (not on the page)", "only when the pool was last fetched: it is fetched once more", words)
            elif m[2] == "this build does not know it":
                say(at, LOOK, "settings kept as they are (not on the page)", "a row of no Neue we know, carried over as it is", words)
            else:
                say(at, LOOK, "a line that is not known", "", words)
        elif m := re.fullmatch(r"settings (\S+): as the app reads it, \d+ defaults added(?:, (\d+) moved: (.+))?", words):
            places = m[3].split(", ") if m[3] else []
            if m[1] not in ROWS:
                say(at, LOOK, "a line that is not known", "", words)
            elif len(places) != int(m[2] or 0):
                say(at, LOOK, "settings as they are read", f"{m[2]} places moved and {len(places)} are named: the line is cut off", "")
            elif not places:
                say(at, GOOD, "settings as they are read", "defaults that an older Neue did not write")
            for place in places:
                moved_place(say, at, m[1], place)
        elif re.fullmatch(r"settings \S+: not saved \(.*\)", words):
            say(at, WAIT, "settings not saved (not on the page)", "mended first, and a new 1.90", words)
        elif words == "a deck's payload holds a number that is not finite":
            say(at, WAIT, "a deck not written (not on the page)", "mended first, and a new 1.90", words)
        elif m := re.fullmatch(r"written into a store of the preview's own and read back: (\d+) lost", words):
            stored = True
            r.facts["back"] = int(m[1])
            say(at, WAIT if int(m[1]) else GOOD, "written and read back", f"{m[1]} lost" + (", named further down" if int(m[1]) else ""))
        elif re.fullmatch(r"backup .*: by .* \(.*\), \d+ decks and \d+ files back, settings .*", words):
            r.facts["backups"] = r.facts.get("backups", 0) + 1
            say(at, GOOD, "a backup, restored")
        elif (m := re.fullmatch(r"(\S+): (\d+) read as data", words)) and m[1] in KINDS:
            tally(r, m[1], int(m[2]))
            say(at, GOOD, "files read as data")
        elif m := re.fullmatch(r"not read as data yet: (.+): (?:(\d+) files|not listed)", words):
            counted = True
            tally(r, m[1], int(m[2] or 0))
            if m[1] in ("secrets", "cli-run", "browser"):
                say(at, GOOD, "files only counted", f"but {m[1]} ought not to be in the copy, by box 10: it was not opened. Box 16 takes it away")
            else:
                say(at, GOOD, "files only counted", "neue-move.txt compares them byte by byte")
        elif words == "nothing lost of the database, the backups and the files read as data":
            ended = True
            say(at, GOOD, "nothing lost")
        elif ended and words == "the files counted above are carried as they are and not read as data, so this run says nothing of them":
            counted = False
            say(at, GOOD, "files only counted", "neue-move.txt compares them byte by byte")
        elif (m := re.match(r"nothing lost, but reading moved (\d+) stored values; the run passes only once each is traced", words)) and words.endswith("(docs/rust/R2.md):"):
            block, due, counted = "moved", int(m[1]), False
            say(at, LOOK, "nothing lost, but values moved", f"{due}, each below")
        elif words == "lost":
            block, counted = "lost", False
            say(at, LOOK, "lost", "each below. The values that moved in files are not in this file then: the program names them only where nothing is lost")
        elif m := re.fullmatch(r"the check did not run: (.+)", words):
            block = "no"
            not_run(say, at, m[1])
        elif re.fullmatch(r".* is the Kotlin app's own data folder, or inside or round it: copy it somewhere else and check the copy", words):
            block = "no"
            say(at, WAIT, "Neue's own folder", f"it has read nothing: {AGAIN}, as they stand on the page")
        else:
            say(at, LOOK, "a line that is not known", "", words)
    if block == "no":
        return
    cut = None
    if not ended and not block:
        cut = "no word at the end, neither that nothing is lost nor what is"
    elif block == "moved" and listed != due:
        cut = f"{due} places moved and {listed} are named"
    elif block == "lost" and not listed:
        cut = "nothing is named under lost"
    elif ended and counted:
        cut = "the last line is missing"
    elif not whole and block:
        cut = "the last line has no end"
    if cut:
        say(0, LOOK, "the file is cut off", cut + ". Ask kai for it again")
    if "decks" not in r.facts or not stored:
        say(0, LOOK, "the file is not whole", "the line of the library, or that it was written and read back, is not in it")
    elif r.facts["back"] and block != "lost":
        say(0, LOOK, "the file is not whole", "something is lost, and no line says what")


# What stops the second check, by the words that are always in it, and what we do (trial.rs, adopt.rs). The page's row; why.
STOPS = [
    (r"\d+ of \d+ files did not come back as they were|the database did not come back as it was kept", "did not come back",
     "first ask whether a backup program or a cloud was at neue-copy: boxes 10, 13 and 14 again. The same twice is a fault in adopt.rs"),
    (r"Neue needs \d+ MB of free space .*", "no room", "it makes a second copy beside the first. Make room, and box 14 again"),
    (r".*\(?os error (?:28|112)\)?.*|.*(?:No space left on device|not enough space on the disk).*|.*database or disk is full.*", "no room",
     "it makes a second copy beside the first. Make room, and box 14 again"),
    (r".* is the Kotlin app's own data folder, or inside or round it: copy it somewhere else and check the copy", "Neue's own folder",
     "it has read nothing: boxes 10, 13 and 14 again, as they stand on the page"),
    (r"there is no data here to take over", "any other: no library", "the copy has none: boxes 10, 13 and 14 again"),
    (r"Your decks could not be read, so nothing was changed\..*", "any other: the library does not read", "Neue closed, boxes 10, 13 and 14 again"),
    (r"Your decks were saved by a newer version of Neue\..*", "any other: a newer library", "which Neue did kai give, and which is installed?"),
    (r"Neue is already open\..*", "any other: in use", "something holds the copy: Neue closed, boxes 10, 13 and 14 again"),
    (r"In your data folder, .* is a link to another place, .*", "any other: a link", "what it leads to would not come along. Day 1 waits until we know what it is"),
    (r"\d+ files to keep, \d+ kept", "any other: the count", "the copy was not still: boxes 10, 13 and 14 again. Twice the same is ours"),
    (r"Your data could not be opened, so nothing was changed: .*", "any other: a file", "Neue closed, boxes 10, with FAILED 0, 13 and 14 again. Twice the same is ours"),
    (r"Your data is only partly put back: .*", "any other: the way back stopped", "Neue closed, boxes 10, 13 and 14 again. Twice the same is ours"),
]


def read_move(lines, _whole, r):
    say, good = r.say, []
    for at, line in lines:
        if not line.startswith("move-check: "):
            say(at, LOOK, "a line that is not known", "", line)
            continue
        words = line.removeprefix("move-check: ")
        if m := re.fullmatch(r"kept: the database with (\d+) decks, and (\d+) files", words):
            r.facts.update(decks=int(m[1]), files=int(m[2]))
            say(at, GOOD, "kept", f"{m[1]} decks, {m[2]} files")
            good.append("kept")
        elif words == "a write the app had not finished was settled on the copy":
            say(at, GOOD, "a write settled on the copy")
        elif m := re.fullmatch(r"after every deck was deleted and every file spoilt, (\d+) files were put back", words):
            due = r.facts.get("files", -2) + 1
            if int(m[1]) == due:
                say(at, GOOD, "put back", f"{m[1]}, the library among them")
            else:
                say(at, LOOK, "put back", f"{m[1]}, and with the library it ought to be {max(due, 0)}")
            good.append("put back")
        elif words == "each of them is as it was; the folder you gave was only read":
            say(at, GOOD, "each of them is as it was")
            good.append("whole")
        else:
            row = next(((row, why) for pattern, row, why in STOPS if re.fullmatch(pattern, words)), None)
            if row:
                say(at, WAIT, *row, words)
            else:
                say(at, WAIT, "any other", "words that this reader does not know. Boxes 10, with FAILED 0, 13 and 14 again. Twice the same is ours", words)
            good.append("stopped")
    if "stopped" not in good and good != ["kept", "put back", "whole"]:
        say(0, LOOK, "the file is cut off", "it ought to have three lines in their order, the last that each of them is as it was. Ask kai for it again")


def kind_of(text):
    """Which of the two it is, by its first line that says so."""
    found = re.search(r"^(copy|move)-check: ", text, re.M)
    return found and found[1]


def main(paths):
    table = None
    if len(paths) == 4 and all(word.isascii() and word.isdigit() for word in paths[2:]):
        *paths, files, failed = paths
        table = (int(files), int(failed))
    if len(paths) != 2:
        sys.exit(__doc__)
    read, loose = {}, []
    for path, asked in zip(paths, ("copy", "move")):
        try:
            text, odd = text_of(path)
        except OSError as why:
            sys.exit(f"{asked}: it cannot be opened ({why.strerror})")
        kind = kind_of(text)
        if kind and kind not in read:
            read[kind] = (text, odd, kind != asked)
        else:
            loose.append((asked, text, kind))
    worst = GOOD
    if any(turned for _, _, turned in read.values()):
        print("The two were given the other way round, and are read as what they are.\n")
    results = {}
    for kind, name, by in (("copy", "neue-check.txt", read_check), ("move", "neue-move.txt", read_move)):
        r = results[kind] = Reading(name)
        if kind not in read:
            r.say(0, LOOK, "it is not here", "nothing given has a line of it. An empty one: $neue was empty, boxes 12 to 14 again")
        else:
            text, odd, _ = read[kind]
            lines = [(at, line.rstrip()) for at, line in enumerate(text.split("\n"), 1) if line.strip()]
            by(lines, text.endswith("\n"), r)
            for one in odd:
                r.say(0, LOOK, "the file is cut off", one + ". Ask kai for it again")
        print(name)
        r.told()
        print()
        worst = max(worst, r.worst())
    for asked, text, kind in loose:
        if text.strip():
            print("Given twice: a second file of the same check was not read." if kind else "Given, and neither of the two: it was not read.")
            worst = max(worst, LOOK)
    check, move = results["copy"].facts, results["move"].facts
    if "decks" in check and "decks" in move:
        if check["decks"] != move["decks"]:
            print(f"The first found {check['decks']} decks and the second {move['decks']}: they are not of one copy. Boxes 10, 13 and 14 again.")
            worst = WAIT
        else:
            for level, words in whole_copy(check, move, table):
                print(words)
                worst = max(worst, level)
            print(f"Ask kai: are there {check['decks']} decks in the old Neue? ({check['cards']} cards in the pool, {check.get('counted', 0)} files.)")
    print("Neither file says which 1.90 wrote it. The .msi in `Neue week` has to be 1.90.3, or both are made again.")
    print(f"\n{ENDS[worst]}")
    return worst


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
