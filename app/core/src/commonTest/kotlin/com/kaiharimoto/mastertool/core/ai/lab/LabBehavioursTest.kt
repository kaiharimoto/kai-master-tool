package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiEndpoint
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiWire
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.WriteBrief
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The lab's named behaviours do what they say, and nothing when they are off. */
class LabBehavioursTest {
    private val f = LabFixture

    private fun write(id: String, title: String) = ChatTurn(
        Role.ASSISTANT,
        listOf(Part.ToolUse(id, "reader_guide", f.obj("""{"action":"write_chapter","chapter":{"title":"$title","sections":[{"title":"S","blocks":[{"type":"text","text":"Long words."}]}]}}"""))),
    )

    private fun result(id: String, content: String) = ChatTurn(Role.USER, listOf(Part.ToolResult(id, "reader_guide", content)))

    @Test
    fun aKeptChapterBecomesALineOnceNewerTurnsStandAfterIt() {
        val turns = listOf(
            ChatTurn.user("Write the guide."),
            write("a", "Lines"), result("a", "Kept \"Lines\": 1 sections, 1 blocks."),
            write("b", "Matchups"), result("b", "Not kept — fix these and write it again:\n- x"),
            ChatTurn.assistant("Next."), ChatTurn.user("Go on."),
            write("c", "Hands"), result("c", "Kept \"Hands\": 1 sections, 1 blocks."),
        )
        val out = LabHistory.clearWritten(turns, after = 4)
        val a = out[1].toolUses.single()
        assertEquals(LabHistory.KEPT_LINE, ((a.input["chapter"] as JsonObject)["note"] as JsonPrimitive).content)
        assertEquals("Lines", ((a.input["chapter"] as JsonObject)["title"] as JsonPrimitive).content)
        assertEquals("a", a.id)
        // A refused chapter stays whole: its words are what the model fixes.
        assertEquals(turns[3], out[3])
        // The newest turns stay whole, and so does every result.
        assertEquals(turns.drop(5), out.drop(5))
        assertEquals(turns.filter { it.isToolResults }, out.filter { it.isToolResults })
        // Applied twice, nothing more changes.
        assertEquals(out, LabHistory.clearWritten(out, after = 4))
        // A provider's own blocks are never edited.
        val opaque = turns.toMutableList().also { it[1] = it[1].copy(parts = it[1].parts + Part.Opaque("anthropic", "{}")) }
        assertEquals(opaque[1], LabHistory.clearWritten(opaque, after = 4)[1])
    }

    @Test
    fun anArmsEffortReachesDeepSeekAloneAndTheBaselineSendsNone() {
        val deepseek = "https://api.deepseek.com/v1"
        // DeepSeek's own values (its Thinking Mode page): none turns thinking off; low, high and max set it.
        LabWire.DEEPSEEK_EFFORTS.forEach { assertTrue(LabWire.sendsEffort(deepseek, it), it) }
        // The baseline arm names no effort: it sends what a shipped run sends, nothing.
        assertFalse(LabWire.sendsEffort(deepseek, null))
        assertFalse(LabWire.sendsEffort(deepseek, "medium"))
        // Another provider is left to its own wire; so is a connection with no address of its own.
        assertFalse(LabWire.sendsEffort("https://api.mistral.ai/v1", "low"))
        assertFalse(LabWire.sendsEffort(null, "low"))
        // Sent, it is the request's `reasoning_effort`.
        val request = TurnRequest("system", listOf(ChatTurn.user("Write.")), emptyList(), "m", "low")
        val sent = OpenAiWire.body(request, OpenAiEndpoint(deepseek, sendsEffort = true))
        assertEquals("low", (sent["reasoning_effort"] as JsonPrimitive).content)
        assertNull(OpenAiWire.body(request, OpenAiEndpoint(deepseek))["reasoning_effort"])
        // A variant may name DeepSeek's values, and nothing else.
        assertTrue(HarnessVariant("effort-none", "n", loop = LoopOptions(effort = "none")).problems(emptyList(), emptySet(), emptySet()).isEmpty())
        assertTrue(HarnessVariant("effort-odd", "n", loop = LoopOptions(effort = "ultra-max")).problems(emptyList(), emptySet(), emptySet()).any { it.startsWith("loop.effort") })
    }

