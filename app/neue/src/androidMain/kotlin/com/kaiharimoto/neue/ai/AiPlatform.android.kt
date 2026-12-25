package com.kaiharimoto.neue.ai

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

    actual fun remove(key: String) {
        store.remove(key).onFailure { Background.failure("Removing a key", it) }
    }

    actual fun values(): Collection<String> = store.values()
}

/** AES-GCM under a key of the Android Keystore's: the twelve bytes each shutting begins with, then what was shut. */
private object Keystore : KeySeal {
    private const val STORE = "AndroidKeyStore"
    private const val ALIAS = "neue-ai-secrets"
    private const val CIPHER = "AES/GCM/NoPadding"
    private const val IV_BYTES = 12
    private const val TAG_BITS = 128

    /**
     * The key, or null when the Keystore has none. Asked with `getKey`, which throws for a Keystore that would not answer;
     * `getEntry` says null then too, as if there were none.
     */
    private fun kept(): SecretKey? = KeyStore.getInstance(STORE).apply { load(null) }.getKey(ALIAS, null) as SecretKey?

    private fun made(): SecretKey {
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE)
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }

    override fun shut(plain: ByteArray): ByteArray {
        val cipher = Cipher.getInstance(CIPHER).apply { init(Cipher.ENCRYPT_MODE, kept() ?: made()) }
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
