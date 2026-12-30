package com.kaiharimoto.neue.remote

import androidx.compose.runtime.snapshots.Snapshot
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlin.concurrent.thread
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse

/** A phone's Stop comes in on that phone's own thread: the panel's run is ended on the window's, which alone writes its state. */
class RemoteStopTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val phone = RemoteDevice("A phone", "fp", "key", 0)

    @Test
    fun aPhonesStopEndsThePanelsRunOnTheWindowsThread() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-stop", "anthropic", model = "scripted")
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id)) } }
        val began = CompletableDeferred<Unit>()
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
                began.complete(Unit)
                awaitCancellation()
            }
        }
        val desk = RemoteDesk(h.ai)
        desk.apply(phone, RemoteMessage.Start(RunProfile.FREE_HAND, "Write my notes in.", 20))
        withTimeout(20_000) { began.await() }
        val id = withContext(Dispatchers.Main) { h.ai.session!!.id }
        var here = 0
        var said = ""
        thread(name = "a phone's line") {
            val own = Thread.currentThread()
            val watched = Snapshot.registerGlobalWriteObserver { if (Thread.currentThread() === own) here++ }
            try {
                said = runBlocking { desk.apply(phone, RemoteMessage.Stop(id)) }
            } finally {
                watched.dispose()
            }
        }.join(20_000)
        assertEquals("Stopping.", said)
        assertFalse(withContext(Dispatchers.Main) { h.ai.running }, "it is stopped")
        assertEquals(0, here, "nothing of the panel is written on the phone's thread")
        scope.cancel()
    }
}
