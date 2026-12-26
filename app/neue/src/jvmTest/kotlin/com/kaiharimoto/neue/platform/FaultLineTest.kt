package com.kaiharimoto.neue.platform

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** B626: a failure is written down by its kind and by where in the app it was thrown, and never in its own words. */
class FaultLineTest {
    private fun readsANumber(text: String): Int = text.toInt()

    private fun readsAFile(text: String): Int = try {
        readsANumber(text)
    } catch (e: NumberFormatException) {
        throw IllegalStateException("could not read '$text'", e)
    }

    /** Every line that tells the log of an error says it by [DiagnosticLog.fault]. */
    @Test
    fun noLineOfTheLogIsAnErrorsOwnWords() {
        val roots = listOf("src", "../table/src", "../builder/src", "../androidApp/src").map(::File).filter { it.isDirectory }
        val files = roots.flatMap { r -> r.walk().filter { it.extension == "kt" && "Test/" !in it.invariantSeparatorsPath && "/test/" !in it.invariantSeparatorsPath } }
        assertTrue(files.size > 300, "${files.size} files")
        val own = Regex("DiagnosticLog\\.(event|note)\\(.*\\b(it|e|t|why|cause|refused|failed|exception|error)\\.(message|localizedMessage|stackTraceToString)")
        val said = files.flatMap { f -> f.readLines().mapIndexedNotNull { i, l -> "${f.name}:${i + 1} ${l.trim()}".takeIf { own.containsMatchIn(l) } } }
        assertEquals(emptyList(), said)
    }

    private fun thrown(text: String): Throwable = runCatching { readsAFile(text) }.exceptionOrNull()!!

    @Test
    fun anErrorThrownInsideALibraryIsFoundByOurFunction() {
        val inside = thrown("my secret plan").cause!!
        assertTrue(inside.stackTrace.first().className.startsWith("java."), "thrown in the library")
        val said = DiagnosticLog.fault(inside)
        assertTrue(Regex("""NumberFormatException at neue\.platform\.FaultLineTest\.readsANumber:\d+ > .*""").matches(said), said)
        assertEquals(3, said.substringAfter(" at ").split(" > ").size, said)
        assertFalse("secret" in said, said)
    }

    @Test
    fun itsRootCausesKindIsSaidAndItsFramesWhereItHasNoneOfOurs() {
        val said = DiagnosticLog.fault(thrown("a > b\n\tat com.kaiharimoto.my.secret(plan)"))
        assertTrue(said.startsWith("IllegalStateException (NumberFormatException) at neue.platform.FaultLineTest.readsAFile:"), said)
        assertFalse("secret" in said, said)
        // Thrown again by a library, with nothing of ours in it.
        val foreign = java.util.concurrent.ExecutionException("secret", IllegalStateException("secret", thrown("secret").cause)).apply { stackTrace = emptyArray() }
        assertTrue(DiagnosticLog.fault(foreign).startsWith("ExecutionException (NumberFormatException) at neue.platform.FaultLineTest.readsANumber:"), DiagnosticLog.fault(foreign))
        // Nothing of ours anywhere, and a chain that leads back to itself.
        val a = RuntimeException("secret").apply { stackTrace = emptyArray() }
        assertEquals("RuntimeException", DiagnosticLog.fault(a))
        a.initCause(IllegalArgumentException("secret", a).apply { stackTrace = emptyArray() })
        assertTrue(DiagnosticLog.fault(a).startsWith("RuntimeException"))
    }
}
