package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.cli.CliNames
import com.kaiharimoto.mastertool.core.ai.web.OneLine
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
     * knowledge it went into takes on its sources, whichever conversation wrote it ([KnowledgeReach]) — so a tainted write is
     * never laundered through a clean reader.
     */
    val KNOWLEDGE_READS: Set<String> = setOf("playbook_read", "playbook_search", "memory_read", "brain_read", "brain_search", "recall", "reader_guide")

    /** What the provider's own web search is said as: a task offered it is tainted from its start (it never reaches the app). */
    const val PROVIDER_WEB = "the provider's own web search"

    /**
     * A record of a conversation's outside reads that could not be read is tainted for every reader (the review of G2, C(c)):
     * what it held is not known. Where a conversation began is another value ([Unwatched]), read by Claude at the desk alone.
     */
    const val UNREADABLE = "unknown: its record of outside reads could not be read"

    /** The same of [conversation]'s record of writes that wait for a Keep: what waits in what was read is not known. */
    fun unreadableWaiting(conversation: String): String =
        "unknown: the record of what waits for a Keep in the conversation ${OneLine.of(conversation, 60)} could not be read"

    /**
     * Whether a tool the provider ran on its own side ([name] as the run saw it, `ToolSeen`) read outside the app. Fails closed
     * (the review of S5): every such tool is a read from outside — its web search or fetch, a command-line app's shell, another
     * MCP server's tool, one a newer provider adds — but the few that only keep the model's own notes ([PROVIDER_LOCAL]). The
     * app's own tools (`mcp__neue__…`, [CliNames.CLAUDE_PREFIX]) are judged where they run; another server's never are.
     */
    fun providerReads(name: String): Boolean = !name.startsWith(CliNames.CLAUDE_PREFIX) && name.trim().lowercase() !in PROVIDER_LOCAL

    /** The provider's tools that reach nothing outside: a command-line app's own plan list, and Anthropic's advisor line. */
    val PROVIDER_LOCAL: Set<String> = setOf("todowrite", "todo_write", "todoread", "exitplanmode", "consulted its advisor")

    /** The source as the review says it: the tool and what it was asked, one line ([OneLine]: it is shown beside Ai's words). */
    fun source(tool: String, input: JsonObject): String {
        val what = listOf("url", "query", "q", "name", "player", "card", "course_id", "id").firstNotNullOfOrNull { ToolArgs.string(input, it)?.trim()?.takeIf { s -> s.isNotEmpty() } }
        return OneLine.of(if (what == null) tool else "$tool ${OneLine.of(what, 120)}")
    }

    /** [sources] joined, at most [MAX] kept, the rest counted. */
    fun words(sources: List<String>): String {
        val d = sources.distinct()
        return "read from outside: " + d.take(MAX).joinToString("; ") + if (d.size > MAX) "; and ${d.size - MAX} more" else ""
    }

    /** [now] with [more] added, each one line ([OneLine]), distinct, bounded. */
    fun add(now: List<String>, more: List<String>): List<String> = (now + more.map { OneLine.of(it) }.filter { it.isNotEmpty() }).distinct().take(KEEP)

    private const val MAX = 4
    private const val KEEP = 40
}
