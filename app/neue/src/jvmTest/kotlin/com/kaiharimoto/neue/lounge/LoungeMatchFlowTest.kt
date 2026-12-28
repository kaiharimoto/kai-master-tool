package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.net.DuelMirror
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.model.CardId
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.nio.file.Files
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * A best-of-three at a Lounge room's table (`docs/LOUNGE.md`, round two), through the real host: kai keeps the room to
 * legal decks and an illegal one is refused; game one is lost by a concession, both players side (an unfair side
 * refused), the loser chooses to go second, and game two deals the sided decks with no dice; a second win takes the
 * match. Each game is recorded as the Lounge's and kept as a replay.
 */
class LoungeMatchFlowTest {
    private val dir = Files.createTempDirectory("lounge-match").toFile()
    private val kept = CopyOnWriteArrayList<DuelGame>()
    private val recorded = CopyOnWriteArrayList<DuelResult>()
    private val catalog = DuelCatalog { code ->
        when (code) {
            3001 -> DuelCardInfo("Fusion", CardKind.EXTRA_MONSTER)
            else -> DuelCardInfo("Card $code", CardKind.MONSTER)
        }
    }
    private val host = LoungeHost(
        dir,
        catalog = { catalog },
        keep = { _, g -> kept += g },
        record = { recorded += it },
        legality = { LoungeLegality("TCG") { d -> if (CardId(666) in d.main) listOf("Forbidden Card is Forbidden") else emptyList() } },
        endStands = STANDS,
    )

    private companion object {
        /** How long a game's end stands here: long enough for a slip to be taken back on a slow machine. */
        const val STANDS = 3_000L
    }

    private inner class Member {
        val heard = LinkedBlockingQueue<LoungeWire>()
        val session: LoungeHost.Session = main { host.open(out = { heard.add(it) }) }
        fun say(w: LoungeWire) = main { session.hear(w) }

        inline fun <reified T : LoungeWire> next(where: (T) -> Boolean = { true }): T {
            val until = System.currentTimeMillis() + 10_000
            while (System.currentTimeMillis() < until) {
                val w = heard.poll(200, TimeUnit.MILLISECONDS) ?: continue
                if (w is T && where(w)) return w
            }
            fail("no ${T::class.simpleName} came")
        }

        fun table(where: (DuelState) -> Boolean): DuelState {
            val until = System.currentTimeMillis() + 10_000
            while (System.currentTimeMillis() < until) {
                val u = ((heard.poll(200, TimeUnit.MILLISECONDS) as? LoungeWire.Table)?.wire as? Wire.Update) ?: continue
                val s = DuelMirror.state(u.view)
                if (where(s)) return s
            }
            fail("the table never came to that")
        }
    }

    private fun <T> main(block: () -> T): T = runBlocking { withContext(Dispatchers.Main) { block() } }

    private fun deck(card: Int, side: List<Int> = emptyList(), extra: List<Int> = emptyList()) =
        "#main\n" + List(40) { card }.joinToString("\n") + "\n#extra\n" + extra.joinToString("\n") + "\n!side\n" + side.joinToString("\n") + "\n"

    private fun eventually(what: () -> Boolean) {
        val until = System.currentTimeMillis() + 10_000
        while (!main(what)) {
            if (System.currentTimeMillis() > until) fail("it never came to be")
            Thread.sleep(50)
        }
    }

