package com.kaiharimoto.mastertool.core.ai.usage

import com.kaiharimoto.mastertool.core.ai.crew.CrewForm
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** A sum of money is read as it was meant, or refused in words (B1195): "2,50" was 250 dollars. */
class DollarsTest {
    private fun cents(typed: String): Long? = (Dollars.read(typed) as? Dollars.Read.Sum)?.cents

    @Test
    fun aSumIsReadAsItWasMeant() {
        val sums = mapOf(
            "2" to 200L, "2.5" to 250L, "2.50" to 250L, "2,50" to 250L, "2,5" to 250L, "0,5" to 50L, ",50" to 50L, ".5" to 50L, "2." to 200L, "2," to 200L,
            "1,000" to 100_000L, "1,250.50" to 125_050L, "1.250,50" to 125_050L, "1 250,5" to 125_050L, "1\u202f250,50" to 125_050L, "1'250.50" to 125_050L,
            "1\u2019250" to 125_000L, "1,234,567" to 123_456_700L, "1.234.567" to 123_456_700L, "1.234.567,8" to 123_456_780L,
            " $2.50 " to 250L, "$ 2,50" to 250L, "0" to 0L, "0.00" to 0L, "007" to 700L, "500.01" to 50_001L,
        )
        for ((typed, sum) in sums) assertEquals(sum, cents(typed), "\"$typed\"")
    }

    @Test
    fun whatIsNotPlainIsRefused() {
        val unclear = listOf(
            // Two readings each.
            "2.500", "0.125", "12,3456", "0,500", "1,2,50", "1,250,50", "1.250.50", "1,250.500", "1.250,500", "1 25", "12 34", "1,250 500", "1250,500", "1,250 ,5",
            // No sum.
            ".", ",", "$", "$\$2", "-3", "+3", "2-50", "2;50", "2 50", "two", "2x", "NaN", "Infinity", "1e3", "2.5 $", "2..5", "2 ,50", "\u0662", "\u0662\u066b\u0665",
        )
        for (typed in unclear) assertEquals<Dollars.Read>(Dollars.Read.Unclear, Dollars.read(typed), "\"$typed\"")
        for (typed in listOf("", " ")) assertEquals<Dollars.Read>(Dollars.Read.Nothing, Dollars.read(typed))
    }

    @Test
    fun whatWasUnderstoodIsSaid() {
        assertEquals("$2.50", Dollars.understood("2,50"))
        assertEquals("$1,250.50", Dollars.understood("1.250,50"))
        assertEquals("$9,999,999.99", Dollars.understood("9999999.99"))
        assertNull(Dollars.understood("12,3456"))
        assertEquals(Dollars.TOO_MUCH, Dollars.refusal("10000000"))
        assertEquals(Dollars.TOO_MUCH, Dollars.refusal("9".repeat(400)))
        assertEquals(listOf(null, null, Dollars.UNCLEAR), listOf("", "2,50", "2.500").map(Dollars::refusal))
        // What a field is filled with is read back as it was.
        for (c in listOf(0L, 5L, 200L, 250L, 123_456L, Dollars.MOST)) assertEquals(c, cents(Dollars.typed(c)))
        val filled = listOf(2.0, 0.125, 1e3, -4.0, Double.NaN, Double.POSITIVE_INFINITY).map { Dollars.typed(it) }
        assertEquals(listOf("2.00", "0.12", "1000.00", "0.00", "", "9999999.99"), filled)
    }

    @Test
    fun aSwarmsBudgetIsWhatWasTyped() {
        fun read(dollars: String) = CrewForm.read(CrewForm.Fields("dig", RunProfile.LOOK_ONLY, RunBudget.DOLLARS, "", dollars, null, null), priced = true, plan = false)
        assertEquals(2.5, read(Dollars.kept("2,50")).profile?.budget?.dollars)
        assertEquals(Dollars.UNCLEAR, read("2,500 or so").refusal)
        assertEquals("At most $500.", read("2,500").refusal)
        assertEquals("Say how many dollars it may spend.", read("0,00").refusal)
    }
}
