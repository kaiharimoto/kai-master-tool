package com.kaiharimoto.neue.ai

import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Mic
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Ai turned off hears nothing: what listens stops, and nothing begins to. */
class AiOffVoiceTest {
    private fun off(test: suspend (NeueHolders) -> Unit) = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) } }
            test(h)
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun talkModeEndsWithNoAnswerUnderWay() = off { h ->
        var shut = false
        val heard = withContext(Dispatchers.Main) {
            h.ai.previewVoice(listening = true, level = 0.2f, talk = true, speaking = false)
            Mic.listen(h.ai.scope, "ai") { try { awaitCancellation() } finally { shut = true } }.also { h.ai.voiceJob = it }
        }
        withContext(Dispatchers.Main) { assertEquals("ai", Mic.owner) }
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = false)) }; h.ai.shutDown() }
        withTimeout(5_000) { heard.join() }
        withContext(Dispatchers.Main) {
            assertTrue(shut && Mic.owner == null)
            assertFalse(h.ai.talkMode || h.ai.hearing || h.ai.transcribing)
        }
    }

    @Test
    fun theDuelsOwnPushToTalkGoesOn() = off { h ->
        val duel = withContext(Dispatchers.Main) { Mic.listen(h.ai.scope, "duel") { awaitCancellation() } }
        withContext(Dispatchers.Main) { h.ai.shutDown() }
        assertTrue(duel.isActive)
        duel.cancel()
    }

    /** As a speech model's download ends, or an answer was said aloud, after Ai was turned off. */
    @Test
    fun nothingBeginsToListenWhileItIsOff() = off { h ->
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = false)) }
            h.neue.note = null
            h.ai.previewVoice(listening = false, level = 0f, talk = true, speaking = false)
            h.ai.listen(send = true)
            // Not so much as looked for a microphone, or for the model.
            assertNull(h.neue.note)
            assertNull(h.ai.voiceJob)
            assertFalse(h.ai.talkMode || h.ai.hearing || h.ai.voiceAsk)
        }
    }
}
