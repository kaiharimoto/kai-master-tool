package com.kaiharimoto.mastertool.core.sync

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.guideNameKey
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.longOrNull

/**
 * Work on the source JSON so a field or block added by a later build survives a merge on this one. Two sides joined, `mine` the
 * newer of them.
 */
internal class GuideMerge private constructor() {
    data class Result(val bytes: ByteArray, val recover: Boolean)
    private enum class Kind { BOOK, CHAPTER, SECTION, BLOCK, NOTES, MARK, NAMES, OTHER }

    companion object {
        private fun JsonElement?.label() = (this as? JsonPrimitive)?.takeIf { it.isString }?.content?.takeIf { it.isNotBlank() }

        /** Reject invalid bytes as well as a block the forgiving book decoder would silently skip. */
        fun read(rule: ConflictRule, bytes: ByteArray): JsonObject? = runCatching {
            val text = bytes.decodeToString(throwOnInvalidSequence = true)
            val root = Sync.json.parseToJsonElement(text) as? JsonObject ?: return null
            if (rule == ConflictRule.GUIDE_NOTES) {
                // Mark contents are deliberately opaque here. BookNotes preserves unread marks, including newer ones.
                if (root["marks"] !is JsonArray) return null
            } else {
                if (root["title"].label() == null || GuideBook.read(text) == null) return null
                for (chapter in (root["chapters"] as? JsonArray).orEmpty()) {
                    val sections = (chapter as JsonObject)["sections"] as? JsonArray ?: continue
                    for (section in sections) {
                        val raw = (section as JsonObject)["blocks"] ?: continue
                        if (raw !is JsonArray || raw.any { it !is JsonObject || it["type"].label() == null }) return null
                    }
                }
            }
            root
        }.getOrNull()

        /**
         * The newer side is always read first, so that two devices that look at the same moment write one file and not two that
         * differ in their order alone, each then taking the other's for ever (B148).
         */
        fun merge(rule: ConflictRule, base: ByteArray?, mine: ByteArray, theirs: ByteArray, mineNewer: Boolean): Result =
            if (mineNewer) joined(rule, base, mine, theirs) else joined(rule, base, theirs, mine)

        private fun joined(rule: ConflictRule, base: ByteArray?, mine: ByteArray, theirs: ByteArray): Result {
            val left = read(rule, mine)
            val right = read(rule, theirs)
            if (left == null && right == null) throw SyncException("Neither guide copy could be read. Restore a backup and sync again.")
            if (left == null || right == null) return Result(if (left == null) theirs else mine, true)
            val original = base?.let { read(rule, it) }
            val merge = GuideMerge()
            val kind = if (rule == ConflictRule.GUIDE_BOOK) Kind.BOOK else Kind.NOTES
            val out = merge.fields(original, left, right, kind)
            val bytes = when (out) {
                left -> mine
                right -> theirs
                else -> out.toString().encodeToByteArray()
            }
            if (read(rule, bytes) == null) return Result(mine, true)
            return Result(bytes, merge.conflict || (base != null && original == null))
        }
    }

    private var conflict = false

    private fun competing(mine: JsonElement?, theirs: JsonElement?): JsonElement? {
        conflict = true
        // A concurrent edit survives a removal. Both originals are kept before installing the result.
        return mine ?: theirs
    }

    private fun fields(base: JsonObject?, mine: JsonObject, theirs: JsonObject, kind: Kind): JsonObject {
        val out = linkedMapOf<String, JsonElement>()
        if (kind == Kind.MARK) grades(base, mine, theirs, out)
        if (kind == Kind.NOTES) reviews(base, mine, theirs, out)
        for (key in (mine.keys + theirs.keys)) {
            if (kind == Kind.MARK && (key == "got" || key == "missed")) continue
            if (kind == Kind.NOTES && (key == "reviews" || key == "reviewScope")) continue
            value(base?.get(key), mine[key], theirs[key], kind, key)?.let { out[key] = it }
        }
        return JsonObject(out)
    }

    /**
     * An attestation is indivisible. Joining a reviewer from one device to a decision from another
     * could approve a claim nobody checked. A contested unit reopens and SyncEngine keeps both files.
     * Older writers knew neither field. Only an explicit empty map or string clears a saved value.
     */
    private fun reviews(base: JsonObject?, mine: JsonObject, theirs: JsonObject, out: MutableMap<String, JsonElement>) {
        fun decision(b: JsonElement?, m: JsonElement?, t: JsonElement?): JsonElement? = when {
            m == t -> m
            m == b -> t
            t == b -> m
            else -> { conflict = true; null }
        }
        val before = base?.get("reviews") ?: JsonObject(emptyMap())
        val left = mine["reviews"] ?: before
        val right = theirs["reviews"] ?: before
        val oldScope = base?.get("reviewScope") ?: JsonPrimitive("")
        val scope = decision(oldScope, mine["reviewScope"] ?: oldScope, theirs["reviewScope"] ?: oldScope)
        if (scope == null) {
            // Neither scope can be assumed. Recover the two originals before asking for a fresh review.
            out["reviewScope"] = JsonPrimitive("")
            out["reviews"] = JsonObject(emptyMap())
            return
        }
        if ("reviewScope" in mine || "reviewScope" in theirs || base?.containsKey("reviewScope") == true) {
            out["reviewScope"] = scope
        }
        if ("reviews" !in mine && "reviews" !in theirs && base?.containsKey("reviews") != true) return
        if (before !is JsonObject || left !is JsonObject || right !is JsonObject) {
            // Preserve a future container verbatim. A conflict at this level reopens the whole ledger.
            out["reviews"] = decision(before, left, right) ?: JsonObject(emptyMap())
            return
        }
        val rows = linkedMapOf<String, JsonElement>()
        for (key in left.keys + right.keys) {
            decision(before[key], left[key], right[key])?.let { rows[key] = it }
        }
        out["reviews"] = JsonObject(rows)
    }

