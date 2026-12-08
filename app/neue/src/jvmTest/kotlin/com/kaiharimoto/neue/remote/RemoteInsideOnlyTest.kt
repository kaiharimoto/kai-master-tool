package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * IMPROVEMENTS #78: the phone's crew start carries the desk dialog's "Nothing from outside the app", signed with the rest of
 * the start (`RemoteMessages.approves`), and the desk reads it as the dialog's switch is read.
 */
class RemoteInsideOnlyTest {
    private val conn = AiConnection("c-phone", "anthropic", model = "scripted")

    /** A root that answers at once and offers nothing more: what was offered to it is kept. */
    private class Answers(val seen: MutableList<TurnRequest>) : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            if (!request.system.startsWith("You check")) seen += request
            emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Done."), Usage(input = 10, output = 1)))
        }
    }

    private suspend fun started(m: RemoteMessage.Start): Triple<String, RunProfile, TurnRequest> {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id, tiers = it.ai.tiers.copy(outward = TierPrefs.ALLOW))) }
        }
        val seen = java.util.Collections.synchronizedList(mutableListOf<TurnRequest>())
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to Answers(seen)
        val said = RemoteDesk(h.ai).apply(RemoteDevice("Kai's phone", "fp", "key", 0), m)
        val id = withContext(Dispatchers.Main) { h.ai.session!!.id }
        withTimeout(20_000) { while (seen.isEmpty() || h.ai.running) delay(20) }
        return Triple(said, assertNotNull(h.ai.crews.profileOf(id)), seen.first())
    }

    @Test
    fun thePhonesSwitchStartsACrewThatReadsNothingFromOutside() = runBlocking {
        val (said, profile, root) = started(RemoteMessage.Start(RunProfile.FREE_HAND, "Write my notes in.", 20, insideOnly = true))
        assertTrue("reading nothing from outside the app" in said, said)
        assertTrue(profile.insideOnly)
        assertEquals(TierPrefs.OFF, profile.tiers.outward)
        assertFalse(root.serverWeb)
        assertTrue(root.tools.none { it.name == "web_search" || it.name == "rulings" })
    }

    @Test
    fun withoutItThePhonesStartIsAsItWas() = runBlocking {
        val (said, profile, root) = started(RemoteMessage.Start(RunProfile.FREE_HAND, "Find what beats the deck.", 20))
        assertFalse("outside" in said, said)
        assertFalse(profile.insideOnly)
        assertTrue(root.serverWeb)
    }
}
