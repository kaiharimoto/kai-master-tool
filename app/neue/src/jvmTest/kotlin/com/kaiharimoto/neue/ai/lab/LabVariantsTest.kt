package com.kaiharimoto.neue.ai.lab

import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The variants the first trials run (`docs/harness/variants/`, `docs/harness/AI-HARNESS.md` §4) stay valid as the shipped
 * prompt changes: each is written through the lab's own check, as Claude writes it through the operator.
 */
class LabVariantsTest {
    @Test
    fun theDocumentedVariantsFitTheShippedHarness() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val labs = Labs(h, Files.createTempDirectory("lab").toFile(), make = { _, _ -> error("no runs here") }, close = {})
        val files = File("../../docs/harness/variants").listFiles { f -> f.extension == "json" }.orEmpty()
        assertTrue(files.size >= 5, "the first trials' variants are there")
        files.forEach { f ->
            val saved = labs.saveVariant(f.readText())
            assertTrue(saved.isSuccess, "${f.name}: ${saved.exceptionOrNull()?.message}")
            assertTrue(saved.getOrThrow().id == f.nameWithoutExtension, "${f.name} names itself")
        }
    }
}
