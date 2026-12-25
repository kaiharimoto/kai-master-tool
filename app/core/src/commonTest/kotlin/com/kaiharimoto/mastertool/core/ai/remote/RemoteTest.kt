package com.kaiharimoto.mastertool.core.ai.remote

import com.kaiharimoto.mastertool.core.sync.InboundPath
import com.kaiharimoto.mastertool.core.sync.Sha256
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Phase O, O.3e: the remote's pairing, its signed yes, and the five things a phone may send (`O.md` §10.2). */
@OptIn(ExperimentalEncodingApi::class)
class RemoteTest {
    private var counter = 0
    private val random: (Int) -> ByteArray = { n -> ByteArray(n) { i -> (i * 31 + counter++).toByte() } }
    private val desk = "a".repeat(64)
    private val phone = "b".repeat(64)

    /** A stand-in for ECDSA: a "signature" is SHA-256 of the key and the data, which only the key's holder makes here. */
    private val check = SignatureCheck { pub, data, sig -> sig.contentEquals(Sha256.digest(pub + data)) }
    private val key = "approval-key".encodeToByteArray()
    private fun sign(kind: String, id: String, nonce: String, time: Long, with: ByteArray = key) =
        Approval(nonce, time, Base64.encode(Sha256.digest(with + RemoteApproval.signed(kind, id, nonce, time))))

    @Test
    fun aPhonePairsOnceWithTheCodeShownAndFiveFailuresCloseTheWindow() {
        val w = RemotePairing.open(now = 0, random)
        assertEquals(600, w.secondsLeft(0))
        val bad = RemotePairing.attempt(w, 1_000, phone, ByteArray(32))
        assertIs<RemotePairing.Outcome.Refused>(bad)
        assertEquals(1, w.failures)
        assertEquals(RemotePairing.Outcome.Paired(phone), RemotePairing.attempt(w, 2_000, phone, RemotePairing.proof(w.secret, phone)))
        // One phone a window.
        assertIs<RemotePairing.Outcome.Refused>(RemotePairing.attempt(w, 3_000, "c".repeat(64), RemotePairing.proof(w.secret, "c".repeat(64))))
        // Five failures close a window, even before its time; a closed one pairs no one.
        val w2 = RemotePairing.open(0, random)
        repeat(4) { assertTrue(!(RemotePairing.attempt(w2, 1, phone, ByteArray(32)) as RemotePairing.Outcome.Refused).closed) }
        assertTrue((RemotePairing.attempt(w2, 1, phone, ByteArray(32)) as RemotePairing.Outcome.Refused).closed)
        assertIs<RemotePairing.Outcome.Refused>(RemotePairing.attempt(w2, 2, phone, RemotePairing.proof(w2.secret, phone)))
        // Past its ten minutes, or for a certificate already pinned, no.
        val w3 = RemotePairing.open(0, random)
        assertIs<RemotePairing.Outcome.Refused>(RemotePairing.attempt(w3, RemotePairing.WINDOW_MS, phone, RemotePairing.proof(w3.secret, phone)))
        val w4 = RemotePairing.open(0, random)
        assertIs<RemotePairing.Outcome.Refused>(RemotePairing.attempt(w4, 1, phone, RemotePairing.proof(w4.secret, phone), known = setOf(phone)))
        assertIs<RemotePairing.Outcome.Refused>(RemotePairing.attempt(null, 1, phone, ByteArray(32)))
    }

    @Test
    fun theQrCarriesTheAddressTheSecretAndTheDesksFingerprint() {
        val w = RemotePairing.open(0, random)
        val code = assertNotNull(RemotePairing.read(RemotePairing.qr("192.168.1.20", 48123, w.secret, desk)))
        assertEquals("192.168.1.20", code.address)
        assertEquals(48123, code.port)
        assertTrue(code.secret.contentEquals(w.secret))
        assertEquals(desk, code.deskFingerprint)
        assertNull(RemotePairing.read("NMTR1:1.2.3.4:99999:00:" + desk))
        assertNull(RemotePairing.read("NMT1:whatever"))
    }

