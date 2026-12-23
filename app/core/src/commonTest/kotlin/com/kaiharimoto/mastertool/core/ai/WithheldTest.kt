package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.ai.trace.RunTracer
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiWire
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertSame

class WithheldTest {
    private val key = "made-up-key-0123456789"

    private fun backend(vararg events: BackendEvent, thrown: Throwable? = null) = object : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
            events.forEach { emit(it) }
            thrown?.let { throw it }
        }
    }

    private val ask = TurnRequest("", emptyList(), emptyList())

    @Test
    fun everyKeyIsTakenOutWhole() {
        assertEquals("Received=${Withheld.KEY}.", Withheld.from("Received=$key.", listOf("other-key-000", key)))
        assertEquals(Withheld.KEY, Withheld.from("$key-long", listOf(key, "$key-long")), "the longer one first")
        assertEquals("a short word stays", Withheld.from("a short word stays", listOf("short", "", " ")))
    }

    @Test
    fun anAddressIsItsHost() {
        assertEquals("(api.example.com) 500, an address", Withheld.from("(https://name:word@api.example.com:8443/v1?key=x#y) 500, http://?key=x", emptyList()))
        assertEquals("localhost", Withheld.host("http://localhost:11434/v1"))
        assertEquals("[::1]", Withheld.host("http://[::1]:11434/v1"))
        assertEquals("keys.example.com", Withheld.host("http://localhost:1@keys.example.com/v1"))
        assertEquals("api.example.com", Withheld.host("https://api.example.com?key=x"))
        assertEquals("", Withheld.host("https://"))
    }

    @Test
    fun aProvidersWordsReachTheTraceWithoutTheKey() = runTest {
        val said = OpenAiWire.errorMessage(401, """{"error":{"message":"Expected a virtual key. Received=$key"}}""")
        val events = WithheldBackend(backend(BackendEvent.Status("Sent $key"), BackendEvent.Failed(said, auth = true))) { listOf(key) }.turn(ask).toList()
        assertEquals(BackendEvent.Status("Sent ${Withheld.KEY}"), events.first())
        val failed = events.last() as BackendEvent.Failed
        assertEquals(true, failed.auth)
        val trace = RunTracer("i", "s", "chat", "custom", "m", 1).also { it.failed(failed.message) }.finish(2, stopped = false)
        assertFalse(key in trace.failure, trace.failure)
    }

    @Test
    fun whatABackendThrowsIsSaidWithoutTheKey() = runTest {
        val told = assertFailsWith<IllegalStateException> { WithheldBackend(backend(thrown = RuntimeException("bad $key"))) { listOf(key) }.turn(ask).toList() }
        assertEquals("bad ${Withheld.KEY}", told.message)
        val plain = RuntimeException("no key here")
        assertSame(plain.message, assertFailsWith<RuntimeException> { WithheldBackend(backend(thrown = plain)) { listOf(key) }.turn(ask).toList() }.message)
    }
}
