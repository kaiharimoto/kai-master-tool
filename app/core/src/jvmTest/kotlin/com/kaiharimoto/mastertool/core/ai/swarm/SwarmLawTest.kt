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
}
