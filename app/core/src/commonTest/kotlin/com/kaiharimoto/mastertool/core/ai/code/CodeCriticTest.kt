package com.kaiharimoto.mastertool.core.ai.code

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** W.4c: the critic only vetoes, and fails closed. */
class CodeCriticTest {
    private fun call(vararg kv: Pair<String, String>) = JsonObject(kv.associate { it.first to JsonPrimitive(it.second) })
    private val passed = Admission(listOf(Admission.Gate("tests pass twice", true, "")))
    private val failed = Admission(listOf(Admission.Gate("tests pass twice", false, "1 failed")))

    @Test
    fun aVetoRefusesAndAPassNeverAdmitsWhatTheGatesRefused() {
        assertTrue(CodeCritic.withVerdict(passed, CodeCritic.read(call("verdict" to "pass", "why" to "fine"))).passed)
        assertFalse(CodeCritic.withVerdict(passed, CodeCritic.read(call("verdict" to "veto", "why" to "copies the number in"))).passed)
        assertFalse(CodeCritic.withVerdict(failed, CodeCritic.read(call("verdict" to "pass", "why" to "fine"))).passed)
    }

    @Test
    fun anythingButAClearVerdictIsAVeto() {
        listOf(null, call(), call("verdict" to "maybe"), call("why" to "pass")).forEach {
            assertFalse(CodeCritic.withVerdict(passed, CodeCritic.read(it)).passed, "$it")
        }
        assertFalse(CodeCritic.withVerdict(passed, CodeCritic.closed("no connection")).passed)
        // A second verdict replaces the first: one critic's gate a record.
        val twice = CodeCritic.withVerdict(CodeCritic.withVerdict(passed, CodeCritic.closed("x")), CodeCritic.read(call("verdict" to "pass", "why" to "")))
        assertTrue(twice.passed && twice.gates.count { it.name == CodeCritic.GATE } == 1)
    }
}
