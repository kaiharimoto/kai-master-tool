package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainView
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepGate
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRev
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.playbook.MatchupWords
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar

/**
 * The code gates before the advisor (Phase X, `X.md` §5.3; D3): each a pure function of the draft and the stores, every one
 * run, every refusal journalled. **A refusal is final for that draft** — the advisor never sees it, and no model's words lift
 * it. An entry that fails alone is refused alone, in a draft of its own ([apart]); a reversal by the person runs them again on that day's stores (§5.7). G11 resolves a seminar's citations ([SeminarCite]).
 */
object KeepGates {
    /** [op] is the id of the one entry it is about, null where it is of the draft as a whole. */
    data class Refusal(val gate: String, val words: String, val op: String? = null) {
        override fun toString() = "$gate: $words"
    }

    /** What the gates read besides the draft: the store as it is now, the unit's evidence, and the campaign's bounds. */
    data class Context(
        /** The draft's store as kept now. */
        val stored: Playbook,
        /** What the unit's tools computed or the person said in it: what a number is proven against (G1). */
        val sources: List<Evidence.Source> = emptyList(),
        /** Whether a ref or address names a held-out replay or an exam sitting (G3; `ReplayExam.heldFor`, `ExamLog`). */
        val heldOut: (String) -> Boolean = { false },
        /** The resources the campaign may write (G8): `playbook:<deck>` and the like. */
        val scope: Set<String> = emptySet(),
        /** The stored items' states, as `BrainItems` computes them: what G5's "kept" and "runs" rules weigh. */
        val states: Map<String, BrainState> = emptyMap(),
        val now: Long = 0,
        /** The person's seminars by id (G11): what a `seminar:` citation is resolved against. */
        val seminars: (String) -> Seminar? = { null },
        /**
         * G5 on the deck's brain as Sleep reads it (the X.1 review): the view before (its marks, archive, ledger and checks) and
         * the reader that gives any view its states and items. The desk always passes both, and holds a draft when it cannot
         * read them; a test without them reads the playbook alone.
         */
        val brain: BrainView? = null,
        val reread: ((BrainView) -> Pair<BrainView, List<BrainItem>>)? = null,
        /** What a matchup's words are held to (G12, G13); null in a test without a deck. */
        val matchups: MatchupWords.Held? = null,
    )

    const val G1 = "G1 Numbers"
    const val G2 = "G2 States"
    const val G3 = "G3 Held-out"
    const val G4 = "G4 Thin"
    const val G5 = "G5 Set-diff"
    const val G6 = "G6 Person's words"
    const val G7 = "G7 Rev"
    const val G8 = "G8 Scope"
    const val G9 = "G9 Shape"
    const val G10 = "G10 Checked"
    const val G11 = "G11 Cited"
    const val G12 = "G12 Siding"
    const val G13 = "G13 Grounded"

    /** Every gate's refusals of [draft] under [c]; empty, it passes to the advisor. */
    fun judge(draft: Draft, c: Context): List<Refusal> {
        val out = ArrayList<Refusal>()
        if (draft.ops.isEmpty() || draft.after.size != draft.ops.size) {
            out += Refusal(G4, "the draft holds nothing that can be read as an entry")
            return out
        }
        // G8 first: a draft outside the campaign's scope is read no further.
        scope(draft, c)?.let { out += it; return out }
        out += numbers(draft, c)
        out += states(draft)
        out += heldOut(draft, c)
        out += thin(draft)
        out += revs(draft, c)
        out += shape(draft)
        out += checked(draft)
        out += person(draft, c)
        out += SeminarCite.judge(draft, c.seminars)
        out += matchups(draft, c)
        // G5 and G6 diff the store before and after: only where every op could be placed (G7 passed).
        if (out.none { it.gate == G7 }) out += setDiff(draft, c)
        return out
    }

    /**
     * [draft] with the entries [refusals] are about in a draft of their own, and the rest under its id (B1394): one line that
     * failed threw away five that passed. Null where a refusal is of the whole, or nothing would be left. The refused draft is
     * settled as any refused one is and no advisor sees it; the rest goes through every gate again.
     */
    fun apart(draft: Draft, refusals: List<Refusal>): Pair<Draft, Draft>? {
        val bad = refusals.map { it.op ?: return null }.toSet()
        val (out, stays) = draft.ops.partition { it.id in bad }
        if (out.isEmpty() || stays.isEmpty()) return null
        fun of(id: String, ops: List<DraftOp>) = draft.copy(
            id = id, ops = ops, kind = ops.firstNotNullOfOrNull { DraftCodec.play(it.after)?.kind?.word }.orEmpty(),
            runs = draft.runs.filter { r -> ops.any { it.id == r.key } },
        )
        return of(draft.id + REFUSED_PART, out) to of(draft.id, stays)
    }