    @Test
    fun aYesIsTheOwnersSignatureOverExactlyWhatItApprovesOnce() {
        val nonces = Nonces()
        val now = 10_000_000L
        val n = nonces.issue("p1", now, random)
        fun refusal(a: Approval?, id: String = "s1/q1") = RemoteApproval.refusal(a, "answer", id, "p1", key, nonces, now, check)
        assertNotNull(refusal(null), "no signature, no yes")
        assertNull(refusal(sign("answer", "s1/q1", n, now)))
        assertNotNull(refusal(sign("answer", "s1/q1", n, now)), "a nonce is used once: a replay is refused")
        val n2 = nonces.issue("p1", now, random)
        assertNotNull(refusal(sign("answer", "s1/q2", n2, now)), "signed over another question")
        val n3 = nonces.issue("p1", now, random)
        assertNotNull(refusal(sign("answer", "s1/q1", n3, now, with = "another-key".encodeToByteArray())), "another key")
        val n4 = nonces.issue("p1", now, random)
        assertNotNull(refusal(sign("answer", "s1/q1", n4, now - RemoteApproval.SKEW_MS - 1)), "its time two minutes off")
        val n5 = nonces.issue("p2", now, random)
        assertNotNull(refusal(sign("answer", "s1/q1", n5, now)), "a nonce issued to another phone")
        // A line break in a signed field is refused on both sides: "a\nb" could otherwise sign as two fields (review, 3).
        val n8 = nonces.issue("p1", now, random)
        assertNotNull(RemoteApproval.refusal(Approval(n8, now, "AAAA"), "answer", "s1/q1\nstart", "p1", key, nonces, now, check))
        assertTrue(runCatching { RemoteApproval.signed("answer", "s1\rq1", "n", now) }.isFailure)
        // A nonce expires with its window, and goes when the connection ends.
        val late = Nonces(ttlMs = 1_000)
        val n6 = late.issue("p1", 0, random)
        assertTrue(!late.consume("p1", n6, 1_000))
        val n7 = nonces.issue("p1", now, random)
        nonces.drop("p1")
        assertNotNull(refusal(sign("answer", "s1/q1", n7, now)))
    }

