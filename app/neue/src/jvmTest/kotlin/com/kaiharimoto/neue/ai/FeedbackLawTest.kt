package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.feedback.Feedback
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.remote.RemoteDesk
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * AUTONOMY §3, A1: the person's one-tap feedback is the person's alone. The desk's own controls (the chat's crew review, the
 * advisor's journal) and the phone's signed tap write it; no tool of Ai's, no action, nothing of the operator's does — Claude
 * reads it (desk_feedback), never taps it.
 */
class FeedbackLawTest {
    private fun sources(root: String) = File(root).walkTopDown().filter { it.isFile && it.extension == "kt" }.toList()
    private val shipped = listOf("src/sharedMain", "src/jvmMain", "src/androidMain").flatMap { sources("$it/kotlin") }

    @Test
    fun onlyThePersonsControlsWriteIt() {
        val tappers = shipped.filter { Regex("""\.feedback\.tap\(""").containsMatchIn(it.readText()) }.map { it.name }.toSet()
        assertEquals(setOf("AiChat.kt", "SwarmJournalDialog.kt", "RemoteDesk.kt"), tappers, "who taps feedback")
        val writers = (shipped + sources("../core/src/commonMain/kotlin")).filter { f ->
            Regex("""Feedback\.(line|write)\(""").containsMatchIn(f.readText()) && f.name != "Feedback.kt"
        }.map { it.name }.toSet()
        assertEquals(setOf("FeedbackStore.kt", "SyncMerges.kt"), writers, "who writes its lines")
        // Nothing of the operator's reaches the store; its one tool reads.
        val operator = shipped.filter { "/operator/" in it.invariantSeparatorsPath }
        assertTrue(operator.none { "FeedbackStore" in it.readText() || Regex("""\.feedback\.tap\(""").containsMatchIn(it.readText()) })
        assertTrue(OperatorTools.all.first { it.name == OperatorTools.FEEDBACK }.readOnly)
        // No tool of Ai's and no action names it.
        assertTrue(AiTools.all.none { "feedback" in it.name }, "an Ai tool for feedback")
        assertTrue(DeskAction.entries.none { "FEEDBACK" in it.name }, "an action for feedback")
    }

    @Test
    fun thePhonesTapIsKeptOnlyForTheChangeItShowed() = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) }
        val conversation = "s-fb-" + System.nanoTime()
        val w = CrewWrite(1, "t1", "worker", "memory", "guide:d1", "Added an entry", 1_000, "guides/d1.md", CrewWrite.MEMORY, added = listOf("Lead with the engine."))
        h.ai.files.write(CrewReview.path(conversation), CrewReview.write(listOf(w)))
        val desk = RemoteDesk(h.ai)
        val phone = RemoteDevice("Kai's phone", "fp", "key", 0)
        val stale = runCatching { desk.apply(phone, RemoteMessage.Feedback(conversation, "1", Feedback.GOOD, print = "not-what-it-showed")) }
        assertTrue(stale.exceptionOrNull()?.message.orEmpty().contains("not the one your phone showed"), stale.toString())
        assertTrue(h.ai.feedback.all().none { it.target == Feedback.crew(conversation, 1) })
        val said = desk.apply(phone, RemoteMessage.Feedback(conversation, "1", Feedback.GOOD, print = desk.change(conversation, w).print))
        assertEquals("Marked good.", said)
        val tap = h.ai.feedback.all().last { it.target == Feedback.crew(conversation, 1) }
        assertEquals(Feedback.GOOD, tap.kind)
        assertEquals("phone:Kai's phone", tap.via)
        assertFalse(h.ai.crews.reviews.of(conversation).single().state == CrewWrite.KEPT, "a tap is a word, never a Keep")
    }
}
