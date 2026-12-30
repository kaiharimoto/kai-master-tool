package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.ai.Happening
import com.kaiharimoto.mastertool.core.duel.ai.Hit
import com.kaiharimoto.mastertool.core.duel.ai.Trigger
import com.kaiharimoto.mastertool.core.duel.ai.Watch
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.lounge.RoomTable
import com.kaiharimoto.mastertool.core.duel.lounge.Viewer
import com.kaiharimoto.mastertool.core.duel.match.CueKind
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.duel.match.MatchPlayer
import com.kaiharimoto.mastertool.core.duel.match.MatchRules
import com.kaiharimoto.mastertool.core.duel.match.MatchSeat
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.duel.Cue
import com.kaiharimoto.neue.duel.DuelStore
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.duel.MatchChoice
import com.kaiharimoto.neue.duel.MemoryDuelStore
import com.kaiharimoto.neue.duel.OfflineNet
import com.kaiharimoto.neue.duel.TableDoor
import com.kaiharimoto.neue.duel.TableNet
import com.kaiharimoto.neue.duel.cueAi
import com.kaiharimoto.neue.duel.cueTriggered
import com.kaiharimoto.neue.duel.matches
import com.kaiharimoto.neue.effects.goldfishKit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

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

    /** Another duel dealt there was seen nowhere, and turned the table round under its player. */
    @Test
    fun noDuelIsDealtAtATableOfOthers() = main {
        own()
        val mine = h.duel.game
        sitsDown()
        h.duel.start(DuelHeader("test-hand", 6, seats(900000005, 900000006)))
        assertEquals(TableNet.OTHERS, h.duel.problem)
        assertEquals(1, h.duel.bottom)
        assertEquals(mine, h.duel.game, "the duel left under it stays")
        h.duel.openGame("A game", mine!!)
        h.duel.problem = null
        h.duel.branch()
        assertEquals(TableNet.OTHERS, h.duel.problem)
        assertNotNull(h.duel.replay, "the replay is still there to play on from")
        assertEquals(mine, h.duel.game)
        assertTrue(moves().isEmpty())
    }

    /** The duel kept there was the one left under the table, by the name typed for this one. */
    @Test
    fun theDuelUnderATableOfOthersIsNotKeptInItsPlace() = main {
        own()
        client.hear(LoungeWire.Seated("r1", 1))
        val over = theirs.game.act(listOf(DuelAction.Concede(0)), 0, 1L).game
        client.hear(LoungeWire.Table(RoomTable(over).update(Viewer.Seat(1), 0, catalog)))
        assertEquals(TableNet.THEIRS_TO_KEEP, h.duel.keepRefusal)
        client.lost()
        assertNull(h.duel.keepRefusal)
    }

    /** A replay left open lay over the table its player sat down at, and the friend waited for somebody who saw nothing of it. */
    @Test
    fun theTableSatDownAtIsTheOneShown() = main {
        own()
        h.duel.openGame("A game", h.duel.game!!)
        sitsDown()
        assertNull(h.duel.replay)
        assertEquals(client.tableNet!!.remote, h.duel.shown)
    }

    private object Waits : MatchPlayer {
        override suspend fun cue(text: String, tools: ToolRunner): CueResult = awaitCancellation()
    }

    /** A match that goes on elsewhere on this screen is not on the table its player sits at. */
    @Test
    fun aMatchUnderWayHoldsNoMoveOfAPlayerElsewhere() = main {
        val made = AiConnection("made", "openai-compatible", "A made-up server", "made-up-model")
        val at = listOf("One", "Two").map { MatchSeat(it, null, "$it's deck", List(40) { 900000001 }, connection = "Made", model = "made") }
        h.duel.matches.start(MatchChoice(at, listOf(made, made), 21, MatchRules(turnCap = 2, paceMs = 0)), listOf(Waits, Waits), h.duel.catalog, listOf("one", "two"))
        assertTrue(h.duel.spectating)
        sitsDown()
        assertFalse(h.duel.spectating)
        assertTrue(h.duel.act(DuelAction.Lp(1, delta = -100), 1), "${h.duel.problem}")
        assertEquals(1, moves().size)
        assertEquals(setOf(1), h.duel.viewers(h.neue.prefs.duel))
        client.lost()
        assertTrue(h.duel.spectating, "left, the match is on the table again")
    }

    /** A line made for this screen's duel, and a move thought out for it, go to no other table. */
    @Test
    fun nothingMeantForTheOwnDuelIsPlayedAtATableOfOthers() = main {
        own()
        val door = TableDoor(h, 1, CueKind.PLAY, h.goldfishKit(), DuelBrief.SELF, "search-v0")
        sitsDown()
        assertFalse(h.duel.playOut(listOf("lp me -100"), 0, 0).played)
        assertTrue(door.ops("lp me -100").second)
        assertTrue(moves().isEmpty(), "${moves()}")
    }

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

    /** They had turned their own table round: a room, whichever seat was had there, leaves it as it was. */
    @Test
    fun theSeatHadBeforeARoomIsTheSeatComeBackTo() = main {
        own()
        h.duel.swap()
        assertEquals(1, h.duel.bottom)
        sitsDown(0)
        assertEquals(0, h.duel.bottom)
        // From one seat there to the other, and out.
        client.hear(LoungeWire.Seated("r1", null))
        client.hear(LoungeWire.Seated(null, null))
        assertEquals(1, h.duel.bottom)
    }

    /** From the seat Ai plays they would look into its hand: they sit across from it, whichever way the duel came to the table. */
    @Test
    fun thePersonSitsAcrossFromAi() = main {
        fun plays(on: Boolean, seat: Int) = h.neue.update { it.copy(ai = it.ai.copy(enabled = true), duel = it.duel.copy(aiPlays = on, aiSeat = seat, knowledge = DuelPrefs.KNOW_SEAT)) }
        plays(true, 0)
        own()
        assertEquals(1, h.duel.bottom)
        assertEquals(setOf(1), h.duel.viewers(h.neue.prefs.duel))
        h.duel.swap()
        assertEquals(1, h.duel.bottom, "never to its seat")
        assertTrue(h.duel.problem.orEmpty().startsWith("Ai plays the other seat"), "${h.duel.problem}")
        h.duel.openGame("An old one", h.duel.game!!)
        h.duel.bottom = 0
        h.duel.branch()
        assertEquals(1, h.duel.bottom, "one played on from a replay")
        // From its seat they may always turn away.
        h.duel.bottom = 0
        h.duel.swap()
        assertEquals(1, h.duel.bottom)
        sitsDown(0)
        client.lost()
        assertEquals(1, h.duel.bottom)
        // Two people at one screen: a new duel begins at the first seat, and the table is turned as they like.
        plays(false, 0)
        own("two")
        assertEquals(0, h.duel.bottom)
        h.duel.swap()
        assertEquals(1, h.duel.bottom)
        // One that Ai deals for its own seat.
        h.duel.start(DuelHeader("dealt", 7, seats(900000003, 900000004)), byAi = true)
        assertEquals(1, h.duel.bottom)
    }

    /** Ai across, a replay beside it, a friend's room at the seat Ai has at home, a replay there, the line lost under it, and back. */
    @Test
    fun anEveningFromTableToTableLooksThroughNobodyElsesEyes() = main {
        h.neue.update { it.copy(ai = it.ai.copy(enabled = true), duel = it.duel.copy(aiPlays = true, aiSeat = 1, knowledge = DuelPrefs.KNOW_SEAT)) }
        fun eyes(of: Int, now: String) {
            repeat(3) {
                assertEquals(setOf(of), h.duel.viewers(h.neue.prefs.duel), now)
                h.duel.swap()
            }
            h.duel.problem = null
        }
        own()
        val old = h.duel.game!!
        eyes(0, "across from Ai")
        for (seat in listOf(1, 0, 1)) {
            h.duel.openGame("An old one", old)
            h.duel.swap()
            h.duel.closeReplay()
            eyes(0, "back from a replay")
            h.duel.openGame("An old one", old)
            h.duel.swap()
            // Sat down with the replay still open and turned: it gives way.
            sitsDown(seat)
            eyes(seat, "at seat $seat of a room")
            h.duel.openGame("An old one", old)
            h.duel.swap()
            h.duel.closeReplay()
            eyes(seat, "a replay put away there")
            h.duel.openGame("An old one", old)
            h.duel.swap()
            client.lost()
            h.duel.closeReplay()
            eyes(0, "the line lost under a replay, and it closed")
        }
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
        // Nor by a watch it left at a duel before.
        h.duel.fired = listOf(Hit(h.duel.watch(Watch(on = listOf("activate"))), Happening(Trigger.ACTIVATE, 0, phase = DuelPhase.MAIN1, words = "made up")))
        h.neue.go(Page.DUEL)
        cueTriggered(h)
        assertFalse(h.ai.running)
        assertTrue(h.ai.host.situation().none { "Duel on the table" in it })
        assertNull(h.duel.aiSession)
        h.duel.network = lan
    }

    /** The app closing: a replay that cannot be written holds back none of those after it. */
    @Test
    fun oneFileThatFailsHoldsNoOtherBack() = main {
        val files = MemoryDuelStore()
        var refuses = true
        val duels = Duels(object : DuelStore by files {
            override suspend fun write(path: String, text: String) {
                // As often as it is tried: each is written as it is kept, beside what the closing writes.
                if (refuses && DuelCodec.decode(text)?.name == "One") throw java.io.IOException("the disk is full")
                files.write(path, text)
            }
        })
        listOf("One", "Two").forEach { duels.replayer.keepReplay(it, theirs.game) }
        assertFalse(duels.saveSending())
        assertEquals(listOf("Two"), files.list("replays", ".json").map { DuelCodec.decode(it.text)!!.name })
        refuses = false
        assertTrue(duels.saveSending(), "and it is tried again")
        assertEquals(2, files.list("replays", ".json").size)
    }

    /** The app closed with friends at its tables: what they played is among the replays, as it is when the Lounge is closed. */
    @Test
    fun theAppClosedKeepsTheRoomsDuels() = main {
        h.lounge.setPasscode("made-up-words")
        withTimeout(20_000) { while (!h.lounge.hasPasscode) delay(20) }
        val port = java.net.ServerSocket(0).use { it.localPort }
        h.lounge.update { it.copy(port = port, tunnel = false) }
        h.lounge.openLounge()
        assertNull(h.lounge.problem)
        h.lounge.host.let { host ->
            fun friend(nick: String): Pair<LoungeHost.Session, MutableList<LoungeWire>> {
                val heard = ArrayList<LoungeWire>()
                return host.open(out = { heard += it }).also { it.hear(LoungeWire.Hi(nick = nick)) } to heard
            }
            val (ash, toAsh) = friend("Ash")
            val (mira, toMira) = friend("Mira")
            ash.hear(LoungeWire.Create("Lanterns ${System.nanoTime() % 100_000}"))
            val room = host.lounge.rooms.single()
            mira.hear(LoungeWire.Enter(room.id))
            for ((at, who) in listOf(ash to toAsh, mira to toMira).withIndex()) {
                who.first.hear(LoungeWire.Sit(at))
                who.first.hear(LoungeWire.DeckSave(null, "Made up", "#main\n" + List(40) { 900000001 + at }.joinToString("\n") + "\n#extra\n!side\n"))
                who.first.hear(LoungeWire.Ready(who.second.filterIsInstance<LoungeWire.Deck>().last().id))
            }
            assertTrue(host.lounge.rooms.single().playing)
            ash.hear(LoungeWire.Table(Wire.Intent(1, listOf(DuelAction.Lp(0, delta = -100)))))
            h.closing()
            val kept = h.duel.store.list("replays", ".json").filter { room.name in it.text }
            assertEquals(1, kept.size)
            assertTrue(toMira.any { it is LoungeWire.Rejected }, "and they are told")
        }
    }
}
