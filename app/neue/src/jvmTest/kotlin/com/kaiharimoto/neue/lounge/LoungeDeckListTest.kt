package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.model.CardId
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** However often a member asks for their decks, each is read and checked once, until it or the rules are others. */
class LoungeDeckListTest {
    private var mark = 1
    private var legal = true
    private var checked = 0
    private val heard = mutableListOf<LoungeWire>()
    private val catalog = DuelCatalog { DuelCardInfo("Card $it", CardKind.MONSTER) }

    private fun <T> main(block: () -> T): T = runBlocking { withContext(Dispatchers.Main) { block() } }

    @Test
    fun aListAskedForAgainChecksNoDeckAgain() {
        val dir = Files.createTempDirectory("lounge-list").toFile()
        val host = LoungeHost(dir, catalog = { catalog }, keep = { _, _ -> }, legality = {
            if (!legal) null else LoungeLegality("TCG", mark) { d -> checked++; if (CardId(13) in d.main) listOf("Unlucky is Forbidden") else emptyList() }
        })
        try {
            val ash = main { host.open(out = { heard += it }) }
            main { ash.hear(LoungeWire.Hi(nick = "Ash")) }
            fun save(card: Int, id: String? = null) = main { ash.hear(LoungeWire.DeckSave(id, "Deck $card", "#main\n$card\n")) }
            fun list(): Pair<LoungeWire.DeckList, Int> {
                checked = 0
                main { ash.hear(LoungeWire.Decks) }
                return heard.filterIsInstance<LoungeWire.DeckList>().last() to checked
            }
            listOf(13, 14, 15).forEach { save(it) }
            val first = list().first
            assertEquals(2, first.decks.count { it.legal })
            repeat(32) { assertEquals(first to 0, list()) }
            // One changed is checked, and it alone, though it is as long as it was and written within the same moment.
            val forbidden = first.decks.single { !it.legal }.id
            checked = 0
            save(16, forbidden)
            assertEquals(1, checked)
            assertTrue(list().let { (now, none) -> none == 0 && now.decks.size == 3 && now.decks.all { it.legal } })
            main { ash.hear(LoungeWire.DeckDelete(forbidden)) }
            assertTrue(list().let { (now, none) -> none == 0 && now.decks.size == 2 })
            // Other rules: every one again.
            mark = 2
            assertEquals(2, list().second)
            legal = false
            assertTrue(list().first.decks.all { it.legal })
            legal = true
            assertEquals(2, list().second)
        } finally {
            main { host.shutdown() }
            dir.deleteRecursively()
        }
    }

    @Test
    fun aDeckTooLargeForTheTableIsToldThatAlone() {
        val dir = Files.createTempDirectory("lounge-large").toFile()
        val host = LoungeHost(dir, catalog = { catalog }, keep = { _, _ -> }, legality = {
            LoungeLegality("TCG", mark) { d -> checked++; listOf("${d.main.size} cards") }
        })
        try {
            val ash = main { host.open(out = { heard += it }) }
            main { ash.hear(LoungeWire.Hi(nick = "Ash")) }
            fun check(cards: Int): List<String> {
                main { ash.hear(LoungeWire.Check("#main\n" + (1..cards).joinToString("\n"))) }
                return heard.filterIsInstance<LoungeWire.Checked>().last().issues
            }
            assertEquals(listOf("40 cards"), check(40))
            assertEquals(1, checked)
            assertTrue(check(5_000).single().startsWith("That deck is too large"))
            assertEquals(1, checked)
        } finally {
            main { host.shutdown() }
            dir.deleteRecursively()
        }
    }
}
