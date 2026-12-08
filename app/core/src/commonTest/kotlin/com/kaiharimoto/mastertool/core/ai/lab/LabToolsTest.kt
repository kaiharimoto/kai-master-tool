package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.Usage
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class LabToolsTest {
    private val shipped = AiTools.offered(3).filter { it.name !in AiTools.barredIn(AiSession.MODE_WRITE) }

    @Test
    fun whatALabRunAnswersIsRealAndWhatPassesThroughOnlyReadsTheApp() {
        LabTools.ANSWERED.forEach { assertNotNull(AiTools.named(it), it) }
        LabTools.PASS_THROUGH.forEach { name ->
            assertTrue(name in AiTools.readOnly, "$name reads")
            assertTrue(name !in ToolTiers.OUTWARD, "$name stays inside the app")
            assertEquals(setOf(ToolTier.READ), ToolTiers.tiersOf(AiTools.named(name)!!), name)
        }
        // What the lab answers itself is about its own copies: the book, the guide's notes, the plan, the skills.
        assertEquals(setOf("reader_guide", "memory_read", "memory", "skill_view", "todo_write"), LabTools.LAB_OWN)
        // Every tool a book is written with in the shipped mode is answered.
        listOf("reader_guide", "memory_read", "get_deck", "get_siding", "get_web", "card_info", "resolve_cards", "hand_odds", "calculate", "skill_view")
            .forEach { assertTrue(it in LabTools.ANSWERED, it) }
    }

    @Test
    fun theBaselineIsOfferedTheShippedListInItsOrder() {
        assertEquals(shipped, LabTools.offered(shipped, HarnessVariant(), AiTools::named))
    }

    @Test
    fun aVariantNarrowsWidensOnlyWithinWhatTheLabAnswersAndRewords() {
        val only = LabTools.offered(shipped, HarnessVariant("v", "x", tools = ToolEdits(only = listOf("reader_guide", "card_info", "web_search"))), AiTools::named)
        // web_search is shipped but not answered: `only` keeps what the shipped list has, and problems() refuses it before a run.
        assertEquals(listOf("card_info", "reader_guide", "web_search").sorted(), only.map { it.name }.sorted())
        val narrowed = LabTools.offered(shipped, HarnessVariant("v", "x", tools = ToolEdits(remove = listOf("web_search", "duel_state"))), AiTools::named)
        assertEquals(shipped.size - 2, narrowed.size)
        val reworded = LabTools.offered(shipped, HarnessVariant("v", "x", tools = ToolEdits(describe = mapOf("card_info" to "Card text."))), AiTools::named)
        assertEquals("Card text.", reworded.first { it.name == "card_info" }.description)
        // A tool the shipped list lacks (the person's tiers turned it off) comes back only from the catalogue the caller gives.
        val without = shipped.filter { it.name != "memory" }
        assertEquals(null, LabTools.offered(without, HarnessVariant("v", "x", tools = ToolEdits(add = listOf("memory"))), { null }).firstOrNull { it.name == "memory" })
        assertEquals(null, LabTools.offered(without, HarnessVariant("v", "x", tools = ToolEdits(add = listOf("delete_deck"))), AiTools::named).firstOrNull { it.name == "delete_deck" })
    }

    @Test
    fun theBudgetIsJudgedWholeBeforeARunAndHeldDuringIt() {
        // Nothing runs before kai's yes, whatever the budget.
        assertEquals(LabBudget.NOT_ALLOWED, LabBudget.startRefusal(LabPrefs(), LabBudget.Day("2026-12-08")))
        assertFalse(LabPrefs().allowed)
        val prefs = LabPrefs(runTokens = 1_000, runCents = 50, dayTokens = 3_000, dayCents = 100, allowed = true)
        assertNull(LabBudget.startRefusal(prefs, LabBudget.Day("2026-12-08", 1_999, 0.0)))
        assertNotNull(LabBudget.startRefusal(prefs, LabBudget.Day("2026-12-08", 2_001, 0.0)))
        assertNotNull(LabBudget.startRefusal(prefs, LabBudget.Day("2026-12-08", 0, 51.0)))
        // kai's total (2026-12-08: $20 for the trials): a run is reserved whole against it, and it carries across days.
        assertEquals(2_000, LabPrefs().totalCents)
        val roomy = prefs.copy(dayCents = 100_000, totalCents = 1_000)
        assertNull(LabBudget.startRefusal(roomy, LabBudget.Day("2026-12-08", allCents = 950.0)))
        assertTrue(LabBudget.startRefusal(roomy, LabBudget.Day("2026-12-08", allCents = 951.0))!!.startsWith("The lab's total"))
        val spent = LabBudget.add(LabBudget.Day("2026-12-07", 5, 40.0, 5, 40.0), "2026-12-08", com.kaiharimoto.mastertool.core.ai.Usage(input = 10), 2.0)
        assertEquals(LabBudget.Day("2026-12-08", 10, 2.0, 15, 42.0), spent)
        assertEquals(LabBudget.Day("2026-12-09", allTokens = 15, allCents = 42.0), LabBudget.on(spent, "2026-12-09"))
        assertNull(LabBudget.stopRefusal(prefs, Usage(input = 500, output = 100), 10.0))
        assertNotNull(LabBudget.stopRefusal(prefs, Usage(input = 500, output = 100, cacheRead = 400), 10.0))
        assertNotNull(LabBudget.stopRefusal(prefs, Usage(input = 1), 50.0))
        // Unpriced: the tokens alone hold.
        assertNull(LabBudget.stopRefusal(prefs, Usage(input = 1), null))
        val day = LabBudget.add(LabBudget.Day("2026-12-07", 2_500, 90.0), "2026-12-08", Usage(input = 10, cacheRead = 5), 1.5)
        // A new day starts the day's count afresh; the lab's whole spend goes on counting (here from a record kept before it).
        assertEquals(LabBudget.Day("2026-12-08", 15, 1.5, 15, 1.5), day)
        assertEquals(LabBudget.Day("2026-12-08", 30, 3.0, 30, 3.0), LabBudget.add(day, "2026-12-08", Usage(output = 15), 1.5))
    }
}
