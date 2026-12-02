package com.kaiharimoto.mastertool.core.ai.remote

import java.security.KeyPairGenerator
import java.security.KeyFactory
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.security.spec.X509EncodedKeySpec
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The remote through sync (2026-12): signed letters, a number per phone only rising, replays and forgeries refused. */
@OptIn(ExperimentalEncodingApi::class)
class RemoteMailTest {
    private val keys = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
    private val other = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
    private val phone = "ab12cd34ef56ab12cd34ef56"
    private val device = RemoteDevice("Kai's phone", phone, Base64.encode(keys.public.encoded), 1L)
    private val check = SignatureCheck { pub, data, sig ->
        runCatching {
            Signature.getInstance("SHA256withECDSA").apply {
                initVerify(KeyFactory.getInstance("EC").generatePublic(X509EncodedKeySpec(pub)))
                update(data)
            }.verify(sig)
        }.getOrDefault(false)
    }
    private val now = 1_764_633_600_000L

    private fun letter(seq: Long, m: RemoteMessage, at: Long = now, signer: java.security.PrivateKey = keys.private): RemoteMail.Letter {
        val text = RemoteMessages.encode(m)
        val sig = Signature.getInstance("SHA256withECDSA").apply { initSign(signer); update(RemoteMail.signed(phone, seq, at, text)) }.sign()
        return RemoteMail.Letter(phone = phone, seq = seq, at = at, message = text, signature = Base64.encode(sig))
    }

    private fun judge(letters: List<RemoteMail.Letter>, seen: Map<String, Long> = emptyMap()) =
        RemoteMail.judge(letters, listOf(device), seen, setOf("study"), now, check)

    @Test
    fun aSignedLetterIsAppliedOnceInItsOrder() {
        val (j, seen) = judge(listOf(letter(2, RemoteMessage.Stop("s1")), letter(1, RemoteMessage.Start("study", "read the field", 30))))
        assertEquals(listOf(1L, 2L), j.map { it.letter.seq })
        assertTrue(j.all { it.refusal == null && it.message != null }, "$j")
        assertEquals(2L, seen[phone])
        // Seen again (a copy, a restore): refused, never applied twice.
        val (again, _) = judge(listOf(letter(2, RemoteMessage.Stop("s1"))), seen)
        assertNotNull(again.single().refusal)
    }

    @Test
    fun aForgeryNeverMovesTheNumberAndOtherRefusalsSaySo() {
        val forged = letter(9_000_000, RemoteMessage.Stop("s1"), signer = other.private)
        val (j, seen) = judge(listOf(forged, letter(3, RemoteMessage.Stop("s1"))))
        assertEquals("its signature is not this phone's", j.first { it.letter.seq == 9_000_000L }.refusal)
        assertNull(j.first { it.letter.seq == 3L }.refusal)
        assertEquals(3L, seen[phone], "a forged number blocks nothing")
        // Stale, dated ahead, a profile not on the desk, an unpaired phone, a message altered after signing.
        assertNotNull(judge(listOf(letter(1, RemoteMessage.Stop("s1"), at = now - RemoteMail.MAX_AGE_MS - 1))).first.single().refusal)
        assertNotNull(judge(listOf(letter(1, RemoteMessage.Stop("s1"), at = now + RemoteApproval.SKEW_MS + 1))).first.single().refusal)
        val wrongProfile = judge(listOf(letter(1, RemoteMessage.Start("delete-everything", "x", 30))))
        assertNotNull(wrongProfile.first.single().refusal)
        assertEquals(1L, wrongProfile.second[phone], "a signed letter refused for its shape still spends its number")
        assertNotNull(RemoteMail.judge(listOf(letter(1, RemoteMessage.Stop("s1"))), emptyList(), emptyMap(), setOf("study"), now, check).first.single().refusal)
        val altered = letter(1, RemoteMessage.Stop("s1")).let { it.copy(message = RemoteMessages.encode(RemoteMessage.Stop("s2"))) }
        assertEquals("its signature is not this phone's", judge(listOf(altered)).first.single().refusal)
    }

    @Test
    fun theFilesReadAsTheyAreWrittenAndThePathsStayInTheirFolders() {
        val l = letter(5, RemoteMessage.Stop("s1"))
        assertEquals(l, RemoteMail.read(RemoteMail.write(l)))
        assertNull(RemoteMail.read("x".repeat(RemoteMessages.MOST * 2 + 1)))
        assertEquals("mail/ab12cd34ef56ab12/5.json", RemoteMail.path(phone, 5))
        assertEquals("mail/unknown/1.json", RemoteMail.path("../../", 1))
        val replies = (1..40).map { RemoteMail.Reply(it.toLong(), now, true, "Stopping.") }
        assertEquals(RemoteMail.MOST, RemoteMail.readReplies(RemoteMail.writeReplies(replies)).size)
        assertEquals(mapOf(phone to 4L), RemoteMail.readSeen(RemoteMail.writeSeen(mapOf(phone to 4L))))
    }
}
