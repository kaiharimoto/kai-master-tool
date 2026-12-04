package com.kaiharimoto.neue.operator

/**
 * Whether Claude at your desk is acting now, as kai (`K.md` §2 law 7): set on the main thread around one operate call, read
 * where the app records who did something — a duel entry's provenance says `operator` while it is set. Main thread only.
 */
object OperatorActing {
    private var depth = 0

    val now: Boolean get() = depth > 0

    inline fun <T> asOperator(block: () -> T): T {
        enter()
        try {
            return block()
        } finally {
            leave()
        }
    }

    fun enter() { depth++ }

    fun leave() { if (depth > 0) depth-- }
}
