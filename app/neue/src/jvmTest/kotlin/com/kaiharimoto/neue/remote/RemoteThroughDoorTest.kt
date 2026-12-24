package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.Approval
import com.kaiharimoto.mastertool.core.ai.remote.DoorThrottle
import com.kaiharimoto.mastertool.core.ai.remote.RemoteApproval
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.remote.RemotePairing
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAuth
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.neue.lounge.LoungeHost
import com.kaiharimoto.neue.lounge.LoungeServer
import kotlinx.coroutines.runBlocking
import java.net.InetAddress
import java.net.ServerSocket
import java.net.URI
import java.net.http.HttpClient
import java.net.http.WebSocket
import java.nio.file.Files
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.util.Base64
import java.util.Collections
import java.util.concurrent.CompletionStage
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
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
 * The remote through kai's door (2026-12, `O.md` §10.2 point 5), end to end over real sockets: the Lounge's door relaying a
 * phone's bytes to the desk's door end, and the same mutual TLS pinned both ways inside — with §10.2's "tests before it
 * ships" run through it: certificates other than the pinned ones refused both ways, a revoked phone cut off live, pairing
 * never through the door, every yes signed over a nonce the desk issued, a replay, a stale time and a profile the desk does
 * not hold refused. Never the Lounge's passcode; never a page; throttled.
 */
class RemoteThroughDoorTest {
    private val desk = DeskCertificate.make("Kai's desk")
    private var devices = listOf<RemoteDevice>()
    private val applied = Collections.synchronizedList(mutableListOf<RemoteMessage>())
    private val logged = Collections.synchronizedList(mutableListOf<String>())
    private val server = RemoteServer(
        desk, { devices }, { devices = it }, { setOf("look-only", "study") },
        apply = { _, m -> applied += m; "done" },
        log = { logged += it },
        feed = { RemoteFeed.encode(RemoteFeed(profiles = listOf(RemoteFeed.Profile("study", 45)))) },
    ).also { it.start(InetAddress.getLoopbackAddress()) }

    private val end = server.startDoorEnd()

    /** Where the door hands a phone on, as `RemoteDoor.doorEnd` says: null while the person does not let phones through. */
    @Volatile private var target: Int? = end

    private val dir = Files.createTempDirectory("door").toFile()
    private val port = ServerSocket(0).use { it.localPort }
    private val lounge = LoungeServer(
        LoungeHost(dir, catalog = { DuelCatalog.NONE }, keep = { _, _ -> }, record = { }),
        // A passcode is set, and the remote never sends it.
        passcodeHash = { Result.success(LoungeAuth.hash("labrynth-night", ByteArray(16) { it.toByte() }, iterations = 1_000)) },
        pool = { emptyList() },
        original = { null },
        artCache = dir.resolve("art"),
        page = { null },
        door = "door-test",
        remote = { target },
    ).also { it.start(port, lan = false) }
    private val url = "ws://127.0.0.1:$port${DoorThrottle.PATH}"

    @AfterTest
    fun stop() {
        lounge.stop()
        server.close()
    }

    /** A phone: its TLS identity pinned to [pinned] (the desk's, unless a test says otherwise) and its approval key. */
    private class Phone(pinned: String, val tls: DeskCertificate.Made = DeskCertificate.make("Kai's phone")) {
        val approval: KeyPair = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
        val ctx: SSLContext = run {
            val ks = KeyStore.getInstance("PKCS12").apply { load(null, null); setKeyEntry("me", tls.keys.private, CharArray(0), arrayOf(tls.certificate)) }
            val kmf = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(ks, CharArray(0)) }
            SSLContext.getInstance("TLSv1.3").apply { init(kmf.keyManagers, arrayOf(Pinning({ setOf(pinned) })), null) }
        }
        val sign: suspend (ByteArray) -> ByteArray = { data -> Signature.getInstance("SHA256withECDSA").apply { initSign(approval.private); update(data) }.sign() }

