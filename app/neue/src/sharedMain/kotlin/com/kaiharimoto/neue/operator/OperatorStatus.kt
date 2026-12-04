package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.operator.Unattended
import com.kaiharimoto.mastertool.core.ai.crew.RoutePrefs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.platform.DiagnosticSystem
import com.kaiharimoto.neue.platform.Platform
import kotlinx.serialization.json.Json

/**
 * desk_status's live part (`K.md` §3): what the app holds in memory now. Connections by provider, label, model and effort
 * alone (law 5: a connection holds no key — keys are `SecretStore`'s — and its address is left out too, since a person may
 * write one with a password in it).
 */
object OperatorStatus {
    private val json = Json { encodeDefaults = false }

    fun live(h: NeueHolders): String = buildString {
        val p = h.neue.prefs
        appendLine("App: Neue Master Tool ${Platform.version} on ${Platform.os.name.lowercase()} (${System.getProperty("os.name")} ${System.getProperty("os.version")})")
        appendLine("Running for: ${minutes(System.currentTimeMillis() - h.bornAt)} · ${DiagnosticSystem.memory()}${DiagnosticSystem.process()}")
        appendLine("Data folder: ${Platform.dataDir.absolutePath}")
        // K.2b: how the last update ended, as the update script and the new build wrote it (operator/update.log).
        val update = runCatching { OperatorUnattended.updateLog(Platform.dataDir).takeIf { it.isFile }?.readText() }.getOrNull()
        appendLine("Last update: ${Unattended.last(update)?.line ?: "none by Claude"} · Keep Neue running: ${if (p.operator.keepRunning) "on" else "off"}")
        appendLine("Page in view: ${h.neue.page.title}${if (h.neue.menu != null) " · a menu is open" else ""}${if (h.neue.aiSetup) " · Ai's setup is open" else ""}")
        appendLine()
        val ai = p.ai
        appendLine("Ai: ${if (ai.enabled) "on" else "off"}, named ${ai.name}, effort ${ai.effort.ifBlank { "default" }}")
        if (ai.connections.isEmpty()) appendLine("Connections: none")
        ai.connections.forEach { c ->
            val panel = if (c.id == ai.active) " ← the panel's" else ""
            appendLine("- ${c.id}: ${c.provider} · ${c.label.ifBlank { "(no label)" }} · model ${c.model.ifBlank { "the provider's default" }}$panel")
        }
        appendLine("Agents' routes: ${json.encodeToString(RoutePrefs.serializer(), ai.routes)}")
        appendLine()
        val crews = runCatching { h.ai.crews.shown.toMap() }.getOrDefault(emptyMap())
        val live = crews.filterValues { it.active.isNotEmpty() || it.asking != null }
        if (live.isEmpty()) appendLine("Crews running now: none")
        live.forEach { (conversation, s) ->
            appendLine("Crew $conversation: ${s.active.size} at work${s.asking?.let { "; its budget asks: $it" } ?: ""}${s.limit?.let { "; $it" } ?: ""}")
            s.active.forEach { t -> appendLine("  - ${t.id} (${t.role}) ${t.state.word} · ${t.lane}${t.model.takeIf { it.isNotBlank() }?.let { " · $it" } ?: ""}${t.waitingOn?.let { " · asks: $it" } ?: ""}${t.progress.takeIf { it.isNotBlank() }?.let { " · $it" } ?: ""}") }
        }
        appendLine("Heavy Swarm: ${if (ai.heavySwarm) "on" else "off"}${if (h.swarmStarted) ", its holder running" else ""}")
        appendLine("Lounge: ${if (h.lounge.open) "open" else "closed"} · the tunnel ${if (h.tunnel.isRunning) "runs for ${h.tunnel.wanting.joinToString()}" else "is not running"}")
    }

    private fun minutes(ms: Long): String {
        val m = ms / 60_000
        return if (m < 60) "$m min" else "${m / 60} h ${m % 60} min"
    }
}