    @Test
    fun theRoundsLeftAreSaidOnTheNewestResultOnly() {
        val turns = listOf(ChatTurn.user("Write the guide."), write("a", "Lines"), result("a", "Read 3 chapters."))
        val out = LabHistory.stepsLeft(turns, 2)
        // Only the newest turn changes, so the cached prefix stays as it was.
        assertEquals(turns.dropLast(1), out.dropLast(1))
        val told = out.last().toolResults.single()
        assertTrue(told.content.startsWith("Read 3 chapters.\n\n"))
        assertTrue(told.content.endsWith(LabHistory.leftLine(2)))
        assertEquals("a", told.id)
        // Said once: the next round's call on the same history adds nothing.
        assertEquals(out, LabHistory.stepsLeft(out, 1))
        assertTrue(LabHistory.leftLine(1).contains("last"))
        // Nothing to say it on: the person's words, a provider's own blocks, or no rounds left to count.
        assertEquals(turns.take(1), LabHistory.stepsLeft(turns.take(1), 2))
        val opaque = turns.toMutableList().also { it[2] = it[2].copy(parts = it[2].parts + Part.Opaque("anthropic", "{}")) }
        assertEquals(opaque, LabHistory.stepsLeft(opaque, 2))
        assertEquals(turns, LabHistory.stepsLeft(turns, 0))
        // Off by default, and bounded.
        assertEquals(0, LoopOptions().stepsLeft)
        val loud = HarnessVariant(id = "nag", note = "n", loop = LoopOptions(stepsLeft = LoopOptions.STEPS_LEFT_MAX + 1))
        assertTrue(loud.problems(emptyList(), emptySet(), emptySet()).any { it.startsWith("loop.steps_left") })
    }

    @Test
    fun theChecklistNamesWhatTheBookLacksAndNothingWhenItLacksNothing() {
        val roles = listOf(ReaderGuide.Role("All", f.deck.main.distinct().map { ReaderGuide.RoleCard(it, copies = 1) }))
        val thin = GuideBook("Deck", roles = roles, chapters = listOf(GuideBook.Chapter("a", "Lines"), GuideBook.Chapter("b", "Hands")))
        val list = LabVerify.checklist(thin, f.deck, listOf("Snake-Eye"), TuneIntensity.QUICK.id)
        assertNotNull(list)
        assertTrue("Planned and not written: Lines, Hands." in list, list)
        assertTrue("0 chapters written; this intensity asks for 5." in list, list)
        assertTrue("Ash Blossom & Joyous Spring" in list, "the side deck's card is never named")
        assertTrue("Snake-Eye" in list)
        val line = Block.Line(ReaderGuide.Line("L", steps = listOf(ReaderGuide.Step("Arianna the Labrynth Servant", "Go.", stoppedBy = listOf("Ash Blossom & Joyous Spring")))))
        val ledger = Block.Ledger(ReaderGuide.Side("Snake-Eye"))
        val full = GuideBook(
            "Deck", roles = roles,
            chapters = List(5) { i -> GuideBook.Chapter("c$i", "C$i", sections = listOf(GuideBook.Section("s$i", "S", listOf(line, ledger)))) },
        )
        assertNull(LabVerify.checklist(full, f.deck, listOf("Snake-Eye"), TuneIntensity.QUICK.id))
    }

    @Test
    fun theFactsAreTheAppsOwnAndProveTheNumbersTheyHold() {
        val text = LabFacts.lines(f.main)
        assertTrue(text.startsWith("The deck's numbers, worked out by the app (a 40-card Main Deck"))
        assertTrue("- Arianna the Labrynth Servant ×3: at least one in five cards 34%, in six 39%." in text, text)
        val chapter = f.obj("""{"title":"Lines","sections":[{"title":"Odds","blocks":[{"type":"text","text":"Arianna opens 34% of hands."}]}]}""")
        val input = f.obj("""{"action":"write_chapter","chapter":$chapter}""")
        assertEquals(LabBook.NUMBERS, LabBook.run(input, GuideBook("Deck"), f.ctx, emptyList(), emptyList()).refused)
        assertTrue(LabBook.run(input, GuideBook("Deck"), f.ctx, emptyList(), emptyList(), appFacts = listOf(text)).result.ok)
    }

    @Test
    fun theWriteBriefIsTheShippedOne() {
        assertEquals(
            "Write the reader's guide for “Deck”: the book a player reads to master it. Intensity: Quick — chapters 1 to 4 and 7, the main lines only. Nothing is written yet.",
            WriteBrief.of("Deck", TuneIntensity.QUICK, null),
        )
        assertTrue("Written so far: 0 of 1 chapters" in WriteBrief.of("Deck", TuneIntensity.DEEP, GuideBook("x", chapters = listOf(GuideBook.Chapter("a", "A")))))
    }

