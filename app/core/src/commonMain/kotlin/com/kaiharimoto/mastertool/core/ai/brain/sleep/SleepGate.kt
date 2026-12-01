package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play

/**
 * What "not degraded" means, held by code (W.3a; `W.md` §8.4 and the review of the W.3 plan): a change to a deck's brain
 * is judged by diffing the brain before and after as sets, and by the frozen probes. A breach names its rule and its item;
 * an op with one is refused, never applied. The rules:
 *
 * 1. **Kept**: every checked, measured or shown item leaves only for a successor that holds its sources and is known at least
 *    as well; and every forwarded item's sources are on its successor.
 * 2. **Sources**: no source ref leaves the workspace — it is on an entry or in the archive.
 * 3. **Numbers**: no proof leaves the ledger; each stays with its guide entry, or the one it forwards to.
 * 4. **Ids**: never reused — a forwarded id is never an entry again, a forward always lands on an entry, `next` never falls.
 * 5. **Pinned**: a pinned item is untouched and never cooled.
 * 6. **Checks**: never re-pointed — a check stays on the entry it ran, or is archived with it whole; an entry never wears a
 *    check of another's.
 * 7. **The person's words** stay byte for byte: an item whose source is the person keeps its title and body, verbatim, on
 *    it or its successor, still marked theirs.
 * 8. **Attributions**: every "(per <author>)" in the guide stays.
 * 9. **Refutations**: a contradicted item is never merged away, archived or cooled.
 * 10. **Floors**: nothing checked or measured is cooled, and no cooling leaves a card, a matchup or a kind with no warm entry.
 * 11. **Guide**: every guide entry stays, or forwards to one that does.
 * 12. **Probes**: recall at the table and in chat never drops — any probe lost is named.
 * 13. **Runs** (W.3b): no check record is taken away, only put in place of by a newer one of its item and kind; and no
 *     item's state rises without a new record or a new check behind it.
 */
object SleepGate {
    data class Breach(val rule: String, val id: String, val words: String) {
        override fun toString() = "$rule: $id — $words"
    }

    private val KNOWN = setOf(BrainState.CHECKED, BrainState.MEASURED, BrainState.SHOWN)

