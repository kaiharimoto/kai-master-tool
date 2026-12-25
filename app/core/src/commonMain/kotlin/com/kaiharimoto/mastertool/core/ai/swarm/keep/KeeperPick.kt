package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.ai.BlindWork
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.Wire

/**
 * Who judges a draft (Phase X, `X.md` §5.4), held by code: a judge other than the writer —
 *  1. a connection of another maker than the writer's;
 *  2. else another model family of the same maker;
 *  3. else the same model (D7, kai's): said in the journal as "judged by the model that wrote it", and drawn first in the
 *     spot check.
 * Two keepers for an outside-sourced draft when two makers are set up; one alone never keeps it
 * ([KeeperVerdict.combine]). Never Codex for blind work (`BlindWork`).
 */
object KeeperPick {
    /** One of this desk's connections, as the pick weighs it, in the person's order of preference. */
    data class Candidate(val connection: String, val provider: String, val model: String) {
        val who: Who get() = Who(connection, provider, model)
    }

    data class Pick(val keepers: List<Candidate>, val sameModel: Boolean)

    sealed interface Result {
        data class Chosen(val pick: Pick) : Result
        data class None(val why: String) : Result
    }

    /** The keepers for [draft] among [candidates] (the desk's connections, best first). */
    fun choose(draft: Draft, candidates: List<Candidate>): Result {
        val usable = candidates.filter { c ->
            !(draft.blind && BlindWork.refusal(c.provider, "x") != null)
        }
        if (usable.isEmpty()) {
            return Result.None(
                if (candidates.isNotEmpty() && draft.blind) "the advisor never judges blind work on Codex, and no other connection is set up"
                else "no connection is set up for the advisor",
            )
        }
        // Every connection that wrote into the draft (a unit carried over has more than one): the advisor is none of them.
        val writers = draft.allWriters.ifEmpty { listOf(draft.writer) }
        val wMakers = writers.map { maker(it.provider, it.model) }.toSet()
        val wFamilies = writers.map { maker(it.provider, it.model) to family(it.model) }.toSet()
        val otherMaker = usable.filter { maker(it.provider, it.model) !in wMakers }
        val sameMakerOtherFamily = usable.filter { maker(it.provider, it.model) in wMakers && (maker(it.provider, it.model) to family(it.model)) !in wFamilies }
        val first = otherMaker.firstOrNull() ?: sameMakerOtherFamily.firstOrNull()
        if (first == null) {
            // D7: with one provider the advisor may be the writer's own model — said so, and checked first.
            val same = usable.first()
            return Result.Chosen(Pick(listOf(same), sameModel = true))
        }
        // Two keepers for outside-sourced work when another maker than the first's is set up beside it.
        if (draft.outsideSourced) {
            val firstMaker = maker(first.provider, first.model)
            // A maker neither the writer's nor the first keeper's, else any other than the first keeper's.
            val others = usable.filter { it != first && maker(it.provider, it.model) != firstMaker }
            val second = others.firstOrNull { maker(it.provider, it.model) !in wMakers } ?: others.firstOrNull()
            // The second may be the writer's own make and family when no other is set up: marked so (the on-path review).
            if (second != null) return Result.Chosen(Pick(listOf(first, second), sameModel = (maker(second.provider, second.model) to family(second.model)) in wFamilies))
        }
        return Result.Chosen(Pick(listOf(first), sameModel = false))
    }

    /** Who makes a model: read off its name first (a router serves several makers), else off the provider. */
    fun maker(provider: String, model: String): String {
        val m = model.lowercase()
        return when {
            "claude" in m || FAMILIES_ANTHROPIC.any { it in m.split('-', '.', '_', ':', '/') } -> "anthropic"
            "gemini" in m -> "google"
            m.startsWith("gpt") || "/gpt" in m || Regex("(^|/)o[0-9]").containsMatchIn(m) || "codex" in m -> "openai"
            "llama" in m -> "meta"
            "mistral" in m -> "mistral"
            "qwen" in m -> "qwen"
            "deepseek" in m -> "deepseek"
            // The provider mix (2026-12): another maker's models on an OpenAI-compatible connection are counted as theirs,
            // so D2's "two makers" counts right.
            "grok" in m -> "xai"
            "kimi" in m || "moonshot" in m -> "moonshot"
            "mimo" in m -> "xiaomi"
            else -> when (Providers.byId(provider)?.wire) {
                Wire.CLAUDE_CLI, Wire.ANTHROPIC -> "anthropic"
                Wire.CODEX_CLI -> "openai"
                else -> provider.ifBlank { "unknown" }
            }
        }
    }

    /** A model's family within its maker, read off its name; the name itself when none is read. */
    fun family(model: String): String {
        val parts = model.lowercase().split('-', '.', '_', ':', '/')
        FAMILIES_ANTHROPIC.firstOrNull { it in parts }?.let { return it }
        return parts.filter { it.isNotEmpty() && it.any(Char::isLetter) && it !in setOf("claude", "latest", "preview") }.firstOrNull() ?: model.lowercase()
    }

    private val FAMILIES_ANTHROPIC = listOf("haiku", "sonnet", "opus", "fable")
}