    @Test
    fun aPhoneSendsFiveThingsAndNeverAProfile() {
        val nonces = Nonces()
        val now = 5_000_000L
        val saved = setOf("look-only", "study")
        fun refusal(m: RemoteMessage) = RemoteMessages.refusal(m, "p1", key, saved, nonces, now, check)
        // What grants nothing needs no signature.
        assertNull(refusal(RemoteMessage.Stop("s1")))
        assertNull(refusal(RemoteMessage.Answer("s1", "q1", RemoteMessages.NO)))
        assertNull(refusal(RemoteMessage.Answer("s1", "q1", RemoteMessages.ASSUME)))
        assertNotNull(refusal(RemoteMessage.Answer("s1", "q1", RemoteMessages.YES)))
        assertNotNull(refusal(RemoteMessage.Answer("s1", "q1", "please")))
        // The review of slice 11: a yes signs the question as the phone showed it. Signed over its print, applied; sent with
        // another print, refused; a yes with no print (nothing older sends one) refused.
        assertNull(refusal(RemoteMessage.Answer("s1", "q1", RemoteMessages.YES, sign("answer", "s1/q1/pA", nonces.issue("p1", now, random), now), print = "pA")))
        assertNotNull(refusal(RemoteMessage.Answer("s1", "q1", RemoteMessages.YES, sign("answer", "s1/q1/pA", nonces.issue("p1", now, random), now), print = "pB")))
        assertTrue("update Neue" in refusal(RemoteMessage.Answer("s1", "q1", RemoteMessages.YES, sign("answer", "s1/q1/", nonces.issue("p1", now, random), now)))!!)
        // A Start names a saved profile, signed; an unknown name is refused before anything is checked.
        assertTrue("saved on the desk" in refusal(RemoteMessage.Start("free hand, my way", "go", 30, sign("start", "free hand, my way/30/" + Sha256.hex("go") + "/" + Sha256.hex(""), nonces.issue("p1", now, random), now)))!!)
        assertNull(refusal(RemoteMessage.Start("study", "read the field", 45, sign("start", "study/45/" + Sha256.hex("read the field") + "/" + Sha256.hex(""), nonces.issue("p1", now, random), now))))
        // The review of 4759b373: the brief is signed too — changed after the prompt, refused.
        assertNotNull(refusal(RemoteMessage.Start("study", "delete every deck", 45, sign("start", "study/45/" + Sha256.hex("read the field") + "/" + Sha256.hex(""), nonces.issue("p1", now, random), now))))
        assertNotNull(refusal(RemoteMessage.Start("study", "read the field", 45)))
        // The review of eac64757: the budget is signed — minutes changed in transit, refused; none or too many, refused.
        assertNotNull(refusal(RemoteMessage.Start("study", "read the field", 600, sign("start", "study/45/" + Sha256.hex("read the field") + "/" + Sha256.hex(""), nonces.issue("p1", now, random), now))))
        assertNotNull(refusal(RemoteMessage.Start("study", "read the field", 0, sign("start", "study/0/" + Sha256.hex("read the field") + "/" + Sha256.hex(""), nonces.issue("p1", now, random), now))))
        // Nothing from outside the app (#78): signed when on, so it cannot be dropped or added in transit; off, the id is as before.
        val inside = "study/45/" + Sha256.hex("read the field") + "/" + Sha256.hex("") + RemoteMessages.INSIDE_ONLY
        assertNull(refusal(RemoteMessage.Start("study", "read the field", 45, sign("start", inside, nonces.issue("p1", now, random), now), insideOnly = true)))
        assertNotNull(refusal(RemoteMessage.Start("study", "read the field", 45, sign("start", inside, nonces.issue("p1", now, random), now))), "signed on, sent off")
        assertNotNull(refusal(RemoteMessage.Start("study", "read the field", 45, sign("start", "study/45/" + Sha256.hex("read the field") + "/" + Sha256.hex(""), nonces.issue("p1", now, random), now), insideOnly = true)), "signed off, sent on")
        assertNull(refusal(RemoteMessage.Schedule("a1", "pause", "pr1", sign("schedule", "a1/pause/pr1", nonces.issue("p1", now, random), now))))
        assertNotNull(refusal(RemoteMessage.Schedule("a1", "delete", "pr1", sign("schedule", "a1/delete/pr1", nonces.issue("p1", now, random), now))))
        // The print shown is the print signed: another one in transit, refused.
        assertNotNull(refusal(RemoteMessage.Schedule("a1", "confirm", "pr2", sign("schedule", "a1/confirm/pr1", nonces.issue("p1", now, random), now))))
        assertNull(refusal(RemoteMessage.Review("s1", "3", keep = false, approval = sign("review", "s1/3/undo/pr3", nonces.issue("p1", now, random), now), print = "pr3")))
        // Review from the phone (2026-12): a change is named by its number in its crew's review, nothing else.
        assertNotNull(refusal(RemoteMessage.Review("s1", "c3", keep = false, approval = sign("review", "s1/c3/undo/pr3", nonces.issue("p1", now, random), now), print = "pr3")))
        assertNotNull(refusal(RemoteMessage.Review("s1", "0", keep = true, approval = sign("review", "s1/0/keep/pr3", nonces.issue("p1", now, random), now), print = "pr3")))
        // Unsigned, a Keep is refused like any grant.
        assertNotNull(refusal(RemoteMessage.Review("s1", "4", keep = true, print = "pr4")))
        // The review of slice 10: the change as the phone showed it is signed. A signature over one change's print, sent for
        // another change of the same number, is refused; and a Review without a print (nothing older sends one) is refused.
        assertNotNull(refusal(RemoteMessage.Review("s1", "3", keep = true, approval = sign("review", "s1/3/keep/prA", nonces.issue("p1", now, random), now), print = "prB")))
        assertTrue("as the phone showed it" in refusal(RemoteMessage.Review("s1", "3", keep = true, approval = sign("review", "s1/3/keep/", nonces.issue("p1", now, random), now)))!!)
        // The wire: each kind round-trips; an unknown kind, a profile sent whole or a huge message is nothing.
        val start = RemoteMessage.Start("study", "x", 30, Approval("n", 1, "s"))
        assertEquals(start, RemoteMessages.decode(RemoteMessages.encode(start)))
        assertNull(RemoteMessages.decode("""{"type":"set_tiers","write":"allow"}"""))
        assertEquals(RemoteMessage.Start("study", "x", 30), RemoteMessages.decode("""{"type":"start","profile":"study","brief":"x","minutes":30,"tiers":{"write":"allow"}}"""), "extra keys are read past, never applied")
        // A phone from before #78 sends no switch: off, as it always was.
        assertEquals(false, (RemoteMessages.decode("""{"type":"start","profile":"study","brief":"x","minutes":30}""") as RemoteMessage.Start).insideOnly)
        assertNull(RemoteMessages.decode("x".repeat(RemoteMessages.MOST + 1)))
    }

