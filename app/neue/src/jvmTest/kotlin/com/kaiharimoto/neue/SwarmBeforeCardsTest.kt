package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.Failover
import com.kaiharimoto.mastertool.core.ai.swarm.RouteStep
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.swarm.SwarmScheduler
import java.util.UUID
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.job
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A campaign taken up at launch looks at its deck before the app has read its cards: nothing it writes then outlives that moment. */
class SwarmBeforeCardsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val cards = listOf("Lantern Fox", "Quiet Reed").mapIndexed { i, name -> Card(CardId(900_000_001 + i), name, "Normal Monster", "normal", alternateIds = listOf(CardId(900_000_011 + i))) }
    private val index = CardIndex.build(cards)

    private fun NeueHolders.cards(now: CardIndex) {
        builder.javaClass.getDeclaredMethod("setIndex", CardIndex::class.java).apply { isAccessible = true }.invoke(builder, now)
    }

    private suspend fun night(checked: Boolean): Pair<NeueHolders, Campaign> {
        val h = TestHolders.make(scope, cards = emptyList())
        val id = "night-" + UUID.randomUUID().toString().take(8)
        val deck = Deck(List(3) { CardId(900_000_011) } + List(37) { cards[1].id }, emptyList(), emptyList())
        h.deps.deckRepository.save(id, "Fox", deck)
        val lines = List(6) { i ->
            val line = Play(id = "line-$i", kind = Play.Kind.LINE, title = "Line $i", body = "It opens.", needs = listOf("Lantern Fox"), steps = listOf(Step("Lantern Fox", "Normal Summon it", "It is on the field")), endBoard = "Lantern Fox", sources = listOf(Source("course 1")), confidence = Play.Confidence.VERIFIED)
            if (checked) line.copy(check = Check(Check.ENGINE, at = 5, entry = LinePrint.of(line), deck = Ledger.fingerprint(deck, index::byId))) else line.copy(confidence = Play.Confidence.STATED)
        }
        AiLearn(h, h.ai).save(Playbook(id, lines, next = 7))
        val conn = AiConnection("m", "custom", label = "The m one", model = "scripted", baseUrl = "http://127.0.0.1:9/v1")
        h.neue.update { it.copy(ai = it.ai.copy(enabled = true, heavySwarm = true, connections = listOf(conn), active = "m")) }
        h.builder.load(id)
        withTimeout(5_000) { while (h.builder.deckId != id) delay(10) }
        val c = Campaign(id = "c-" + UUID.randomUUID().toString().take(8), name = "Night", deck = id, made = 1, desk = h.swarm.campaigns.deskId, profile = h.swarm.unitProfile(id), failover = listOf("worker", "keeper").associateWith { listOf(RouteStep("m")) }).sanitised()
        h.swarm.campaigns.save(c)
        h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, n.toLong(), CampaignKinds.MADE) }
        return h to c
    }

    /** Rated then, every checked line of a deck with another printing in it reads as unchecked, and a rating rises only on a newer reading. */
    @Test
    fun aRatingIsNotLoweredForGood() = runBlocking<Unit> {
        val (h, c) = night(checked = true)
        val s = SwarmScheduler(h.swarm, h.ai)
        val parts = s.parts(c)
        h.cards(index)
        val before = s.rate(c, parts).getValue("lines")
        h.cards(CardIndex.EMPTY)
        h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.CYCLE_BEGAN, cycle = 1) }
        val work = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        h.swarm.campaigns.tick(work, c.copy(quiet = null), h.swarm.campaigns.view(c.id))
        work.coroutineContext.job.cancelAndJoin()
        delay(5)
        h.cards(index)
        val after = s.rate(c, parts).getValue("lines")
        assertEquals(before.point to before.low, after.point to after.low)
    }

    /** A check that cannot run is not begun at every look, all night on a computer that never gets its cards. */
    @Test
    fun aCheckIsNotBegunOverAndOver() = runBlocking<Unit> {
        val (h, c) = night(checked = false)
        @Suppress("UNCHECKED_CAST")
        val outs = h.swarm.campaigns.let { it.javaClass.getDeclaredField("outUntil").apply { isAccessible = true }.get(it) as MutableMap<String, Any> }
        val of = Class.forName(h.swarm.campaigns.javaClass.name + "\$OutFor").declaredConstructors.first { it.parameterCount == 2 }.apply { isAccessible = true }
        outs["m"] = of.newInstance(System.currentTimeMillis() + 3_600_000, Failover.Out.LIMIT)
        suspend fun looks(n: Int) = repeat(n) {
            val work = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            h.swarm.campaigns.tick(work, c, h.swarm.campaigns.view(c.id))
            withTimeout(60_000) { while (work.coroutineContext.job.children.any { it.isActive }) delay(20) }
            work.coroutineContext.job.cancelAndJoin()
        }
        fun checks() = h.swarm.campaigns.log(c.id).filter { it.kind == CampaignKinds.UNIT_ENDED && it.unitKind == SwarmScheduler.CHECK }
        looks(20)
        val none = checks()
        h.cards(index)
        looks(20)
        val then = checks().drop(none.size)
        assertTrue(then.any { it.why == "checked 5 lines" }, "the lines are checked once the cards are there: ${then.map { it.why }}")
        assertTrue(none.size <= 3, "${none.size} checks begun in 20 looks")
    }
}
