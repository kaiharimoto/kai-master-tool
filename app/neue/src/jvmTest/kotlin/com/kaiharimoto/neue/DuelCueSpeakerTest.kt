package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.duel.ai.AiCue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals

/** B62: what a button or a watch says to Ai at the table is the app's; what the person says there is theirs. */
class DuelCueSpeakerTest {
    @Test
    fun aCueIsNeverThePersonsWords(): Unit = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val on = AiConnection("c-cue", "anthropic", model = "made-up")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(on), active = on.id)) }
        for ((words, asked) in listOf("Your move" to false, "(trigger) a Summon" to false, "Was that right?" to true)) {
            h.ai.stop()
            h.ai.sendDuel(words, listOf("the table"), null, fresh = true, asked = asked)
            val turn = h.ai.session!!.turns.first { it.role == Role.USER }
            assertEquals(words, turn.text)
            assertEquals(if (asked) listOf(words) else emptyList(), turn.personWords, words)
            assertEquals(if (asked) "" else AiCue.BY, turn.by)
        }
    }
}
