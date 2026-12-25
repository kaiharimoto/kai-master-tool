package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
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
    private val host = LoungeHost(
        Files.createTempDirectory("lounge-members").toFile(),
        catalog = { DuelCatalog { DuelCardInfo("Card $it", CardKind.MONSTER) } },
        keep = { _, g -> kept += g },
        now = { clock },
    )

    private inner class Member(nick: String) {
        val heard = ArrayList<LoungeWire>()
        val session = host.open(out = { heard.add(it) })
        init { session.hear(LoungeWire.Hi(nick = nick)) }
        inline fun <reified T> last(): T? = heard.filterIsInstance<T>().lastOrNull()
    }

    private fun <T> main(block: () -> T): T = runBlocking { withContext(Dispatchers.Main) { block() } }

    private fun deck(card: Int) = "#main\n" + List(40) { card }.joinToString("\n") + "\n#extra\n!side\n"

    @Test
    fun whoeverIsAwayAsLongAsASeatIsHeldLeaves() = main {
        val ash = Member("Ash")
        ash.session.gone()
        clock += LoungeHost.AWAY_MS - 1
        host.tick()
        assertEquals(listOf("Ash"), host.lounge.members.map { it.nick })
        // Another browser of theirs, with no token, is told the name is taken while they may still come back.
        assertNotNull(Member("Ash").last<LoungeWire.Refused>())
        clock += 1
        host.tick()
        assertEquals(emptyList(), host.lounge.members)
        val again = Member("Ash")
        assertNotNull(again.last<LoungeWire.Welcome>())
        // Here again, they stay.
        clock += LoungeHost.AWAY_MS * 2
        host.tick()
        assertEquals(listOf("Ash"), host.lounge.members.map { it.nick })
        host.shutdown()
    }

    /** B214: a connection that says it is someone else is no longer who it was. */
    @Test
    fun aConnectionThatBecomesSomeoneElseLeavesWhoItWasAway() = main {
        val ash = Member("Ash")
        ash.session.hear(LoungeWire.Hi(nick = "Bo"))
        assertEquals(listOf("Ash" to false, "Bo" to true), host.lounge.members.map { it.nick to it.online })
        clock += LoungeHost.AWAY_MS
        host.tick()
        assertEquals(listOf("Bo"), host.lounge.members.map { it.nick })
        host.shutdown()
    }

    /** B213: the app's own window shows the decks brought the last time without another being brought. */
    @Test
    fun theAppsOwnWindowHasTheDecksBroughtBefore() = main {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val lounge = TestHolders.make(scope).lounge
            val before = lounge.host.open(out = {})
            lounge.host.hostJoin(before, "kai")
            before.hear(LoungeWire.DeckSave(null, "Lanterns", deck(1001)))
            lounge.joinAsKai()
            assertTrue("Lanterns" in assertNotNull(lounge.client).decks.map { it.name })
            lounge.host.shutdown()
        } finally {
            scope.cancel()
        }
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
