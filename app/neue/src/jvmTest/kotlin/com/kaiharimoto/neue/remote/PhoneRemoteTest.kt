package com.kaiharimoto.neue.remote

import kotlinx.coroutines.withTimeout
import com.kaiharimoto.mastertool.core.ai.remote.RemoteNotices
import com.kaiharimoto.mastertool.core.ai.remote.ApprovalKeyPlan
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevices
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.remote.RemotePairing
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import kotlinx.coroutines.runBlocking
import java.net.InetAddress
import java.net.ServerSocket
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.util.Base64
import java.util.Collections
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * O.3e, the phone's side: [PhoneRemote] against the real door on loopback, with software keys standing in for the
 * Keystore — pairing keeps the desk and never the secret, a grant is signed only after the owner's prompt showed its own
 * words, a no at the prompt sends nothing, and a Stop asks no prompt at all.
 */
class PhoneRemoteTest {
    private val desk = DeskCertificate.make("Kai's desk")

    /** What the desk shows now; a test changes it and the server sends it within a few seconds. */
    @Volatile private var feedNow = RemoteFeed(profiles = listOf(RemoteFeed.Profile("study", 45)))
    private var devices = listOf<RemoteDevice>()

    /** What happens at the desk as it does what a phone sent. */
    @Volatile private var doing: () -> Unit = {}
    private val told = Collections.synchronizedList(mutableListOf<String>())
    private val applied = Collections.synchronizedList(mutableListOf<RemoteMessage>())
    private val server = RemoteServer(
        desk, { devices }, { devices = it }, { setOf("study") },
        apply = { _, m -> applied += m; doing(); "done" },
        log = {},
        feed = { RemoteFeed.encode(feedNow) },
        paired = { told += it.name },
    ).also { it.start(InetAddress.getLoopbackAddress()) }

    @AfterTest
    fun stop() = server.close()

    /** Software keys, and a prompt that records what it showed and answers [yes]. */
    private class Keys : RemoteKeys {
        var yes = true
        val shown = mutableListOf<String>()
        var tlsId: DeskCertificate.Made? = null
        var approval: KeyPair? = null

