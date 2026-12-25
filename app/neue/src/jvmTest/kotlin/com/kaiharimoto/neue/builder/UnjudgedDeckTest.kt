package com.kaiharimoto.neue.builder

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.Drawer
import com.kaiharimoto.neue.shell.Drawers
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel

/** Before the card pool is there, a good deck said "40 issues" to somebody new who had just brought it in (B1014). */
@OptIn(ExperimentalTestApi::class)
class UnjudgedDeckTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun finish() = scope.cancel()

    private val pool = List(14) { Card(CardId(900_000_001 + it), "Made-up $it", "Normal Monster", "normal") }
    private val good = List(40) { CardId(900_000_001 + it / 3) }

    private fun says(cards: List<Card>, main: List<CardId>, then: ComposeUiTest.(NeueHolders) -> Unit) = runComposeUiTest {
        val h = TestHolders.make(scope, cards = cards)
        // Offline, the pool says so once it has been asked for: nothing is on its way then.
        waitUntil(timeoutMillis = 10_000) { h.builder.toast != null && !h.builder.isSyncing }
        h.builder.setCards(Deck(main))
        h.neue.drawer = Drawer.ISSUES
        setContent {
            NuTheme(NuLook.LIGHT) {
                Box(Modifier.size(1000.dp, 700.dp)) {
                    Standing(h.builder, h.neue, compact = true)
                    Drawers(h.builder, h.neue)
                }
            }
        }
        waitForIdle()
        then(h)
    }

    private fun ComposeUiTest.mentions(words: String) = onAllNodes(hasText(words, substring = true)).fetchSemanticsNodes().size

    @Test
    fun withNoPoolItIsNeitherLegalNorFailed() = says(emptyList(), good) { h ->
        assertEquals("No card pool yet", h.builder.unjudged)
        assertEquals(2, mentions("No card pool yet"), "in the bar and in Legality")
        assertEquals(0, mentions("issue") + mentions("Passcode") + mentions("Not legal") + mentions("Legal in"))
    }

    @Test
    fun aCardThePoolLacksIsToldOnceItIsThere() = says(pool, good.drop(1) + CardId(900_000_099)) { h ->
        assertNull(h.builder.unjudged)
        assertEquals(1, mentions("1 issue"))
        assertEquals(1, mentions("Passcode 900000099 is not in the card database."))
    }
}
