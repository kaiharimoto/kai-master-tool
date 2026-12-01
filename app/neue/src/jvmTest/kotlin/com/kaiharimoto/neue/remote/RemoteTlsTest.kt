package com.kaiharimoto.neue.remote

import java.net.InetAddress
import java.security.KeyStore
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLServerSocket
import javax.net.ssl.SSLSocket
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * O.3e (the review of 4275cced): what the desk builds is a certificate JSSE itself accepts — a real TLS handshake on
 * loopback, both sides with hand-built certificates and pinning trust managers — and pinning is the whole check: another
 * self-signed certificate on either side fails.
 */
class RemoteTlsTest {
    private val desk = DeskCertificate.make("Kai's desk")
    private val phone = DeskCertificate.make("Kai's phone")
    private val stranger = DeskCertificate.make("Kai's phone")

    private fun context(me: DeskCertificate.Made, trust: Pinning): SSLContext {
        val ks = KeyStore.getInstance("PKCS12").apply { load(null, null); setKeyEntry("me", me.keys.private, CharArray(0), arrayOf(me.certificate)) }
        val kmf = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(ks, CharArray(0)) }
        return SSLContext.getInstance("TLSv1.3").apply { init(kmf.keyManagers, arrayOf(trust), null) }
    }

    /** One exchange: the server's view of the client's certificate, or the failure; and whether the client got a reply. */
    private fun exchange(server: SSLContext, client: SSLContext): Pair<Result<String>, Result<String>> {
        val ss = server.serverSocketFactory.createServerSocket(0, 1, InetAddress.getLoopbackAddress()) as SSLServerSocket
        ss.needClientAuth = true
        val seen = CompletableFuture.supplyAsync {
            runCatching {
                ss.use { s ->
                    (s.accept() as SSLSocket).use { c ->
                        c.soTimeout = 5_000
                        c.startHandshake()
                        // The certificate the TLS session presented, computed here: never one the phone names (review, 1).
                        val fp = DeskCertificate.fingerprint(c.session.peerCertificates[0] as java.security.cert.X509Certificate)
                        c.outputStream.write("ok\n".toByteArray()); c.outputStream.flush()
                        fp
                    }
                }
            }
        }
        val got = runCatching {
            (client.socketFactory.createSocket(InetAddress.getLoopbackAddress(), ss.localPort) as SSLSocket).use { c ->
                c.soTimeout = 5_000
                c.startHandshake()
                c.inputStream.bufferedReader().readLine() ?: error("closed")
            }
        }
        return seen.get(10, TimeUnit.SECONDS) to got
    }

    @Test
    fun aPairedPhoneAndItsDeskShakeHandsAndTheDeskSeesThePhonesOwnCertificate() {
        val (seen, got) = exchange(context(desk, Pinning({ setOf(phone.fingerprint) })), context(phone, Pinning({ setOf(desk.fingerprint) })))
        assertEquals(phone.fingerprint, seen.getOrThrow())
        assertEquals("ok", got.getOrThrow())
    }

    @Test
    fun anotherCertificateOnEitherSideIsRefused() {
        // A phone the desk never paired.
        val (seen, _) = exchange(context(desk, Pinning({ setOf(phone.fingerprint) })), context(stranger, Pinning({ setOf(desk.fingerprint) })))
        assertTrue(seen.isFailure, "the desk refuses an unpinned phone")
        // A desk the phone never paired with, though it names itself the same.
        val (_, got) = exchange(context(stranger, Pinning({ setOf(phone.fingerprint) })), context(phone, Pinning({ setOf(desk.fingerprint) })))
        assertTrue(got.isFailure, "the phone refuses a desk it did not pin")
    }

    /** Rule 2: in the pairing window an unpinned phone gets through the handshake — and the desk reads its certificate itself. */
    @Test
    fun theWindowAdmitsAnUnpinnedPhoneToPairOnly() {
        var open = true
        val (seen, _) = exchange(context(desk, Pinning({ emptySet() }, admitUnpinned = { open })), context(stranger, Pinning({ setOf(desk.fingerprint) })))
        assertEquals(stranger.fingerprint, seen.getOrThrow())
        open = false
        val (closed, _) = exchange(context(desk, Pinning({ emptySet() }, admitUnpinned = { open })), context(stranger, Pinning({ setOf(desk.fingerprint) })))
        assertTrue(closed.isFailure, "the window shut: no one unpinned")
    }

    @Test
    fun theCertificateIsSelfSignedP256AndItsFingerprintIsItsDer() {
        val c = desk.certificate
        c.verify(desk.keys.public)
        c.checkValidity()
        assertEquals("EC", c.publicKey.algorithm)
        assertEquals("SHA256withECDSA", c.sigAlgName)
        assertEquals(64, desk.fingerprint.length)
        assertTrue(desk.fingerprint != stranger.fingerprint)
    }
}
