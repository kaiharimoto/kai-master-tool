package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainView
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepCodec
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOp
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOps
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepPaths
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecheck
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecord
import com.kaiharimoto.mastertool.core.ai.brain.sleep.Sleeper
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

// Sleep, the light sweep (Phase W, W.3a; docs/phases/W.md §8), on [AiState]: a deck's brain read as Sleep reads it, a light
// sleep run by code and kept as `brain/<deck>/sleep/<n>.json`, and each of its changes kept or undone by the person alone.
// Nothing here runs a model; nothing applies without the person's Keep.

/** [deck]'s brain as Sleep reads it, and the reader for any view of it; null when the playbook or a store cannot be read. */
internal suspend fun AiState.sleepView(deck: String): Pair<BrainView, (BrainView) -> Pair<BrainView, List<BrainItem>>>? {
    val r = brainRead(deck) ?: return null
    val marks = SleepCodec.marks(files.read(SleepPaths.marks(deck))) ?: return null
    val archive = SleepCodec.archive(files.read(SleepPaths.archive(deck))) ?: return null
    val read: (BrainView) -> Pair<BrainView, List<BrainItem>> = { v ->
        val items = r.items(v.book, v.guide, v.ledger, v.checks)
        v.copy(states = items.associate { it.id to it.state }, sources = v.book.entries.associate { "p:${it.id}" to BrainItems.sourceOf(it) }) to items
    }
    return BrainView(r.book, r.guide, r.ledger, marks, archive, checks = r.checks) to read
}

/** [deck]'s sleeps, newest first. */
internal fun AiState.sleeps(deck: String): List<SleepRecord> =
    files.file(SleepPaths.sleeps(deck)).listFiles { f -> f.name.endsWith(".json") }.orEmpty()
        .mapNotNull { SleepCodec.record(it.readText()) }
        .sortedByDescending { it.n }

/** A light sleep of [deck], by code alone, kept as its record: the changeset waits for the person. The record, or why not. */
internal suspend fun AiState.sleepLight(deck: String): Result<SleepRecord> = runCatching {
    val (view, read) = sleepView(deck) ?: error("This deck's brain could not be read.")
    val n = (sleeps(deck).maxOfOrNull { it.n } ?: 0) + 1
    val b = h.builder
    val print = if (deck == b.deckId && !b.dirty && b.deck.main.isNotEmpty()) Ledger.fingerprint(b.deck, b.index::byId) else ""
    val (v, items) = withContext(Dispatchers.Default) { read(view) }
    // Part 1 (W.3b): the stale items run again by the app's own checks — cards, matchups, then lines within the budget —
    // their records proposed, never written until the person keeps them. Never wave 1's verifying run.
    val (stale, left) = SleepRecheck.plan(v)
    val rechecked = if (stale.isEmpty()) emptyList() else AiBrainTools(h, this) { _, _ -> error("Sleep never verifies a line") }.measure(deck, stale).second
    val record = withContext(Dispatchers.Default) {
        Sleeper.light(n, deck, v, items, System.currentTimeMillis(), print, rechecked, left, read)
    }
    files.write(SleepPaths.record(deck, n), SleepCodec.write(record))
    record
}

/**
 * The person's Keep or Undo on op [op] of sleep [n]: held to the gate again against the brain as it is now, written whole
 * (the playbook with its words, the marks, the archive) and the op's status kept. The new record, or why not.
 */
internal suspend fun AiState.sleepDecide(deck: String, n: Int, op: Int, keep: Boolean): Result<SleepRecord> = runCatching {
    val record = SleepCodec.record(files.read(SleepPaths.record(deck, n))) ?: error("That sleep is gone.")
    if (n != sleeps(deck).maxOfOrNull { it.n }) error("Only the latest sleep's changes can be kept or undone: the ones before are folded in.")
    val o = record.ops.firstOrNull { it.n == op } ?: error("That change is not in the sleep.")
    val (view, read) = sleepView(deck) ?: error("This deck's brain could not be read.")
    val now = System.currentTimeMillis()
    val after = withContext(Dispatchers.Default) {
        val (v, items) = read(view)
        if (keep) Sleeper.keep(v, items, o, record.probes, n, now, read).getOrThrow()
        else {
            if (o.status != SleepOp.KEPT) error("Only a kept change can be undone.")
            SleepOps.undo(v, o).getOrThrow()
        }
    }
    if (after.book != view.book) AiLearn(h, this).save(after.book)
    if (after.marks != view.marks) files.write(SleepPaths.marks(deck), SleepCodec.write(after.marks))
    if (after.archive != view.archive) files.write(SleepPaths.archive(deck), SleepCodec.writeArchive(after.archive))
    if (after.checks != view.checks) files.write(BrainChecks.path(deck), BrainChecks.write(after.checks))
    val next = record.copy(ops = record.ops.map { if (it.n == op) it.copy(status = if (keep) SleepOp.KEPT else SleepOp.UNDONE, refused = "") else it })
    files.write(SleepPaths.record(deck, n), SleepCodec.write(next))
    next
}
