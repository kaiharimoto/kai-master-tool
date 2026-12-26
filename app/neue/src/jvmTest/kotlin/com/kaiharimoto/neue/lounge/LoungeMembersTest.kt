package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeRules
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.model.CardId
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Who is in the Lounge as time goes by (B209), and which library deck a game at its tables was played with (B210). */
class LoungeMembersTest {
    private var clock = 1_000_000L
    private val kept = ArrayList<DuelGame>()
    private val recorded = ArrayList<DuelResult>()
    private val told = ArrayList<String>()
    private val dir = Files.createTempDirectory("lounge-members").toFile()
    private val host = LoungeHost(
        dir,
        catalog = { DuelCatalog { DuelCardInfo("Card $it", CardKind.MONSTER) } },
        keep = { _, g -> kept += g },
        now = { clock },
        record = { recorded += it },
        tell = { told += it },
        legality = { LoungeLegality("TCG") { d -> if (CardId(666) in d.main) listOf("Card 666 is Forbidden") else emptyList() } },
    )

    private inner class Member(nick: String, token: String? = null) {
        val heard = ArrayList<LoungeWire>()
        val session = host.open(out = { heard.add(it) })
        init { session.hear(LoungeWire.Hi(nick = nick, token = token)) }
        inline fun <reified T> last(): T? = heard.filterIsInstance<T>().lastOrNull()
    }

    private fun <T> main(block: () -> T): T = runBlocking { withContext(Dispatchers.Main) { block() } }

    /** Time goes by, and the door's clock with it. */
    private fun pass(ms: Long) {
        val until = clock + ms
        while (clock < until) { clock = minOf(until, clock + 15_000); host.tick() }
    }

    private fun deck(card: Int) = "#main\n" + List(40) { card }.joinToString("\n") + "\n#extra\n!side\n"

    @Test
    fun whoeverIsAwayAsLongAsASeatIsHeldLeaves() = main {
        val ash = Member("Ash")
        ash.session.gone()
        pass(LoungeHost.AWAY_MS - 1)
        assertEquals(listOf("Ash"), host.lounge.members.map { it.nick })
        // Another browser of theirs, with no token, is told the name is taken while they may still come back.
        assertNotNull(Member("Ash").last<LoungeWire.Refused>())
        pass(1)
        assertEquals(emptyList(), host.lounge.members)
        val again = Member("Ash")
        assertNotNull(again.last<LoungeWire.Welcome>())
        // Here again, they stay.
        pass(LoungeHost.AWAY_MS * 2)
        assertEquals(listOf("Ash"), host.lounge.members.map { it.nick })
        host.shutdown()
    }

    /** So much time, ticked through as the door's clock does: a jump is a computer that slept. */
    private fun passes(ms: Long) {
        val until = clock + ms
        while (clock < until) {
            clock = minOf(until, clock + 15_000)
            host.tick()
        }
    }

    private fun Member.saves(text: String, id: String? = null): String {
        session.hear(LoungeWire.DeckSave(id, "A deck", text))
        return last<LoungeWire.Deck>()!!.id
    }

    /** Two at a room's table, each with a deck. */
    private fun two(): Pair<Pair<Member, String>, Pair<Member, String>> {
        val ash = Member("Ash")
        val mira = Member("Mira")
        ash.session.hear(LoungeWire.Create("Den"))
        mira.session.hear(LoungeWire.Enter(host.lounge.rooms.single().id))
        ash.session.hear(LoungeWire.Sit(0))
        mira.session.hear(LoungeWire.Sit(1))
        return (ash to ash.saves(deck(1001))) to (mira to mira.saves(deck(2002)))
    }

