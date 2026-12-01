package com.kaiharimoto.neue.remote

import java.io.ByteArrayOutputStream
import java.math.BigInteger
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.Signature
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import java.security.spec.ECGenParameterSpec
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter

/**
 * The desk's own TLS certificate for the remote (O.3e; `O.md` §10.2): self-signed P-256, built here as a fixed X.509 v3
 * template in DER and signed with the JDK's `SHA256withECDSA`, since the JDK makes no certificate through public API and
 * BouncyCastle would add megabytes for this alone (the review of 4275cced). Trust is the pinned fingerprint, never the
 * certificate's contents: it only carries the public key into JSSE.
 */
object DeskCertificate {
    /** A key pair and its certificate, as JSSE takes them. */
    class Made(val keys: KeyPair, val certificate: X509Certificate) {
        val fingerprint: String get() = fingerprint(certificate)
    }

    /** A new P-256 key pair and a certificate for it named [name], good from a day ago until the end of 2049. */
    fun make(name: String, now: Instant = Instant.now(), random: SecureRandom = SecureRandom()): Made {
        val keys = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1"), random) }.generateKeyPair()
        return Made(keys, certify(keys, name, now, random))
    }

    /** The certificate of [keys] named [name], self-signed. */
    fun certify(keys: KeyPair, name: String, now: Instant = Instant.now(), random: SecureRandom = SecureRandom()): X509Certificate {
        val serial = BigInteger(1, ByteArray(16).also(random::nextBytes).also { it[0] = (it[0].toInt() and 0x7f).toByte() })
        val subject = seq(set(seq(oid(CN), utf8(name.take(64).ifBlank { "Neue Master Tool" }))))
        val tbs = seq(
            explicit(0, integer(BigInteger.valueOf(2))),
            integer(serial),
            ECDSA_SHA256,
            subject,
            seq(utcTime(now.minusSeconds(86_400)), utcTime(UNTIL)),
            subject,
            keys.public.encoded, // already a SubjectPublicKeyInfo in DER
        )
        val signature = Signature.getInstance("SHA256withECDSA").apply { initSign(keys.private, random); update(tbs) }.sign()
        val der = seq(tbs, ECDSA_SHA256, bitString(signature))
        // Read back by the platform: what JSSE will be handed is a certificate the JDK itself parses.
        return CertificateFactory.getInstance("X.509").generateCertificate(der.inputStream()) as X509Certificate
    }

    /** The SHA-256 of [c]'s DER, lowercase hex: what a pin is, and what the QR carries. */
    fun fingerprint(c: X509Certificate): String = MessageDigest.getInstance("SHA-256").digest(c.encoded).joinToString("") { "%02x".format(it) }

    // ---- DER, the few shapes a certificate needs ----

    private const val CN = "2.5.4.3"
    private val UNTIL: Instant = Instant.parse("2049-12-31T23:59:59Z")
    private val ECDSA_SHA256 = seq(oid("1.2.840.10045.4.3.2"))
    private val UTC = DateTimeFormatter.ofPattern("yyMMddHHmmss'Z'").withZone(ZoneOffset.UTC)

    private fun tlv(tag: Int, body: ByteArray): ByteArray {
        val out = ByteArrayOutputStream()
        out.write(tag)
        val n = body.size
        when {
            n < 0x80 -> out.write(n)
            n < 0x100 -> { out.write(0x81); out.write(n) }
            n < 0x10000 -> { out.write(0x82); out.write(n shr 8); out.write(n and 0xff) }
            else -> error("a certificate field this long is not one of ours")
        }
        out.write(body)
        return out.toByteArray()
    }

    private fun seq(vararg parts: ByteArray) = tlv(0x30, parts.fold(ByteArray(0)) { a, b -> a + b })
    private fun set(vararg parts: ByteArray) = tlv(0x31, parts.fold(ByteArray(0)) { a, b -> a + b })
    private fun explicit(n: Int, inner: ByteArray) = tlv(0xa0 or n, inner)
    private fun integer(v: BigInteger) = tlv(0x02, v.toByteArray())
    private fun utf8(s: String) = tlv(0x0c, s.toByteArray(Charsets.UTF_8))
    private fun bitString(b: ByteArray) = tlv(0x03, byteArrayOf(0) + b)
    private fun utcTime(t: Instant) = tlv(0x17, UTC.format(t).toByteArray(Charsets.US_ASCII))

    private fun oid(dotted: String): ByteArray {
        val arcs = dotted.split('.').map { it.toLong() }
        val out = ByteArrayOutputStream()
        out.write((arcs[0] * 40 + arcs[1]).toInt())
        for (a in arcs.drop(2)) {
            val bytes = ArrayList<Int>()
            var v = a
            bytes += (v and 0x7f).toInt()
            v = v shr 7
            while (v > 0) {
                bytes += ((v and 0x7f) or 0x80).toInt()
                v = v shr 7
            }
            bytes.reversed().forEach(out::write)
        }
        return tlv(0x06, out.toByteArray())
    }
}
