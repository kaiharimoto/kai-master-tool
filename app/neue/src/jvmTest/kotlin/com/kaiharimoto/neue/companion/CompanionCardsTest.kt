package com.kaiharimoto.neue.companion

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasImeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.motion.DeskLean
import com.kaiharimoto.mastertool.core.motion.Tilt
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.math.cos
import kotlin.math.sin
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class CompanionCardsTest {
    private val main = Card(CardId(10), "Morning Star", "Effect Monster", "effect", alternateIds = listOf(CardId(99)))
    private val extra = Card(CardId(11), "Evening Star", "Xyz Monster", "xyz", level = 4, atk = 2400, def = -1)
    private val side = Card(CardId(12), "Falling Star", "Trap Card", "trap")

    @Test fun oneEntryPerIdentityAcrossTheWholeDeckIncludingAlternatePrintings() {
        val index = CardIndex.build(listOf(side, extra, main))
        val deck = Deck(
            main = listOf(CardId(99), main.id, main.id),
            extra = listOf(extra.id, extra.id),
            side = listOf(main.id, side.id, extra.id, CardId(77), CardId(77)),
        )
        assertEquals(CompanionGallery(listOf(main, extra, side), missing = 1), companionGallery(index, deck))
        assertEquals(index.cards, companionGallery(index, null).cards)
        assertTrue(companionGallery(index, Deck.EMPTY).cards.isEmpty())
        assertEquals(listOf(main), companionSearch(index, "00000099"))
    }

    @Test fun aNameSearchIncludesEveryMatchEvenBeyondTheBuildersFirstPage() {
        val pool = List(160) { main.copy(id = CardId(it + 100), name = "Morning Star $it", alternateIds = emptyList()) }
        val index = CardIndex.build(pool + extra)
        assertEquals(160, companionSearch(index, "morning").size)
        assertEquals(extra, companionSearch(index, "evening star").first())
        assertTrue(companionSearch(index, "morning") { true }.isEmpty())
    }

    @Test fun statsKeepRanksUnknownValuesAndLinkMonstersWithoutDefense() {
        assertEquals("Rank 4 · ATK 2400 · DEF ?", companionCardStats(extra))
        assertEquals("Scale 8 · ATK ? · DEF ?", companionCardStats(main.copy(pendulumScale = 8)))
        assertEquals("Link 3 · ATK 0", companionCardStats(main.copy(linkValue = 3, atk = 0)))
        assertEquals("", companionCardStats(side))
    }

    @Test fun gyroRespondsToAnUprightTurnAndResetsWhenTheDisplayRotatesOrResumes() {
        fun upright(yaw: Float) = floatArrayOf(
            cos(yaw), 0f, sin(yaw),
            sin(yaw), 0f, -cos(yaw),
            0f, 1f, 0f,
        )
        val sensor = CompanionTilt()
        assertEquals(Tilt.LEVEL, sensor.sample(upright(0f), 0, 0f))
        var turn = Tilt.LEVEL
        repeat(12) { turn = sensor.sample(upright(0.2f), 0, 0.02f) }
        assertTrue(turn.x in 0.3f..1f)
        assertEquals(0f, turn.y, 0.01f)
        val light = turn.companionPose().light(DeskLean.MAX_DEGREES)
        assertTrue(light.first < -0.25f)
        assertEquals(0f, light.second, 0.01f)
        assertEquals(0f, sensor.sample(upright(0.2f), 1, 0.02f).x, 0.01f)
        repeat(12) { turn = sensor.sample(upright(0f), 1, 0.02f) }
        assertTrue(turn.y in 0.3f..1f)
        assertTrue(turn.companionPose().light(DeskLean.MAX_DEGREES).second < -0.25f)
        assertEquals(0f, sensor.sample(upright(0f), 1, 0f).y, 0.01f)
    }

    @Test fun phoneHidesOtherCardsInTheOfflineTextViewAndFindsAnOpponentsCard() = runComposeUiTest {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val reader = CompanionCardReader()
            val deck = Deck(main = listOf(CardId(14558127)), side = listOf(CardId(10045474)))
            setContent {
                NuTheme(NuLook.LIGHT) {
                    CompositionLocalProvider(LocalPhone provides true, LocalTouchFirst provides true) {
                        Box(Modifier.requiredSize(360.dp, 720.dp)) {
                            CompanionCards(h, deck, reader, Modifier.fillMaxSize()) { reader.minimize() }
                        }
                    }
                }
            }
            onNode(hasText("Infinite Impermanence") and hasClickAction()).performClick()
            onNodeWithText("Text of Infinite Impermanence.").assertExists()
            onNodeWithText("Card image unavailable").assertExists()
            onNodeWithText("Ash Blossom & Joyous Spring", useUnmergedTree = true).assertDoesNotExist()
            onNodeWithText("Text of Infinite Impermanence.").performClick()
            val search = onNode(hasImeAction(ImeAction.Search))
            search.performClick()
            search.performTextReplacement("accesscode")
            val opponent = hasText("Accesscode Talker") and hasClickAction()
            waitUntil(timeoutMillis = 5_000) { onAllNodes(opponent).fetchSemanticsNodes().isNotEmpty() }
            onNode(opponent).performClick()
            onNodeWithText("Text of Accesscode Talker.").assertExists()
            onNodeWithText("Link 4 · ATK 0").assertExists()
            onNodeWithText("Done").performClick()
            runOnIdle {
                assertFalse(reader.showing)
                assertTrue(h.builder.deck.isEmpty)
            }
        } finally {
            scope.cancel()
        }
    }
}