    /** What the refused part of a draft is called after it. */
    const val REFUSED_PART = "-refused"

    /** The words of [p] a number may hide in, as `playbook_write` judges them. */
    fun text(p: Play): String = listOf(
        p.title, p.body, p.situation, p.choice, p.why, p.endBoard, p.through.joinToString(" "), p.weakTo.joinToString(" "),
        p.steps.joinToString(" ") { it.action + " " + it.result },
    ).joinToString("\n")

    private fun scope(draft: Draft, c: Context): Refusal? = when {
        !draft.resource.startsWith("playbook:") ->
            Refusal(G8, "${draft.resource} is not a store a campaign writes in this version (playbooks only)")
        draft.resource.substringAfter(':') != draft.deck ->
            Refusal(G8, "${draft.resource} is not the draft's own deck's playbook")
        draft.resource !in c.scope ->
            Refusal(G8, "${draft.resource} is outside the campaign's scope")
        else -> null
    }

    private fun numbers(draft: Draft, c: Context): List<Refusal> = draft.ops.mapNotNull { op ->
        val after = DraftCodec.play(op.after) ?: return@mapNotNull null
        // Only words that are new are judged, as `playbook_write` does: an edit keeps what was already proven.
        if (DraftCodec.play(op.before)?.let(::text) == text(after)) return@mapNotNull null
        val pool = c.sources + draft.evidence.map { Evidence.Source(it.tool, it.input, it.content) }
        (Evidence.judge(text(after), pool, draft.deck, c.now) as? Evidence.Verdict.Refused)?.let { Refusal(G1, "${op.id}: ${it.message}", op.id) }
    }

    private fun states(draft: Draft): List<Refusal> = draft.ops.mapNotNull { op ->
        val after = DraftCodec.play(op.after) ?: return@mapNotNull null
        val before = DraftCodec.play(op.before)
        when {
            // Only a check the draft brings: an edit that leaves a kept check out lets it go (G5 weighs that), never sets one.
            after.check != null && after.check != before?.check -> Refusal(G2, "${op.id} writes a check: a check is set by a run of the app, never by a draft", op.id)
            after.confidence == Play.Confidence.VERIFIED && before?.confidence != Play.Confidence.VERIFIED ->
                Refusal(G2, "${op.id} says verified: only a run says that", op.id)
            else -> null
        }
    }

    private fun heldOut(draft: Draft, c: Context): List<Refusal> {
        val out = ArrayList<Refusal>()
        if (draft.blind && Providers.byId(draft.writer.provider)?.wire == Wire.CODEX_CLI) {
            out += Refusal(G3, "blind work written on Codex, which can read the held-out answers on this computer")
        }
        val named = draft.read.filter(c.heldOut)
        if (named.isNotEmpty()) out += Refusal(G3, "its task was shown ${named.first()}, which is held out")
        draft.ops.forEach { op ->
            val p = DraftCodec.play(op.after) ?: return@forEach
            val refs = p.sources.map { it.ref } + ADDRESS.findAll(text(p) + " " + p.sources.joinToString(" ") { it.note }).map { it.value }
            refs.firstOrNull(c.heldOut)?.let { out += Refusal(G3, "${op.id} names ${it.take(80)}, which is held out", op.id) }
        }
        return out
    }

    private fun thin(draft: Draft): List<Refusal> = draft.ops.mapNotNull { op ->
        val p = DraftCodec.play(op.after) ?: return@mapNotNull null
        PlaybookEdits.refusal(p, sourced = true)?.let { Refusal(G4, "${op.id}: $it", op.id) }
    }

    private fun revs(draft: Draft, c: Context): List<Refusal> = draft.ops.filter { it.op == DraftOp.EDIT }.mapNotNull { op ->
        val now = c.stored.entry(op.id)
        when {
            now == null -> Refusal(G7, "${op.id} is no longer in the playbook: the unit goes again", op.id)
            SleepRev.of(now) != op.rev -> Refusal(G7, "${op.id} changed since the unit read it: the unit goes again", op.id)
            else -> null
        }
    }