    @Test
    fun aPairedPhoneIsItsPinAndARevokedOneIsNothing() {
        val a = RemoteDevice("Kai's phone", phone, "cHVi", pairedAt = 1)
        var list = RemoteDevices.pin(emptyList(), a)!!
        assertEquals(a, RemoteDevices.of(list, phone.uppercase()))
        assertNull(RemoteDevices.of(list, desk), "an unknown certificate gets nothing")
        list = RemoteDevices.revoke(list, phone)
        assertNull(RemoteDevices.of(list, phone), "revoked: nothing, not even the crew list")
        assertTrue(RemoteDevices.write(list).trimStart().startsWith("["))
        assertEquals(emptyList(), RemoteDevices.read("{"))
        assertTrue(InboundPath.aiPrivate(RemoteDevices.PATH), "never synced or backed up")
        val full = (1..RemoteDevices.MOST).fold(emptyList<RemoteDevice>()) { l, n -> RemoteDevices.pin(l, a.copy(fingerprint = n.toString().padStart(64, '0')))!! }
        assertNull(RemoteDevices.pin(full, a))
        val line = RemoteDevices.logLine(a, accepted = false, why = "a certificate other than the pinned one")
        assertEquals("Remote: a paired phone: refused (a certificate other than the pinned one)", line)
        assertTrue("cHVi" !in line && phone !in line, "never a key in the log")
        assertTrue("Kai" !in line, "nor what its owner calls it")
    }

    /** The review of b68f50a8: the approval key's guard by API level, and no key at all without a screen lock. */
    @Test
    fun theApprovalKeyIsGuardedByWhatThePhoneOffers() {
        assertEquals(ApprovalKeyPlan.REFUSE, ApprovalKeyPlan.of(api = 34, screenLock = false, biometricEnrolled = true))
        assertEquals(ApprovalKeyPlan.REFUSE, ApprovalKeyPlan.of(api = 26, screenLock = false, biometricEnrolled = false))
        assertEquals(ApprovalKeyPlan.PER_USE_ANY, ApprovalKeyPlan.of(api = 30, screenLock = true, biometricEnrolled = false))
        assertEquals(ApprovalKeyPlan.PER_USE_BIOMETRIC, ApprovalKeyPlan.of(api = 29, screenLock = true, biometricEnrolled = true))
        assertEquals(ApprovalKeyPlan.CREDENTIAL_WINDOW, ApprovalKeyPlan.of(api = 26, screenLock = true, biometricEnrolled = false))
        assertEquals(ApprovalKeyPlan.CREDENTIAL_WINDOW, ApprovalKeyPlan.of(api = 27, screenLock = true, biometricEnrolled = true), "no framework prompt before 28")
        assertEquals(ApprovalKeyPlan.CREDENTIAL_WINDOW, ApprovalKeyPlan.of(api = 29, screenLock = true, biometricEnrolled = false))
        assertTrue(ApprovalKeyPlan.VALIDITY_SECONDS <= 60)
    }

    /**
     * a4b6f6fe's review: the platform asked how the phone locks may throw (a missing permission, a vendor's service). A lock
     * that cannot be read refuses with words; biometrics that cannot be read count as none — the credential's own screen,
     * still the owner's yes. Never a throw.
     */
    @Test
    fun aPlatformThatThrowsIsARefusalOrTheCredentialNeverAThrow() {
        val boom: () -> Boolean = { throw IllegalStateException("Must have USE_BIOMETRIC permission") }
        assertEquals(ApprovalKeyPlan.Reading(ApprovalKeyPlan.REFUSE, ApprovalKeyPlan.UNREADABLE), ApprovalKeyPlan.read(34, boom, { true }))
        assertEquals(ApprovalKeyPlan.Reading(ApprovalKeyPlan.REFUSE, ApprovalKeyPlan.NO_LOCK), ApprovalKeyPlan.read(34, { false }, boom))
        assertEquals(ApprovalKeyPlan.Reading(ApprovalKeyPlan.PER_USE_ANY), ApprovalKeyPlan.read(34, { true }, boom))
        assertEquals(ApprovalKeyPlan.Reading(ApprovalKeyPlan.CREDENTIAL_WINDOW), ApprovalKeyPlan.read(29, { true }, boom), "biometrics unread: the credential's screen")
        assertEquals(ApprovalKeyPlan.Reading(ApprovalKeyPlan.PER_USE_BIOMETRIC), ApprovalKeyPlan.read(29, { true }, { true }))
    }

