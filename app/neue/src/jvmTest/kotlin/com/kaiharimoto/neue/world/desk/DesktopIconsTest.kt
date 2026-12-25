package com.kaiharimoto.neue.world.desk

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.v2.runComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.world.desk.DeskGrid
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlin.test.Test
import kotlin.test.assertEquals

/** The desktop's icons, dragged by a mouse: each lands in the cell it was let go over, whatever it did before. */
@OptIn(ExperimentalTestApi::class)
class DesktopIconsTest {
    private fun onTheDesk(width: Int, height: Int, body: ComposeUiTest.(NeueHolders) -> Unit) = runComposeUiTest {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Main), cards = emptyList())
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f)) {
                NuTheme(NuLook.LIGHT) { Box(Modifier.requiredSize(width.dp, height.dp)) { WorldDeskPage(h) } }
            }
        }
        waitForIdle()
        body(h)
    }

    /** From the middle of one cell's tile to the middle of another's, a few pixels at a time. */
    private fun ComposeUiTest.drag(h: NeueHolders, from: Pair<Int, Int>, to: Pair<Int, Int>) {
        fun middle(c: Pair<Int, Int>): Offset {
            val tall = h.world.desk.area.full.h
            return Offset((DeskGrid.left(c.first) + 44).toFloat(), (DeskGrid.top(c.first, tall) + DeskGrid.TILE_H * c.second + 24).toFloat())
        }
        val (a, b) = middle(from) to middle(to)
        onRoot().performMouseInput {
            moveTo(a)
            press()
            for (i in 1..40) moveTo(a + (b - a) * (i / 40f))
            release()
        }
        waitForIdle()
    }

    private fun cell(h: NeueHolders, app: String) = h.world.desk.desk.icons.first { it.app == app }.let { it.col to it.row }

    @Test
    fun anIconDraggedASecondTimeStartsFromWhereItStands() = onTheDesk(1024, 640) { h ->
        drag(h, 0 to 0, 5 to 2)
        assertEquals(5 to 2, cell(h, "files"))
        drag(h, 5 to 2, 6 to 2)
        assertEquals(6 to 2, cell(h, "files"))
    }

    @Test
    fun theLastBuiltInStandsOverTheTaskbarOnAShortDesktop() = onTheDesk(1024, 632) { h ->
        drag(h, 1 to 0, 4 to 1)
        assertEquals(4 to 1, cell(h, "effects"))
    }
}