    /** Full, the Lounge lets go of whoever is away without a seat, one who keeps no deck first; and new names are so many an hour. */
    @Test
    fun aFullLoungeMakesRoomAndTakesSoManyNewNamesAnHour() = main {
        val first = Member("Keeps").also { it.saves(deck(1001)); it.session.gone() }
        clock += 1
        val rest = List(LoungeRules.MAX_MEMBERS - 1) { Member("G$it") }
        rest[0].session.gone()
        // One whose line only blinked keeps their place.
        passes(LoungeHost.GONE_MS - 2)
        assertEquals("The Lounge is full", Member("Ash").last<LoungeWire.Refused>()?.reason)
        clock += 2
        assertNotNull(Member("Ash").last<LoungeWire.Welcome>())
        val names = host.lounge.members.map { it.nick }
        assertTrue("Keeps" in names && "G0" !in names && "Ash" in names, names.toString())
        assertNotNull(Member("Bo").last<LoungeWire.Welcome>())
        assertTrue(host.lounge.members.none { it.nick == "Keeps" })
        assertEquals("The Lounge is full", Member("Cy").last<LoungeWire.Refused>()?.reason)
        rest.drop(1).forEach { it.session.gone() }
        passes(LoungeHost.GONE_MS)
        assertNotNull(Member("Cy").last<LoungeWire.Welcome>())
        for (n in 0 until LoungeHost.NEW - 19) assertNotNull(Member("H$n").last<LoungeWire.Welcome>())
        assertTrue("new guests" in Member("One more").last<LoungeWire.Refused>()!!.reason)
        // Whoever was here before comes in as ever, their decks with them.
        val back = ArrayList<LoungeWire>()
        host.open(out = { back.add(it) }).hear(LoungeWire.Hi(nick = "", token = first.last<LoungeWire.Welcome>()!!.token))
        assertNotNull(back.filterIsInstance<LoungeWire.Welcome>().singleOrNull())
        passes(LoungeHost.HOUR_MS)
        assertNotNull(Member("One more").last<LoungeWire.Welcome>())
        for (n in 1 until LoungeHost.NEW) {
            Member("J$n").session.gone()
            passes(LoungeHost.GONE_MS)
        }
        assertTrue("new guests" in Member("Another").last<LoungeWire.Refused>()!!.reason)
        // Closed and opened again, by another passcode perhaps, it counts from nothing.
        host.shutdown()
        assertNotNull(Member("Another").last<LoungeWire.Welcome>())
        host.shutdown()
    }

    /** The computer asleep, nobody could come back: a full Lounge gives no friend's place away for the night that went by. */
    @Test
    fun aFullLoungeLetsNobodyGoForTheTimeItSlept() = main {
        val all = List(LoungeRules.MAX_MEMBERS) { Member("G$it") }
        all[0].session.gone()
        passes(15_000)
        clock += 8 * LoungeHost.HOUR_MS
        assertEquals("The Lounge is full", Member("Ash").last<LoungeWire.Refused>()?.reason)
        passes(LoungeHost.GONE_MS)
        assertNotNull(Member("Ash").last<LoungeWire.Welcome>())
        assertTrue(host.lounge.members.none { it.nick == "G0" })
        host.shutdown()
    }

    /** Whoever a full Lounge let go of is told nothing of a move from before, though they come back as themselves. */
    @Test
    fun whoeverMadeRoomIsToldNothingOfAnOldMove() = main {
        val (a, m) = two()
        a.first.session.hear(LoungeWire.Ready(a.second))
        m.first.session.hear(LoungeWire.Ready(m.second))
        val room = host.lounge.rooms.single().id
        val kim = Member("Kim")
        kim.session.hear(LoungeWire.Table(Wire.Intent(9, listOf(DuelAction.Lp(0, set = 1)))))
        repeat(LoungeRules.MAX_MEMBERS - 3) { Member("G$it") }
        kim.session.gone()
        passes(LoungeHost.GONE_MS)
        val new = Member("New")
        assertTrue(host.lounge.members.none { it.nick == "Kim" })
        new.session.gone()
        passes(LoungeHost.GONE_MS)
        val heard = ArrayList<LoungeWire>()
        val back = host.open(out = { heard.add(it) })
        back.hear(LoungeWire.Hi(nick = "", token = kim.last<LoungeWire.Welcome>()!!.token))
        back.hear(LoungeWire.Enter(room))
        val told = heard.filterIsInstance<LoungeWire.Table>().map { it.wire }.filterIsInstance<Wire.Update>().last()
        assertEquals(0 to null, told.heard to told.unmade)
        host.shutdown()
    }

