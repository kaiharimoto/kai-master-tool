package com.kaiharimoto.mastertool.core.ai

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * What is half written to Ai, kept while the app is not there (B790): Android ends an app out of sight and says nothing, and a
 * window is closed with words still in the box. They are kept with the conversation they stand under, or with none, in one file
 * of this device alone ([PATH]: `ai/run/`, never synced, backed up or read at the desk), a bare object of an id and its words.
 * They are back in the box as that conversation is opened again, and gone from here with that; sent, they are kept nowhere but
 * in it. The pictures beside them are not kept.
 *
 * [onDisk] is what the file holds, null for one that could not be read, which is never written over.
 */
class Unsent private constructor(private val words: MutableMap<String, String>, private var onDisk: Map<String, String>?) {
    /** The words that wait for the conversation [id], taken from here. */
    fun take(id: String?): String? = words.remove(id.orEmpty())

    /** The conversation [id] is gone, and what was written to it. */
    fun forget(id: String) {
        words.remove(id)
    }

    /** Everything is forgotten, the file with the rest of Ai's folder. */
    fun forgetAll() {
        words.clear()
        onDisk = emptyMap()
    }

    /** All that waits, with [text] in the box of the conversation [id]; null where the file says that already, or is not to be written. */
    fun toKeep(id: String?, text: String): Map<String, String>? {
        val all = words.toMutableMap()
        // Words that were never given back, as the box held others when it was opened, stay before them.
        if (text.isNotBlank()) all[id.orEmpty()] = listOfNotNull(all[id.orEmpty()], text).joinToString("\n\n")
        return all.takeIf { onDisk != null && it != onDisk }
    }

    /** The file holds [all] now. */
    fun kept(all: Map<String, String>) {
        onDisk = all
    }

    companion object {
        /** Where it is kept, in Ai's folder. The Rust app reads and writes the same. */
        const val PATH = "run/unsent.json"

        /**
         * What the file says: [text], null for none there, and [stands] whether a conversation is still there, since one may have
         * been deleted meanwhile on another device. Words for one that is gone are let go of.
         */
        fun read(text: String?, stands: (String) -> Boolean): Unsent {
            if (text == null) return Unsent(mutableMapOf(), emptyMap())
            val all = runCatching { Json.parseToJsonElement(text) as? JsonObject }.getOrNull() ?: return unreadable()
            val said = all.mapNotNull { (id, w) -> (w as? JsonPrimitive)?.takeIf { it.isString }?.let { id to it.content } }.toMap()
            return Unsent(said.filterKeys { it.isEmpty() || stands(it) }.toMutableMap(), said)
        }

        /** A file that is there and cannot be read. */
        fun unreadable(): Unsent = Unsent(mutableMapOf(), null)

        fun write(all: Map<String, String>): String =
            Json.encodeToString(JsonObject.serializer(), JsonObject(all.keys.sorted().associateWith { JsonPrimitive(all.getValue(it)) }))
    }
}
