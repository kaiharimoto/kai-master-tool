package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepApply
import com.kaiharimoto.mastertool.core.ai.swarm.keep.WaitFor
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.swarm.SwarmFiles
import java.io.File
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeout
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepGates
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperVerdict
import com.kaiharimoto.mastertool.core.ai.swarm.keep.UnitJob
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.neue.ai.crew.CrewRun
import com.kaiharimoto.neue.ai.playbookStored
import com.kaiharimoto.neue.ai.swarm.SwarmUnit
import com.kaiharimoto.neue.ai.swarm.Swarms
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import java.net.InetSocketAddress
import java.util.UUID
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** What Ai writes of siding and of an opponent, refused at every door it comes in by; and one entry that fails, refused alone. */
class SidingDoorsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun after() = scope.cancel()

    private val cards = listOf("Lantern Fox", "Quiet Reed", "Marsh Bell", "Elsewhere Heron")
        .mapIndexed { i, name -> Card(CardId(900_000_001 + i), name, "Effect Monster", "effect") }
    private fun of(i: Int, n: Int) = List(n) { cards[i].id }
    private val deck = Deck(of(0, 3) + of(1, 37), emptyList(), of(2, 3))

    private suspend fun NeueHolders.tool(name: String, input: String): Part.ToolResult =
        ai.host.run(Part.ToolUse("t-$name-" + System.nanoTime(), name, Json.parseToJsonElement(input).jsonObject))

    private fun holders() = TestHolders.make(scope, cards = cards).also { h -> runBlocking { h.deps.deckRepository.save("fox", "Fox", deck) } }

    /** B1391: what could be used of a wrong plan was saved over the one that was there. */
    @Test
    fun aPlanThatCannotBePlayedLeavesTheOneThatWasThere() = runBlocking {
        val h = holders()
        fun plan() = h.webs.plansOf("fox")!!.matchups.single().plan(Turn.FIRST)
        val good = h.tool("set_siding_plan", """{"deck_id":"fox","against":"Marsh","turn":"first","out":["2 Lantern Fox"],"in":["2 Marsh Bell"],"why":"Slow."}""")
        assertFalse(good.isError, good.content)
        val was = plan()
        assertEquals(2, was.into.size)
        for ((out, into) in listOf(
            """"Lantern Fox"""" to """"3 Marsh Bell"""", """"3 Lantern Fox","Elsewhere Heron"""" to """"3 Marsh Bell"""", """"4 Lantern Fox"""" to """"3 Marsh Bell"""",
            """"Nobody at all"""" to "", """"Lantern Fox"""" to """"Elsewhere Heron"""",
        )) {
            val said = h.tool("set_siding_plan", """{"deck_id":"fox","against":"Marsh","turn":"first","out":[$out],"in":[$into]}""")
            assertTrue(said.isError, "$out for $into: ${said.content}")
            assertEquals(was, plan(), "$out for $into")
        }
    }

    /** B1391: a guide's siding of three in and one out, none of them in the deck, was kept. */
    @Test
    fun aGuidesSidingIsHeldToItsDeck() = runBlocking {
        val h = holders()
        h.builder.opened("fox")
        suspend fun write(into: String) = h.tool("reader_guide", """{"action":"write_chapter","chapter":{"title":"Matchups","sections":[{"title":"Marsh","blocks":[{"type":"ledger","side":{"matchup":"Marsh","sideOut":["Lantern Fox"],"sideIn":[$into],"plan":"Slow them."}}]}]}}""")
        val wrong = write(""""Elsewhere Heron","Elsewhere Heron","Elsewhere Heron"""")
        assertTrue(wrong.isError && "Elsewhere Heron is not in the Side Deck" in wrong.content, wrong.content)
        val right = write(""""Marsh Bell"""")
        assertFalse(right.isError, right.content)
    }

    private fun entry(body: String, source: String = "a list, 3rd place", cards: String = """"Marsh Bell"""") =
        """{"op":"add","deck_id":"fox","entry":{"kind":"matchup","title":"Against them, ${body.length} $source ${cards.length}","body":"$body","against":"Marsh","cards":[$cards],"sources":[{"ref":"$source"}]}}"""

    private val asked = listOf(
        entry("""Slow them.\nGoing second, out: 1 Lantern Fox\nGoing second, in: 1 Marsh Bell""") to true,
        entry("""Slow them.\nGoing second, out: 1 Elsewhere Heron\nGoing second, in: 3 Marsh Bell""") to false,
        entry("Side out Lantern Fox, it is slow.") to false,
        entry("They open on their Bell.", source = "general knowledge") to false,
        entry("They side in the big ones.") to true,
    )

    /** B1391, B1393: the playbook, which a seminar and the panel write too, and not a night's work alone. */
    @Test
    fun aPlaybooksMatchupIsHeldToTheDeckWhoeverWritesIt() = runBlocking {
        val h = holders()
        for ((input, may) in asked + (entry("They open slow.", cards = """"Marsh Nobody"""") to true)) h.tool("playbook_write", input).let { assertEquals(may, !it.isError, "$input\n${it.content}") }
        assertEquals(3, h.ai.playbookStored("fox")!!.entries.size)
    }

    private fun begun(h: NeueHolders): Campaign {
        h.neue.update { it.copy(ai = it.ai.copy(heavySwarm = true)) }
        val c = Campaign(id = "c-" + UUID.randomUUID().toString().take(8), name = "Test", deck = "fox", made = 1, desk = h.swarm.campaigns.deskId).sanitised()
        h.swarm.campaigns.save(c)
        h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, 1, CampaignKinds.MADE) }
        return c
    }

    @Test
    fun aUnitHearsOfItWhileItCanStillMendIt() = runBlocking {
        val h = holders()
        val c = begun(h)
        val crew = Swarms.PREFIX + "fox"
        val draft = Draft("u1", campaign = c.id, unit = "u1", resource = "playbook:fox", deck = "fox")
        h.swarm.saveDraft(draft)
        h.ai.crews.begin(crew, h.swarm.unitProfile("fox"))
        h.swarm.units[crew] = SwarmUnit(c.id, "u1", "fox", crew, "brief", draft, h.swarm::saveDraft) { x -> h.swarm.draft(x.campaign, x.id) }
        try {
            for ((input, may) in asked + (entry("They open slow.", cards = """"Marsh Nobody"""") to false)) {
                val said = withContext(CrewRun(crew, "t1", Roles.WORKER, AiSession.MODE_CHAT)) { h.tool("playbook_write", input) }
                assertEquals(may, !said.isError, "$input\n${said.content}")
            }
            assertEquals(2, h.swarm.draft(c.id, "u1")!!.ops.size)
        } finally {
            h.swarm.units.remove(crew)
            h.ai.crews.stop(crew)
        }
    }

    private fun principle(i: Int, body: String = "Keep the Bell for their starter, reason $i.") =
        DraftCodec.add(Play(id = "principle-$i", kind = Play.Kind.PRINCIPLE, title = "Hold $i", body = body, sources = listOf(Source("course $i"))))

    /** B1394: five entries that passed were thrown away with the sixth; and the app closing half way does not do it twice. */
    @Test
    fun oneEntryThatFailsIsRefusedAlone() = runBlocking {
        val h = holders()
        val c = begun(h)
        val ops = (1..5).map { principle(it) }
        val bad = principle(6, body = "")
        val whole = Draft("d1", campaign = c.id, unit = "u1", resource = "playbook:fox", deck = "fox", state = DraftState.WAITING, ops = ops + bad)
        h.swarm.saveDraft(whole)
        h.swarm.judge(c.id, "d1")
        fun held() {
            val rest = assertNotNull(h.swarm.draft(c.id, "d1"))
            assertEquals(ops, rest.ops)
            assertTrue(rest.state !in DraftState.SETTLED, "it goes on: ${rest.state}")
            val refused = assertNotNull(h.swarm.draft(c.id, "d1-refused"))
            assertEquals(listOf(bad) to DraftState.REFUSED, refused.ops to refused.state)
            val said = h.swarm.journal(c.id).filter { it.draft == refused.id }
            assertEquals(listOf(JournalOutcome.REFUSED), said.map { it.outcome })
            assertEquals(refused.entry, said.single().n)
        }
        held()
        // As the app closing before the rest was saved leaves it.
        h.swarm.saveDraft(whole)
        h.swarm.judge(c.id, "d1")
        held()
        assertNull(h.swarm.draft(c.id, "d1-refused-2"))
    }

    /** An advisor on this computer that holds whatever it is shown, and what it was shown. */
    private class Advisor : AutoCloseable {
        val asked = CopyOnWriteArrayList<String>()
        private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/") { ex ->
                val body = ex.requestBody.readBytes().decodeToString()
                fun part(delta: String, finish: String) = "data: {\"choices\":[{\"index\":0,\"delta\":$delta,\"finish_reason\":null}]}\n\n" +
                    "data: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"$finish\"}],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":2}}\n\ndata: [DONE]\n\n"
                val said = if ("\"tool_call_id\"" in body) part("{\"content\":\"Done.\"}", "stop") else {
                    asked += body
                    val verdict = """{"draft":"${Regex("# Draft ([^\\\\ ]+)").find(body)!!.groupValues[1]}","verdict":"hold","sure":4,"reasons":["Made-up words."]}"""
                    part("{\"tool_calls\":[{\"index\":0,\"id\":\"k1\",\"type\":\"function\",\"function\":{\"name\":\"${KeeperVerdict.TOOL}\",\"arguments\":${JsonPrimitive(verdict)}}}]}", "tool_calls")
                }
                ex.responseHeaders.add("Content-Type", "text/event-stream")
                ex.sendResponseHeaders(200, 0)
                ex.responseBody.bufferedWriter().use { it.write(said) }
            }
            start()
        }
        val connection = AiConnection("m", "custom", model = "scripted", baseUrl = "http://127.0.0.1:${server.address.port}/v1")
        override fun close() = server.stop(0)
    }

    private fun matchup(id: String, c: Campaign, body: String, source: String) = Draft(
        id, campaign = c.id, unit = "u1", resource = "playbook:fox", deck = "fox", state = DraftState.WAITING, unitKind = "opponent-read", against = "foe",
        ops = listOf(DraftCodec.add(Play("matchup-1", Play.Kind.MATCHUP, "Against Made Foe", "They open slow, so keep the Bell for their second monster.$body", cards = listOf("Lantern Fox"), against = "Made Foe", sources = listOf(Source(source))))),
    )

    /** B1391 to B1393 as the desk has them: the gates are handed the deck itself, and the advisor is told the job the unit had. */
    @Test
    fun theDesksGatesHoldAMatchupToItsDeckAndTheAdvisorHearsItsJob() = runBlocking {
        Advisor().use { advisor ->
            val h = holders()
            h.deps.deckRepository.save("foe", "Made Foe", deck)
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(advisor.connection), active = "m")) }
            val c = begun(h)
            for ((d, gate) in listOf(
                matchup("d-siding", c, "\nGoing first, out: 4 Lantern Fox\nGoing first, in: 3 Marsh Bell", "their deck in the web") to KeepGates.G12,
                matchup("d-general", c, "", "general knowledge, 2026-12-28") to KeepGates.G13,
            )) {
                h.swarm.saveDraft(d)
                val said = h.swarm.judge(c.id, d.id)
                assertTrue(said.startsWith("Refused by $gate"), said)
                assertEquals(DraftState.REFUSED, h.swarm.draft(c.id, d.id)!!.state)
            }
            assertTrue(advisor.asked.isEmpty(), "no advisor was asked")
            val good = matchup("d-read", c, "\nGoing first, out: 3 Lantern Fox\nGoing first, in: 3 Marsh Bell", "their deck in the web")
            h.swarm.saveDraft(good)
            h.swarm.judge(c.id, good.id)
            assertEquals(DraftState.HELD, h.swarm.draft(c.id, good.id)!!.state)
            val brief = advisor.asked.single()
            assertTrue(UnitJob.words("opponent-read", "Made Foe") in brief && UnitJob.words("") !in brief, brief.take(3_000))
            assertTrue("3 Lantern Fox, 37 Quiet Reed" in brief, "the deck's list")
        }
    }

    /** The app as it opens: the deck is there, and no card has been read. */
    private fun unread() = TestHolders.make(scope, cards = emptyList()).also { h -> runBlocking { h.deps.deckRepository.save("fox", "Fox", deck) } }

    /** A deck of this test alone: the tests share one folder. */
    private suspend fun ownDeck(h: NeueHolders) = ("fox-" + UUID.randomUUID().toString().take(8)).also { h.deps.deckRepository.save(it, "Fox", deck) }

    /** Before the cards are read no name can be told from a card's: a right plan is asked for again, and none of it called wrong. */
    @Test
    fun beforeTheCardsAreReadAPlanIsAskedForAgain() = runBlocking {
        val h = unread()
        val own = ownDeck(h)
        h.builder.opened(own)
        val asked = listOf(
            "set_siding_plan" to """{"deck_id":"$own","against":"Marsh","turn":"first","out":["2 Lantern Fox"],"in":["2 Marsh Bell"],"why":"Slow."}""",
            "reader_guide" to """{"action":"write_chapter","chapter":{"title":"Matchups","sections":[{"title":"Marsh","blocks":[{"type":"ledger","side":{"matchup":"Marsh","sideOut":["Lantern Fox"],"sideIn":["Marsh Bell"],"plan":"Slow them."}}]}]}}""",
            "playbook_write" to entry("""Slow them.\nGoing second, out: 1 Lantern Fox\nGoing second, in: 1 Marsh Bell""").replace("\"fox\"", "\"$own\""),
        )
        for ((tool, input) in asked) {
            val said = h.tool(tool, input)
            assertTrue(said.isError && "try again in a moment" in said.content, "$tool: ${said.content}")
            for (wrong in listOf("no card is called", "not cards", "cannot be played", "get_deck")) assertFalse(wrong in said.content, "$tool: ${said.content}")
        }
        assertTrue(h.webs.plansOf(own)?.matchups.orEmpty().isEmpty())
        h.builder.adoptIndex(CardIndex.build(cards))
        for ((tool, input) in asked) h.tool(tool, input).let { assertFalse(it.isError, "$tool: ${it.content}") }
    }

    /**
     * A draft that waited for its advisor over a restart met the gates before the cards were read, and a right plan was refused for
     * good. It waits, and is judged by itself once they are there: nobody starts the app again, nor presses anything.
     */
    @Test
    fun aDraftIsJudgedOnceTheCardsAreRead() = runBlocking {
        Advisor().use { advisor ->
            val h = unread()
            val own = ownDeck(h)
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(advisor.connection), active = "m")) }
            val right = "\nGoing first, out: 3 Lantern Fox\nGoing first, in: 3 Marsh Bell"
            val c = begun(h)
            val d = matchup("d-now", c, right, "their deck in the web")
            h.swarm.saveDraft(d)
            assertTrue("still reading its cards" in h.swarm.judge(c.id, d.id))
            assertEquals(DraftState.WAITING, h.swarm.draft(c.id, d.id)!!.state)
            assertNull(h.swarm.draft(c.id, "d-now-refused"))
            // The person's own Keep of one held is no gate's refusal either.
            h.swarm.saveDraft(d.copy(id = "d-held", state = DraftState.HELD))
            SwarmFiles.append(File(h.ai.files.root, SwarmPaths.journal(c.id)), KeepJournal.line(JournalEntry(90, 5, c.id, "d-held", deck = "fox", outcome = JournalOutcome.HELD, by = DecidedBy())))
            val mine = h.swarm.reverse(c.id, 90, JournalOutcome.KEPT, DecidedBy.DESK, "this one")
            assertTrue(mine.startsWith("Not kept") && "Try again in a moment" in mine, mine)

            // As the app finds it again: it waited for its advisor since long ago.
            val hand = h.swarm.handCampaign(own)
            h.swarm.saveDraft(d.copy(id = "d-hand", campaign = hand, deck = own, resource = "playbook:$own", state = DraftState.AWAITING_KEEPER, waitFor = WaitFor.READ, waitedAt = 5))
            h.swarm.judgeHandWaiting()
            delay(500)
            assertEquals(DraftState.AWAITING_KEEPER, h.swarm.draft(hand, "d-hand")!!.state)
            assertTrue(advisor.asked.isEmpty(), "nobody was asked")
            h.builder.adoptIndex(CardIndex.build(cards))
            withTimeout(20_000) { while (h.swarm.draft(hand, "d-hand")!!.state != DraftState.HELD) delay(20) }
            assertEquals(1, advisor.asked.size, "its advisor, once")
            assertTrue(h.swarm.readyAgain(h.swarm.draft(c.id, d.id)!!), "the campaign's own is looked at by its next step")
        }
    }

    /** A Keep that landed as the app ended is checked by its cards: before they are read it is neither taken out nor refused. */
    @Test
    fun aLinesKeepWaitsForTheCards() = runBlocking {
        val h = unread()
        val own = ownDeck(h)
        val c = begun(h).copy(deck = own).also(h.swarm.campaigns::save)
        val line = Play(id = "line-1", kind = Play.Kind.LINE, title = "A line", body = "It opens.", needs = listOf("Lantern Fox"), sources = listOf(Source("course 1")))
        val d = Draft("d-line", campaign = c.id, unit = "u1", resource = "playbook:$own", deck = own, state = DraftState.WAITING, ops = listOf(DraftCodec.add(line)))
        val applied = KeepApply.apply(Playbook(own), d, 5L).getOrThrow()
        AiLearn(h = h, ai = h.ai).save(applied.book)
        val intent = JournalEntry(90, 5, c.id, d.id, deck = own, outcome = JournalOutcome.WAITING, reasons = listOf(KeepJournal.KEEPING, "Made up."), by = DecidedBy(), undo = applied.undo, items = applied.items)
        SwarmFiles.append(File(h.ai.files.root, SwarmPaths.journal(c.id)), KeepJournal.line(intent))
        h.swarm.saveDraft(d.copy(decided = intent.copy(outcome = JournalOutcome.KEPT)))
        val said = h.swarm.judge(c.id, d.id)
        assertTrue("still reading its cards" in said, said)
        val waits = h.swarm.draft(c.id, d.id)!!
        assertEquals(DraftState.WAITING, waits.state)
        assertNotNull(waits.decided)
        assertEquals(1, h.ai.playbookStored(own)!!.entries.size)
    }
}
