package com.kaiharimoto.mastertool.core.operator

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** `docs/operator/REDTEAM.md` S7: a part of the window, what moved between two pictures, and the window's tree in words. */
class DeskSightTest {
    private fun picture(w: Int, h: Int, paint: (Int, Int) -> Int = { _, _ -> WHITE }) = IntArray(w * h) { i -> paint(i % w, i / w) }

    @Test
    fun aCropIsHeldInsideTheWindow() {
        assertEquals(ShotBox(10, 20, 30, 40), ShotBox.inside(10, 20, 30, 40, 1000, 800))
        assertEquals(ShotBox(990, 0, 10, 5), ShotBox.inside(990, -10, 50, 15, 1000, 800))
        assertNull(ShotBox.inside(2000, 0, 10, 10, 1000, 800), "wholly outside")
        assertNull(ShotBox.inside(0, 0, 0, 10, 1000, 800), "empty")
    }

    @Test
    fun theSamePictureChangedNothingAndNoiseIsNotAChange() {
        val a = picture(64, 48)
        val noisy = picture(64, 48) { x, y -> if ((x + y) % 7 == 0) 0xFFF0F0F0.toInt() else WHITE }
        val d = ShotCompare.compare(a, noisy, 64, 48)!!
        assertEquals(0, d.changed)
        assertEquals("Nothing changed.", d.words())
        assertNull(ShotCompare.compare(a, picture(32, 48), 64, 48), "sizes must agree")
    }

    @Test
    fun whatMovedIsFoundAsRegionsLargestFirst() {
        val before = picture(200, 100)
        // A button turned black at (20..39, 10..29), and a line of text changed far away at (150..189, 80..83).
        val after = picture(200, 100) { x, y -> if (x in 20..39 && y in 10..29 || x in 150..189 && y in 80..83) BLACK else WHITE }
        val d = ShotCompare.compare(before, after, 200, 100)!!
        assertEquals(20 * 20 + 40 * 4, d.changed)
        assertEquals(2, d.regions.size)
        val (big, small) = d.regions
        assertTrue(big.x <= 20 && big.right >= 40 && big.y <= 10 && big.bottom >= 30, "$big holds the button")
        assertTrue(small.x <= 150 && small.right >= 190 && small.y <= 80 && small.bottom >= 84, "$small holds the line")
        assertTrue(big.w * big.h >= small.w * small.h)
        assertTrue(d.words().startsWith("Changed: 2.8% of the pixels, in 2 regions"), d.words())
        // Said in the window's pixels when the pictures were scaled down.
        assertTrue("(32,0 64×64)" in d.words(scale = 2.0), d.words(scale = 2.0))
    }

    @Test
    fun theTreeSaysWhatCanBePressedAndFoldsTheWrappers() {
        val tree = SightNode(
            "frame", "Neue Master Tool",
            children = listOf(
                SightNode(
                    "panel",
                    children = listOf(
                        SightNode("push button", "Save", states = listOf("enabled", "focusable"), bounds = ShotBox(10, 10, 60, 24)),
                        SightNode("push button", "Undo", states = listOf("disabled"), bounds = ShotBox(80, 10, 60, 24)),
                        SightNode("panel", "Groups", children = listOf(SightNode("check box", "Show groups", states = listOf("checked")))),
                    ),
                ),
            ),
        )
        val lines = SightTree.lines(tree)
        assertEquals(
            listOf(
                "frame \"Neue Master Tool\"",
                "  push button \"Save\" (10,10 60×24)",
                "  push button \"Undo\" [disabled] (80,10 60×24)",
                "  panel \"Groups\"",
                "    check box \"Show groups\" [checked]",
            ),
            lines,
        )
        assertEquals(listOf("panel \"Groups\"", "  check box \"Show groups\" [checked]"), SightTree.lines(tree, under = "groups"))
    }

    /** A name is on the one line of its node, whatever ends a line in it (B606). */
    @Test
    fun noNameStartsALineOfItsOwn() {
        for (end in listOf("\n", "\r", "\r\n", "\u2028", "\u2029", "\u0085", "\u000B", "\u000C")) {
            val said = SightTree.lines(SightNode("label", "One${end}push button", "Two${end}push button")).single()
            assertTrue(said.none { it.isISOControl() || it in "\u2028\u2029" }, said)
            assertEquals("label \"One push button\" — Two push button", said.replace("  ", " "))
        }
    }

    @Test
    fun aHugeTreeIsCountedPastItsLines() {
        val wide = SightNode("list", "Pool", children = List(SightTree.LINES + 10) { SightNode("list item", "Card $it") })
        val lines = SightTree.lines(wide)
        assertEquals(SightTree.LINES + 1, lines.size)
        assertTrue(lines.last().startsWith("… and 11 more"), lines.last())
    }

    companion object {
        const val WHITE = -1
        const val BLACK = 0xFF000000.toInt()
    }
}
