package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.course.Chapter
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.CourseCodec
import com.kaiharimoto.mastertool.core.ai.course.CoursePaths
import com.kaiharimoto.neue.TestHolders
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** Names other people gave things are other people's words, wherever a tool says them. */
class OutsideNamesTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Test
    fun aCoursesContentsAreItsAuthorsWords() = runBlocking {
        val h = TestHolders.make(scope)
        h.ai.session = AiSession("s-names")
        val title = "A chapter called something"
        val course = Course("course-names", "https://example.org/g", title = "A guide called something", deckId = "deck-names", listed = true, chapters = listOf(Chapter(1, title, "https://example.org/g/1")))
        h.ai.files.write(CoursePaths.course(course.id), CourseCodec.write(course))
        suspend fun ask(tool: String, vararg input: Pair<String, String>) =
            h.ai.host.run(Part.ToolUse("t", tool, JsonObject(input.associate { (k, v) -> k to JsonPrimitive(v) })))
        val contents = ask("course_open", "deck_id" to "deck-names", "ref" to "contents")
        assertFalse(contents.isError, contents.content)
        assertTrue(title in contents.content && contents.content.startsWith("<") && contents.content.trimEnd().endsWith(">"), contents.content)
        val none = ask("course_search", "deck_id" to "deck-names", "query" to "xylophone")
        assertFalse(course.title in none.content, none.content)
        // Nor does a prompt say them as the app's own words.
        val block = h.ai.reference("deck-names")
        assertTrue(course.id in block && course.title !in block, block)
        h.ai.files.delete(CoursePaths.course(course.id))
    }
}
