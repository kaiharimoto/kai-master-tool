package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.lounge.RoomTable
import com.kaiharimoto.mastertool.core.duel.lounge.Viewer
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.duel.Cue
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.duel.OfflineNet
import com.kaiharimoto.neue.duel.TableNet
import com.kaiharimoto.neue.duel.cueAi
import com.kaiharimoto.neue.duel.matches
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull

/** A table with other people at it, and what else its screen is at: nothing of the one passes to the other. */
class TableOfOthersTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val h: NeueHolders = TestHolders.make(scope)
    private val sent = ArrayList<LoungeWire>()
    private val catalog = DuelCatalog { DuelCardInfo("Made-up $it", CardKind.MONSTER) }
    private val lan: TableNet = h.duel.network
    private val client = LoungeClient(h.duel, { sent += it }, { lan })

    private fun seats(a: Int, b: Int) = listOf(SeatSetup("Ash", List(40) { a }), SeatSetup("Mira", List(40) { b }))
    private val theirs = RoomTable.start(DuelHeader("room", 1, seats(900000001, 900000002)), 0L)

    @AfterTest
    fun over() = runBlocking {
        withContext(Dispatchers.Main) { h.duel.matches.stop() }
        withTimeout(10_000) { h.duel.matches.join() }
        scope.cancel()
    }

    private fun main(does: suspend () -> Unit) = runBlocking { withContext(Dispatchers.Main) { does() } }

    /** A duel of this screen's own, before any table of others. */
    private fun own(id: String = "own") = h.duel.start(DuelHeader(id, 5, seats(900000003, 900000004)))

    private fun sitsDown(seat: Int = 1) {
        client.hear(LoungeWire.Seated("r1", seat))
        client.hear(LoungeWire.Table(theirs.update(Viewer.Seat(seat), 0, catalog)))
        sent.clear()
    }

    private fun moves() = sent.filterIsInstance<LoungeWire.Table>().map { it.wire }.filterIsInstance<Wire.Intent>()

    /** Its player sat across there: this screen's own table is seen from its first seat again, not from the other's. */
    @Test
    fun theOwnTableIsSeenFromItsOwnSeatAgain() = main {
        own()
        sitsDown()
        h.duel.strip = 1 to PileKind.DECK
        h.duel.attacking = 1
        client.hear(LoungeWire.Seated(null, null))
        assertEquals(0, h.duel.bottom)
        assertNull(h.duel.strip)
        assertNull(h.duel.attacking)
        sitsDown()
        client.lost()
        assertEquals(0, h.duel.bottom)
    }

    /** Ai sits at this screen's own table alone, though it was set to play the other seat there. */
    @Test
    fun aiIsHandedNoTableOfTwoPeople() = main {
        val conn = AiConnection("c-others", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(enabled = true, factCheck = false, connections = listOf(conn), active = conn.id), duel = it.duel.copy(aiPlays = true)) }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow { emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Heard."), Usage(input = 1, output = 1))) }
        }
        own()
        h.duel.network = OfflineNet().also { it.role = Duels.NetRole.HOST }
        assertFalse(cueAi(h, Cue.YOUR_MOVE))
        assertFalse(h.ai.running)
        assertNull(h.duel.aiSession)
        h.duel.network = lan
    }
}
