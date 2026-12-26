package com.kaiharimoto.mastertool.core.input

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class DeskTouchTest {

    /**
     * The actions the card viewer — opened by a long press — offers besides its own:
     * the side deck, another copy, reading. So a finger reaches them through it.
     */
    private val throughTheViewer = setOf(MouseAction.ADD_TO_SIDE, MouseAction.ADD_COPY, MouseAction.INSPECT)

    @Test
    fun nothingAMouseCanDoIsOutOfAFingersReach() {
        for (target in MouseTarget.entries) {
            val mouse = DeskMouse.all.filter { it.target == target }.map { it.action }.toSet()
            val touch = DeskTouch.all.filter { it.target == target }.map { it.action }.toSet()
            assertTrue(MouseAction.VIEW in touch, "$target: a long press must open the viewer")
            val missing = mouse - touch - throughTheViewer
            assertTrue(missing.isEmpty(), "$target: no finger does $missing")
        }
    }

    @Test
    fun theDoubleTapIsTheRightClick() {
        for (target in MouseTarget.entries) {
            assertEquals(DeskMouse.resolve(target, MouseGesture.RIGHT_CLICK), DeskTouch.resolve(target, TouchGesture.DOUBLE_TAP))
        }
    }

    /**
     * A double-tap's second tap that drifts into the gap between two cards (the tablet's walk, 2026-12-08: column eight's card
     * from 723 to 764.5 dp, the gap to 776.5, column nine from 777; the taps at 760 and 772) is the first card's double-tap,
     * which is the right-click on that card and on no other; bounded by the burst's reach and its time, as on a card.
     */
    @Test
    fun aDriftIntoTheGapIsTheFirstCardsDoubleTapAndNoFurther() {
        // On the deck a double-tap is the right-click: removing a copy, of the card tapped first.
        assertEquals(MouseAction.REMOVE, DeskTouch.resolve(MouseTarget.DECK, TouchGesture.DOUBLE_TAP))
        assertEquals(DeskMouse.resolve(MouseTarget.DECK, MouseGesture.RIGHT_CLICK), DeskTouch.resolve(MouseTarget.DECK, TouchGesture.DOUBLE_TAP))
        fun second(atX: Float, atY: Float, afterMs: Long): TapBurst.Kind {
            val burst = TapBurst(repeats = false)
            burst.press(0, 760f, 420f, 0)
            burst.release(60)
            burst.press(60 + afterMs, atX, atY, 0)
            return burst.release(120 + afterMs).kind
        }
        assertEquals(TapBurst.Kind.DOUBLE_TAP, second(772f, 424f, 120), "the walk's drift into the gap")
        // Past the burst's reach (24 dp), on the far side of the next card: a tap of its own, never a double-tap.
        assertEquals(TapBurst.Kind.TAP, second(760f + TapBurst.SLOP_DP + 6f, 424f, 120), "a tap past the reach")
        // Past the double-tap's time: a tap of its own.
        assertEquals(TapBurst.Kind.TAP, second(772f, 424f, DeskTouch.DOUBLE_TAP_MS + 20), "a tap past the time")
    }

    @Test
    fun noGestureMeansTwoThings() {
        DeskTouch.all.groupBy { it.target to it.gesture }.forEach { (key, rows) ->
            assertEquals(1, rows.size, "$key is bound twice")
        }
    }

    @Test
    fun thePoolScrollsUnderAFingerThatRunsAlongIt() {
        assertFalse(DeskTouch.picksUp(MouseTarget.POOL, dx = 4f, dy = 20f))
        assertTrue(DeskTouch.picksUp(MouseTarget.POOL, dx = 20f, dy = 4f))
        assertTrue(DeskTouch.picksUp(MouseTarget.DECK, dx = 4f, dy = 20f))
    }

    @Test
    fun aDeckThatScrollsScrollsUnderAFingerThatRunsAlongIt() {
        // A phone lying down (the red team, 2026-10): the deck scrolls, so it reads a drag as the pool does.
        assertFalse(DeskTouch.picksUp(MouseTarget.DECK, dx = 4f, dy = 20f, scrolls = true))
        assertTrue(DeskTouch.picksUp(MouseTarget.DECK, dx = 20f, dy = 4f, scrolls = true))
        // A deck fitted to its window picks up on any move, as it did.
        assertTrue(DeskTouch.picksUp(MouseTarget.DECK, dx = 0f, dy = 20f, scrolls = false))
        // The pool is the pool, whatever the flag.
        assertFalse(DeskTouch.picksUp(MouseTarget.POOL, dx = 4f, dy = 20f, scrolls = true))
    }

    @Test
    fun draftingNeverResolvesARemoval() {
        assertEquals(MouseAction.REMOVE, DeskTouch.resolve(MouseTarget.DECK, TouchGesture.DOUBLE_TAP))
        TouchGesture.entries.forEach { g ->
            assertTrue(DeskTouch.resolve(MouseTarget.DECK, g, drafting = true) != MouseAction.REMOVE, "$g removes while drafting")
        }
        assertEquals(MouseAction.SELECT, DeskTouch.resolve(MouseTarget.DECK, TouchGesture.DOUBLE_TAP, drafting = true))
        // The pool is not being drafted from: its double-tap still adds.
        assertEquals(MouseAction.ADD, DeskTouch.resolve(MouseTarget.POOL, TouchGesture.DOUBLE_TAP, drafting = true))
    }

    @Test
    fun theChipWaitsOutTheDoubleTap() {
        assertTrue(DeskTouch.CHIP_DELAY_MS > DeskTouch.DOUBLE_TAP_MS)
    }

    @Test
    fun thePensButtonIsTheRightClick() {
        for (target in MouseTarget.entries) {
            assertEquals(DeskMouse.resolve(target, MouseGesture.RIGHT_CLICK), DeskTouch.resolve(target, TouchGesture.PEN_BUTTON_TAP))
        }
    }

    @Test
    fun aFingersDiagonalPicksUpWhereAMouseWouldScroll() {
        // 50 degrees off the horizontal: more along than across.
        val dx = 0.643f
        val dy = 0.766f
        assertTrue(DeskTouch.picksUp(MouseTarget.POOL, dx, dy, finger = true))
        assertFalse(DeskTouch.picksUp(MouseTarget.POOL, dx, dy, finger = false))
    }

    @Test
    fun chromeAndCardsAgreeOnATap() {
        val hold = DeskTouch.holdMs(systemLongPressMs = 300)
        assertEquals(DeskTouch.MIN_HOLD_MS, hold, "never quicker than the minimum")
        assertEquals(500L, DeskTouch.holdMs(500))
        assertTrue(DeskTouch.isTap(0, 120, travel = 3f, slop = 8f, holdMs = hold))
        assertFalse(DeskTouch.isTap(0, 900, travel = 3f, slop = 8f, holdMs = hold), "a resting thumb")
        assertFalse(DeskTouch.isTap(0, 120, travel = 30f, slop = 8f, holdMs = hold), "a swipe")
        assertEquals(setOf(DeskAction.UNDO, DeskAction.REDO), DeskTouch.window.map { it.action }.toSet())
    }

    /** Two fingers on an open dialog, or on Settings, undid the deck behind it, and it was saved so. */
    @Test
    fun fingersUndoOnlyWhatIsInSight() {
        val two = { context: DeskContext -> DeskTouch.windowAction(TouchGesture.TWO_FINGER_TAP, context) }
        val deck = DeskContext(onBuilder = true)
        assertEquals(DeskAction.UNDO, two(deck))
        assertEquals(DeskAction.REDO, DeskTouch.windowAction(TouchGesture.THREE_FINGER_TAP, deck))
        assertEquals(DeskAction.UNDO, two(deck.copy(textInputFocused = true, searchFocused = true)), "a field has the keys alone")
        assertEquals(DeskAction.UNDO, two(DeskContext(onBuilder = false, onDuel = true)))
        assertEquals(DeskAction.UNDO, two(DeskContext(onBuilder = false, onPresent = true)))
        assertEquals(null, two(deck.copy(overlayOpen = true)))
        assertEquals(null, two(DeskContext(onBuilder = false)))
        assertEquals(null, DeskTouch.windowAction(TouchGesture.TAP, deck))
    }
}
