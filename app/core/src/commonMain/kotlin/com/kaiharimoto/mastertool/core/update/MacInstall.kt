package com.kaiharimoto.mastertool.core.update

/**
 * Neue installing its own update on a Mac (Phase 4), instead of opening the
 * `.dmg` and asking for a drag.
 *
 * The app cannot replace its own bundle while it runs, so it writes this
 * script, starts it, and quits. The script waits for the process to be gone,
 * mounts the image, copies the new bundle beside the old one with `ditto`
 * (which keeps what a Mac bundle needs: symlinks, modes, extended attributes),
 * swaps the two — putting the old one back if the swap fails half-way — clears
 * the download quarantine flag, detaches the image and opens the app again.
 *
 * Which bundle is "the app" is read off the running launcher's path, and when
 * that is not inside a `.app` (a development run) there is nothing to replace:
 * [bundleOf] answers null and the caller falls back to opening the image.
 */
object MacInstall {

    /**
     * `/Applications/Neue Master Tool.app/Contents/MacOS/Neue Master Tool` →
     * `/Applications/Neue Master Tool.app`; anything not inside a bundle → null.
     */
    fun bundleOf(command: String): String? {
        val marker = ".app/Contents/"
        val at = command.indexOf(marker)
        if (at <= 0) return null
        return command.substring(0, at + ".app".length)
    }

    /** [value] as one `sh` word, whatever it contains. */
    fun quote(value: String): String = "'" + value.replace("'", "'\\''") + "'"

    /** The word a script writes in the quit file while it runs (`Unattended.HOLD`): Keep Neue running starts nothing then. */
    const val HOLD = "update"

    /**
     * The lines that hold Keep Neue running off while a script runs: [quit] written with [HOLD] unless the person's own quit
     * is there, and let go on every way out (an EXIT trap) — only the script's own word, never the person's quit.
     */
    fun holdSh(quit: String): String {
        val d = '$'
        return "QUIT=${quote(quit)}\n" +
            "$REHOLD\n" +
            "trap '[ \"${d}(head -n 1 \"${d}QUIT\" 2>/dev/null)\" = $HOLD ] && rm -f \"${d}QUIT\"' EXIT\n"
    }

    /** The hold written again (the new build deleted it as it started), unless the person's own quit is there. */
    const val REHOLD = "[ -e \"\$QUIT\" ] || printf '%s\\n' $HOLD >\"\$QUIT\""

    /**
     * The check after the swap (Phase K, K.2b, `K.md` §3½): the new build has [seconds] to write [alive] naming [version];
     * if it never does, it is ended and the bundle it replaced ([from]) is moved back and opened. Each outcome is a line of
     * [report] (`<data>/operator/update.log`).
     */
    data class Check(
        val alive: String, val version: String, val from: String, val report: String, val seconds: Int = 120,
        /** The server must say it opened too (`"serverAt":` above zero), the operator having served before (the review of G2, F). */
        val server: Boolean = false,
    )

    /** An update script's first word in [Check.report], before it waits: where nothing follows, it was cut off there. No outcome's word. */
    fun waitingLine(version: String, from: String) = "waiting for $from to close, then $version goes in"

    private fun late(c: Check) = if (c.server) "its server did not open within ${c.seconds} s" else "it did not say it was alive within ${c.seconds} s"

