package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Unanswered
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.Version
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/** A question the app ended before it was answered says so, and nothing that is on its way does (LATER 36). */
class UnansweredTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val asked = ChatTurn.user("How do I open?", at = 1)
    private val calc = Part.ToolUse("c1", "calculate", buildJsonObject { put("expression", "1+1") })
    private val setting = Part.ToolUse("c2", "set_setting", buildJsonObject { put("key", "poolVisible"); put("value", false) })
    private val asks = Part.ToolUse("c3", "ask_user", buildJsonObject { put("question", "Which deck?"); putJsonArray("options") { add("Mine"); add("Yours") } })

    @OptIn(ExperimentalTestApi::class)
    @Test
    fun aQuestionTheAppEndedOnSaysThatNoAnswerComes() = runDesktopComposeUiTest(width = 420, height = 900) {
        val h = TestHolders.make(scope)
        h.ai.session = AiSession("s", turns = listOf(asked))
        setContent { NuTheme(NuLook.LIGHT) { Box(Modifier.size(420.dp, 900.dp)) { Transcript(h.ai) } } }
        waitUntil { onAllNodesWithText(Unanswered.NONE).fetchSemanticsNodes().isNotEmpty() }
        runOnIdle { h.ai.session = AiSession("s", turns = listOf(asked, ChatTurn(Role.ASSISTANT, listOf(calc), 2))) }
        waitUntil { onAllNodesWithText(Unanswered.BROKE_OFF).fetchSemanticsNodes().isNotEmpty() }
        onNodeWithText(Unanswered.NONE).assertDoesNotExist()
        // What went wrong is said by itself.
        runOnIdle { h.ai.problem = "Made up." to false }
        waitForIdle()
        onNodeWithText(Unanswered.BROKE_OFF).assertDoesNotExist()
    }

    /** The desk may still be at work on what a phone's sync brought: a phone never asks for it a second time. */
    @Test
    fun aQuestionAnotherDeviceIsAtWorkOnSaysNothing() {
        TestHolders.make(scope)
        val sync = File(Platform.dataDir, "sync").apply { mkdirs() }
        fun write(name: String, items: Map<String, Version>) =
            File(sync, name).writeText(Sync.json.encodeToString(SyncState.serializer(), SyncState("d-here", items)))
        fun of(id: String, updated: Long) = AiSession(id, turns = listOf(asked), updatedAt = updated)
        try {
            write("state.json", mapOf("ai/sessions/desks.json" to Version("h", 5_000, "d-there"), "ai/sessions/own.json" to Version("h", 5_000, "d-here")))
            assertTrue(elsewhere(of("desks", 4_000), syncing = false))
            assertFalse(elsewhere(of("own", 4_000), syncing = false))
            // Nothing is known of it: this one's own, unless a sync is bringing it now.
            assertFalse(elsewhere(of("new", 4_000), syncing = false))
            assertTrue(elsewhere(of("new", 4_000), syncing = true))
            assertFalse(elsewhere(of("desks", 9_000), syncing = false), "gone on with here since")
            write("taken.jsonl", mapOf("ai/sessions/own.json" to Version("i", 6_000, "d-there")))
            assertTrue(elsewhere(of("own", 5_500), syncing = false), "brought by a sync that has not ended")
        } finally {
            sync.deleteRecursively()
        }
        assertFalse(elsewhere(of("desks", 4_000), syncing = false), "never synced")
    }

    /** Steps, an ask-first card, a question of Ai's own and a queued message: looked at all through, and at each of them. */
    @Test
    fun anAnswerOnItsWayNeverSaysIt() = runBlocking {
        val h = TestHolders.make(scope)
        val seen = CopyOnWriteArrayList<String>()
        fun look(at: String) = unanswered(h.ai)?.let { seen += "$at: $it" }
        val model = object : ModelBackend {
            override val runsOwnLoop = false
            var n = 0
            override fun turn(request: TurnRequest) = flow {
                withContext(Dispatchers.Main) { look("round $n") }
                delay(40)
                val steps = listOf(calc, setting, asks)
                val at = n++
                emit(
                    if (at < steps.size) BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(steps[at])), Usage(1, 1))
                    else BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Like this."), Usage(1, 1)),
                )
            }
        }
        withContext(Dispatchers.Main) {
            h.connect(model)
            // The conversation is of before this launch, and its question stands.
            h.ai.session = AiSession("s", connection = "c", turns = listOf(asked))
            assertEquals(Unanswered.NONE, unanswered(h.ai))
            h.ai.send("How do I open?")
            // Even if every turn were older than the launch, one that is worked on says nothing.
            h.ai.openedAt = Long.MAX_VALUE
            look("sent")
        }
        val eye = scope.launch(Dispatchers.Main) { while (true) { if (h.ai.running) look("on its way"); delay(1) } }
        until { h.ai.confirm != null }
        withContext(Dispatchers.Main) {
            look("asks first")
            h.ai.submit("And then?")
            look("queued")
            h.ai.confirm!!.reply(true)
        }
        until { h.ai.question != null }
        withContext(Dispatchers.Main) { look("its own question"); h.ai.question!!.reply("Mine") }
        until { !h.ai.running }
        eye.cancel()
        withContext(Dispatchers.Main) { assertNull(unanswered(h.ai), "answered") }
        assertTrue(model.n >= 4, "${model.n}")
        assertEquals(emptyList(), seen)
    }

    private fun NeueHolders.connect(model: ModelBackend) {
        val conn = AiConnection("c", "anthropic", model = "scripted")
        neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, tiers = it.ai.tiers.copy(write = TierPrefs.ASK))) }
        ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to model
    }

    private suspend fun until(check: () -> Boolean) = withTimeout(20_000) { while (!withContext(Dispatchers.Main) { check() }) delay(5) }
}
