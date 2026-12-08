package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import kotlinx.serialization.Serializable
import kotlin.random.Random

/**
 * The outside readers of a trial (`docs/harness/LAB.md` §5): a blind judge on another connection, and kai.
 *
 * The judge is a model, but not the one that wrote, and never told which arm wrote which book: each pair is read twice, once
 * in each order, and a verdict that follows the order is read as none ([LabReading.Reading.judgeFlipped]). kai's pick is two
 * books side by side, Left and Right by the trial's seed, one tap and an optional word; it outranks every other measure.
 */
object LabJudge {
    /** A book as plain text for a reader who cannot see the app's pictures: every block's words and cards, in order. */
    fun text(book: GuideBook): String = buildString {
        appendLine("# ${book.title}" + if (book.subtitle.isNotBlank()) " — ${book.subtitle}" else "")
        if (book.bigIdea.isNotBlank()) appendLine("Big idea: ${book.bigIdea}")
        if (book.roles.isNotEmpty()) appendLine("Roles: " + book.roles.joinToString("; ") { r -> "${r.name}: " + r.cards.joinToString { c -> card(c) } })
        book.chapters.filter { it.written }.forEachIndexed { i, c ->
            appendLine()
            appendLine("## ${i + 1}. ${c.title}")
            if (c.summary.isNotBlank()) appendLine(c.summary)
            c.sections.forEach { s ->
                appendLine("### ${s.title}")
                s.blocks.forEach { appendLine(block(it)) }
            }
        }
    }.trim()

    private fun card(c: ReaderGuide.RoleCard) = c.card + (if (c.copies > 0) " ×${c.copies}" else "") + (if (c.note.isNotBlank()) " (${c.note})" else "")

    private fun line(l: ReaderGuide.Line): String = buildString {
        append("Line “${l.name}”" + if (l.note.isNotBlank()) ": ${l.note}" else "")
        l.steps.forEachIndexed { i, s ->
            append("\n  ${i + 1}. ${s.card} — ${s.action}")
            if (s.phase.isNotBlank()) append(" [${s.phase}]")
            if (s.stoppedBy.isNotEmpty()) append(" Stopped by: ${s.stoppedBy.joinToString()}.")
            if (s.ifStopped.isNotBlank()) append(" If stopped: ${s.ifStopped}")
        }
        if (l.endBoard.isNotEmpty() || l.endSet.isNotEmpty()) append("\n  End board: ${l.endBoard.joinToString()}" + if (l.endSet.isNotEmpty()) "; set: ${l.endSet.joinToString()}" else "")
    }

    private fun block(b: Block): String = when (b) {
        is Block.Text -> (if (b.label.isNotBlank()) "${b.label}: " else "") + b.text
        is Block.Lesson -> "Lesson: ${b.maxim}" + (if (b.card.isNotBlank()) " (${b.card})" else "") + (if (b.number.isNotBlank()) " — ${b.number} ${b.label}" else "")
        is Block.Odds -> "Odds (${b.hand} cards): " + b.rows.joinToString("; ") { r -> r.label + ": " + r.cards.joinToString().ifEmpty { r.role } }
        is Block.Cells -> "[The deck drawn as cells by role]"
        is Block.Engine -> "Engine: " + b.edges.joinToString("; ") { "${it.from} → ${it.to}" + if (it.verb.isNotBlank()) " (${it.verb})" else "" }
        is Block.Line -> line(b.line)
        is Block.Lanes -> "Your turn and theirs: " + line(b.line)
        is Block.Board -> "Board: up ${b.up.joinToString()}; set ${b.down.joinToString()}" + if (b.caption.isNotBlank()) " — ${b.caption}" else ""
        is Block.Ledger -> "Siding against ${b.side.matchup}: in ${b.side.sideIn.joinToString()}; out ${b.side.sideOut.joinToString()}" +
            (if (b.side.theirChoke.isNotBlank()) "; their key card ${b.side.theirChoke}" else "") + (if (b.side.plan.isNotBlank()) "; plan: ${b.side.plan}" else "") +
            if (b.side.why.isNotBlank()) "; why: ${b.side.why}" else ""
        is Block.Hands -> if (b.hands.isEmpty()) "[Sample hands dealt from the deck]" else b.hands.joinToString("\n") { "Hand: ${it.cards.joinToString()} — ${it.verdict}. ${it.answer}" }
        is Block.Checklist -> (if (b.title.isNotBlank()) "${b.title}:\n" else "") + b.items.joinToString("\n") { "- $it" }
        is Block.Table -> (listOf(b.header) + b.rows).joinToString("\n") { it.joinToString(" | ") }
        is Block.CardNotes -> b.cards.joinToString("\n") { "- ${card(it)}" }
        is Block.Callout -> "${b.kind.replaceFirstChar { it.uppercase() }}: ${b.text}" + if (b.card.isNotBlank()) " (${b.card})" else ""
        is Block.Unknown -> ""
    }

