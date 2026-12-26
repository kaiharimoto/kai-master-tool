package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMail
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals

/** A phone's letters done one after another, the phone looked for again before each. */
class LettersDoneTest {
    private val phone = RemoteDevice("A made-up phone", "ab", "a2V5", 1)

    private fun letter(seq: Long, message: RemoteMessage?, refusal: String? = null) =
        RemoteMail.Judged(RemoteMail.Letter(phone = phone.fingerprint, seq = seq, at = 1, message = "", signature = ""), message, refusal)

    @Test
    fun aPhoneUnpairedMeanwhileHasNoMoreOfItsLettersDone() = runBlocking {
        for (after in listOf(emptyList(), listOf(phone.copy(approvalKey = "b3RoZXI=")))) {
            var paired = listOf(phone.copy(lastSeen = 5))
            val applied = mutableListOf<RemoteMessage>()
            val said = lettersDone(
                phone,
                listOf(letter(1, RemoteMessage.Stop("s1")), letter(2, RemoteMessage.Stop("s2")), letter(3, null, "more than three days old")),
                9,
                { paired },
            ) { applied += it; paired = after; "Stopped." }
            assertEquals(listOf<RemoteMessage>(RemoteMessage.Stop("s1")), applied)
            assertEquals(
                listOf(
                    RemoteMail.Reply(1, 9, true, "Stopped."),
                    RemoteMail.Reply(2, 9, false, "Refused: this phone is not paired with the desk"),
                    RemoteMail.Reply(3, 9, false, "Refused: more than three days old"),
                ),
                said,
            )
        }
    }

    @Test
    fun oneThatFailsHoldsUpNoOther() = runBlocking {
        val said = lettersDone(phone, listOf(letter(1, RemoteMessage.Stop("s1")), letter(2, RemoteMessage.Stop("s2"))), 9, { listOf(phone) }) {
            if (it == RemoteMessage.Stop("s1")) error("No crew runs.") else "Stopped."
        }
        assertEquals(listOf(false to "Not done: No crew runs.", true to "Stopped."), said.map { it.done to it.said })
    }
}
