package com.kaiharimoto.mastertool.core.sync

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * Two edits to one JSON document merged key by key (1.0.68): a key only one side changed keeps that
 * side's value, a key both changed goes to the newer, and keys are compared one level down where both
 * hold objects — so the theme changed on the laptop and a card list made on the phone are both kept. A list of things with
 * ids (Prep's games and events, the lists of cards) is one by one as well, so what each device added is kept (B143).
 */
object JsonMerge {
    fun threeWay(base: JsonObject?, local: JsonObject, remote: JsonObject, localNewer: Boolean, depth: Int = 2): JsonObject {
        val keys = (local.keys + remote.keys + base?.keys.orEmpty()).toList().distinct()
        val out = LinkedHashMap<String, JsonElement>()
        keys.forEach { k ->
            val b = base?.get(k)
            val l = local[k]
            val r = remote[k]
            val v = when {
                l == r -> l
                l == b -> r
                r == b -> l
                depth > 1 && l is JsonObject && r is JsonObject -> threeWay(b as? JsonObject, l, r, localNewer, depth - 1)
                l is JsonArray && r is JsonArray -> byId((b as? JsonArray).orEmpty(), l, r, localNewer, depth) ?: if (localNewer) l else r
                else -> if (localNewer) l else r
            }
            if (v != null) out[k] = v
        }
        return JsonObject(out)
    }

    /**
     * What two edits both came from, of the contents both were made of ([ancestors], the newest first where it is known). They may be of
     * two lines, neither of which held the other's, so it is told thing by thing: where a side has what one of them had, that side
     * has not touched it since, and the first such is where it stood (B901). To lack a thing is to have it so too, but for one of a
     * list of things with ids: an id does not come again by itself, and what any of them held was in both.
     */
    fun shared(ancestors: List<JsonObject>, ours: JsonObject, theirs: JsonObject, depth: Int = 2): JsonObject {
        val out = LinkedHashMap<String, JsonElement>()
        for (k in ancestors.flatMap { it.keys }.distinct()) stood(ancestors.map { it[k] }, ours[k], theirs[k], depth)?.let { out[k] = it }
        return JsonObject(out)
    }

    /** Where one thing stood in what both came from, of what it was in each of [held]. */
    private fun stood(held: List<JsonElement?>, ours: JsonElement?, theirs: JsonElement?, depth: Int): JsonElement? {
        if (depth > 1 && ours is JsonObject && theirs is JsonObject) return shared(held.filterIsInstance<JsonObject>(), ours, theirs, depth - 1)
        val os = (ours as? JsonArray)?.let(::ids)
        val ts = (theirs as? JsonArray)?.let(::ids)
        if (os != null && ts != null) {
            // A list of things with ids, each by its own.
            val lists = held.filterIsInstance<JsonArray>().mapNotNull(::ids)
            return JsonArray(held.filterIsInstance<JsonArray>().filter { ids(it) != null }.flatten().map { idOf(it)!! }.distinct()
                .mapNotNull { id -> stood(lists.mapNotNull { it[id] }, os[id], ts[id], depth) })
        }
        return held.firstOrNull { it == ours || it == theirs } ?: held.firstOrNull()
    }

    private fun idOf(one: JsonElement): String? = ((one as? JsonObject)?.get("id") as? JsonPrimitive)?.takeIf { it.isString }?.content

    /** The things of a list by their ids; null where one is no object with an id of its own, and the list is one value. */
    private fun ids(of: List<JsonElement>): Map<String, JsonObject>? {
        val out = HashMap<String, JsonObject>()
        for (one in of) if (out.put(idOf(one) ?: return null, one as JsonObject) != null) return null
        return out
    }

    /**
     * Two lists of things with ids made one: what either added is there, what one took out and the other left alone is not, and
     * an edit beats a deletion. In the newer's order, each of the other's after what it followed there.
     */
    private fun byId(base: List<JsonElement>, local: JsonArray, remote: JsonArray, localNewer: Boolean, depth: Int): JsonArray? {
        val ls = ids(local) ?: return null
        val rs = ids(remote) ?: return null
        // What cannot be told by its id was there for neither: nothing is taken for deleted.
        val bs = ids(base).orEmpty()
        val (first, second) = if (localNewer) local to remote else remote to local
        val order = first.mapTo(ArrayList()) { idOf(it)!! }
        var after = 0
        for (id in second.map { idOf(it)!! }) {
            val at = order.indexOf(id)
            if (at >= 0) after = at + 1 else order.add(after++, id)
        }
        return JsonArray(order.mapNotNull { id ->
            val b = bs[id]
            val l = ls[id]
            val r = rs[id]
            when {
                l == null || r == null -> (l ?: r).takeIf { it != b }
                l == r || r == b -> l
                l == b -> r
                depth > 1 -> threeWay(b, l, r, localNewer, depth - 1)
                else -> if (localNewer) l else r
            }
        })
    }
}
