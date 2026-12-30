package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence

/**
 * How the playbook is written: one entry at a time or many at once, each checked before it is kept. A line is steps with
 * the hand it needs and the board it ends on; a decision is a situation, a choice and why; a matchup names its deck —
 * an entry that says less is refused with what it lacks, so what is kept is something a player could use. The same
 * entry twice is refused with the one it repeats, to be updated instead: one entry, its sources gathered.
 */
object PlaybookEdits {
    /** An entry as written, every field optional: an add fills what is missing with nothing, an update keeps it. */
    data class Draft(
        val kind: Play.Kind? = null,
        val title: String? = null,
        val body: String? = null,
        val cards: List<String>? = null,
        val needs: List<String>? = null,
        val steps: List<Step>? = null,
        val endBoard: String? = null,
        val through: List<String>? = null,
        val weakTo: List<String>? = null,
        val situation: String? = null,
        val choice: String? = null,
        val why: String? = null,
        val against: String? = null,
        val going: Play.Going? = null,
        val sources: List<Source>? = null,
        val confidence: Play.Confidence? = null,
        /** The library deck [against] means (wave 1): set by the app from the deck's name or the run's matchup. */
        val againstId: String? = null,
    )

    /**
     * [d] as the model may write it (wave 1, the red team: "verified" was whatever the model typed): a confidence of
     * verified is the app's to give when a tool has run the entry, so the model's is kept as inferred, and said.
     */
    fun fromModel(d: Draft): Pair<Draft, String?> =
        if (d.confidence == Play.Confidence.VERIFIED) {
            d.copy(confidence = Play.Confidence.INFERRED) to
                "confidence “verified” is the app's to give, once a tool has run the entry: kept as inferred (stated, shown or inferred are yours)."
        } else d to null

    /** Said of an entry added with no word on how sure it is. */
    const val UNSAID = "no confidence given: kept as inferred. Say stated where the author or the person says it, shown where a replay shows it."

    /** What a source Ai calls the person's reads as where nothing they said holds it: Ai's own claim of what was said. */
    const val ACCOUNT = "Ai's account of the person"

    /**
     * [d] with "the person" as a source only where [said], what they said, holds the words (B1398): the source's note, or a whole
     * sentence of the entry, as they said it. Any other is Ai's account of them, and an entry that rests on nothing else is
     * inferred. A source of [kept], the entry's own before, stands as it was.
     */
    fun fromPerson(d: Draft, said: List<String>, kept: List<Source> = emptyList()): Pair<Draft, String?> {
        val given = d.sources.orEmpty()
        val held = kept.map { it.ref.trim().lowercase() }.toSet()
        val heard by lazy { said.map(::key).filter { it.isNotEmpty() } }
        fun spoken(words: String): Boolean = key(words).let { w -> w.count { it == ' ' } >= 2 && heard.any { " $it ".contains(" $w ") } }
        val whole by lazy { listOfNotNull(d.title, d.body, d.situation, d.choice, d.why, d.endBoard).flatMap { it.split('.', '!', '?', '\n') }.any(::spoken) }
        val sources = given.map { s ->
            if (!BrainItems.saidByPerson(s.ref) || s.ref.trim().lowercase() in held || spoken(s.note) || whole) s
            else s.copy(ref = ACCOUNT + s.ref.trim().drop(Evidence.PERSON.length))
        }
        if (sources == given) return d to null
        val alone = sources.all { it.ref.startsWith(ACCOUNT) } && kept.isEmpty()
        return d.copy(sources = sources, confidence = if (alone) Play.Confidence.INFERRED else d.confidence) to
            "“the person” is a source only where their words are found: this is kept as your account of them" + (if (alone) ", inferred" else "") +
            ". Put what they said, word for word, in the source's note."
    }

    data class Outcome(val book: Playbook, val said: List<String>, val changed: List<String>) {
        val message: String get() = said.joinToString("\n")
    }

    /**
     * The most one entry's words may hold, and one field: thorough, never a whole chapter pasted. What goes past them is
     * said in the answer (1.1.47: it was cut silently, and the skills ask for the author's reasoning whole).
     */
    const val BODY_CAP = 20_000
    const val FIELD_CAP = 4_000

