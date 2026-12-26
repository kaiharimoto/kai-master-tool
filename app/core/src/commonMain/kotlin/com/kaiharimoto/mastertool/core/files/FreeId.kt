package com.kaiharimoto.mastertool.core.files

/** The id of something kept under its moment, where two may be kept in one millisecond (B1269). */
object FreeId {
    /** [id] of [now]; where [taken] says that something has it already, of the next moment that is free. */
    inline fun at(now: Long, taken: (String) -> Boolean, id: (Long) -> String): String {
        var moment = now
        while (true) {
            val own = id(moment++)
            if (!taken(own)) return own
        }
    }
}