    @Test
    fun aRunFromTheDecksBookIsReadOnWhatItWrote() {
        val words = listOf(GuideBook.Section("s", "S", listOf(Block.Text("Words."))))
        val kept = GuideBook.Chapter("c1", "The deck on one page", summary = "kai's own", sections = words)
        val planned = GuideBook.Chapter("c2", "Lines")
        val start = GuideBook("Deck", chapters = listOf(kept, planned))
        val wrote = GuideBook.Chapter("c3", "Why the deck is good", sections = words)
        val lines = planned.copy(sections = words, summary = "written in the run")
        val end = start.copy(chapters = listOf(kept, lines, wrote))
        // What it was handed is not its own; what it added or changed is.
        assertEquals(listOf("c2", "c3"), LabStart.own(start, end).chapters.map { it.id })
        assertEquals(listOf("c2", "c3"), LabStart.added(start, end).map { it.id })
        // From an empty book, everything is the run's.
        assertEquals(end, LabStart.own(null, end))
        assertEquals(end, LabStart.own(GuideBook("Deck"), end))
        // The textbook brief on a book with chapters: add, never rewrite.
        val brief = LabBriefs.textbook("Deck", TuneIntensity.QUICK, start)
        assertTrue("“The deck on one page”" in brief && "leave the written chapters as they are" in brief, brief)
        assertTrue("Nothing is written yet." in LabBriefs.textbook("Deck", TuneIntensity.QUICK, null))
        // A trial starts from the deck's book unless it says otherwise.
        assertEquals(LabStart.BOOK, TrialPlan("t", deckId = "d", connection = "c", arms = listOf("a", "b")).startFrom)
        assertTrue(TrialPlan("t", deckId = "d", connection = "c", arms = listOf("a", "b"), startFrom = "kais-real-book").problems().any { it.startsWith("startFrom") })
    }

    @Test
    fun aTrialOfChaptersWritesTheGuidesOwnChapterEachPair() {
        val plan = TrialPlan("t", deckId = "d", connection = "c", arms = listOf("a", "b"), chapters = listOf("The math", "Start here"))
        assertEquals("The math", plan.chapterOf(0))
        assertEquals("Start here", plan.chapterOf(1))
        assertEquals("The math", plan.chapterOf(2))
        assertNull(TrialPlan("t", deckId = "d", connection = "c", arms = listOf("a", "b")).chapterOf(0))
        // A chapter the book lacks is added; one it has is read to its end and written again with its base.
        val fresh = LabBriefs.chapter("The math", "Deck", GuideBook("Deck"))
        assertTrue("Add it to the outline" in fresh && "drawing without replacement" in fresh, fresh)
        val had = GuideBook("Deck", chapters = listOf(GuideBook.Chapter("m", "The math", sections = listOf(GuideBook.Section("s", "S", listOf(Block.Text("Old.")))))))
        val again = LabBriefs.chapter("The math", "Deck", had)
        assertTrue("read it to its end" in again && "with that base" in again, again)
        assertTrue("Write this chapter alone" in again)
        // The guide's five, titled as the textbook's upgrade plan titles them.
        assertEquals(listOf("Start here", "Strengths and weaknesses", "The theory of the card choices", "The math", "Simultaneous Equation Cannons"), LabBriefs.CHAPTERS.keys.toList())
        // Kept and undone, line by line: the last word stands.
        val k = LabKept("t", "00-a", "The math", "m", null, "{}", 1)
        val lines = listOf(k, k.copy(undone = 2)).joinToString("\n") { LabKept.line(it) }
        assertNull(LabKept.standing(LabKept.read(lines), "t", "00-a", "The math"))
        assertEquals(k, LabKept.standing(LabKept.read(LabKept.line(k)), "t", "00-a", "The math"))
        // desk_lab makes a trial of chapters from the deck's book by default.
        val made = LabDesk.read(kotlinx.serialization.json.Json.parseToJsonElement(
            """{"op":"make","trial":"c-1","deck":"d","connection":"c","arms":["baseline","b"],"why":"A/A","chapters":["The math","Start here"]}""",
        ).let { it as JsonObject }).getOrThrow() as LabDesk.Command.Make
        assertEquals(listOf("The math", "Start here"), made.plan.chapters)
        assertEquals(LabStart.BOOK, made.plan.startFrom)
    }
}
