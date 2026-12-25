package com.kaiharimoto.mastertool.core.compat

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.test.fail
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * `fixtures/old/documents.json`: every document [OldDataTest] hands to a codec, heard as its tests run, so that the Rust app is held
 * to them without this source (`rust/crates/neue-store/tests/old_shapes.rs`). `NEUE_PARITY_WRITE=1` writes the file; otherwise it
 * has to be what the tests say now, byte for byte.
 */
class OldDataFixtureTest {
    private val file = File("../../fixtures/old/documents.json")

    private fun documents(): String {
        val lines = mutableListOf<String>()
        val tests = OldDataTest::class.java.declaredMethods.filter { it.isAnnotationPresent(org.junit.Test::class.java) }.sortedBy { it.name }
        assertTrue(tests.size > 100, "${tests.size} tests were found")
        try {
            tests.forEach { test ->
                OldDocuments.heard = { reads, text, refused ->
                    val said = mapOf("test" to JsonPrimitive(test.name), "reads" to JsonPrimitive(reads)) +
                        (if (refused) mapOf("refused" to JsonPrimitive(true)) else emptyMap()) + ("text" to JsonPrimitive(text))
                    lines += JsonObject(said).toString()
                }
                test.invoke(OldDataTest())
            }
        } finally {
            OldDocuments.heard = null
        }
        return "[\n" + lines.distinct().joinToString(",\n") + "\n]\n"
    }

    @Test
    fun theDocumentsAreKeptAsTheTestsSayThem() {
        val now = documents()
        if (System.getenv("NEUE_PARITY_WRITE") == "1") {
            file.parentFile.mkdirs()
            file.writeText(now)
            return
        }
        if (!file.isFile) fail("there is no ${file.path}. $HOW")
        val was = file.readText()
        was.lines().zip(now.lines()).forEachIndexed { n, (kept, said) -> assertEquals(kept, said, "documents.json, line ${n + 1}, is not what OldDataTest says. $HOW") }
        assertEquals(was, now, "documents.json is not what OldDataTest says. $HOW")
    }

    private companion object {
        const val HOW = "Write it again: cd app && NEUE_PARITY_WRITE=1 ./gradlew :core:jvmTest --tests '*OldDataFixtureTest' --rerun"
    }
}
