package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.neue.builder.PoolSearchLine
import com.kaiharimoto.neue.builder.SEARCH_FIELD_MIN
import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The pool's search field takes a finger (slice 4a's emulator walk, the coordinator's ask): on the tablet's narrow pool,
 * Hide, Filters and Advanced once took the whole row and left the field no width, so a tap meant for it opened the
 * filters. Laid out at the tablet's, the phone dock's and the desk's widths, the field keeps at least [SEARCH_FIELD_MIN]
 * across and, to a finger, [TouchMetrics.MIN_PITCH] down; a finger's tap on its centre focuses it and presses nothing
 * else. The desk keeps board `01-builder`'s one line.
 */
@OptIn(ExperimentalTestApi::class)
class PoolSearchTargetTest {
    private class Seen { var filters = false; var advanced = false; var hide = false; var focused = false }

    private fun SemanticsNode.words(): String =
        (config.getOrNull(SemanticsProperties.ContentDescription).orEmpty() + config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text })
            .joinToString(" ")

    private fun lay(widthDp: Int, touch: Boolean, phone: Boolean, oneLine: Boolean? = null) = runComposeUiTest {
        val seen = Seen()
        setContent {
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalTouchFirst provides touch, LocalHardwareKeyboard provides !touch) {
                    Box(Modifier.width(widthDp.dp)) {
                        PoolSearchLine(
                            query = "",
                            onQuery = {},
                            placeholder = "Search 14,711 cards",
                            touch = touch,
                            phone = phone,
                            facets = 0,
                            filtersOpen = false,
                            onFilters = { seen.filters = true },
                            onAdvanced = { seen.advanced = true },
                            onHide = { seen.hide = true },
                            onFocusChange = { seen.focused = it },
                        )
                    }
                }
            }
        }
        val at = "at $widthDp dp" + (if (phone) " on a phone" else if (touch) " on a tablet" else " on the desk")
        val field = onNode(hasSetTextAction()).fetchSemanticsNode().boundsInRoot
        val d = density.density
        assertTrue(field.width / d >= SEARCH_FIELD_MIN.value - 0.5f, "the field is ${field.width / d} dp across $at")
        if (touch) assertTrue(field.height / d >= TouchMetrics.MIN_PITCH - 0.5f, "the field is ${field.height / d} dp down $at")
        if (oneLine != null) {
            val filters = onNode(SemanticsMatcher("Filters") { it.words().startsWith("Filters") }).fetchSemanticsNode().boundsInRoot
            val same = abs(filters.center.y - field.center.y) < 2f
            assertTrue(same == oneLine, if (oneLine) "the desk's search broke its line $at" else "the words stayed beside the field $at")
        }
        onRoot().performTouchInput { click(field.center) }
        waitForIdle()
        assertTrue(seen.focused, "a finger's tap on the field did not focus it $at")
        assertFalse(seen.filters || seen.advanced || seen.hide, "a tap on the field pressed a word beside it $at")
    }

    @Test
    fun aTabletsNarrowPoolLeavesTheFieldAFingersRoom() {
        // The pool's head on the emulator's tablet (1280 × 800 dp) is about 256 dp across; narrower and wider round it.
        lay(240, touch = true, phone = false, oneLine = false)
        lay(256, touch = true, phone = false, oneLine = false)
        lay(288, touch = true, phone = false)
    }

    @Test
    fun aPhonesDockLeavesTheFieldAFingersRoom() {
        // 360 dp, the least phone, less the dock's two margins.
        lay(336, touch = true, phone = true)
        lay(392, touch = true, phone = true)
    }

    @Test
    fun theDeskKeepsItsOneLine() {
        // The pool's head as the desk draws it at 1920 × 1080.
        lay(372, touch = false, phone = false, oneLine = true)
    }
}
