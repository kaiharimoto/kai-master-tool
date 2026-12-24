package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import java.lang.reflect.Proxy
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The bar that says who won stands over the table's top edge and never over the table (B334: on a phone it covered all of it). */
@OptIn(ExperimentalTestApi::class)
class DuelOverBarTest {
    @Test
    fun aDuelThatHasEndedLeavesItsTableInSight() = runComposeUiTest {
        val after = "New duel starts another; Undo takes it back."
        val h = Proxy.newProxyInstance(TableHost::class.java.classLoader, arrayOf(TableHost::class.java)) { _, called, _ ->
            if (called.name == "getAfterDuel") after else null
        } as TableHost
        val tall = mutableMapOf<Pair<Int, String>, Int>()
        val widths = listOf(260, 330, 380, 800)
        setContent {
            NuTheme(NuLook.LIGHT) {
                Box {
                    for (wide in widths) for (how in listOf("lp", "concede")) {
                        Box(Modifier.width(wide.dp).height(620.dp)) {
                            Box(Modifier.onSizeChanged { tall[wide to how] = it.height }) { DuelOverBar(h, DuelState(), 0 to how) }
                        }
                    }
                }
            }
        }
        waitForIdle()
        assertEquals(widths.size * 2, tall.size)
        // Each sentence is two lines at the most in the narrowest, 20 dp a line, and the two are side by side where there is room.
        assertTrue(tall.all { (at, high) -> high in 20..if (at.first == 800) 40 else 100 }, "$tall")
    }
}