    /** The judge's instructions: written for this app, in its own words. */
    const val INSTRUCTIONS = """You judge two guides to the same Yu-Gi-Oh! deck, written for a player who wants to master it. You are shown the deck and the two guides, called First and Second. You do not know who or what wrote them, and the order means nothing.

Judge which guide would make a reader play the deck better:
- Correct: lines that are legal step by step and that this deck can make; card names as printed; rulings that hold.
- Useful: what to do and why, the choices that decide games, how to play through interruption, the matchups and siding.
- Clear: easy to follow and to find your way in; every page earns its place. Length is not a merit on its own.

Answer with one line of JSON and nothing else: {"better": "first" | "second" | "tie", "why": "one or two sentences"}"""

    /** The message the judge reads: the deck, then the two books in the given order. */
    fun brief(deck: GuideMeasures.Deck, first: GuideBook, second: GuideBook): String = buildString {
        appendLine("The deck:")
        appendLine("Main (${deck.main.size}): " + counted(deck.main))
        if (deck.extra.isNotEmpty()) appendLine("Extra (${deck.extra.size}): " + counted(deck.extra))
        if (deck.side.isNotEmpty()) appendLine("Side (${deck.side.size}): " + counted(deck.side))
        appendLine()
        appendLine("=== First ===")
        appendLine(text(first))
        appendLine()
        appendLine("=== Second ===")
        appendLine(text(second))
    }

    private fun counted(names: List<String>) = names.groupingBy { it }.eachCount().entries.joinToString { (n, k) -> "$k $n" }

    /** The judge's answer: "first", "second" or "tie"; null when it said none of them. */
    fun verdict(answer: String): String? {
        val m = Regex(""""better"\s*:\s*"(first|second|tie)"""", RegexOption.IGNORE_CASE).find(answer) ?: return null
        return m.groupValues[1].lowercase()
    }

    /** A pair read in one order: [first] is the arm shown first; the verdict as the arm that won, or "tie". */
    fun winner(verdict: String?, first: String, second: String): String? = when (verdict) {
        "first" -> first
        "second" -> second
        "tie" -> "tie"
        else -> null
    }

    /** Which arm is shown first to the judge in pair [k]'s first reading, and Left to kai: from the trial's seed, never from the arm. */
    fun firstOf(seed: Long, k: Int, arms: List<String>): String = if (Random(seed + 7919L * k).nextBoolean()) arms[0] else arms[1]

    /** kai's choice on a pair: the run on each side, the one chosen (null: "not now"), a word why, which reads better. Kept in `picks.json`. */
    @Serializable
    data class Pick(
        val pair: Int,
        val left: String,
        val right: String,
        /** The run whose book teaches better: would make kai play the deck better. Null: not now. */
        val chosen: String? = null,
        val why: String = "",
        val at: Long = 0,
        /** Asked apart (2026-12-08): the run whose book reads better, its prose; null when kai did not say. */
        val reads: String? = null,
    )

    /** The judge's two readings of a pair, kept in `judge.json`: each order's winning arm or "tie", and its words. */
    @Serializable
    data class Judged(val pair: Int, val first: String, val second: String, val whyFirst: String = "", val whySecond: String = "", val model: String = "")
}
