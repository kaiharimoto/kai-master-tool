package com.kaiharimoto.mastertool.core.perf

import kotlinx.serialization.Serializable

/**
 * The class archive (docs/PERFORMANCE.md §2.5b; Windows only, checkpoint 3): the launcher gives the JVM
 * `-XX:SharedArchiveFile=$APPDIR/neue-<version>.jsa -XX:+AutoCreateSharedArchive`, under the runtime's own base archive
 * dumped into the installer's runtime. A start that finds the file maps the app's classes from it (the first frame in
 * about half the time); a start that does not writes it as the process ends. The JVM decides which at start, and
 * nothing the app does later changes that: not the write at exit, not `Runtime.halt` (both measured).
 *
 * The JVM does not heal every bad file by itself. A file whose header is garbage turns class sharing off altogether,
 * the base archive with it, and leaves AutoCreate off; a file made for other jars is passed over and never rewritten.
 * So the app reads what the JVM decided off its own flags at every start ([Seen]) and keeps the folder healthy:
 * another version's archive is deleted, and so is this version's when it did not load, so the next exit writes it again.
 *
 * The way off, without a new build ([OFF_FILE], or `-Dneue.classArchive=off` for one start): a *folder* at the archive's
 * path. The JVM then cannot read the archive and, the path existing, does not write one either: the app runs with no
 * class sharing at all, as before this change. The switch taken away, the folder is removed again.
 */
object ClassArchive {
    const val PREFIX = "neue-"
    const val SUFFIX = ".jsa"

    /** A file in the data folder that turns the archive off on this computer while it is there. */
    const val OFF_FILE = "class-archive-off"

    /** `-Dneue.classArchive=off`: off for the start that carries it (JAVA_TOOL_OPTIONS reaches the packaged launcher). */
    const val OFF_PROPERTY = "neue.classArchive"

    /** What a version's archive is called beside the app. */
    fun fileName(version: String) = "$PREFIX$version$SUFFIX"

    /** What the JVM said at start, read off its flags and the folder. */
    data class Seen(
        /** `-XX:SharedArchiveFile` as the launcher gave it; null when it gave none (Mac, Linux, a development run). */
        val configured: String?,
        /** `java.vm.info` says "sharing": some archive is mapped (the base alone counts). */
        val sharing: Boolean,
        /** AutoCreateSharedArchive now. The JVM turns it off once it has mapped the app's archive. */
        val autoCreate: Boolean?,
        /** ArchiveClassesAtExit now: the archive's path when the JVM will write it as this run ends. */
        val writesAtExit: String?,
        /** A file stands at the path. */
        val file: Boolean,
        /** A folder stands at the path: the way off. */
        val folder: Boolean,
    )

    enum class State {
        /** No archive is configured: nothing to do. */
        NONE,
        /** The app's classes were mapped from it. */
        LOADED,
        /** Absent: the JVM writes it as this run ends. */
        WRITING,
        /** There, and not used (its header garbage, or made for other jars): the JVM will never rewrite it. */
        UNUSED,
        /** Absent, and no base archive under it: none is written either. */
        NO_BASE,
        /** The folder of the way off stands at the path. */
        OFF,
    }

    fun state(s: Seen): State = when {
        s.configured.isNullOrEmpty() -> State.NONE
        s.folder -> State.OFF
        !s.writesAtExit.isNullOrEmpty() && s.sharing -> State.WRITING
        s.file && s.sharing && s.autoCreate == false && s.writesAtExit.isNullOrEmpty() -> State.LOADED
        s.file -> State.UNUSED
        else -> State.NO_BASE
    }

    /** What the start does to the archive's folder. */
    sealed interface Step {
        /** Delete [name], a file beside the app. */
        data class Delete(val name: String) : Step
        /** Put the folder of the way off at [name], the file there deleted (or set aside, while this run maps it) first. */
        data class TurnOff(val name: String) : Step
        /** Take the folder of the way off away from [name]. */
        data class TurnOn(val name: String) : Step
        /** See whether the folder can be written, once for this version ([Tried]). */
        data object CheckWritable : Step
    }

    /**
     * The steps for this start: [names] are what stands in the archive's folder, [mine] the archive's own name there (as
     * the launcher gave it), [off] whether the way off is asked for, [state] what the JVM did. Other versions' archives,
     * their folders of the way off and anything set aside go every time (an update leaves the old ones: the installer
     * keeps files it did not install).
     */
    fun steps(names: List<String>, mine: String, state: State, off: Boolean): List<Step> {
        if (state == State.NONE) return emptyList()
        val out = ArrayList<Step>()
        names.filter { it != mine && ours(it) }.sorted().forEach { out += Step.Delete(it) }
        when {
            off && state != State.OFF -> out += Step.TurnOff(mine)
            !off && state == State.OFF -> out += Step.TurnOn(mine)
            !off && state == State.UNUSED -> out += Step.Delete(mine)
            !off && state == State.WRITING -> out += Step.CheckWritable
            else -> Unit
        }
        return out
    }

    /** A name the archive's care may delete: an archive of any version, one set aside ([asideName]), or a probe left behind. */
    fun ours(name: String): Boolean =
        name.startsWith(PREFIX) && (name.endsWith(SUFFIX) || name.contains("$SUFFIX.aside-") || name.contains("$SUFFIX.probe-"))

    /** Where a mapped archive is set aside when the way off cannot delete it while this run uses it. */
    fun asideName(name: String, pid: Long) = "$name.aside-$pid"

    /** The launch line's words, "class archive: …", for [state] and what the start did. */
    fun line(state: State, file: String, bytes: Long?, off: String?, did: List<String>, writable: Boolean?): String {
        val size = bytes?.takeIf { it > 0 }?.let { " ${(it + 512 * 1024) / (1024 * 1024)} MB" }.orEmpty()
        val head = when (state) {
            State.NONE -> "none configured"
            State.LOADED -> "loaded ($file$size)"
            State.WRITING -> when (writable) {
                false -> "absent, and its folder cannot be written: the runtime tries as each run ends and gives up (code 1); " +
                    "turn it off with <data>/$OFF_FILE"
                else -> "absent, written as this run ends ($file)"
            }
            State.UNUSED -> "not loaded, deleted ($file: the runtime could not use it; the next run writes it again)"
            State.NO_BASE -> "absent, and the runtime has no base archive, so none is used or written"
            State.OFF -> if (off != null) "off ($off), none used" else "back on: written as the next run ends"
        }
        val turned = when {
            off == null || state == State.OFF -> ""
            // the runtime decided at start to write it as this run ends; the folder now at its path makes that write fail
            state == State.WRITING -> " · off ($off): none is used from the next start; this run's own write fails as it ends (code 1), once"
            else -> " · off ($off): none is used from the next start"
        }
        val tidy = if (did.isEmpty()) "" else " · " + did.joinToString(", ")
        return "class archive: $head$turned$tidy"
    }

    /**
     * The archives whose folder was found unwritable ([Step.CheckWritable]), by name, so each is checked once and the
     * folder never written to again for it; kept in the data folder (`updates/class-archive.json`, a folder sync and
     * backups never read). The runtime itself still tries as every run ends: nothing outside the app's folder changes
     * what it decides at start.
     */
    @Serializable
    data class Tried(val unwritable: List<String> = emptyList()) {
        fun has(name: String) = name in unwritable
        fun with(name: String) = if (has(name)) this else Tried((unwritable + name).takeLast(KEEP))
    }

    /** How many archives [Tried] remembers. */
    const val KEEP = 8
}
