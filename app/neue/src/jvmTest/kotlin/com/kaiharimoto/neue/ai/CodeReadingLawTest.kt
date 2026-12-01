package com.kaiharimoto.neue.ai

import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * W.4e: a classifier of Ai's code is a reading of its own, never folded into the event's odds or the practice record —
 * held where it can be read: neither file knows the readings exist, so the odds are the same with one or without.
 */
class CodeReadingLawTest {
    @Test
    fun theOddsAndTheRecordNeverReadAiCode() {
        val prep = File("../core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/prep")
        listOf("EventOdds.kt", "TestStats.kt").forEach { name ->
            val text = File(prep, name).readText()
            listOf("CodeReading", "ai.code", "code_run", "readings/").forEach { word ->
                assertTrue(word !in text, "$name reads $word: Ai's code is never part of the event's odds")
            }
        }
    }
}
