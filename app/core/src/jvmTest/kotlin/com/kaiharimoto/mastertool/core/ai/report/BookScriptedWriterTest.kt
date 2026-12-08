package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * A whole textbook chapter written by a scripted model through the real path (the orchestrator, 2026-12-08: "one whole sample
 * chapter written through the real BookWriter path by a scripted backend, not hand-built blocks, so the refusals are shown to be
 * passable"): the agent loop, `reader_guide` calls carrying the chapter as JSON text the way a model writes it, and
 * [ReaderGuideTool] — the one path the app's handler takes — doing the number check and BookWriter's checks.
 */
class BookScriptedWriterTest {
    /** A model whose every turn is written in advance: a tool call a round, then the end. */
    private class Scripted(private val rounds: List<ChatTurn>) : ModelBackend {
        override val runsOwnLoop: Boolean = false
        var turns = 0
        override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
            val t = rounds[turns++]
            emit(BackendEvent.Finished(if (t.parts.any { it is Part.ToolUse }) StopReason.TOOL_USE else StopReason.END, t))
        }
    }

    private fun call(id: String, json: String) = ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse(id, "reader_guide", Json.parseToJsonElement(json).jsonObject)))

    private val roles = ReaderGuideSample.labrynth.roles
    private val names = roles.flatMap { r -> r.cards.map { it.card } }
    private val main = roles.flatMap { r -> r.cards.flatMap { c -> List(c.copies) { c.card } } }

    /** The chapter as a model sends it: [evidence] the thesis's evidence, blank for the thin first try. */
    private fun chapter(evidence: String) = """{"action": "write_chapter", "chapter": {
        "title": "Why the deck is good",
        "summary": "The case for the deck, argued: how it wins, what shows it, and what that means for how you play.",
        "sections": [
          {"title": "It answers one play at a time, on their turn", "blocks": [
            {"type": "abstract", "text": "The deck does little on its own turn and most of its work on yours. This chapter says why that wins, shows how often a hand can start it, and names the card the plan rests on."},
            {"type": "claim", "kind": "thesis", "claim": "It wins the long game, one answer at a time.",
             "mechanism": "[[Lady Labrynth of the Silver Castle]] sets a Normal Trap from the Deck each time one of yours leaves the field, so every trap that resolves pays for the next.",
             "evidence": "$evidence",
             "consequence": "Trade one for one early and keep a trap for their last play: the deck is built to have the last answer."},
            {"type": "chart", "kind": "hand", "role": "Starters"},
            {"type": "caption", "text": "The chance to see a starter climbs with every card you draw.", "ref": "fig-start"},
            {"type": "term", "term": "Grind", "definition": "A game won by having the last answer, not the biggest turn."},
            {"type": "text", "text": "Going second the plan does not change; it starts a turn later, which [[#fig-start]] shows costs little. A long game is a grind, and the deck wins grinds."}
          ]},
          {"title": "Arianna is the card it is built on", "blocks": [
            {"type": "choice", "card": "Arianna the Labrynth Servant", "copies": 3,
             "why": "Summoned, it adds the trap that sets the rest in motion: one card is a whole turn.",
             "count": "It is the card the deck most wants to open, so it runs the most a deck may; a second copy in hand is still a body for a Link or a discard."},
            {"type": "worked", "compute": "at-least-one", "role": "Starters", "hand": 5},
            {"type": "objectives", "items": ["Say why the deck wants long games, card by card.", "Work out how often a five-card hand opens a starter."]}
          ]}
        ]}}"""

    @Test
    fun aWholeChapterIsWrittenByAScriptedModelThroughTheRealPath() = runTest {
        val backend = Scripted(
            listOf(
                call("1", """{"action": "facts"}"""),
                // The thin first try: a thesis with no evidence. The writer refuses it and says what to fix.
                call("2", chapter("")),
                // The fix: evidence a reader can check — a number the facts gave, and the figure.
                call("3", chapter("With fourteen starters in forty, 90% of five-card hands open one ([[#fig-start]]), and each leads to [[Lady Labrynth of the Silver Castle]].")),
                ChatTurn.assistant("Wrote \"Why the deck is good\"."),
            ),
        )
        var book = GuideBook("Labrynth", roles = roles)
        val ctx = BookWriter.Context({ n -> names.firstOrNull { it.equals(n.trim(), ignoreCase = true) } }, main, 1000L, appVersion = "1.2.21")
        val said = mutableListOf<Pair<Boolean, String>>()
        val runner = ToolRunner { c ->
            val r = ReaderGuideTool.run(book, c.input, ctx)
            if (r.ok) book = r.book
            said += r.ok to r.message
            Part.ToolResult(c.id, c.name, r.message)
        }
        AgentLoop(backend, runner).run(TurnRequest("system", listOf(ChatTurn.user("Write the chapter on why the deck is good.")), AiTools.all)).toList()

        assertEquals(3, said.size, said.joinToString("\n") { it.second })
        assertTrue(said[0].first && "90%" in said[0].second, "the facts give the number the evidence quotes")
        assertFalse(said[1].first, "the thin chapter is refused")
        assertTrue("needs its evidence" in said[1].second, said[1].second)
        assertTrue(said[2].first, said[2].second)
        val kept = book.chapters.single()
        val kinds = kept.sections.flatMap { s -> s.blocks.map { it::class.simpleName } }
        assertEquals(listOf("Abstract", "Claim", "Chart", "Caption", "Term", "Text", "Choice", "Worked", "Objectives"), kinds)
        assertTrue(kept.sections.flatMap { it.blocks }.filterIsInstance<Block.Claim>().single().evidence.contains("90%"))

        // Kept for the report: what the model was told each time, the chapter as kept, and its pages.
        val out = File("build/report-samples").apply { mkdirs() }
        out.resolve("scripted-chapter.txt").writeText(
            said.joinToString("\n") { (ok, m) -> (if (ok) "KEPT  " else "REFUSED  ") + m } + "\n\n" + GuideBook.json.encodeToString(GuideBook.Chapter.serializer(), kept),
        )
        out.resolve("scripted-chapter.pdf").writeBytes(BookPdf.render(book.withIds(), GuideTestType.type, { null }, null, "8 December 2026"))
    }
}
