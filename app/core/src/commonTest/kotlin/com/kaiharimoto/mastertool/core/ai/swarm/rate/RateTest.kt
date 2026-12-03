package com.kaiharimoto.mastertool.core.ai.swarm.rate

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

private fun reading(what: String, v: Double, lo: Double, hi: Double, n: Int, at: Long) = Reading(what, v, lo, hi, n, "$what set", at)

class CompetencyTest {
    @Test
    fun aRatingNeverRisesWithoutANewerReading() {
        val first = Competency.next(null, "lines", listOf(reading(Reading.CHECKED, 0.4, 0.3, 0.5, 10, 10)), 10)
        // The same reading again, later, with a bigger estimate beside it: the rating does not rise.
        val again = Competency.next(first, "lines", listOf(reading(Reading.CHECKED, 0.4, 0.3, 0.5, 10, 10)), 20, estimate = 0.9 to "it looks great")
        assertTrue(again.point <= first.point)
        // A newer reading may raise it.
        val newer = Competency.next(first, "lines", listOf(reading(Reading.CHECKED, 0.8, 0.7, 0.9, 10, 30)), 30)
        assertTrue(newer.point > first.point)
    }

    @Test
    fun anEstimateNeverOutweighsAMeasurement() {
        val r = Competency.combine("plan", listOf(reading(Reading.COVERAGE, 0.2, 0.1, 0.3, 5, 1)), 2, estimate = 0.9 to "words")
        assertEquals(Rating.MEASURED, r.kind)
        assertEquals(0.2, r.point)
        assertEquals("words", r.note)
    }

    @Test
    fun anEstimateIsCappedAndNeverReady() {
        val r = Competency.combine("plan", emptyList(), 1, estimate = 0.95 to "confident")
        assertEquals(Rating.ESTIMATE, r.kind)
        assertTrue(r.point <= Competency.ESTIMATE_CAP)
        assertTrue(r.high - r.low >= 2 * Competency.ESTIMATE_HALF - 1e-9 || r.low == 0.0)
        assertFalse(Competency.readiness(r, covered = true, grounded = true, teachBackPassed = true).ready)
    }

    @Test
    fun aRangeIsNeverNarrowerThanWhatItRestsOn() {
        val rs = listOf(reading(Reading.COVERAGE, 0.9, 0.8, 1.0, 20, 1), reading(Reading.CHECKED, 0.6, 0.3, 0.9, 5, 1), reading(Reading.SERIES, 0.7, 0.5, 0.95, 40, 1))
        val r = Competency.combine("matchup:a", rs, 2)
        rs.forEach { assertTrue(r.low <= it.low && r.high >= it.high, it.what) }
    }

    @Test
    fun aKeepCountAloneMovesNothing() {
        // A Keep is not a reading: a rating with none measured and no estimate stays unrated, whatever was kept.
        val r = Competency.combine("lines", emptyList(), 5)
        assertEquals(0.0, r.low)
        assertEquals(Rating.ESTIMATE, r.kind)
    }

    @Test
    fun coverageBoundsThePoint() {
        val r = Competency.combine("lines", listOf(reading(Reading.COVERAGE, 0.3, 0.2, 0.4, 10, 1), reading(Reading.CHECKED, 0.9, 0.8, 1.0, 10, 1)), 2)
        assertEquals(0.3, r.point)
    }
}

class AllocationTest {
    private val parts = listOf(
        Part("plan", Parts.PLAN, "d", 1.0, "plan"),
        Part("matchup:a", Parts.MATCHUP, "a", 0.3, "vs a"),
        Part("matchup:b", Parts.MATCHUP, "b", 0.05, "vs b"),
        Part("lines", Parts.LINES, "d", 1.0, "lines"),
    )
    private val runnable = setOf("chapter", "study-line", "matchup-study", "teach-back", "check", "series")
    private fun rated(low: Double, n: Int = 3) = Rating("x", low, low, low, Rating.MEASURED, List(n) { Reading(Reading.CHECKED, low, low, low, 1, "s") })

    @Test
    fun anUnmeasuredPartIsNeverStarved() {
        val ratings = mapOf("plan" to rated(0.1), "matchup:a" to rated(0.1), "lines" to rated(0.1))
        val chosen = Allocation.choose(Allocation.Inputs(parts, ratings, emptyList(), runnable = runnable), 4)
        assertTrue(chosen.any { it.part == "matchup:b" }, "the part with no readings gets a lane however small its weight")
    }

    @Test
    fun aPartNotReadForThreeCyclesIsMeasuredFirst() {
        val chosen = Allocation.choose(Allocation.Inputs(parts, emptyMap(), emptyList(), unread = mapOf("matchup:a" to 3), runnable = runnable), 3)
        assertEquals("matchup:a", chosen.first().part)
        assertEquals("series", chosen.first().unitKind)
    }

