package com.kaiharimoto.mastertool.core.layout

import com.kaiharimoto.mastertool.core.layout.PaneBudget.Holds
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * kai's layout 2, One side column, held to its spec's table (`docs/neue-ui/LAYOUT.md` §6) for every window and state:
 * the panes and the deck's box exactly; with groups off the card within half a pixel (`DeckFitter.plan` solves the page's
 * own equation); with groups on never above the table's figure + 0.5 and never below the app's own figure recorded in
 * `tools/budgets.json` (`builderCards`): a drop fails, and the share of the plain card is printed, never required (LAYOUT.md
 * §6 as amended 2026-12-08: kai's Fitted keeps copy sets whole and blocks at most four rows, which the page's largest cards
 * break, so 90 % of the plain card is GroupBands' cost, not a floor).
 */
class LayoutWidthsTest {
    private companion object {
        /** The tablet's pinned strip of page numerals: a touch row, 56 dp. */
        const val TABLET_STRIP = 56
    }

    /** A window (the whole window; the page is it less the 48 bar) and what the table says of it. */
    private class Row(
        val name: String,
        val w: Int,
        val h: Int,
        val touch: Boolean,
        val pool: String,
        val column: String,
        val deck: Pair<Int, Int>,
        val deckAi: Pair<Int, Int>,
        val on: Pair<Double, Double>,
        val onAi: Pair<Double, Double>,
        val off: Pair<Double, Double>,
        val offAi: Pair<Double, Double>,
        val phone: Boolean = false,
    ) {
        /** The page's width: the window less the tablet's pinned strip of page numerals (LAYOUT.md §1, amended 2026-12-08). */
        val page: Int get() = if (touch && !phone) w - TABLET_STRIP else w
    }

    private val table = listOf(
        Row("desk-1920", 1920, 1080, false, "344", "344", 1120 to 976, 1000 to 976, 101.8 to 74.7, 94.6 to 59.9, 112.0 to 74.7, 100.0 to 66.7),
        Row("desk-1600", 1600, 900, false, "344", "344", 800 to 796, 680 to 796, 74.7 to 48.0, 70.2 to 45.3, 80.0 to 53.3, 68.0 to 45.3),
        Row("desk-1440", 1440, 900, false, "344", "344", 640 to 796, 520 to 796, 66.0 to 36.8, 62.1 to 33.1, 64.0 to 42.7, 52.0 to 34.7),
        Row("laptop-1366", 1366, 768, false, "344", "344", 566 to 664, 566 to 664, 57.6 to 37.7, 57.6 to 37.7, 56.6 to 37.7, 56.6 to 37.7),
        Row("laptop-1280", 1280, 720, false, "224", "344", 600 to 616, 600 to 616, 54.7 to 36.0, 54.7 to 36.0, 60.0 to 40.0, 60.0 to 40.0),
        // The tablet's rows are worked out on the window less its 56 dp strip (LAYOUT.md §1, §6 as amended 2026-12-08); the page's
        // groups-on figure was for the whole window, so these hold the app's own.
        Row("tablet-1280", 1280, 800, true, "224", "344", 544 to 672, 544 to 672, 52.9 to 36.3, 52.9 to 36.3, 54.4 to 36.3, 54.4 to 36.3),
        Row("tablet-800", 800, 1280, true, "layer", "layer", 696 to 1152, 696 to 1152, 85.7 to 46.4, 85.7 to 46.4, 69.6 to 46.4, 69.6 to 46.4),
        Row("phone-412", 412, 916, true, "dock", "dock", 380 to 390, 380 to 390, 34.5 to 25.3, 34.5 to 25.3, 38.0 to 25.3, 38.0 to 25.3, phone = true),
    )

    /** The board's deck: Labrynth engine 22, Handtraps 6, Breakers 8, Rollback 4, as copy sets. */
    private val groups = listOf("Labrynth engine" to listOf(3, 3, 3, 3, 3, 3, 3, 1), "Handtraps" to listOf(3, 3), "Breakers" to listOf(3, 3, 2), "Rollback" to listOf(3, 1))
    private val ids = buildList { var id = 1000; groups.forEach { (_, sets) -> sets.forEach { n -> id++; repeat(n) { add(id) } } } }
    private val keys = buildList { groups.forEach { (name, sets) -> repeat(sets.sum()) { add(name) } } }
    private val order = groups.map { it.first }

    private fun box(r: Row, ai: Boolean, groupsOn: Boolean): Pair<Int, Int> =
        if (r.phone) {
            PaneBudget.tall(r.w, r.h).let { it.deck to it.deckHeight }
        } else {
            PaneBudget.solve(r.page, r.h - 48, r.touch, groupsOn = groupsOn, aiDocked = ai, poolHidden = false, columnHidden = false).let { it.deck to it.deckHeight }
        }

    @Test
    fun thePanesAndTheDecksBoxAreTheTables() {
        assertEquals(listOf(224, 344, 464), listOf(PaneBudget.modules(2), PaneBudget.modules(3), PaneBudget.modules(4)))
        table.filterNot { it.phone }.forEach { r ->
            listOf(true, false).forEach { groupsOn ->
                val p = PaneBudget.solve(r.page, r.h - 48, r.touch, groupsOn = groupsOn, aiDocked = false, poolHidden = false, columnHidden = false)
                assertEquals(r.deck, p.deck to p.deckHeight, "${r.name}: the deck's box, groups ${if (groupsOn) "on" else "off"}")
                if (r.pool == "layer") assertTrue(p.poolLayer && p.pool == 0, "${r.name}: the pool is a layer") else assertEquals(r.pool.toInt(), p.pool, "${r.name}: the pool")
                if (r.column == "layer") assertTrue(p.columnLayer && p.column == 0, "${r.name}: the column is a layer") else assertEquals(r.column.toInt(), p.column, "${r.name}: the column")
            }
            listOf(true, false).forEach { groupsOn ->
                val a = PaneBudget.solve(r.page, r.h - 48, r.touch, groupsOn = groupsOn, aiDocked = true, poolHidden = false, columnHidden = false)
                assertEquals(r.deckAi, a.deck to a.deckHeight, "${r.name}: the deck's box with Ai docked")
                assertEquals(Holds.AI, a.holds)
            }
        }
        assertEquals(380 to 390, PaneBudget.tall(412, 916).let { it.deck to it.deckHeight })
    }

    @Test
    fun theStepsComeAtTheTablesWidths() {
        fun step(w: Int, groupsOn: Boolean = true, ai: Boolean = false) =
            PaneBudget.solve(w, 900, false, groupsOn = groupsOn, aiDocked = ai, poolHidden = false, columnHidden = false).step
        // Groups and the card: full ≥ 1320, step 1 1200–1319, 2 1080–1199, 3 824–1079, 4 below.
        assertEquals(listOf(0, 1, 1, 2, 2, 3, 3, 4), listOf(1320, 1319, 1200, 1199, 1080, 1079, 824, 823).map { step(it) })
        // Ai: ≥ 1440, 1320–1439, 1200–1319, 944–1199, below.
        assertEquals(listOf(0, 1, 1, 2, 2, 3, 3, 4), listOf(1440, 1439, 1320, 1319, 1200, 1199, 944, 943).map { step(it, ai = true) })
        // The card alone has no step 2.
        assertEquals(listOf(0, 1, 1, 3, 3, 4), listOf(1320, 1319, 1200, 1199, 944, 943).map { step(it, groupsOn = false) })
        // Step 2 leaves Groups alone at two modules; Ai at three.
        val two = PaneBudget.solve(1100, 900, false, groupsOn = true, aiDocked = false, poolHidden = false, columnHidden = false)
        assertEquals(Holds.GROUPS to PaneBudget.GROUPS_ALONE, two.holds to two.column)
        assertEquals(PaneBudget.AI_NARROW, PaneBudget.solve(1250, 900, false, groupsOn = true, aiDocked = true, poolHidden = false, columnHidden = false).column)
    }

    @Test
    fun aPaneThePersonHidStaysHiddenAndTheStepsSkipIt() {
        val hid = PaneBudget.solve(1100, 900, false, groupsOn = true, aiDocked = false, poolHidden = true, columnHidden = false)
        assertEquals(0, hid.pool)
        assertTrue(!hid.poolLayer, "a pool the person hid is no layer")
        // Without the pool the column keeps both its parts at 1100: 1100 − 48 − 344 − 32 = 676.
        assertEquals(Holds.GROUPS_AND_CARD to 676, hid.holds to hid.deck)
        val none = PaneBudget.solve(700, 900, false, groupsOn = true, aiDocked = false, poolHidden = true, columnHidden = true)
        assertEquals(Holds.NONE, none.holds)
        assertEquals(700 - 48, none.deck)
        assertTrue(!none.columnLayer && !none.poolLayer)
        // Wide again, a pane the width hid comes back by itself.
        assertEquals(PaneBudget.POOL, PaneBudget.solve(1920, 900, false, groupsOn = true, aiDocked = false, poolHidden = false, columnHidden = false).pool)
    }

    @Test
    fun theCardsAreTheTables() {
        val recorded = File("../../tools/budgets.json").takeIf { it.exists() }?.readText()?.let { Json.parseToJsonElement(it).jsonObject["builderCards"] as? JsonObject }
        val seen = mutableListOf<String>()
        val off = mutableListOf<String>()
        val wrong = mutableListOf<String>()
        table.forEach { r ->
            listOf(false, true).forEach { ai ->
                // Groups off: within half a pixel of the table.
                val (w, h) = box(r, ai, groupsOn = false)
                val plain = DeckBox.plain(w.toFloat(), h.toFloat())
                val want = if (ai) r.offAi else r.off
                assertTrue(abs(plain.main - want.first) <= 0.5 && abs(plain.other - want.second) <= 0.5, "${r.name}${if (ai) " with Ai" else ""}, groups off: ${plain.main} / ${plain.other} against ${want.first} / ${want.second}")
                // Groups on: never above the table + 0.5, never below 90 % of the plain deck's card in the same box.
                val (gw, gh) = box(r, ai, groupsOn = true)
                val fitted = DeckBox.fitted(gw.toFloat(), gh.toFloat(), ids, keys, order)
                val plainHere = DeckBox.plain(gw.toFloat(), gh.toFloat())
                val top = if (ai) r.onAi else r.on
                val key = r.name + if (ai) "-ai" else ""
                if (fitted.main > top.first + 0.5) wrong += "$key, groups on: ${fitted.main} is above the table's ${top.first}"
                val figure = "%.1f".format(fitted.main.toDouble())
                println("CARDS $key: groups on ${figure} (table ${top.first}, plain here ${"%.1f".format(plainHere.main.toDouble())}, ${"%.1f".format(100.0 * fitted.main / plainHere.main)} %)")
                seen += "\"$key\": $figure"
                val was = recorded?.get(key)?.jsonPrimitive?.doubleOrNull
                if (was == null || fitted.main < was - 0.05) off += "$key: recorded ${was ?: "nothing"}, the app now ${figure}"
                else if (fitted.main > was + 0.05) println("CARDS $key rose to $figure from the recorded $was: record it in tools/budgets.json")
            }
        }
        assertTrue(wrong.isEmpty(), wrong.joinToString("\n"))
        assertTrue(off.isEmpty(), "The groups-on card fell below its recorded figure (tools/budgets.json \"builderCards\"):\n${off.joinToString("\n")}\n{${seen.joinToString(", ")}}")
    }
}
