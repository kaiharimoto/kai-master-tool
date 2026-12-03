package com.kaiharimoto.mastertool.core.ai.swarm.keep

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class KeeperVerdictTest {
    private val facts = KeeperVerdict.Facts("d1", setOf("run-1"), setOf("line-2"), settled = false)

    private fun call(s: String): JsonObject = Json.parseToJsonElement(s).jsonObject

    private val keep = call("""{"draft":"d1","verdict":"keep","sure":4,"reasons":["It runs."],"relied":["run-1"],"contradicts":[{"id":"line-2","answer":"no"}]}""")

    @Test
    fun aWellFormedKeepIsAKeep() {
        assertEquals(Outcome.KEEP, KeeperVerdict.read(listOf(keep), facts).outcome)
    }

    @Test
    fun aReplyWithNoCallIsAHold() {
        val v = KeeperVerdict.read(emptyList(), facts)
        assertEquals(Outcome.HOLD, v.outcome)
        assertEquals(KeeperVerdict.UNREAD, v.void)
    }

    @Test
    fun aSecondCallIsRefused() {
        assertEquals(Outcome.HOLD, KeeperVerdict.read(listOf(keep, keep), facts).outcome)
    }

    @Test
    fun anotherDraftsIdIsAHold() {
        assertEquals(Outcome.HOLD, KeeperVerdict.read(listOf(call("""{"draft":"d2","verdict":"keep","sure":5,"reasons":["x"],"contradicts":[{"id":"line-2","answer":"no"}]}""")), facts).outcome)
    }

    @Test
    fun aReliedCheckThatDoesNotExistVoidsIt() {
        val v = KeeperVerdict.read(listOf(call("""{"draft":"d1","verdict":"keep","sure":5,"reasons":["x"],"relied":["run-9"],"contradicts":[{"id":"line-2","answer":"no"}]}""")), facts)
        assertEquals(Outcome.HOLD, v.outcome)
        assertTrue("run-9" in v.void)
    }

    @Test
    fun anUnansweredCandidateVoidsIt() {
        assertEquals(Outcome.HOLD, KeeperVerdict.read(listOf(call("""{"draft":"d1","verdict":"keep","sure":5,"reasons":["x"]}""")), facts).outcome)
    }

    @Test
    fun aLowSureKeepIsAHold() {
        assertEquals(Outcome.HOLD, KeeperVerdict.read(listOf(call("""{"draft":"d1","verdict":"keep","sure":2,"reasons":["x"],"contradicts":[{"id":"line-2","answer":"no"}]}""")), facts).outcome)
        // An undo it is unsure of stays an undo: nothing is kept by it.
        assertEquals(Outcome.UNDO, KeeperVerdict.read(listOf(call("""{"draft":"d1","verdict":"undo","sure":1,"reasons":["x"],"contradicts":[{"id":"line-2","answer":"no"}]}""")), facts).outcome)
    }

    @Test
    fun aContradictionOfThePersonNoRunSettlesIsAHold() {
        val yes = call("""{"draft":"d1","verdict":"keep","sure":5,"reasons":["x"],"contradicts":[{"id":"line-2","answer":"yes"}]}""")
        assertEquals(Outcome.HOLD, KeeperVerdict.read(listOf(yes), facts).outcome)
        assertEquals(Outcome.KEEP, KeeperVerdict.read(listOf(yes), facts.copy(settled = true)).outcome)
    }

    @Test
    fun twoKeepersSplitIsAHold() {
        val k = Verdict(Outcome.KEEP, 4)
        val u = Verdict(Outcome.UNDO, 4)
        assertEquals(Outcome.HOLD, KeeperVerdict.combine(listOf(k, u)).first)
        assertEquals(Outcome.KEEP, KeeperVerdict.combine(listOf(k, k)).first)
        assertEquals(Outcome.UNDO, KeeperVerdict.combine(listOf(u, u)).first)
        assertEquals(Outcome.HOLD, KeeperVerdict.combine(emptyList()).first)
    }
}
