package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.RemoteApproval
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMail
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.remote.RemotePairing
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonArrayBuilder
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import java.io.File
import java.net.InetAddress
import java.security.KeyStore
import java.security.SecureRandom
import java.security.Signature
import java.time.Instant
import java.util.Base64
import java.util.Collections
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * What this app writes for the remote, for the Rust rewrite to read as it is (`docs/harness/briefs/r67f.md`): certificates
 * with their keys, a sealed feed and a signature, every one made up here. And the two talking, each as the desk and as the
 * phone, over this computer's loopback. It does nothing unless it is told where:
 *
 *   NEUE_REMOTE_WRITE=<file> ./gradlew -Pmastertool.android=true :neue:jvmTest --tests '*RemoteExchangeTest'
 *
 *   NEUE_REMOTE_TALK=<an empty folder> the same, while `cargo test -p neue-net --test remote_kotlin -- --ignored` runs with it.
 */
class RemoteExchangeTest {
    /** The first bytes asked of it, a certificate's number, are these; the rest are the system's. */
    private class Same(private val bytes: ByteArray) : SecureRandom() {
        private var asked = false

        override fun nextBytes(into: ByteArray) {
            if (asked) return super.nextBytes(into)
            asked = true
            for (i in into.indices) into[i] = bytes[i % bytes.size]
        }
    }

    private fun b64(b: ByteArray): String = Base64.getEncoder().encodeToString(b)

    private fun JsonArrayBuilder.certificate(name: String, now: String, serial: ByteArray) {
        val keys = DeskCertificate.make("made up").keys
        val c = DeskCertificate.certify(keys, name, Instant.parse(now), Same(serial))
        addJsonObject {
            put("name", name)
            put("now", Instant.parse(now).toEpochMilli())
            put("serial", b64(serial))
            put("key", b64(keys.private.encoded))
            put("public", b64(keys.public.encoded))
            put("certificate", b64(c.encoded))
            put("fingerprint", DeskCertificate.fingerprint(c))
        }
    }

    @Test
    fun whatThisAppWritesIsWrittenForRust() {
        val to = System.getenv("NEUE_REMOTE_WRITE") ?: return
        val desk = DeskCertificate.make("A made-up desk")
        val feed = RemoteFeed.encode(RemoteFeed(profiles = listOf(RemoteFeed.Profile("study", 45))))
        val approval = DeskCertificate.make("A made-up phone")
        val signed = RemoteApproval.signed("start", "study/30/a/b", "made-up-nonce", 1_700_000_000_000)
        val text = buildJsonObject {
            putJsonArray("certificates") {
                val plain = ByteArray(16) { (it + 1).toByte() }
                certificate("Neue Master Tool", "2026-12-24T00:00:00Z", plain)
                certificate("", "2027-03-01T12:34:56.789Z", ByteArray(16))
                certificate("  ", "2028-03-01T00:00:00Z", ByteArray(16) { if (it < 3) 0 else 0x91.toByte() })
                certificate("é".repeat(70), "2000-01-01T00:00:00Z", ByteArray(16) { if (it < 2) 0 else 0x12 })
                certificate("x".repeat(63) + "\uD83D\uDE00", "2049-12-31T23:59:59Z", ByteArray(16) { 0xff.toByte() })
                certificate("界".repeat(64), "2024-02-29T23:00:01Z", ByteArray(16) { if (it == 0) 0x80.toByte() else 0x7f })
            }
            putJsonObject("seal") {
                put("path", RemoteMail.FEED)
                put("payload", feed)
                put("text", MailSeal.seal(desk, RemoteMail.FEED, feed))
                put("fingerprint", desk.fingerprint)
            }
            putJsonObject("approval") {
                put("public", b64(approval.keys.public.encoded))
                put("kind", "start")
                put("id", "study/30/a/b")
                put("nonce", "made-up-nonce")
                put("time", 1_700_000_000_000)
                put("signature", b64(Signature.getInstance("SHA256withECDSA").apply { initSign(approval.keys.private); update(signed) }.sign()))
            }
        }
        File(to).writeText(text.toString() + "\n")
    }

