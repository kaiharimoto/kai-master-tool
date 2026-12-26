package com.kaiharimoto.neue.ai

import java.io.File
import java.io.IOException
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * B1012: a keys file another program holds, so that it reads and can be neither replaced nor taken away. A key was called kept and
 * was not there; and where the file could be deleted and not replaced, every key was gone.
 */
class SecretFileHeldTest {
    private val folder = Files.createTempDirectory("keys").toFile()
    private val file = File(folder, SecretStore.NAME)

    private fun chattr(flag: String) = runCatching { ProcessBuilder("chattr", flag, file.path).start().waitFor() == 0 }.getOrDefault(false)

    private fun refusedWhole(store: SecretFileStore) {
        val before = file.readBytes()
        assertTrue(store.put("two", "2").isFailure && store.remove("one").isFailure)
        assertTrue(before.contentEquals(file.readBytes()), "the old keys are whole")
        assertEquals("1", store.get("one"))
        assertNull(store.get("two"))
        assertEquals(listOf(SecretStore.NAME), folder.list()?.toList(), "and no other copy is left")
    }

    @Test
    fun aFileThatCannotBeReplacedKeepsItsKeysAndSaysSo() {
        assertTrue(SecretFileStore(file).put("one", "1").isSuccess)
        refusedWhole(SecretFileStore(file) { _, _ -> throw IOException("held") })
        // The same by the system's own refusal, where this machine lets a test ask for it.
        if (chattr("+i")) try { refusedWhole(SecretFileStore(file)) } finally { chattr("-i") }
        val store = SecretFileStore(file)
        assertTrue(store.put("two", "2").isSuccess && store.remove("one").isSuccess)
        assertEquals("2" to null, store.get("two") to store.get("one"))
        assertFalse(File(folder, SecretFiles.TEMP).exists())
        folder.deleteRecursively()
    }
}
