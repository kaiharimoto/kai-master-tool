package com.kaiharimoto.neue.remote

import androidx.activity.ComponentActivity
import com.kaiharimoto.mastertool.core.ai.remote.ApprovalKeyPlan
import com.kaiharimoto.neue.platform.Platform
import javax.net.ssl.SSLContext

/** The Keystore's keys, and the owner's own prompt before every signature (the activity's, held weakly by [Platform]). */
actual fun remoteKeys(): RemoteKeys? = AndroidRemoteKeys

private object AndroidRemoteKeys : RemoteKeys {
    private val keys by lazy { PhoneKeys(Platform.context) }

    override fun plan(): ApprovalKeyPlan = keys.plan()
    override fun refusal(): String? = keys.reading().why
    override fun make(): String? = keys.make()
    override fun approvalPublic(): String? = keys.approvalPublic()
    override fun certFingerprint(): String? = keys.tlsCertificate()?.let { Pinning.fingerprint(it) }
    override fun tls(deskFingerprint: String): SSLContext = keys.tls(deskFingerprint)

    override suspend fun sign(words: String, data: ByteArray): Result<ByteArray> {
        val activity = Platform.activity?.get() as? ComponentActivity ?: return Result.failure(IllegalStateException("Open Neue to approve."))
        return ApprovalPrompt(activity, keys).sign(words, data)
    }

    override fun forget() = keys.forget()
}
