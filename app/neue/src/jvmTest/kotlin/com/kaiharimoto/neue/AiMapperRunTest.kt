package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.duel.effects.Area
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.CardType
import com.kaiharimoto.mastertool.core.duel.effects.Effect
import com.kaiharimoto.mastertool.core.duel.effects.Filter
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxPaths
import com.kaiharimoto.mastertool.core.duel.effects.Kind
import com.kaiharimoto.mastertool.core.duel.effects.Op
import com.kaiharimoto.mastertool.core.duel.effects.Pick
import com.kaiharimoto.mastertool.core.duel.effects.Rel
import com.kaiharimoto.mastertool.core.duel.effects.Spot
import com.kaiharimoto.mastertool.core.duel.effects.Step
import com.kaiharimoto.mastertool.core.duel.effects.Where
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPaths
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** What Ai is told of a run it asked the Mapper for is that run's (B432): another deck opened on the page meanwhile, or not. */
class AiMapperRunTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private fun monster(id: Int, name: String, frame: String, type: String) =
        Card(CardId(id), name, type, frame, race = "Aqua", attribute = Attribute.WATER, atk = 1000, def = 1000, level = 3)

    /** Pond Caller: Special Summon 1 "Pond" monster from your Deck. */
    private val caller = CardScript(
        CALLER, name = "Pond Caller",
        effects = listOf(
            Effect(
                "e1", "Call", Kind.ACTIVATION, from = setOf(Where.HAND, Where.SPELL_ZONE),
                does = listOf(Step(Op.SpecialSummon(Pick(from = listOf(Spot(Rel.YOU, Area.DECK)), where = Filter.All(listOf(Filter.NameHas("Pond"), Filter.Kind(CardType.MONSTER))))))),
            ),
        ),
    )

    private suspend fun NeueHolders.map(hands: Int) = withTimeout(60_000) { ai.host.run(Part.ToolUse("m-$hands", "mapper_map", buildJsonObject { put("hands", hands) })) }

    @Test
    fun aRunIsToldAsItsOwnWhicheverDeckThePageShowsByThen() = runBlocking {
        val h = TestHolders.make(scope)
        h.builder.adoptIndex(CardIndex.build(listOf(monster(FROG, "Pond Frog", "normal", "Normal Monster"), Card(CardId(CALLER), "Pond Caller", "Spell Card", "spell", race = "Normal"), monster(STONE, "Dry Stone", "effect", "Effect Monster"))))
        val effects = File(Platform.dataDir, FxPaths.FOLDER)
        val script = File(effects, FxPaths.json(CALLER)).apply { parentFile.mkdirs(); writeText(FxCodec.encode(caller)) }
        val cards = Deck(main = List(3) { CardId(FROG) } + List(3) { CardId(CALLER) } + List(34) { CardId(STONE) })
        try {
            for (id in listOf("pond-run", "other-run")) {
                File(effects, MapperPaths.deck(id)).deleteRecursively()
                h.deps.deckRepository.save(id, id, cards)
            }
            val opened = h.ai.host.run(Part.ToolUse("o", "open_deck", buildJsonObject { put("deck_id", "pond-run") }))
            assertFalse(opened.isError, opened.content)
            val first = h.map(7)
            assertFalse(first.isError, first.content)
            // The other deck has a run of its own, kept before.
            val theirs = File(effects, MapperPaths.run("other-run", true)).apply { parentFile.mkdirs() }
            File(effects, MapperPaths.run("pond-run", true)).copyTo(theirs)
            val told = coroutineScope {
                val call = async(Dispatchers.Default) { h.map(12) }
                withTimeout(20_000) { while (!h.mapper.busy) delay(1) }
                withContext(Dispatchers.Main) { h.mapper.open("other-run") }?.join()
                call.await()
            }
            assertTrue(!told.isError && "Mapped 12 dealt hands" in told.summary, "${told.summary}: ${told.content}")
        } finally {
            script.delete()
            for (id in listOf("pond-run", "other-run")) File(effects, MapperPaths.deck(id)).deleteRecursively()
        }
    }

    private companion object {
        const val FROG = 900_000_661
        const val CALLER = 900_000_662
        const val STONE = 900_000_663
    }
}
