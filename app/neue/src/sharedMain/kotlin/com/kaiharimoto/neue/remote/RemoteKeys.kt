package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.ApprovalKeyPlan
import javax.net.ssl.SSLContext

/**
 * The phone's keys for the remote, as [PhoneRemote] needs them (O.3e): on Android the Keystore's ([PhoneKeys]) with the
 * owner's own prompt before every signature; on the desk none, since the desk is never the remote. A seam so the phone's
 * whole side is tested on the desk against the real door, with software keys.
 */
interface RemoteKeys {
    /** What guards the approval key here; [ApprovalKeyPlan.REFUSE] when the phone has no screen lock. */
    fun plan(): ApprovalKeyPlan

    /** Why this phone cannot be a remote, in words; null when it can. */
    fun refusal(): String? = if (plan() == ApprovalKeyPlan.REFUSE) ApprovalKeyPlan.NO_LOCK else null

    /** Both keys made afresh for a pairing; the words why not, or null. */
    fun make(): String?

    /** The approval key's public half, X.509 in base64. */
    fun approvalPublic(): String?

    /** The TLS certificate's SHA-256 fingerprint, lowercase hex. */
    fun certFingerprint(): String?

    /** A TLS context presenting this phone's identity and trusting [deskFingerprint] alone. */
    fun tls(deskFingerprint: String): SSLContext

    /** [data] signed after the owner's yes to [words] — the prompt shows exactly these — or why not. */
    suspend fun sign(words: String, data: ByteArray): Result<ByteArray>

    /** Both keys gone. */
    fun forget()
}

/** This device's keys for being a remote; null where the app is the desk. */
expect fun remoteKeys(): RemoteKeys?
