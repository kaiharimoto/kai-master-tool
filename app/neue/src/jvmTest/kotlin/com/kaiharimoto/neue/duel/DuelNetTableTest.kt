package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.net.NetReplay
import com.kaiharimoto.mastertool.core.duel.net.PairCode
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.duel.net.WireCodec
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.nothingLeftIn
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.cancel
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.job
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.io.DataInputStream
import java.io.DataOutputStream
import java.net.ServerSocket
import java.net.Socket
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A table of two devices, met over a real socket by something with no app: what it may do before it has given the code, and after. */
class DuelNetTableTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val duels = TestHolders.make(scope.also { nothingLeftIn("duel") }).duel

    /** Its last write is waited for: the next test's table has the same file. */
    @AfterTest
    fun close() = runBlocking {
        main { duels.leave() }
        withTimeout(10_000) { duels.scope.coroutineContext.job.cancelAndJoin() }
        scope.cancel()
    }

    /** Somebody at the socket: what it says, and what it hears until the table lets it go. */
    private class Somebody(code: PairCode.Table) {
        private val socket = Socket(code.host, code.port).apply { soTimeout = 20_000 }
        private val out = DataOutputStream(socket.getOutputStream())
        private val heard = DataInputStream(socket.getInputStream())

        fun says(w: Wire) {
            val bytes = WireCodec.encode(w).encodeToByteArray()
            out.writeInt(bytes.size)
            out.write(bytes)
            out.flush()
        }

        fun hears(): Wire? = runCatching { WireCodec.decode(ByteArray(heard.readInt()).also(heard::readFully).decodeToString()) }.getOrNull()

        fun hearsOut(): List<Wire> = generateSequence { hears() }.toList()

        fun leaves() = socket.close()
    }

    private val mine = SeatSetup(name = "Host", main = List(40) { 900000001 })

    private suspend fun <T> main(what: () -> T): T = withContext(Dispatchers.Main) { what() }

    private suspend fun opened(): PairCode.Table {
        main { duels.host(mine) }
        val code = withTimeout(10_000) { var c: String? = null; while (c == null) { delay(20); c = main { duels.netCode } }; c }
        return PairCode.decode(code)!!
    }

    private fun hello(secret: Int) = Wire.Hello(name = "Rival", main = List(40) { 900000002 }, secret = secret)
    private val draws = Wire.Intent(1, listOf(DuelAction.Draw(1, 3)), force = true)

    @Test
    fun nothingIsDoneOrShownBeforeTheCode() = runBlocking {
        val table = opened()
        for (w in listOf(draws, Wire.TakeBack(ask = true), Wire.TakeBack(ask = false, yes = true), Wire.SetWindows("off"))) {
            val somebody = Somebody(table)
            somebody.says(w)
            assertIs<Wire.Rejected>(somebody.hearsOut().single(), "$w")
            assertNull(main { duels.game })
            assertNull(main { duels.takeBackAsked })
        }
        // A guest sits down by the code, and leaves. Whoever comes next is shown nothing of that duel.
        val guest = Somebody(table)
        guest.says(hello(table.secret))
        assertIs<Wire.Welcome>(guest.hears())
        assertIs<Wire.Update>(guest.hears())
        guest.leaves()
        delay(500)
        val was = main { duels.game!!.cursor }
        val next = Somebody(table)
        delay(300)
        main { duels.act(DuelAction.Chat(0, "hi"), 0) }
        next.says(draws)
        assertIs<Wire.Rejected>(next.hearsOut().single())
        assertEquals(was + 1, main { duels.game!!.cursor }, "the host's own words and nothing else")
    }

    @Test
    fun aDeviceThatSaysNothingLetsTheSeatGo() = runBlocking {
        val table = opened()
        val silent = Somebody(table)
        val from = System.nanoTime()
        assertIs<Wire.Rejected>(silent.hearsOut().single())
        assertTrue((System.nanoTime() - from) / 1_000_000 in 8_000..15_000)
        val guest = Somebody(table)
        guest.says(hello(table.secret))
        assertIs<Wire.Welcome>(guest.hears())
        // One who gave the code is never let go of for being quiet.
        delay(DuelNet.HELLO_MS + 1_000)
        assertEquals("Rival", main { duels.peer })
        main { duels.act(DuelAction.Chat(0, "hi"), 0) }
        assertTrue(guest.hears() is Wire.Update && guest.hears() is Wire.Update)
    }

    /** The guest joins again while its old link still stands, as when its network ended with no goodbye (B712). */
    @Test
    fun theGuestComesBackOverItsOwnOldLinkAndNobodyElseDoes() = runBlocking {
        val table = opened()
        val guest = Somebody(table)
        guest.says(hello(table.secret))
        val token = assertIs<Wire.Welcome>(guest.hears()).token
        assertIs<Wire.Update>(guest.hears())
        val duel = main { duels.game!!.header.id }
        // Somebody else at the door, with the code or without, is told why and moves nobody.
        for ((w, why) in listOf(
            hello(table.secret) to "A duel is in play at this table.",
            hello(table.secret).copy(token = "another") to "A duel is in play at this table.",
            hello(table.secret + 1).copy(token = token) to "The code is not this table's.",
            draws to "The code is not this table's.",
        )) {
            val other = Somebody(table)
            other.says(w)
            assertEquals(why, assertIs<Wire.Rejected>(other.hearsOut().single()).reason)
        }
        main { duels.act(DuelAction.Chat(0, "hi"), 0) }
        assertIs<Wire.Update>(guest.hears())
        // The guest itself is let in at once, to the same duel, and its old link is let go of.
        val back = Somebody(table)
        back.says(hello(table.secret).copy(token = token))
        assertEquals(token, assertIs<Wire.Welcome>(back.hears()).token)
        assertIs<Wire.Update>(back.hears())
        assertIs<Wire.Rejected>(guest.hearsOut().last())
        delay(300)
        assertEquals("Playing Rival over the network", main { duels.netStatus }, "nobody left")
        assertEquals(duel, main { duels.game!!.header.id })
        main { duels.act(DuelAction.Chat(0, "again"), 0) }
        assertTrue(back.hears() is Wire.Update)
    }

    /** A device that has not given the code holds no seat: whoever gives it sits down past it. */
    @Test
    fun aSilentDeviceKeepsNobodyFromTheTable() = runBlocking {
        val table = opened()
        val silent = Somebody(table)
        delay(300)
        val guest = Somebody(table)
        guest.says(hello(table.secret))
        assertIs<Wire.Welcome>(guest.hears())
        assertIs<Wire.Rejected>(silent.hearsOut().single())
        assertEquals("Rival", main { duels.peer })
    }

    private val all = DuelPrefs(knowledge = DuelPrefs.KNOW_ALL)

    private suspend fun until(what: String, met: () -> Boolean) = withTimeout(10_000) { while (!main(met)) delay(20) }.also { println(what) }

    private suspend fun seated(): Pair<PairCode.Table, Somebody> {
        val table = opened()
        val guest = Somebody(table)
        guest.says(hello(table.secret))
        assertIs<Wire.Welcome>(guest.hears())
        assertIs<Wire.Update>(guest.hears())
        return table to guest
    }

    @Test
    fun aTableLeftStaysAsItsSeatSawIt() = runBlocking {
        val (_, guest) = seated()
        main {
            duels.act(DuelAction.Lp(0, delta = -100), 0)
            assertEquals(setOf(0), duels.viewers(all))
            duels.leave()
        }
        assertIs<Wire.Bye>(guest.hearsOut().last(), "the guest is told at once")
        suspend fun held(where: String) = main {
            val was = duels.game!!.cursor
            assertEquals(setOf(0), duels.viewers(all), "$where: the host's own eyes")
            duels.swap()
            assertEquals(0, duels.bottom, "$where: no sitting at the other seat")
            for (seat in 0..1) assertFalse(duels.act(DuelAction.Draw(seat, 1), seat), "$where: a move")
            assertEquals(NetReplay.LEFT, duels.problem)
            duels.undo()
            assertEquals(was, duels.game!!.cursor, "$where: as it was")
            assertEquals(NetReplay.REFUSED, duels.keepRefusal, where)
            assertFalse(duels.canConcede, where)
        }
        held("left")
        // The app closed and opened again.
        assertTrue(duels.saveNow(main { duels.game!! }), "it is in its file: ${duels.problem}")
        main { duels.reload() }
        until("read back") { duels.game != null }
        held("read back")
        // Another duel is this screen's own.
        main {
            duels.start(DuelHeader("d1", 3, listOf(mine, mine)))
            assertNull(duels.role)
            assertEquals(setOf(0, 1), duels.viewers(all))
            assertTrue(duels.act(DuelAction.Lp(1, delta = -100), 1))
        }
    }

    @Test
    fun aTableOpenedAfterOneWasLeftCanBeLeftToo() = runBlocking {
        seated()
        main { duels.leave() }
        assertFalse(main { duels.network.canLeave }, "nothing is left to leave")
        opened()
        main {
            assertTrue(duels.network.canLeave, "it waits for someone")
            assertFalse(duels.act(DuelAction.Draw(1, 1), 1), "and the old duel under it stays as it is")
            duels.leave()
            assertFalse(duels.network.canLeave)
        }
    }

    @Test
    fun anotherDuelOnTheTableTellsTheGuest() = runBlocking {
        val (_, guest) = seated()
        main { duels.start(DuelHeader("d1", 3, listOf(mine, mine))) }
        assertIs<Wire.Bye>(guest.hearsOut().last())
        main {
            assertNull(duels.role)
            assertEquals("d1", duels.game!!.header.id)
        }
    }

    @Test
    fun aGuestIsToldThatTheHostLeft() = runBlocking {
        val table = opened()
        val other = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default)).duel
        main { other.join(PairCode.encode(table)!!, SeatSetup(name = "Rival", main = List(40) { 900000002 })) }
        until("sat down") { other.remote != null }
        main { duels.leave() }
        until("told") { other.problem == "Host left the table." }
        main {
            assertFalse(other.network.linked)
            assertEquals(setOf(1), other.viewers(all))
            assertTrue(other.shown != null, "its own side of the table stays")
            other.leave()
        }
    }

    @Test
    fun aTakeBackTakesTheMoveAndLeavesTheWords() = runBlocking {
        val table = opened()
        val other = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default)).duel
        main { other.join(PairCode.encode(table)!!, SeatSetup(name = "Rival", main = List(40) { 900000002 })) }
        until("sat down") { other.remote != null }
        for ((seat, asker, answerer) in listOf(Triple(0, duels, other), Triple(1, other, duels))) {
            main { asker.act(DuelAction.Lp(seat, delta = -500), seat) }
            until("the slip") { answerer.shown!!.state.seats[seat].lp == 7500 }
            main { asker.act(DuelAction.Chat(seat, "a slip $seat"), seat) }
            until("the words") { other.remoteLines.any { "a slip $seat" in it.text } }
            main { asker.undo() }
            until("asked") { answerer.takeBackAsked == seat }
            main { answerer.answerTakeBack(true) }
            until("the move back") { other.shown!!.state.seats[seat].lp == 8000 && duels.shown!!.state.seats[seat].lp == 8000 }
            main {
                assertTrue(other.remoteLines.none { "500" in it.text }, "${other.remoteLines}")
                assertTrue(other.remoteLines.any { "a slip $seat" in it.text }, "${other.remoteLines}")
            }
        }
        main { other.leave() }
    }

    @Test
    fun aWindowIsAnsweredOnTheTableWithAReplayOpen() = runBlocking {
        val (_, guest) = seated()
        guest.says(Wire.Intent(1, listOf(DuelAction.ChainAdd(1, null, note = "an effect")), force = true))
        until("their activation") { duels.waitingFor == 0 }
        main {
            duels.openGame("Another", DuelGame.start(DuelHeader("d1", 3, listOf(mine, mine))))
        }
        until("the replay") { duels.replay != null }
        val steps = main { duels.replay!!.record.entries.size }
        main { duels.answerWindow(respond = false) }
        main {
            assertEquals(steps, duels.replay!!.record.entries.size, "nothing is put into the replay")
            assertNull(duels.game!!.state.window)
        }
    }

    private suspend fun rival(code: String): Duels {
        val other = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default)).duel
        main { other.join(code, SeatSetup(name = "Rival", main = List(40) { 900000002 })) }
        until("sat down") { other.remote != null }
        return other
    }

    /** B173: the host's table stayed on show, and every move went into the replay nobody saw. */
    @Test
    fun aGuestsOwnReplayIsWhatItSeesAndMovesIn() = runBlocking {
        val other = rival(PairCode.encode(opened())!!)
        main {
            assertTrue(other.act(DuelAction.Chat(1, "at the table"), 1))
            other.openGame("Another", DuelGame.start(DuelHeader("d1", 3, listOf(mine, mine))))
            assertEquals("d1", other.shown!!.header.id, "the replay is on show")
            val steps = other.replay!!.record.entries.size
            assertTrue(other.act(DuelAction.Lp(1, delta = -100), 1))
            assertEquals(steps + 1, other.replay!!.record.entries.size)
            assertEquals(7900, other.shown!!.state.seats[1].lp, "and the move is seen in it")
            other.closeReplay()
            assertEquals("remote", other.shown!!.header.id)
        }
        delay(300)
        main {
            assertEquals(8000, duels.game!!.state.seats[1].lp, "none of it at the host's table")
            other.leave()
        }
    }

    /** B173: the host asked a guest as it was set when it joined, whatever it chose since. */
    @Test
    fun aGuestsChoiceOfWhenItIsAskedReachesTheHost() = runBlocking {
        val other = rival(PairCode.encode(opened())!!)
        main { assertTrue(duels.act(DuelAction.Lp(0, delta = -100), 0)); assertNull(duels.waitingFor) }
        main { other.myWindows = Windows.ALWAYS }
        // Told on the same link as the guest's next words, and before them.
        main { other.act(DuelAction.Chat(1, "ask me"), 1) }
        until("the words") { other.remoteLines.any { "ask me" in it.text } }
        main {
            assertTrue(duels.act(DuelAction.Draw(0, 1), 0))
            assertEquals(1, duels.waitingFor)
            other.leave()
        }
    }

    /** B1095: every card of a guest's own Deck was "a set card", and none could be taken out of it by its name. */
    @Test
    fun aGuestSearchesItsOwnDeck() = runBlocking {
        val other = rival(PairCode.encode(opened())!!)
        // The dice first: nothing of a Deck is told before the first turn, when what is missing from it would be the hand.
        main { duels.game = duels.game!!.let { it.copy(state = it.state.copy(opening = null)) } }
        main { other.catalog = DuelCatalog { DuelCardInfo("Rival Card", CardKind.MONSTER) } }
        main { other.openPile(1, PileKind.DECK) }
        until("told") { other.network.deckTold }
        val (before, kept) = main {
            val s = other.shown!!.state
            assertEquals(setOf(900000002), s.seats[1].deck.map { s.cards.getValue(it).code }.toSet())
            assertTrue(other.shows(s.seats[1].deck[4]))
            assertEquals(duels.game!!.state.seats[1].deck.size, s.seats[1].deck.size)
            other.act(DuelAction.Move(s.seats[1].deck[4], Place.Pile(1, PileKind.HAND), how = "search"), 1)
            duels.game!!.state.seats[1].hand.size to s.seats[1].deck.size
        }
        until("taken") { duels.game!!.state.seats[1].hand.size == before + 1 }
        until("and seen") { other.shown!!.state.seats[1].deck.size == kept - 1 && other.network.deckTold }
        // Shut, it is backs again, and the host tells no more of it.
        main { other.closeStrip() }
        main { assertTrue(other.act(DuelAction.Draw(1, 1), 1)) }
        until("drawn") { other.shown!!.state.seats[1].deck.size == kept - 2 }
        main {
            val s = other.shown!!.state
            assertEquals(setOf(0), s.seats[1].deck.map { s.cards.getValue(it).code }.toSet())
            assertFalse(other.network.deckTold)
            // Typed, it is looked for there with the pile shut, and the pile stays shut.
            assertTrue(other.runLine("add rival card").ok)
        }
        until("typed") { duels.game!!.state.seats[1].hand.size == before + 3 }
        until("shut again") { !other.network.deckTold && !other.lineAsks }
        main { assertNull(other.strip); assertNull(other.problem); other.leave() }
    }

    /** B1279: a line that waits to be told what is in a Deck was made at the next table, whose Deck was told of first. */
    @Test
    fun aLineThatWaitedAtATableThatWasLeftIsMadeAtNoOther() = runBlocking {
        val other = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default)).duel
        val rival = SeatSetup(name = "Rival", main = List(40) { 900000002 })
        val names = DuelCatalog { DuelCardInfo("Rival Card", CardKind.MONSTER) }
        main { other.catalog = names }
        // A host that says it tells, and is never heard again.
        ServerSocket(0, 1, java.net.InetAddress.getByName("127.0.0.1")).use { server ->
            main { other.join(PairCode.encode(PairCode.Table("127.0.0.1", server.localPort, 5))!!, rival) }
            withContext(Dispatchers.IO) { server.accept() }.use { link ->
                val out = DataOutputStream(link.getOutputStream())
                fun says(w: Wire) { val b = WireCodec.encode(w).encodeToByteArray(); out.writeInt(b.size); out.write(b); out.flush() }
                val game = DuelGame.start(DuelHeader("d1", 3, listOf(mine, rival))).let { it.copy(state = it.state.copy(opening = null)) }
                says(Wire.Welcome(1, "x", "Silent", looks = true))
                says(DuelHost.update(game, 1, 0, 3, names))
                until("sat down") { other.remote != null }
                main {
                    assertTrue(other.runLine("add rival card").ok)
                    assertTrue(other.lineAsks, "it waits")
                    other.leave()
                    assertFalse(other.lineAsks)
                }
            }
        }
        val code = PairCode.encode(opened())!!
        main { other.join(code, rival) }
        until("sat down again") { other.remote != null }
        val held = main {
            duels.game = duels.game!!.let { it.copy(state = it.state.copy(opening = null)) }
            other.openPile(1, PileKind.DECK)
            duels.game!!.state.seats[1].hand.size
        }
        until("told") { other.network.deckTold }
        delay(300)
        main {
            assertEquals(held, duels.game!!.state.seats[1].hand.size, "nothing was added at this table")
            other.leave()
        }
    }

    /** An app of before this, at either end: nothing of it is an error, and the guest is told why its Deck shows backs. */
    @Test
    fun anOlderAppAtEitherEndIsNoWorseOff() = runBlocking {
        assertNull(WireCodec.decode("""{"t":"look-of-another-day","open":true}"""), "what is no message is passed by")
        val (_, guest) = seated()
        // It never asks, and is told nothing it does not know.
        guest.says(draws)
        val sent = assertIs<Wire.Update>(guest.hears())
        assertNull(sent.deck)
        guest.says(Wire.Look(true))
        assertNotNull(assertIs<Wire.Update>(guest.hears()).deck)
        // A host that does not say it tells: its guest does not ask, and says why.
        val server = java.net.ServerSocket(0, 1, java.net.InetAddress.getByName("127.0.0.1"))
        val code = PairCode.encode(PairCode.Table("127.0.0.1", server.localPort, 5))!!
        val other = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default)).duel
        main { other.join(code, SeatSetup(name = "Rival", main = List(40) { 900000002 })) }
        val link = withContext(Dispatchers.IO) { server.accept() }
        fun says(w: String) = java.io.DataOutputStream(link.getOutputStream()).run { val b = w.encodeToByteArray(); writeInt(b.size); write(b); flush() }
        says("""{"t":"welcome","seat":1,"token":"x","hostName":"Older"}""")
        says(WireCodec.encode(sent))
        until("sat down") { other.remote != null }
        main {
            other.openPile(1, PileKind.DECK)
            assertTrue("older" in other.problem.orEmpty(), other.problem)
            assertFalse(other.network.deckTold)
            other.leave()
        }
        server.close()
    }

    /** B173: the seat given at one host's table was handed to the next host. */
    @Test
    fun aSeatAtOneTableIsOfferedAtNoOther() = runBlocking {
        val other = rival(PairCode.encode(opened())!!)
        main { other.leave() }
        ServerSocket(0).use { next ->
            next.soTimeout = 20_000
            val here = PairCode.encode(PairCode.Table("127.0.0.1", next.localPort, 70))!!
            main { other.join(here, mine) }
            val heard = next.accept().use { DataInputStream(it.getInputStream()).run { WireCodec.decode(ByteArray(readInt()).also(::readFully).decodeToString()) } }
            assertNull(assertIs<Wire.Hello>(heard).token)
        }
        main { other.leave() }
    }

    /** B187: it looked as if nothing had been done. */
    @Test
    fun theCodeOfAGameThatHasEndedSaysThatItHas() = runBlocking {
        val code = PairCode.encode(opened())!!
        val other = rival(code)
        main { other.join(code, mine) }
        until("the seat again") { other.remote != null }
        assertNull(main { other.problem }, "a game that goes on is only come back to")
        main { duels.act(DuelAction.Concede(0), 0) }
        until("the end") { other.remote?.state?.conceded == 0 }
        main { other.join(code, mine) }
        until("what the table says") { other.problem.orEmpty().contains("this game is over") }
        main { other.leave() }
    }

    /** B153: a table left while it was still looked for was joined all the same. */
    @Test
    fun aTableLeftWhileItIsLookedForHearsNothing() = runBlocking {
        val other = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default)).duel
        ServerSocket(0).use { host ->
            host.soTimeout = 2_000
            val code = PairCode.encode(PairCode.Table("127.0.0.1", host.localPort, 70))!!
            main { other.join(code, mine); other.leave() }
            val heard = runCatching {
                host.accept().use { s -> s.soTimeout = 2_000; DataInputStream(s.getInputStream()).run { WireCodec.decode(ByteArray(readInt()).also(::readFully).decodeToString()) } }
            }.getOrNull()
            assertNull(heard)
            assertNull(main { other.role })
        }
        // One that cannot be reached takes nothing with it either: the table opened meanwhile stays, and nothing is said.
        val nobody = ServerSocket(0).use { it.localPort }
        main { other.join(PairCode.encode(PairCode.Table("127.0.0.1", nobody, 70))!!, mine); other.host(mine) }
        until("a table of its own") { other.netCode != null }
        delay(500)
        assertEquals(Duels.NetRole.HOST, main { other.role })
        assertNull(main { other.problem })
        // Joined for somebody else's, it sits at that one alone.
        val code = PairCode.encode(opened())!!
        ServerSocket(0).use { left ->
            main { other.join(PairCode.encode(PairCode.Table("127.0.0.1", left.localPort, 70))!!, mine); other.join(code, mine) }
            until("sat down") { other.remote != null }
            left.soTimeout = 1_000
            assertNull(runCatching { left.accept().use { it.soTimeout = 1_000; DataInputStream(it.getInputStream()).readInt() } }.getOrNull())
        }
        main { other.leave() }
    }

    /** The host's side of B153: a table left while it was still being opened gave out its code all the same. */
    @Test
    fun aTableLeftWhileItOpensGivesOutNoCode() = runBlocking {
        main { duels.host(mine); duels.leave() }
        delay(1_000)
        assertNull(main { duels.netCode })
        assertNull(main { duels.netStatus })
        assertNull(main { duels.role })
        // The next one is opened, and is the only one there is.
        val table = opened()
        val guest = Somebody(table)
        guest.says(hello(table.secret))
        assertIs<Wire.Welcome>(guest.hears())
        Unit
    }

    /** B1340: a phone's screen went out by itself over a table of two, and the table with it. */
    @Test
    fun aTableWithAnotherDeviceKeepsTheScreenOnUntilItIsOver() = runBlocking {
        main {
            duels.start(DuelHeader("alone", 3, listOf(mine, mine)))
            duels.act(DuelAction.Concede(0), 0)
            assertFalse(duels.holdsTheScreen, "a duel of this device's own")
        }
        val code = PairCode.encode(opened())!!
        assertTrue(main { duels.holdsTheScreen }, "while someone is waited for, over a game that ended before")
        val other = rival(code)
        assertTrue(main { duels.holdsTheScreen && other.holdsTheScreen }, "both, whoever is thinking")
        main { duels.act(DuelAction.Concede(0), 0) }
        until("the end") { other.remote?.state?.conceded != null }
        assertFalse(main { duels.holdsTheScreen || other.holdsTheScreen }, "the game is over")
        main { duels.leave() }
        until("left") { !other.network.linked }
        assertFalse(main { duels.holdsTheScreen || other.holdsTheScreen })
        main { other.leave() }
    }

    /**
     * A phone locked as it hosts, as far as a test goes: what it heard is asked of nobody, then the system ends its line with no
     * goodbye. The seat, the code and the duel stand as it is unlocked, and a move that never arrived is made once, not twice.
     */
    @Test
    fun aHostThatSlept() = runBlocking {
        val table = opened()
        ServerSocket(0).use { door ->
            val asleep = java.util.concurrent.atomic.AtomicBoolean(false)
            val lines = java.util.concurrent.CopyOnWriteArrayList<Socket>()
            fun carries(from: Socket, to: Socket) = Thread {
                runCatching {
                    val room = ByteArray(65_536)
                    while (true) {
                        val n = from.getInputStream().read(room)
                        if (n < 0) break
                        if (!asleep.get()) { to.getOutputStream().write(room, 0, n); to.getOutputStream().flush() }
                    }
                }
                runCatching { to.close() }
            }.apply { isDaemon = true }.start()
            Thread {
                runCatching {
                    while (true) {
                        val guest = door.accept()
                        val host = Socket("127.0.0.1", table.port)
                        lines += listOf(guest, host)
                        carries(guest, host)
                        carries(host, guest)
                    }
                }
            }.apply { isDaemon = true }.start()
            val code = PairCode.encode(PairCode.Table("127.0.0.1", door.localPort, table.secret))!!
            val other = rival(code)
            val duel = main { duels.game!!.header.id }
            asleep.set(true)
            val life = DuelAction.Lp(1, delta = -100)
            main { assertTrue(other.act(life, 1)) }
            delay(300)
            main {
                assertFalse(other.act(life, 1))
                assertEquals(com.kaiharimoto.mastertool.core.duel.net.Asked.ON_ITS_WAY, other.problem)
            }
            lines.forEach { it.close() }
            until("the guest is told") { other.problem.orEmpty().endsWith(com.kaiharimoto.mastertool.core.duel.net.Asked.MAY_BE_LOST) }
            until("the host is told") { duels.netStatus == "Rival left. They can join again with the same code." }
            assertTrue(main { duels.holdsTheScreen }, "it waits for them")
            asleep.set(false)
            main { other.join(code, SeatSetup(name = "Rival", main = List(40) { 900000002 })) }
            until("back in the seat") { duels.netStatus == "Playing Rival over the network" && other.remote != null }
            main {
                assertEquals(duel, duels.game!!.header.id, "the same duel")
                assertEquals(8000, duels.game!!.state.seats[1].lp, "the move never came")
                assertTrue(other.act(life, 1))
            }
            until("the move") { other.remote!!.state.seats[1].lp == 7900 }
            assertEquals(7900, main { duels.game!!.state.seats[1].lp })
            main { other.leave() }
        }
    }
}
