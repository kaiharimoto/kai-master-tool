package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.trace.RunTracer
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.mapper.BoardPreset
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import com.kaiharimoto.neue.effects.newRequestId
import com.kaiharimoto.neue.lounge.LoungeHost
import com.kaiharimoto.neue.mapper.Mappers
import java.nio.file.Files
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject

/** What is kept under its moment, two and more of it in one millisecond: none takes another's place (B1269 to B1271). */
class KeptAtOnceTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private suspend fun app(deck: String): NeueHolders {
        val h = TestHolders.make(scope, fill = { decks, _ -> decks.saveImported(deck, "Lantern Parade", YdkDocument(Deck(main = List(40) { CardId(1) }))) })
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) }
            h.builder.load(deck)
        }
        withTimeout(20_000) { while (h.builder.deckId != deck) delay(20) }
        return h
    }

    /** [inputs] asked of [tool] as a crew's agents ask, all at once. */
    private suspend fun NeueHolders.ask(tool: String, inputs: List<String>) = withContext(Dispatchers.Main) {
        inputs.mapIndexed { i, input -> async { ai.host.run(Part.ToolUse("k$i", tool, Json.parseToJsonElement(input).jsonObject)) } }.awaitAll()
            .onEach { assertFalse(it.isError, it.content) }
    }

    private val names = List(24) { "Line $it" }

    @Test
    fun everyComboAndTargetAiKeepsIsThere() = runBlocking {
        val deck = "deck-at-once"
        val h = app(deck)
        val said = h.ask("duel_combo", names.map { """{"action":"save","deck_id":"$deck","name":"$it","steps":["d"]}""" })
        val kept = h.duel.combos(deck).combos
        assertEquals(names.toSet() to names.size, kept.map { it.name }.toSet() to kept.map { it.id }.toSet().size)
        for ((name, answer) in names zip said) assertEquals(name, kept.single { "(id ${it.id})" in answer.content }.name)
        // A combo changed is still the one it was.
        h.ask("duel_combo", listOf("""{"action":"save","deck_id":"$deck","name":"Changed","steps":["d"],"combo_id":"${kept[0].id}"}"""))
        assertEquals(names.size to "Changed", h.duel.combos(deck).combos.let { all -> all.size to all.single { it.id == kept[0].id }.name })

        h.ask("fx_target", names.map { """{"deck_id":"$deck","name":"$it","all":[{"t":"interruptions","n":1}]}""" })
        val targets = h.effects.goldfish(deck).targets
        assertEquals(names.toSet() to names.size, targets.map { it.name }.toSet() to targets.map { it.id }.toSet().size)
    }

    @Test
    fun aRulingForgottenLeavesTheOthers() = runBlocking {
        val h = app("deck-ruled")
        val made = withContext(Dispatchers.Main) { names.map { h.duel.keepRuling(null, null, it) } }
        h.duel.rulingsSettled()
        withContext(Dispatchers.Main) {
            assertEquals(names, h.duel.rulings.rulings.filter { r -> made.any { it.id == r.id } }.map { it.text })
            h.duel.forgetRuling(made[3].id)
            assertEquals(names - names[3], h.duel.rulings.rulings.filter { it.text in names }.map { it.text })
            made.forEach { h.duel.forgetRuling(it.id) }
        }
        h.duel.rulingsSettled()
    }

    @Test
    fun everyPresetOfAisIsKeptAndEveryOfferIsItsOwn() = runBlocking {
        val m = Mappers(Files.createTempDirectory("at-once").toFile())
        withContext(Dispatchers.Main) { m.open("pond") }?.join()
        withTimeout(20_000) { while (!withContext(Dispatchers.Main) { m.loaded }) delay(10) }
        withContext(Dispatchers.Main) { names.map { m.putAiPreset(BoardPreset(name = it, weights = mapOf("negates" to 1.0))) } }.forEach { it?.join() }
        assertEquals(names, m.presets.presets.map { it.name })
        assertEquals(500, List(500) { newRequestId() }.toSet().size)
    }

    /** Agents begun together are all of the crew's one conversation: one that ends leaves the others' spend counted. */
    @Test
    fun runsBegunAtOnceAreEachCounted() = runBlocking {
        val traces = app("deck-traced").ai.traces
        val now = System.currentTimeMillis()
        val ids = List(3) { traces.idOf("crew-at-once", now) } + traces.idOf("another", now) + traces.idOf("crew-at-once", now + 1)
        assertEquals(listOf("crew-at-once-$now", "crew-at-once-$now-2", "crew-at-once-$now-3", "another-$now", "crew-at-once-${now + 1}"), ids)
        assertEquals("crew-at-once-$now-4", traces.idOf("crew-at-once", now), "a moment read on another thread before a later one")
        val tracers = ids.map { id -> RunTracer(id, "crew-at-once", "agent:scout", "anthropic", "m", now).also { traces.begun(id, it) } }
        traces.keep(tracers[0].live())
        withTimeout(20_000) { while (traces.read().none { it.id == ids[0] }) delay(10) }
        assertEquals(ids.toSet(), traces.readKnown(7).getOrThrow().filter { it.session == "crew-at-once" }.map { it.id }.toSet())
        tracers.drop(1).forEach { traces.keep(it.live()) }
    }

    private val catalog = DuelCatalog { code -> DuelCardInfo("Card $code", CardKind.MONSTER) }

    @Test
    fun roomsDealtAtOnceAreEachKept() = runBlocking {
        val kept = CopyOnWriteArrayList<DuelGame>()
        val moment = 1_700_000_000_000L
        val list = "#main\n" + List(40) { 1001 }.joinToString("\n") + "\n#extra\n!side\n"
        withContext(Dispatchers.Main) {
            val host = LoungeHost(Files.createTempDirectory("lounge-at-once").toFile(), catalog = { catalog }, keep = { _, g -> kept += g }, now = { moment })
            for (room in listOf("Den", "Loft")) {
                val decks = ArrayList<String>()
                val two = List(2) { host.open(out = { w -> if (w is LoungeWire.Deck) decks += w.id }) }
                two.forEachIndexed { i, s -> s.hear(LoungeWire.Hi(nick = "$room $i")) }
                two[0].hear(LoungeWire.Create(room))
                val id = host.lounge.rooms.single { it.name == room }.id
                two[1].hear(LoungeWire.Enter(id))
                two.forEachIndexed { i, s -> s.hear(LoungeWire.Sit(i)); s.hear(LoungeWire.DeckSave(null, "Mine", list)); s.hear(LoungeWire.Ready(decks[i])) }
                two[0].hear(LoungeWire.Table(Wire.Intent(1, listOf(DuelAction.Chat(0, "well met")))))
            }
            host.shutdown()
        }
        assertEquals(setOf("lounge-$moment", "lounge-${moment + 1}"), kept.map { it.header.id }.toSet())
        assertEquals(2, kept.size)
    }

    /** The Lounge closed keeps every room's game at once. */
    @Test
    fun replaysKeptAtOnceAreEachAFile() = runBlocking {
        val h = app("deck-replayed")
        val mine = names.map { "At once $it" }
        val game = DuelGame.start(DuelHeader("d1", 3, listOf(SeatSetup("Sam", List(40) { 1 }), SeatSetup("Far", List(40) { 2 }))))
        withContext(Dispatchers.Main) { mine.forEach { h.duel.replayer.keepReplay(it, game) } }
        withTimeout(20_000) {
            // Read again: a list read before the last was written may be the last shown.
            while (withContext(Dispatchers.Main) { h.duel.replays.count { it.name in mine } } < mine.size) {
                withContext(Dispatchers.Main) { h.duel.loadReplays() }
                delay(100)
            }
        }
    }
}
