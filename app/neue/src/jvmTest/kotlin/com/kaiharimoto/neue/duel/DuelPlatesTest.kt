package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.cards.PlateNumbers
import com.kaiharimoto.neue.cards.plateRow
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * B1065: on a phone a monster's plate cut its second number away. Where both do not fit, the number that battles stands alone;
 * where there is room, both; one row's plates are of one size; and a screen reader is always told both.
 */
@OptIn(ExperimentalTestApi::class)
class DuelPlatesTest {
    private val monsters = listOf(2650 to 1050, 650 to 1450, 950 to 2150, 150 to 250)

    /** The third lies in Defense Position. */
    private val lying = 2

    private inner class Host : TableHost {
        override val duel = Duels(MemoryDuelStore())
        override val cards = CardIndex.build(monsters.mapIndexed { i, (atk, def) -> Card(id = CardId(CODE + i), name = "Made-up Lantern $i", type = "Effect Monster", frameType = "effect", atk = atk, def = def, level = 4) })
        override val duelPrefs = DuelPrefs()
        override val foil = "off"
        override fun updateDuelPrefs(change: (DuelPrefs) -> DuelPrefs) = Unit
        override fun note(text: String) = Unit
        override fun menu(spec: MenuSpec) = Unit
        override val keysHere = true
        override val ai: TableAi? = null
        override val voice: TableVoice? = null
        override val cardExtra: (@Composable (Card) -> Unit)? = null
    }

    /**
     * What each plate of the row shows, whole, and where its words stand; none where no plate is drawn. A screen reader is told
     * both numbers, either way.
     */
    private fun plates(wide: Int, high: Int, letters: Float, form: FormFactor): List<Pair<String, Rect>> {
        val at = "$wide by $high, letters $letters"
        val out = mutableListOf<Pair<String, Rect>>()
        runDesktopComposeUiTest(wide, high) {
            val h = Host()
            val d = h.duel
            d.start(DuelHeader("plates", 3, listOf(SeatSetup("One", List(40) { CODE + it % monsters.size }), SeatSetup("Two", List(40) { CODE }))))
            monsters.indices.forEach { i ->
                val uid = d.game!!.state.let { s -> s.cards.values.first { it.code == CODE + i && it.owner == 0 && s.placeOf(it.uid) !is Place.Zone }.uid }
                val position = if (i == lying) CardPosition.FACE_UP_DEF else CardPosition.FACE_UP_ATK
                check(d.act(listOf(DuelAction.Move(uid, Place.Zone(0, ZoneKind.MONSTER, i), position)), 0)) { "${d.problem}" }
            }
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, letters), LocalTouchFirst provides true, LocalPhone provides (form == FormFactor.PHONE)) {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.requiredSize(wide.dp, high.dp)) { d.game?.let { DuelPlayArea(h, d, it, form, phone = form == FormFactor.PHONE) } } }
                }
            }
            waitForIdle()
            monsters.forEach { (atk, def) ->
                val told = onAllNodes(hasContentDescription(PlateNumbers("$atk", "$def", false).said)).fetchSemanticsNodes().size
                val texts = listOf("$atk", "$def").flatMap { n -> onAllNodesWithText(n, useUnmergedTree = true).fetchSemanticsNodes().map { n to it } }
                texts.forEach { (n, node) ->
                    val laid = mutableListOf<TextLayoutResult>().also { node.config[SemanticsActions.GetTextLayoutResult].action!!(it) }.single()
                    assertTrue(!laid.isLineEllipsized(0) && node.size.width >= laid.getLineRight(0).toInt(), "$at: $n of $atk / $def is cut")
                }
                assertEquals(if (texts.size == 2) 0 else 1, told, "$at: $atk / $def told in words where it does not show both")
                if (texts.isNotEmpty()) out += texts.joinToString(" / ") { it.first } to texts.first().second.boundsInRoot
            }
        }
        return out
    }

    @Test
    fun aPhonesPlatesShowTheNumberThatBattlesWhole() {
        val found = plates(411, 890, 1f, FormFactor.PHONE).map { it.first }
        assertEquals(listOf("2650", "650", "2150", "150"), found)
    }

    @Test
    fun aRowsPlatesAreOneSizeAndOnOneLine() {
        for ((wide, high, letters) in listOf(Triple(411, 890, 1f), Triple(411, 890, 1.3f), Triple(1280, 800, 1f), Triple(1280, 800, 1.3f), Triple(800, 1280, 1.3f))) {
            val phone = wide == 411
            val found = plates(wide, high, letters, if (phone) FormFactor.PHONE else FormFactor.TABLET)
            val at = "$wide by $high, letters $letters"
            assertEquals(monsters.size, found.size, at)
            val stand = found.filterIndexed { i, _ -> i != lying }.map { it.second }
            assertEquals(1, stand.map { it.top to it.bottom }.distinct().size, "$at: $found")
            assertEquals(1, found.map { it.second.height }.distinct().size, "$at: $found")
        }
    }

    /** Both wherever they fit whole, the number that battles where they do not, and larger letters need more room. */
    @Test
    fun aTabletAndADeskShowBothWhereThereIsRoom() {
        assertEquals(listOf("2650", "650 / 1450", "950 / 2150", "150 / 250"), plates(1280, 800, 1f, FormFactor.TABLET).map { it.first })
        assertEquals(listOf("2650", "650", "950 / 2150", "150"), plates(1280, 800, 1.3f, FormFactor.TABLET).map { it.first })
        assertEquals(monsters.map { (atk, def) -> "$atk / $def" }, plates(1920, 1080, 1f, FormFactor.DESK).map { it.first })
    }

    /** At 360 dp a card is narrower than a plate is drawn on, and its numbers are told all the same. */
    @Test
    fun theSmallestPhoneTellsThemWithoutAPlate() {
        assertEquals(emptyList(), plates(360, 700, 1f, FormFactor.PHONE))
    }

    /** Which number stands alone, and what one narrow card does to its row. */
    @Test
    fun theOneThatBattlesAndARowOfOneSize() = runDesktopComposeUiTest(400, 400) {
        var narrow = emptyList<PlateNumbers>()
        var mixed = emptyList<PlateNumbers>()
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f)) {
                NuTheme(NuLook.LIGHT) {
                    narrow = plateRow(listOf(PlateNumbers("2700", "1000", false) to 38f, PlateNumbers("600", "1400", true) to 38f, PlateNumbers("1800", null, true) to 38f))
                    mixed = plateRow(listOf(PlateNumbers("2700", "1000", false) to 120f, PlateNumbers("2600", "1400", true) to 76f))
                }
            }
        }
        waitForIdle()
        assertEquals(listOf(true to "2700", true to "1400", false to "1800"), narrow.map { it.alone to it.battles })
        assertTrue(narrow.none { it.text })
        assertTrue(mixed.none { it.alone } && mixed.none { it.text }, "$mixed")
    }

    private companion object {
        const val CODE = 900_004_100
    }
}
