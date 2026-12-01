package com.kaiharimoto.mastertool.core.ai.brain

import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

/** W.5a (`W.md` §6.1): no miner and no hypothesis reads the exam, a held-out replay or the Mapper's gate set. */
class InsightLawTest {
    @Test
    fun theExamIsNeverMined() {
        val dir = File("src/commonMain/kotlin/com/kaiharimoto/mastertool/core/ai/brain/insight")
        val files = dir.listFiles().orEmpty().filter { it.extension == "kt" }
        assertTrue(files.size >= 2, "read ${files.size} files")
        files.forEach { f ->
            val text = f.readText()
            listOf("ExamLog", "ReplayExam", "AuthorExam", "CourseExams", "GateSet", "GateRun", "DbReplay", "ReplayLibrary").forEach { word ->
                assertTrue(word !in text, "${f.name} reads $word")
            }
        }
    }
}