    /** The emulator walk's find: one of a phone's connections ending never spends another's nonce; unpairing spends them all. */
    @Test
    fun aConnectionsNoncesAreItsOwn() {
        val nonces = Nonces()
        val one = Nonces.connection("fp", 1)
        val two = Nonces.connection("fp", 2)
        val a = nonces.issue(one, 0) { ByteArray(it) { 1 } }
        val b = nonces.issue(two, 0) { ByteArray(it) { 2 } }
        nonces.drop(two)
        assertTrue(nonces.consume(one, a, 1), "the live line's nonce outlives the other socket")
        assertFalse(nonces.consume(two, b, 1))
        val c = nonces.issue(one, 0) { ByteArray(it) { 3 } }
        assertFalse(nonces.consume(two, c, 1), "a nonce is spent only on the connection it was issued to")
        val d = nonces.issue(one, 0) { ByteArray(it) { 4 } }
        nonces.dropAll("fp")
        assertFalse(nonces.consume(one, d, 1), "unpaired: every connection's nonces gone")
    }

    /** The prompt says what the yes is for, in the message's own words; what grants nothing shows no prompt. */
    @Test
    fun thePromptSaysWhatTheYesIsFor() {
        assertEquals("Allow Ai to write to Labrynth?", RemoteMessages.words(RemoteMessage.Answer("s", "q", RemoteMessages.YES), asked = "Allow Ai to write to Labrynth"))
        assertEquals("Start a swarm under 'study' for 45 minutes: read the field?", RemoteMessages.words(RemoteMessage.Start("study", "read the field", 45)))
        assertEquals(
            "Start a swarm under 'study' for 45 minutes, reading nothing from outside the app: read the field?",
            RemoteMessages.words(RemoteMessage.Start("study", "read the field", 45, insideOnly = true)),
        )
        assertNull(RemoteMessages.words(RemoteMessage.Stop("s")))
        assertNull(RemoteMessages.words(RemoteMessage.Answer("s", "q", RemoteMessages.NO)))
    }

    /** The review of 7e31419e: nonces are pruned as they are issued, and a connection holds at most a few. */
    @Test
    fun noncesAreBoundedOnAConnection() {
        val nonces = Nonces(ttlMs = 1_000)
        // A random that never repeats (the shared one's bytes wrap after sixteen calls).
        var k = 0
        val random: (Int) -> ByteArray = { size -> ByteArray(size) { i -> if (i < 4) (k shr (8 * i)).toByte() else 0 }.also { k++ } }
        val all = (0 until Nonces.MOST * 3).map { nonces.issue("p1", 0, random) }
        assertTrue(all.dropLast(Nonces.MOST).none { nonces.consume("p1", it, 0) }, "the oldest went first")
        val newest = all.last()
        assertTrue(nonces.consume("p1", newest, 0))
        val old = nonces.issue("p1", 0, random)
        nonces.issue("p1", 5_000, random)
        assertTrue(!nonces.consume("p1", old, 500), "an expired nonce was pruned when the next was issued")
    }

    /** The review of 7e31419e: an id whose parts hold '/' could be read two ways, so it is never signed or checked. */
    @Test
    fun aSlashInASignedIdIsRefused() {
        assertNotNull(RemoteMessages.ambiguity(RemoteMessage.Answer("s1/q1", "q2", RemoteMessages.YES)))
        assertNotNull(RemoteMessages.ambiguity(RemoteMessage.Review("s1", "c/3", keep = true)))
        assertNotNull(RemoteMessages.ambiguity(RemoteMessage.Review("s1", "3", keep = true, print = "a/b")))
        assertNotNull(RemoteMessages.ambiguity(RemoteMessage.Schedule("a/1", "pause", "pr1")))
        assertNull(RemoteMessages.ambiguity(RemoteMessage.Answer("s1", "q1", RemoteMessages.YES)))
        assertNull(RemoteMessages.ambiguity(RemoteMessage.Start("a/b profile", "go", 30)))
        val nonces = Nonces()
        assertNotNull(RemoteMessages.refusal(RemoteMessage.Answer("s1/q1", "q2", RemoteMessages.YES), "p1", key, emptySet(), nonces, 0, check))
    }

