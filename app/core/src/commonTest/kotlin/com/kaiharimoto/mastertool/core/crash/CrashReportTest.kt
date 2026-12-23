package com.kaiharimoto.mastertool.core.crash

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** What of a crash goes into a public issue: where it broke, and nothing of whose it was. */
class CrashReportTest {
    private val system = "Neue Master Tool 1.3.1 · Windows 11 (amd64)"
    private val trace = "java.lang.IllegalStateException: no Moss Golem in C:\\Users\\rowan\\secret.ydk\n" +
        "Rowan's second line\n" +
        "\tat com.kaiharimoto.neue.builder.Decks.open(Decks.kt:40)\n" +
        "\tat com.rowan.secret.Thing.run(Thing.kt:1)\n" +
        "\tat java.base/java.lang.Thread.run(Thread.java:840)\n" +
        "\t... 12 more\n" +
        "Caused by: java.io.IOException: https://example.com/rowan\n" +
        "\tat com.kaiharimoto.neue.builder.Decks.read(Decks.kt:52)\n" +
        "Caused by: java.lang.Error\n"

    @Test
    fun aReportSaysWhereItBrokeAndNothingOfWhoseItWas() {
        val id = CrashFingerprint.ofTrace(trace).id
        assertEquals(
            "Crash $id\n$system\n\njava.lang.IllegalStateException: (its words stay on this device)\n" +
                "\tat com.kaiharimoto.neue.builder.Decks.open(Decks.kt:40)\n" +
                "\tat java.base/java.lang.Thread.run(Thread.java:840)\n" +
                "Caused by: java.io.IOException: (its words stay on this device)\n" +
                "\tat com.kaiharimoto.neue.builder.Decks.read(Decks.kt:52)\n" +
                "Caused by: java.lang.Error",
            CrashReport.of("$system\n\n$trace"),
        )
    }

    @Test
    fun whatItDoesNotKnowIsLeftOut() {
        for (kept in listOf("", "rowan", "Rowan\n\nsecret", "rowan: secret\n\tat rowan", "$system\n\n/home/rowan/secret", "$system\nrowan\n\nsecret")) {
            val report = CrashReport.of(kept)
            assertFalse(report.contains("rowan", ignoreCase = true) || "secret" in report, report)
            assertTrue("an error (its words stay on this device)" in report, report)
        }
    }

    @Test
    fun aLongOneIsCut() {
        val long = "a.B: x\n" + "\tat com.kaiharimoto.${"a".repeat(400)}(A.kt:1)\n".repeat(200)
        val lines = CrashReport.of(long).lines()
        assertEquals(CrashReport.FRAMES + 3, lines.size)
        assertTrue(lines.all { it.length <= CrashReport.LINE })
    }
}