        fun approve(kind: String, id: String, nonce: String, time: Long): Approval {
            val sig = Signature.getInstance("SHA256withECDSA").apply { initSign(approval.private); update(RemoteApproval.signed(kind, id, nonce, time)) }.sign()
            return Approval(nonce, time, Base64.getEncoder().encodeToString(sig))
        }
    }

    /** Pairs [p] on the home network, as the person does with the code on the desk's screen. */
    private fun pairAtHome(p: Phone): RemotePairing.Code {
        val code = RemotePairing.read(server.openWindow(InetAddress.getLoopbackAddress()))!!
        assertNull(PhoneLink.pair(code, p.ctx, "Kai's phone", p.tls.fingerprint, Base64.getEncoder().encodeToString(p.approval.public.encoded)))
        return code
    }

    @Test
    fun aPairedPhoneTalksSignedThroughTheDoorWithoutThePasscode() {
        val p = Phone(desk.fingerprint)
        pairAtHome(p)
        val feeds = Collections.synchronizedList(mutableListOf<RemoteFeed>())
        PhoneLink.openThroughDoor(url, p.ctx) { feeds += it }.use { link -> runBlocking {
            assertEquals("done", link.send(RemoteMessage.Stop("s1"), System.currentTimeMillis(), p.sign).ok)
            assertEquals("done", link.send(RemoteMessage.Start("study", "read the field", 45), System.currentTimeMillis(), p.sign).ok)
            // A signature not of the approval key, a time outside the desk's two minutes, a profile the desk does not hold.
            assertNotNull(link.send(RemoteMessage.Start("study", "again", 45), System.currentTimeMillis()) { ByteArray(70) }.refused)
            assertNotNull(link.send(RemoteMessage.Start("study", "late", 45), System.currentTimeMillis() - 10 * 60_000L, p.sign).refused)
            assertNotNull(link.send(RemoteMessage.Start("everything", "anything", 45), System.currentTimeMillis(), p.sign).refused)
        } }
        assertEquals(listOf("stop", "start"), applied.map { if (it is RemoteMessage.Stop) "stop" else "start" })
        assertTrue(feeds.isNotEmpty(), "the desk's feed came through the door")
    }

    /** A yes is good once: the same signed Start sent again through the door, over the nonce it spent, is refused. */
    @Test
    fun aReplayedYesIsRefusedThroughTheDoor() {
        val p = Phone(desk.fingerprint)
        pairAtHome(p)
        PhoneLink.openThroughDoor(url, p.ctx).use { link -> runBlocking {
            assertEquals("done", link.send(RemoteMessage.Stop("s1"), System.currentTimeMillis(), p.sign).ok)
        } }
        // A raw line through the door, to send the same signature twice.
        val relay = DoorRelay(url)
        relay.use {
            val s = p.ctx.socketFactory.createSocket(InetAddress.getLoopbackAddress(), relay.port) as SSLSocket
            s.soTimeout = 5_000
            s.startHandshake()
            val r = s.inputStream.bufferedReader()
            val w = s.outputStream.bufferedWriter()
            fun read(): String { while (true) { val l = r.readLine()!!; if (!l.contains("\"feed\"")) return l } }
            val nonce = Regex("\"nonce\":\"([^\"]+)\"").find(read())!!.groupValues[1]
            val signed = RemoteMessage.Start("study", "read the field", 30, p.approve("start", "study/30/" + Sha256.hex("read the field") + "/" + Sha256.hex(""), nonce, System.currentTimeMillis()))
            w.write(RemoteMessages.encode(signed) + "\n"); w.flush()
            assertTrue("\"ok\"" in read())
            read()
            w.write(RemoteMessages.encode(signed) + "\n"); w.flush()
            assertTrue("\"refused\"" in read(), "a replay")
            s.close()
        }
        assertEquals(2, applied.size)
    }

    /** Pairing is on the home network alone: through the door, even the right secret in an open window pairs nothing. */
    @Test
    fun noPhonePairsThroughTheDoor() {
        val code = RemotePairing.read(server.openWindow(InetAddress.getLoopbackAddress()))!!
        val p = Phone(desk.fingerprint)
        val paired = runCatching {
            PhoneLink.openThroughDoor(url, p.ctx).use { link ->
                // Inside, were the handshake to pass, the right proof.
                runBlocking { link.send(RemoteMessage.Stop("s1"), System.currentTimeMillis(), p.sign) }
            }
        }
        assertTrue(paired.isFailure || paired.getOrNull()?.ok == null, "$paired")
        assertTrue(devices.isEmpty(), "nothing pinned")
        assertTrue(applied.isEmpty())
        // And the window is still the person's to use at home.
        assertTrue(server.windowLeft() > 0)
        assertNull(PhoneLink.pair(code, p.ctx, "Kai's phone", p.tls.fingerprint, Base64.getEncoder().encodeToString(p.approval.public.encoded)))
    }

    /** A certificate other than the pinned one, both ways: a stranger's phone, and a phone pinned to another desk. */
    @Test
    fun anotherCertificateIsRefusedBothWaysThroughTheDoor() {
        val p = Phone(desk.fingerprint)
        pairAtHome(p)
        val stranger = Phone(desk.fingerprint)
        assertTrue(runCatching { PhoneLink.openThroughDoor(url, stranger.ctx).use { runBlocking { it.send(RemoteMessage.Stop("s"), System.currentTimeMillis(), stranger.sign) } } }.let { it.isFailure || it.getOrNull()?.ok == null })
        val elsewhere = Phone(DeskCertificate.make("someone else's desk").fingerprint, p.tls)
        assertTrue(runCatching { PhoneLink.openThroughDoor(url, elsewhere.ctx).close() }.isFailure, "the phone pins its own desk")
        assertTrue(applied.isEmpty())
    }

    @Test
    fun aRevokedPhoneIsCutOffLiveThroughTheDoor() {
        val p = Phone(desk.fingerprint)
        pairAtHome(p)
        val link = PhoneLink.openThroughDoor(url, p.ctx)
        runBlocking { assertEquals("done", link.send(RemoteMessage.Stop("s1"), System.currentTimeMillis(), p.sign).ok) }
        server.revoke(p.tls.fingerprint)
        assertTrue(runCatching { runBlocking { link.send(RemoteMessage.Stop("s2"), System.currentTimeMillis(), p.sign) } }.isFailure, "its line closed")
        link.close()
        assertTrue(runCatching { PhoneLink.openThroughDoor(url, p.ctx).use { runBlocking { it.send(RemoteMessage.Stop("s3"), System.currentTimeMillis(), p.sign) } } }.let { it.isFailure || it.getOrNull()?.ok == null })
        assertEquals(1, applied.size)
    }

    /** A socket at the remote's path, as a browser or a script would open it: what closes it, and why. */
    private fun knock(origin: String? = null, from: String? = null): Pair<WebSocket?, LinkedBlockingQueue<Int>> {
        val closed = LinkedBlockingQueue<Int>()
        val ws = runCatching {
            HttpClient.newHttpClient().newWebSocketBuilder().apply {
                origin?.let { header("Origin", it) }
                from?.let { header("CF-Connecting-IP", it) }
            }.buildAsync(URI(url), object : WebSocket.Listener {
                override fun onClose(webSocket: WebSocket, statusCode: Int, reason: String): CompletionStage<*>? {
                    closed.add(statusCode)
                    return null
                }
                override fun onError(webSocket: WebSocket, error: Throwable) { closed.add(-1) }
            }).get(5, TimeUnit.SECONDS)
        }.getOrNull()
        if (ws == null) closed.add(-1)
        return ws to closed
    }

    @Test
    fun aPageIsNeverLetThroughAndAClosedDoorLetsNoneThrough() {
        assertEquals(1008, knock(origin = "https://labrynth.info").second.poll(5, TimeUnit.SECONDS), "a page's socket")
        target = null
        assertEquals(1008, knock().second.poll(5, TimeUnit.SECONDS), "the person has not let phones through")
    }

    @Test
    fun theDoorThrottlesTheRemote() {
        // An end that takes the connections and holds them, so only the door's own count closes one.
        val hold = ServerSocket(0, 16, InetAddress.getLoopbackAddress())
        target = hold.localPort
        val held = (0 until DoorThrottle().open).map { knock(from = "203.0.113.${it + 1}") }
        Thread.sleep(300)
        assertTrue(held.all { it.second.isEmpty() }, "four let through")
        assertEquals(1013, knock(from = "198.51.100.9").second.poll(5, TimeUnit.SECONDS), "the fifth at once waits")
        held.forEach { runCatching { it.first?.abort() } }
        hold.close()
    }

    /**
     * The re-check of f3caf14a: the gate lets more through than the desk's door end has places, so connections that never
     * finish a handshake meet the desk's giving way, never a gate already shut: a paired phone still gets in past them.
     */
    @Test
    fun stalledRelaysCannotHoldTheDoorShut() {
        val p = Phone(desk.fingerprint)
        pairAtHome(p)
        val stalled = (0 until RemoteServer.DOOR_MOST_OPEN).map { knock(from = "198.51.100.${it + 1}") }
        Thread.sleep(500)
        PhoneLink.openThroughDoor(url, p.ctx).use { link -> runBlocking {
            assertEquals("done", link.send(RemoteMessage.Stop("s1"), System.currentTimeMillis(), p.sign).ok)
        } }
        stalled.forEach { runCatching { it.first?.abort() } }
    }
}
