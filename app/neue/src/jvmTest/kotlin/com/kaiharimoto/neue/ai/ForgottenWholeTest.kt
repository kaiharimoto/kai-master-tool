package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.CourseCodec
import com.kaiharimoto.mastertool.core.ai.course.CoursePaths
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import java.io.File
import java.nio.file.Files
import java.nio.file.Path
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** *Forget everything* where the disk is full or a file is held: it stopped at its first write, and said that all was forgotten. */
class ForgottenWholeTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Test
    fun whatCannotBeWrittenKeepsNothingElseFromGoing() {
        val h = TestHolders.make(scope)
        val ai = h.ai.files
        val id = "f-" + UUID.randomUUID()
        val course = CoursePaths.course(id)
        val began = Course(id = id, start = "https://example.com", title = "Made up")
        val gone = listOf("sessions/$id.json" to "{}", "USER.md" to "- made-up words\n", "MEMORY.md" to "- more\n", "guides/$id.md" to "- a guide\n")
        // No room for either: what a file is written to first is a folder.
        val inTheWay = listOf(course, Schedules.PATH).map { ai.file(it) }.map { File(it.parentFile, ".${it.name}.tmp") }
        try {
            for ((blocked, left) in listOf(inTheWay to 2, emptyList<File>() to 0)) {
                gone.forEach { (path, text) -> ai.write(path, text) }
                ai.write(course, CourseCodec.write(began))
                ai.write(Schedules.PATH, """[{"id":"$id","brief":"b","profile":{},"everyMinutes":60,"desk":"${h.ai.crews.schedules.desk}"}]""")
                blocked.forEach { assertTrue(File(it, "x").mkdirs()) }
                assertEquals(left, h.ai.forgetEverything())
                assertEquals(emptyList(), gone.map { it.first }.filter { ai.file(it).exists() })
                inTheWay.forEach { it.deleteRecursively() }
            }
            assertFalse(id in ai.read(Schedules.PATH).orEmpty(), "with room for it this desk's schedule is out of the list")
        } finally {
            inTheWay.forEach { it.deleteRecursively() }
            ai.file(course).parentFile.deleteRecursively()
            ai.file(Schedules.PATH).delete()
        }
    }

    /** One course whose file cannot be read ended it there, before a single file was gone. */
    @Test
    fun aCourseThatDoesNotReadKeepsNothingFromGoing() {
        // What Linux lists as a file and gives nobody a word of: root reads whatever only has no leave to be read.
        val nobodys = Path.of("/proc/self/mem")
        if (!Files.isRegularFile(nobodys)) return
        val h = TestHolders.make(scope)
        val ai = h.ai.files
        val (id, other) = List(2) { "f-" + UUID.randomUUID() }
        ai.write("sessions/$id.json", "{}")
        ai.write(CoursePaths.course(other), CourseCodec.write(Course(id = other, start = "https://example.com", title = "Made up")))
        val held = ai.file(CoursePaths.course(id)).apply { parentFile.mkdirs() }
        Files.createSymbolicLink(held.toPath(), nobodys)
        try {
            assertEquals(1, h.ai.forgetEverything())
            assertFalse(ai.file("sessions/$id.json").exists())
            assertEquals(listOf(Course.State.BLOCKED), h.ai.courses.courses().filter { it.id == other }.map { it.state }, "the other one is stopped")
        } finally {
            Files.delete(held.toPath())
            listOf(id, other).forEach { ai.file(CoursePaths.course(it)).parentFile.deleteRecursively() }
        }
    }

    @Test
    fun whatWouldNotGoIsCountedAndSaid() {
        val h = TestHolders.make(scope)
        val ai = h.ai.files
        val session = "sessions/f-${UUID.randomUUID()}.json"
        val held = ai.file("skills/f-${UUID.randomUUID()}/SKILL.md")
        ai.write(session, "{}")
        held.apply { parentFile.mkdirs(); writeText("words") }
        // Windows lets nobody delete a file that is open, a Mac and Linux none from a folder that may not be written; root may, but
        // for a file that is marked never to change.
        fun shut(yes: Boolean) {
            held.parentFile.setWritable(!yes)
            runCatching { ProcessBuilder("chattr", if (yes) "+i" else "-i", held.path).redirectErrorStream(true).start().waitFor() }
        }
        held.inputStream().use {
            shut(true)
            try {
                assertEquals(1, h.ai.forgetEverything())
                assertTrue(held.exists())
                assertFalse(ai.file(session).exists())
            } finally {
                shut(false)
            }
        }
        held.parentFile.deleteRecursively()
        assertEquals(
            listOf("Ai forgot everything", "Ai forgot everything but one file, which would not go", "Ai forgot everything but 3 files, which would not go"),
            listOf(0, 1, 3).map { forgotWords("Ai", it) },
        )
    }
}