    /** The fields of [d] longer than they may be, in words for the answer; empty when nothing is cut. */
    fun overflow(d: Draft): String {
        val long = listOfNotNull(
            d.body?.takeIf { it.trim().length > BODY_CAP }?.let { "body" },
            d.title?.takeIf { it.trim().length > FIELD_CAP }?.let { "title" },
            d.endBoard?.takeIf { it.trim().length > FIELD_CAP }?.let { "end_board" },
            d.situation?.takeIf { it.trim().length > FIELD_CAP }?.let { "situation" },
            d.choice?.takeIf { it.trim().length > FIELD_CAP }?.let { "choice" },
            d.why?.takeIf { it.trim().length > FIELD_CAP }?.let { "why" },
            d.against?.takeIf { it.trim().length > FIELD_CAP }?.let { "against" },
        )
        return if (long.isEmpty()) "" else " (cut: ${long.joinToString()} past ${FIELD_CAP} characters, body past $BODY_CAP — " +
            "say the rest in a second entry, or tighten it)"
    }
    const val STEPS_CAP = 60

    /** [drafts] added to [book]: each kept or refused with why. [sourced]: an entry must say where it was learned. */
    fun add(book: Playbook, drafts: List<Draft>, now: Long, sourced: Boolean = true): Outcome {
        var b = book
        val said = ArrayList<String>()
        val changed = ArrayList<String>()
        drafts.forEachIndexed { i, d ->
            val play = build(d, "pending", now)
            val why = refusal(play, sourced)
            val twin = play.title.takeIf { it.isNotBlank() }?.let { t -> b.entries.firstOrNull { it.kind == play.kind && same(it.title, t) } }
            when {
                why != null -> said += "Entry ${i + 1} (“${play.title.take(60)}”) not kept: $why"
                twin != null -> said += "Entry ${i + 1} (“${play.title.take(60)}”) is already ${twin.id}: update ${twin.id} instead, adding your source."
                else -> {
                    val id = PlaybookIds.of(play, b.next)
                    b = b.copy(entries = b.entries + play.copy(id = id), next = b.next + 1)
                    changed += id
                    said += "Kept $id: ${play.title.take(80)}" + overflow(d)
                }
            }
        }
        return Outcome(b, said, changed)
    }

    /**
     * Entry [id] with [draft]'s fields in place of its own: text fields replaced when given, lists replaced when given,
     * sources always added to (never lost), the result checked as an add is.
     */
    fun update(book: Playbook, id: String, draft: Draft, now: Long, sourced: Boolean = true): Outcome {
        val old = book.entry(id) ?: return Outcome(book, listOf("No entry $id: playbook_search finds them."), emptyList())
        val merged = old.copy(
            kind = draft.kind ?: old.kind,
            title = draft.title?.trim()?.take(FIELD_CAP) ?: old.title,
            body = draft.body?.trim()?.take(BODY_CAP) ?: old.body,
            cards = draft.cards?.let(::names) ?: old.cards,
            needs = draft.needs?.let(::names) ?: old.needs,
            steps = draft.steps?.let(::steps) ?: old.steps,
            endBoard = draft.endBoard?.trim()?.take(FIELD_CAP) ?: old.endBoard,
            through = draft.through?.let(::lines) ?: old.through,
            weakTo = draft.weakTo?.let(::lines) ?: old.weakTo,
            situation = draft.situation?.trim()?.take(FIELD_CAP) ?: old.situation,
            choice = draft.choice?.trim()?.take(FIELD_CAP) ?: old.choice,
            why = draft.why?.trim()?.take(FIELD_CAP) ?: old.why,
            against = draft.against?.trim()?.take(FIELD_CAP) ?: old.against,
            againstId = draft.againstId?.trim() ?: old.againstId,
            going = draft.going ?: old.going,
            sources = (old.sources + draft.sources.orEmpty().let(::sources)).distinctBy { it.ref.lowercase() },
            confidence = draft.confidence?.let { stronger(old.confidence, it) } ?: old.confidence,
            updatedAt = now,
        )
        refusal(merged, sourced)?.let { return Outcome(book, listOf("${old.id} not updated: $it"), emptyList()) }
        // A run proves what it ran (step 0): an edit to the needs, steps, end board or going leaves the entry unproven.
        val rerun = merged.check != null && LinePrint.of(merged) != LinePrint.of(old)
        val kept = if (rerun) merged.copy(check = null) else merged
        val unproven = if (rerun) " Its steps changed, so the run that proved it no longer does: check it again." else ""
        return Outcome(book.with(kept), listOf("Updated ${old.id}: ${kept.title.take(80)} (${kept.sources.size} source${if (kept.sources.size == 1) "" else "s"})" + overflow(draft) + unproven), listOf(old.id))
    }