    /** The other's file, once it is there: each is written whole under another name first. */
    private fun waited(f: File): String {
        val until = System.currentTimeMillis() + 120_000
        while (!f.isFile) {
            check(System.currentTimeMillis() < until) { "${f.name} never came" }
            Thread.sleep(20)
        }
        return f.readText()
    }

    private fun give(f: File, text: String) {
        val half = File(f.parentFile, f.name + ".part")
        half.writeText(text)
        check(half.renameTo(f))
    }

    @Test
    fun thisAppAndTheRustOneTalkBothWays() {
        val folder = File(System.getenv("NEUE_REMOTE_TALK") ?: return)
        val messages = waited(File(folder, "messages.txt")).lines().filter { it.isNotBlank() }.map { RemoteMessages.decode(it)!! }

        // This app's phone, and the Rust desk: its certificate is one this app wrote.
        val phone = DeskCertificate.make("A Kotlin phone")
        val approval = DeskCertificate.make("Its approval key").keys
        val code = RemotePairing.read(waited(File(folder, "rust.code")))!!
        val ks = KeyStore.getInstance("PKCS12").apply { load(null, null); setKeyEntry("me", phone.keys.private, CharArray(0), arrayOf(phone.certificate)) }
        val kmf = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(ks, CharArray(0)) }
        val tls = SSLContext.getInstance("TLS").apply { init(kmf.keyManagers, arrayOf(Pinning({ setOf(code.deskFingerprint) })), null) }
        assertEquals(null, PhoneLink.pair(code, tls, "A Kotlin phone", phone.fingerprint, b64(approval.public.encoded)))
        val sign: suspend (ByteArray) -> ByteArray = { data -> Signature.getInstance("SHA256withECDSA").apply { initSign(approval.private); update(data) }.sign() }
        val feeds = Collections.synchronizedList(mutableListOf<RemoteFeed>())
        PhoneLink.open(code, tls) { feeds += it }.use { link ->
            runBlocking {
                messages.forEach { assertEquals("done", link.send(it, System.currentTimeMillis(), sign).ok, "$it") }
                val forged = link.send(messages.first { m -> RemoteMessages.approves(m) != null }, System.currentTimeMillis()) { ByteArray(70) }
                assertTrue(forged.refused != null)
            }
        }
        assertEquals(listOf("study"), feeds.last().profiles.map { it.name })
        val sealed = waited(File(folder, "rust.seal"))
        assertEquals("sealed by Rust", MailSeal.open(sealed, RemoteMail.FEED, code.deskFingerprint))

        // This app's desk, whose key and certificate Rust made and kept, and the Rust phone.
        val kept = waited(File(folder, "rust.identity")).lines()
        val desk = RemoteServer.identity({ if (it == RemoteServer.KEY) kept[0] else kept[1] }, { _, _ -> error("it was read, not made again") }, "x")
        var devices = listOf<RemoteDevice>()
        val applied = Collections.synchronizedList(mutableListOf<RemoteMessage>())
        val server = RemoteServer(
            desk, { devices }, { devices = it }, { setOf("study") }, apply = { _, m -> applied += m; "done" }, log = {},
            feed = { RemoteFeed.encode(RemoteFeed(profiles = listOf(RemoteFeed.Profile("study", 45)))) },
        )
        server.use {
            it.start(InetAddress.getLoopbackAddress())
            give(File(folder, "kotlin.code"), it.openWindow(InetAddress.getLoopbackAddress()))
            assertEquals("ok", waited(File(folder, "rust-phone.done")).trim())
        }
        assertEquals(listOf("A Rust phone"), devices.map { it.name })
        // As they were sent, but for the approval each carries.
        val bare = applied.map { m -> RemoteMessages.encode(m).replace(Regex(",\"approval\":\\{[^\\}]*\\}"), "") }
        assertEquals(messages.map(RemoteMessages::encode), bare)
        give(File(folder, "kotlin.done"), "ok")
    }
}
