package com.kaiharimoto.neue.remote

import android.app.KeyguardManager
import android.content.Context
import android.hardware.biometrics.BiometricManager
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import com.kaiharimoto.mastertool.core.ai.remote.ApprovalKeyPlan
import java.net.Socket
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.Principal
import java.security.PrivateKey
import java.security.Signature
import java.security.cert.X509Certificate
import java.security.spec.ECGenParameterSpec
import java.util.Base64
import javax.net.ssl.SSLContext
import javax.net.ssl.X509KeyManager
import javax.security.auth.x500.X500Principal

/**
 * The phone's two keys for the remote (O.3e; `docs/phases/O.md` §10.2), both in the AndroidKeyStore and never out of it:
 *
 * - **the TLS key**, whose self-signed certificate the Keystore makes itself, presented to the desk on every connection;
 * - **the approval key**, which signs a yes only after the phone's owner unlocked it — guarded as [ApprovalKeyPlan] says for
 *   this phone. A phone with no screen lock gets no approval key, and cannot pair.
 */
class PhoneKeys(private val context: Context) {
    private val store: KeyStore = KeyStore.getInstance(STORE).apply { load(null) }

    /** What guards the approval key on this phone. */
    fun plan(): ApprovalKeyPlan = reading().plan

    /** The plan, and why there is none; read only when the Remote is opened or a pairing begins, never at start. */
    fun reading(): ApprovalKeyPlan.Reading = ApprovalKeyPlan.read(
        Build.VERSION.SDK_INT,
        { context.getSystemService(KeyguardManager::class.java)?.isDeviceSecure == true },
        ::biometricEnrolled,
    )

    /** Whether a strong fingerprint or face is enrolled; it may throw, and [ApprovalKeyPlan.read] reads a throw as none. */
    private fun biometricEnrolled(): Boolean = when {
        Build.VERSION.SDK_INT >= 30 ->
            context.getSystemService(BiometricManager::class.java)?.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG) == BiometricManager.BIOMETRIC_SUCCESS
        Build.VERSION.SDK_INT >= 29 -> @Suppress("DEPRECATION") (context.getSystemService(BiometricManager::class.java)?.canAuthenticate() == BiometricManager.BIOMETRIC_SUCCESS)
        else -> false
    }

    /**
     * Both keys made, if this phone may hold them; the words why not otherwise ([ApprovalKeyPlan.NO_LOCK]). Made afresh for
     * a pairing, so an old desk's pin of them is useless.
     */
    fun make(): String? {
        val plan = plan()
        if (plan == ApprovalKeyPlan.REFUSE) return ApprovalKeyPlan.NO_LOCK
        forget()
        KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, STORE).apply {
            initialize(
                KeyGenParameterSpec.Builder(TLS, KeyProperties.PURPOSE_SIGN)
                    .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
                    .setDigests(KeyProperties.DIGEST_SHA256, KeyProperties.DIGEST_NONE)
                    .setCertificateSubject(X500Principal("CN=Neue phone"))
                    .build(),
            )
        }.generateKeyPair()
        KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, STORE).apply { initialize(approvalSpec(plan)) }.generateKeyPair()
        return null
    }

    private fun approvalSpec(plan: ApprovalKeyPlan): KeyGenParameterSpec {
        val b = KeyGenParameterSpec.Builder(APPROVAL, KeyProperties.PURPOSE_SIGN)
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            .setDigests(KeyProperties.DIGEST_SHA256)
            .setUserAuthenticationRequired(true)
            .setInvalidatedByBiometricEnrollment(true)
        when (plan) {
            ApprovalKeyPlan.PER_USE_ANY -> if (Build.VERSION.SDK_INT >= 30) {
                b.setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG or KeyProperties.AUTH_DEVICE_CREDENTIAL)
            }
            ApprovalKeyPlan.PER_USE_BIOMETRIC -> @Suppress("DEPRECATION") b.setUserAuthenticationValidityDurationSeconds(-1)
            ApprovalKeyPlan.CREDENTIAL_WINDOW -> @Suppress("DEPRECATION") b.setUserAuthenticationValidityDurationSeconds(ApprovalKeyPlan.VALIDITY_SECONDS)
            ApprovalKeyPlan.REFUSE -> error("no approval key without a screen lock")
        }
        return b.build()
    }

    /** The approval key's public half, X.509 SubjectPublicKeyInfo in base64: what the desk pins. */
    fun approvalPublic(): String? = store.getCertificate(APPROVAL)?.publicKey?.encoded?.let { Base64.getEncoder().encodeToString(it) }

    /** The TLS certificate the Keystore made, and its fingerprint. */
    fun tlsCertificate(): X509Certificate? = store.getCertificate(TLS) as? X509Certificate

    /**
     * A signature ready to take the approval's bytes, or why not: the key gone, or wiped by a new enrolment
     * ([ApprovalKeyPlan.INVALIDATED] — pair again). Per-use keys are used through `BiometricPrompt.CryptoObject(signature)`.
     */
    fun approvalSignature(): Result<Signature> = runCatching {
        val key = store.getKey(APPROVAL, null) as? PrivateKey ?: error("This phone is not paired with a desk.")
        try {
            Signature.getInstance("SHA256withECDSA").apply { initSign(key) }
        } catch (e: KeyPermanentlyInvalidatedException) {
            forget()
            error(ApprovalKeyPlan.INVALIDATED)
        }
    }

    /**
     * A TLS context presenting the Keystore's TLS key and trusting [deskFingerprint] alone (`Pinning`): built for the socket
     * itself, so the APK's network-security-config never enters — no trust anchor of the system's or a user's can vouch
     * for another desk.
     */
    fun tls(deskFingerprint: String): SSLContext {
        val key = store.getKey(TLS, null) as? PrivateKey ?: error("This phone has no remote identity yet.")
        val cert = tlsCertificate() ?: error("This phone has no remote identity yet.")
        val km = object : X509KeyManager {
            override fun chooseClientAlias(keyType: Array<out String>?, issuers: Array<out Principal>?, socket: Socket?) = TLS
            override fun getCertificateChain(alias: String?) = arrayOf(cert)
            override fun getPrivateKey(alias: String?) = key
            override fun getClientAliases(keyType: String?, issuers: Array<out Principal>?) = arrayOf(TLS)
            override fun chooseServerAlias(keyType: String?, issuers: Array<out Principal>?, socket: Socket?): String? = null
            override fun getServerAliases(keyType: String?, issuers: Array<out Principal>?): Array<String>? = null
        }
        return SSLContext.getInstance("TLS").apply { init(arrayOf(km), arrayOf(Pinning({ setOf(deskFingerprint.lowercase()) })), null) }
    }

    /** Both keys gone: unpaired on this phone. */
    fun forget() {
        listOf(TLS, APPROVAL).forEach { a -> if (store.containsAlias(a)) store.deleteEntry(a) }
    }

    companion object {
        const val STORE = "AndroidKeyStore"
        const val TLS = "neue.remote.tls"
        const val APPROVAL = "neue.remote.approval"
    }
}