    fun hold(before: BrainView, after: BrainView, probes: Probes = Probes(), itemsAfter: List<BrainItem> = emptyList()): List<Breach> {
        val out = ArrayList<Breach>()
        val b = before.book
        val a = after.book
        val aById = a.entries.associateBy { it.id }
        fun succ(id: String): Play? = aById[a.forward(id)]
        fun refs(ps: List<Play>) = ps.flatMap { it.sources }.map { it.ref.trim().lowercase() }.toSet()

        for (p in b.entries) {
            val id = "p:${p.id}"
            val s = succ(p.id)
            val state = before.states[id]
            // 9. A refutation stays where it is, warm.
            if (state == BrainState.CONTRADICTED) {
                if (aById[p.id] == null) out += Breach("refutation", id, "a contradicted entry left; it is what stops a wrong line being learned again")
                if (id in after.marks.cold && id !in before.marks.cold) out += Breach("refutation", id, "a contradicted entry was cooled")
            }
            // 5. Pinned: untouched.
            if (id in before.marks.pinned) {
                if (aById[p.id] != p) out += Breach("pinned", id, "a pinned entry changed")
                if (id in after.marks.cold && id !in before.marks.cold) out += Breach("pinned", id, "a pinned entry was cooled")
            }
            if (s == null) {
                out += Breach("kept", id, "it left with no entry holding it")
                continue
            }
            // 1. Sources on the successor; known as well as before.
            val missing = refs(listOf(p)) - refs(listOf(s))
            if (missing.isNotEmpty()) out += Breach("kept", id, "its successor ${s.id} lacks ${missing.size} of its sources (${missing.first()})")
            if (s.id != p.id && state in KNOWN && SleepFind.weight(after.states["p:${s.id}"]) < SleepFind.weight(state)) {
                out += Breach("kept", id, "${state?.word} before; its successor ${s.id} is only ${after.states["p:${s.id}"]?.word ?: "said"}")
            }
            // 7. The person's words, verbatim, still theirs.
            if (before.sources[id] == BrainItems.PERSON) {
                val words = listOf(p.title, p.body).filter { it.isNotBlank() }
                val lost = words.firstOrNull { w -> w !in s.title && w !in s.body }
                if (lost != null) out += Breach("person", id, "the person's own words are not on ${s.id} byte for byte: “${lost.take(60)}”")
                else if (s.sources.none { it.ref.trim().startsWith("the person", ignoreCase = true) }) out += Breach("person", id, "${s.id} no longer says the words are the person's")
            }
            // 6. A check stays on the entry it ran, or goes to the archive with it whole.
            val c = p.check
            if (c != null && s.check != c && after.archive.none { it.play.id == p.id && it.play.check == c }) {
                out += Breach("check", id, "its check left its entry")
            }
        }
        // 6. No entry wears another's check.
        val owner = b.entries.mapNotNull { p -> p.check?.let { it to p.id } }.toMap()
        for (p in a.entries) {
            val c = p.check ?: continue
            val was = owner[c]
            if (was != null && was != p.id) out += Breach("check", "p:${p.id}", "it wears ${was}'s check")
            else if (was == null && b.entry(p.id)?.check != c && c.entry.isNotBlank() && c.entry != LinePrint.of(p)) out += Breach("check", "p:${p.id}", "a check of other words was put on it")
        }
        // 2. Sources: on an entry or in the archive.
        val lostRefs = (refs(b.entries) + refs(before.archive.map { it.play })) - (refs(a.entries) + refs(after.archive.map { it.play }))
        lostRefs.forEach { out += Breach("sources", "-", "the source “$it” left the workspace") }
        // 4. Ids.
        for ((from, to) in a.forwards) {
            if (aById[from] != null) out += Breach("ids", "p:$from", "a forwarded id is an entry again")
            if (aById[a.forward(from)] == null) out += Breach("ids", "p:$from", "it forwards to $to, which is not an entry")
        }
        if (a.next < b.next) out += Breach("ids", "-", "the next id fell from ${b.next} to ${a.next}: ids would be reused")
        // 3. Numbers: every proof stays with its entry or the one it forwards to.
        // Each proof before, keyed by where its entry lives now; each after, by its own entry.
        val proofsBefore = before.ledger.flatMap { pr -> pr.proofs.map { SleepProbes.forwardItem(after, BrainItems.guideId(pr.entry)) to (it.tool + "|" + it.input) } }.toSet()
        val proofsAfter = after.ledger.flatMap { pr -> pr.proofs.map { BrainItems.guideId(pr.entry) to (it.tool + "|" + it.input) } }.toSet()
        for ((item, key) in proofsBefore - proofsAfter) out += Breach("numbers", item, "a proof (${key.substringBefore('|')}) left the ledger")
        // 8. Attributions.
        val per = Regex("\\(per [^)]+\\)")
        val perAfter = after.guide.flatMap { e -> per.findAll(e).map { it.value } }.groupingBy { it }.eachCount()
        before.guide.flatMap { e -> per.findAll(e).map { it.value } }.groupingBy { it }.eachCount().forEach { (w, n) ->
            if ((perAfter[w] ?: 0) < n) out += Breach("attribution", "-", "“$w” was dropped")
        }
        // 11. Guide entries.
        val guideAfter = after.guide.map(BrainItems::guideId).toSet()
        for (e in before.guide) {
            val g = BrainItems.guideId(e)
            if (SleepProbes.forwardItem(after, g) !in guideAfter) out += Breach("guide", g, "a guide entry left with nowhere holding it")
        }
        // 10. Floors on cooling.
        val coldNow = after.marks.cold - before.marks.cold
        val warm = a.entries.filter { "p:${it.id}" !in after.marks.cold }
        for (id in coldNow) {
            val p = aById[SleepOps.raw(id)] ?: continue
            if (before.states[id] == BrainState.CHECKED || before.states[id] == BrainState.MEASURED) out += Breach("floor", id, "a ${before.states[id]?.word} entry was cooled")
            SleepFind.lastCovering(p, warm.filter { it.id != p.id })?.let { out += Breach("floor", id, "it was $it") }
        }
        // 13. Runs: records only ever replaced by newer ones, and a rise only with a run behind it.
        for (c in before.checks) {
            val now = after.checks.firstOrNull { it.item == c.item && it.kind == c.kind }
            if (now == null) out += Breach("runs", c.item, "its ${c.kind} check record was taken away")
            else if (now != c && now.at <= c.at) out += Breach("runs", c.item, "its ${c.kind} check record was replaced by one no newer")
        }
        for ((id, was) in before.states) {
            if (!id.startsWith("p:")) continue
            val raw = SleepOps.raw(id)
            if (a.forward(raw) != raw) continue
            if (SleepFind.weight(after.states[id]) <= SleepFind.weight(was)) continue
            val ran = after.checks.any { it.item == id && it !in before.checks } || aById[raw]?.check != b.entry(raw)?.check
            if (!ran) out += Breach("runs", id, "it rose from ${was.word} to ${after.states[id]?.word} with no run behind it")
        }
        // 12. The probes.
        if (probes.size > 0) {
            probes.table.filter { !SleepProbes.table(after, it) }.forEach { out += Breach("recall", it.id, "no longer reaches the table at its own position") }
            probes.chat.filter { !SleepProbes.chat(after, itemsAfter, it) }.forEach { out += Breach("recall", it.id, "no longer found in chat by its cards") }
        }
        return out
    }

    /**
     * Each op judged alone against [before] (so a refusal names the op that caused it, and only that op is refused), then
     * the ones left judged together; any op whose company breaks a rule is refused last first. [statesOf] reads a view's
     * states and items as `BrainItems` does.
     */
    fun judge(
        before: BrainView,
        ops: List<SleepOp>,
        probes: Probes,
        sleep: Int,
        read: (BrainView) -> Pair<BrainView, List<BrainItem>>,
    ): List<SleepOp> {
        fun after(ops: List<SleepOp>): Result<Pair<BrainView, List<BrainItem>>> = runCatching {
            read(ops.fold(before) { v, op -> SleepOps.apply(v, op, sleep).getOrThrow() })
        }
        val judged = ops.map { op ->
            after(listOf(op)).fold(
                { (v, items) -> hold(before, v, probes, items).firstOrNull()?.let { op.copy(status = SleepOp.REFUSED, refused = it.toString()) } ?: op },
                { op.copy(status = SleepOp.REFUSED, refused = it.message ?: "could not apply") },
            )
        }.toMutableList()
        while (true) {
            val passing = judged.filter { it.status == SleepOp.PROPOSED }
            if (passing.isEmpty()) break
            val breach = after(passing).fold({ (v, items) -> hold(before, v, probes, items).firstOrNull()?.toString() }, { it.message })
            if (breach == null) break
            val last = passing.last()
            judged[judged.indexOfFirst { it.n == last.n }] = last.copy(status = SleepOp.REFUSED, refused = "with the others: $breach")
        }
        return judged
    }
}
