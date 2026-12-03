package com.kaiharimoto.mastertool.core.ai.report.book

/**
 * What B's margin shows beside each block (2026-12, `docs/guide/FORMAT.md` §1, §5 step 5): its number, its state and kai's
 * steer marks — a mode of the column, opened from the drafts chip. The Heavy Swarm fills it from its stores; the painters
 * only read it. Nothing here is stored in the book: [None] is every reader's until the swarm's feed exists.
 */
interface BookMargin {
    /** The margin beside block [blockId], or null for none. */
    fun of(blockId: String): Entry? = null

    /** True when the margin has anything to show: the mode is offered only then. */
    val present: Boolean get() = false

    /** One block's margin: its number as the swarm counts it ("3.2.4"), its [state], and the steer marks kai left on it. */
    data class Entry(val number: String, val state: State, val steers: List<String> = emptyList())

    /** Where a block stands: kept in the book, a draft waiting for kai, or written by code rather than by Ai. */
    enum class State { KEPT, DRAFT, CODE }

    /** No margin: the reader, the HTML and the PDF as they are. */
    data object None : BookMargin
}
