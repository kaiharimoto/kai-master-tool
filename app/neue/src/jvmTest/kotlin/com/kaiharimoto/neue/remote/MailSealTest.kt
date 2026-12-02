package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMail
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/**
 * The review of slice 11: what the desk writes to sync is sealed with its TLS key and opened on the phone against the pin. A
 * feed anyone put in the synced folder is not shown; a reply file swapped in or rewritten is not believed.
 */
class MailSealTest {
    private val desk = DeskCertificate.make("Kai's desk")
    private val feed = RemoteFeed.encode(RemoteFeed(questions = listOf(RemoteFeed.Question("s1", "q1", "scout", "Allow Ai to write?", "write_deck"))))

    @Test
    fun theDesksFeedOpensAgainstItsPin() {
        val sealed = MailSeal.seal(desk, RemoteMail.FEED, feed)
        assertEquals(feed, MailSeal.open(sealed, RemoteMail.FEED, desk.fingerprint))
    }

    @Test
    fun aFeedWithABadSignatureIsNotShown() {
        // Planted whole: a plain feed, no seal.
        assertNull(MailSeal.open(feed, RemoteMail.FEED, desk.fingerprint))
        // Sealed by another desk, with its own certificate: the pin is not that one.
        val other = DeskCertificate.make("someone else's desk")
        assertNull(MailSeal.open(MailSeal.seal(other, RemoteMail.FEED, feed), RemoteMail.FEED, desk.fingerprint))
        // The desk's own certificate, someone else's signature: refused.
        val theirs = RemoteMail.readSealed(MailSeal.seal(other, RemoteMail.FEED, feed))!!
        val ours = RemoteMail.readSealed(MailSeal.seal(desk, RemoteMail.FEED, feed))!!
        assertNull(MailSeal.open(RemoteMail.writeSealed(ours.copy(sig = theirs.sig)), RemoteMail.FEED, desk.fingerprint))
        // The desk's seal, the payload changed after: refused.
        val planted = feed.replace("Allow Ai to write?", "Allow Ai to read the guide?")
        assertNull(MailSeal.open(RemoteMail.writeSealed(ours.copy(payload = planted)), RemoteMail.FEED, desk.fingerprint))
        // Not JSON at all.
        assertNull(MailSeal.open("{", RemoteMail.FEED, desk.fingerprint))
        assertNull(MailSeal.open(null, RemoteMail.FEED, desk.fingerprint))
    }

    @Test
    fun aReplyFileSwappedInIsNotBelieved() {
        val a = RemoteMail.replies("aaaaaaaaaaaaaaaa")
        val b = RemoteMail.replies("bbbbbbbbbbbbbbbb")
        val replies = RemoteMail.writeReplies(listOf(RemoteMail.Reply(3, 1_000, true, "Kept.")))
        val sealedForA = MailSeal.seal(desk, a, replies)
        assertEquals(replies, MailSeal.open(sealedForA, a, desk.fingerprint))
        // Phone A's replies moved into phone B's file, or into the feed's: the path is signed, so they do not open.
        assertNull(MailSeal.open(sealedForA, b, desk.fingerprint))
        assertNull(MailSeal.open(sealedForA, RemoteMail.FEED, desk.fingerprint))
        // A replies file written by someone with the folder, unsealed: nothing in it believed.
        assertEquals(emptyList(), RemoteMail.readReplies(MailSeal.open(replies, b, desk.fingerprint)))
    }
}