    /**
     * Review from the phone (2026-12): the prompt shows the change being signed; the feed carries at most [RemoteFeed.MOST]
     * changes, each whole (the red team on 680dbe9c: what a print covers is never clipped).
     */
    @Test
    fun aReviewSignsTheChangeItShows() {
        assertEquals("Keep this change of Ai's: write_guide · guide:labrynth, +2 −0 entries?", RemoteMessages.words(RemoteMessage.Review("s1", "4", keep = true), asked = "write_guide · guide:labrynth, +2 −0 entries"))
        assertEquals("Undo this change of Ai's?", RemoteMessages.words(RemoteMessage.Review("s1", "4", keep = false)))
        val long = RemoteFeed(reviews = List(40) { RemoteFeed.Change("s1", "$it", "scout (t1)", "x".repeat(500), "y".repeat(500), "z".repeat(500)) }).clipped()
        assertEquals(RemoteFeed.MOST, long.reviews.size)
        assertTrue(long.reviews.all { it.on.length == 500 && it.words.length == 500 && it.summary.length == 500 }, "whole")
        // An older phone reads a feed with changes in it, and a feed without them reads as none.
        assertEquals(emptyList(), RemoteFeed.decode("""{"crews":[],"questions":[]}""")!!.reviews)
    }

    /**
     * The review of slice 10: two changes with the same number (a stale screen, a review read again) never share a print —
     * what made the change, on what, its words — so a yes signed for one is never good for the other.
     */
    @Test
    fun aChangesPrintIsWhatThePhoneShowed() {
        val a = RemoteFeed.Change("s1", "3", "scout (t1)", "write_guide · guide:labrynth", "the opener", "+2 −0 entries")
        val b = a.copy(on = "write_guide · guide:tenpai", summary = "+1 −1 entries")
        assertEquals(64, RemoteMessages.print(a).length, "the whole hash (the re-check of f3caf14a)")
        assertEquals(RemoteMessages.print(a), RemoteMessages.print(a.copy()))
        assertTrue(RemoteMessages.print(a) != RemoteMessages.print(b))
        assertTrue(RemoteMessages.print(a) != RemoteMessages.print(a.copy(words = "the opener, reworded")))
        assertTrue(RemoteMessages.print(a) != RemoteMessages.print(a.copy(outside = true)))
        val signed = RemoteMessages.approves(RemoteMessage.Review("s1", "3", keep = true, print = RemoteMessages.print(a)))!!
        assertEquals("review" to "s1/3/keep/${RemoteMessages.print(a)}", signed)
    }

    /**
     * The review of slice 11: a planted feed shows a harmless question under the id of a real one that writes. The yes the
     * person signs is over the planted question's print, so the desk, working the print out from the real question, refuses it.
     */
    @Test
    fun aYesSignedOverAPlantedQuestionIsRefusedForTheRealOne() {
        val real = RemoteFeed.Question("s1", "q1", "scout (t1)", "Allow Ai to write to every deck?", "write_deck · all")
        val planted = real.copy(title = "Allow Ai to read the guide?", detail = "read_guide")
        val yesToPlanted = RemoteMessage.Answer("s1", "q1", RemoteMessages.YES, print = RemoteMessages.print(planted))
        assertNotNull(RemoteMessages.notAsShown(yesToPlanted, real))
        val yesToReal = RemoteMessage.Answer("s1", "q1", RemoteMessages.YES, print = RemoteMessages.print(real))
        assertNull(RemoteMessages.notAsShown(yesToReal, real))
        assertNull(RemoteMessages.notAsShown(RemoteMessage.Answer("s1", "q1", RemoteMessages.NO), real), "a no grants nothing")
        assertEquals("answer" to "s1/q1/${RemoteMessages.print(real)}", RemoteMessages.approves(yesToReal))
        assertNotNull(RemoteMessages.ambiguity(RemoteMessage.Answer("s1", "q1", RemoteMessages.YES, print = "a/b")))
        // The print the desk sends is the one it checks against.
        assertEquals(RemoteMessages.print(real), RemoteMessages.print(real.copy(print = RemoteMessages.print(real)).copy(print = "")))
    }

