package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.net.Wire
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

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
