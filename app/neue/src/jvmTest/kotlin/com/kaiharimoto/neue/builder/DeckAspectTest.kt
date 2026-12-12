package com.kaiharimoto.neue.builder

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.PaneBudget
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Every card of the deck is drawn at a card's own shape, 59:86, in every section, at every window (kai, 2026-12-08: "the
 * side deck foils seem to be warped and wrong"). From slice 4c to slice 8 part one each section drew 12 dp of space where
 * its rule had been while the fitter counted none, so the column ran 36 dp short and the side deck, laid out last, was
 * pressed into what was left: 62 × 68 where the extra deck's cards were 64 × 90.
 *
 * The real [DeckColumn] is composed on a full deck at the desk's, a short window's, a narrow window's and a phone's sizes,
 * plain and with its groups out, and each card is read by its name: its shape a card's within the pixel the slots round
 * to, none in the paper kept under the deck, and no card over another. A card now keeps its shape whatever room it is
 * given, so a column that runs short shows as cards in that paper rather than as squashed cards.
 */
@OptIn(ExperimentalTestApi::class)
class DeckAspectTest {
    private val mainIds = listOf(14558127, 27204311, 23434538, 10045474, 55144522, 12580477)
    private val names = setOf(
        "Ash Blossom & Joyous Spring", "Nibiru, the Primal Being", "Maxx \"C\"", "Accesscode Talker",
        "Infinite Impermanence", "Pot of Greed", "Raigeki",
    )

    private fun deck() = Deck(
        main = List(40) { CardId(mainIds[it % mainIds.size]) },
        extra = List(15) { CardId(86066372) },
        side = List(15) { CardId(mainIds[(it + 2) % mainIds.size]) },
    )

    private fun cardsAt(
        width: Int, height: Int, density: Float = 1f, groups: String? = null,
        phone: Boolean = false, enlarged: Boolean = false, mainCount: Int = 40,
    ) {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            runSkikoComposeUiTest(Size(width.toFloat(), height.toFloat()), Density(density)) {
                mainClock.autoAdvance = false
                val h = TestHolders.make(scope)
                h.builder.setCards(deck().copy(main = List(mainCount) { CardId(mainIds[it % mainIds.size]) }))
                if (groups != null) {
                    h.builder.updateGroups {
                        DeckGroups(
                            groups = listOf(DeckGroup("s", "Starters", 0, 0), DeckGroup("h", "Handtraps", 1, 1)),
                            assignments = mapOf(CardId(14558127) to "h", CardId(27204311) to "h", CardId(55144522) to "s", CardId(12580477) to "s"),
                        )
                    }
                    h.builder.useLens(Lens.ROLES)
                    h.neue.update(persist = false) { it.copy(groupArrangement = groups) }
                }
                if (phone) {
                    h.neue.formOverride = FormFactor.PHONE
                    h.neue.form = FormFactor.PHONE
                    h.neue.posture = Posture.TALL
                    h.neue.touchOverride = true
                    if (enlarged) h.neue.update(persist = false) { it.copy(phoneOverview = false) }
                }
                setContent {
                    NuTheme(NuLook.LIGHT) {
                        DeckColumn(h.builder, h.neue, h.drag, Modifier.fillMaxSize(), groupsBeside = !phone)
                    }
                }
                mainClock.advanceTimeBy(2_000)
                waitForIdle()
                val root = onRoot().fetchSemanticsNode().boundsInRoot
                val cards = onAllNodesMatching()
                    .fetchSemanticsNodes()
                    .map {
                        // Inspect the real layout bounds to catch a card hanging out of the viewport.
                        val bounds = if (phone) {
                            Rect(it.positionInRoot, Size(it.size.width.toFloat(), it.size.height.toFloat()))
                        } else it.boundsInRoot
                        it.config.getOrNull(SemanticsProperties.ContentDescription)?.firstOrNull() to bounds
                    }
                    .filter { (name, _) -> name in names }
                    // A card's name is said by its cursor and again by what it wraps, on one box: each card once.
                    .distinctBy { (_, box) -> box }
                val where = "${width}x$height at $density${groups?.let { ", groups $it" } ?: ""}${if (phone) ", a phone" else ""}"
                assertEquals(mainCount + 30, cards.size, "every card of the deck drawn ($where)")
                cards.forEach { (name, box) ->
                    // The slots round each edge to the pixel, so a card may be a pixel off either way.
                    val tolerance = 1.5f / box.height + 1.5f * box.width / (box.height * box.height)
                    assertTrue(
                        abs(box.width / box.height - CARD_RATIO) <= tolerance,
                        "$name drawn ${box.width} × ${box.height}, not a card's shape ($where)",
                    )
                    if (phone) {
                        if (enlarged) assertTrue(box.width >= 48f * density - 1, "$name too narrow to touch ($where)")
                        else assertTrue(box.top >= root.top && box.bottom <= root.bottom, "$name outside the overview $box ($where)")
                        assertTrue(box.left >= root.left && box.right <= root.right, "$name too wide for the phone ($where)")
                    } else {
                        val foot = root.bottom - PaneBudget.FOOT / 2f * density
                        assertTrue(box.bottom <= foot + 0.5f, "$name drawn into the paper under the deck: ${box.bottom} > $foot ($where)")
                    }
                }
                val boxes = cards.map { it.second }
                if (enlarged) {
                    assertTrue(boxes.any { it.top in root.top..root.bottom })
                    assertTrue(boxes.any { it.top > root.bottom }, "an enlarged deck scrolls ($where)")
                }
                boxes.forEachIndexed { i, a ->
                    boxes.drop(i + 1).forEach { b ->
                        assertTrue(!a.inset(1f).overlaps(b.inset(1f)), "two cards over each other: $a and $b ($where)")
                    }
                }
            }
        } finally {
            scope.cancel()
        }
    }

    private fun androidx.compose.ui.test.ComposeUiTest.onAllNodesMatching() =
        onAllNodes(SemanticsMatcher("has a name") { it.config.getOrNull(SemanticsProperties.ContentDescription) != null }, useUnmergedTree = true)

    private fun Rect.inset(by: Float) = Rect(left + by, top + by, right - by, bottom - by)

    @Test
    fun theDesksDeck() = cardsAt(1060, 1000)

    @Test
    fun aShortWindowsDeck() = cardsAt(1400, 620)

    @Test
    fun aNarrowWindowsDeck() = cardsAt(640, 1000)

    @Test
    fun theDeckFitted() = cardsAt(1060, 1000, groups = "FITTED")

    @Test
    fun theDeckSeparate() = cardsAt(1060, 1000, groups = "SEPARATE")

    @Test
    fun theDeckAsIs() = cardsAt(1060, 1000, groups = "AS_IS")

    @Test
    fun aPhonesDeck() = cardsAt(1080, 884, density = 2.625f, phone = true)

    @Test
    fun aNarrowGroupedPhone() = cardsAt(720, 524, density = 2f, phone = true, groups = "FITTED")

    @Test
    fun theOverviewIncludesSideWithSeparateGroups() = cardsAt(720, 524, density = 2f, phone = true, groups = "SEPARATE")

    @Test
    fun theOverviewIncludesSideWithSixtyMainCards() = cardsAt(720, 524, density = 2f, phone = true, groups = "AS_IS", mainCount = 60)

    @Test
    fun aPhoneCanStillEnlargeTheCards() = cardsAt(720, 1280, density = 2f, phone = true, groups = "FITTED", enlarged = true)
}
