package com.kaiharimoto.mastertool.core.ai.remote

/**
 * A listener's connections at once (the red team on 680dbe9c): at most [most], each listener its own (the LAN's and the
 * door end's never share). A connection is **unproved** until its handshake ends on a pinned certificate. When every slot is
 * taken, a new connection takes the place of the oldest unproved one — so connections that never finish a handshake cannot
 * hold the door shut against a pinned phone — and is refused only when every slot holds a proved phone. Pure, not thread-safe:
 * the caller holds a lock.
 */
class Slots<T>(val most: Int) {
    private val unproved = ArrayDeque<T>()
    private val proved = LinkedHashSet<T>()

    sealed interface Admit<out T> {
        /** Let in; [evicted] is the unproved connection it took the place of, to close. */
        data class In<T>(val evicted: T?) : Admit<T>

        data object Refused : Admit<Nothing>
    }

    val size: Int get() = unproved.size + proved.size

    fun admit(c: T): Admit<T> {
        if (size < most) {
            unproved.addLast(c)
            return Admit.In(null)
        }
        val evicted = unproved.removeFirstOrNull() ?: return Admit.Refused
        unproved.addLast(c)
        return Admit.In(evicted)
    }

    /** [c]'s handshake ended on a pinned certificate: no newcomer takes its place now. */
    fun proved(c: T) {
        if (unproved.remove(c)) proved.add(c)
    }

    fun isProved(c: T): Boolean = c in proved

    fun ended(c: T) {
        unproved.remove(c)
        proved.remove(c)
    }
}
