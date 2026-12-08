package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.operator.ClaudeSettings
import com.kaiharimoto.mastertool.core.operator.Decision
import com.kaiharimoto.mastertool.core.operator.DecisionLog
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import java.io.File

/**
 * The decision log's reading (`docs/operator/REDTEAM.md` G2): every decision read off the file that keeps it, under [data] —
 * proposals, Heavy Swarm's journals, crews' writes and the operator's own log. Nothing is written; a file that does not read
 * gives none of its decisions. What desk_decisions shows and the 30-day law reads.
 */
internal object OperatorDecisions {
    /** Every decision kept, read now; [kinds] narrows which stores are read. */
    fun read(data: File, kinds: Set<String> = DecisionLog.KINDS.toSet()): List<Decision> = buildList {
        val ai = File(data, "ai")
        if (DecisionLog.PROPOSAL in kinds) File(ai, "proposals").listFiles().orEmpty().filter { it.isFile && it.name.endsWith(".json") }.forEach { f ->
            addAll(DecisionLog.proposals(ProposalCodec.decode(text(f)).proposals, "ai/proposals/${f.name}"))
        }
        if (DecisionLog.SWARM in kinds) File(ai, "swarm").listFiles().orEmpty().filter { it.isDirectory }.forEach { d ->
            val f = File(d, "journal.jsonl")
            if (f.isFile) addAll(DecisionLog.swarm(KeepJournal.read(text(f)), "ai/swarm/${d.name}/journal.jsonl"))
        }
        if (DecisionLog.CREW in kinds) File(ai, "crews").listFiles().orEmpty().filter { it.isDirectory }.forEach { d ->
            val f = File(d, "wrote.json")
            if (f.isFile) addAll(DecisionLog.crew(d.name, CrewReview.read(text(f)), "ai/crews/${d.name}/wrote.json"))
        }
        if (DecisionLog.SETTING in kinds) addAll(settings(data))
    }

    /**
     * Claude's settings changes: the store kept at apply time ([ClaudeSettings], the review's A3), and before it the operator's
     * log, for changes the store does not hold (made before it was kept).
     */
    fun settings(data: File): List<Decision> {
        val folder = File(data, OperatorLog.FOLDER)
        val kept = DecisionLog.settings(ClaudeSettings.read(text(File(folder, ClaudeSettings.FILE))), "${OperatorLog.FOLDER}/${ClaudeSettings.FILE}")
        val first = kept.minOfOrNull { it.at } ?: Long.MAX_VALUE
        val logged = listOf("log.1.jsonl", OperatorLog.FILE).map { File(folder, it) }.filter { it.isFile }.flatMap { f ->
            DecisionLog.settingsFromLog(OperatorLog.read(text(f).orEmpty()), "${OperatorLog.FOLDER}/${f.name}")
        }.filter { it.at < first }
        return logged + kept
    }

    /** A Heavy Swarm campaign's decisions alone, in journal order: what the law reads for one of its drafts. */
    fun campaign(data: File, campaign: String): List<Decision> {
        val f = File(File(File(data, "ai"), "swarm"), "$campaign/journal.jsonl")
        return if (f.isFile) DecisionLog.swarm(KeepJournal.read(text(f)), "ai/swarm/$campaign/journal.jsonl") else emptyList()
    }

    private fun text(f: File): String? = runCatching { f.readText() }.getOrNull()
}