    /**
     * A phone that slept comes back over another line: it is told which of its moves was heard last, and what was still in the line it
     * left is not made after it was told that it never came.
     */
    @Test
    fun whoeverComesBackIsToldWhatWasHeardAndNothingComesLate() {
        val kai = Member()
        main { host.hostJoin(kai.session, "kai") }
        val ash = Member().also { it.say(LoungeWire.Hi(nick = "Ash")); it.next<LoungeWire.Welcome>() }
        val phone = Member().also { it.say(LoungeWire.Hi(nick = "Mira")) }
        val token = phone.next<LoungeWire.Welcome>().token
        ash.say(LoungeWire.Create("Den"))
        phone.say(LoungeWire.Enter(main { host.lounge.rooms.single().id }))
        for ((at, m) in listOf(ash, phone).withIndex()) {
            m.say(LoungeWire.Sit(at))
            m.say(LoungeWire.DeckSave(null, "Mine", deck(1001)))
            m.say(LoungeWire.Ready(m.next<LoungeWire.Deck>().id))
        }
        fun Member.update(where: (Wire.Update) -> Boolean) = next<LoungeWire.Table> { w -> (w.wire as? Wire.Update)?.let(where) == true }.wire as Wire.Update
        fun draw(seq: Int) = LoungeWire.Table(Wire.Intent(seq, listOf(DuelAction.Chat(1, "move $seq"))))
        phone.say(draw(1))
        phone.say(draw(2))
        assertEquals(2, phone.update { it.heard == 2 }.heard)
        val awake = Member().also { it.say(LoungeWire.Hi(token = token)) }
        val back = awake.update { true }
        assertEquals(2, back.heard, "and not as if nothing had been")
        phone.say(draw(3))
        awake.say(draw(4))
        val lines = generateSequence { awake.update { true } }.first { it.heard == 4 }.lines.map { it.text }
        assertTrue(lines.any { "move 4" in it } && lines.none { "move 3" in it }, "$lines")
    }

