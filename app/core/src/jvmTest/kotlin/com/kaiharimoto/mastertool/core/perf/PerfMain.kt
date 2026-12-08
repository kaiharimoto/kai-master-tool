package com.kaiharimoto.mastertool.core.perf

/**
 * The performance measures run outside Gradle's test worker (its heap is 512 MB; the app's is a quarter of the machine's):
 * `java -Xmx4g -cp <jvmTest runtime classpath> com.kaiharimoto.mastertool.core.perf.PerfMain profile|trace|keys`. Each reads the
 * same switches as its test (`NEUE_PERF_ENGINE`, `NEUE_PERF_TRACE`, `NEUE_PERF_KEYS`, `NEUE_PERF_OUT`).
 */
object PerfMain {
    @JvmStatic
    fun main(args: Array<String>) {
        for (a in args) when (a) {
            "profile" -> EngineProfileTest().turnSearchOnTheReferenceTable()
            "trace" -> EngineTraceTest().physicsTrace()
            "keys" -> EngineProfileTest().theTwoKeysOnTheSameSearches()
            else -> error("unknown measure $a")
        }
    }
}
