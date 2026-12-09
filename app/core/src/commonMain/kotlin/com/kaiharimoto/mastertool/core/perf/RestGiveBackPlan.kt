package com.kaiharimoto.mastertool.core.perf

/**
 * What the desktop app tells its JVM at rest, so it gives memory back (`docs/PERFORMANCE.md` §2.2j), and in what order.
 *
 * G1 keeps the heap it grew to: a collection hands committed heap back only when more than `MaxHeapFreeRatio` of it is
 * free afterwards, 70 % unless set, so it keeps up to about 3.3 times the live set however often it collects. And Java
 * objects that hold native drawing memory let it go only when they are collected, which G1 does not do at rest. The crew
 * soaks measured both (48077019605, 48089193633): a live set of 80 MB under 256–294 MB of committed heap, and up to 88 MB
 * of native memory freed by one collection after the last crew.
 *
 * At rest, a periodic collection ([Flags.periodicMs]) frees that native memory, and lower free ratios let the heap shrink
 * to about 1.4 times the live set. On waking the settings go back to what the JVM started with. All three are `manageable`
 * flags, set by the running JVM's own `HotSpotDiagnosticMXBean`; nothing in the launcher changes.
 */
object RestGiveBackPlan {
    /** The three settings, as the JVM names them; [periodicMs] 0 is no periodic collection (the JVM's default). */
    data class Flags(val minFree: Int, val maxFree: Int, val periodicMs: Long)

    /** At rest: a collection every five minutes with nothing else collecting, and the heap kept 10–30 % free. */
    val AT_REST = Flags(minFree = 10, maxFree = 30, periodicMs = 300_000L)

    /** The JVM's own defaults on JDK 21 (`-XX:+PrintFlagsFinal`), for a start that could not read them. */
    val JDK_DEFAULTS = Flags(minFree = 40, maxFree = 70, periodicMs = 0L)

    /** Rest must last this long before memory is given back, so a glance at another window does not flip the settings. */
    const val HOLD_MS = 120_000L

    const val MIN_FREE = "MinHeapFreeRatio"
    const val MAX_FREE = "MaxHeapFreeRatio"
    const val PERIODIC = "G1PeriodicGCInterval"

    /**
     * The options to set, in order, to go from [from] to [to]. The JVM refuses a `MinHeapFreeRatio` above the
     * `MaxHeapFreeRatio` in force (and the other way round), so the ratios are set in the order that keeps them apart at
     * every step: the lower bound first when it stays under the old upper one, else the upper bound first.
     */
    fun steps(from: Flags, to: Flags): List<Pair<String, String>> {
        require(to.minFree <= to.maxFree) { "MinHeapFreeRatio ${to.minFree} is above MaxHeapFreeRatio ${to.maxFree}" }
        val ratios = if (to.minFree <= from.maxFree) {
            listOf(MIN_FREE to to.minFree, MAX_FREE to to.maxFree)
        } else {
            listOf(MAX_FREE to to.maxFree, MIN_FREE to to.minFree)
        }
        return ratios.map { (name, value) -> name to value.toString() } + (PERIODIC to to.periodicMs.toString())
    }

    /** The words the log says for a set of settings. */
    fun words(f: Flags): String =
        "heap kept ${f.minFree}–${f.maxFree} % free, " +
            if (f.periodicMs > 0) "a collection every ${f.periodicMs / 60_000.0} min with none other" else "no periodic collection"
}
