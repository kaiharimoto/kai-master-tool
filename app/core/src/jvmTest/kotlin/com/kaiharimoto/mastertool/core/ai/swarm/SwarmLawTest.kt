package com.kaiharimoto.mastertool.core.ai.swarm

import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * Phase X (`X.md` §7.7, §14.2): what chooses work and rates a part never reads the sealed exam, a held-out replay or a
 * sitting — read off the sources, as `ArchitectureLawTest` reads them.
 */
class SwarmLawTest {
    private val root = File("src/commonMain/kotlin/com/kaiharimoto/mastertool/core/ai/swarm")

    @Test
    fun allocationNeverReadsTheExam() {
        val files = File(root, "rate").listFiles().orEmpty().filter { it.extension == "kt" } +
            listOf("GapBoard.kt", "PlanAdmit.kt", "RegionalView.kt").map { File(root, it) }
        assertTrue(files.size >= 6, "read ${files.size} files")
        files.forEach { f ->
            val text = f.readText()
            listOf("core.ai.exam", "ExamLog", "AuthorExam", "CourseExams", "ReplayExam", "SealedExam").forEach { word ->
                assertTrue(word !in text, "${f.name} reads $word")
            }
        }
    }

    /**
     * The desk's scheduler and campaign loop (the X.4 review) choose work too: they read no exam either. The sealed exam is
     * `SwarmMeasures`' alone, which chooses no work and rates no part, so it is left out of this read on purpose.
     */
    @Test
    fun theDesksSchedulerAndLoopNeverReadTheExam() {
        val desk = File("../neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/swarm")
        val files = listOf("SwarmScheduler.kt", "SwarmCampaigns.kt").map { File(desk, it) }
        files.forEach { f ->
            assertTrue(f.isFile, "${f.path} is not there to read")
            val text = f.readText()
            listOf("core.ai.exam", "ExamLog", "AuthorExam", "CourseExams", "ReplayExam", "SealedExam", "exams.results", "ai.exams", "EXAM_SAT").forEach { word ->
                assertTrue(word !in text, "${f.name} reads $word")
            }
            // The exam's score reaches the desk only through the campaign log and `SwarmMeasures`. The scheduler, which
            // chooses work, never touches either; the campaign loop calls `measures.gate`/`measures.exam` (when a sitting is
            // due, never its score) and reads no `exam-sat` line.
            if (f.name == "SwarmScheduler.kt") listOf("SwarmMeasures", "measures.").forEach { word -> assertTrue(word !in text, "${f.name} reads $word") }
        }
    }
}
