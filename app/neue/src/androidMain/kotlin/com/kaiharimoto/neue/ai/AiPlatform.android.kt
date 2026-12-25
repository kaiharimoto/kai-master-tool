package com.kaiharimoto.neue.ai

import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import com.kaiharimoto.mastertool.core.ai.mcp.McpReply
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flowOf
import java.io.File
import java.security.KeyStore
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Keys on a phone or a tablet: one JSON document, encrypted with AES-GCM under a key
 * that lives in the Android Keystore and never leaves it. The file alone, copied off
 * the device, is noise.
 */
actual object SecretStore {
    /** `<data>/secrets/credentials.bin` since 1.0.99, moved from `<data>/ai/` on first read ([SecretFiles]). */
    private val store by lazy { SealedKeys(SecretFiles.file(Platform.dataDir, "credentials.bin"), Keystore) }

    actual fun get(key: String): String? = store.get(key)

    /** Kept, or written down and said ([Background.failure]) with nothing written over what could not be read, as on the desk. */
    actual fun put(key: String, value: String) {
        store.put(key, value).onFailure { Background.failure("Saving a key", it) }
    }

    actual fun keep(key: String, value: String): String? = store.put(key, value).exceptionOrNull()?.let(::unkept)

    actual fun drop(key: String): String? = store.remove(key).exceptionOrNull()?.let(::unkept)

    actual fun remove(key: String) {
        store.remove(key).onFailure { Background.failure("Removing a key", it) }
    }

    actual fun values(): Collection<String> = store.values()
}

/** AES-GCM under a key of the Android Keystore's: the twelve bytes each shutting begins with, then what was shut. */
private object Keystore : KeySeal {
    private const val STORE = "AndroidKeyStore"
    private const val ALIAS = "neue-ai-secrets"
    /** A key made to learn whether the Keystore answers, and let go of at once. */
    private const val TRIAL = "neue-ai-trial"
    private const val CIPHER = "AES/GCM/NoPadding"
    private const val IV_BYTES = 12
    private const val TAG_BITS = 128

    /**
     * The key, or null when the Keystore has none. Asked with `getKey`, which throws for a Keystore that would not answer;
     * `getEntry` says null then too, as if there were none. Until Android 12 so does `getKey`: there it is believed only once the
     * Keystore has made another key and still has none of the app's. One that is away makes none, and that throws.
     */
    private fun kept(): SecretKey? {
        val store = KeyStore.getInstance(STORE).apply { load(null) }
        val key = store.getKey(ALIAS, null) as SecretKey?
        if (key != null || Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) return key
        made(TRIAL)
        store.deleteEntry(TRIAL)
        return store.getKey(ALIAS, null) as SecretKey?
    }

    private fun made(alias: String): SecretKey {
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE)
        generator.init(
            KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }

    override fun shut(plain: ByteArray): ByteArray {
        val cipher = Cipher.getInstance(CIPHER).apply { init(Cipher.ENCRYPT_MODE, kept() ?: made(ALIAS)) }
        return cipher.iv + cipher.doFinal(plain)
    }

    /** No key is made here: one made now opens nothing that was shut before it. */
    override fun open(kept: ByteArray): ByteArray {
        val key = kept()
        if (key == null || kept.size < IV_BYTES + TAG_BITS / 8) throw KeySeal.NeverOpened()
        val cipher = Cipher.getInstance(CIPHER).apply { init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, kept, 0, IV_BYTES)) }
        return try {
            cipher.doFinal(kept, IV_BYTES, kept.size - IV_BYTES)
        } catch (_: AEADBadTagException) {
            throw KeySeal.NeverOpened()
        }
    }
}

/** No CLIs on a phone or a tablet: every Ai connection there is an API. */
actual object AiDesk {
    actual val canRunCli: Boolean = false

    actual fun env(name: String): String? = null

    actual suspend fun which(program: String, hint: String?): String? = null

    actual suspend fun run(args: List<String>, stdin: String?, workDir: File?, env: Map<String, String>, timeoutMs: Long): ProcessResult =
        ProcessResult(-1, "", "Command-line apps run on the desktop app only.")

    actual fun lines(args: List<String>, stdin: String?, workDir: File?, env: Map<String, String>, feed: kotlinx.coroutines.channels.ReceiveChannel<String>?): Flow<ProcessLine> =
        flowOf(ProcessLine.Exit(-1, "Command-line apps run on the desktop app only."))

    actual fun openTerminal(command: String): Boolean = false

    actual fun startMcp(handle: suspend (authorization: String?, body: String) -> McpReply): McpHandle? = null
}
