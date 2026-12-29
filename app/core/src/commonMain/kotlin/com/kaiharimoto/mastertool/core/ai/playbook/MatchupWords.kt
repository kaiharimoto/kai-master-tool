package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.siding.Turn

/**
 * What a playbook entry says of a matchup, read by code (B1391, B1393). A matchup has no fields for siding, only words, so its
 * plan stands in lines of a fixed form ([FORM]) which are judged as any plan is; one that tells the person to side a card and gives
 * no such line cannot be judged, and is refused. And what an opponent plays rests on something that was read: real cards, and a
 * source that is not Ai's own general knowledge.
 */
object MatchupWords {
    /** A plan as the entry's lines have it; [turn] null where they do not say which. */
    data class Written(val turn: Turn?, val out: List<String>, val into: List<String>)

    const val FORM = "“Going first, out: 2 Card Name, 1 Card Name” and on the next line “Going first, in: 3 Card Name” (or Going second)"

    /** Whether [p] is about what an opponent plays: a matchup, or a card of theirs. */
    fun aboutThem(p: Play): Boolean =
        p.kind == Play.Kind.MATCHUP || p.kind == Play.Kind.CARD && (p.against.isNotBlank() || p.againstId.isNotBlank())

    /**
     * What an entry is held to. [sided] is `SidingJudge` on the playbook's own deck, out then in; [names] are the cards of that deck
     * and of the one across, printed; [isCard] is null while there are no cards to know a name by.
     */
    class Held(val sided: (List<String>, List<String>) -> List<String>, val names: List<String>, val isCard: ((String) -> Boolean)?)

    /** Whether [now] says more of the matchup than [was] did: one that only gained a source keeps what it was kept with. */
    fun changed(was: Play?, now: Play): Boolean = was == null || was.copy(sources = now.sources, confidence = now.confidence, check = now.check, updatedAt = now.updatedAt) != now

    /** Why [p] names what is no card, or null. */
    fun unnamed(p: Play, held: Held): String? {
        val none = held.isCard?.takeIf { aboutThem(p) }?.let { PlaybookNames.unknown(p, it) }.orEmpty()
        return if (none.isEmpty()) null else "it names ${none.take(3).joinToString(", ") { "“${it.take(60)}”" }}, which no card is called: cards holds printed card names (card_info, search_cards)"
    }

    /** Why [p] rests on nothing that was read, or null. */
    fun unsourced(p: Play): String? =
        if (!aboutThem(p) || p.sources.isEmpty() || p.sources.any { !general(it.ref) }) null
        else "its only source is “${p.sources.first().ref.take(60)}”: what an opponent plays is read somewhere first (their deck in the web, a list, a replay), and that is named as the source"

    /** Why the siding [p] tells of cannot be kept, or null. */
    fun missided(p: Play, held: Held): String? {
        if (p.kind != Play.Kind.MATCHUP) return null
        val words = listOf(p.title, p.body, p.situation, p.choice, p.why).joinToString("\n")
        val plans = plans(words)
        if (plans.isEmpty()) return if (tellsToSide(words, held.names + p.cards)) "it says to side and gives no plan that can be checked. Write it in lines, each card with its count: $FORM. Of another list's plan, say whose it is (“the author sides out …”)" else null
        return plans.firstNotNullOfOrNull { w ->
            held.sided(w.out, w.into).takeIf { it.isNotEmpty() }?.let { "its plan${w.turn?.let { t -> " going ${t.name.lowercase()}" }.orEmpty()} cannot be played: ${it.joinToString("; ")}" }
        }
    }

    /** The plans [text]'s lines hold, a turn each, in the order they come. */
    fun plans(text: String): List<Written> {
        val found = LinkedHashMap<Turn?, Written>()
        text.lines().forEach { raw ->
            val line = raw.filter { it != '*' && it != '`' }.trim().trimStart('-', '•', ' ')
            val head = line.substringBefore(':', "").lowercase()
            val said = words(head).filter { it != "going" }
            val turn = when (said.firstOrNull()) { "first" -> Turn.FIRST; "second" -> Turn.SECOND; else -> null }
            val way = (if (turn == null) said else said.drop(1)).singleOrNull()
            if (way != "out" && way != "in") return@forEach
            val cards = cards(line.substringAfter(':'))
            val was = found[turn] ?: Written(turn, emptyList(), emptyList())
            found[turn] = if (way == "out") was.copy(out = was.out + cards) else was.copy(into = was.into + cards)
        }
        return found.values.toList()
    }

    /** "2 Card, 1 Other, the Second": apart at a semicolon, and at a comma a count comes after, since a name may hold a comma. */
    private fun cards(list: String): List<String> {
        val out = ArrayList<String>()
        val at = StringBuilder()
        fun end() { out += at.toString().trim(); at.clear() }
        list.forEachIndexed { i, c ->
            if (c == ';' || c == ',' && list.substring(i + 1).trimStart().firstOrNull()?.isDigit() == true) end() else at.append(c)
        }
        end()
        return out.filter { it.isNotEmpty() && it.trimEnd('.').lowercase() !in NOTHING }
    }

    /**
     * Whether a sentence of [text] tells its reader to side a card of [names], and not that the opponent does or that it never
     * should be. A card is there by its name, or by its first two words where it has more; in doubt it is no such sentence, and
     * is left to whoever judges the entry, who has the deck's list.
     */
    fun tellsToSide(text: String, names: List<String>): Boolean {
        val cards = names.map { words(it.lowercase()) }.filter { it.isNotEmpty() }.map { it.take(2) }.distinct()
        return text.lowercase().split('.', ';', '!', '?', '\n').any { sentence ->
            val w = words(sentence)
            sides(w) && cards.any { c -> (0..w.size - c.size).any { i -> w.subList(i, i + c.size) == c } }
        }
    }

    private fun sides(w: List<String>): Boolean = w.indices.any { i ->
        val moves = (w[i] == "side" || w[i] == "siding") && w.getOrNull(i + 1) in WAYS ||
            w[i] == "side" && w.getOrNull(i - 1) in setOf("the", "your") && w.getOrNull(i - 2) == "from"
        moves && w.subList(maxOf(0, i - BEFORE), i).none { it in OTHERS }
    }

    /** Whether [ref] is nothing that was read: "general knowledge" and its like. An address or a citation never is. */
    fun general(ref: String): Boolean {
        if (ref.any { it == ':' || it == '/' || it.isDigit() }) return false
        val w = words(ref.lowercase())
        return w.isEmpty() || "knowledge" in w || w.all { it in GENERAL }
    }

    private fun words(s: String): List<String> = s.map { if (it.isLetterOrDigit()) it else ' ' }.joinToString("").split(' ').filter { it.isNotEmpty() }

    private const val BEFORE = 4
    private val WAYS = setOf("out", "in")
    private val NOTHING = setOf("nothing", "none", "no cards", "–", "-")
    private val OTHERS = setOf("they", "them", "their", "opponent", "opponents", "never", "not", "don", "dont")
    private val GENERAL = setOf(
        "general", "common", "own", "my", "model", "training", "data", "memory", "experience", "understanding", "theory",
        "reasoning", "inference", "analysis", "assumption", "assumed", "known", "well", "the", "of", "and", "a", "game",
        "format", "meta", "yugioh", "unknown", "none", "n",
    )
}