    /**
     * The red team on 680dbe9c: what a print covers reaches the phone whole, and the phone signs what it worked out from it; a
     * Start signs its deck and the desk refuses another open; a schedule's confirm shows its whole card.
     */
    @Test
    fun whatIsSignedIsWhatWasShown() {
        val long = "x".repeat(900)
        val q = RemoteFeed.Question("s1", "q1", "scout", "Allow Ai to write? $long", "detail $long")
        val r = RemoteFeed.Change("s1", "3", "scout (t1)", "write_guide · guide:x", "words $long", "+2 −0 entries")
        val back = RemoteFeed.decode(RemoteFeed.encode(RemoteFeed(questions = listOf(q), reviews = listOf(r))))!!
        assertEquals(q, back.questions.single(), "a question's words are never clipped")
        assertEquals(r, back.reviews.single(), "nor a change's")
        assertEquals(RemoteMessages.print(q), RemoteMessages.print(back.questions.single()), "so the phone works out the same print")
        // A Start's deck: signed by its hash, named in the prompt, refused at the desk when another deck is open.
        val start = RemoteMessage.Start("study", "read the field", 30, deck = "deck-1", deckName = "Labrynth")
        val other = start.copy(deck = "deck-2")
        assertTrue(RemoteMessages.approves(start) != RemoteMessages.approves(other))
        assertTrue("on Labrynth" in RemoteMessages.words(start)!!)
        assertNull(RemoteMessages.deckRefusal(start, "deck-1"))
        assertNotNull(RemoteMessages.deckRefusal(start, "deck-2"))
        assertNotNull(RemoteMessages.deckRefusal(start, ""), "no deck open on the desk is another deck")
        // A schedule's confirm shows the card it is given.
        val words = RemoteMessages.words(RemoteMessage.Schedule("a1", "confirm", "p"), asked = "What: read everything\nHow often: every hour")!!
        assertTrue("What: read everything" in words && "every hour" in words, words)
    }

    /** The red team on 680dbe9c: a phone's folder is read a few letters at a time, the next ones first, never the whole folder. */
    @Test
    fun aFolderIsReadTheNextFewFirst() {
        val names = (1L..100L).map { "$it.json" } + listOf("999999999.json", "notes.txt", "x.json")
        val read = RemoteMail.toRead(names, after = 40)
        assertEquals(RemoteMail.MOST, read.size)
        assertEquals("41.json", read.first())
        assertTrue("999999999.json" !in read, "a made-up high number never crowds out the next letters")
        assertTrue(RemoteMail.toRead(listOf("notes.txt", "x.json"), 0).isEmpty())
        // The re-check of f3caf14a: only "<n>.json" as a phone writes it — aliases of a number fill nothing.
        val aliases = (1..40).map { "0$it.json" } + (1..40).map { "+$it.json" } + listOf("41.json", "0.json", "-3.json")
        assertEquals(listOf("41.json"), RemoteMail.toRead(aliases, after = 40))
    }

    /**
     * The re-check of f3caf14a: a printed item past [RemoteFeed.ITEM_MOST] goes as a name and a note with nothing to sign, and
     * a whole feed past [RemoteFeed.BYTES_MOST] is sent with fewer of each, never past it.
     */
    @Test
    fun aFeedIsBoundedAndNeverClipsWhatIsSigned() {
        val huge = RemoteFeed.Question("s1", "q1", "scout", "Allow Ai to write?", "d".repeat(RemoteFeed.ITEM_MOST + 1))
        val sent = RemoteFeed.decode(RemoteFeed.encode(RemoteFeed(questions = listOf(huge))))!!.questions.single()
        assertTrue(sent.tooLong)
        assertEquals("", sent.print)
        assertEquals("", sent.detail, "never a clipped detail a yes could be signed over")
        val many = RemoteFeed(
            questions = List(RemoteFeed.MOST) { RemoteFeed.Question("s1", "q$it", "scout", "t", "d".repeat(RemoteFeed.ITEM_MOST - 10)) },
            reviews = List(RemoteFeed.MOST) { RemoteFeed.Change("s1", "$it", "w", "o", "x".repeat(RemoteFeed.ITEM_MOST - 10), "s") },
            crews = List(RemoteFeed.MOST) { RemoteFeed.Crew("c$it", "t", List(RemoteFeed.MOST) { k -> RemoteFeed.Task("$k", "scout", "running", "p".repeat(200), "r".repeat(600)) }) },
        )
        val text = RemoteFeed.encode(many)
        assertTrue(text.length <= RemoteFeed.BYTES_MOST, "${text.length}")
        assertTrue(RemoteFeed.decode(text)!!.questions.all { !it.tooLong }, "fewer items, each whole")
    }
}