    /**
     * [fold] folded into [keep]: their sources, cards and words kept on [keep], the folded entries gone. Nothing a folded
     * entry said is lost (1.1.47: its situation, choice, why, steps and end board were): a field [keep] lacks is taken from
     * it, and whatever else it said is kept in [keep]'s body, written whole, under "Also (was id)". Entries of different
     * kinds are never folded together.
     */
    fun merge(book: Playbook, keep: String, fold: List<String>, now: Long): Outcome {
        val k = book.entry(keep) ?: return Outcome(book, listOf("No entry $keep."), emptyList())
        // By the entries they are, not as they were typed: " line-1" is line-1, and folded into itself it was gone (B6).
        val others = fold.map { book.entry(it) ?: return Outcome(book, listOf("No entry $it."), emptyList()) }.filter { it.id != k.id }
        if (others.isEmpty()) return Outcome(book, listOf("Name the entries to fold into $keep."), emptyList())
        others.firstOrNull { it.kind != k.kind }?.let { o ->
            return Outcome(book, listOf("${o.id} is a ${o.kind.word} and ${k.id} a ${k.kind.word}: only entries of one kind are folded together. Link them in their words instead."), emptyList())
        }
        fun pick(own: String, of: (Play) -> String) = own.ifBlank { others.map(of).firstOrNull { it.isNotBlank() }.orEmpty() }
        val filled = k.copy(
            situation = pick(k.situation) { it.situation },
            choice = pick(k.choice) { it.choice },
            why = pick(k.why) { it.why },
            endBoard = pick(k.endBoard) { it.endBoard },
            against = pick(k.against) { it.against },
            againstId = pick(k.againstId) { it.againstId },
            // Only the kept entry's own run, and only while it still proves what the merge leaves (step 0): another entry's run
            // never proves these steps.
            check = k.check,
            steps = k.steps.ifEmpty { others.firstOrNull { it.steps.isNotEmpty() }?.steps.orEmpty() },
            needs = (k.needs + others.flatMap { it.needs }).distinctBy { it.lowercase() },
        )
        // What each folded entry said that the kept one does not already say, whole.
        val also = others.mapNotNull { o ->
            val said = PlaybookSearch.render(o.copy(sources = emptyList(), cards = emptyList()), compact = false).lines().drop(1)
                .filter { line -> line.isNotBlank() && line.trim() !in PlaybookSearch.render(filled).lines().map { it.trim() } }
            if (said.isEmpty()) null else "Also (was ${o.id}, “${o.title.take(80)}”):\n" + said.joinToString("\n")
        }
        val whole = (listOf(k.body) + also).filter { it.isNotBlank() }.joinToString("\n\n")
        val merged = filled.copy(
            body = whole.take(BODY_CAP),
            cards = (k.cards + others.flatMap { it.cards }).distinctBy { it.lowercase() },
            through = (k.through + others.flatMap { it.through }).distinct(),
            weakTo = (k.weakTo + others.flatMap { it.weakTo }).distinct(),
            sources = (k.sources + others.flatMap { it.sources }).distinctBy { it.ref.lowercase() },
            confidence = others.fold(k.confidence) { c, o -> stronger(c, o.confidence) },
            updatedAt = now,
        )
        val proven = merged.check?.takeIf { LinePrint.of(merged) == LinePrint.of(k) }
        val gone = others.map { it.id }.toSet()
        val b = book.copy(entries = book.entries.filter { it.id !in gone }.map { if (it.id == k.id) merged.copy(check = proven) else it })
        val cut = if (whole.length > BODY_CAP) " Its body is past $BODY_CAP characters and was cut: tighten it with an update." else ""
        return Outcome(b, listOf("Folded ${gone.joinToString()} into ${k.id} (${merged.sources.size} sources).$cut"), listOf(k.id) + gone)
    }

    /**
     * [book] with every run made on another version of the deck let go (wave 1): a check whose deck print is none of [prints]
     * (the deck as it is, and its older prints that stand for it) proved a list that is gone — the line reads as inferred
     * until it is checked again. The same book when nothing moved.
     */
    fun unproveStale(book: Playbook, prints: Set<String>): Playbook {
        if (prints.isEmpty()) return book
        var moved = false
        val entries = book.entries.map { e ->
            val c = e.check
            if (c != null && c.deck.isNotBlank() && c.deck !in prints) {
                moved = true
                e.copy(check = null)
            } else e
        }
        return if (moved) book.copy(entries = entries) else book
    }

