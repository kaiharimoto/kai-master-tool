package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import kotlinx.serialization.json.JsonObject

/**
 * Injection between agents (Phase O, O.4d; `O.md` §14.12): **a task that read outside the app is tainted**, and every
 * knowledge write it makes waits for the person's Keep, marked "read from outside: <sources>" — never kept by the next run
 * or any automatic path. A proof may lift the mark, never the Keep. Taint travels: a task that reads a tainted task's
 * report is tainted by its sources. A report, a note or advice is words: one carrying a grant, a claim or a route changes
 * nothing, since grants and claims are only ever read from the spawn's own arguments and the person's settings.
 */
object Taint {
    /** Whether [tool] brings outside words in: the web, the community's lists, a video, a course's kept pages and replays. */
    fun readsOutside(tool: String): Boolean =
        tool in ToolTiers.OUTWARD || tool.startsWith("course_") || tool == "replay_library"

    /**
     * Reads of a deck's knowledge (the red team): while a tainted write waits for the person's Keep, a task that reads the
     * knowledge it went into takes on its sources — so a tainted write is never laundered through a clean reader.
     */
    val KNOWLEDGE_READS: Set<String> = setOf("playbook_read", "playbook_search", "memory_read", "brain_read", "brain_search", "recall")

    /** What the provider's own web search is said as: a task offered it is tainted from its start (it never reaches the app). */
    const val PROVIDER_WEB = "the provider's own web search"

    /**
     * Whether a tool the provider ran on its own side ([name] as the run saw it, `ToolSeen`) read outside the app: its web
     * search or fetch, or a command-line app's own web or shell. The app's own tools (`mcp__…`) are judged where they run.
     */
    fun providerReads(name: String): Boolean = !name.startsWith("mcp__") && name.lowercase() in PROVIDER_READS

    private val PROVIDER_READS = setOf("web_search", "web_fetch", "websearch", "webfetch", "command", "bash")

    /** The source as the review says it: the tool and what it was asked. */
    fun source(tool: String, input: JsonObject): String {
        val what = listOf("url", "query", "q", "name", "player", "card", "course_id", "id").firstNotNullOfOrNull { ToolArgs.string(input, it)?.trim()?.takeIf { s -> s.isNotEmpty() } }
        return if (what == null) tool else "$tool ${what.take(120)}"
    }

    /** [sources] joined, at most [MAX] kept, the rest counted. */
    fun words(sources: List<String>): String {
        val d = sources.distinct()
        return "read from outside: " + d.take(MAX).joinToString("; ") + if (d.size > MAX) "; and ${d.size - MAX} more" else ""
    }

    /** [now] with [more] added, distinct, bounded. */
    fun add(now: List<String>, more: List<String>): List<String> = (now + more).distinct().take(KEEP)

    private const val MAX = 4
    private const val KEEP = 40
}
