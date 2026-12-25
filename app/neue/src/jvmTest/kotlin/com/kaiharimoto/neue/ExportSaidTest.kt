package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.ui.Exported
import com.kaiharimoto.neue.platform.exported
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** An export that failed is said, and one the person put away is not (B513). */
class ExportSaidTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private fun said(ended: Exported): String? {
        val b = TestHolders.make(scope, exported = ended).builder
        // The pool says a word of its own as the app opens: only what is said of the file counts, and where that word took its
        // place before anybody looked, the file is handed out again.
        fun of() = b.toast?.message?.takeIf { ".ydk" in it }
        return runBlocking {
            withTimeoutOrNull(if (ended == Exported.PutAway) 1_000 else 20_000) {
                var said: String? = null
                while (said == null) {
                    b.exportFile(withGroups = false)
                    said = withTimeoutOrNull(500) {
                        while (of() == null) delay(1)
                        of()
                    }
                }
                said
            }
        }
    }

    @Test
    fun theBuilderSaysHowItEnded() {
        assertTrue(said(Exported.Written).orEmpty().matches(Regex("Exported .+[.]ydk[.]")))
        assertTrue(said(Exported.Failed("No space left on device")).orEmpty().matches(Regex(".+[.]ydk could not be saved: No space left on device[.]")))
        assertNull(said(Exported.PutAway))
        assertEquals("a.ydk could not be saved", Exported.Failed(null).words("a.ydk"))
    }

    @Test
    fun theDeskTellsAFileThatCannotBeWritten() {
        val folder = Files.createTempDirectory("export").toFile()
        assertEquals(Exported.Written, exported(File(folder, "a.ydk"), "#main\n"))
        assertEquals("#main\n", File(folder, "a.ydk").readText())
        assertIs<Exported.Failed>(exported(folder, "#main\n"))
    }
}