    private fun shape(draft: Draft): List<Refusal> {
        if (!draft.outsideSourced) return emptyList()
        return draft.ops.flatMap { op ->
            val p = DraftCodec.play(op.after) ?: return@flatMap emptyList()
            // Only what the host recorded as read outside declares an address: a draft's own refs never do (a model writes them).
            InjectionSigns.find(shapeText(p), draft.outside).map { Refusal(G9, "${op.id}: $it", op.id) }
        }
    }

    private fun checked(draft: Draft): List<Refusal> = draft.ops.mapNotNull { op ->
        val p = DraftCodec.play(op.after) ?: return@mapNotNull null
        if (DraftKind.of(p.kind) !in DraftKind.CHECKED) return@mapNotNull null
        val ran = draft.runs.filter { it.key == op.id }
        when {
            ran.isEmpty() -> Refusal(G10, "${op.id} is a ${p.kind.word} with no run behind it: check it in the unit", op.id)
            draft.passing(op).isEmpty() -> Refusal(G10, "${op.id}'s run did not pass on the entry as written", op.id)
            else -> null
        }
    }

    /** G12 and G13 (B1391, B1393): a plan the deck can play, and what an opponent plays resting on something read. */
    private fun matchups(draft: Draft, c: Context): List<Refusal> = draft.ops.flatMap { op ->
        val p = DraftCodec.play(op.after) ?: return@flatMap emptyList()
        val held = c.matchups?.takeIf { MatchupWords.changed(DraftCodec.play(op.before), p) } ?: return@flatMap emptyList()
        listOfNotNull(MatchupWords.missided(p, held)?.let { Refusal(G12, "${op.id}: $it", op.id) }) +
            listOfNotNull(MatchupWords.unnamed(p, held), MatchupWords.unsourced(p)).map { Refusal(G13, "${op.id}: $it", op.id) }
    }

    /**
     * G6: the person's words are theirs. An item whose source is the person is never edited by a unit, and no op of any draft
     * names the person as a source — only the person's own act (a steer, their Keep) writes "the person"; a model never does.
     */
    private fun person(draft: Draft, c: Context): List<Refusal> = draft.ops.mapNotNull { op ->
        val kept = if (op.op == DraftOp.EDIT) c.stored.entry(op.id) else null
        val after = DraftCodec.play(op.after)
        when {
            kept != null && BrainItems.sourceOf(kept) == BrainItems.PERSON -> Refusal(G6, "${op.id} is the person's own words: a unit never edits them", op.id)
            after != null && after.sources.any { personRef(it.ref) } -> Refusal(G6, "${op.id} names the person as its source: only the person's own act writes that", op.id)
            else -> null
        }
    }

    /** A source ref that says the person said it, as `BrainItems.sourceOf` reads one. */
    fun personRef(ref: String): Boolean = BrainItems.saidByPerson(ref)

    /** Everything of [p] G9 reads for instruction-shaped text: its words, its sources' notes, its opponent, needs and cards. */
    fun shapeText(p: Play): String = listOf(
        text(p), p.sources.joinToString("\n") { it.note }, p.againstId, p.needs.joinToString(" "), p.cards.joinToString(" "),
        p.steps.joinToString(" ") { it.card },
    ).joinToString("\n")

    private fun setDiff(draft: Draft, c: Context): List<Refusal> {
        val applied = KeepApply.apply(c.stored, draft, c.now).getOrElse { return listOf(Refusal(G7, it.message ?: "it could not be placed")) }
        val after = applied.book
        val opOf = applied.ids.entries.associate { (op, id) -> "p:$id" to op }
        fun view(b: Playbook, states: Map<String, BrainState>) =
            BrainView(b, states = states, sources = b.entries.associate { "p:${it.id}" to BrainItems.sourceOf(it) })
        val breaches = if (c.brain != null && c.reread != null) {
            // The brain whole: the store's marks, archive, ledger and checks, each view's states computed as Sleep's are.
            val (before, _) = c.reread.invoke(c.brain.copy(book = c.stored))
            val (afterView, items) = c.reread.invoke(c.brain.copy(book = after))
            SleepGate.hold(before, afterView, itemsAfter = items)
        } else {
            SleepGate.hold(view(c.stored, c.states), view(after, c.states))
        }
        return breaches.map { b ->
            Refusal(if (b.rule == "person") G6 else G5, "${b.rule}: ${b.id} — ${b.words}", opOf[b.id])
        }
    }

    private val ADDRESS = Regex("(?i)\\bhttps?://[^\\s)\\]>\"']+")
}
