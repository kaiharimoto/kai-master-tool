package com.kaiharimoto.mastertool.core.perf

import com.kaiharimoto.mastertool.core.perf.ClassArchive.Seen
import com.kaiharimoto.mastertool.core.perf.ClassArchive.State
import com.kaiharimoto.mastertool.core.perf.ClassArchive.Step
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The class archive's care at start (docs/PERFORMANCE.md §2.5b). The flags in each [Seen] are the ones JDK 21 showed for
 * that case (a probe reading HotSpotDiagnosticMXBean, 2026-12-08): absent, loaded, made for other jars, garbage, cut short,
 * and a folder at the path.
 */
class ClassArchiveTest {
    private val path = "C:/Users/kai/AppData/Local/NeueMasterTool/app/neue-1.2.22.jsa"

    private fun seen(sharing: Boolean = true, autoCreate: Boolean? = true, writes: String? = "", file: Boolean = true, folder: Boolean = false) =
        Seen(path, sharing, autoCreate, writes, file, folder)

    @Test
    fun theJvmsFlagsSayWhatItDid() {
        // absent: SharedArchiveFile emptied, ArchiveClassesAtExit set to the path, the base archive loaded
        assertEquals(State.WRITING, ClassArchive.state(seen(writes = path, file = false)))
        // loaded: the JVM turns AutoCreate off once it has mapped the archive
        assertEquals(State.LOADED, ClassArchive.state(seen(autoCreate = false)))
        // made for other jars: passed over with AutoCreate still on and nothing written at exit; never rewritten by itself
        assertEquals(State.UNUSED, ClassArchive.state(seen(autoCreate = true)))
        // garbage: class sharing off altogether (no "sharing"), AutoCreate off
        assertEquals(State.UNUSED, ClassArchive.state(seen(sharing = false, autoCreate = false)))
        // cut short (a write killed mid-way): the JVM writes it again itself as this run ends
        assertEquals(State.WRITING, ClassArchive.state(seen(writes = path)))
        // a folder at the path: the way off
        assertEquals(State.OFF, ClassArchive.state(seen(sharing = false, autoCreate = false, file = false, folder = true)))
        // nothing there and no base archive: nothing is used or written
        assertEquals(State.NO_BASE, ClassArchive.state(seen(sharing = false, writes = path, file = false)))
        // the launcher gives none (Mac, Linux, a development run)
        assertEquals(State.NONE, ClassArchive.state(Seen(null, true, null, null, false, false)))
    }

    @Test
    fun loadedIsOnlyLoadedWhenTheJvmSaysSo() {
        // "sharing" alone is the base archive: the app's own archive may have been passed over
        assertFalse(ClassArchive.state(seen(sharing = true, autoCreate = true)) == State.LOADED)
        assertFalse(ClassArchive.state(seen(sharing = true, autoCreate = null)) == State.LOADED)
    }

    @Test
    fun otherVersionsGoEveryTime() {
        val names = listOf("neue-1.2.21.jsa", "neue-1.2.22.jsa", "neue-1.2.20.jsa.aside-4410", "NeueMasterTool.cfg", "neue-jvm-0a1b.jar")
        val steps = ClassArchive.steps(names, "neue-1.2.22.jsa", State.LOADED, off = false)
        assertEquals(listOf<Step>(Step.Delete("neue-1.2.20.jsa.aside-4410"), Step.Delete("neue-1.2.21.jsa")), steps)
        // the app's own files are never touched
        assertFalse(ClassArchive.ours("neue-jvm-0a1b.jar"))
        assertFalse(ClassArchive.ours("NeueMasterTool.cfg"))
    }

    @Test
    fun anUnusedArchiveIsDeletedSoTheNextRunWritesIt() {
        assertEquals(listOf<Step>(Step.Delete("neue-1.2.22.jsa")), ClassArchive.steps(listOf("neue-1.2.22.jsa"), "neue-1.2.22.jsa", State.UNUSED, off = false))
    }

    @Test
    fun aWritingStartChecksItsFolder() {
        assertEquals(listOf<Step>(Step.CheckWritable), ClassArchive.steps(emptyList(), "neue-1.2.22.jsa", State.WRITING, off = false))
    }

    @Test
    fun theWayOffAndBack() {
        // asked for: the folder goes at the path, whatever the JVM did
        for (s in listOf(State.LOADED, State.WRITING, State.UNUSED, State.NO_BASE)) {
            assertEquals(listOf<Step>(Step.TurnOff("neue-1.2.22.jsa")), ClassArchive.steps(listOf("neue-1.2.22.jsa"), "neue-1.2.22.jsa", s, off = true))
        }
        // kept while asked for
        assertEquals(emptyList(), ClassArchive.steps(listOf("neue-1.2.22.jsa"), "neue-1.2.22.jsa", State.OFF, off = true))
        // the switch taken away: the folder goes
        assertEquals(listOf<Step>(Step.TurnOn("neue-1.2.22.jsa")), ClassArchive.steps(listOf("neue-1.2.22.jsa"), "neue-1.2.22.jsa", State.OFF, off = false))
        // nothing configured: nothing done, the switch or not
        assertEquals(emptyList(), ClassArchive.steps(listOf("neue-1.2.21.jsa"), "neue-1.2.22.jsa", State.NONE, off = true))
    }

    @Test
    fun theLaunchLineSaysOneOfItsWords() {
        val f = "neue-1.2.22.jsa"
        assertEquals("class archive: loaded (neue-1.2.22.jsa 95 MB)", ClassArchive.line(State.LOADED, f, 95L * 1024 * 1024, null, emptyList(), null))
        assertEquals("class archive: absent, written as this run ends (neue-1.2.22.jsa)", ClassArchive.line(State.WRITING, f, null, null, emptyList(), true))
        assertTrue(ClassArchive.line(State.UNUSED, f, null, null, emptyList(), null).startsWith("class archive: not loaded, deleted"))
        assertTrue(ClassArchive.line(State.WRITING, f, null, null, emptyList(), false).contains("cannot be written"))
        assertEquals("class archive: off (<data>/class-archive-off), none used", ClassArchive.line(State.OFF, f, null, "<data>/class-archive-off", emptyList(), null))
        assertEquals(
            "class archive: loaded (neue-1.2.22.jsa 95 MB) · off (-Dneue.classArchive=off): none is used from the next start · deleted neue-1.2.21.jsa",
            ClassArchive.line(State.LOADED, f, 95L * 1024 * 1024, "-Dneue.classArchive=off", listOf("deleted neue-1.2.21.jsa"), null),
        )
    }

    @Test
    fun turnedOffWhileTheRuntimeWritesSaysTheWriteFails() {
        val line = ClassArchive.line(State.WRITING, "neue-1.2.22.jsa", null, "<data>/class-archive-off", listOf("put the way off in place"), true)
        assertTrue(line.contains("this run's own write fails as it ends (code 1), once"), line)
    }

    @Test
    fun triedRemembersAFewVersions() {
        var t = ClassArchive.Tried()
        repeat(12) { t = t.with("1.2.$it") }
        assertEquals(ClassArchive.KEEP, t.unwritable.size)
        assertTrue(t.has("1.2.11"))
        assertFalse(t.has("1.2.0"))
        assertEquals(t, t.with("1.2.11"))
    }
}