    private fun value(b: JsonElement?, m: JsonElement?, t: JsonElement?, kind: Kind, key: String): JsonElement? {
        if (m == t) return m
        if (m == b) return t
        if (t == b) return m
        if ((key == "updatedAt" && kind == Kind.BOOK) || (key == "at" && kind == Kind.MARK) || (key == "version" && kind == Kind.NOTES)) {
            val a = (m as? JsonPrimitive)?.longOrNull
            val c = (t as? JsonPrimitive)?.longOrNull
            if (a != null && c != null) return if (a > c) m else t
        }
        if (kind == Kind.BOOK && (key == "cardAliases" || key == "archetypes")) {
            fun names(x: JsonElement?) = (x as? JsonObject).orEmpty().entries.associateBy { guideNameKey(it.key) }
            val before = names(b)
            val left = names(m)
            val right = names(t)
            val out = linkedMapOf<String, JsonElement>()
            for (id in left.keys + right.keys) {
                val name = (left[id] ?: right[id])!!.key
                value(before[id]?.value, left[id]?.value, right[id]?.value, Kind.NAMES, name)?.let { out[name] = it }
            }
            return JsonObject(out)
        }
        if (listOfNotNull(b, m, t).all { it is JsonArray }) {
            val before = (b as? JsonArray).orEmpty()
            val left = (m as? JsonArray).orEmpty()
            val right = (t as? JsonArray).orEmpty()
            if ((kind == Kind.MARK && key == "ticks") || (kind == Kind.BOOK && key == "sources")) {
                return JsonArray((left + right).distinct().filter { it !in before || (it in left && it in right) })
            }
            val child = when {
                kind == Kind.BOOK && key == "chapters" -> Kind.CHAPTER
                kind == Kind.CHAPTER && key == "sections" -> Kind.SECTION
                kind == Kind.SECTION && key == "blocks" -> Kind.BLOCK
                kind == Kind.NOTES && key == "marks" -> Kind.MARK
                else -> null
            }
            if (child != null) return keyed(before, left, right, child) ?: competing(m, t)
        }
        if (m is JsonObject && t is JsonObject && (b == null || b is JsonObject)) {
            return fields(b as? JsonObject, m, t, Kind.OTHER)
        }
        return competing(m, t)
    }

    /** Merge each hand's grade once, so the same puzzle cannot become both right and wrong. */
    private fun grades(base: JsonObject?, mine: JsonObject, theirs: JsonObject, out: MutableMap<String, JsonElement>) {
        fun gradesOf(mark: JsonObject?) = buildMap {
            for (name in listOf("got", "missed")) {
                (mark?.get(name) as? JsonArray)?.forEach { put(it, JsonPrimitive(name)) }
            }
        }
        val a = gradesOf(base)
        val l = gradesOf(mine)
        val r = gradesOf(theirs)
        val grades = (l.keys + r.keys).groupBy { value(a[it], l[it], r[it], Kind.OTHER, "") }
        for (name in listOf("got", "missed")) grades[JsonPrimitive(name)]?.let { out[name] = JsonArray(it) }
    }

    /** Align siblings by id, never by position. A missing or duplicate id is unsafe to guess. */
    private fun keyed(base: List<JsonElement>, mine: List<JsonElement>, theirs: List<JsonElement>, kind: Kind): JsonArray? {
        fun keyed(items: List<JsonElement>): Map<String, JsonElement>? {
            val result = linkedMapOf<String, JsonElement>()
            for (item in items) {
                val obj = item as? JsonObject
                val id = if (kind == Kind.MARK) obj?.get("block").label()?.let { "block:$it" } ?: "unread:$item"
                    else obj?.get("id").label() ?: return null
                if (result.put(id, item) != null) return null
            }
            return result
        }
        val a = keyed(base) ?: return null
        val l = keyed(mine) ?: return null
        val r = keyed(theirs) ?: return null
        val found = linkedMapOf<String, JsonElement>()
        for (id in l.keys + r.keys) {
            val b = a[id]
            val m = l[id]
            val t = r[id]
            val result = when {
                m == t -> m
                m == b -> t
                t == b -> m
                m !is JsonObject || t !is JsonObject -> competing(m, t)
                kind == Kind.BLOCK && m["type"] != t["type"] -> competing(m, t)
                else -> fields(b as? JsonObject, m, t, kind)
            }
            if (result != null) found[id] = result
        }
        // Respect a reorder on one side. Insert each new sibling after its nearest surviving predecessor.
        val common = a.keys.intersect(l.keys).intersect(r.keys)
        val oldOrder = a.keys.filter { it in common }
        val left = l.keys.filter { it in common }
        val right = r.keys.filter { it in common }
        if (left != oldOrder && right != oldOrder && left != right && kind != Kind.MARK) conflict = true
        val useLeft = (left == oldOrder) == (right == oldOrder) || left != oldOrder
        val main = if (useLeft) l else r
        val other = if (useLeft) r else l
        val extra = mutableMapOf<String?, MutableList<JsonElement>>()
        var after: String? = null
        for (id in other.keys) {
            val e = found[id] ?: continue
            if (id in main) after = id else extra.getOrPut(after) { mutableListOf() }.add(e)
        }
        return JsonArray(buildList {
            addAll(extra[null].orEmpty())
            for (id in main.keys) {
                add(found[id] ?: continue)
                addAll(extra[id].orEmpty())
            }
        })
    }
}
