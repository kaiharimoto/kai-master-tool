package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.operator.OperatorLock
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

/** `desk_lab`'s input, read: every op, every refusal in words, and nothing of it Ai's. */
class LabDeskTest {
    private fun read(json: String) = LabDesk.read(Json.parseToJsonElement(json).jsonObject)
    private fun refused(json: String): String = read(json).exceptionOrNull()?.message.orEmpty()

    @Test
    fun everyOpReadsAndTheSpecOffersThemAll() {
        assertIs<LabDesk.Command.Status>(read("""{"op":"status"}""").getOrThrow())
        assertIs<LabDesk.Command.Variants>(read("""{"op":"variants"}""").getOrThrow())
        assertEquals("{}", (read("""{"op":"write_variant","text":"{}"}""").getOrThrow() as LabDesk.Command.WriteVariant).text)
        assertIs<LabDesk.Command.Trials>(read("""{"op":"trials"}""").getOrThrow())
        assertEquals("t1", (read("""{"op":"start","trial":"t1"}""").getOrThrow() as LabDesk.Command.Start).trial)
        assertIs<LabDesk.Command.Stop>(read("""{"op":"stop"}""").getOrThrow())
        assertEquals("t1", (read("""{"op":"results","trial":"t1"}""").getOrThrow() as LabDesk.Command.Results).trial)
        assertEquals("t1", (read("""{"op":"judge_next","trial":"t1"}""").getOrThrow() as LabDesk.Command.JudgeNext).trial)
        val ops = ((LabDesk.spec.schema["properties"] as JsonObject)["op"] as JsonObject)["enum"].toString()
        LabDesk.OPS.forEach { assertTrue("\"$it\"" in ops, it) }
        // The operator's tool: it changes things, so a client asks first; and Ai has no tool by its name.
        assertTrue(LabDesk.spec.destructive)
        assertTrue(AiTools.all.none { it.name == LabDesk.NAME })
    }

    @Test
    fun aTrialIsMadeWithTheShippedDefaultsAndCheckedWhole() {
        val make = read("""{"op":"make","trial":"h1-tools","deck":"d1","connection":"c1","arms":["baseline","book-tools-only"],"why":"H1"}""")
            .getOrThrow() as LabDesk.Command.Make
        with(make.plan) {
            assertEquals(listOf("baseline", "book-tools-only"), arms)
            assertEquals(5, repeats)
            assertEquals("quick", intensity)
            assertEquals(LabBriefs.BASELINE, brief)
            assertEquals("", judge)
        }
        assertTrue("arms" in refused("""{"op":"make","trial":"x","deck":"d","connection":"c","arms":["baseline","baseline"],"why":"w"}"""))
        assertTrue("arms" in refused("""{"op":"make","trial":"x","deck":"d","connection":"c","arms":["baseline"],"why":"w"}"""))
        assertTrue("why" in refused("""{"op":"make","trial":"x","deck":"d","connection":"c","arms":["baseline","b"]}"""))
        assertTrue("brief" in refused("""{"op":"make","trial":"x","deck":"d","connection":"c","arms":["baseline","b"],"why":"w","brief":"novel"}"""))
        assertTrue("trial" in refused("""{"op":"make","trial":"Not An Id","deck":"d","connection":"c","arms":["baseline","b"],"why":"w"}"""))
    }

    @Test
    fun aVerdictIsBlindSidesAndBothQuestions() {
        val j = read("""{"op":"judge","trial":"t1","pair":2,"ask":2,"teaches":"left","reads":"tie","why":"clearer lines"}""").getOrThrow() as LabDesk.Command.Judge
        assertEquals(LabDesk.Command.Judge("t1", 2, 2, "left", "tie", "clearer lines"), j)
        // Sides, never arm names: the operator does not know which arm is which until the verdict is kept.
        assertTrue("teaches" in refused("""{"op":"judge","trial":"t1","pair":0,"ask":1,"teaches":"baseline","reads":"left"}"""))
        assertTrue("reads" in refused("""{"op":"judge","trial":"t1","pair":0,"ask":1,"teaches":"left"}"""))
        assertTrue("ask" in refused("""{"op":"judge","trial":"t1","pair":0,"ask":3,"teaches":"left","reads":"left"}"""))
        val long = "w".repeat(LabJudge.WHY_MAX + 50)
        val kept = read("""{"op":"judge","trial":"t1","pair":0,"ask":1,"teaches":"right","reads":"right","why":"$long"}""").getOrThrow() as LabDesk.Command.Judge
        assertEquals(LabJudge.WHY_MAX, kept.why.length)
    }

    @Test
    fun aDecisionNamesItsTrialAndItsEvidence() {
        val d = read("""{"op":"decide","trial":"t1","variant":"skill-in-prompt","decision":"adopt","evidence":"refusals −2 (−3…−1), kai 4 of 5"}""")
            .getOrThrow() as LabDesk.Command.Decide
        assertEquals("adopt", d.decision)
        assertTrue("decision" in refused("""{"op":"decide","trial":"t1","variant":"v","decision":"ship","evidence":"e"}"""))
        assertTrue("evidence" in refused("""{"op":"decide","trial":"t1","variant":"v","decision":"reject"}"""))
        assertEquals("claude for kai", LabDesk.BY)
    }

    @Test
    fun anUnknownOrMissingOpIsSaidInWords() {
        assertTrue("one of" in refused("""{}"""))
        assertTrue("No op pick" in refused("""{"op":"pick"}"""))
        assertTrue("No op budget" in refused("""{"op":"budget"}"""))
    }

    @Test
    fun itIsAnOperateToolUnderTheLockAndBlindnessIsKept() {
        // Listed among the operator's operate tools, retry-safe like each of them.
        val served = OperatorTools.operate.single { it.name == LabDesk.NAME }
        assertTrue(served.destructive)
        assertTrue(OperatorTools.REQUEST_ID in (served.schema["properties"] as JsonObject))
        // Reads open, a stop narrows, everything that makes, starts, judges or decides is a change the lock holds.
        listOf(LabDesk.STATUS, LabDesk.VARIANTS, LabDesk.TRIALS, LabDesk.RESULTS, LabDesk.JUDGE_NEXT).forEach {
            assertEquals(OperatorLock.Reach.OPEN, OperatorLock.reach(OperatorTools.LAB, it), it)
        }
        assertEquals(OperatorLock.Reach.NARROWING, OperatorLock.reach(OperatorTools.LAB, LabDesk.STOP))
        listOf(LabDesk.WRITE_VARIANT, LabDesk.MAKE, LabDesk.START, LabDesk.JUDGE, LabDesk.DECIDE, null).forEach {
            assertEquals(OperatorLock.Reach.CHANGING, OperatorLock.reach(OperatorTools.LAB, it), "$it")
        }
        // Once Claude reads a trial's measures, it judges that trial no more; another trial is untouched.
        val seen = listOf(LabEvent(1, LabDesk.SEEN, "t1"))
        assertTrue(LabDesk.blindRefusal(seen, "t1")!!.contains("not be blind"))
        assertEquals(null, LabDesk.blindRefusal(seen, "t2"))
        // unblind and offset are read.
        val r = read("""{"op":"results","trial":"t1","unblind":true,"offset":15000}""").getOrThrow() as LabDesk.Command.Results
        assertTrue(r.unblind)
        assertEquals(15_000, r.offset)
    }
}
