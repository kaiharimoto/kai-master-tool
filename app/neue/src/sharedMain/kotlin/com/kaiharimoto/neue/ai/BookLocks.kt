package com.kaiharimoto.neue.ai

import java.util.concurrent.ConcurrentHashMap

/**
 * One writer at a time for a deck's guide book (Phase X, the X.3 review): `reader_guide`'s chapter writes and Heavy Swarm's
 * two chapters each read the book, change it and write it back, and two at once would lose one's change. Each takes the
 * deck's lock around its read and write.
 */
object BookLocks {
    private val locks = ConcurrentHashMap<String, Any>()

    fun <T> with(deck: String, block: () -> T): T = synchronized(locks.getOrPut(deck) { Any() }) { block() }
}