    /** [quit], when given, is held while the script runs ([holdSh]): Keep Neue running starts nothing in the middle of it. */
    fun script(dmg: String, bundle: String, pid: Long, log: String, check: Check? = null, quit: String? = null): String {
        if (check == null) return plain(dmg, bundle, pid, log, quit)
        val d = '$'
        val hold = quit?.let { holdSh(it).trimEnd('\n').lines().joinToString("\n") { "        |$it" } + "\n" }.orEmpty()
        val rehold = if (quit != null) "        |$REHOLD\n" else ""
        return ("""
        |#!/bin/sh
        |# Neue Master Tool's update, written by the build that is quitting, with a way back.
        |DMG=${quote(dmg)}
        |APP=${quote(bundle)}
        |PID=$pid
        |ALIVE=${quote(check.alive)}
        |REPORT=${quote(check.report)}
        |exec >>${quote(log)} 2>&1
""" + hold + """        |say() { echo "${d}(date '+%Y-%m-%d %H:%M:%S') ${d}1" >>"${d}REPORT"; }
        |say ${quote(waitingLine(check.version, check.from))}
        |while kill -0 "${d}PID" 2>/dev/null; do sleep 0.2; done
        |say ${quote("installing ${check.version} over ${check.from}")}
        |SWAPPED=
        |MNT="${d}(mktemp -d /tmp/neue-update.XXXXXX)"
        |if hdiutil attach -nobrowse -noautoopen -readonly -mountpoint "${d}MNT" "${d}DMG"; then
        |  NEW="${d}(find "${d}MNT" -maxdepth 1 -name '*.app' | head -n 1)"
        |  rm -rf "${d}APP.new"
        |  if [ -n "${d}NEW" ] && ditto "${d}NEW" "${d}APP.new"; then
        |    rm -rf "${d}APP.old"
        |    if mv "${d}APP" "${d}APP.old"; then
        |      if mv "${d}APP.new" "${d}APP"; then SWAPPED=1; else mv "${d}APP.old" "${d}APP"; fi
        |    fi
        |    xattr -dr com.apple.quarantine "${d}APP" 2>/dev/null
        |  fi
        |  rm -rf "${d}APP.new"
        |  hdiutil detach "${d}MNT" -quiet
        |fi
        |rmdir "${d}MNT" 2>/dev/null
        |if [ -z "${d}SWAPPED" ]; then
        |  say ${quote("failed ${check.version}: the new bundle could not be put in place, so ${check.from} stays")}
        |  open "${d}APP"
        |  exit 0
        |fi
        |rm -f "${d}ALIVE"
        |open "${d}APP"
        |i=0
        |while [ ${d}i -lt ${check.seconds} ]; do
        |  sleep 5; i=${d}((i + 5))
        |  if grep -q ${quote("\"${check.version}\"")} "${d}ALIVE" 2>/dev/null""" + (if (check.server) """ && grep -q ${quote("\"serverAt\":[1-9]")} "${d}ALIVE" 2>/dev/null""" else "") + """; then
        |    rm -rf "${d}APP.old"
        |    say ${quote("alive ${check.version}")}
        |    exit 0
        |  fi
        |done
""" + rehold + """        |pkill -f "${d}APP/Contents/MacOS/" 2>/dev/null
        |sleep 2
        |rm -rf "${d}APP.failed"
        |if mv "${d}APP" "${d}APP.failed" && mv "${d}APP.old" "${d}APP"; then
        |  rm -rf "${d}APP.failed"
        |  say ${quote("rolled back ${check.version} to ${check.from}: " + late(check))}
        |else
        |  say ${quote("failed ${check.version}: " + late(check) + ", and ${check.from} could not be put back")}
        |fi
        |open "${d}APP"
        |""").trimMargin()
    }

    private fun plain(dmg: String, bundle: String, pid: Long, log: String, quit: String?): String = ("""
        |#!/bin/sh
        |# Neue Master Tool's update, written by the build that is quitting.
        |DMG=${quote(dmg)}
        |APP=${quote(bundle)}
        |PID=$pid
        |exec >>${quote(log)} 2>&1
""" + (quit?.let { holdSh(it).trimEnd('\n').lines().joinToString("\n") { "        |$it" } + "\n" }.orEmpty()) + """        |while kill -0 "${'$'}PID" 2>/dev/null; do sleep 0.2; done
        |MNT="${'$'}(mktemp -d /tmp/neue-update.XXXXXX)"
        |if hdiutil attach -nobrowse -noautoopen -readonly -mountpoint "${'$'}MNT" "${'$'}DMG"; then
        |  NEW="${'$'}(find "${'$'}MNT" -maxdepth 1 -name '*.app' | head -n 1)"
        |  rm -rf "${'$'}APP.new"
        |  if [ -n "${'$'}NEW" ] && ditto "${'$'}NEW" "${'$'}APP.new"; then
        |    rm -rf "${'$'}APP.old"
        |    if mv "${'$'}APP" "${'$'}APP.old"; then
        |      if mv "${'$'}APP.new" "${'$'}APP"; then rm -rf "${'$'}APP.old"; else mv "${'$'}APP.old" "${'$'}APP"; fi
        |    fi
        |    xattr -dr com.apple.quarantine "${'$'}APP" 2>/dev/null
        |  fi
        |  rm -rf "${'$'}APP.new"
        |  hdiutil detach "${'$'}MNT" -quiet
        |fi
        |rmdir "${'$'}MNT" 2>/dev/null
        |open "${'$'}APP"
        |""").trimMargin()
}
