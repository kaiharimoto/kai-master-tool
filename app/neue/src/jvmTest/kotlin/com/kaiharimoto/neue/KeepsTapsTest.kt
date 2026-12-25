package com.kaiharimoto.neue

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.keepsTaps
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The paper of a head over a scroll: a tap presses nothing under it, and a finger or a wheel begun on it scrolls (B897). */
class KeepsTapsTest {
    private class Seen { var scrolled = 0; var pressed = 0 }

    private fun run(head: Modifier, type: PointerType, gesture: ((PointerEventType, Float, Float) -> Unit) -> Unit): Seen {
        val seen = Seen()
        lateinit var state: ScrollState
        val scene = ImageComposeScene(200, 400, Density(1f))
        scene.setContent {
            state = rememberScrollState()
            Box(Modifier.fillMaxSize()) {
                Column(Modifier.fillMaxSize().verticalScroll(state)) {
                    Box(Modifier.fillMaxWidth().height(2400.dp).clickable { seen.pressed++ })
                }
                Box(Modifier.fillMaxWidth().height(80.dp).background(Color.White).then(head))
            }
        }
        var t = 0L
        fun frame() { scene.render(t * 1_000_000L) }
        frame()
        gesture { event, x, y ->
            t += 16
            val turn = if (event == PointerEventType.Scroll) Offset(0f, 3f) else Offset.Zero
            scene.sendPointerEvent(event, Offset(x, y), scrollDelta = turn, timeMillis = t, type = type)
            frame()
        }
        repeat(30) { t += 16; frame() }
        seen.scrolled = state.value
        scene.close()
        return seen
    }

    private fun tap(y: Float): ((PointerEventType, Float, Float) -> Unit) -> Unit = { f ->
        f(PointerEventType.Press, 100f, y)
        f(PointerEventType.Move, 101f, y + 1f)
        f(PointerEventType.Release, 101f, y + 1f)
    }

    @Test
    fun aTapOnItPressesNothingUnderIt() {
        assertEquals(1, run(Modifier, PointerType.Touch, tap(30f)).pressed, "paper alone lets it through")
        assertEquals(0, run(Modifier.keepsTaps(), PointerType.Touch, tap(30f)).pressed)
        assertEquals(1, run(Modifier.keepsTaps(), PointerType.Touch, tap(200f)).pressed, "the page below it is pressed as before")
    }

    @Test
    fun aFingerAndAWheelBegunOnItScroll() {
        val finger = run(Modifier.keepsTaps(), PointerType.Touch) { f ->
            f(PointerEventType.Press, 100f, 70f)
            var y = 70f
            while (y > -150f) { y -= 4f; f(PointerEventType.Move, 100f, y) }
            f(PointerEventType.Release, 100f, y)
        }
        assertTrue(finger.scrolled > 150, "${finger.scrolled}")
        assertEquals(0, finger.pressed)
        assertTrue(run(Modifier.keepsTaps(), PointerType.Mouse) { f -> f(PointerEventType.Scroll, 100f, 30f) }.scrolled > 0)
    }
}
