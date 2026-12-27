package com.kaiharimoto.mastertool.core.ai.crew

/**
 * A crew's working time, folded from its log (Phase O, O.2b; the review of its plan, A): the clock a minutes budget
 * counts. It runs while the root is answering or at least one task is working; it does not run while the app is closed,
 * while the crew is parked on the budget's question, or while a task waits on the person in the Questions tray. A crew
 * stopped at night and resumed in the morning has its night back.
 *
 * Never a separate counter: every span is read off entries — a task from [CrewEntry.STARTED] or [CrewEntry.RESUMED] to
 * [CrewEntry.ENDED] (or its stop mark); the root from [CrewEntry.ROOT_BUSY] to [CrewEntry.ROOT_IDLE]; a task's wait from
 * [CrewEntry.WAITING] to [CrewEntry.ANSWERED]; the crew parked from a budget question to its answer. A span left open
 * ends at [now] when the crew is [live], else at the log's last sign of life — any entry but the marks written when the
 * crew was opened again (a task marked stopped, a task resumed): every entry proves the app was running, and an open span
 * was open then. While a budgeted crew works the engine writes [CrewEntry.ALIVE] once a minute, so a long tool counts.
 */
object CrewClock {
    fun worked(entries: List<CrewEntry>, now: Long, live: Boolean): Long {
        if (entries.none(::leapt)) return counted(entries, now, live)
        // From each leap on, every time is told as the clock would have gone without it.
        var by = 0L
        val even = entries.mapIndexed { i, e ->
            if (i > 0 && leapt(e)) by += e.at - entries[i - 1].at
            e.copy(at = e.at - by)
        }
        return counted(even, now - by, live)
    }

    private fun counted(entries: List<CrewEntry>, now: Long, live: Boolean): Long {
        val working = ArrayList<LongRange>()
        val parked = ArrayList<LongRange>()
        val open = HashMap<String, Long>()
        val waitOpen = HashMap<String, Long>()
        val waits = HashMap<String, MutableList<LongRange>>()
        var parkOpen: Long? = null
        val spans = HashMap<String, MutableList<LongRange>>()
        fun span(id: String, from: Long, to: Long) {
            if (to > from) spans.getOrPut(id) { mutableListOf() } += from until to
        }
        fun waited(id: String, from: Long, to: Long) {
            if (to > from) waits.getOrPut(id) { mutableListOf() } += from until to
        }
        // The log's last sign of life so far: a mark made on reopening, with a span still open, means the app closed after it.
        var alive = 0L
        val root = CrewEntry.ROOT
        for (e in entries) {
            val closing = closes(e)
            when (e.kind) {
                CrewEntry.STARTED -> if (e.from !in open) open[e.from] = e.at
                CrewEntry.RESUMED -> {
                    open.remove(e.from)?.let { span(e.from, it, maxOf(it, alive)) }
                    waitOpen.remove(e.from)?.let { waited(e.from, it, maxOf(it, alive)) }
                    open[e.from] = e.at
                }
                // A stop mark made as the crew was opened again: the app closed after the last sign of life, not at the mark.
                CrewEntry.ENDED -> {
                    open.remove(e.from)?.let { span(e.from, it, if (closing) maxOf(it, alive) else e.at) }
                    waitOpen.remove(e.from)?.let { waited(e.from, it, if (closing) maxOf(it, alive) else e.at) }
                }
                CrewEntry.WAITING -> if (e.from !in waitOpen) waitOpen[e.from] = e.at
                CrewEntry.ANSWERED -> {
                    // The answer is written by the person or the app for the task named in [to].
                    val id = e.to.ifEmpty { e.from }
                    waitOpen.remove(id)?.let { waited(id, it, e.at) }
                }
                // The root counts as a task does: its turns, less the time it waits on its agents (agent_wait), whose own
                // time already counts — and whose waits on the person do not (the review of 81dc8074, 2).
                CrewEntry.ROOT_BUSY -> {
                    open.remove(root)?.let { span(root, it, maxOf(it, alive)) }
                    waitOpen.remove(root)?.let { waited(root, it, maxOf(it, alive)) }
                    open[root] = e.at
                }
                CrewEntry.ROOT_IDLE -> {
                    open.remove(root)?.let { span(root, it, if (closing) maxOf(it, alive) else e.at) }
                    waitOpen.remove(root)?.let { waited(root, it, if (closing) maxOf(it, alive) else e.at) }
                }
                CrewEntry.ROOT_WAITING -> if (root !in waitOpen) waitOpen[root] = e.at
                CrewEntry.ROOT_WOKE -> waitOpen.remove(root)?.let { waited(root, it, e.at) }
                CrewEntry.BUDGET -> when (e.state) {
                    CrewEntry.ASKED -> if (parkOpen == null) parkOpen = e.at
                    else -> parkOpen?.let { if (e.at > it) parked += it until (if (closing) maxOf(it, alive) else e.at); parkOpen = null }
                }
                else -> Unit
            }
            if (!closing && e.kind != CrewEntry.RESUMED) alive = maxOf(alive, e.at)
        }
        val end = if (live) now else alive
        open.forEach { (id, from) -> span(id, from, end) }
        parkOpen?.let { from -> if (end > from) parked += from until end }
        waitOpen.forEach { (id, from) -> waited(id, from, end) }
        // Each works in its spans less its waits — a task's on the person, the root's on its agents.
        spans.forEach { (id, xs) -> xs.forEach { s -> working += minus(listOf(s), waits[id].orEmpty()) } }
        return length(minus(union(working), union(parked)))
    }

    /** A mark written when the crew was opened again: it closes what the app left open, and is no sign of life. */
    fun closes(e: CrewEntry): Boolean = e.text == CLOSED || e.text == CLOSED_BEFORE ||
        (e.kind == CrewEntry.ENDED && e.state == CrewEntry.STOPPED)

    /**
     * A mark that the computer's clock went by more than time did since the entry before it, which is the last sign of life then:
     * it slept, or its clock was set. That much is taken off every time after it.
     */
    fun leapt(e: CrewEntry): Boolean = e.kind == CrewEntry.ALIVE && e.text == LEAPT

    /** The words of such a mark. */
    const val LEAPT = "The clock leapt: the computer slept, or its clock was set."

    /** How long without a look the computer was asleep, as the Lounge's door reads it ([CrewBudget.TICK_MS] is half of it). */
    const val LEAP_MS = 30_000L

    /** The words of a mark closing what the app left open: the root's turn, the budget's question. */
    const val CLOSED = "The app closed here."

    /** The words of a task cancelled as the crew was opened again, never begun: a mark, not a sign of life. */
    const val CLOSED_BEFORE = "The app closed before it began."

    private fun union(xs: List<LongRange>): List<LongRange> {
        val sorted = xs.filter { !it.isEmpty() }.sortedBy { it.first }
        val out = ArrayList<LongRange>()
        for (r in sorted) {
            val last = out.lastOrNull()
            if (last != null && r.first <= last.last + 1) out[out.size - 1] = last.first..maxOf(last.last, r.last) else out += r
        }
        return out
    }

    private fun minus(xs: List<LongRange>, cut: List<LongRange>): List<LongRange> {
        var cur = xs
        for (c in union(cut)) {
            cur = cur.flatMap { r ->
                if (c.last < r.first || c.first > r.last) listOf(r)
                else listOfNotNull(
                    (r.first until c.first).takeIf { !it.isEmpty() },
                    ((c.last + 1)..r.last).takeIf { !it.isEmpty() },
                )
            }
        }
        return cur
    }

    private fun length(xs: List<LongRange>): Long = union(xs).sumOf { it.last - it.first + 1 }
}
