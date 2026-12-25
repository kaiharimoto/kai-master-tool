package com.kaiharimoto.mastertool.core.input

import com.kaiharimoto.mastertool.core.input.TriangleCursor.Pointer
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.hypot
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class TriangleCursorTest {
    private val button = CursorTarget(CursorMode.POINTER, CursorBox(100f, 100f, 80f, 24f))

    @Test
    fun theTriangleIsSixteenTallElevenAcrossItsTipTheHotspotLeaningLeft() {
        val p = TriangleCursor.triangle()
        assertEquals(0f to 0f, p[0] to p[1], "the tip is the hotspot")
        val baseX = (p[2] + p[4]) / 2f
        val baseY = (p[3] + p[5]) / 2f
        assertEquals(16f, hypot(baseX, baseY), 1e-3f)
        assertEquals(11f, hypot(p[2] - p[4], p[3] - p[5]), 1e-3f)
        // The body runs down and to the right of the tip: it points up and to the left, as a pointer does, 20° off true.
        val lean = atan2(baseX.toDouble(), baseY.toDouble()) * 180.0 / PI
        assertEquals(20.0, lean, 1e-3)
        // Nothing of it stands left of or above its tip by more than a hair: the tip is the corner a pointer reaches with.
        assertTrue((0 until 3).all { p[it * 2] > -0.5f && p[it * 2 + 1] >= 0f })
    }

    @Test
    fun aCaptionStandsAtItsTargetsFootPastThePointerAndNeverMovesWhileThePointerStaysOnIt() {
        val (x, y) = TriangleCursor.captionAt(button.bounds, byPointer = false, x = 120f, y = 110f, capW = 90f, capH = 16f, windowWidth = 1920f, windowHeight = 1080f)
        assertEquals(120f + TriangleCursor.BESIDE, x)
        assertEquals(124f + TriangleCursor.GAP, y)
        // The same target, the pointer elsewhere on it: placed once, so the layer has nothing to redraw (CURSOR.md).
        assertFalse(TriangleCursor.byPointer(CursorMode.POINTER, button))
    }

    @Test
    fun aWideTargetsCaptionFollowsThePointerInStepsOfALine() {
        val row = CursorTarget(CursorMode.POINTER, CursorBox(0f, 200f, 600f, 24f), caption = "Open")
        val card = CursorTarget(CursorMode.POINTER, CursorBox(0f, 0f, 100f, 146f), caption = "Open it large", emphasis = true)
        assertTrue(TriangleCursor.byPointer(CursorMode.POINTER, row))
        assertTrue(TriangleCursor.byPointer(CursorMode.POINTER, card))
        assertTrue(TriangleCursor.byPointer(CursorMode.TEXT, button.copy(mode = CursorMode.TEXT)))
        assertFalse(TriangleCursor.stepped(300f, 210f, 323f, 210f))
        assertFalse(TriangleCursor.stepped(300f, 210f, 277f, 233f))
        assertTrue(TriangleCursor.stepped(300f, 210f, 324f, 210f))
        assertTrue(TriangleCursor.stepped(300f, 210f, 300f, 186f))
        val (x, y) = TriangleCursor.captionAt(row.bounds, byPointer = true, x = 300f, y = 210f, capW = 40f, capH = 16f, windowWidth = 1920f, windowHeight = 1080f)
        assertEquals(314f to 228f, x to y)
    }

    @Test
    fun theCaptionFlipsLeftNearTheRightEdgeAboveNearTheFootAndNeverLeavesTheWindow() {
        val near = CursorBox(1880f, 1050f, 30f, 24f)
        val (x, y) = TriangleCursor.captionAt(near, byPointer = false, x = 1890f, y = 1060f, capW = 80f, capH = 16f, windowWidth = 1920f, windowHeight = 1080f)
        assertEquals(1890f - TriangleCursor.GAP - 80f, x)
        assertEquals(1050f - TriangleCursor.GAP - 16f, y)
        val (lx, ly) = TriangleCursor.captionAt(null, byPointer = true, x = 2f, y = 2f, capW = 3000f, capH = 16f, windowWidth = 1920f, windowHeight = 1080f)
        assertTrue(lx >= TriangleCursor.MARGIN && ly >= TriangleCursor.MARGIN)
    }

    @Test
    fun thePointerIsHollowWhileHeldHalfOverWhatIsDisabledACaretOverTextAndTwoTrianglesToResize() {
        assertEquals(Pointer.SOLID, TriangleCursor.pointerOf(CursorMode.DEFAULT, null, pressed = false))
        assertEquals(Pointer.SOLID, TriangleCursor.pointerOf(CursorMode.POINTER, button, pressed = false))
        assertEquals(Pointer.HOLLOW, TriangleCursor.pointerOf(CursorMode.POINTER, button, pressed = true))
        assertEquals(Pointer.HALF, TriangleCursor.pointerOf(CursorMode.NO, button, pressed = true))
        assertEquals(Pointer.CARET, TriangleCursor.pointerOf(CursorMode.TEXT, button, pressed = false))
        val rule = CursorTarget(CursorMode.DRAG, CursorBox(440f, 0f, 8f, 900f))
        assertEquals(Pointer.RESIZE_V, TriangleCursor.pointerOf(CursorMode.DRAG, rule, pressed = true))
        val slider = CursorTarget(CursorMode.DRAG, CursorBox(0f, 0f, 8f, 40f), slider = true)
        assertEquals(Pointer.RESIZE_H, TriangleCursor.pointerOf(CursorMode.DRAG, slider, pressed = false))
        assertEquals(Pointer.HIDDEN, TriangleCursor.pointerOf(CursorMode.PAW, null, pressed = false))
        assertEquals(Pointer.HIDDEN, TriangleCursor.pointerOf(CursorMode.POINTER, button, pressed = false, hidden = true))
        assertEquals(Pointer.SYSTEM, TriangleCursor.pointerOf(CursorMode.NATIVE, null, pressed = false))
    }

    @Test
    fun captionsFollowTheVoiceRules() {
        // A button that shows its words needs none; one that shows none says its label; one that says more says that.
        assertNull(TriangleCursor.caption(CursorMode.POINTER, button.copy(label = "Save", showsWords = true), null))
        assertEquals("Undo", TriangleCursor.caption(CursorMode.POINTER, button.copy(label = "Undo"), null)?.text)
        assertEquals("Open", TriangleCursor.caption(CursorMode.POINTER, button.copy(caption = "Open", showsWords = true), null)?.text)
        // A tip says what the words do not, with its key; never over a disabled target, whose reason is what matters.
        assertEquals("Export the deck · Ctrl E", TriangleCursor.caption(CursorMode.POINTER, button.copy(label = "Export", showsWords = true), null, tip = "Export the deck · Ctrl E")?.text)
        assertEquals("Point at a card", TriangleCursor.caption(CursorMode.DEFAULT, null, null, tip = "Point at a card")?.text)
        val off = CursorTarget(CursorMode.NO, CursorBox(0f, 0f, 10f, 10f), reason = "Nothing to redo")
        assertEquals("Nothing to redo", TriangleCursor.caption(CursorMode.NO, off, null, tip = "Redo · Ctrl Y")?.text)
        // A field says Edit until it has focus.
        val field = CursorTarget(CursorMode.TEXT, CursorBox(0f, 0f, 100f, 24f))
        assertEquals("Edit", TriangleCursor.caption(CursorMode.TEXT, field, null)?.text)
        assertNull(TriangleCursor.caption(CursorMode.TEXT, field.copy(focused = true), null))
        // A drag says its name and its live value; busy its label and percentage.
        val rule = CursorTarget(CursorMode.DRAG, CursorBox(0f, 0f, 8f, 100f), caption = "Pool", value = "3 modules")
        assertEquals("Pool 3 modules", TriangleCursor.caption(CursorMode.DRAG, rule, null)?.shown)
        assertEquals("Working 57%", TriangleCursor.caption(CursorMode.BUSY, null, CursorBusy(pct = 57.2f))?.shown)
    }

    @Test
    fun busyOverridesEverythingAndTheInnermostTargetWins() {
        assertEquals(CursorMode.BUSY, TriangleCursor.modeOf(button, CursorBusy()))
        assertEquals(CursorMode.POINTER, TriangleCursor.modeOf(button, null))
        val outer = CursorTarget(CursorMode.DEFAULT, CursorBox(0f, 0f, 500f, 800f))
        val inner = CursorTarget(CursorMode.POINTER, CursorBox(10f, 10f, 100f, 140f))
        assertEquals(inner, TriangleCursor.innermost(listOf(outer, inner), 50f, 50f) { it.bounds })
        assertEquals(outer, TriangleCursor.innermost(listOf(outer, inner), 300f, 300f) { it.bounds })
        assertNull(TriangleCursor.innermost(listOf(outer, inner), 900f, 900f) { it.bounds })
    }

    @Test
    fun theFocusMarkStandsInTheGutterBeforeItsControlOnItsMiddle() {
        val (x, y) = TriangleCursor.focusAt(CursorBox(200f, 100f, 80f, 24f))
        assertEquals(200f - TriangleCursor.FOCUS_GAP - TriangleCursor.FOCUS_W, x)
        assertEquals(112f - TriangleCursor.FOCUS_H / 2f, y)
        val m = TriangleCursor.focusMark()
        assertEquals(TriangleCursor.FOCUS_W, m[2], "it points right, at the control")
    }

    /** B44: a tip never stands over a field being typed in. */
    @Test
    fun aTipIsNotSaidOverTextBeingTyped() {
        val field = CursorTarget(CursorMode.TEXT, CursorBox(0f, 0f, 80f, 24f))
        assertEquals("Edit", TriangleCursor.caption(CursorMode.TEXT, field, null, "Find a card")?.text)
        assertNull(TriangleCursor.caption(CursorMode.TEXT, field.copy(focused = true), null, "Find a card"))
        assertEquals("Find a card", TriangleCursor.caption(CursorMode.TEXT, field.copy(readOnly = true), null, "Find a card")?.text)
    }
}