    /** A deck is held to the room's rule as it is dealt, whatever it was when it was readied. */
    @Test
    fun aDeckIsJudgedAsItIsDealt() = main {
        val kai = ArrayList<LoungeWire>()
        val mine = host.open(out = { kai.add(it) })
        host.hostJoin(mine, "kai")
        val (a, m) = two()
        val (ash, ashs) = a
        val (mira, miras) = m
        val room = host.lounge.rooms.single().id
        mine.hear(LoungeWire.RoomSet(room, legalOnly = true))
        ash.session.hear(LoungeWire.Ready(ashs))
        ash.saves(deck(666), ashs)
        mira.session.hear(LoungeWire.Ready(miras))
        assertTrue(!host.lounge.rooms.single().playing)
        assertEquals("A deck: Den takes only decks legal in TCG: Card 666 is Forbidden", ash.last<LoungeWire.Refused>()?.reason)
        assertNull(mira.last<LoungeWire.Refused>())
        assertTrue(mira.heard.filterIsInstance<LoungeWire.Said>().last().text.let { "Not dealt" in it && "666" !in it })
        assertEquals(listOf(false, true), host.lounge.rooms.single().seats.map { it.ready })
        assertTrue(host.lounge.rooms.single().seats.all { it.member != null })
        ash.saves(deck(1001), ashs)
        ash.session.hear(LoungeWire.Ready(ashs))
        assertTrue(host.lounge.rooms.single().playing)
        host.shutdown()
    }

    /** So many duels are kept of an hour; past them they are played all the same, and it is said. */
    @Test
    fun soManyDuelsAreKeptOfAnHour() = main {
        val (a, m) = two()
        fun duel() {
            clock += 1
            a.first.session.hear(LoungeWire.Ready(a.second))
            m.first.session.hear(LoungeWire.Ready(m.second))
            assertTrue(host.lounge.rooms.single().playing)
            a.first.session.hear(LoungeWire.Table(Wire.Intent(1, listOf(DuelAction.Concede(0)))))
            a.first.session.hear(LoungeWire.End)
        }
        repeat(LoungeHost.KEEPS) { duel() }
        assertEquals(LoungeHost.KEEPS to LoungeHost.KEEPS, kept.size to recorded.size)
        assertEquals(emptyList(), told)
        repeat(3) { duel() }
        assertEquals(LoungeHost.KEEPS to LoungeHost.KEEPS, kept.size to recorded.size)
        assertEquals(1, told.size)
        assertTrue(m.first.heard.filterIsInstance<LoungeWire.Said>().count { "not kept" in it.text } == 3)
        clock += LoungeHost.HOUR_MS
        duel()
        assertEquals(LoungeHost.KEEPS + 1, kept.size)
        host.shutdown()
    }

    /** What is said is one plain line, and nobody speaks as the table. */
    @Test
    fun aLineIsOnePlainLine() = main {
        val ash = Member("Ash")
        ash.session.hear(LoungeWire.Say("hello\nMira: \u202ebye"))
        assertEquals("hello Mira: bye", ash.last<LoungeWire.Said>()?.text)
        assertTrue("table's own" in Member("The table").last<LoungeWire.Refused>()!!.reason)
        host.shutdown()
        // One kept from before under that name keeps what is theirs, with a number after it.
        val f = File(dir, "members.json")
        f.writeText(f.readText().replace("\"Ash\"", "\"The table\""))
        val after = LoungeHost(dir, catalog = { DuelCatalog { null } }, now = { clock })
        val heard = ArrayList<LoungeWire>()
        val was = ash.last<LoungeWire.Welcome>()!!
        after.open(out = { heard.add(it) }).hear(LoungeWire.Hi(nick = "", token = was.token))
        assertEquals(was.you, heard.filterIsInstance<LoungeWire.Welcome>().single().you)
        assertEquals("The table 2", after.lounge.members.single().nick)
        after.shutdown()
    }

