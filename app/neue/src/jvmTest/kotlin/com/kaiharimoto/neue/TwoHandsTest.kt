package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.DeckLearning
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryReview
import com.kaiharimoto.mastertool.core.ai.operator.OperatorRun
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalBook
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalCodec
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalPaths
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.reviewSnapshot
import com.kaiharimoto.neue.ai.saveByHand
import com.kaiharimoto.neue.pages.SidingPage
import com.kaiharimoto.neue.shootout.Shootouts
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.JsonObject
import kotlin.coroutines.CoroutineContext
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Two hands on one thing: the person's, Ai's and Claude's. What one did stands, or whoever wrote over it is told what it said. */
@OptIn(ExperimentalTestApi::class)
class TwoHandsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val deck = Deck(main = List(3) { CardId(900000001) }, side = List(3) { CardId(900000002) })

    @AfterTest
    fun ends() = scope.cancel()

    private suspend fun NeueHolders.tool(name: String, input: JsonObject): Part.ToolResult = ai.host.run(Part.ToolUse("t-$name", name, input))

    /** B1370: Ai's save of the open deck lay over the one a backup was just putting back; so did its putting another there. */
    @Test
    fun aiSavesNoDeckOverOneABackupIsPuttingBack() {
        val h = TestHolders.make(scope)
        val more = Deck(deck.main + deck.main.first(), deck.extra, deck.side)
        fun stored() = runBlocking { h.deps.deckRepository.byId("fox") }?.entry?.deck
        runBlocking { h.deps.deckRepository.save("fox", "Fox", deck, null) }
        runBlocking { h.builder.opened("fox") }
        h.builder.setCards(more)
        h.builder.puttingBack = true
        val saved = runBlocking { h.tool("save_deck", JsonObject(emptyMap())) }
        assertTrue(saved.isError && "“Fox” can be saved once that is done" in saved.content && "try save_deck again" in saved.content, saved.content)
        assertEquals(deck, stored())
        h.builder.puttingBack = false
        val after = runBlocking { h.tool("save_deck", JsonObject(emptyMap())) }
        assertFalse(after.isError, after.content)
        assertEquals(more, stored())
    }

    /** B1311: *Save* on an opponent's name and cards put the matchup's plans back as they were when the window was opened. */
    @Test
    fun anOpponentsNameSavedLeavesThePlansMadeMeanwhile() {
        val h = TestHolders.make(scope)
        val mine = Matchup(id = "m", name = "Lantern")
        fun plans() = runBlocking { SidingCodec.read(h.deps.deckRepository.byId("fox")?.extended) }
        runBlocking { h.deps.deckRepository.save("fox", "Fox", deck, SidingCodec.write(null, DeckSiding(listOf(mine)))) }
        runComposeUiTest {
            waitUntil(timeoutMillis = 10_000) { h.webs.loaded }
            h.webs.side("fox")
            setContent {
                NuTheme(NuLook.LIGHT) { Box(Modifier.size(1600.dp, 1000.dp)) { SidingPage(h.webs, h.builder, h.neue, 0, onSave = {}) } }
            }
            waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("Name and cards").fetchSemanticsNodes().isNotEmpty() }
            onAllNodesWithText("Name and cards")[0].performClick()
            waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("Edit opponent").fetchSemanticsNodes().isNotEmpty() }
            val planned = mine.withPlan(Turn.FIRST, SidePlan(out = listOf(CardId(900000001)), into = listOf(CardId(900000002)), note = "Ai's"))
            runOnIdle { h.webs.saveSiding("fox", DeckSiding(listOf(planned)), h.builder) }
            waitUntil(timeoutMillis = 10_000) { plans().matchups.single().first.note == "Ai's" }
            onAllNodesWithText("Save")[0].performClick()
            waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("Edit opponent").fetchSemanticsNodes().isEmpty() }
        }
        runBlocking { delay(300) }
        assertEquals("Ai's", plans().matchups.single().first.note)
    }

    /** B1312: Ai wrote a web's notes or an event's over what the person had written there, and nobody was told what they said. */
    @Test
    fun notesWrittenOverAreSaidInTheAnswer() = runBlocking {
        val h = TestHolders.make(scope)
        withTimeout(10_000) { while (!h.webs.loaded) delay(10) }
        h.prep.read()
        val web = h.webs.create("Regional")
        h.webs.setNotes(web.id, "Ring the hall")
        h.prep.putEvent(PrepEvent("ev", "Cup", "2026-12-30", notes = "Bring sleeves"))
        val forWeb = h.tool("set_web_notes", buildJsonObject { put("web_id", web.id); put("notes", "Forty tables") })
        val forEvent = h.tool("set_event", buildJsonObject { put("event_id", "ev"); put("notes", "Doors at nine") })
        assertEquals("Forty tables" to "Doors at nine", h.webs.library.byId(web.id)?.notes to h.prep.doc.event("ev")?.notes)
        assertTrue("Ring the hall" in forWeb.content, forWeb.content)
        assertTrue("Bring sleeves" in forEvent.content, forEvent.content)
        val again = h.tool("set_web_notes", buildJsonObject { put("web_id", web.id); put("name", "Regional two") })
        assertTrue("Forty tables" !in again.content, "nothing was written over: ${again.content}")
    }

    /** B1313: Ai's plan was worked out on the plans as they were before the library was asked, and what the person sided meanwhile went. */
    @Test
    fun aPlanOfAisLeavesTheOneMadeWhileItWasWorkedOut() {
        var asked = 0
        var meanwhile: (() -> Unit)? = null
        // The library asked a second time: the plans were read, and the opponent's name is.
        val slow = object : CoroutineDispatcher() {
            override fun dispatch(context: CoroutineContext, block: Runnable) = Dispatchers.IO.dispatch(context) {
                if (meanwhile != null && ++asked == 2) meanwhile!!.also { meanwhile = null }()
                block.run()
            }
        }
        val h = TestHolders.make(scope, library = slow)
        runBlocking {
            h.deps.deckRepository.save("fox", "Fox", deck)
            h.deps.deckRepository.save("reed", "Reed", deck)
            withTimeout(10_000) { while (!h.webs.loaded) delay(10) }
            h.webs.restore(WebLibrary(listOf(DeckWeb("w", "Field", entries = listOf(WebEntry("fox", mine = true), WebEntry("reed"))))))
            meanwhile = { h.webs.saveSiding("fox", DeckSiding(listOf(Matchup(id = "p", name = "The person's"))), h.builder) }
            val said = h.tool("set_siding_plan", buildJsonObject { put("deck_id", "fox"); put("against", "reed"); put("turn", "first"); put("why", "Ai's") })
            assertTrue(!said.isError, said.content)
            assertEquals(listOf("The person's", "Reed"), h.webs.plansOf("fox")?.matchups?.map { it.name })
        }
    }

    /** B1313, a third place: an event was read, its deck looked up, and what was typed in the event meanwhile written over with it. */
    @Test
    fun anEventTypedInWhileItsDeckIsLookedUpKeepsWhatWasTyped() {
        var meanwhile: (() -> Unit)? = null
        val slow = object : CoroutineDispatcher() {
            override fun dispatch(context: CoroutineContext, block: Runnable) = Dispatchers.IO.dispatch(context) {
                meanwhile.also { meanwhile = null }?.invoke()
                block.run()
            }
        }
        val h = TestHolders.make(scope, library = slow)
        runBlocking {
            h.deps.deckRepository.save("fox", "Fox", deck)
            withTimeout(10_000) { while (!h.webs.loaded) delay(10) }
            h.prep.read()
            h.prep.putEvent(PrepEvent("ev", "Cup", "2026-12-30", notes = "Bring sleeves"))
            meanwhile = { h.prep.putEvent(h.prep.doc.event("ev")!!.copy(notes = "Bring sleeves and dice", checkIn = "08:30")) }
            val said = h.tool("set_event", buildJsonObject { put("event_id", "ev"); put("deck_id", "fox") })
            assertTrue(!said.isError, said.content)
            assertTrue(meanwhile == null, "the person's hand came")
            assertEquals("Bring sleeves and dice" to "08:30", h.prep.doc.event("ev")!!.let { it.notes to it.checkIn }, said.content)
        }
    }

    /** B1313's other half: a change of Claude's is asked of what kai decided first, and was then laid over whatever the deck had become. */
    @Test
    fun aChangeOfClaudesNeverTakesBackWhatWasDoneAsItWasChecked() = runBlocking {
        val h = TestHolders.make(scope)
        withTimeout(10_000) { while (h.builder.index.cards.isEmpty()) delay(10) }
        val card = h.builder.index.cards.first { !it.isExtraDeck }
        val input = buildJsonObject {
            put("ops", buildJsonArray { add(buildJsonObject { put("op", "remove"); put("card", card.name); put("count", 1) }) })
        }
        val deck = Deck(main = List(3) { card.id }, side = deck.side)
        h.builder.adoptDeck(deck, "Fox")
        var id: String? = null
        h.builder.save(quiet = true) { id = it }
        withTimeout(10_000) { while (id == null) delay(10) }
        // What kai decided is a long read here, and the person's hand comes at one moment of it or another.
        val decided = ProposalPaths.of(id!!)
        val long = ProposalCodec.encode(ProposalBook(id!!, List(60_000) { Proposal("p-$it", id!!, "Lamps $it", why = "x".repeat(200)) }))
        try {
            h.ai.files.write(decided, long)
            for (at in listOf(5L, 40L, 120L, 250L)) {
                h.builder.setCards(deck)
                val person = scope.launch { delay(at); withContext(Dispatchers.Main) { h.builder.setCards(h.builder.deck.copy(side = emptyList())) } }
                val said = withContext(OperatorRun("here", "t-edit_deck")) { h.tool("edit_deck", input) }
                person.join()
                assertTrue("No card" !in said.content, said.content)
                assertEquals(emptyList(), h.builder.deck.side, "after $at ms, what the person took out stays out: ${said.content}")
            }
        } finally {
            h.ai.files.delete(decided)
        }
    }

    /** B1314: a skill open in Ai's brain, saved there, took away what Ai had made better in it since it was opened. */
    @Test
    fun aSkillSavedByHandNeverTakesAwayWhatAiWroteSince() = runBlocking {
        val h = TestHolders.make(scope)
        val path = "skills/two-hands-${System.nanoTime()}/SKILL.md"
        try {
            h.ai.files.write(path, "Look first\n")
            h.ai.files.write(path, "Look first, and twice\n")
            val refused = runCatching { h.ai.saveByHand(path, "Look first\n", "Look last\n") }.exceptionOrNull()
            assertEquals("Look first, and twice\n", h.ai.files.read(path))
            assertTrue("changed" in refused?.message.orEmpty(), "$refused")
            h.ai.saveByHand(path, "Look first, and twice\n", "Look last\n")
            assertEquals("Look last\n", h.ai.files.read(path))
        } finally {
            h.ai.files.file(path).parentFile.deleteRecursively()
        }
    }

    /** B1345: a rule put in the rubric on Shootout's page was put on the rubric as the page had last read it, and Ai's or the brain's went. */
    @Test
    fun aRuleAddedToTheRubricLeavesTheOneWrittenMeanwhile() = runBlocking {
        val h = TestHolders.make(scope)
        withTimeout(10_000) { while (h.builder.index.cards.isEmpty()) delay(10) }
        withContext(Dispatchers.Main) {
            val cards = h.builder.index.cards.filter { !it.isExtraDeck }.take(3)
            h.builder.adoptDeck(Deck(main = cards.flatMap { c -> List(3) { c.id } }), "Fox")
            var id: String? = null
            h.builder.save(quiet = true) { id = it }
            withTimeout(10_000) { while (id == null) delay(10) }
            val s = h.shootout
            s.prepare()
            withTimeout(10_000) { while (s.loading || s.bench == null) delay(10) }
            val file = Shootouts.reviewPath(s.rubricTarget()!!)
            try {
                h.ai.files.write(file, "# Rubric\n\n- Written in the brain\n- Another\n")
                s.addRubricEntry("The person's")
                withTimeout(10_000) { while ("The person's" !in h.ai.files.read(file).orEmpty()) delay(10) }
                assertTrue("Written in the brain" in h.ai.files.read(file)!!, h.ai.files.read(file))
                s.removeRubricEntry("Another")
                withTimeout(10_000) { while ("Another" in h.ai.files.read(file).orEmpty()) delay(10) }
                assertEquals(listOf("Written in the brain", "The person's"), AiMemory.parse(h.ai.files.read(file)!!).entries)
                withTimeout(10_000) { while (s.rubricText != h.ai.files.read(file)) delay(10) }

                // B1350: while an interview writes the same rubric, its review lists Ai's rule and none of the person's.
                s.interviewing = s.rubricTarget()
                h.ai.tuneBefore = h.ai.reviewSnapshot()
                h.ai.files.write(file, h.ai.files.read(file)!!.trimEnd() + "\n- Ai's own\n")
                s.addRubricEntry("Put in by hand")
                s.removeRubricEntry("Written in the brain")
                withTimeout(10_000) { while ("Written in the brain" in s.rubricText.orEmpty()) delay(10) }
                val changes = MemoryReview.diff(h.ai.tuneBefore!!, h.ai.reviewSnapshot())
                assertEquals(listOf(file), changes.map { it.path }, "$changes")
                assertTrue("Ai's own" in "$changes" && "by hand" !in "$changes" && "in the brain" !in "$changes", "$changes")
                // Of another matchup's rubric the interview's review says nothing, and it is given none of it.
                s.interviewing = s.rubricTarget()!!.copy(opponent = "somebody", opponentName = "Somebody")
                h.ai.tuneBefore = h.ai.reviewSnapshot()
                s.addRubricEntry("On this one alone")
                withTimeout(10_000) { while ("On this one alone" !in s.rubricText.orEmpty()) delay(10) }
                assertTrue(file !in h.ai.tuneBefore!!)
                h.ai.tuneBefore = null
            } finally {
                h.ai.files.delete(file)
            }
        }
    }

    /** B1346's other half: a check ended, the deck was looked up again, and the playbook as it was before that written back. */
    @Test
    fun aCheckLeavesTheLessonTaughtAsItEnds() {
        var left = 0
        var meanwhile: (() -> Unit)? = null
        val slow = object : CoroutineDispatcher() {
            override fun dispatch(context: CoroutineContext, block: Runnable) = Dispatchers.IO.dispatch(context) {
                if (meanwhile != null && --left == 0) meanwhile!!.also { meanwhile = null }()
                block.run()
            }
        }
        val h = TestHolders.make(scope, library = slow)
        val learn = AiLearn(h, h.ai)
        fun entry(title: String) = PlaybookEdits.Draft(
            kind = Play.Kind.PRINCIPLE, title = title, sources = listOf(Source("duel", "made-up")),
            body = "Hold the lamp until the other seat has shown what it holds, then light it.",
        )
        var checked = 0
        runBlocking {
            for (at in 1..4) {
                val deck = "reed-$at"
                try {
                    h.deps.deckRepository.save(deck, "Reed $at", this@TwoHandsTest.deck)
                    learn.keep(deck, listOf(entry("Checked once")))
                    // A principle is followed by no engine, so a check of it takes the proof it had away, which is a write.
                    val kept = learn.book(deck)!!
                    val old = kept.entries.single().let { it.copy(check = Check(Check.ENGINE, 1L, entry = LinePrint.of(it))) }
                    learn.save(kept.with(old))
                    left = at
                    meanwhile = { learn.keep(deck, listOf(entry("The person's lesson, on doors"))) }
                    val said = learn.check(deck, listOf(old.id))
                    if (meanwhile != null) break
                    checked++
                    val now = learn.book(deck)!!.entries
                    assertEquals(setOf("Checked once", "The person's lesson, on doors"), now.map { it.title }.toSet(), "at $at: ${said.content}")
                    assertEquals(null, now.first { it.id == old.id }.check, "at $at, it was a write: ${said.content}")
                } finally {
                    meanwhile = null
                    DeckLearning.paths(deck).forEach { h.ai.files.delete(it) }
                }
            }
        }
        assertTrue(checked >= 2, "the person's hand came $checked times")
    }

    /** B1346: Ai's entry was written over a lesson the person had put in the playbook while the library was asked for the names. */
    @Test
    fun anEntryOfAisLeavesTheLessonTaughtWhileItWasWritten() {
        var left = 0
        var meanwhile: (() -> Unit)? = null
        val slow = object : CoroutineDispatcher() {
            override fun dispatch(context: CoroutineContext, block: Runnable) = Dispatchers.IO.dispatch(context) {
                if (meanwhile != null && --left == 0) meanwhile!!.also { meanwhile = null }()
                block.run()
            }
        }
        val h = TestHolders.make(scope, library = slow)
        val learn = AiLearn(h, h.ai)
        fun entry(title: String) = PlaybookEdits.Draft(kind = Play.Kind.PRINCIPLE, title = title, body = "Hold the lamp until the other seat has shown what it holds, then light it.", sources = listOf(Source("duel", "made-up")))
        runBlocking {
            for (at in 1..6) {
                val deck = "fox-$at"
                h.deps.deckRepository.save(deck, "Fox $at", this@TwoHandsTest.deck)
                left = at
                var taught = false
                meanwhile = { learn.keep(deck, listOf(entry("The person's lesson"))); taught = learn.book(deck)?.entries?.size == 1 }
                val input = buildJsonObject {
                    put("op", "add")
                    put("entries", buildJsonArray { add(buildJsonObject { put("kind", "principle"); put("title", "Ai's own"); put("body", "Never spend the last lantern on a door that is already open.") }) })
                }
                val said = learn.run("playbook_write", input, deck, { emptyList() }, sourced = false)
                if (meanwhile != null) break
                assertTrue(taught && said?.isError == false, "at $at, taught $taught: ${said?.content}")
                assertEquals(setOf("The person's lesson", "Ai's own"), learn.book(deck)?.entries?.map { it.title }?.toSet(), "at $at")
            }
            for (at in 1..6) DeckLearning.paths("fox-$at").forEach { h.ai.files.delete(it) }
        }
    }
}
