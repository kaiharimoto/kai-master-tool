package com.kaiharimoto.neue.perf

import androidx.compose.runtime.snapshotFlow
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.DiagnosticSystem
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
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
 */
internal object SoakCrews {
    private val crews: Int = System.getProperty("neue.soak.crews")?.toIntOrNull()?.coerceIn(0, 50) ?: 0
    private val server: String? = System.getProperty("neue.soak.server")
        ?.takeIf { url -> runCatching { URI(url).let { it.scheme == "http" && it.host in setOf("127.0.0.1", "localhost") } }.getOrDefault(false) }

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
            withContext(Dispatchers.Main) {
                h.ai.startCrew(
                    "Soak crew $n: look the deck's cards up one by one and say what each does.",
                    RunProfile.preset(RunProfile.LOOK_ONLY).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 10).sanitised()),
                    by = "soak",
                )
            }
            DiagnosticLog.event("soak: crew $n started")
            // Its answer done: the panel's run ends when the root has answered (its 24 rounds, at the stand-in's pace).
            delay(3_000)
            val ended = withTimeoutOrNull(15 * 60_000L) { snapshotFlow { h.ai.running }.first { !it } } != null
            DiagnosticLog.event("soak: crew $n ${if (ended) "ended" else "did not end in 15 minutes"} · ${DiagnosticSystem.memory()}")
            delay(60_000)
            DiagnosticLog.event("soak: a minute after crew $n · ${DiagnosticSystem.memory()}")
        }
        DiagnosticLog.event("soak: every crew ended")
    }
}
