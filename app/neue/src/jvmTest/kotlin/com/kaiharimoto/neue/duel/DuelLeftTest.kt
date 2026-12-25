package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/** New duel over a duel in play keeps the one that was there as a replay (B172). */
class DuelLeftTest {
    private fun Duels.deal(id: String) = start(DuelHeader(id, 3, listOf(SeatSetup("Sam", List(40) { 900_000_001 }), SeatSetup("Ai", List(40) { 900_000_002 }))))

    @Test
    fun theDuelOnTheTableGoesToReplays() = runBlocking {
        val dir = Files.createTempDirectory("duel").toFile()
        fun kept() = File(dir, "replays").listFiles().orEmpty().filter { it.name.endsWith(".json") }.mapNotNull { DuelCodec.decode(it.readText()) }
        withContext(Dispatchers.Main) {
            val d = Duels(dir)
            d.deal("first")
            // Dealt and not played: nothing to keep.
            d.deal("second")
            d.act(listOf(DuelAction.Lp(0, delta = -300)))
            d.deal("third")
            withTimeout(10_000) { while (d.replays.isEmpty()) delay(10) }
            assertEquals(listOf("second"), kept().map { it.header.id })
            assertEquals(7_700, com.kaiharimoto.mastertool.core.duel.DuelGame.of(kept().single()).state.seats[0].lp)
            // A what-if takes its place too; one kept by hand already is not kept twice.
            d.act(listOf(DuelAction.Lp(1, delta = -500)))
            d.saveReplay("Mine")
            withTimeout(10_000) { while (d.replays.size < 2) delay(10) }
            d.openReplay(d.replays.first { it.name == "Mine" }.id)
            withTimeout(10_000) { while (d.replay == null) delay(10) }
            d.branch()
            d.deal("fourth")
            delay(300)
            assertEquals(setOf("second", "third"), kept().map { it.header.id }.toSet())
            assertEquals(2, kept().size)
        }
    }
}
