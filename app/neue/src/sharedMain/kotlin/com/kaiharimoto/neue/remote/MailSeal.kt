package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.RemoteMail
import java.security.Signature
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import java.util.Base64

/**
 * What the desk writes to sync, sealed with its own TLS key and checked on the phone against the certificate it pinned at
 * pairing (the review of slice 11, [RemoteMail.Sealed]): a feed or a reply file anyone with the synced folder put there is
 * never shown or believed.
 */
object MailSeal {
    /** [payload] for [path] (under `ai/`), sealed by the desk [identity]. */
    fun seal(identity: DeskCertificate.Made, path: String, payload: String): String {
        val sig = Signature.getInstance("SHA256withECDSA").apply { initSign(identity.keys.private); update(RemoteMail.sealedBytes(path, payload)) }.sign()
        val enc = Base64.getEncoder()
        return RemoteMail.writeSealed(RemoteMail.Sealed(payload = payload, cert = enc.encodeToString(identity.certificate.encoded), sig = enc.encodeToString(sig)))
    }

    /**
     * [text], read from [path], opened: its payload when it is sealed by the desk whose certificate's fingerprint is [pinned];
     * null when it is unsealed, sealed by another, sealed for another path, or changed since.
     */
    fun open(text: String?, path: String, pinned: String): String? {
        val s = RemoteMail.readSealed(text) ?: return null
        return runCatching {
            val dec = Base64.getDecoder()
            val cert = CertificateFactory.getInstance("X.509").generateCertificate(dec.decode(s.cert).inputStream()) as X509Certificate
            if (!Pinning.fingerprint(cert).equals(pinned, ignoreCase = true)) return null
            val ok = Signature.getInstance("SHA256withECDSA").apply { initVerify(cert.publicKey); update(RemoteMail.sealedBytes(path, s.payload)) }.verify(dec.decode(s.sig))
            if (ok) s.payload else null
        }.getOrNull()
    }
}
