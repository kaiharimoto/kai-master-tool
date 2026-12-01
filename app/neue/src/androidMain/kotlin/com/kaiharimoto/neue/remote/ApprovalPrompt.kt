package com.kaiharimoto.neue.remote

import android.app.Activity
import android.app.KeyguardManager
import android.content.Intent
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import android.util.Log
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import com.kaiharimoto.mastertool.core.ai.remote.ApprovalKeyPlan
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import java.util.UUID
import kotlin.coroutines.resume

/**
 * The phone's owner says yes, and only then is it signed (O.3e; the review of c043089f). Every grant shows its own prompt
 * with the message's own words ("Allow Ai to write to Labrynth?"):
 *
 * - **per use** ([ApprovalKeyPlan.PER_USE_ANY], [ApprovalKeyPlan.PER_USE_BIOMETRIC]): the framework's `BiometricPrompt` over a
 *   `CryptoObject` of the approval key's signature — the key signs inside that authentication alone;
 * - **the credential window** ([ApprovalKeyPlan.CREDENTIAL_WINDOW]): `KeyguardManager`'s confirm screen, shown here right
 *   before signing, every time. The key's 60 seconds would count from any unlock of the phone, so a recent unlock is never
 *   enough: only this screen's OK is.
 */
class ApprovalPrompt(private val activity: ComponentActivity, private val keys: PhoneKeys) {
    /** [data] signed after the owner's yes to [words], or why not (cancelled, no key, a key wiped by a new enrolment). */
    suspend fun sign(words: String, data: ByteArray): Result<ByteArray> = withContext(Dispatchers.Main) {
        // The system's prompts are the activity's: asked for on its own thread, whoever sends the message.
        when (keys.plan()) {
            ApprovalKeyPlan.REFUSE -> Result.failure(IllegalStateException(ApprovalKeyPlan.NO_LOCK))
            ApprovalKeyPlan.CREDENTIAL_WINDOW -> confirmThenSign(words, data)
            else -> biometric(words, data)
        }
    }

    private suspend fun biometric(words: String, data: ByteArray): Result<ByteArray> {
        if (Build.VERSION.SDK_INT < 28) return confirmThenSign(words, data)
        val signature = keys.approvalSignature().getOrElse { return Result.failure(it) }
        val executor = activity.mainExecutor
        val builder = BiometricPrompt.Builder(activity).setTitle(TITLE).setDescription(words)
        if (Build.VERSION.SDK_INT >= 30) {
            builder.setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG or BiometricManager.Authenticators.DEVICE_CREDENTIAL)
        } else {
            builder.setNegativeButton("Cancel", executor) { _, _ -> }
        }
        val prompt = builder.build()
        return suspendCancellableCoroutine { cont ->
            val cancel = CancellationSignal()
            cont.invokeOnCancellation { cancel.cancel() }
            prompt.authenticate(
                BiometricPrompt.CryptoObject(signature),
                cancel,
                executor,
                object : BiometricPrompt.AuthenticationCallback() {
                    override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                        // No signature back from the prompt means none can be made: a refusal, never a crash or a yes.
                        val signature = result.cryptoObject?.signature
                        Log.i(TAG, "approval prompt: succeeded, signature ${if (signature == null) "absent" else "present"}")
                        val r = if (signature == null) {
                            Result.failure(IllegalStateException("The phone could not sign: try again."))
                        } else {
                            runCatching { signature.apply { update(data) }.sign() }
                        }
                        if (cont.isActive) cont.resume(r)
                    }

                    override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                        Log.i(TAG, "approval prompt: error $errorCode")
                        if (cont.isActive) cont.resume(Result.failure(IllegalStateException("Not approved: $errString")))
                    }
                },
            )
        }
    }

    /** The device credential's own screen, every time; signed only on its OK, never on a recent unlock. */
    private suspend fun confirmThenSign(words: String, data: ByteArray): Result<ByteArray> {
        val keyguard = activity.getSystemService(KeyguardManager::class.java)
        @Suppress("DEPRECATION")
        val intent = keyguard?.createConfirmDeviceCredentialIntent(TITLE, words) ?: return Result.failure(IllegalStateException(ApprovalKeyPlan.NO_LOCK))
        val ok = suspendCancellableCoroutine { cont ->
            val key = "neue.remote.confirm." + UUID.randomUUID()
            var launcher: ActivityResultLauncher<Intent>? = null
            launcher = activity.activityResultRegistry.register(key, ActivityResultContracts.StartActivityForResult()) { r ->
                launcher?.unregister()
                if (cont.isActive) cont.resume(r.resultCode == Activity.RESULT_OK)
            }
            cont.invokeOnCancellation { launcher?.unregister() }
            launcher?.launch(intent)
        }
        Log.i(TAG, "credential screen: ${if (ok) "confirmed" else "not confirmed"}")
        if (!ok) return Result.failure(IllegalStateException("Not approved."))
        return keys.approvalSignature().mapCatching { it.apply { update(data) }.sign() }
    }

    companion object {
        const val TITLE = "Approve on the desk"

        /** What the prompt answered, for a walk that fails: the callback and its code, never a key or a signature. */
        private const val TAG = "NeueRemote"
    }
}
