package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals

/** The red team on 680dbe9c: with Ai off on the desk, nothing a phone sends is acted on — by the door or by sync. */
class RemoteAiOffTest {
    @Test
    fun aiOffRefusesEveryMessage() = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        h.neue.update { it.copy(ai = it.ai.copy(enabled = false)) }
        val phone = RemoteDevice("Kai's phone", "fp", "key", 0)
        listOf(
            RemoteMessage.Stop("s1"),
            RemoteMessage.Start("study", "read the field", 30),
            RemoteMessage.Schedule("a1", "pause", "p"),
        ).forEach { m ->
            val said = runCatching { RemoteDesk(h.ai).apply(phone, m) }.exceptionOrNull()?.message
            assertEquals(RemoteDesk.AI_OFF, said, "$m")
        }
    }
}
