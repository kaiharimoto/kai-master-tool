package com.kaiharimoto.neue.ai

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import java.io.File
import java.io.IOException

/** How a device shuts its keys away: Android's Keystore. Each throws when the system would not. */
interface KeySeal {
    fun shut(plain: ByteArray): ByteArray

    /**
     * What was shut in [kept]. [NeverOpened] only when the system answered that what it was shut with is gone, or that these are
     * not the bytes it shut; whatever else it throws may pass, and has lost nothing.
     */
    fun open(kept: ByteArray): ByteArray

    class NeverOpened : IOException("The keys file can never be opened again")
}

/**
 * The keys of a device that shuts them away: one JSON object of names to values in [file], as [seal] makes it.
 *
 * A file that is there and does not open is never an empty store, and nothing is written over it ([SecretFileStore]'s rule):
 * writing back what was read would wipe every key. One that can never be opened again is kept aside as the next key is saved.
 */
class SealedKeys(private val file: File, private val seal: KeySeal) {
    /** Every key, or why there are none to be had. A missing file is an empty store. */
    @Synchronized
    fun read(): Result<Map<String, String>> = runCatching {
        if (!file.exists()) return@runCatching emptyMap()
        val text = seal.open(file.readBytes()).decodeToString()
        Json.parseToJsonElement(text).jsonObject.mapNotNull { (k, v) -> (v as? JsonPrimitive)?.contentOrNull?.let { k to it } }.toMap()
    }.recoverCatching { throw it as? KeySeal.NeverOpened ?: IOException(UNREAD) }

    fun get(key: String): String? = read().getOrNull()?.get(key)

    fun values(): Collection<String> = read().getOrDefault(emptyMap()).values

    fun put(key: String, value: String): Result<Unit> = change { it + (key to value) }

    fun remove(key: String): Result<Unit> = change { it - key }

    @Synchronized
    private fun change(change: (Map<String, String>) -> Map<String, String>): Result<Unit> = runCatching {
        // Asked twice before anything is set aside: an older Android says that it has no key while its Keystore is away.
        val read = read().let { if (it.exceptionOrNull() is KeySeal.NeverOpened) read() else it }
        val all = read.getOrElse { if (it is KeySeal.NeverOpened) emptyMap() else throw IOException("$UNREAD, so it was not written") }
        val sealed = seal.shut(JsonObject(change(all).mapValues { JsonPrimitive(it.value) }).toString().toByteArray())
        file.parentFile?.mkdirs()
        val temp = File(file.parentFile, SecretFiles.TEMP)
        // On the disk before it takes the other's place, so that a power cut leaves one of the two.
        temp.outputStream().use { it.write(sealed); it.fd.sync() }
        val aside = if (read.isFailure) aside() else null
        if (aside != null && !file.renameTo(aside)) throw IOException("The old keys file could not be kept aside, so nothing was written")
        if (!temp.renameTo(file)) {
            aside?.renameTo(file)
            throw IOException("The keys file could not be written")
        }
    }

    /** Beside it, over none that was kept before. */
    private fun aside(): File = generateSequence(1) { it + 1 }.map { File(file.parentFile, "${file.name}.old-$it") }.first { !it.exists() }

    private companion object {
        /** All that is said of a file that does not read. */
        const val UNREAD = "The keys file could not be read"
    }
}
