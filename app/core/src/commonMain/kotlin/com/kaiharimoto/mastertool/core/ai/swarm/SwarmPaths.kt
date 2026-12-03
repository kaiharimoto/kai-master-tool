package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory

/**
 * Where Heavy Swarm keeps its files (Phase X, `X.md` §5.2, §5.7, §6), inside Ai's folder: `swarm/<campaign>/…`, this desk's
 * own — never a sync item (`InboundPath.aiPrivate`), since no synced file is an authority for a decision (§4.6). The
 * campaign, its log, the journal and the gates are backed up by name ([backedUp]); drafts and a unit's scratch never are.
 */
object SwarmPaths {
    const val ROOT = "swarm"

    fun dir(campaign: String) = "$ROOT/${AiMemory.safeId(campaign)}"
    fun campaign(campaign: String) = dir(campaign) + "/campaign.json"
    fun log(campaign: String) = dir(campaign) + "/log.jsonl"
    fun journal(campaign: String) = dir(campaign) + "/journal.jsonl"
    fun gates(campaign: String) = dir(campaign) + "/gates.jsonl"

    /**
     * A deck's gate ledger (the X.5 review): one per deck, whatever campaign asks, so stopping a campaign and starting another
     * never asks a decided question again. Kept as `swarm/gates-<deck>/gates.jsonl`, backed up by name like a campaign's.
     */
    fun deckGates(deck: String) = "$ROOT/gates-${AiMemory.safeId(deck)}/gates.jsonl"
    fun drafts(campaign: String) = dir(campaign) + "/drafts"
    fun draft(campaign: String, id: String) = drafts(campaign) + "/${AiMemory.safeId(id)}.json"

    /** The files under `swarm/` a backup carries ([rel] inside Ai's folder): a campaign's record, never its drafts. */
    /** The campaign whose log [rel] is (`swarm/<campaign>/log.jsonl`), or null. */
    fun campaignOfLog(rel: String): String? {
        val parts = rel.split('/')
        return if (parts.size == 3 && parts[0] == ROOT && parts[1].isNotEmpty() && parts[2] == "log.jsonl") parts[1] else null
    }

    fun backedUp(rel: String): Boolean {
        val parts = rel.split('/')
        return parts.size == 3 && parts[0] == ROOT && parts[1].isNotEmpty() && parts[2] in BACKED_UP
    }

    val BACKED_UP = setOf("campaign.json", "log.jsonl", "journal.jsonl", "gates.jsonl")
}
