package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelBattle
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/**
 * Two monsters of equal ATK both go at the person's own table, whoever attacked and whoever settles it: the app's Search, Ai
 * by the moves it types, the person's press and the person's line. A match between two seats of Ai's destroys the attacker
 * alone (B1069).
 */
class EqualAtkTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private suspend fun <T> main(what: () -> T): T = withContext(Dispatchers.Main) { what() }

    /** The attack of [by]'s monster on one of equal ATK declared; the attacker and its target. */
    private suspend fun fight(by: Int): Pair<NeueHolders, Pair<Int, Int>> {
        val h = TestHolders.make(scope, cards = FxRef.cards)
        withTimeout(20_000) { while (h.builder.index.size == 0) delay(20) }
        return main {
            h.neue.update(persist = false) { it.copy(ai = it.ai.copy(enabled = true), duel = it.duel.copy(aiSeat = 1, aiPlays = false, aiPlayer = DuelPrefs.SEARCH, aiStrength = "fast", aiPace = 0, openingRoll = false)) }
            val d = h.duel
            d.useIndex(h.builder.index)
            d.start(DuelHeader("equal", 5, Bench.decks.take(2).mapIndexed { i, x -> SeatSetup("Seat ${i + 1}", x.main, x.extra) }))
            for (seat in if (by == 1) listOf(0) else listOf(0, 1)) assertTrue(d.act(listOf(DuelAction.EndTurn), seat), "${d.problem}")
            val s = d.game!!.state
            val atk = FxRef.cards.associate { it.id.value to (it.atk ?: 0) }
            fun of(seat: Int) = s.cards.values.filter { it.owner == seat && it.uid !in s.seats[seat].extra && (atk[it.code] ?: 0) > 0 }
            val (mine, theirs) = of(by).firstNotNullOf { a -> of(1 - by).firstOrNull { atk[it.code] == atk[a.code] }?.let { a.uid to it.uid } }
            for ((uid, seat) in listOf(mine to by, theirs to 1 - by)) {
                assertTrue(d.act(listOf(DuelAction.Move(uid, Place.Zone(seat, ZoneKind.MONSTER, 2), CardPosition.FACE_UP_ATK)), seat), "${d.problem}")
            }
            assertTrue(d.act(listOf(DuelAction.Phase(DuelPhase.BATTLE)), by), "${d.problem}")
            assertTrue(d.act(listOf(DuelAction.Attack(by, mine, theirs)), by), "${d.problem}")
            h to (mine to theirs)
        }
    }

    private suspend fun bothGone(h: NeueHolders, fought: Pair<Int, Int>, who: String) = main {
        for (uid in fought.toList()) assertEquals(PileKind.GY, (h.duel.game!!.state.placeOf(uid) as? Place.Pile)?.kind, "$who: $uid, ${h.duel.problem}")
    }

    @Test
    fun whenTheSearchAttacked() = runBlocking {
        val (h, fought) = fight(by = 1)
        main { h.searchSeat.poke(force = true) }
        withTimeout(60_000) { while (main { h.duel.game!!.state.placeOf(fought.first) is Place.Zone || h.searchSeat.thinking }) delay(20) }
        bothGone(h, fought, "the search attacked")
    }

    @Test
    fun whenThePersonAttacked() = runBlocking {
        val (h, fought) = fight(by = 0)
        // The chip's press, as `BattleChip` makes it.
        main { h.duel.act(DuelBattle.actions(h.duel.game!!.state, DuelBattle.pending(h.duel.game!!, h.duel.catalog)!!), h.duel.bottom) }
        bothGone(h, fought, "by a press")
        val (typed, too) = fight(by = 0)
        main { typed.duel.run("g m3; g om3") }
        bothGone(typed, too, "by a line")
    }

    @Test
    fun whicheverAiNamesFirst() = runBlocking {
        for (ops in listOf(listOf("g m3; g om3"), listOf("g m3", "g om3"), listOf("g om3", "g m3"))) for (by in listOf(1, 0)) {
            val (h, fought) = fight(by)
            val said = h.ai.host.run(Part.ToolUse("t", "duel_act", buildJsonObject { putJsonArray("ops") { ops.forEach { add(JsonPrimitive(it)) } }; put("pace_ms", 0) }))
            bothGone(h, fought, "$ops, seat $by attacked: ${said.content}")
        }
    }
}