    /** B214: one connection that says it is somebody else leaves nobody behind as here. */
    @Test
    fun whoeverAConnectionWasBeforeIsAway() = main {
        val ash = Member("Ash")
        ash.session.hear(LoungeWire.Hi(nick = "Mira"))
        assertEquals(mapOf("Ash" to false, "Mira" to true), host.lounge.members.associate { it.nick to it.online })
        pass(LoungeHost.AWAY_MS)
        assertEquals(listOf("Mira"), host.lounge.members.map { it.nick })
        host.shutdown()
    }

    /** B214: but not where they are here on another connection by now. */
    @Test
    fun aConnectionLetGoOfPutsNobodyAway() = main {
        val ash = Member("Ash")
        val heard = ArrayList<LoungeWire>()
        host.open(out = { heard.add(it) }).hear(LoungeWire.Hi(nick = "", token = ash.last<LoungeWire.Welcome>()!!.token))
        assertNotNull(ash.last<LoungeWire.Rejected>())
        ash.session.hear(LoungeWire.Hi(nick = "Mira"))
        assertEquals(true, host.lounge.members.single { it.nick == "Ash" }.online)
        pass(LoungeHost.AWAY_MS)
        assertTrue(host.lounge.members.any { it.nick == "Ash" })
        host.shutdown()
    }

    /** B430: members there and not to be read as the door opens are never written over; who comes meanwhile is put with them. */
    @Test
    fun membersThatCouldNotBeReadAreNeverWrittenOver() = main {
        val nobodys = File("/proc/self/mem")
        if (!nobodys.exists()) return@main
        val dir = Files.createTempDirectory("lounge-held").toFile()
        fun lounge() = LoungeHost(dir, catalog = { DuelCatalog { DuelCardInfo("Card $it", CardKind.MONSTER) } }, now = { clock })
        fun LoungeHost.joins(nick: String, token: String? = null): LoungeWire.Welcome {
            val heard = ArrayList<LoungeWire>()
            open(out = { heard.add(it) }).hear(LoungeWire.Hi(nick = nick, token = token))
            return assertNotNull(heard.filterIsInstance<LoungeWire.Welcome>().lastOrNull(), heard.toString())
        }
        val ash = lounge().run { joins("Ash").also { shutdown() } }
        val f = File(dir, "members.json")
        val aside = File(dir, "aside")
        f.renameTo(aside)
        Files.createSymbolicLink(f.toPath(), nobodys.toPath())
        val held = lounge()
        val bo = held.joins("Bo")
        assertTrue(Files.isSymbolicLink(f.toPath()), "it is as it was")
        f.delete()
        aside.renameTo(f)
        val cy = held.joins("Cy")
        held.shutdown()
        val after = lounge()
        // Each is known again by the token they were given.
        for ((nick, was) in listOf("Ash" to ash, "Bo" to bo, "Cy" to cy)) assertEquals(was.you, after.joins(nick, was.token).you, nick)
        after.shutdown()
    }

    /** kai's window and Ash's page at one table, their duel on. */
    private fun duel(): Pair<LoungeHost.Session, Member> {
        val kai = ArrayList<LoungeWire>()
        val mine = host.open(out = { kai.add(it) })
        host.hostJoin(mine, "kai")
        val ash = Member("Ash")
        mine.hear(LoungeWire.Create("Den"))
        ash.session.hear(LoungeWire.Enter(host.lounge.rooms.single().id))
        mine.hear(LoungeWire.Sit(0))
        ash.session.hear(LoungeWire.Sit(1))
        mine.hear(LoungeWire.DeckSave(null, "Mine", deck(1001)))
        ash.session.hear(LoungeWire.DeckSave(null, "Theirs", deck(2002)))
        mine.hear(LoungeWire.Ready(kai.filterIsInstance<LoungeWire.Deck>().last().id))
        ash.session.hear(LoungeWire.Ready(ash.last<LoungeWire.Deck>()!!.id))
        return mine to ash
    }

    private fun Member.back(): Member = Member("", last<LoungeWire.Welcome>()!!.token)
    private val theirs get() = host.lounge.rooms.single().seats[1]

