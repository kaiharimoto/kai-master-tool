package com.kaiharimoto.neue.perf

import androidx.compose.runtime.snapshotFlow
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.DiagnosticSystem
import com.kaiharimoto.neue.platform.WindowFrames
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import java.lang.management.ManagementFactory
import java.net.URI

/**
 * A soak's crews (`docs/PERFORMANCE.md` §2.2d; memory-soak.yml's `crews`), measuring only, as `-Dneue.ambient=always` is.
 * kai's PC: private bytes rose 70–90 MB with each crew of Ai, Chessy docked on the Builder, nobody at the desk. With
 * `-Dneue.soak.crews=N` and `-Dneue.soak.server=http://127.0.0.1:<port>/v1` among the launcher's options, the desktop app sets
 * itself up as kai's is at night (Ai on, Chessy as the persona, the panel docked on the Builder, one OpenAI-compatible
 * connection to that server) and runs N crews one after another, each the panel's own crew as Claude at your desk starts one
 * (`AiState.startCrew`), a minute apart; each end is said in the log, so the soak reads private bytes and the minute line
 * between crews. The server is a stand-in that streams as DeepSeek's does (`tools/perf/fake_deepseek.py`).
 *
 * Off in every shipped start: both options are needed, and a server anywhere but this machine (127.0.0.1, localhost) is
 * refused, so nothing it sets up can send a word off the computer.
 *
 * A crew is counted as a crew (`docs/PERFORMANCE.md` §2.2j): since the supervisor cues a root on when it runs out of rounds
 * (`CrewCarryOn`), one crew is several runs of the panel, its legs, and `AiState.startCrew` refuses while one is under way.
 * So a crew is over when its crew is (`CrewSnapshot.over`, or a limit), each leg and each crew is said with the crew's id,
 * and a refused start is said and waited out. With `-Dneue.soak.gc=true` (the soak's own, never a shipped start) one full
 * collection follows each crew's minute-after line and the rest at the end, so the minute line's heap after the last
 * collection is the live set. With `-XX:NativeMemoryTracking=summary` in the soak's `.cfg`, each of those points says "soak:
 * NMT read here" and holds still while the runner's jcmd reads NMT's summary: the JVM's own native memory by kind. With
 * `-Dneue.soak.wake=true` the rest is read, then the app is woken as if someone came back, and one more crew runs: the first
 * minute's drawing and collections are said, which is what giving memory back at rest could cost (`RestGiveBack`).
 */
internal object SoakCrews {
    private val crews: Int = System.getProperty("neue.soak.crews")?.toIntOrNull()?.coerceIn(0, 50) ?: 0
    private val server: String? = System.getProperty("neue.soak.server")
        ?.takeIf { url -> runCatching { URI(url).let { it.scheme == "http" && it.host in setOf("127.0.0.1", "localhost") } }.getOrDefault(false) }

    private val gc: Boolean = System.getProperty("neue.soak.gc") == "true"

    /** After the rest, input as if someone came back, and one more crew: the first minute's drawing and collections said. */
    private val wake: Boolean = System.getProperty("neue.soak.wake") == "true"

    /** Native Memory Tracking is on in this JVM (the soak's `.cfg` alone turns it on). */
    private val nmt: Boolean = runCatching {
        ManagementFactory.getRuntimeMXBean().inputArguments.any { it.startsWith("-XX:NativeMemoryTracking=") && !it.endsWith("=off") }
    }.getOrDefault(false)

    /** Whether this start was asked to run a soak's crews. */
    val asked: Boolean get() = crews > 0 && server != null

    suspend fun run(h: NeueHolders) {
        if (!asked) return
        DiagnosticLog.event("soak: $crews crews against $server, Chessy docked on the Builder")
        snapshotFlow { h.neue.ready }.first { it }
        withContext(Dispatchers.Main) {
            val connection = AiConnection("soak", "compatible", model = "deepseek-chat", baseUrl = server)
            h.neue.update {
                it.copy(
                    start = it.start.copy(seen = Platform.version),
                    // kai's PC has seen Chessy's takeover: unseen, the fifth crew's reply started it, and with nobody to answer
                    // its question it held 270 MB and drew all night (the crew soak 47980790413).
                    ai = it.ai.copy(
                        enabled = true, persona = AiPrefs.PERSONA_CHESSY, connections = listOf(connection), active = connection.id, panelOpen = true,
                        takeover = AiPrefs.TAKEOVER_SEEN,
                    ),
                )
            }
            h.neue.startSteps = emptyList()
            h.neue.page = Page.BUILDER
        }
        // The pool and the art settle before the first crew: their memory is not a crew's.
        delay(60_000)
        DiagnosticLog.event("soak: settled")
        // not ambient: the soak's crews one after another, only under -Dneue.soak.crews; it draws nothing and ends with them
        for (n in 1..crews) {
            val id = start(h, n) ?: continue
            DiagnosticLog.event("soak: crew $n started · crew $id")
            // Its legs: each ends with the panel's run, and the supervisor may cue the root on at once (CrewCarryOn).
            var leg = 0
            // not ambient: a soak crew's legs, one panel run each, only under -Dneue.soak.crews; it ends with the crew
            while (true) {
                delay(3_000)
                val ended = withTimeoutOrNull(15 * 60_000L) { snapshotFlow { h.ai.running }.first { !it } } != null
                leg++
                // The cue comes at the root's answer: the next leg is under way within moments, or the crew is over.
                withTimeoutOrNull(20_000) { snapshotFlow { h.ai.running || over(h, id) }.first { it } }
                val goesOn = ended && h.ai.running && !over(h, id) && leg < LEGS_MOST
                if (goesOn) {
                    DiagnosticLog.event("soak: crew $n leg $leg ended · crew $id · ${DiagnosticSystem.memory()}")
                    continue
                }
                val how = when {
                    !ended -> "did not end in 15 minutes"
                    over(h, id) -> "ended"
                    else -> "ended (its crew not over, nothing under way)"
                }
                DiagnosticLog.event("soak: crew $n $how · crew $id, $leg ${if (leg == 1) "leg" else "legs"} · ${DiagnosticSystem.memory()} · ${collector()}")
                break
            }
            delay(60_000)
            DiagnosticLog.event("soak: a minute after crew $n · crew $id · ${DiagnosticSystem.memory()} · ${collector()}")
            measure("after crew $n")
        }
        DiagnosticLog.event("soak: every crew ended")
        if (gc || wake) {
            // The rest: what stays with nothing to do, read again once it has stood a while.
            delay(REST_MS)
            DiagnosticLog.event("soak: at rest, ${REST_MS / 60_000} minutes after the last crew · ${DiagnosticSystem.memory()} · ${collector()}")
            measure("at rest")
        }
        if (wake) woken(h, crews + 1)
    }

