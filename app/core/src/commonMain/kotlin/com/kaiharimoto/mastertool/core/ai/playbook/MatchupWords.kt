package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.ai.SidingJudge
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
        words.lines().firstOrNull(::nearly)?.let { return "a line of it looks like a plan and cannot be read as one (“${it.trim().take(60)}”). Write it so: $FORM" }
        val plans = plans(words)
        if (plans.isEmpty()) return if (tellsToSide(words, held.names + p.cards)) "it says to side and gives no plan that can be checked. Write it in lines, each card with its count: $FORM. Of another list's plan, say whose it is (“the author sides out …”)" else null
        return plans.firstNotNullOfOrNull { w ->
            held.sided(w.out, w.into).takeIf { it.isNotEmpty() }?.let { if (SidingJudge.UNREAD in it) SidingJudge.UNREAD else "its plan${w.turn?.let { t -> " going ${t.name.lowercase()}" }.orEmpty()} cannot be played: ${it.joinToString("; ")}" }
        }
    }

    /**
     * The plans [text]'s lines hold, a turn each, in the order they come. A line's head may say more than the form does ("Game 2 going
     * second (if they open slow), out:"): what counts is a stretch of it that says out or in and nothing else, and a turn anywhere
     * before the colon, or on a line of its own above ("Going first:").
     */
    fun plans(text: String): List<Written> {
        val found = LinkedHashMap<Turn?, Written>()
        var above: Turn? = null
        text.lines().forEach { raw ->
            val line = Line.of(raw)
            if (line.titles) above = line.turn
            if (!line.plan) return@forEach
            val turn = line.turn ?: above
            val cards = cards(line.rest)
            val was = found[turn] ?: Written(turn, emptyList(), emptyList())
            found[turn] = if (line.way == "out") was.copy(out = was.out + cards) else was.copy(into = was.into + cards)
        }
        return found.values.toList()
    }

    /**
     * Whether [raw] sets a turn, a way and cards beside each other and is no line [plans] reads, or is one whose cards are not on it
     * (in a list below, where nothing reads them). True words of what they do are left.
     */
    private fun nearly(raw: String): Boolean {
        val line = Line.of(raw)
        if (line.plan) return line.rest.isBlank()
        if (line.rest.isBlank() || line.turns.isEmpty() || line.head.any { it in THEIRS }) return false
        val counted = line.rest.trimStart().firstOrNull()?.isDigit() == true
        val rest = words(line.rest.lowercase())
        if (rest.firstOrNull() == "out" && rest.getOrNull(1)?.firstOrNull()?.isDigit() == true) return true
        return line.way != null || counted && "out" in line.head || line.head.lastOrNull() in WAYS && (counted || "going" in line.head)
    }

    /** A line as [plans] reads it: its [head] in words, what the head says, and the [rest] after the colon. */
    private class Line(val head: List<String>, val turns: Set<Turn>, val turn: Turn?, val way: String?, val titles: Boolean, val rest: String) {
        /** Without a turn of its own a plan's head says its way and nothing else. */
        val plan = way != null && (turn != null || head.all { it in FILL || it in WAYS || it.all(Char::isDigit) })

        companion object {
            fun of(raw: String): Line {
                val line = raw.filter { it != '*' && it != '`' }.trim().trimStart('-', '•', ' ')
                var colon = colon(line, 0)
                // "Going first: out: 2 Card": the way stands between two colons.
                val next = if (colon < 0) -1 else line.indexOf(':', colon + 1)
                if (next > 0 && way(line.substring(colon + 1, next).lowercase()) != null) colon = next
                val said = (if (colon < 0) line else line.substring(0, colon)).lowercase()
                val rest = if (colon < 0) "" else line.substring(colon + 1)
                val head = words(said)
                val going = head.indices.filter { it > 0 && head[it - 1] == "going" }.mapNotNull { TURNS[head[it]] }.toSet()
                val turns = head.mapNotNull { TURNS[it] }.toSet()
                val ways = said.map { if (it.isLetterOrDigit() || it.isWhitespace() || it == '\'' || it == '’') it else '|' }.joinToString("").split('|').mapNotNull(::way).toSet()
                val titles = rest.isBlank() && turns.size == 1 && head.all { it in FILL || it in TURNS || it.all(Char::isDigit) }
                return Line(head, turns, going.singleOrNull() ?: turns.singleOrNull(), ways.singleOrNull()?.takeIf { colon >= 0 }, titles, rest)
            }

            /** Where the head ends: the first colon outside brackets, or the first of all. */
            private fun colon(line: String, from: Int): Int {
                var deep = 0
                for (i in from until line.length) when (line[i]) {
                    '(' -> deep++
                    ')' -> deep--
                    ':' -> if (deep <= 0) return i
                }
                return line.indexOf(':', from)
            }

            /** Out or in, where [part] of a head says that and nothing more; "in game 2" says when. */
            private fun way(part: String): String? {
                val w = words(part)
                if (w.indices.any { w[it] == "in" && w.getOrNull(it + 1) in GAMES }) return null
                return w.filterIndexed { i, it -> it !in FILL && it !in TURNS && !(it.all(Char::isDigit) && w.getOrNull(i - 1) in GAMES) }.singleOrNull()?.takeIf { it in WAYS }
            }
        }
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
     * Whether a sentence of [text] tells its reader to side a card, and not that the opponent does or that it never should be: a
     * count straight after it ("side out 3 Card"), whatever the card, or a card of [names], by its name or by its first two words
     * where it has more. In doubt it is no such sentence, and is left to whoever judges the entry, who has the deck's list.
     */
    fun tellsToSide(text: String, names: List<String>): Boolean {
        val cards = names.map { words(it.lowercase()) }.filter { it.isNotEmpty() }.map { it.take(2) }.distinct()
        return text.lowercase().split('.', ';', '!', '?', '\n').any { sentence ->
            val w = words(sentence)
            val sided = sides(w)
            sided.any { w.getOrNull(it + 2)?.removeSuffix("x")?.toIntOrNull() != null } || sided.isNotEmpty() && cards.any { c -> (0..w.size - c.size).any { i -> w.subList(i, i + c.size) == c } }
        }
    }

    /** Where [w] says to side out or in; nowhere where it says anything of them. */
    private fun sides(w: List<String>): List<Int> = if (w.any { it in THEIRS }) emptyList() else w.indices.filter { i ->
        val moves = w[i] == "side" && w.getOrNull(i + 1) in WAYS ||
            w[i] == "siding" && w.getOrNull(i + 1) in WAYS && w.getOrNull(i - 1) !in setOf("after", "before")
        moves && w.subList(maxOf(0, i - BEFORE), i).none { it in NEVER }
    }

    /**
     * Whether [ref] is nothing that was read: "general knowledge" and its like, whatever date or hour is written after it. An address or a
     * citation never is, nor one with a number of its own ("game 2").
     */
    fun general(ref: String): Boolean {
        val said = ref.split(' ').map(::hourless)
        if (said.any(::cites)) return false
        val w = undated(words(said.joinToString(" ").lowercase()))
        if (w.any { it.any(Char::isDigit) }) return false
        return w.isEmpty() || "knowledge" in w || w.all { it in GENERAL }
    }

    /** [token] without its hour: "10:20" leaves nothing, "2026-12-28T10:20Z" its date. */
    private fun hourless(token: String): String {
        val at = token.lastIndexOf('T')
        return if (hour(token.substring(at + 1))) token.take(maxOf(at, 0)) else token
    }

    /** "10:20", "(9:05:00)", "10:20Z". */
    private fun hour(token: String): Boolean {
        val parts = token.trim(*"(),.;Z".toCharArray()).split(':')
        return parts.size in 2..3 && parts[0].length in 1..2 && parts.drop(1).all { it.length == 2 } && parts.all { p -> p.all { it in '0'..'9' } }
    }

    /** "course:marsh", "made.up/list": a colon with something straight after it, or a slash after a dot. */
    private fun cites(token: String): Boolean {
        val dot = token.indexOf('.')
        return token.indexOf(':').let { it >= 0 && it < token.length - 1 } || dot >= 0 && token.indexOf('/', dot) > 0
    }

    /** [w] without the dates in it: "2026", "2026 12 28", "28 december 2026", "december 28th". */
    private fun undated(w: List<String>): List<String> {
        val out = ArrayList<String>()
        var i = 0
        fun day(at: Int) = w.getOrNull(at)?.let { d -> listOf("st", "nd", "rd", "th").fold(d) { x, end -> x.removeSuffix(end) }.let { it.length in 1..2 && it.all { c -> c in '0'..'9' } } } == true
        fun month(at: Int) = w.getOrNull(at) in MONTHS
        fun year(at: Int) = w.getOrNull(at)?.let { y -> (y.length == 4 || y.length == 8) && y.all { c -> c in '0'..'9' } && (y.startsWith("19") || y.startsWith("20")) } == true
        while (i < w.size) i += when {
            year(i) -> if (!day(i + 1) && !month(i + 1)) 1 else if (day(i + 2)) 3 else 2
            day(i) && (day(i + 1) || month(i + 1)) && year(i + 2) -> 3
            day(i) && month(i + 1) -> 2
            month(i) -> if (day(i + 1)) (if (year(i + 2)) 3 else 2) else 1
            else -> { out += w[i]; 1 }
        }
        return out
    }

    private fun words(s: String): List<String> = s.map { if (it.isLetterOrDigit()) it else ' ' }.joinToString("").split(' ').filter { it.isNotEmpty() }

    private const val BEFORE = 4
    private val WAYS = setOf("out", "in")
    private val NOTHING = setOf("nothing", "none", "no cards", "–", "-")
    private val THEIRS = setOf("they", "them", "their", "opponent", "opponents")
    private val NEVER = setOf("never", "not", "don", "dont")
    private val GAMES = setOf("game", "games")
    private val FILL = setOf("going", "game", "games", "side", "siding", "you")
    private val TURNS = mapOf("first" to Turn.FIRST, "1st" to Turn.FIRST, "second" to Turn.SECOND, "2nd" to Turn.SECOND)
    private val MONTHS = setOf(
        "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december",
        "jan", "feb", "mar", "apr", "jun", "jul", "aug", "sep", "sept", "oct", "nov", "dec",
    )
    private val GENERAL = setOf(
        "general", "common", "own", "my", "model", "training", "data", "memory", "experience", "understanding", "theory",
        "reasoning", "inference", "analysis", "assumption", "assumed", "known", "well", "the", "of", "and", "a", "as", "from", "game",
        "format", "meta", "yugioh", "unknown", "none", "n",
    )
}