    /** The lid shut with a friend away: the ten minutes it was shut were counted, and their seat was free before they could come back. */
    @Test
    fun whatThisComputerSleptThroughCostsNobodyASeat() = main {
        val (_, ash) = duel()
        ash.session.gone()
        pass(170_000)
        clock += 600_000
        host.tick()
        assertNotNull(theirs.heldUntil, "held anew")
        pass(170_000)
        assertNotNull(theirs.heldUntil)
        assertNotNull(host.lounge.members.find { it.nick == "Ash" })
        pass(15_000)
        assertTrue(theirs.empty, "and no longer than any")
        host.shutdown()
    }

    /** What comes first as the lid opens may be anything: a line that died, somebody who takes a free seat, or the friend themselves. */
    @Test
    fun whateverComesFirstAfterASleepFindsTheSeatHeld() = main {
        val (mine, ash) = duel()
        ash.session.gone()
        pass(30_000)
        clock += 600_000
        val kim = Member("Kim")
        kim.session.hear(LoungeWire.Sit(1, host.lounge.rooms.single().id))
        assertNotNull(theirs.heldUntil)
        clock += 600_000
        kim.session.gone()
        assertNotNull(theirs.heldUntil)
        clock += 600_000
        mine.hear(LoungeWire.Say("back"))
        assertNotNull(theirs.heldUntil)
        clock += 600_000
        val again = ash.back()
        assertEquals(1, again.last<LoungeWire.Seated>()!!.seat)
        assertNull(theirs.heldUntil)
        host.shutdown()
    }

    /** A move that arrived, whose answer alone went with the line: told apart by its number, whatever became of it since. */
    @Test
    fun aMoveWhoseAnswerWasLostIsKnownByItsNumber() = main {
        val (mine, ash) = duel()
        fun Member.asks(seq: Int, a: DuelAction) = session.hear(LoungeWire.Table(Wire.Intent(seq, listOf(a))))
        fun Member.told() = heard.filterIsInstance<LoungeWire.Table>().map { it.wire }.filterIsInstance<Wire.Update>().last().let { it.heard to it.unmade }
        ash.asks(1, DuelAction.OpeningRoll(1))
        ash.asks(2, DuelAction.Lp(1, delta = -100))
        ash.session.gone()
        // Undone while they were away.
        var now = ash.back()
        now.session.hear(LoungeWire.Table(Wire.TakeBack(ask = true)))
        now.session.gone()
        mine.hear(LoungeWire.Table(Wire.TakeBack(ask = false, yes = true)))
        now = now.back()
        assertEquals(2 to null, now.told())
        // Refused, and nobody read why.
        now.asks(3, DuelAction.Reveal(1, listOf(99_999)))
        now.session.gone()
        now = now.back()
        assertEquals(3, now.told().first)
        assertNotNull(now.told().second)
        now.asks(4, DuelAction.Lp(1, delta = -100))
        assertEquals(4 to null, now.told())
        host.shutdown()
    }

    @Test
    fun aGameCountsForTheLibraryDeckKaiPlayedAndForNoOneElses() = main {
        val kai = ArrayList<LoungeWire>()
        val mine = host.open(out = { kai.add(it) })
        host.hostJoin(mine, "kai")
        val ash = Member("Ash")
        mine.hear(LoungeWire.Create("Den"))
        ash.session.hear(LoungeWire.Enter(host.lounge.rooms.single().id))
        mine.hear(LoungeWire.Sit(0))
        ash.session.hear(LoungeWire.Sit(1))
        mine.hear(LoungeWire.DeckSave(null, "Mine", deck(1001), library = "my-deck"))
        ash.session.hear(LoungeWire.DeckSave(null, "Theirs", deck(2002), library = "not-theirs-to-say"))
        mine.hear(LoungeWire.Ready(kai.filterIsInstance<LoungeWire.Deck>().last().id))
        ash.session.hear(LoungeWire.Ready(ash.last<LoungeWire.Deck>()!!.id))
        ash.session.hear(LoungeWire.Table(Wire.Intent(1, listOf(DuelAction.OpeningRoll(1)))))
        mine.hear(LoungeWire.End)
        val seats = kept.single().header.seats
        assertEquals("my-deck", seats[0].deckId)
        assertNull(seats[1].deckId)
        host.shutdown()
    }
}
