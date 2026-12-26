package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.zen.ZenLayer
import com.kaiharimoto.neue.zen.ZenReset
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** B966: on a phone zen's corner cut *Labels* to a letter or two, and with larger letters it and *Groups* were not there. */
@OptIn(ExperimentalTestApi::class)
class ZenCornerWordsTest {
    private val words = listOf("Leave zen", "Leave full screen", "Groups", "Labels", "Put the cards back")

    /** Where each word stands in a window [wide] and [high] dp with [letters]. */
    private fun corner(wide: Int, high: Int, letters: Float): List<Rect> {
        var found = emptyList<Rect>()
        runDesktopComposeUiTest(wide, high) {
            val zen = ZenLayer()
            zen.deep = 1f
            zen.move(3, 10f, 10f)
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, letters), LocalTouchFirst provides true, LocalPhone provides true) {
                    NuTheme(NuLook.LIGHT) {
                        Box(Modifier.requiredSize(wide.dp, high.dp)) {
                            ZenReset(zen, true, {}, true, {}, Modifier.align(Alignment.BottomEnd), always = true, onLeaveFullScreen = {})
                        }
                    }
                }
            }
            waitForIdle()
            found = words.map { onNodeWithText(it, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot }
        }
        return found
    }

    @Test
    fun everyWordIsWholeOnAPhone() {
        for (letters in listOf(1f, 1.3f)) {
            val large = corner(1_600, 900, letters)
            assertEquals(1, large.map { it.top }.distinct().size, "one line where there is room")
            for ((wide, high) in listOf(360 to 640, 411 to 914, 800 to 360)) {
                val here = corner(wide, high, letters)
                words.indices.forEach { i ->
                    assertTrue(abs(here[i].width - large[i].width) < 1f, "${words[i]} at $wide, letters $letters: ${here[i].width} of ${large[i].width}")
                    assertTrue(here[i].left >= 0 && here[i].right <= wide && here[i].bottom <= high && here[i].top >= 0, "${here[i]}")
                }
                val overlaps = here.indices.any { a -> (0 until a).any { b -> here[a].overlaps(here[b]) } }
                assertTrue(!overlaps, "$here")
            }
        }
    }
}