        /** What happens while a line opens. */
        var opening: () -> Unit = {}
        override fun plan() = ApprovalKeyPlan.PER_USE_ANY
        override fun make(): String? {
            tlsId = DeskCertificate.make("Kai's phone")
            approval = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
            return null
        }
        override fun approvalPublic() = approval?.public?.encoded?.let { Base64.getEncoder().encodeToString(it) }
        override fun certFingerprint() = tlsId?.fingerprint
        override fun tls(deskFingerprint: String): SSLContext {
            opening()
            val id = tlsId!!
            val ks = KeyStore.getInstance("PKCS12").apply { load(null, null); setKeyEntry("me", id.keys.private, CharArray(0), arrayOf(id.certificate)) }
            val kmf = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(ks, CharArray(0)) }
            return SSLContext.getInstance("TLSv1.3").apply { init(kmf.keyManagers, arrayOf(Pinning({ setOf(deskFingerprint) })), null) }
        }
        override suspend fun sign(words: String, data: ByteArray): Result<ByteArray> {
            shown += words
            if (!yes) return Result.failure(IllegalStateException("Not approved."))
            return Result.success(Signature.getInstance("SHA256withECDSA").apply { initSign(approval!!.private); update(data) }.sign())
        }
        override fun forget() { tlsId = null; approval = null }
    }

    private val files = mutableMapOf<String, String>()
    private val keys = Keys()
    private val noticed = Collections.synchronizedList(mutableListOf<RemoteNotices.Notice>())
    private val phone = PhoneRemote(keys, { files[it] }, { p, t -> if (t == null) files.remove(p) else files[p] = t }, notify = { noticed += it })

    private fun code() = server.openWindow(InetAddress.getLoopbackAddress())

    @Test
    fun aPhonePairsKeepsTheDeskAndApprovesWhatItWasShown(): Unit = runBlocking {
        val qr = code()
        assertNull(phone.pair(qr, "Kai's phone", 1L))
        val kept = files[PhoneRemote.PATH]!!
        assertTrue(RemotePairing.read(qr)!!.deskFingerprint in kept, kept)
        assertTrue(qr.split(':')[3] !in kept, "the pairing secret is never kept")
        assertEquals(desk.fingerprint, phone.desk?.fingerprint)

        assertNull(phone.connect())
        // Stop grants nothing: no prompt, sent as it is.
        assertTrue(phone.send(RemoteMessage.Stop("s1"), System.currentTimeMillis()))
        assertEquals(emptyList(), keys.shown)
        // A Start asks the owner with its own words, then is signed and applied.
        assertTrue(phone.send(RemoteMessage.Start("study", "read the field", 45), System.currentTimeMillis()), phone.note)
        assertEquals(listOf(RemoteMessages.words(RemoteMessage.Start("study", "read the field", 45))), keys.shown)
        // A yes to a question shows the question.
        assertTrue(phone.send(RemoteMessage.Answer("s1", "q1", RemoteMessages.YES, print = "pq1"), System.currentTimeMillis(), asked = "Allow Ai to write to Labrynth"))
        assertEquals("Allow Ai to write to Labrynth?", keys.shown.last())
        assertEquals(3, applied.size)
        // The feed came over the line.
        repeat(50) { if (phone.feed == null) delay(100) }
        assertEquals(listOf("study"), phone.feed?.profiles?.map { it.name })
        phone.disconnect()
    }

    /** Lines are opened one at a time, and how one ended that another has taken the place of is nobody's news (B472). */
    @Test
    fun aLineAnotherTookThePlaceOfSaysNothingWentWrong(): Unit = runBlocking {
        assertNull(phone.pair(code(), "Kai's phone", 1L))
        val opened = AtomicInteger()
        val inside = AtomicInteger()
        val most = AtomicInteger()
        val go = CountDownLatch(1)
        keys.opening = {
            most.accumulateAndGet(inside.incrementAndGet(), ::maxOf)
            val first = opened.incrementAndGet() == 1
            if (first) go.await(20, TimeUnit.SECONDS)
            inside.decrementAndGet()
            if (first) error("The network went.")
        }
        val a = async(Dispatchers.IO) { phone.connect() }
        withTimeout(20_000) { while (inside.get() == 0) delay(5) }
        val b = async(Dispatchers.IO) { phone.connect() }
        delay(300)
        go.countDown()
        assertEquals(listOf<String?>(null, null), listOf(a.await(), b.await()))
        assertEquals(1, most.get())
        assertTrue(phone.connected && phone.note == null, phone.note)
        keys.opening = {}
        phone.disconnect()
    }

    @Test
    fun aNoAtThePromptSendsNothing(): Unit = runBlocking {
        assertNull(phone.pair(code(), "Kai's phone", 1L))
        assertNull(phone.connect())
        keys.yes = false
        assertEquals(false, phone.send(RemoteMessage.Start("study", "read the field", 45), System.currentTimeMillis()))
        assertEquals("Not approved.", phone.note)
        assertEquals(emptyList(), applied)
        // The line is still good for the next.
        keys.yes = true
        assertTrue(phone.send(RemoteMessage.Schedule("w1", "pause", "p"), System.currentTimeMillis()), phone.note)
        phone.disconnect()
    }

    @Test
    fun aWrongCodeOrAnUnpairedPhoneKeepsNothing(): Unit = runBlocking {
        assertNotNull(phone.pair("NMT1:not ours", "Kai's phone", 1L))
        // A code whose secret is not the window's: refused by the desk, and the new keys forgotten.
        val forged = code().split(':').toMutableList().also { it[3] = "00".repeat(16) }.joinToString(":")
        assertNotNull(phone.pair(forged, "Kai's phone", 1L))
        assertNull(keys.tlsId)
        assertNull(files[PhoneRemote.PATH])
        assertNull(phone.pair(code(), "Kai's phone", 1L))
        phone.unpair()
        assertNull(files[PhoneRemote.PATH])
        assertNull(phone.desk)
        assertNotNull(phone.connect())
    }

    /** Another phone was first with the code: the desk is told whose, and the person's own phone where to look. */
    @Test
    fun aCodeAnotherPhoneUsedIsSaidToBeUsed(): Unit = runBlocking {
        val qr = code()
        val other = PhoneRemote(Keys(), { null }, { _, _ -> })
        assertNull(other.pair(qr, "Somebody's\nphone", 1L))
        assertEquals(listOf("Somebody's\nphone"), told)
        assertEquals("A phone was paired just now: “Somebodys phone”. If it is not yours, unpair it.", RemoteDevices.paired(told.single()))
        assertEquals(listOf("My lantern (old), 2", "A phone"), listOf("My\nlantern\u202E (old), 2", "\u200B").map(RemoteDevices::shown))
        assertEquals(RemotePairing.NOT_TAKEN, phone.pair(qr, "Kai's phone", 1L))
        assertNull(phone.desk)
        assertNull(files[PhoneRemote.PATH])
        assertNull(phone.pair(code(), "Kai's phone", 1L))
        assertEquals(2, told.size)
        // Nobody there at all is another thing.
        val gone = code()
        server.close()
        assertTrue(phone.pair(gone, "Kai's phone", 1L)!!.startsWith("The desk did not answer ("))
    }

    /** The desk hangs up on a phone it does not know as early as it can, and that is no desk that is not there. */
    @Test
    fun aDeskThatHangsUpInTheHandshakeDidNotTakeTheCode(): Unit = runBlocking {
        ServerSocket(0, 1, InetAddress.getLoopbackAddress()).use { door ->
            val hangsUp = async(Dispatchers.IO) { door.accept().close() }
            val read = RemotePairing.read(code())!!
            val there = RemotePairing.qr(read.address, door.localPort, read.secret, read.deskFingerprint)
            assertEquals(RemotePairing.NOT_TAKEN, phone.pair(there, "Kai's phone", 1L))
            assertNull(phone.desk)
            hangsUp.await()
        }
    }

    /** Sent and not answered: the desk may have done it, and the phone never says that it did not get there. */
    @Test
    fun aMessageSentAndNotAnsweredIsNotKnown(): Unit = runBlocking {
        assertNull(phone.pair(code(), "Kai's phone", 1L))
        assertNull(phone.connect())
        doing = { server.close() }
        assertEquals(false, phone.send(RemoteMessage.Start("study", "read the field", 45), System.currentTimeMillis()))
        assertEquals(RemoteMessages.NOT_KNOWN, phone.note)
        assertEquals(1, applied.size)
        assertEquals(false, phone.connected)
    }

    /** A desk that ends its line right after an answer: what it answered stands, though the next nonce never came (B1198). */
    @Test
    fun anAnswerStandsThoughTheLineEndsAfterIt(): Unit = runBlocking {
        keys.make()
        val ks = KeyStore.getInstance("PKCS12").apply { load(null, null); setKeyEntry("me", desk.keys.private, CharArray(0), arrayOf(desk.certificate)) }
        val kmf = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(ks, CharArray(0)) }
        val tls = SSLContext.getInstance("TLSv1.3").apply { init(kmf.keyManagers, arrayOf(Pinning({ setOf(keys.certFingerprint()!!) })), null) }
        tls.serverSocketFactory.createServerSocket(0, 1, InetAddress.getLoopbackAddress()).use { door ->
            val answers = async(Dispatchers.IO) {
                (door.accept() as SSLSocket).use { s ->
                    s.needClientAuth = true
                    val out = s.outputStream.bufferedWriter()
                    out.write("{\"nonce\":\"n1\"}\n"); out.flush()
                    s.inputStream.bufferedReader().readLine()
                    out.write("{\"ok\":\"Stopping.\"}\n"); out.flush()
                }
            }
            PhoneLink.open("127.0.0.1", door.localPort, keys.tls(desk.fingerprint)).use { link ->
                val said = link.send(RemoteMessage.Stop("s1"), System.currentTimeMillis()) { error("never asked") }
                assertEquals("Stopping.", said.ok)
                assertEquals(false, link.unanswered)
            }
            answers.await()
        }
    }

    /** The same of a desk that took it and only says nothing, which ends the wait by its time; and of a person who leaves meanwhile. */
    @Test
    fun aDeskThatOnlyStaysSilentIsNotKnownEither(): Unit = runBlocking {
        val files = mutableMapOf<String, String>()
        val phone = PhoneRemote(keys, { files[it] }, { p, t -> if (t == null) files.remove(p) else files[p] = t }, patience = 400)
        assertNull(phone.pair(code(), "Kai's phone", 1L))
        val go = CountDownLatch(1)
        doing = { go.await(20, TimeUnit.SECONDS) }
        assertNull(phone.connect())
        assertEquals(false, phone.send(RemoteMessage.Start("study", "read the field", 45), System.currentTimeMillis()))
        assertEquals(RemoteMessages.NOT_KNOWN, phone.note)
        assertEquals(1, applied.size)
        assertEquals(false, phone.connected)
        assertNull(this@PhoneRemoteTest.phone.pair(code(), "Kai's phone", 1L))
        assertNull(this@PhoneRemoteTest.phone.connect())
        val left = launch(Dispatchers.IO) { this@PhoneRemoteTest.phone.send(RemoteMessage.Start("study", "read it again", 45), System.currentTimeMillis()) }
        withTimeout(20_000) { while (applied.size < 2) delay(5) }
        left.cancelAndJoin()
        assertEquals(RemoteMessages.NOT_KNOWN, this@PhoneRemoteTest.phone.note)
        assertEquals(false, this@PhoneRemoteTest.phone.connected)
        go.countDown()
    }

    /**
     * Notifications while paired (2026-12, `O.md` §10.1): the remote closed while a run goes keeps the line, a new question
     * and the run's end are each told once, and once nothing goes the line closes. Open, nothing is notified.
     */
    @Test
    fun aClosedRemoteFollowsARunAndSaysItsQuestionAndItsEnd(): Unit = runBlocking {
        assertNull(phone.pair(code(), "Kai's phone", 1L))
        val crew = RemoteFeed.Crew("c1", "Study the deck", listOf(RemoteFeed.Task("t1", "scout", "working")))
        feedNow = RemoteFeed(crews = listOf(crew))
        phone.watching = true
        assertNull(phone.connect())
        suspend fun until(what: String, cond: () -> Boolean) = withTimeout(20_000) { while (!cond()) delay(100) }.also { assertTrue(cond(), what) }
        until("the first feed") { phone.feed?.crews?.isNotEmpty() == true }
        // Watched: a question is shown on the screen, never notified.
        feedNow = feedNow.copy(questions = listOf(RemoteFeed.Question("c1", "q1", "scout", "May I write the guide?", "")))
        until("the question on the screen") { phone.feed?.questions?.isNotEmpty() == true }
        assertTrue(noticed.isEmpty())
        // Closed while it goes: the line stays and each new word is a notification.
        phone.watching = false
        phone.closed()
        assertTrue(phone.connected, "a run going keeps the line")
        feedNow = feedNow.copy(questions = feedNow.questions + RemoteFeed.Question("c1", "q2", "scout", "Assume the side deck?", ""))
        until("the new question told") { noticed.any { it.key == "q:q2" } }
        assertTrue(noticed.none { it.key == "q:q1" }, "what was already there is not news")
        feedNow = RemoteFeed(crews = listOf(crew.copy(over = true, tasks = listOf(RemoteFeed.Task("t1", "scout", "done", report = "Three lines checked.")))))
        until("the run's end told") { noticed.any { it.key == "run:c1" } }
        until("the line closed once nothing goes") { !phone.connected }
        assertEquals(1, noticed.count { it.key == "run:c1" })
    }

    /** B538: a line that ends by itself is said, and the closed remote that followed it follows nothing. */
    @Test
    fun aLineThatEndsByItselfIsSaidAndNoLongerFollowed(): Unit = runBlocking {
        assertNull(phone.pair(code(), "A phone", 1L))
        feedNow = RemoteFeed(crews = listOf(RemoteFeed.Crew("c1", "Study the deck", listOf(RemoteFeed.Task("t1", "scout", "working")))))
        assertNull(phone.connect())
        suspend fun until(cond: () -> Boolean) = withTimeout(20_000) { while (!cond()) delay(50) }
        until { phone.feed?.crews?.isNotEmpty() == true }
        phone.closed()
        assertTrue(phone.connected, "a run going keeps the line")
        server.close()
        until { !phone.connected }
        until { phone.note != null }
        assertTrue("ended" in phone.note.orEmpty(), phone.note)
    }

    /** Let go of while it was opening, a line does not come back once it is open. */
    @Test
    fun aLineLetGoOfAsItOpensStaysGone(): Unit = runBlocking {
        assertNull(phone.pair(code(), "A phone", 1L))
        keys.opening = { phone.disconnect() }
        phone.connect()
        assertEquals(false, phone.connected)
        keys.opening = {}
        assertNull(phone.connect())
        assertTrue(phone.connected, "and the next one is")
        phone.disconnect()
    }

    /** One let go of by the phone ended by nobody else's doing: nothing is said of it. */
    @Test
    fun aLineLetGoOfIsNotSaidToHaveEnded(): Unit = runBlocking {
        assertNull(phone.pair(code(), "A phone", 1L))
        repeat(10) {
            assertNull(phone.connect())
            phone.disconnect()
        }
        delay(500)
        assertNull(phone.note)
        assertEquals(false, phone.connected)
    }

    /** A desk this phone paired with before the door (2026-12): it reads, reached on the home network only. */
    @Test
    fun aDeskPairedBeforeTheDoorReads() {
        val old = """{"address":"192.168.1.20","port":41000,"fingerprint":"ab","pairedAt":1760000000000}"""
        val read = Json { ignoreUnknownKeys = true }.decodeFromString(PhoneRemote.Desk.serializer(), old)
        assertEquals("", read.door)
        assertEquals(41000, read.port)
    }
}
