package com.kaiharimoto.mastertool.core.world.desk

import com.kaiharimoto.mastertool.core.world.WorldEvent
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class DeskGridTest {
    @Test
    fun theIconColumnsGrowWithAisApps() {
        val h = 940.0
        assertEquals(DeskGrid.INSET + DeskGrid.TILE_W, DeskGrid.width(0, h))
        assertEquals(DeskGrid.INSET + DeskGrid.TILE_W * 2 + DeskGrid.GAP, DeskGrid.width(3, h))
        val rows = DeskGrid.rows(h)
        assertEquals(3, DeskGrid.columns(rows + 1, rows), "a full column starts another")
        assertEquals(1, DeskGrid.rows(10.0), "never no rows")
    }

    @Test
    fun aWindowOpenedOnANewAppStandsClearOfItsColumn() {
        // The page last measured one column; Ai has since made an app. Measured from the apps there are now, the window
        // opens right of the new column, never on it.
        val stale = DeskArea(DeskRect(0.0, 0.0, 1872.0, 940.0), DeskGrid.width(0, 940.0))
        val now = DeskGrid.area(stale, apps = 1)
        val r = DeskPlacer.place(AppRef.Made("hand-odds"), now, cascade = 0, manifest = DeskSize(520.0, 620.0))
        assertTrue(r.x >= DeskGrid.width(1, 940.0), "x ${r.x}")
        val d = Desk().step(DeskOp.Open(AppRef.Made("hand-odds"), 1L, WorldEvent.YOU, size = DeskSize(520.0, 620.0)), now).desk
        assertTrue(d.window(AppRef.Made("hand-odds").key)!!.rect(now).x >= DeskGrid.width(1, 940.0))
    }

    @Test
    fun onAShortDesktopTheBuiltInsGoOnToASecondColumn() {
        // A maximised window on a screen 768 high, and one near the least height; then a tall one, where all eight stand in one.
        for (h in listOf(640.0, 588.0, 400.0)) {
            val cells = DeskGrid.cells(listOf("app:a"), emptyList(), 1024.0, h)
            assertEquals(2, DeskGrid.built(h))
            assertEquals(cells.size, cells.map { it.col to it.row }.toSet().size)
            for (c in cells) assertTrue(DeskGrid.top(c.col, h) + DeskGrid.TILE_H * (c.row + 1) <= h, "$c on $h")
            assertEquals(IconCell("app:a", 2, 0), cells.last(), "Ai's begin after them")
            assertEquals(DeskGrid.left(3) - DeskGrid.GAP, DeskGrid.width(1, h))
        }
        assertEquals(List(8) { 0 to it }, DeskGrid.cells(emptyList(), emptyList(), 1024.0, 656.0).map { it.col to it.row })
        assertEquals(2, DeskGrid.built(60.0), "never more than two")
    }

    @Test
    fun anIconPutFarAwayIsInSightOnASmallerDesktopAndBackOnTheLarge() {
        val own = listOf(IconCell("files", 9, 1), IconCell("editor", 3, 9))
        fun at(w: Double, h: Double) = DeskGrid.cells(emptyList(), own, w, h).associate { it.app to (it.col to it.row) }
        assertEquals(9 to 1, at(1900.0, 940.0)["files"])
        assertEquals(3 to 9, at(1900.0, 940.0)["editor"])
        assertEquals(0 to 0, at(900.0, 588.0)["files"])
        assertEquals(0 to 1, at(900.0, 588.0)["editor"])
    }

    @Test
    fun anIconPutOnAnothersPlaceSendsThatOneToTheFirstFree() {
        val cells = DeskGrid.cells(emptyList(), listOf(IconCell("files", 0, 1)), 1024.0, 800.0).associate { it.app to (it.col to it.row) }
        assertEquals(0 to 1, cells["files"])
        assertEquals(0 to 0, cells["editor"])
    }

    @Test
    fun aTileLetGoIsPutInAWholeCell() {
        assertEquals(0 to 0, DeskGrid.under(-90.0, -300.0, 1024.0, 588.0))
        assertEquals(0 to 6, DeskGrid.under(16.0, 580.0, 1024.0, 588.0))
        assertEquals(9 to 5, DeskGrid.under(5000.0, 5000.0, 1024.0, 588.0))
    }
}