    fun remove(book: Playbook, id: String): Outcome {
        val p = book.entry(id) ?: return Outcome(book, listOf("No entry $id."), emptyList())
        return Outcome(book.copy(entries = book.entries.filter { it.id != p.id }), listOf("Removed ${p.id}: ${p.title.take(80)}"), listOf(p.id))
    }

    /** What [play] lacks to be kept, or null. */
    fun refusal(play: Play, sourced: Boolean): String? = when {
        play.title.isBlank() -> "it needs a title."
        sourced && play.sources.isEmpty() -> "say where it was learned (sources: a chapter's section, a replay's game and turn)."
        play.kind == Play.Kind.LINE && play.steps.size < 2 -> "a line is its steps, at least two, card by card."
        play.kind == Play.Kind.LINE && play.needs.isEmpty() -> "a line names the cards the hand needs to start it (needs)."
        play.kind == Play.Kind.LINE && play.endBoard.isBlank() -> "a line says the board it ends on (end_board)."
        play.kind == Play.Kind.DECISION && (play.situation.isBlank() || play.choice.isBlank() || play.why.isBlank()) ->
            "a decision is its situation, its choice and why — all three."
        play.kind == Play.Kind.MATCHUP && play.against.isBlank() -> "a matchup names the deck it is against."
        play.kind != Play.Kind.LINE && play.kind != Play.Kind.DECISION && play.body.isBlank() -> "say it in the body."
        else -> null
    }

    private fun build(d: Draft, id: String, now: Long) = Play(
        id = id,
        kind = d.kind ?: Play.Kind.PRINCIPLE,
        title = d.title.orEmpty().trim().take(FIELD_CAP),
        body = d.body.orEmpty().trim().take(BODY_CAP),
        cards = names(d.cards.orEmpty()),
        needs = names(d.needs.orEmpty()),
        steps = steps(d.steps.orEmpty()),
        endBoard = d.endBoard.orEmpty().trim().take(FIELD_CAP),
        through = lines(d.through.orEmpty()),
        weakTo = lines(d.weakTo.orEmpty()),
        situation = d.situation.orEmpty().trim().take(FIELD_CAP),
        choice = d.choice.orEmpty().trim().take(FIELD_CAP),
        why = d.why.orEmpty().trim().take(FIELD_CAP),
        against = d.against.orEmpty().trim().take(FIELD_CAP),
        againstId = d.againstId.orEmpty().trim(),
        going = d.going ?: Play.Going.EITHER,
        sources = sources(d.sources.orEmpty()),
        confidence = d.confidence ?: Play.Confidence.INFERRED,
        updatedAt = now,
    )

    private fun names(list: List<String>) = list.map { it.trim().take(120) }.filter { it.isNotBlank() }.distinctBy { it.lowercase() }.take(60)
    private fun lines(list: List<String>) = list.map { it.trim().take(FIELD_CAP) }.filter { it.isNotBlank() }.distinct().take(30)
    private fun steps(list: List<Step>) = list.filter { it.card.isNotBlank() || it.action.isNotBlank() }
        .map { Step(it.card.trim().take(120), it.action.trim().take(FIELD_CAP), it.result.trim().take(FIELD_CAP)) }.take(STEPS_CAP)
    private fun sources(list: List<Source>) = list.filter { it.ref.isNotBlank() }.map { Source(it.ref.trim().take(200), it.note.trim().take(400)) }

    /** The surer of two: verified over shown over stated over inferred. */
    private fun stronger(a: Play.Confidence, b: Play.Confidence): Play.Confidence {
        val order = listOf(Play.Confidence.INFERRED, Play.Confidence.STATED, Play.Confidence.SHOWN, Play.Confidence.VERIFIED)
        return if (order.indexOf(b) > order.indexOf(a)) b else a
    }

    /** Two titles that name the same thing: the same words, case and punctuation aside. */
    fun same(a: String, b: String): Boolean = key(a) == key(b)

    private fun key(t: String) = t.lowercase().map { if (it.isLetterOrDigit()) it else ' ' }.joinToString("").split(' ').filter { it.isNotBlank() }.joinToString(" ")
}
