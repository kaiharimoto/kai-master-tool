package com.kaiharimoto.neue.operator

import com.kaiharimoto.neue.ai.SecretFileStore
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The review's #7: a keys file that cannot be read is never written over — not by the operator making its token on a knock,
 * not by anything that saves a key — and the operator keeps its token in memory, made only over a store read whole.
 */
class OperatorTokenTest {
    private val dir = Files.createTempDirectory("keys").toFile()
    private val file = File(dir, "credentials.json")

    @Test
    fun anUnreadableKeysFileIsNeverWrittenOver() {
        val whole = """{"connection:c1":"sk-ant-one","lounge:tunnel":"eyJtunnel","sync:drive":"tok"""" // cut short, as a torn write leaves it
        file.writeText(whole)
        val store = SecretFileStore(file)
        assertTrue(store.read().isFailure)
        assertNull(store.get("connection:c1"))
        assertTrue(store.put("operator:token", "abc").isFailure)
        assertTrue(store.remove("connection:c1").isFailure)
        assertEquals(whole, file.readText(), "every key is still there to be mended")
        // The operator makes no token over it.
        var kept = 0
        val token = OperatorToken.resolve(store.read().map { it["operator:token"] }, { "fresh" }) { kept++; store.put("operator:token", it) }
        assertNull(token)
        assertEquals(0, kept)
        assertEquals(whole, file.readText())
    }

    @Test
    fun aTokenIsMadeOnlyOverAStoreReadWhole() {
        val store = SecretFileStore(file)
        assertEquals(emptyMap(), store.read().getOrThrow(), "no file is an empty store")
        store.put("connection:c1", "sk-ant-one").getOrThrow()
        val token = OperatorToken.resolve(store.read().map { it["operator:token"] }, { "fresh" }) { store.put("operator:token", it) }
        assertEquals("fresh", token)
        assertEquals("sk-ant-one", store.get("connection:c1"), "the other keys are kept")
        // Read again, the same token: never a new one.
        assertEquals("fresh", OperatorToken.resolve(store.read().map { it["operator:token"] }, { "other" }) { store.put("operator:token", it) })
    }
}
