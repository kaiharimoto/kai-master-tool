package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Heard
import com.kaiharimoto.neue.platform.Mic
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Talk mode, with a voice and a microphone of the test's own. */
class TalkModeTest {
    private fun talks(test: suspend (NeueHolders) -> Unit) = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            withContext(Dispatchers.Main) {
                h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) }
                h.ai.session = AiSession("s-talk", connection = "c", turns = listOf(ChatTurn(Role.ASSISTANT, listOf(Part.Text("The answer.")))))
            }
            test(h)
        } finally {
            scope.cancel()
        }
    }

    /** The microphone as it stands open after a message was typed; it takes a moment to shut. */
    private suspend fun open(h: NeueHolders, shut: () -> Unit): Job = withContext(Dispatchers.Main) {
        h.ai.previewVoice(listening = true, level = 0.2f, talk = true, speaking = false)
        Mic.listen(h.ai.scope, "ai") {
            try {
                awaitCancellation()
            } finally {
                withContext(NonCancellable) { delay(60) }
                shut()
            }
        }.also { h.ai.voiceJob = it }
    }

    /** B346: Ai never hears itself. */
    @Test
    fun theMicrophoneIsShutBeforeAnAnswerIsRead() = talks { h ->
        var shut = false
        val read = CompletableDeferred<Boolean>()
        val over = CompletableDeferred<Unit>()
        open(h) { shut = true }
        delay(50)
        withContext(Dispatchers.Main) {
            h.ai.speaks = { true }
            h.ai.says = { words, _ -> assertEquals("The answer.", words); read.complete(shut); over.await() }
            h.ai.answerAloud()
        }
        assertTrue(withTimeout(5_000) { read.await() }, "shut before the first word")
        withContext(Dispatchers.Main) {
            assertTrue(h.ai.aloud)
            assertFalse(h.ai.hearing || h.ai.transcribing)
            assertNull(h.ai.voiceJob)
            assertNull(Mic.owner, "nobody listens while it is read")
        }
        over.complete(Unit)
    }

    /** An answer that said nothing is not told as the one before it (B473). */
    @Test
    fun anAnswerWithoutWordsReadsNothingOfTheLast() = talks { h ->
        val job = open(h) {}
        delay(50)
        withContext(Dispatchers.Main) {
            h.ai.session = h.ai.session!!.let { it.copy(turns = it.turns + ChatTurn.user("Once more") + ChatTurn(Role.ASSISTANT, listOf(Part.Text(" ")))) }
            h.ai.speaks = { true }
            h.ai.says = { words, _ -> error("read: $words") }
            h.ai.answerAloud()
        }
        delay(200)
        assertTrue(job.isActive)
        withContext(Dispatchers.Main) { assertTrue(h.ai.hearing && h.ai.talkMode && !h.ai.aloud) }
        job.cancel()
    }

    /** Where nothing is read the microphone stays as it is: the person may be speaking. */
    @Test
    fun anAnswerThatIsNotReadLeavesTheMicrophoneOpen() = talks { h ->
        val job = open(h) {}
        delay(50)
        withContext(Dispatchers.Main) {
            h.ai.speaks = { false }
            h.ai.answerAloud()
        }
        delay(200)
        assertTrue(job.isActive)
        withContext(Dispatchers.Main) { assertTrue(h.ai.hearing && h.ai.talkMode) }
        job.cancel()
    }

    /** An answer stopped, or gone wrong, ends it at once: what was half heard is written nowhere. */
    @Test
    fun whatEndsTalkModeLetsGoOfTheMicrophone() = talks { h ->
        val job = open(h) {}
        delay(50)
        withContext(Dispatchers.Main) { h.ai.cutTalk() }
        assertFalse(job.isActive)
        withTimeout(5_000) { job.join() }
        withContext(Dispatchers.Main) { assertFalse(h.ai.hearing || h.ai.talkMode || h.ai.aloud) }
    }

    /** B348: talk mode begun without the speech model is off until the person says yes to it. */
    @Test
    fun talkModeWaitsForAYesToTheModel() = talks { h ->
        withContext(Dispatchers.Main) {
            h.ai.previewVoice(listening = false, level = 0f, talk = true, speaking = false)
            h.ai.askForListening()
            assertTrue(h.ai.voiceAsk && !h.ai.voiceForDuel)
            assertFalse(h.ai.talkMode)
            // Not now, or Escape.
            h.ai.voiceAsk = false
            assertFalse(h.ai.talkMode)
            // The table's own asking is nobody's talk mode.
            h.ai.askVoiceModel(forDuel = true)
            assertFalse(h.ai.voiceForTalk)
        }
    }

    private suspend fun until(what: String, so: () -> Boolean) = try {
        withTimeout(10_000) { while (!withContext(Dispatchers.Main) { so() }) delay(5) }
    } catch (_: kotlinx.coroutines.TimeoutCancellationException) {
        error("never: $what")
    }

    /** An answer read before the one let go of has written out what it heard: its end is not the end of the one that listens now. */
    @Test
    fun theOneLetGoOfDoesNotShutTheNext() = talks { h ->
        val opened = mutableListOf<CompletableDeferred<Unit>>()
        val ended = CompletableDeferred<Unit>()
        withContext(Dispatchers.Main) {
            h.ai.ear = { _, _ ->
                flow {
                    val first = opened.isEmpty()
                    opened += CompletableDeferred()
                    emit(Heard.Level(0.3f))
                    try {
                        awaitCancellation()
                    } finally {
                        // Whisper writes a window out, and hears of nothing until it has.
                        if (first) withContext(NonCancellable) { ended.await() }
                    }
                }
            }
            h.ai.speaks = { true }
            h.ai.says = { _, _ -> }
            h.ai.talkMode = true
            h.ai.listen(send = true)
        }
        until("listened to") { h.ai.voiceLevel > 0f }
        val old = h.ai.voiceJob!!
        withContext(Dispatchers.Main) { h.ai.answerAloud() }
        until("listened to again") { opened.size == 2 && h.ai.voiceLevel > 0f }
        ended.complete(Unit)
        withTimeout(5_000) { old.join() }
        withContext(Dispatchers.Main) {
            assertTrue(h.ai.hearing && h.ai.voiceLevel > 0f && h.ai.talkMode)
            // And its own end is.
            h.ai.shutVoice()
        }
        until("shut") { !h.ai.hearing && Mic.owner == null }
    }

    /** Stop, pressed while a typed message is answered: what was half heard is not sent after it. */
    @Test
    fun aStoppedAnswerSendsNothingHalfHeard() = talks { h ->
        val shut = CompletableDeferred<Unit>()
        withContext(Dispatchers.Main) {
            h.ai.ear = { _, _ ->
                flow {
                    emit(Heard.Level(0.3f))
                    try { awaitCancellation() } finally { shut.complete(Unit) }
                }
            }
            h.ai.talkMode = true
            h.ai.listen(send = true)
        }
        until("listened to") { h.ai.voiceLevel > 0f }
        withContext(Dispatchers.Main) {
            h.ai.stopping = true
            h.ai.finish(h.ai.finishedToken + 1, "s-talk")
            assertFalse(h.ai.talkMode || h.ai.hearing)
            assertNull(h.ai.voiceJob, "let go of, not asked to write it out")
        }
        withTimeout(5_000) { shut.await() }
    }

    /** B348's last corner: talk mode begun while the model comes for the table listens once it is here. */
    @Test
    fun talkModeBegunAsTheModelComesForTheTableListensOnceItIsHere() = talks { h ->
        val here = CompletableDeferred<Unit>()
        withContext(Dispatchers.Main) {
            h.ai.fetches = { _, _ -> here.await(); Result.success(Unit) }
            h.ai.downloadForDuel()
            h.ai.talkMode = true
            h.ai.askForListening()
            assertTrue(h.ai.talkMode && !h.ai.voiceAsk, "it waits for the one on its way")
            h.ai.ear = { _, _ -> flow { emit(Heard.Level(0.3f)); awaitCancellation() } }
        }
        here.complete(Unit)
        until("listened to") { h.ai.hearing && h.ai.voiceLevel > 0f }
        withContext(Dispatchers.Main) { h.ai.shutVoice() }
    }

    /** B348: and goes on with the yes. */
    @Test
    fun aYesToTheModelGoesOnWithTalkMode() = talks { h ->
        withContext(Dispatchers.Main) {
            h.ai.fetches = { _, _ -> Result.success(Unit) }
            h.ai.ear = { _, _ -> flow { emit(Heard.Level(0.3f)); awaitCancellation() } }
            h.ai.talkMode = true
            h.ai.askForListening()
            assertFalse(h.ai.talkMode)
            h.ai.downloadVoiceModel()
            assertTrue(h.ai.talkMode)
        }
        until("listened to") { h.ai.hearing && h.ai.voiceLevel > 0f }
        withContext(Dispatchers.Main) {
            assertTrue(h.ai.talkMode && !h.ai.voiceForTalk)
            h.ai.shutVoice()
        }
    }

    /** Nothing heard is nothing said: what stands in the box is the person's own to send. */
    @Test
    fun aSilenceSendsNothingThatWasTyped() = talks { h ->
        for (silence in listOf("", "  \n")) {
            withContext(Dispatchers.Main) {
                h.ai.wizardOpen = false
                h.ai.ear = { _, _ -> flow { emit(Heard.Final(silence)) } }
                h.ai.draft = "Not yet"
                h.ai.listen(send = true)
            }
            until("over") { !h.ai.hearing && !h.ai.transcribing && h.ai.voiceLevel == 0f }
            withContext(Dispatchers.Main) {
                assertTrue(h.ai.draft.startsWith("Not yet"), h.ai.draft)
                assertFalse(h.ai.wizardOpen, "a message sent with no connection asks for one")
            }
        }
    }
}
