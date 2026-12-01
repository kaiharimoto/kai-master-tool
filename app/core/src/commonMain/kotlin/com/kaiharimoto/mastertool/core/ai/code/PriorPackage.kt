package com.kaiharimoto.mastertool.core.ai.code

import com.kaiharimoto.mastertool.core.duel.search.Prior
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.doubleOrNull

/**
 * W.4's `prior` package as a search's guess at the other seat's hidden cards (`W.md` §5.4): its answer, each card's chance of
 * being held, read into `Prior.Interaction` — only from a package admitted on this device for its exact file (the caller
 * passes [admitted]; a copy's record never counts), every card known and every chance in 0…1, at most [MOST] cards. Else
 * null, with why: a package not admitted here never feeds a search seat.
 */
object PriorPackage {
    const val MOST = 300

    data class Read(val prior: Prior.Interaction? = null, val why: String = "")

    fun read(answer: JsonElement?, admitted: Boolean, card: (String) -> Int?): Read {
        if (!admitted) return Read(why = "the package is not admitted on this device: a prior feeds a search seat only once admitted here")
        val o = answer as? JsonObject ?: return Read(why = "a prior answers each card's chance of being held")
        if (o.isEmpty()) return Read(why = "it names no card")
        if (o.size > MOST) return Read(why = "it names ${o.size} cards; a prior holds at most $MOST")
        val chance = LinkedHashMap<Int, Double>()
        for ((name, v) in o) {
            val p = (v as? JsonPrimitive)?.doubleOrNull ?: return Read(why = "$name's chance is not a number")
            if (!p.isFinite() || p !in 0.0..1.0) return Read(why = "$name's chance $p is not between 0 and 1")
            val code = card(name) ?: return Read(why = "no card is called $name")
            chance[code] = p
        }
        return Read(Prior.Interaction(chance))
    }
}
