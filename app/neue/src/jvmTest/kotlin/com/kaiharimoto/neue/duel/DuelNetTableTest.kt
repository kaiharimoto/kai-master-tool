package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.net.PairCode
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.duel.net.WireCodec
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.io.DataInputStream
import java.io.DataOutputStream
import java.net.Socket
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A table of two devices, met over a real socket by something with no app: what it may do before it has given the code, and after. */
class DuelNetTableTest {
    private val duels = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default)).duel

    @AfterTest
    fun close() = runBlocking(Dispatchers.Main) { duels.leave() }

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
}