    /**
     * Someone comes back: input, and a crew to work on, as after a night. What the first minute costs is said: its frames'
     * drawing (WindowFrames: Compose's own work and the recording, not the GPU's) and the collections in it, which a heap given
     * back at rest has to grow again through (docs/PERFORMANCE.md §2.2j).
     */
    private suspend fun woken(h: NeueHolders, n: Int) {
        withContext(Dispatchers.Main) { Ambient.input() }
        val since = System.nanoTime()
        val before = collections()
        DiagnosticLog.event("soak: woken · ${DiagnosticSystem.memory()} · ${collector()}")
        val id = start(h, n)
        if (id != null) DiagnosticLog.event("soak: crew $n started, awake · crew $id")
        delay(60_000)
        val after = collections()
        val drawn = WindowFrames.drawingSince(since)?.let {
            "drawing: ${it.frames} frames, median ${"%.1f".format(it.medianMs)} ms, p95 ${"%.1f".format(it.p95Ms)} ms, worst ${"%.1f".format(it.worstMs)} ms"
        } ?: "drawing: no frames"
        DiagnosticLog.event(
            "soak: a minute after waking · ${DiagnosticSystem.memory()} · $drawn · " +
                "in that minute ${after.first - before.first} collections, ${after.second - before.second} ms",
        )
        withTimeoutOrNull(15 * 60_000L) { snapshotFlow { h.ai.running }.first { !it } }
        DiagnosticLog.event("soak: the awake crew's run ended · ${DiagnosticSystem.memory()} · ${collector()}")
    }

    /** Every collector's collections and their time so far, the JVM's own count. */
    private fun collections(): Pair<Long, Long> = runCatching {
        ManagementFactory.getGarbageCollectorMXBeans().fold(0L to 0L) { (n, ms), b ->
            (n + b.collectionCount.coerceAtLeast(0)) to (ms + b.collectionTime.coerceAtLeast(0))
        }
    }.getOrDefault(0L to 0L)

    /** The collectors in words: each one's collections and time so far. */
    private fun collector(): String = runCatching {
        "the collector: " + ManagementFactory.getGarbageCollectorMXBeans().joinToString(", ") {
            "${it.name} ${it.collectionCount} (${it.collectionTime} ms)"
        }
    }.getOrDefault("the collector: unread")

    /** Starts crew [n], waiting out a run under way (startCrew refuses one); its conversation, or null when it never started. */
    private suspend fun start(h: NeueHolders, n: Int): String? {
        // not ambient: a soak crew's start, tried three times while a run is under way, only under -Dneue.soak.crews
        repeat(3) { attempt ->
            val id = withContext(Dispatchers.Main) {
                h.ai.startCrew(
                    "Soak crew $n: look the deck's cards up one by one and say what each does.",
                    RunProfile.preset(RunProfile.LOOK_ONLY).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 10).sanitised()),
                    by = "soak",
                )
            }
            if (id != null) return id
            DiagnosticLog.event("soak: crew $n refused (try ${attempt + 1}): the panel's run is under way, so it waits for it to end")
            withTimeoutOrNull(15 * 60_000L) { snapshotFlow { h.ai.running }.first { !it } }
            delay(5_000)
        }
        DiagnosticLog.event("soak: crew $n never started")
        return null
    }

    /** The crew in [conversation] is over: finished, stopped, or at a limit (as `Crews.tellEnds` says its end). */
    private fun over(h: NeueHolders, conversation: String): Boolean =
        h.ai.crews.shown[conversation]?.let { it.over || it.limit != null } == true

    /**
     * With `-Dneue.soak.gc=true`, one full collection and then the minute line, whose heap after the last collection is then
     * the live set; and NMT's summary when the soak's `.cfg` turned it on. Measuring only.
     */
    private suspend fun measure(at: String) {
        if (gc) {
            withContext(Dispatchers.Default) { System.gc() }
            DiagnosticLog.event("soak: the live set $at, after a full collection · ${DiagnosticSystem.memory()}")
        }
        if (nmt) {
            // The packaged runtime's DiagnosticCommand bean offers JFR.configure alone (its jlink'd modules; measured
            // 2026-12-08), so NMT is read from outside by the runner's own jcmd: this line asks, and the app holds still.
            DiagnosticLog.event("soak: NMT read here, $at")
            delay(NMT_HOLD_MS)
        }
    }

    /** At most this many legs a crew: CrewCarryOn's own ceiling is 40 cues. */
    private const val LEGS_MOST = 41

    /** How long the app holds still after asking for NMT, for the runner's jcmd to read it. */
    private const val NMT_HOLD_MS = 15_000L

    /** How long the soak lets the app stand after its last crew before reading the rest. */
    private const val REST_MS = 10 * 60_000L

}
