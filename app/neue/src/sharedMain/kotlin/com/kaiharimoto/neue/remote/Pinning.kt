package com.kaiharimoto.neue.remote

import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import javax.net.ssl.X509TrustManager

/**
 * The remote's only trust (O.3e; `O.md` §10.2, the review of 4275cced, 4): a peer's certificate is accepted when its SHA-256
 * is one of [pins], and for no other reason. It never falls through to the platform's validation — no CA, no chain, no
 * dates, no hostname: a raw `SSLSocket` checks no hostname, so this comparison is the whole check. Pinned certificates are
 * self-signed; a chain longer than one is refused.
 *
 * [admitUnpinned] is the pairing window's (rule 2): while it says yes, a client certificate no pin names is let through the
 * handshake so it can pair — and the connection gets nothing but the pairing exchange until its proof checks out.
 */
class Pinning(private val pins: () -> Set<String>, private val admitUnpinned: () -> Boolean = { false }) : X509TrustManager {
    override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) {
        val c = only(chain)
        if (fingerprint(c) in pins()) return
        if (admitUnpinned()) return
        throw CertificateException("not a paired phone")
    }

    override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
        val c = only(chain)
        if (fingerprint(c) !in pins()) throw CertificateException("not the desk this phone paired with")
    }

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()

    companion object {
        /** The SHA-256 of [c]'s DER, lowercase hex: what a pin is, and what the QR carries. */
        fun fingerprint(c: X509Certificate): String = MessageDigest.getInstance("SHA-256").digest(c.encoded).joinToString("") { "%02x".format(it) }
    }

    private fun only(chain: Array<out X509Certificate>?): X509Certificate {
        if (chain == null || chain.size != 1) throw CertificateException("a pinned certificate stands alone")
        return chain[0]
    }
}
