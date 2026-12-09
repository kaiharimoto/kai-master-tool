package com.kaiharimoto.neue.perf

import androidx.compose.runtime.snapshotFlow
import com.kaiharimoto.mastertool.core.perf.RestGiveBackPlan
import com.kaiharimoto.mastertool.core.perf.RestGiveBackPlan.Flags
import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.DiagnosticSystem
import com.sun.management.HotSpotDiagnosticMXBean
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull
import java.lang.management.ManagementFactory

/**
 * The JVM gives memory back while the app rests (`docs/PERFORMANCE.md` §2.2j; [RestGiveBackPlan] says what and why). Once
 * Ambient has rested for [RestGiveBackPlan.HOLD_MS] it sets a periodic collection and lower free ratios through the running
 * JVM's own `HotSpotDiagnosticMXBean`, and on the next input it puts back what the JVM started with. G1 alone: another
 * collector is left as it is.
 *
 * On by default (kai, 2026-12-09): the person's `restGiveBack` preference (Settings › Diagnostics, this device's own) turns
 * it off, and turning it off at rest puts back what the JVM started with at once. A soak may decide it for a whole run with
 * `-Dneue.restGiveBack=true|false` (its `"giveBack"`), over the preference.
 */
internal object RestGiveBack {
    /** A soak's decision for the whole run, over the preference; null, the preference decides. */
    val forced: Boolean? = System.getProperty("neue.restGiveBack")?.toBooleanStrictOrNull()

    /** Runs for the app's life, following [wanted] (the preference) unless [forced]. */
    suspend fun run(wanted: () -> Boolean) {
        val bean = runCatching { ManagementFactory.getPlatformMXBean(HotSpotDiagnosticMXBean::class.java) }.getOrNull()
        val g1 = runCatching { ManagementFactory.getGarbageCollectorMXBeans().any { it.name.startsWith("G1") } }.getOrDefault(false)
        if (bean == null || !g1) {
            DiagnosticLog.event("rest give-back: not here (${if (bean == null) "no diagnostic bean" else "the collector is not G1"})")
            return
        }
        val started = read(bean)
        var refused = false
        snapshotFlow { forced ?: wanted() }.distinctUntilChanged().collectLatest { on ->
            if (refused) return@collectLatest
            if (!on) {
                DiagnosticLog.event("rest give-back: off (${if (forced != null) "-Dneue.restGiveBack=false" else "Settings › Diagnostics"})")
                return@collectLatest
            }
            DiagnosticLog.event("rest give-back: on, ${RestGiveBackPlan.HOLD_MS / 60_000} min into a rest (as started: ${RestGiveBackPlan.words(started)})")
            if (!rests(bean, started)) refused = true
        }
    }

    /**
     * Gives memory back at each rest and takes the started settings again on waking, until the JVM refuses a setting (false)
     * or it is cancelled; cancelled at rest, it puts back what the JVM started with before it ends.
     */
    private suspend fun rests(bean: HotSpotDiagnosticMXBean, started: Flags): Boolean {
        var atRest = false
        try {
            // not ambient: it waits on Ambient's rest and wake and asks for no frame; the JVM's settings follow them
            while (true) {
                snapshotFlow { Ambient.awake }.first { !it }
                // A rest held this long, not a glance at another window.
                val woke = withTimeoutOrNull(RestGiveBackPlan.HOLD_MS) { snapshotFlow { Ambient.awake }.first { it } }
                if (woke != null) continue
                if (!set(bean, started, RestGiveBackPlan.AT_REST)) return false
                atRest = true
                DiagnosticLog.event("rest give-back: at rest, ${RestGiveBackPlan.words(RestGiveBackPlan.AT_REST)} · ${DiagnosticSystem.memory()}")
                snapshotFlow { Ambient.awake }.first { it }
                atRest = false
                if (!set(bean, RestGiveBackPlan.AT_REST, started)) return false
                DiagnosticLog.event("rest give-back: awake, as started · ${DiagnosticSystem.memory()}")
            }
        } finally {
            // Turned off at rest: the JVM's own settings again now, not at the next wake.
            if (atRest && set(bean, RestGiveBackPlan.AT_REST, started)) {
                DiagnosticLog.event("rest give-back: turned off at rest, as started · ${DiagnosticSystem.memory()}")
            }
        }
    }

    /** The JVM's settings as it started, or JDK 21's defaults where one cannot be read. */
    internal fun read(bean: HotSpotDiagnosticMXBean): Flags {
        fun option(name: String): String? = runCatching { bean.getVMOption(name).value }.getOrNull()
        val d = RestGiveBackPlan.JDK_DEFAULTS
        return Flags(
            minFree = option(RestGiveBackPlan.MIN_FREE)?.toIntOrNull() ?: d.minFree,
            maxFree = option(RestGiveBackPlan.MAX_FREE)?.toIntOrNull() ?: d.maxFree,
            periodicMs = option(RestGiveBackPlan.PERIODIC)?.toLongOrNull() ?: d.periodicMs,
        )
    }

    /** Sets [to] over [from], in the order the JVM accepts; false, and said, when it refuses one (and the rest is not tried). */
    internal fun set(bean: HotSpotDiagnosticMXBean, from: Flags, to: Flags): Boolean {
        for ((name, value) in RestGiveBackPlan.steps(from, to)) {
            val refused = runCatching { bean.setVMOption(name, value) }.exceptionOrNull()
            if (refused != null) {
                DiagnosticLog.event("rest give-back: off, the JVM refused $name=$value (${refused.message ?: refused::class.simpleName})")
                return false
            }
        }
        return true
    }
}