    /** B1289: said as they sit down, before there is a duel, it was refused, and the duel dealt asked them as it asks everybody. */
    @Test
    fun howMuchWaitsIsWhoeversWhoSitsThere() {
        val kai = Member()
        main { host.hostJoin(kai.session, "kai") }
        val (ash, mira, noa) = listOf("Ash", "Mira", "Noa").map { nick -> Member().also { it.say(LoungeWire.Hi(nick = nick)); it.next<LoungeWire.Welcome>() } }
        ash.say(LoungeWire.Create("Den"))
        val room = main { host.lounge.rooms.single().id }
        for ((at, m) in listOf(ash, mira).withIndex()) {
            if (at == 1) m.say(LoungeWire.Enter(room))
            m.say(LoungeWire.Sit(at))
            m.say(LoungeWire.DeckSave(null, "Mine", deck(1001)))
        }
        val decks = listOf(ash, mira).map { it.next<LoungeWire.Deck>().id }
        mira.heard.clear()
        mira.say(LoungeWire.Table(Wire.SetWindows(Windows.ALWAYS)))
        assertTrue(mira.heard.isEmpty(), "nothing is said to it")
        ash.say(LoungeWire.Ready(decks[0]))
        mira.say(LoungeWire.Ready(decks[1]))
        var seq = 0
        var tiedAt = 0
        var winner: Int? = null
        while (winner == null) {
            ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.OpeningRoll(0)))))
            mira.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.OpeningRoll(1)))))
            val o = ash.table { s -> s.opening?.let { it.winner != null || (it.tied && it.round > tiedAt) } == true }.opening!!
            winner = o.winner
            tiedAt = o.round
        }
        (if (winner == 0) ash else mira).say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.GoFirst(winner, first = true)))))
        // Who wins the roll is chance. Going first is a move as well: where Ash made it, it waits for Mira, who passes.
        val began = ash.next<LoungeWire.Table> { w -> (w.wire as? Wire.Update)?.view?.opening?.first != null }.wire as Wire.Update
        assertEquals(1.takeIf { winner == 0 }, began.waitingFor)
        if (winner == 0) mira.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.Answer(1, respond = false)))))
        fun asked(to: Int): Int? {
            ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.Lp(0, set = to)))))
            return (ash.next<LoungeWire.Table> { w -> (w.wire as? Wire.Update)?.view?.seats?.get(0)?.lp == to }.wire as Wire.Update).waitingFor
        }
        assertEquals(1, asked(7000), "every move waits for her")
        mira.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.Answer(1, respond = false)))))
        // The seat is another's, who chose nothing.
        mira.say(LoungeWire.Enter(null))
        noa.say(LoungeWire.Sit(1, room))
        assertEquals(1, main { host.lounge.room(room)!!.seated(host.lounge.members.single { it.nick == "Noa" }.id) })
        assertEquals(null, asked(6000))
        // Back at it, her page says what she chose by now; one of an older app says nothing where that is the usual.
        noa.say(LoungeWire.Enter(null))
        mira.say(LoungeWire.Sit(1, room))
        assertEquals(null, asked(5000))
    }

    @Test
    fun aBestOfThreeIsPlayedSidedAndWon() {
        val kai = Member()
        main { host.hostJoin(kai.session, "kai") }
        val ash = Member().also { it.say(LoungeWire.Hi(nick = "Ash")); it.next<LoungeWire.Welcome>() }
        val mira = Member().also { it.say(LoungeWire.Hi(nick = "Mira")); it.next<LoungeWire.Welcome>() }
        ash.say(LoungeWire.Create("Den"))
        val room = main { host.lounge.rooms.single().id }
        mira.say(LoungeWire.Enter(room))
        // The room's maker plays the best of three; kai keeps it to legal decks.
        ash.say(LoungeWire.RoomSet(room, bestOf = 3))
        kai.say(LoungeWire.RoomSet(room, legalOnly = true))
        assertEquals(3, main { host.lounge.room(room)!!.bestOf })
        ash.say(LoungeWire.Sit(0))
        mira.say(LoungeWire.Sit(1))
        ash.say(LoungeWire.DeckSave(null, "Ash's", deck(1001, side = listOf(1002, 1002, 1003), extra = listOf(3001))))
        val ashDeck = ash.next<LoungeWire.Deck>().id
        // A deck is marked by kai's rules where it is listed; one that breaks them is refused here.
        mira.say(LoungeWire.DeckSave(null, "Banned", deck(666)))
        val list = mira.next<LoungeWire.DeckList>()
        val banned = mira.next<LoungeWire.Deck>().id
        assertEquals("TCG", list.rules)
        assertFalse(list.decks.single { it.id == banned }.legal)
        mira.say(LoungeWire.Ready(banned))
        assertTrue("Forbidden" in mira.next<LoungeWire.Refused>().reason)
        mira.say(LoungeWire.Check(deck(666)))
        assertEquals(listOf("Forbidden Card is Forbidden"), mira.next<LoungeWire.Checked>().issues)
        mira.say(LoungeWire.DeckSave(null, "Mira's", deck(2002, side = listOf(2003))))
        val miraDeck = mira.next<LoungeWire.Deck>().id
        ash.say(LoungeWire.Ready(ashDeck))
        mira.say(LoungeWire.Ready(miraDeck))

        // Game one opens with the dice, and Ash concedes it.
        ash.table { it.opening != null }
        var seq = 0
        var tiedAt = 0
        var winner: Int? = null
        while (winner == null) {
            ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.OpeningRoll(0)))))
            mira.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.OpeningRoll(1)))))
            val o = ash.table { s -> s.opening?.let { it.winner != null || (it.tied && it.round > tiedAt) } == true }.opening!!
            winner = o.winner
            tiedAt = o.round
        }
        (if (winner == 0) ash else mira).say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.GoFirst(winner, first = true)))))
        ash.table { it.opening?.first != null }
        // Mira lays her own Deck open (B1095): what is in it is told to her alone, while it lies open and at this duel.
        fun told(m: Member, words: String) = m.next<LoungeWire.Table> { w -> (w.wire as? Wire.Update)?.lines?.any { words in it.text } == true }.wire as Wire.Update
        kai.say(LoungeWire.Enter(room))
        mira.say(LoungeWire.Table(Wire.Look(true)))
        kai.say(LoungeWire.Table(Wire.Look(true)))
        assertTrue("Sit down" in (kai.next<LoungeWire.Table> { it.wire is Wire.Refused }.wire as Wire.Refused).reason)
        // Said again it is nothing, and none of it goes to the others.
        mira.next<LoungeWire.Table> { (it.wire as? Wire.Update)?.deck != null }
        Thread.sleep(200)
        val before = ash.heard.size
        repeat(3) { mira.say(LoungeWire.Table(Wire.Look(true))) }
        mira.say(LoungeWire.Table(Wire.SetWindows("off")))
        Thread.sleep(200)
        assertEquals(before to 0, ash.heard.size to mira.heard.size)
        ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.Chat(0, "well met")))))
        assertEquals(List(35) { 2002 }, told(mira, "well met").deck)
        assertEquals(listOf(null, null), listOf(told(ash, "well met").deck, told(kai, "well met").deck))
        mira.say(LoungeWire.Table(Wire.Look(false)))
        ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.Chat(0, "good luck")))))
        assertEquals(null, told(mira, "good luck").deck)
        mira.say(LoungeWire.Table(Wire.Look(true)))
        ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.Concede(0)))))

        // Both side; Ash lost, so Ash chooses.
        val ashSides = ash.next<LoungeWire.Siding>()
        val miraSides = mira.next<LoungeWire.Siding>()
        assertEquals(2, ashSides.game)
        assertTrue(ashSides.choose)
        assertFalse(miraSides.choose)
        eventually { host.lounge.room(room)!!.siding && !host.lounge.room(room)!!.playing }
        assertEquals(listOf(0, 1), main { host.lounge.room(room)!!.match!!.wins })
        // A card from nowhere is refused; so is the Fusion in the Main Deck.
        mira.say(LoungeWire.Side(miraSides.main + 9999, miraSides.extra, miraSides.side))
        assertTrue("come in" in mira.next<LoungeWire.Refused>().reason)
        ash.say(LoungeWire.Side(ashSides.main.drop(1) + 3001, listOf(1001), ashSides.side))
        assertTrue("Extra Deck card" in ash.next<LoungeWire.Refused>().reason)
        // Ash sides a 1002 in for a 1001, and chooses to go second; Mira keeps her deck.
        ash.say(LoungeWire.Side(ashSides.main.drop(1) + 1002, ashSides.extra, listOf(1001, 1002, 1003), first = false))
        mira.say(LoungeWire.Side(miraSides.main, miraSides.extra, miraSides.side))

        // Game two deals at once: no dice, Mira first.
        val two = ash.table { it.opening == null && it.turn >= 1 }
        assertEquals(1, two.active)
        ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.Chat(0, "again")))))
        assertEquals(null, told(mira, "again").deck, "the Deck left open was another duel's")
        assertEquals(1, recorded.size)
        assertEquals(DuelResult.LOUNGE, recorded.single().kind)
        // A slip of Ash's own life points to 0 is no game lost while it can be taken back (B211).
        ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.Lp(0, set = 0)))))
        mira.next<LoungeWire.Said> { "The game is over" in it.text }
        ash.say(LoungeWire.Table(Wire.TakeBack(ask = true)))
        mira.say(LoungeWire.Table(Wire.TakeBack(ask = false, yes = true)))
        ash.table { (it.seats.getOrNull(0)?.lp ?: 0) > 0 }
        Thread.sleep(STANDS + 500)
        assertEquals(1, recorded.size)
        assertEquals(listOf(0, 1), main { host.lounge.room(room)!!.match!!.wins })
        assertTrue(main { host.lounge.room(room)!!.playing })
        // Ash concedes again: Mira wins the match, two games to none.
        ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.Concede(0)))))
        eventually { host.lounge.room(room)!!.match?.over == true }
        assertEquals(listOf(0, 2), main { host.lounge.room(room)!!.match!!.wins })
        assertEquals(2, recorded.size)
        // Game two was dealt the decks as sided, the chooser's choice first, and no dice.
        ash.say(LoungeWire.End)
        eventually { kept.size == 2 }
        val game2 = kept.last()
        assertEquals(1, game2.header.first)
        assertFalse(game2.header.openingRoll)
        assertTrue(1002 in game2.header.seats[0].main)
        assertNotNull(kept.first())
    }
}
