package com.kaiharimoto.mastertool.core.ai

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.longOrNull

/**
 * What is half written to Ai, kept while the app is not there (B790): Android ends an app out of sight and says nothing, and a
 * window is closed with words still in the box. They are kept with the conversation they stand under, or with none, in one file
 * of this device alone ([PATH]: `ai/run/`, never synced, backed up or read at the desk), a bare object of an id and its words.
 * They are back in the box as that conversation is opened again, and gone from here with that; sent, they are kept nowhere but
 * in it. The pictures beside them are not kept.
 *
 * So are the messages that wait while Ai works (B1273), under [QUEUED] beside them, which an older app passes over: written as
 * they are queued, for an app may be ended at any moment, and each with when. One the conversation holds from then on was told,
 * and is not given back as well.
 *
 * [onDisk] is what the file holds, null for one that could not be read, which is never written over.
 */
class Unsent private constructor(
    private val words: MutableMap<String, String>,
    private val waits: MutableMap<String, List<Waiting>>,
    private var onDisk: Kept?,
) {
    /** A message that waited, and when it was queued. */
    data class Waiting(val at: Long, val text: String)

    /** What the file holds: what stood in the box of each conversation, and what waited in it. */
    data class Kept(val words: Map<String, String> = emptyMap(), val queued: Map<String, List<Waiting>> = emptyMap()) {
        val isEmpty: Boolean get() = words.isEmpty() && queued.isEmpty()
    }

    /** What waits for the conversation [id], whose [turns] are these, taken from here: the box's words, then what was queued and never told. */
    fun take(id: String?, turns: List<ChatTurn> = emptyList()): String? {
        val untold = waits.remove(id.orEmpty()).orEmpty().filterNot { told(it, turns) }.map { it.text }
        return (listOfNotNull(words.remove(id.orEmpty())) + untold).takeIf { it.isNotEmpty() }?.joinToString("\n\n")
    }

    /** The conversation [id] is gone, and what was written to it. */
    fun forget(id: String) {
        words.remove(id)
        waits.remove(id)
    }

    /** Everything is forgotten, the file with the rest of Ai's folder. */
    fun forgetAll() {
        words.clear()
        waits.clear()
        onDisk = Kept()
    }

    /**
     * All that waits, with [text] in the box of the conversation [id] and [queued] waiting in it; null where the file says that
     * already, or is not to be written.
     */
    fun toKeep(id: String?, text: String, queued: List<Waiting> = emptyList()): Kept? {
        val all = words.toMutableMap()
        // Words that were never given back, as the box held others when it was opened, stay before them.
        if (text.isNotBlank()) all[id.orEmpty()] = listOfNotNull(all[id.orEmpty()], text).joinToString("\n\n")
        val waiting = waits.toMutableMap()
        val said = queued.filter { it.text.isNotBlank() }
        if (said.isNotEmpty()) waiting[id.orEmpty()] = waiting[id.orEmpty()].orEmpty() + said
        return Kept(all, waiting).takeIf { onDisk != null && it != onDisk }
    }

    /** The file holds [all] now. */
    fun kept(all: Kept) {
        onDisk = all
    }

    companion object {
        /** Where it is kept, in Ai's folder. The Rust app reads and writes the same. */
        const val PATH = "run/unsent.json"

        /** The key what waited is under: no conversation's id. */
        const val QUEUED = "queued"

        /** Whether [turns] hold [w] as the person's from when it was queued: alone, or one of several sent as one message. */
        private fun told(w: Waiting, turns: List<ChatTurn>): Boolean = turns.any { t ->
            t.at >= w.at && t.personWords.any { "\n\n$it\n\n".contains("\n\n${w.text.trim()}\n\n") }
        }

        /**
         * What the file says: [text], null for none there, and [stands] whether a conversation is still there, since one may have
         * been deleted meanwhile on another device. Words for one that is gone are let go of.
         */
        fun read(text: String?, stands: (String) -> Boolean): Unsent {
            if (text == null) return Unsent(mutableMapOf(), mutableMapOf(), Kept())
            val all = runCatching { Json.parseToJsonElement(text) as? JsonObject }.getOrNull() ?: return unreadable()
            val said = all.mapNotNull { (id, w) -> string(w)?.let { id to it } }.toMap()
            val queued = (all[QUEUED] as? JsonObject).orEmpty()
                .mapValues { (_, list) -> (list as? JsonArray).orEmpty().mapNotNull(::waiting) }.filterValues { it.isNotEmpty() }
            val there = { id: String -> id.isEmpty() || stands(id) }
            return Unsent(said.filterKeys(there).toMutableMap(), queued.filterKeys(there).toMutableMap(), Kept(said, queued))
        }

        private fun string(e: JsonElement?): String? = (e as? JsonPrimitive)?.takeIf { it.isString }?.content

        private fun waiting(e: JsonElement): Waiting? {
            val of = e as? JsonObject ?: return null
            return Waiting((of["at"] as? JsonPrimitive)?.longOrNull ?: return null, string(of["text"]) ?: return null)
        }

        /** A file that is there and cannot be read. */
        fun unreadable(): Unsent = Unsent(mutableMapOf(), mutableMapOf(), null)

        fun write(all: Kept): String {
            val out = LinkedHashMap<String, JsonElement>()
            all.words.keys.sorted().forEach { out[it] = JsonPrimitive(all.words.getValue(it)) }
            if (all.queued.isNotEmpty()) out[QUEUED] = JsonObject(all.queued.keys.sorted().associateWith { id ->
                JsonArray(all.queued.getValue(id).map { JsonObject(mapOf("at" to JsonPrimitive(it.at), "text" to JsonPrimitive(it.text))) })
            })
            return Json.encodeToString(JsonObject.serializer(), JsonObject(out))
        }
    }
}
