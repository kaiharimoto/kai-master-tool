package com.kaiharimoto.neue.operator

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.Withheld
import com.kaiharimoto.mastertool.core.operator.ShotBox
import com.kaiharimoto.neue.ai.SecretField
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A key on the screen, shown at the person's word or as dots, is covered in the operator's picture and withheld from its tree. */
@OptIn(ExperimentalTestApi::class)
class KeysOnScreenTest {
    /** How many colours stand in [part] of the window whose first field holds [key], shown when [show]; and in the plain field under it. */
    private fun ink(key: String, show: Boolean): Pair<Int, Int> {
        val window = object : WindowCapture() {}
        val scope = CoroutineScope(Dispatchers.Default)
        var colours = 0 to 0
        try {
            runComposeUiTest {
                setContent {
                    NuTheme(NuLook.LIGHT) {
                        Box(Modifier.size(600.dp, 200.dp)) {
                            window.Surface {
                                Column {
                                    Box(Modifier.width(400.dp).height(60.dp)) { SecretField(key, {}, "Paste it here") }
                                    Field("Lantern", {}, Modifier.width(300.dp))
                                }
                            }
                        }
                    }
                }
                if (show) onNodeWithText("Show").performClick()
                waitForIdle()
                val came = scope.async { window.shot(600, ShotBox(0, 0, 600, 200)) }
                waitUntil(timeoutMillis = 10_000) { came.isCompleted }
                @Suppress("OPT_IN_USAGE") val shot = came.getCompleted().getOrThrow()
                val pixels = shot.pixels!!
                fun count(x: IntRange, y: IntRange) = y.flatMap { r -> x.map { pixels[r * 600 + it] } }.toSet().size
                val spot = window.keys.spots().singleOrNull()?.at
                colours = (spot?.let { count(it.left.toInt()..it.right.toInt() - 1, it.top.toInt()..it.bottom.toInt() - 1) } ?: count(0..300, 0..59)) to count(0..200, 61..88)
            }
        } finally {
            scope.cancel()
        }
        return colours
    }

    @Test
    fun aKeyIsCoveredInThePictureShownOrNot() {
        for (show in listOf(false, true)) {
            val (key, plain) = ink("made-up-key-0123", show)
            assertEquals(1, key, "one flat box over it, shown: $show")
            assertTrue(plain > 2, "what is no key is seen")
        }
        // An empty one holds nothing, and its placeholder may be read.
        assertTrue(ink("", show = false).first > 2)
    }

    @Test
    fun aKeyIsWithheldFromTheTreeHoweverShort() {
        val keys = listOf("ab", "made-up-key-0123")
        assertEquals(Withheld.KEY, WindowSight.seen("ab", keys))
        assertEquals(Withheld.KEY, WindowSight.seen("made-up-key-0123", keys))
        assertEquals(Withheld.KEY, WindowSight.seen("Key made-up-key-0123, text", keys))
        assertEquals(Withheld.KEY, WindowSight.seen("\u2022".repeat(16), keys))
        assertEquals("a cabin", WindowSight.seen("a cabin", keys))
        assertEquals("", WindowSight.seen("", keys))
    }
}
