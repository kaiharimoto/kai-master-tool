package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Editor Suggestions' law (the lead, 2026-12-08; docs/formats/SUGGESTIONS.md): a suggestion's kind, target and words, the
 * rounds' sending and the person's accepting, reopening and withdrawing come only from the person's own controls in the
 * reader; the writer writes only its answers and Ready for review, through `reader_guide`; no tool, action or operator path
 * writes a suggestion; and the site and the exports never carry them. Read from the shipped sources, core's and Neue's.
 */
class SuggestionsLawTest {
    private fun sources(root: String) = File(root).takeIf { it.isDirectory }?.walkTopDown()?.filter { it.isFile && it.extension == "kt" }?.toList().orEmpty()
    private val core = sources("src/commonMain/kotlin")
    private val neue = listOf("sharedMain", "jvmMain", "androidMain").flatMap { sources("../neue/src/$it/kotlin") }
    private val shipped = core + neue

    private fun callers(pattern: Regex, except: Set<String> = setOf("BookSuggestions.kt")) =
        shipped.filter { it.name !in except && pattern.containsMatchIn(it.readText()) }.map { it.name }.toSet()

    @Test
    fun onlyThePersonsControlsInTheReaderWriteASuggestion() {
        assertTrue(neue.isNotEmpty(), "Neue's sources are beside core's")
        assertEquals(PERSON, callers(Regex("""\bEditor\.(newPass|rename|save|markDone|suggest|edit|remove|comment|reopen|withdraw)\(""")), "who makes passes and suggestions and speaks in their threads")
        assertEquals(WRITER, callers(Regex("""\bWriter\.(answer|comment)\(""")), "who answers and comments as the writer")
        // The file is written by those, and merged by sync; nothing else writes it.
        assertEquals(PERSON + setOf("AiMemoryTools.kt", "SyncMerges.kt"), callers(Regex("""BookSuggestions\.(write|merge)\(""")), "who writes the file")
        // The writer's one way in is reader_guide's handler, which signs by code (`signed()`), never from the call's input, and
        // notifies nobody: it puts up no note.
        assertEquals(setOf("AiMemoryTools.kt"), callers(Regex("""\bSuggestionsTool\.run\("""), except = setOf("SuggestionsTool.kt")), "who runs the writer's actions")
        // Match the same function boundary in LF and Windows CRLF checkouts.
        val handler = File("../neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiMemoryTools.kt").readText().replace("\r\n", "\n")
        assertTrue("SuggestionsTool.run(doc, book.withIds(), i, signed())" in handler, "the writer's signature is the code's word")
        val signer = handler.substringAfter("private suspend fun signed(").substringBefore("\n    }\n")
        assertTrue("BookSuggestions.Signed(" in signer && "ToolArgs" !in signer && "(i" !in signer, "a signature never reads the call's input")
        val suggestionsFn = handler.substringAfter("private suspend fun suggestions(").substringBefore("private suspend fun signed(")
        assertTrue("Note(" !in suggestionsFn && ".note =" !in suggestionsFn, "nothing the writer does notifies the person")
        assertTrue(neue.filter { "/operator/" in it.invariantSeparatorsPath }.none { "BookSuggestions" in it.readText() }, "the operator never touches them")
        // The mode's one action only turns it on and off; the keys that write are the reader's own.
        val keys = File("../neue/src/sharedMain/kotlin/com/kaiharimoto/neue/NeueKeys.kt").readText()
        assertTrue(Regex("""DeskAction\.GUIDE_EDITOR -> if \(neue\.reading != null\) neue\.suggesting = !neue\.suggesting""").containsMatchIn(keys), "GUIDE_EDITOR toggles the mode, nothing more")
    }

    @Test
    fun noToolActionOrOperatorPathSuggests() {
        assertTrue(AiTools.all.none { "suggest" in it.name }, "an Ai tool of its own: the writer's way is reader_guide's actions")
        assertTrue(DeskAction.entries.none { "SUGGEST" in it.name }, "an action that would suggest for the person")
        assertTrue(OperatorTools.all.none { "suggest" in it.name }, "an operator tool")
    }

    @Test
    fun theSiteAndTheExportsNeverCarryThem() {
        val exports = setOf("BookHtml.kt", "BookPdf.kt", "BookSlides.kt", "SitePublish.kt", "SitePublisher.kt", "AiDocs.kt")
        val carriers = shipped.filter { it.name in exports && "BookSuggestions" in it.readText() }.map { it.name }
        assertEquals(emptyList(), carriers)
    }

    private companion object {
        /** The reader's controls for the person (slice b): the reader's Editor Suggestions, and nothing else. */
        val PERSON = setOf("BookSuggestionsUi.kt")

        /** `reader_guide`'s answers and comments (slice c): the tool, which `AiMemoryTools` alone runs. */
        val WRITER = setOf("SuggestionsTool.kt")
    }
}