    @Test
    fun aSteerMarkMovesWorkAndNoRating() {
        val ratings = parts.associate { it.id to rated(0.5) }
        val before = ratings.toMap()
        val plain = Allocation.choose(Allocation.Inputs(parts, ratings, emptyList(), runnable = runnable), 6)
        val marked = Allocation.choose(Allocation.Inputs(parts, ratings, emptyList(), marks = mapOf("matchup:a" to 4.0), runnable = runnable), 6)
        assertTrue(marked.count { it.part == "matchup:a" } > plain.count { it.part == "matchup:a" })
        assertEquals(before, ratings)
        // ENOUGH: no work at all.
        assertTrue(Allocation.choose(Allocation.Inputs(parts, ratings, emptyList(), marks = mapOf("plan" to 0.0), runnable = runnable), 6).none { it.part == "plan" })
    }

    @Test
    fun thePlannerNeverTakesMoreThanAThird() {
        val planned = List(9) { Allocation.Planned("matchup:b", "matchup-study", "b") }
        val chosen = Allocation.choose(Allocation.Inputs(parts, emptyMap(), emptyList(), planned = planned, runnable = runnable), 9)
        assertTrue(chosen.count { it.planner } <= 3)
    }

    @Test
    fun rejectedWorkLowersItsYield() {
        val good = List(5) { UnitResult(Parts.LINES, "study-line", 1.0, 0.1, it.toLong()) }
        val rejected = List(5) { UnitResult(Parts.LINES, "study-line", 1.0, 0.0, it.toLong()) }
        assertTrue(Yield.of(rejected, Parts.LINES, "study-line") < Yield.of(good, Parts.LINES, "study-line"))
        assertEquals(Yield.FLOOR, Yield.of(rejected, Parts.LINES, "study-line"))
    }

    @Test
    fun onlyMeasuringUnitsGoWhileTheBacklogIsFull() {
        val chosen = Allocation.choose(Allocation.Inputs(parts, emptyMap(), emptyList(), runnable = runnable, writing = false), 5)
        assertTrue(chosen.none { it.unitKind in setOf("chapter", "study-line", "matchup-study") })
    }
}

class TeachBackTest {
    private fun p(id: String, source: String = "mapper") = TeachBack.Position(id, source, 1, "Your hand: Arianna, Ash. Going first.", listOf("Arianna", "Pass"), setOf(1))

    @Test
    fun theSitterIsGivenTheGuideAlone() {
        val b = TeachBack.brief(listOf("Open with Arianna."), listOf(p("q1")))
        assertTrue(b.startsWith("# The guide"))
        assertFalse("playbook" in b.lowercase())
        assertEquals(TeachBack.TOOL, TeachBack.SPEC.name)
    }

    @Test
    fun positionsAreNeverTheExams() {
        assertEquals("a position not made by the engine", TeachBack.refusal(listOf(p("q1", source = "exam")), { false }))
        val replay = p("q2").copy(prompt = "From https://www.duelingbook.com/replay?id=777")
        assertTrue(TeachBack.refusal(listOf(replay)) { "777" in it } != null)
        assertNull(TeachBack.refusal(listOf(p("q1")), { false }))
    }

    @Test
    fun seedsAreNewEachSitting() {
        val a = TeachBack.seed("lines", 1, emptySet())
        val b = TeachBack.seed("lines", 2, setOf(a))
        assertTrue(a != b)
        assertTrue(TeachBack.seed("lines", 1, setOf(a)) != a)
    }

    @Test
    fun theEngineGrades() {
        fun call(s: String): JsonObject = Json.parseToJsonElement(s).jsonObject
        val ps = listOf(p("q1"), p("q2"))
        val (right, asked) = TeachBack.grade(ps, listOf(call("""{"position":"q1","choice":1}"""), call("""{"position":"q2","choice":2}"""), call("""{"position":"q1","choice":2}""")))
        assertEquals(1 to 2, right to asked)
        val r = TeachBack.reading("lines", right, asked, "s1", 5)
        assertEquals(Reading.TEACH_BACK, r.what)
        assertFalse(TeachBack.passed(r))
    }
}

class PartsTest {
    @Test
    fun thePartsFollowTheWebAndTheDeck() {
        val base = Parts.Inputs("d", web = listOf(Parts.WebDeck("d", "Mine", 0.2, mine = true), Parts.WebDeck("a", "Snake-Eye", 0.3)))
        val p1 = Parts.derive(base)
        assertTrue(p1.any { it.id == "matchup:a" })
        assertTrue(p1.none { it.id == "matchup:d" }, "your own deck is not a matchup")
        val p2 = Parts.derive(base.copy(web = base.web + Parts.WebDeck("b", "Yubel", 0.1), starters = listOf(Parts.Starter("arianna", "Arianna", 0.4))))
        val changes = Parts.changes(p1, p2)
        assertTrue(changes.any { "Yubel" in it })
        assertTrue(changes.any { "Arianna" in it })
        val moved = Parts.changes(p1, Parts.derive(base.copy(web = listOf(Parts.WebDeck("a", "Snake-Eye", 0.5)))))
        assertTrue(moved.any { "weight" in it })
    }
}
